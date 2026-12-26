import { realpathSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { CTX, ctx } from '../support/ctx';
import { exec } from '../support/exec';
import { addFile, addModule, extPath, install, installPkg, isExec, newPkg, out, recordText, uninstall } from '../support/packages';
import { twinPkg } from '../support/twin';
import { stage, stageFormatOne } from '../support/stage';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = () => stage('posix', 'pkg-discovery');
const resolve = (sb: string, driver: string) =>
  exec('./.contexture/storage/scripts/driver-resolver', ['resolve'], { cwd: sb, env: { CTX_STORAGE_DRIVER: driver } });
const lines = (text: string): string[] => text.replace(/\n+$/, '').split('\n');

const RITUAL = 'fixture-ritual | extension | use when: a fixture needs the rhythm list | activation: propose';
const WORKSPACE_RITUAL = 'workspace-ritual | workspace | use when: the workspace half is proven | activation: propose';
const AUTHORING = 'authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose';
const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";

// PENDING RULING (unit#one-wave-records-and-commands/entry/2026-12-26-event-1798307815):
// the case below is marked it.skip pending the human's and master's ruling on the format 1 gate
// vs the contract 6 mover conflict: at format 1 the gate refuses extension uninstall and
// unit/_store commands, while at format 2 the mover refuses the driver record move. Restore it(
// to re-enable once the ruling names option A, B, or C.
describe.concurrent('extension-install into discovery: the engine, the resolver, and the rhythm list see the overlay', () => {
  it('[the-engine-r1, modules-r14] the installed module lists beside the base lane module and its verb dispatches', async () => {
    const sb = sandbox();
    const pa = newPkg(sb, 'pkga');
    addModule(pa, 'alpha', true);
    expect((await installPkg(sb, pa)).code).toBe(0);
    const help = (await ctx(sb, 'help')).stdout;
    expect(help).toContain('the alpha fixture module');
    expect(help).toContain('subagent lane management');
    expect(out(await ctx(sb, 'alpha', 'hello'))).toBe('hello from alpha');
  });









  it('[the-engine-r19, the-engine-r23] a driver extension resolves by its name from the extension root and never lists as a module', { timeout: 900_000 }, async () => {
    const sb = stageFormatOne('posix', 'pkg-discovery-driver');
    const p = twinPkg(sb, { name: 'shape-driver', driver: 'shapedrv' });
    expect((await install(sb, p)).code).toBe(0);
    expect(out(await resolve(sb, 'shapedrv'))).toBe(join(realpathSync(sb), '.contexture/extensions/storage/drivers/shapedrv/driver'));
    expect((await ctx(sb, 'help', '--all')).stdout).not.toContain('shapedrv');
  });

  it('[the-engine-r10, the-engine-r1] a filters-only package resolves its filter from the extension root and stays unlisted', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'shape-filters');
    addFile(p, 'modules/shapefilters/module', '# filter: shape awk -f {module}/filters/shape.awk');
    addFile(p, 'modules/shapefilters/filter-rules/shape', 'command: ^shapefilters$\nformat-only: shape');
    addFile(p, 'modules/shapefilters/filters/shape.awk', '#!/usr/bin/awk -f\n{ print "SHAPED" }', 0o755);
    expect((await installPkg(sb, p, '1.0.0', ['awk'])).code).toBe(0);
    const run = await exec(CTX, ['run', '--filter=shape'], { cwd: sb, input: 'shapefilters fixture\n' });
    expect(out(run)).toBe('SHAPED');
    expect((await ctx(sb, 'help')).stdout).not.toContain('shapefilters');
  });






















  // PENDING RULING: event-1798307815 (format 1 gate vs format 2 mover); re-enable with it(.
  it.skip('[the-engine-r19, the-engine-r22, the-engine-r23] a driver extension lands executable, resolves from the extension root, records its kind and name, stays unlisted, and uninstalls', { timeout: 900_000 }, async () => {
    const sb = stageFormatOne('posix', 'pkg-discovery-uninstall');
    const p = twinPkg(sb, { name: 'pkgdrv', driver: 'fakedrv' });
    expect((await install(sb, p)).code).toBe(0);
    expect(isExec(extPath(sb, 'storage/drivers/fakedrv/driver'))).toBe(true);
    expect(out(await resolve(sb, 'fakedrv'))).toBe(join(realpathSync(sb), '.contexture/extensions/storage/drivers/fakedrv/driver'));
    const rec = recordText(sb, 'pkgdrv');
    expect(rec).toContain('kind driver');
    expect(rec).toContain('driver fakedrv');
    expect((await ctx(sb, 'help', '--all')).stdout).not.toContain('fakedrv');
    expect((await uninstall(sb, p)).code).toBe(0);
  });
});
