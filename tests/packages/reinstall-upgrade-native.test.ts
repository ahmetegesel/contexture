import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { ctx } from '../support/ctx';
import { addFile, addModule, extPath, installPkg, newPkg, out, recordText } from '../support/packages';
import { stage } from '../support/stage';


async function installed(): Promise<{ sb: string; pa: string }> {
  const sb = stage('posix', 'pkg-upgrade');
  const pa = newPkg(sb, 'pkga');
  addModule(pa, 'alpha', true);
  addFile(pa, 'rhythms/alpha.md', '@rhythm alpha\n  use when: the alpha fixture\n  activation: propose\n  1. GO: go');
  expect((await installPkg(sb, pa)).code).toBe(0);
  return { sb, pa };
}

describe.concurrent('extension-install: the re-install is an update', () => {


















  it('[the-engine-r22, modules-r15] a re-install that drops a changed file preserves it, reports it, and keeps it recorded', async () => {
    const { sb, pa } = await installed();
    addFile(pa, 'rhythms/keep.md', '@rhythm keep\n  use when: the kept fixture\n  activation: propose\n  1. GO: go');
    expect((await installPkg(sb, pa)).code).toBe(0);
    writeFileSync(extPath(sb, 'rhythms/keep.md'), 'locally edited\n');
    rmSync(join(pa, '.contexture/extensions/rhythms/keep.md'));
    const r = await installPkg(sb, pa);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('preserved .contexture/extensions/rhythms/keep.md');
    expect(readFileSync(extPath(sb, 'rhythms/keep.md'), 'utf8')).toBe('locally edited\n');
    expect(recordText(sb, 'pkga')).toContain('rhythms/keep.md');
  });

  it('[the-engine-r22, modules-r15] an upgrade dropping a whole module prunes its emptied folders, so a later re-add installs and dispatches', async () => {
    const { sb, pa } = await installed();
    addModule(pa, 'gamma');
    expect((await installPkg(sb, pa)).code).toBe(0);
    rmSync(join(pa, '.contexture/extensions/modules/gamma'), { recursive: true });
    expect((await installPkg(sb, pa)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/gamma'))).toBe(false);
    addModule(pa, 'gamma');
    expect((await installPkg(sb, pa)).code).toBe(0);
    expect(out(await ctx(sb, 'gamma', 'hello'))).toBe('hello from gamma');
  });
});
