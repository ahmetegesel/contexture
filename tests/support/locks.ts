import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { delimiter, dirname, join } from 'node:path';
import { lockPath, moveMarker } from './drawer';
import { pathPlant } from './plants';
import { sandbox } from './sandbox';

export type Holder = 'live' | 'dead' | 'pidless';

const TRUE = ['/usr/bin/true', '/bin/true'].find((p) => existsSync(p));
const CAT = ['/bin/cat', '/usr/bin/cat'].find((p) => existsSync(p));

export function sleepShim(): Record<string, string> {
  const dir = sandbox('sleep-shim');
  if (process.platform === 'win32') {
    // Windows has no true binary to link, and its PATH separates with a semicolon: a .cmd that
    // exits at once is the no-op a shell wait calls, so the harness constructs on every host
    writeFileSync(join(dir, 'sleep.cmd'), '@exit /b 0\r\n');
  } else {
    if (!TRUE) throw new Error('no true binary for the sleep shim');
    symlinkSync(TRUE, join(dir, 'sleep'));
  }
  return { PATH: [dir, process.env.PATH ?? ''].join(delimiter) };
}

// a sleep that returns at once and counts its calls, so a shell wait of a fixed number of polls
// is proven by its count, whatever the load stretches its wall clock to
export function sleepCounter(): { env: Record<string, string>; calls: () => number } {
  const log = join(sandbox('sleep-count'), 'calls');
  const env = pathPlant('sleep', `printf x >> "${log}"`);
  return { env, calls: () => (existsSync(log) ? readFileSync(log, 'utf8').length : 0) };
}

export function readOnlyLockShim(): Record<string, string> {
  return pathPlant('mkdir', '/bin/mkdir "$@" || exit\nfor a in "$@"; do case "$a" in *.lock) chmod 555 "$a" ;; esac; done');
}

export function catShim(): { env: Record<string, string>; reads: () => string[] } {
  if (!CAT) throw new Error('no cat binary for the cat shim');
  const log = join(sandbox('cat-log'), 'reads');
  const env = pathPlant('cat', `for a in "$@"; do printf '%s\\n' "$a" >> "${log}"; done\nexec "${CAT}" "$@"`);
  return { env, reads: () => (existsSync(log) ? readFileSync(log, 'utf8').split('\n').filter((l) => l !== '') : []) };
}

export function exitedPid(): number {
  // The host's pid of a child that has exited: a Git Bash `sh -c 'echo $$'` prints the Cygwin
  // pid on Windows, which the native liveness check cannot read as the same process, so the
  // lock looked live and every waiter timed out. A spawned process of this host's own runtime
  // exits and leaves the pid the native side reads.
  const r = spawnSync(process.execPath, ['-e', ''], { encoding: 'utf8' });
  if (!r.pid) throw new Error('the exited child carries no host pid');
  return r.pid;
}

// takeLock: the lock taken as a writer takes it, one mkdir that waits while another holds it, then
// this process's pid; a sweep standing between two batches waits on it, so a test holds the
// sweep there for as long as it needs, then releases it
export async function takeLock(sb: string, lock: string): Promise<() => void> {
  const dir = lockPath(sb, lock);
  mkdirSync(dirname(dir), { recursive: true });
  for (;;) {
    try {
      mkdirSync(dir);
      break;
    } catch {
      await new Promise((done) => setTimeout(done, 2));
    }
  }
  writeFileSync(join(dir, 'pid'), `${process.pid}\n`);
  return () => rmSync(dir, { recursive: true, force: true });
}

export function holdLock(sb: string, lock: string, holder: Holder, pid?: number): () => void {
  const dir = lockPath(sb, lock);
  mkdirSync(dir, { recursive: true });
  if (holder !== 'pidless') writeFileSync(join(dir, 'pid'), `${holder === 'live' ? process.pid : (pid ?? exitedPid())}\n`);
  // A dead plant names no process's start time: the token keeps a pid another process took
  // after the plant from reading live, and a live or pid-less plant carries none, so the
  // product's pid rule alone decides it
  if (holder === 'dead') writeFileSync(join(dir, 'start'), '0\n');
  else rmSync(join(dir, 'start'), { force: true });
  return () => rmSync(dir, { recursive: true, force: true });
}

// holdMove plants the storage moving marker as a take leaves it: the target, the source, then
// the holder pid (the test process when live, so CTX_STORAGE_MOVE = process.pid is its token);
// a pid-less holder may also lack its target, as a take stopped before its first write
export function holdMove(sb: string, target: string, holder: Holder, source = 'posix'): () => void {
  const dir = lockPath(sb, moveMarker());
  mkdirSync(dir, { recursive: true });
  if (target !== '') writeFileSync(join(dir, 'target'), `${target}\n`);
  writeFileSync(join(dir, 'source'), `${source}\n`);
  if (holder !== 'pidless') writeFileSync(join(dir, 'pid'), `${holder === 'live' ? process.pid : exitedPid()}\n`);
  return () => rmSync(dir, { recursive: true, force: true });
}

export const moveToken = (): Record<string, string> => ({ CTX_STORAGE_MOVE: String(process.pid) });
