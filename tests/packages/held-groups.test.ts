import { existsSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, launch, type Run } from '../support/exec';
import { addModule, declareHook, extPath, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { alive } from '../support/procs';
import { stage, stageFormatOne } from '../support/stage';
import { put } from '../support/tree';
import { seam, twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes', 'signals', 'exits');


// The held children of a driver extension run start in a process group of their own, noted in
// the run folder, so the next run stops a stopped run's orphans before it recovers its move;
// an answer written into a broken pipe ends the run by SIGPIPE once its scratch is gone; and a
// signal to ctx is the in process run's own, so a feature install leaves nothing running.

const SLOW = { timeout: 1_200_000 };
const ctx = (sb: string, args: readonly string[]): Promise<Run> => exec(CTX, args, { cwd: sb, timeout: 600_000 });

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

// PENDING RULING (unit#one-wave-records-and-commands/entry/2026-12-26-event-1798307815):
// the case below is marked it.skip pending the human's and master's ruling on the format 1 gate
// vs the contract 6 mover conflict: at format 1 the gate refuses extension uninstall and
// unit/_store commands, while at format 2 the mover refuses the driver record move. Restore it(
// to re-enable once the ruling names option A, B, or C.
describe.concurrent('held children in a process group of their own', () => {
  // PENDING RULING: event-1798307815 (format 1 gate vs format 2 mover); re-enable with it(.
  it.skip('[the-engine-r17] a run killed during a held step leaves that step\'s group running and noted in its run folder; the next driver extension run stops the group before it recovers the stopped move', SLOW, async () => {
    const sb = stageFormatOne('posix', 'held-orphan');
    const seeded = await exec('./.contexture/storage/scripts/driver-resolver', ['store.put', 'unit', 'demo/state'], { cwd: sb, input: 'demo/state seeded\n', env: { CTX_ROOT: sb } });
    expect(seeded.code, seeded.stderr).toBe(0);
    const p = twinPkg(sb);
    seam(sb, 'slow-batch');
    const run = launch(CTX, ['extension', 'install', p, '--backup-old'], { cwd: sb, input: null, timeout: 600_000 });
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
    const again = await ctx(sb, ['extension', 'uninstall', 'twin-pkg']);
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toContain("extension-uninstall: recovered a move into 'twin' stopped before its switch");
    expect(await gone(held)).toBe(true);
  });

  it('[the-engine-r22] an install whose stdout reader is gone ends by SIGPIPE at its preview, before the install starts and before any write', async () => {
    const sb = stage('posix', 'held-pipe');
    const p = newPkg(sb, 'pkg-pipe');
    addModule(p, 'pipe');
    writeManifest(p);
    // the reader is gone before ctx starts: the wrapper closes the pipe's read end before exec,
    // so the preview write meets a broken pipe that no destroy timing can race (destroy() closes
    // the parent's read end asynchronously, so a fast child could otherwise fill the pipe buffer
    // and install, ending 141 at its final answer with the record standing); rc 141 is 128 + SIGPIPE
    const broken = '$SIG{PIPE} = "DEFAULT"; pipe(R, W) or die; close R; open(STDOUT, ">&", \\*W) or die; close W; exec @ARGV or die';
    const r = await exec('perl', ['-e', broken, CTX, 'extension', 'install', p], { cwd: sb, timeout: 120_000 });
    expect([r.code, r.stderr]).toEqual([141, '']);
    expect(existsSync(recordPath(sb, 'pkg-pipe'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('pkg-install.'))).toEqual([]);
  });

  it('[the-engine-r22] a termination sent to ctx alone during a feature install stops the run at its next step: its foreground hook ends first, the overlay and its record stand together, the extension line stays unwritten, and a rerun finishes it', async () => {
    const sb = stage('posix', 'held-feature-term');
    const p = newPkg(sb, 'pkg-term');
    addModule(p, 'term');
    put(join(p, '.contexture/extensions/modules/term/install'), '#!/bin/sh\necho $$ > "$CTX_ROOT/term.pid"\nsleep 2\n', 0o755);
    declareHook(p, 'term', 'install', 'sh {module}/install');
    writeManifest(p, '1.0.0', ['sh']);
    const run = launch(CTX, ['extension', 'install', p], { cwd: sb, input: null, timeout: 120_000 });
    let hook = 0;
    const hookAtExit = new Promise<boolean>((done) => run.child.on('exit', () => done(hook > 0 && alive(hook))));
    hook = await waitFor(join(sb, 'term.pid'));
    run.signal('SIGTERM');
    expect(await hookAtExit).toBe(false);
    const r = await run.result;
    expect(r.code).toBe(143);
    expect(r.stdout).toContain('extension install: preview of pkg-term');
    const recorded = recordText(sb, 'pkg-term').split('\n').filter((l) => l.startsWith('file ')).map((l) => l.split(/\s+/)[3]).sort();
    const tree = extPath(sb, 'modules/term');
    const onDisk = (readdirSync(tree, { recursive: true }) as string[]).filter((f) => statSync(join(tree, f)).isFile()).map((f) => `.contexture/extensions/modules/term/${f}`).sort();
    expect(recorded).toEqual(onDisk);
    const config = (): string => (existsSync(join(sb, '.contexture/config')) ? readFileSync(join(sb, '.contexture/config'), 'utf8') : '');
    expect(config()).not.toContain('extension.pkg-term');
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('pkg-install.'))).toEqual([]);
    const again = await ctx(sb, ['extension', 'install', p]);
    expect(again.code, again.stderr).toBe(0);
    expect(config()).toMatch(/^extension\.pkg-term: /m);
  });
});
