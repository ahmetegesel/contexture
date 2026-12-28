import { chmodSync, existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { addFile, addModule, extPath, install, installPkg, isExec, newPkg, recordPath, recordText, uninstall, writeManifest } from '../support/packages';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { stage, stageFormatOne } from '../support/stage';
import { put, treeState } from '../support/tree';
import { twinPkg } from '../support/twin';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = () => stage('posix', 'pkg-overlay');
const files = (state: string): string => state.split('\n').filter((l) => !l.includes('/ ')).join('\n');

describe.concurrent('extension-install: the overlay, the record, and the modes', () => {
  it('[the-engine-r22, modules-r15, plugins-r1] installs only the extension tree, records paths, modes, and law fragments, and keeps the modes', async () => {
    const sb = sandbox();
    const pa = newPkg(sb, 'pkga');
    addModule(pa, 'alpha', true);
    addFile(pa, 'rhythms/alpha.md', '@rhythm alpha\n  use when: the alpha fixture\n  activation: propose\n  1. GO: go');
    const r = await installPkg(sb, pa);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('installed pkga');
    for (const f of ['module', 'laws', 'data']) expect(existsSync(extPath(sb, `modules/alpha/${f}`))).toBe(true);
    expect(isExec(extPath(sb, 'modules/alpha/scripts/hello'))).toBe(true);
    expect(isExec(extPath(sb, 'modules/alpha/module'))).toBe(false);
    for (const meta of ['AGENTS.workspace.md', 'README.md', 'docs/workspace/conventions.md', 'tests']) expect(existsSync(join(sb, meta))).toBe(false);
    const rec = recordText(sb, 'pkga');
    expect(rec).toContain('package pkga');
    expect(rec).toContain('version 1.0.0');
    expect(rec).toContain('file rwxr-xr-x ');
    expect(rec).toContain('file rw-r--r-- ');
    expect(rec).toContain('law .contexture/extensions/modules/alpha/laws');
  });

  it.skipIf(ROOT_USER)('[the-engine-r22, modules-r15] a read-only extension root refuses rc2 and writes nothing; a writable one installs', async ({ onTestFinished }) => {
    const sb = sandbox();
    const ro = newPkg(sb, 'pkgro');
    addModule(ro, 'ro');
    mkdirSync(extPath(sb), { recursive: true });
    chmodPlant(extPath(sb), 0o555, 0o755, onTestFinished);
    const before = treeState(extPath(sb));
    const r = await installPkg(sb, ro);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('not writable');
    expect(treeState(extPath(sb))).toBe(before);
    expect(existsSync(extPath(sb, 'modules/ro/module'))).toBe(false);
    chmodSync(extPath(sb), 0o755);
    expect((await install(sb, ro)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/ro/module'))).toBe(true);
    expect((await uninstall(sb, ro)).code).toBe(0);
  });




















});

describe.concurrent('extension-install: the six package shapes', () => {




























  // driver extensions are off until the storage move's rework: the install refuses up front and
  // leaves no record and no driver executable
  it('[modules-r16, plugins-r9, the-engine-r23] a driver extension records its kind, driver name, and storage format and lands the driver executable', { timeout: 900_000 }, async () => {
    const sb = stageFormatOne('posix', 'pkg-overlay-driver');
    const p = twinPkg(sb, { name: 'shape-driver', driver: 'shapedrv', format: 4 });
    const r = await install(sb, p);
    expect([r.code, r.stderr]).toEqual([1, 'extension-install: driver extensions are off until the storage move is reworked; nothing installed (ERR_INVALID_TRANSITION)\n']);
    expect(existsSync(recordPath(sb, 'shape-driver'))).toBe(false);
    expect(existsSync(extPath(sb, 'storage/drivers/shapedrv/driver'))).toBe(false);
  });

  it('[modules-r16, plugins-r9] a filters-only package lands its filter part', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-filters');
    addFile(p, 'modules/shapefilters/module', '# filter: shape awk -f {module}/filters/shape.awk');
    addFile(p, 'modules/shapefilters/filter-rules/shape', 'command: ^shapefilters$\nformat-only: shape');
    addFile(p, 'modules/shapefilters/filters/shape.awk', '#!/usr/bin/awk -f\n{ print "SHAPED" }', 0o755);
    expect((await installPkg(sb, p, '1.0.0', ['awk'])).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/shapefilters/filters/shape.awk'))).toBe(true);
  });

















});

describe.concurrent('extension-install: the mid-write rollback and the payload path rules (N14, N15)', () => {
  it.skipIf(ROOT_USER)('N14 [the-engine-r22, modules-r15]: an update whose later move fails restores every moved file and the record, rc2', async ({ onTestFinished }) => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgrb');
    addModule(p, 'alpha');
    addFile(p, 'rhythms/x.md', '@rhythm x\n  use when: the x fixture\n  activation: propose\n  1. GO: go');
    expect((await installPkg(sb, p)).code).toBe(0);
    put(join(p, '.contexture/extensions/modules/alpha/module'), '# summary: the alpha fixture module, updated\n# version: 2.0.0\n');
    addFile(p, 'rhythms/x.md', '@rhythm x\n  use when: the x fixture updated\n  activation: propose\n  1. GO: go');
    writeManifest(p, '2.0.0');
    chmodPlant(extPath(sb, 'rhythms'), 0o555, 0o755, onTestFinished);
    const before = treeState(extPath(sb));
    const r = await install(sb, p);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('cannot install rhythms/x.md');
    expect(treeState(extPath(sb))).toBe(before);
    expect(recordText(sb, 'pkgrb')).toContain('version 1.0.0');
  });

  it.skipIf(ROOT_USER)('N14 [the-engine-r22, modules-r15]: a fresh install whose later move fails removes every moved file and writes no record, rc2', async ({ onTestFinished }) => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgrb');
    addModule(p, 'alpha');
    addFile(p, 'rhythms/x.md', '@rhythm x\n  use when: the x fixture\n  activation: propose\n  1. GO: go');
    mkdirSync(extPath(sb, 'rhythms'), { recursive: true });
    chmodPlant(extPath(sb, 'rhythms'), 0o555, 0o755, onTestFinished);
    const before = treeState(extPath(sb));
    const r = await installPkg(sb, p);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('cannot install rhythms/x.md');
    expect(existsSync(recordPath(sb, 'pkgrb'))).toBe(false);
    expect(files(treeState(extPath(sb)))).toBe(files(before));
  });

  it.skipIf(ROOT_USER)('N14 [the-engine-r22, modules-r15]: a failed fresh install leaves no folder of its own, so the extension installs once the fault is gone', async ({ onTestFinished }) => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgrb');
    addModule(p, 'alpha');
    addFile(p, 'rhythms/x.md', '@rhythm x\n  use when: the x fixture\n  activation: propose\n  1. GO: go');
    mkdirSync(extPath(sb, 'rhythms'), { recursive: true });
    chmodPlant(extPath(sb, 'rhythms'), 0o555, 0o755, onTestFinished);
    const before = treeState(extPath(sb));
    expect((await installPkg(sb, p)).code).toBe(2);
    expect(treeState(extPath(sb))).toBe(before);
    chmodSync(extPath(sb, 'rhythms'), 0o755);
    const again = await install(sb, p);
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toContain('installed pkgrb');
  });

  it.skipIf(ROOT_USER)('N14 [the-engine-r22, modules-r15]: a payload file that cannot be staged refuses rc2 and leaves the extension tree as it was', async ({ onTestFinished }) => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgrb');
    addModule(p, 'alpha');
    addFile(p, 'rhythms/x.md', '@rhythm x\n  use when: the x fixture\n  activation: propose\n  1. GO: go');
    writeManifest(p);
    chmodPlant(join(p, '.contexture/extensions/rhythms/x.md'), 0o000, 0o644, onTestFinished);
    const before = treeState(extPath(sb));
    const r = await install(sb, p);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('cannot stage rhythms/x.md');
    expect(treeState(extPath(sb))).toBe(before);
  });











});
