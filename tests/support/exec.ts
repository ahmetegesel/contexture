import { type ChildProcess, spawn, spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { constants } from 'node:os';
import { join } from 'node:path';
import { inject } from 'vitest';
import { hostCommand } from './native';

export interface Run {
  code: number;
  stdout: string;
  stderr: string;
  bytes: Buffer;
}

export interface ExecOptions {
  cwd: string;
  input?: string | Buffer | null;
  env?: Record<string, string>;
  group?: boolean;
  timeout?: number;
}

const WINDOWS = process.platform === 'win32';

// the child bound: 90 s on POSIX and 180 s on Windows. The x64 runner's process creation costs
// about 2.4 times the arm64 per case, and under a full group a child's first start ran the 90 s
// default out on a simple ctx unit list, so Windows gets 180 s; the POSIX 90 s is unchanged.
// A case that passes its own timeout narrows or widens its call alone.
export const EXEC_TIMEOUT_MS = WINDOWS ? 180_000 : 90_000;
const KILL_GRACE_MS = 1_000;

const PASSED = ['PATH', 'HOME', 'USER', 'TZ'] as const;

function cleanEnv(cwd: string, extra: Record<string, string>): Record<string, string> {
  const env: Record<string, string> = {};
  for (const k of PASSED) {
    const v = process.env[k];
    if (v !== undefined) env[k] = v;
  }
  const tmp = join(cwd, '.contexture', 'tmp');
  mkdirSync(tmp, { recursive: true });
  // the sandbox root is the drawer ceiling, so a walk from any fixture stops below the live
  // workspace's own drawer; a case may name its own ceiling through extra
  const ceiling = sandboxRoot();
  // the Windows temp variables mirror TMPDIR so the product's std::env::temp_dir stays in the
  // sandbox, and CTX_CACHE keeps the per-machine extension cache there too: a Windows child
  // otherwise falls back to %LOCALAPPDATA% or, with no such variable, no cache at all. A case
  // that proves the OS cache default passes CTX_CACHE: '' (the product reads an empty value as
  // unset); a case that needs its own cache passes another folder through extra.
  const cache = join(tmp, 'cache');
  return { ...env, LC_ALL: 'C', TMPDIR: tmp, TEMP: tmp, TMP: tmp, CTX_CACHE: cache, ...(ceiling === undefined ? {} : { CTX_CEILING_DIRECTORIES: ceiling }), ...extra };
}

function sandboxRoot(): string | undefined {
  try {
    return inject('sandboxRoot');
  } catch {
    return undefined;
  }
}

const groups = new Set<number>();

// the Windows tree kill: taskkill's process-tree form, forced, the pid as its own argument so no
// shell parses it; it follows the live tree from the leader, which is what a hung call has. The
// shape is pure so the harness pins it on a host that cannot run it.
export function windowsTreeKill(pid: number): { command: string; args: readonly string[] } {
  return { command: 'taskkill', args: ['/PID', String(pid), '/T', '/F'] };
}

const alive = (pid: number): boolean => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === 'EPERM';
  }
};

function signalGroup(pid: number, sig: NodeJS.Signals | 0): boolean {
  if (WINDOWS) {
    // a Windows call is one leader and its live tree: taskkill stops the tree, never a group
    if (sig === 0) return alive(pid);
    const { command, args } = windowsTreeKill(pid);
    const r = spawnSync(command, args, { stdio: 'ignore' });
    if (!r.error && r.status === 0) return true;
    // taskkill refused (already gone, or a PATH without System32): stop the leader at least,
    // and the file's final sweep tries the tree again
    try {
      process.kill(pid, 'SIGKILL');
      return true;
    } catch {
      return false;
    }
  }
  try {
    process.kill(-pid, sig);
    return true;
  } catch {
    return false;
  }
}

const parentOf = (pid: number): string => {
  const r = spawnSync('ps', ['-o', 'ppid=', '-p', String(pid)], { encoding: 'utf8' });
  return (r.stdout ?? '').trim();
};

export function sweep(): void {
  for (const pid of groups) {
    // a group whose leader is gone may have had its id reused by another worker's process, so
    // the kill is guarded by the parent; the product's own sweep leaves such a group too
    if (process.platform !== 'win32' && parentOf(pid) !== String(process.pid)) {
      if (signalGroup(pid, 0)) console.error(`exec sweep: left process group ${pid}: its leader is not this worker's child`);
      continue;
    }
    signalGroup(pid, 'SIGKILL');
  }
  groups.clear();
}

export function exec(cmd: string, args: readonly string[], options: ExecOptions): Promise<Run> {
  return launch(cmd, args, options).result;
}

export interface Launched {
  child: ChildProcess;
  result: Promise<Run>;
  signal: (sig: NodeJS.Signals) => void;
}

export function launch(cmd: string, args: readonly string[], { cwd, input = '', env = {}, group = false, timeout = EXEC_TIMEOUT_MS }: ExecOptions): Launched {
  // detached gives a unix call its own group, the unit the timeout kills; on Windows the tree
  // kill follows the live tree from the leader, so the call still starts detached and tracked
  const child = spawn(hostCommand(cmd), args, { cwd, env: cleanEnv(cwd, env), stdio: ['pipe', 'pipe', 'pipe'], detached: true });
  const pid = child.pid;
  if (pid) groups.add(pid);
  const result = new Promise<Run>((done, fail) => {
    const out: Buffer[] = [];
    const err: Buffer[] = [];
    let timedOut = false;
    const timer = setTimeout(() => {
      if (!pid) return;
      timedOut = true;
      if (WINDOWS) {
        signalGroup(pid, 'SIGKILL');
        return;
      }
      signalGroup(pid, 'SIGTERM');
      setTimeout(() => signalGroup(pid, 'SIGKILL'), KILL_GRACE_MS);
    }, timeout);
    // a pending bound is not a reason to keep the worker alive after its file: the child's own
    // stdio holds the process while it runs, and the sweep stops any child a test left behind
    timer.unref();
    child.stdout.on('data', (b: Buffer) => out.push(b));
    child.stderr.on('data', (b: Buffer) => err.push(b));
    child.on('error', (e) => {
      clearTimeout(timer);
      fail(e);
    });
    child.on('close', (code, signal) => {
      clearTimeout(timer);
      // a finished call drops from the set: a unix group that still holds a member reads alive,
      // while taskkill /T follows only a live tree, so a dead Windows leader has nothing left to
      // reach; the file's sweep kills whatever a live call left
      if (pid && !signalGroup(pid, 0)) groups.delete(pid);
      if (timedOut) {
        const killed = WINDOWS ? 'process tree' : 'process group';
        fail(new Error(`exec: ${[cmd, ...args].join(' ')} timed out after ${timeout} ms; its ${killed} was killed`));
        return;
      }
      const bytes = Buffer.concat(out);
      done({
        code: code ?? 128 + (signal ? constants.signals[signal] : 0),
        stdout: bytes.toString('utf8'),
        stderr: Buffer.concat(err).toString('utf8'),
        bytes,
      });
    });
  });
  child.stdin.on('error', () => undefined);
  if (input !== null) child.stdin.end(input);
  const signal = (sig: NodeJS.Signals) => {
    if (group && pid) {
      if (WINDOWS) signalGroup(pid, 'SIGKILL');
      else process.kill(-pid, sig);
    } else {
      child.kill(sig);
    }
  };
  return { child, result, signal };
}
