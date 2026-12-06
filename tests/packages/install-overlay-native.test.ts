import { chmodSync, existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { addFile, addModule, extPath, install, installPkg, isExec, newPkg, recordPath, recordText, uninstall, writeManifest } from '../support/packages';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { twinPkg } from '../support/twin';


const sandbox = () => stage('posix', 'pkg-overlay');
const files = (state: string): string => state.split('\n').filter((l) => !l.includes('/ ')).join('\n');

describe.concurrent('extension-install: the overlay, the record, and the modes', () => {


















  it('[the-engine-r22, modules-r15, plugins-r1] installs only the extension tree, records paths, modes, and law fragments, and keeps the modes', async () => {
    const sb = sandbox();
    const pa = newPkg(sb, 'pkga');
    addModule(pa, 'alpha', true);
    addFile(pa, 'rhythms/alpha.md', 'the alpha rhythm');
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
});

describe.concurrent('extension-install: the six package shapes', () => {
  it('[modules-r16, plugins-r9] a module-only feature extension installs and records its kind', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-module');
    addModule(p, 'shaped');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect(recordText(sb, 'shape-module')).toContain('kind feature');
  });

  it('[modules-r16, plugins-r9] a module, laws, and rhythms package lands its module and rhythm and no templates folder', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-docs');
    addModule(p, 'shapedocs');
    addFile(p, 'rhythms/shapedocs.md', 'a shaped rhythm');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/shapedocs/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'rhythms/shapedocs.md'))).toBe(true);
    expect(existsSync(extPath(sb, 'templates'))).toBe(false);
  });

  it('[modules-r16, plugins-r9, the-engine-r23] a driver extension records its kind, driver name, and storage format and lands the driver executable', { timeout: 900_000 }, async () => {
    const sb = sandbox();
    const p = twinPkg(sb, { name: 'shape-driver', driver: 'shapedrv', format: 4 });
    expect((await install(sb, p)).code).toBe(0);
    const rec = recordText(sb, 'shape-driver');
    expect(rec).toContain('kind driver\ndriver shapedrv\nformat 4\n');
    expect(isExec(extPath(sb, 'storage/drivers/shapedrv/driver'))).toBe(true);
  });











  it('[modules-r16, plugins-r9] a rhythms-only package lands its rhythm part', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-rhythms');
    addFile(p, 'rhythms/shaped-ritual.md', 'a shaped-only rhythm');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, 'rhythms/shaped-ritual.md'))).toBe(true);
  });

  it('[modules-r16, plugins-r9] a laws-only package lands and records its law fragment', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-laws');
    addFile(p, 'laws/shaped.law', '@append @laws\n  shaped-law: a shaped-only law');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, 'laws/shaped.law'))).toBe(true);
    expect(recordText(sb, 'shape-laws')).toContain('law .contexture/extensions/laws/shaped.law');
  });
});

describe.concurrent('extension-install: the mid-write rollback and the payload path rules (N14, N15)', () => {































































  it('N15 [modules-r15]: a payload path carrying a blank refuses rc1 and writes nothing', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgblank');
    addFile(p, 'rhythms/a b.md', 'a blank in the name');
    const before = treeState(extPath(sb));
    const r = await installPkg(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("malformed payload path 'rhythms/a b.md' (no blanks or control characters)");
    expect(treeState(extPath(sb))).toBe(before);
  });
});
