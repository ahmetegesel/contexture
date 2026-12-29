import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec } from '../support/exec';
import { addFile, addModule, extPath, install, installPkg, newPkg, recordText, writeManifest } from '../support/packages';
import { stage, stageFormatOne } from '../support/stage';
import { put, treeState } from '../support/tree';
import { twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = () => stage('posix', 'pkg-refuse');
const manifestText = (lines: readonly string[]): string => lines.map((l) => `# ${l}\n`).join('');

describe.concurrent('extension-install: the manifest refusals at install', () => {


















































  it('[the-engine-r23, modules-r16, modules-r15] a feature extension carrying a driver path refuses rc1 naming the mismatch', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-featuredriver');
    addFile(p, 'storage/drivers/hidden/driver', '#!/bin/sh\nexit 0', 0o755);
    writeFileSync(join(p, 'manifest'), manifestText(['summary: feature with a driver path', 'version: 1.0.0', 'kind: feature', 'part: laws storage/drivers/hidden/driver']));
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('a feature extension carries no driver part');
  });
});

describe.concurrent('extension-install: the collision classes', () => {





























































  it.each([
    ['the unit builtin', 'pkgbuiltin', 'unit'],
    ['the lane builtin', 'pkgbuiltinlane', 'lane'],
    ['the rhythm builtin', 'pkgbuiltinrhythm', 'rhythm'],
    ['the store builtin', 'pkgbuiltinstore', 'store'],
    ['a reserved name', 'pkgreserved', 'refresh'],
    ['the compose builtin', 'pkgcompose', 'compose'],
    ['the extension builtin', 'pkgpackage', 'extension'],
  ])('[modules-r15, modules-r14] a module named after %s installs as <extension>-<module>, saying the name', async (_label, pkg, module) => {
    const sb = sandbox();
    const p = newPkg(sb, pkg);
    addModule(p, module, true);
    const r = await installPkg(sb, p);
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    expect(r.stdout).toContain(`installed module '${module}' as '${pkg}-${module}'`);
    expect(existsSync(extPath(sb, `modules/${pkg}-${module}/scripts/hello`))).toBe(true);
    expect(recordText(sb, pkg)).toMatch(new RegExp(`^module ${pkg}-${module} ${module}$`, 'm'));
    const alias = await exec(CTX, [`${pkg}-${module}`, 'hello'], { cwd: sb });
    expect(alias.stdout).toBe(`hello from ${module}\n`);
    const listing = await exec('.contexture/storage/scripts/store-data', ['--list'], { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });
    expect(listing.stdout).toMatch(new RegExp(`^${pkg}-${module}\\t${pkg}-${module}$`, 'm'));
  });


















































































  it('[modules-r4] identical filter patterns across installed filters warn at install, naming both and the setting', async () => {
    const sb = sandbox();
    const filterPkg = (name: string, module: string): string => {
      const p = newPkg(sb, name);
      const dir = join(p, '.contexture/extensions/modules', module);
      put(join(dir, 'module'), `# summary: the ${module} filter fixture\n# version: 1.0.0\n# filter: shared awk -f {module}/filters/shared.awk\n# description:\n# A filter-only fixture module.\n`);
      put(join(dir, 'filters/shared.awk'), '#!/usr/bin/awk -f\n{ print "SHARED" }\n', 0o755);
      put(join(dir, 'filter-rules/shared'), 'command: ^same$\n');
      writeManifest(p);
      return p;
    };
    expect((await installPkg(sb, filterPkg('pkgf1', 'f1'), '1.0.0', ['awk'])).code).toBe(0);
    const second = await installPkg(sb, filterPkg('pkgf2', 'f2'), '1.0.0', ['awk']);
    expect(second.code).toBe(0);
    expect(second.stderr).toContain("warning: filters 'f1/shared' and 'f2/shared' both claim '^same$'; run.filter-prefer settles which serves");
  });



































});

// OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off
// until the storage move is reworked; the two driver name cases below stay skipped and wait with
// that rework. Their installs refuse up front at either record format and a format 2 uninstall
// refuses before the freeze; restore it( once the storage move's rework lands.
describe.concurrent('extension-install: the one driver name ahead of the extension root is posix (N16)', () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('N16 [modules-r15]: a driver named posix refuses rc1 naming the core posix driver and writes nothing', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgdriver');
    addFile(p, 'storage/drivers/posix/driver', '#!/bin/sh\nexit 0', 0o755);
    const before = treeState(extPath(sb));
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("driver name 'posix' collides with the core posix driver");
    expect(treeState(extPath(sb))).toBe(before);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('N16 [modules-r15, the-engine-r19]: a driver of the same name in a retired place (the storage core, the workspace drivers, a module) stands ahead of nothing, so the driver extension installs', { timeout: 900_000 }, async () => {
    const sb = stageFormatOne('posix', 'pkg-refuse-driver');
    for (const ahead of ['.contexture/storage/drivers/fakedrv/driver', '.contexture/drivers/fakedrv/driver', '.contexture/modules/m/drivers/fakedrv']) put(join(sb, ahead), '#!/bin/sh\nexit 0\n', 0o755);
    const p = twinPkg(sb, { name: 'pkgahead', driver: 'fakedrv' });
    expect((await install(sb, p)).code).toBe(0);
  });
});
