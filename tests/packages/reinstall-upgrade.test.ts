import { existsSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { ctx } from '../support/ctx';
import { addFile, addModule, extPath, installPkg, newPkg, out, recordText } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


async function installed(): Promise<{ sb: string; pa: string }> {
  const sb = stage('posix', 'pkg-upgrade');
  const pa = newPkg(sb, 'pkga');
  addModule(pa, 'alpha', true);
  addFile(pa, 'rhythms/alpha.md', '@rhythm alpha\n  use when: the alpha fixture\n  activation: propose\n  1. GO: go');
  expect((await installPkg(sb, pa)).code).toBe(0);
  return { sb, pa };
}

describe.concurrent('extension-install: the re-install is an update', () => {
  it('[the-engine-r22, modules-r15] an upgrade lands the new files, removes the stale unchanged one, and records the extension version and kind', async () => {
    const { sb, pa } = await installed();
    const alpha = join(pa, '.contexture/extensions/modules/alpha');
    put(join(alpha, 'module'), '# summary: the alpha fixture module, updated\n# version: 9.9.9\n# command: bye scripts/bye\n# description:\n# The updated fixture module.\n');
    put(join(alpha, 'scripts/bye'), '#!/bin/sh\necho "bye from alpha"\n', 0o755);
    rmSync(join(pa, '.contexture/extensions/rhythms/alpha.md'));
    addFile(pa, 'rhythms/beta.md', '@rhythm beta\n  use when: the beta fixture\n  activation: propose\n  1. GO: go');
    expect((await installPkg(sb, pa, '1.1.0')).code).toBe(0);
    expect((await ctx(sb, 'help')).stdout).toContain('the alpha fixture module, updated');
    expect(out(await ctx(sb, 'alpha', 'bye'))).toBe('bye from alpha');
    expect(existsSync(extPath(sb, 'rhythms/alpha.md'))).toBe(false);
    expect(existsSync(extPath(sb, 'rhythms/beta.md'))).toBe(true);
    const rec = recordText(sb, 'pkga');
    expect(rec).toContain('version 1.1.0');
    expect(rec).toContain('kind feature');
    expect(rec).not.toContain('rhythms/alpha.md');
  });

























});
