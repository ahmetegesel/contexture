import { spawn } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, launch, type Run } from '../support/exec';
import { addModule, newPkg, recordPath, writeManifest } from '../support/packages';
import { alive } from '../support/procs';
import { stage } from '../support/stage';
import { seam, twinPkg } from '../support/twin';

// The held children of a driver package run start in a process group of their own, noted in
// the run folder, so the next run stops a stopped run's orphans before it recovers its move;
// and an answer written into a broken pipe ends the run by SIGPIPE once its scratch is gone.

const SLOW = { timeout: 1_200_000 };
const ctx = (sb: string, args: readonly string[]): Promise<Run> => exec('./.contexture/ctx', args, { cwd: sb, timeout: 600_000 });

async function waitFor(path: string, ms = 240_000): Promise<number> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (existsSync(path)) {
      const pid = Number(readFileSync(path, 'utf8').trim());
      if (pid > 0) return pid;
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`waitFor: ${path} never appeared`);
}

async function gone(pid: number, ms = 5_000): Promise<boolean> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (!alive(pid)) return true;
    await new Promise((r) => setTimeout(r, 100));
  }
  return !alive(pid);
}

describe.concurrent('held children in a process group of their own', () => {
  it('[the-engine-r17] a run killed during a held step leaves that step\'s group running and noted in its run folder; the next driver package run stops the group before it recovers the stopped move', SLOW, async () => {
    const sb = stage('posix', 'held-orphan');
    expect((await ctx(sb, ['unit', 'bootstrap', 'demo', 'a unit to move'])).code).toBe(0);
    const p = twinPkg(sb);
    seam(sb, 'slow-batch');
    const run = launch('.contexture/engine', ['package', 'install', p], { cwd: sb, input: null, env: { CTX_ROOT: sb, CTX_PACKAGE_OLD: 'backup' }, timeout: 600_000 });
    const held = await waitFor(join(sb, '.contexture/tmp/twin-batch.pid'));
    const folder = readdirSync(join(sb, '.contexture/tmp')).find((n) => n.startsWith('driver-run.'));
    expect(folder).toBeDefined();
    const [group, start] = readFileSync(join(sb, '.contexture/tmp', folder!, 'held'), 'utf8').trim().split(' ');
    expect(Number(group)).toBeGreaterThan(1);
    expect(start).toMatch(/^\d+(\.\d{6})?$/);
    run.signal('SIGKILL');
    await run.result;
    expect(alive(held)).toBe(true);
    rmSync(join(sb, '.contexture/twin-seams'), { recursive: true });
    const again = await ctx(sb, ['package', 'uninstall', 'twin-pkg']);
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toContain("package-uninstall: recovered a move into 'twin' stopped before its switch");
    expect(await gone(held)).toBe(true);
  });

  it('[the-engine-r22] an install whose stdout reader is gone ends by SIGPIPE at its answer, its scratch removed first, the install landed', async () => {
    const sb = stage('posix', 'held-pipe');
    const p = newPkg(sb, 'pkg-pipe');
    addModule(p, 'pipe');
    writeManifest(p);
    const child = spawn(join(sb, '.contexture/engine'), ['package', 'install', p], { cwd: sb, env: { PATH: process.env.PATH ?? '', HOME: process.env.HOME ?? '', CTX_ROOT: sb }, stdio: ['ignore', 'pipe', 'ignore'] });
    child.stdout.destroy();
    const [code, signal] = await new Promise<[number | null, NodeJS.Signals | null]>((done) => child.on('exit', (c, s) => done([c, s])));
    expect([code, signal]).toEqual([null, 'SIGPIPE']);
    expect(existsSync(recordPath(sb, 'pkg-pipe'))).toBe(true);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('pkg-install.'))).toEqual([]);
  });
});
