import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { expect } from 'vitest';
import { ctx } from '../support/ctx';
import { FIXTURE_PLACE, RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { exitedPid } from '../support/locks';
import { CARGO_FILES, isCargoFile, NATIVE_BINARY, PLACED, placeNative, placedName } from '../support/native';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { DRIVERS, probeFts5, stage } from '../support/stage';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function files(dir: string, skip: string): string[] {
  return readdirSync(dir, { recursive: true, encoding: 'utf8' })
    .filter((f) => !f.startsWith(skip) && statSync(join(dir, f)).isFile())
    .sort();
}

describe('stage', () => {
  it('the stage holds exactly the tracked base/ payload with its executable modes, the native binary at each placed path, and no Rust source', async () => {
    const sb = stage();
    const tracked = await exec('git', ['ls-files', '-s', 'base'], { cwd: ROOT });
    expect(tracked.code, tracked.stderr).toBe(0);
    const shipped = tracked.stdout
      .trim()
      .split('\n')
      .map((l) => {
        const [meta, path] = l.split('\t');
        return { path: path!, exec: meta!.startsWith('100755') };
      })
      .filter((s) => !isCargoFile(s.path))
      .concat(PLACED.map((p) => ({ path: placedName(p), exec: true })))
      .concat([{ path: join('base', '.contexture', 'config'), exec: false }])
      .map((s) => ({ path: relative('base', s.path), exec: s.exec }))
      .sort((a, b) => (a.path < b.path ? -1 : 1));
    expect(CARGO_FILES.filter((c) => existsSync(join(sb, relative('base', c))))).toEqual([]);
    for (const p of PLACED) expect(readFileSync(join(sb, relative('base', placedName(p)))).equals(readFileSync(NATIVE_BINARY)), p).toBe(true);
    expect(shipped.length).toBeGreaterThan(0);
    expect(files(sb, join('.contexture', 'tmp'))).toEqual(shipped.map((s) => s.path));
    for (const s of shipped) {
      expect((statSync(join(sb, s.path)).mode & 0o111) !== 0, `${s.path} executable`).toBe(s.exec);
    }
  });

  it('the placement removes a copy a placement left when its process ended before the rename, and keeps a live placement\'s copy', () => {
    const root = sandbox('placing');
    const dest = join(root, placedName(PLACED[0]!));
    mkdirSync(dirname(dest), { recursive: true });
    const dead = `${dest}.placing-${exitedPid()}`;
    const live = `${dest}.placing-${process.ppid}`;
    const other = `${dest}.placing-x1`;
    for (const f of [dead, live, other]) writeFileSync(f, 'partial');
    placeNative(root);
    expect([existsSync(dead), existsSync(live), existsSync(other)]).toEqual([false, true, true]);
    for (const p of PLACED) expect(readFileSync(join(root, placedName(p))).equals(readFileSync(NATIVE_BINARY)), p).toBe(true);
  });

  for (const driver of DRIVERS) {
    describe(driver, () => {
      it(`[plugins-r4] the staged ctx bootstraps a unit, lists it, and names the ${driver} driver`, async () => {
        const sb = stage(driver);
        const boot = await ctx(sb, 'unit', 'bootstrap', 'probe-unit', 'staging probe');
        expect(boot.code, boot.stderr).toBe(0);
        const active = await ctx(sb, 'unit', 'list');
        expect(active.code, active.stderr).toBe(0);
        expect(active.stdout).toMatch(/^probe-unit$/m);
        const diag = await ctx(sb, 'unit', 'diagnose', '--json');
        expect(diag.code, diag.stderr).toBe(0);
        const resolved = JSON.parse(diag.stdout).driver;
        expect({ name: resolved.name, descriptor: resolved.descriptor.driver }).toEqual({ name: driver, descriptor: driver });
        expect({
          posix: existsSync(join(sb, RECORD_ROOT, 'probe-unit')),
          fixture: existsSync(join(sb, FIXTURE_PLACE, RECORD_ROOT, 'probe-unit')),
        }).toEqual({ posix: driver === 'posix', fixture: driver === 'fixture' });
      });
    });
  }

  it('[plugins-r3] the FTS5 probe reads absent where sqlite3 is not on PATH, so the code graph cases skip', () => {
    expect(probeFts5('/nonexistent')).toBe(false);
  });
});
