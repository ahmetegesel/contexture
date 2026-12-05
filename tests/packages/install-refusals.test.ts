import { cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec } from '../support/exec';
import { addFile, addModule, extPath, install, installPkg, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = () => stage('posix', 'pkg-refuse');
const manifestText = (lines: readonly string[]): string => lines.map((l) => `# ${l}\n`).join('');

describe.concurrent('extension-install: the manifest refusals at install', () => {
  it('[the-engine-r23, modules-r16] an extension without a manifest refuses rc1 naming it', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-nomanifest');
    addModule(p, 'nomf');
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('no extension manifest');
  });

  it('[the-engine-r23, modules-r16] a manifest with requires refuses rc1 naming the rule', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-badmanifest');
    addModule(p, 'badmf');
    writeFileSync(join(p, 'manifest'), manifestText(['summary: x', 'version: 1.0.0', 'kind: feature', 'part: module modules/badmf', 'requires: base>=1']));
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('requires is reserved and refused');
  });

  it('[the-engine-r23, modules-r16, modules-r15] a payload path outside the declared parts refuses rc1 naming it', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-uncovered');
    addModule(p, 'covered');
    writeManifest(p);
    addFile(p, 'extra/x', 'x');
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('payload path outside the declared parts');
  });

  it('[the-engine-r23, modules-r16, modules-r15] a declared part that is absent refuses rc1 naming it', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-missingpart');
    addModule(p, 'missingpart');
    writeFileSync(join(p, 'manifest'), manifestText(['summary: missing part fixture', 'version: 1.0.0', 'kind: feature', 'part: module modules/missingpart', 'part: rhythms rhythms']));
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('declared part is missing: rhythms rhythms');
  });

  it('[the-engine-r23, modules-r16, modules-r15] a module folder not declared as a module part refuses rc1 naming it', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-nomoduledecl');
    addModule(p, 'undeclared');
    writeFileSync(join(p, 'manifest'), manifestText(['summary: undeclared module fixture', 'version: 1.0.0', 'kind: feature', 'part: filters modules/undeclared']));
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('is not declared as a module part');
  });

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
  it('[modules-r15, the-engine-r22] a core path refuses rc1 and writes nothing there', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgcore');
    addFile(p, 'rhythms/core.md', 'the core-path fixture rhythm');
    put(join(p, '.contexture/modules/x/module'), '# summary: x\n');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('core path refused');
    expect(existsSync(join(sb, '.contexture/modules/x'))).toBe(false);
  });

  it.each([
    ['the record root', 'units', 'u/state.md'],
    ['the law sources', 'laws', 'planted.md'],
  ])('[modules-r15, the-engine-r22] an extension carrying %s refuses rc1 as a core path and writes nothing there', async (_, folder, file) => {
    const sb = sandbox();
    const p = newPkg(sb, `pkg-${folder}`);
    addFile(p, 'rhythms/core.md', 'the core-path fixture rhythm');
    put(join(p, '.contexture', folder, file), 'x\n');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`core path refused: '${folder}' is part of the workspace (an extension overlays the extension root only)`);
    expect(existsSync(join(sb, '.contexture', folder, file))).toBe(false);
  });

  it('[modules-r15, the-engine-r22] a path outside the extension root refuses rc1', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgout');
    addFile(p, 'rhythms/out.md', 'the outside-path fixture rhythm');
    put(join(p, '.contexture/other/x'), 'x\n');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('outside the extension root');
  });

  it('[modules-r15, the-engine-r22] an existing non-recorded file refuses rc1 and keeps its bytes', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgex');
    addFile(p, 'rhythms/taken.md', 'the extension rhythm');
    put(extPath(sb, 'rhythms/taken.md'), 'the workspace rhythm\n');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("existing non-recorded file 'rhythms/taken.md' in the extension root (uninstall or remove it first)");
    expect(r.stderr).not.toContain('.contexture/');
    expect(readFileSync(extPath(sb, 'rhythms/taken.md'), 'utf8')).toBe('the workspace rhythm\n');
  });

  it("[modules-r15, the-engine-r22] another extension's file refuses rc1 naming the recording package and keeps its bytes", async () => {
    const sb = sandbox();
    const one = newPkg(sb, 'pkgshared1');
    addFile(one, 'rhythms/shared.md', 'from extension one');
    expect((await installPkg(sb, one)).code).toBe(0);
    const two = newPkg(sb, 'pkgshared2');
    addFile(two, 'rhythms/shared.md', 'from extension two');
    const r = await installPkg(sb, two);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("another extension's file 'rhythms/shared.md' in the extension root (recorded by pkgshared1)");
    expect(r.stderr).not.toContain('.contexture/');
    expect(readFileSync(extPath(sb, 'rhythms/shared.md'), 'utf8')).toBe('from extension one\n');
  });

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

  it('[modules-r15] a module name clash with a workspace module installs as <extension>-<module>', async () => {
    const sb = sandbox();
    put(join(sb, '.contexture/modules/wsmod/module'), '# summary: a workspace fixture module\n');
    const p = newPkg(sb, 'pkgws');
    addModule(p, 'wsmod');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    expect(r.stdout).toContain("installed module 'wsmod' as 'pkgws-wsmod'");
    expect(existsSync(extPath(sb, 'modules/pkgws-wsmod/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'modules/wsmod'))).toBe(false);
  });

  it('[modules-r15] the automatic name lands on the extension line, and a fresh clone reproduces it with a bare install', async () => {
    const sb = sandbox();
    put(join(sb, '.contexture/modules/docs/module'), '# summary: a workspace docs fixture\n');
    const p = newPkg(sb, 'pkgdocs');
    addModule(p, 'docs');
    expect((await installPkg(sb, p)).code).toBe(0);
    const declared = readFileSync(join(sb, '.contexture/config'), 'utf8').split('\n').find((l) => l.startsWith('extension.pkgdocs:'))!;
    expect(declared).toBe('extension.pkgdocs: ./catalog/pkgdocs --as=docs=pkgdocs-docs');
    const clone = stage('posix', 'pkg-clone');
    put(join(clone, '.contexture/modules/docs/module'), '# summary: a workspace docs fixture\n');
    cpSync(p, join(clone, 'catalog/pkgdocs'), { recursive: true });
    put(join(clone, '.contexture/config'), `${declared}\n`);
    const bare = await exec(CTX, ['extension', 'install'], { cwd: clone });
    expect(bare.code).toBe(0);
    expect(bare.stderr).not.toMatch(/error|refus/);
    expect(existsSync(extPath(clone, 'modules/pkgdocs-docs/module'))).toBe(true);
    expect(recordText(clone, 'pkgdocs')).toMatch(/^module pkgdocs-docs docs$/m);
  });

  it('[modules-r15] a bare install takes an automatic clash name onto an extension line that lacked --as', async () => {
    const sb = sandbox();
    put(join(sb, '.contexture/modules/docs/module'), '# summary: a workspace docs fixture\n');
    const p = newPkg(sb, 'pkgdocs');
    addModule(p, 'docs');
    writeManifest(p);
    put(join(sb, '.contexture/config'), 'extension.pkgdocs: ./catalog/pkgdocs\n');
    const r = await exec(CTX, ['extension', 'install'], { cwd: sb });
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    expect(existsSync(extPath(sb, 'modules/pkgdocs-docs/module'))).toBe(true);
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('extension.pkgdocs: ./catalog/pkgdocs --as=docs=pkgdocs-docs');
  });

  it('[modules-r15, container-part] the automatic rename reaches module folders alone, never another part', async () => {
    const sb = sandbox();
    put(join(sb, '.contexture/modules/docs/module'), '# summary: a workspace docs fixture\n');
    const p = newPkg(sb, 'pkgparts');
    addModule(p, 'docs');
    addFile(p, 'rhythms/docs.md', 'the extension rhythm');
    addFile(p, 'rhythms/docs', 'the extension rhythm named exactly after the module');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/pkgparts-docs/module'))).toBe(true);
    expect(readFileSync(extPath(sb, 'rhythms/docs.md'), 'utf8')).toBe('the extension rhythm\n');
    expect(readFileSync(extPath(sb, 'rhythms/docs'), 'utf8')).toBe('the extension rhythm named exactly after the module\n');
  });

  it('[modules-r15] a clashing module whose automatic name breaks the module name rule refuses naming --as', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'PkgUpper');
    addModule(p, 'unit');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("module name 'unit' is taken, and 'PkgUpper-unit' breaks the module name rule");
    expect(r.stderr).toContain('--as=unit=<name>');
    expect(existsSync(recordPath(sb, 'PkgUpper'))).toBe(false);
  });

  it('[modules-r15] a clashing module whose automatic name is taken refuses naming --as', async () => {
    const sb = sandbox();
    put(join(sb, '.contexture/modules/pkgtaken-unit/module'), '# summary: the automatic name holder\n');
    const p = newPkg(sb, 'pkgtaken');
    addModule(p, 'unit');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("module name 'unit' is taken, and so is 'pkgtaken-unit' (install it under another name: --as=unit=<name>)");
    expect(existsSync(recordPath(sb, 'pkgtaken'))).toBe(false);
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

  it('[modules-r15, modules-r10] the installer reads no namespace: two package modules with data files install, each module\'s namespace its own name', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgtwodata');
    addModule(p, 'one', true);
    addModule(p, 'two', true);
    const r = await installPkg(sb, p);
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/namespace/);
    expect(existsSync(join(sb, '.contexture/extensions/modules/one/data'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/extensions/modules/two/data'))).toBe(true);
    const listing = await exec('.contexture/storage/scripts/store-data', ['--list'], { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });
    expect([listing.code, listing.stderr]).toEqual([0, '']);
    expect(listing.stdout).toMatch(/^one\tone$/m);
    expect(listing.stdout).toMatch(/^two\ttwo$/m);
  });

  it.each(['Upper', 'camelCase', '_lead', '-dash', '_hooks'])('[modules-r15, modules-r1] a module named %s refuses rc1 with the module name rule, nothing written', async (name) => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgupper');
    addModule(p, name);
    const r = await installPkg(sb, p);
    expect([r.code, r.stderr]).toEqual([1, `extension-install: malformed module name '${name}': a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit\n`]);
    expect(existsSync(join(sb, '.contexture/extensions/.state/pkgupper.files'))).toBe(false);
  });

  it('[modules-r15] a malformed module manifest refuses rc1 naming the module', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgmalformed');
    put(join(p, '.contexture/extensions/modules/bad/module'), '# summary: a malformed manifest\n# requires: base>=1.0.0\n');
    put(join(p, '.contexture/extensions/modules/bad/scripts/x'), '#!/bin/sh\necho x\n');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("malformed module 'bad'");
  });
});

describe.concurrent('extension-install: the one driver name ahead of the extension root is posix (N16)', () => {
  it('N16 [modules-r15]: a driver named posix refuses rc1 naming the core posix driver and writes nothing', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgdriver');
    addFile(p, 'storage/drivers/posix/driver', '#!/bin/sh\nexit 0', 0o755);
    const before = treeState(extPath(sb));
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("driver name 'posix' collides with the core posix driver");
    expect(treeState(extPath(sb))).toBe(before);
  });

  it('N16 [modules-r15, the-engine-r19]: a driver of the same name in a retired place (the storage core, the workspace drivers, a module) stands ahead of nothing, so the driver extension installs', { timeout: 900_000 }, async () => {
    const sb = sandbox();
    for (const ahead of ['.contexture/storage/drivers/fakedrv/driver', '.contexture/drivers/fakedrv/driver', '.contexture/modules/m/drivers/fakedrv']) put(join(sb, ahead), '#!/bin/sh\nexit 0\n', 0o755);
    const p = twinPkg(sb, { name: 'pkgahead', driver: 'fakedrv' });
    expect((await install(sb, p)).code).toBe(0);
  });
});
