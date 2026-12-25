import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { addFile, addModule, extPath, installPkg, newPkg, recordPath, uninstall } from '../support/packages';
import { stage } from '../support/stage';


const sandbox = () => stage('posix', 'pkg-uninstall');

const FORGE = `
entry() { printf 'file %s %s %s\\n' "$(ls -ld "$1" | awk '{print $1}' | cut -c2-10)" "$(cksum < "$1" | awk '{print $1 ":" $2}')" "$2"; }
state=.contexture/extensions/.state
printf 'keep me\\n' > victim
printf 'package other\\n' > "$state/other.files"
printf 'keep me too\\n' > .contexture/victim2
{
  entry victim victim
  entry "$state/other.files" .contexture/extensions/.state/other.files
  entry .contexture/victim2 .contexture/extensions/../victim2
} >> "$state/pkgu.files"
`;

describe.concurrent('extension-uninstall: the removal and the changed-file preservation', () => {


























  it('[the-engine-r22, modules-r15] a preserved stale file of an upgrade survives the extension uninstall while the record and the module folder go', async () => {
    const sb = sandbox();
    const pa = newPkg(sb, 'pkga');
    addModule(pa, 'alpha', true);
    addFile(pa, 'rhythms/keep.md', '@rhythm keep\n  use when: the kept fixture\n  activation: propose\n  1. GO: go');
    expect((await installPkg(sb, pa)).code).toBe(0);
    writeFileSync(extPath(sb, 'rhythms/keep.md'), 'locally edited\n');
    rmSync(join(pa, '.contexture/extensions/rhythms/keep.md'));
    expect((await installPkg(sb, pa)).code).toBe(0);
    expect((await uninstall(sb, pa, '--delete-data')).code).toBe(0);
    expect(readFileSync(extPath(sb, 'rhythms/keep.md'), 'utf8')).toBe('locally edited\n');
    expect(existsSync(recordPath(sb, 'pkga'))).toBe(false);
    expect(existsSync(extPath(sb, 'modules/alpha'))).toBe(false);
  });
});
