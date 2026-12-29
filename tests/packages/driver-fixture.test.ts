import { cpSync, existsSync, readFileSync, readdirSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { expect } from 'vitest';
import { CTX, ctx } from '../support/ctx';
import { FIXTURE_PLACE } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { extPath, fixtureCopy, isExec, out, recordText, writeManifest } from '../support/packages';
import { posixOnly } from '../support/posix';
import { FIXTURE_PACKAGE, stage, stageFormatOne } from '../support/stage';
import { put, treeState } from '../support/tree';
import { twinPkg } from '../support/twin';

// the fixture's cases assert the mode bits an installed program carries and run the installed
// part by its extensionless path, so the file is POSIX-only on the hosted Windows rows
const { describe, it } = posixOnly('modes');


const SLOW = { timeout: 1_200_000 };
const run = (sb: string, args: readonly string[]): Promise<Run> => exec(CTX, args, { cwd: sb, timeout: 600_000 });
const scan = async (sb: string, driver: string, ns: string): Promise<string> =>
  (await exec('./.contexture/storage/scripts/driver-resolver', [`--driver=${driver}`, 'store.scan', ns], { cwd: sb, env: { CTX_ROOT: sb } })).stdout;
const conf = (sb: string): string => (existsSync(join(sb, '.contexture/config')) ? readFileSync(join(sb, '.contexture/config'), 'utf8').replace(/^record\.format: 1\n/, '') : '');
const tree = (sb: string): string => treeState(sb).split('\n').filter((l) => !l.startsWith('.contexture/tmp') && !l.startsWith('extensions/')).join('\n');
const PART = join(FIXTURE_PACKAGE, '.contexture/extensions/storage/drivers/fixture');
const pkgv = async (field: string): Promise<string> => out(await ctx(stage('posix', 'fixture-manifest'), '_package', join(FIXTURE_PACKAGE, 'manifest'), field));

async function seeded(label: string): Promise<string> {
  const sb = stageFormatOne('posix', label);
  fixtureCopy(sb);
  for (const key of ['demo/state', 'demo/backlog', 'demo/knowledge', 'demo/journal']) {
    const r = await exec('./.contexture/storage/scripts/driver-resolver', ['store.put', 'unit', key], { cwd: sb, input: `${key} seeded\n`, env: { CTX_ROOT: sb } });
    expect(r.code, r.stderr).toBe(0);
  }
  return sb;
}

// OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off
// until the storage move is reworked; the 3 cases below stay skipped and wait with that rework.
// Their installs refuse up front at either record format and a format 2 uninstall refuses before
// the freeze; restore it( once the storage move's rework lands. The driver prepare case below
// waits with them; the install refusal itself is proven by its direct test and the outside case
// at each record format.
describe('the fixture driver extension moves the record through the driver extension lifecycle', { concurrent: true }, () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, plugins-r9] an install over a seeded record moves it below the fixture\'s place byte equal and its uninstall moves it back, the finish hook backing the place up under the run\'s stamp', SLOW, async () => {
    const sb = await seeded('fixture-life');
    const before = await scan(sb, 'posix', 'unit');
    const r = await run(sb, ['extension', 'install', 'storage-fixture', '--delete-old']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('unit: 4 keys copied, dumps equal\n');
    expect(conf(sb)).toMatch(/^storage\.driver: fixture$/m);
    expect(existsSync(join(sb, FIXTURE_PLACE))).toBe(true);
    expect(await scan(sb, 'fixture', 'unit')).toBe(before);
    expect(JSON.parse(await scan(sb, 'posix', 'unit')).items).toEqual([]);
    const u = await run(sb, ['extension', 'uninstall', 'storage-fixture', '--backup-old']);
    expect(u.code, u.stderr).toBe(0);
    const stamp = /the 'fixture' driver's own storage, the old copy, moved into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+)\n/.exec(u.stdout)?.[1];
    expect(stamp, u.stdout).toBeDefined();
    expect(await scan(sb, 'posix', 'unit')).toBe(before);
    expect(existsSync(join(sb, FIXTURE_PLACE))).toBe(false);
    expect(readdirSync(join(sb, `.contexture/backups/move-${stamp}/@fixture`))).toContain(basename(FIXTURE_PLACE));
    expect(conf(sb)).not.toMatch(/storage\.driver/);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[CONTAINER_PART, the-engine-r17] a driver extension declares its container after the move, owned and readable through the driver', SLOW, async () => {
    const sb = stage('posix', 'fixture-container');
    const p = join(sb, 'extensions/storage-fixture');
    fixtureCopy(sb);
    put(join(p, 'containers/notes'), 'description: "the fixture notes"\nminting: "generated"\nfields: "text: required line"\n');
    writeManifest(p, '1.0.0', [], [], [['fixture_notes', 'containers/notes']]);
    const r = await run(sb, ['extension', 'install', 'storage-fixture']);
    expect(r.code, r.stderr).toBe(0);
    const got = await run(sb, ['store', 'get', 'containers/fixture_notes']);
    expect([got.code, got.stdout]).toEqual([0, 'description: "the fixture notes"\nminting: "generated"\nfields: "text: required line"\nowner: "storage-fixture"\n']);
    expect(recordText(sb, 'storage-fixture')).toMatch(/^container fixture_notes fixture_notes$/m);
    expect(conf(sb)).toMatch(/^storage\.driver: fixture$/m);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17] the prepare hook refuses a store already at the place, an absent folder above it, and a place outside the workspace, writing nothing', SLOW, async () => {
    const sb = await seeded('fixture-prepare');
    put(join(sb, FIXTURE_PLACE, 'old'), 'an old store\n');
    const before = tree(sb);
    const r = await run(sb, ['extension', 'install', 'storage-fixture', '--backup-old']);
    expect(r.code).toBe(2);
    expect(r.stdout).toContain('extension install: preview of storage-fixture');
    expect(r.stderr).toBe("extension-install: the install failed at the driver's prepare (it refused: a store already sits at the configured place and a move fills an empty store only: move it away, or name another place with --driver-config=root=<folder>); the install is undone\n");
    expect(tree(sb)).toBe(before);
    const away = await run(sb, ['extension', 'install', 'storage-fixture', '--backup-old', '--driver-config=root=nowhere/store']);
    expect(away.code).toBe(2);
    expect(away.stdout).toContain('extension install: preview of storage-fixture');
    expect(away.stderr).toContain('(it refused: the folder above the configured place does not exist: make it, or name another place with --driver-config=root=<folder>)');
    expect(tree(sb)).toBe(before);
    const outside = await run(sb, ['extension', 'install', 'storage-fixture', '--backup-old', '--driver-config=root=../outside']);
    expect(outside.code).toBe(2);
    expect(outside.stdout).toContain('extension install: preview of storage-fixture');
    expect(outside.stderr).toContain('(it refused: the configured place leaves the workspace: name a folder inside it with --driver-config=root=<folder>)');
    expect(tree(sb)).toBe(before);
    expect(conf(sb)).toBe('');
  });

  it('[the-engine-r17] an unreadable configuration refuses at the drawer gate before the preview, writing nothing', SLOW, async () => {
    const sb = await seeded('fixture-gate');
    writeFileSync(join(sb, '.contexture/config'), Buffer.from('# \xff a note\n', 'latin1'));
    const before = tree(sb);
    const r = await run(sb, ['extension', 'install', 'storage-fixture', '--backup-old']);
    expect(r.code).toBe(2);
    expect(r.stdout).toBe('');
    expect(r.stderr).toBe(`ctx: cannot read the workspace configuration at ${join(sb, '.contexture/config')}; fix its permissions or contents (ERR_STORAGE_READ)\n`);
    expect(existsSync(join(sb, FIXTURE_PLACE))).toBe(false);
    expect(tree(sb)).toBe(before);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r19, the-engine-r23, plugins-r6] installed, it resolves from the extension root and never lists, and its uninstall removes the driver, while the retired driver name fts5 resolves nothing', SLOW, async () => {
    const sb = stageFormatOne('posix', 'fixture-resolve');
    const pkg = fixtureCopy(sb);
    expect((await run(sb, ['extension', 'install', pkg])).code).toBe(0);
    expect(isExec(extPath(sb, 'storage/drivers/fixture/driver'))).toBe(true);
    const got = await exec('./.contexture/storage/scripts/driver-resolver', ['resolve'], { cwd: sb, env: { CTX_STORAGE_DRIVER: 'fixture' } });
    expect(out(got)).toBe(join(realpathSync(sb), '.contexture/extensions/storage/drivers/fixture/driver'));
    const retired = await exec('./.contexture/storage/scripts/driver-resolver', ['resolve'], { cwd: sb, env: { CTX_STORAGE_DRIVER: 'fts5' } });
    expect([retired.code === 0, retired.stdout]).toEqual([false, '']);
    expect((await run(sb, ['help', '--all'])).stdout).not.toContain('storage-fixture');
    expect((await run(sb, ['extension', 'uninstall', pkg])).code).toBe(0);
    expect(existsSync(extPath(sb, 'storage/drivers/fixture/driver'))).toBe(false);
  });

  it('[plugins-r9, modules-r16] its manifest validates and reads its kind, driver name, storage format, and part as declared', async () => {
    expect((await ctx(stage('posix', 'fixture-validate'), '_package', join(FIXTURE_PACKAGE, 'manifest'), 'validate')).code).toBe(0);
    expect(await pkgv('kind')).toBe('driver');
    expect(await pkgv('driver')).toBe('fixture');
    expect(await pkgv('format')).toBe('1');
    expect(await pkgv('parts')).toBe('driver storage/drivers/fixture');
  });

  it('[plugins-r9, the-engine-r23] its driver sits at the extension-relative driver path with no module file and declares fixture, 6.0.0, contract 6', async () => {
    expect(existsSync(join(PART, 'module'))).toBe(false);
    expect(isExec(join(PART, 'driver'))).toBe(true);
    const cap = (await exec(join(PART, 'driver'), ['capability'], { cwd: stage('posix', 'fixture-card') })).stdout;
    expect(cap).toContain('"driver":"fixture"');
    expect(cap).toContain('"version":"6.0.0"');
    expect(cap).toContain('"contract":"6"');
  });

  it('[the-engine-r17] a part copied under another name answers that name in health, leftovers, and sweep, never the fixture name', async () => {
    const sb = stage('posix', 'fixture-name');
    const part = join(sb, '.contexture/extensions/storage/drivers/candidate');
    cpSync(PART, part, { recursive: true });
    const answer = async (args: readonly string[]): Promise<{ driver: string }> =>
      JSON.parse((await exec(join(part, 'driver'), args, { cwd: sb, env: { CTX_ROOT: sb } })).stdout);
    expect((await answer(['storage.health', 'unit'])).driver).toBe('candidate');
    expect((await answer(['storage.leftovers', 'unit'])).driver).toBe('candidate');
    expect((await answer(['storage.sweep', 'unit', '--dry-run'])).driver).toBe('candidate');
  });

  it('[the-engine-r22] the twin helper inherits no config schema: a twin declares one only when the case gives it', () => {
    const sb = stage('posix', 'twin-config');
    const bare = twinPkg(sb, { name: 'bare-drv', driver: 'baredrv' });
    const configured = twinPkg(sb, { name: 'cfg-drv', driver: 'cfgdrv', config: 'limit: optional integer min 1 default 5\n' });
    expect(existsSync(join(bare, '.contexture/extensions/storage/drivers/baredrv/config'))).toBe(false);
    expect(existsSync(join(configured, '.contexture/extensions/storage/drivers/cfgdrv/config'))).toBe(true);
  });
});
