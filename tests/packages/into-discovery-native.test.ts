import { existsSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { CTX, ctx } from '../support/ctx';
import { exec } from '../support/exec';
import { addFile, addModule, extPath, install, installPkg, isExec, newPkg, out, recordText, uninstall } from '../support/packages';
import { twinPkg } from '../support/twin';
import { stage } from '../support/stage';
import { put } from '../support/tree';


const sandbox = () => stage('posix', 'pkg-discovery');
const resolve = (sb: string, driver: string) =>
  exec('./.contexture/storage/scripts/driver-resolver', ['resolve'], { cwd: sb, env: { CTX_STORAGE_DRIVER: driver } });
const lines = (text: string): string[] => text.replace(/\n+$/, '').split('\n');

const RITUAL = 'fixture-ritual | extension | use when: a fixture needs the rhythm list | activation: propose';
const WORKSPACE_RITUAL = 'workspace-ritual | workspace | use when: the workspace half is proven | activation: propose';
const AUTHORING = 'authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose';
const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";

describe.concurrent('extension-install into discovery: the engine, the resolver, and the rhythm list see the overlay', () => {











  it('[the-engine-r1] a module-only package lists its module', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-module');
    addModule(p, 'shaped');
    expect((await installPkg(sb, p)).code).toBe(0);
    expect((await ctx(sb, 'help')).stdout).toContain('the shaped fixture module');
  });





















  it('[the-engine-r22, modules-r20] the rhythm list reads the extension root after the workspace, the law fragment is recorded, and the uninstall leaves the list', async () => {
    const sb = sandbox();
    const ri = newPkg(sb, 'pkgri');
    addModule(ri, 'rifixture');
    addFile(ri, 'rhythms/fixture-ritual.md', '@rhythm fixture-ritual\n  use when: a fixture needs the rhythm list\n  activation: propose\n  1. RITE: the fixture gate');
    expect((await installPkg(sb, ri)).code).toBe(0);
    const listed = await ctx(sb, 'rhythm', 'list');
    expect([listed.code, listed.stdout, listed.stderr]).toEqual([0, `${RITUAL}\n${AUTHORING}\n${SELECT}\n`, '']);
    const rec = recordText(sb, 'pkgri');
    expect(rec).toContain('law .contexture/extensions/modules/rifixture/laws');
    const law = rec.split('\n').find((l) => l.startsWith('law '))!.slice(4);
    expect(existsSync(join(sb, law))).toBe(true);
    expect(readFileSync(join(sb, law), 'utf8')).toContain('rifixture-law');
    put(join(sb, '.contexture/rhythms/workspace-ritual.md'), '@rhythm workspace-ritual\n  use when: the workspace half is proven\n  1. HALF: the workspace gate\n');
    const both = await ctx(sb, 'rhythm', 'list');
    expect([lines(both.stdout), both.stderr]).toEqual([[WORKSPACE_RITUAL, RITUAL, AUTHORING, SELECT], '']);
    rmSync(join(sb, '.contexture/rhythms'), { recursive: true });
    expect((await uninstall(sb, ri)).code).toBe(0);
    expect((await ctx(sb, 'rhythm', 'list')).stdout).toBe(`${AUTHORING}\n${SELECT}\n`);
  });













});
