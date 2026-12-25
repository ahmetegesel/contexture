import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { addFile, addModule, extPath, install, installPkg, newPkg, recordText } from '../support/packages';
import { stage } from '../support/stage';
import { treeState } from '../support/tree';


const sandbox = () => stage('posix', 'pkg-overlay');
const files = (state: string): string => state.split('\n').filter((l) => !l.includes('/ ')).join('\n');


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
    addFile(p, 'rhythms/shapedocs.md', '@rhythm shapedocs\n  use when: the shaped docs fixture\n  activation: propose\n  1. GO: go');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/shapedocs/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'rhythms/shapedocs.md'))).toBe(true);
    expect(existsSync(extPath(sb, 'templates'))).toBe(false);
  });











  it('[modules-r16, plugins-r9] a rhythms-only package lands its rhythm part', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-rhythms');
    addFile(p, 'rhythms/shaped-ritual.md', '@rhythm shaped-ritual\n  use when: the shaped ritual fixture\n  activation: propose\n  1. GO: go');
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
