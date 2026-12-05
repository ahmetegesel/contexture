import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT, leaks, namespaceLock } from '../support/drawer';
import { exec } from '../support/exec';
import { holdLock } from '../support/locks';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { must, seedUnit, unit } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes');


describe.concurrent('ctx unit diagnose', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'x-one');
      await seedUnit(sb, 'x-two');
      await seedUnit(sb, 'x-closed');
      await must(unit(sb, 'close', 'x-closed'));
    }, 'posix', 'diagnose');
  });

  it('[the-engine-r7]: ctx unit --diagnose -h and --help print the bytes of ctx unit help diagnose rc 0 with an empty stderr; -h followed by more refuses rc 1 with the sole form line', async () => {
    const sb = fresh(sb0);
    const table = await unit(sb, 'help', 'diagnose');
    expect([table.code, table.stderr]).toEqual([0, '']);
    for (const flag of ['-h', '--help']) expect(await unit(sb, '--diagnose', flag).then((r) => [r.code, r.stdout, r.stderr]), flag).toEqual([0, table.stdout, '']);
    expect(await unit(sb, '--diagnose', '-h', 'x').then((r) => [r.code, r.stdout, r.stderr])).toEqual([1, '', 'ctx: unit diagnose: -h takes no further argument; help is ctx unit diagnose -h alone\n']);
  });

  it('X-f [the-engine-r24]: diagnose never reports the store missing while it holds units', async () => {
    const r = await unit(fresh(sb0), 'diagnose', '--json');
    expect(r.stdout + r.stderr).not.toContain('not created yet');
  });

  it('X-q [the-engine-r24]: diagnose counts the ACTIVE units exactly, in the text and --json views', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'list')).stdout.split('\n').filter((l) => /^[a-z0-9][a-z0-9_-]*$/.test(l))).toHaveLength(2);
    expect((await unit(sb, 'diagnose')).stdout).toMatch(/active units: {4}2$/m);
    expect((await unit(sb, 'diagnose', '--json')).stdout).toMatch(/"active_units":2\}\}\n?$/);
  });

  it.skipIf(ROOT_USER)('X-q [the-engine-r24]: diagnose never reports an ACTIVE count it could not read: a refused listing reads unknown with its message, null in --json, every other line printed, rc 0', async ({ onTestFinished }) => {
    const sb = fresh(sb0);
    chmodPlant(join(sb, RECORD_ROOT, 'x-one', 'state.md'), 0o000, 0o644, onTestFinished);
    const text = await unit(sb, 'diagnose');
    expect([text.code, text.stderr]).toEqual([0, '']);
    expect(text.stdout).not.toMatch(/active units: +\d/);
    expect(text.stdout).toMatch(/^ {2}active units: {4}unknown \(cannot read key 'x-one\/state' in namespace 'unit' \(ERR_STORAGE_READ\)\)$/m);
    for (const line of ['workspace root:', 'configuration:', 'storage driver:', 'driver status:', 'search modes:', 'storage health:']) expect(text.stdout).toContain(line);
    const json = await unit(sb, 'diagnose', '--json');
    expect([json.code, json.stderr]).toEqual([0, '']);
    expect(JSON.parse(json.stdout).storage).toMatchObject({ active_units: null, health: expect.any(String) });
  });

  it('X-q [the-engine-r24]: diagnose counts zero ACTIVE units when every unit is CLOSED', async () => {
    const sb = stage('posix', 'diagnose-closed');
    await seedUnit(sb, 'd-only', 'only unit');
    await must(unit(sb, 'close', 'd-only'));
    expect((await unit(sb, 'diagnose', '--json')).stdout).toMatch(/"active_units":0\}\}\n?$/);
    expect((await unit(sb, 'diagnose')).stdout).toMatch(/active units: {4}0$/m);
  });

  it('X-f [the-engine-r24]: diagnose probes the unit namespace\'s own store: its lock reads locked, another namespace\'s lock does not', async () => {
    const sb = fresh(sb0);
    const health = async () => JSON.parse((await unit(sb, 'diagnose', '--json')).stdout).storage;
    expect(await health()).toMatchObject({ health: 'ok', store: 'present' });
    const release = holdLock(sb, namespaceLock('docs'), 'live');
    expect((await health()).health).toBe('ok');
    release();
    holdLock(sb, namespaceLock('unit'), 'live');
    expect(await health()).toMatchObject({ health: 'locked', store: 'present' });
  });

  it.skipIf(ROOT_USER)('X-f [the-engine-r24]: diagnose prints a health the driver cannot report as error with the store absent', async ({ onTestFinished }) => {
    const sb = fresh(sb0);
    chmodPlant(join(sb, '.contexture/modules/unit/data'), 0o000, 0o644, onTestFinished);
    const r = await unit(sb, 'diagnose', '--json');
    expect(r.code).toBe(0);
    expect(JSON.parse(r.stdout).storage).toMatchObject({ health: 'error', store: 'absent' });
  });

  it('[the-engine-r-lf7vr] diagnose --leftovers names what the record roots hold beyond their documents, one line per root with no path, and --json carries the probe answer', async () => {
    const sb = fresh(sb0);
    writeFileSync(join(sb, RECORD_ROOT, 'notes.txt'), 'five!');
    mkdirSync(join(sb, FALLBACK_ROOT, 'old'), { recursive: true });
    writeFileSync(join(sb, FALLBACK_ROOT, 'old', 'x.txt'), 'abc');
    const text = await unit(sb, 'diagnose', '--leftovers');
    expect([text.code, text.stderr]).toEqual([0, '']);
    expect(text.stdout).toMatch(/^ {2}active units: {4}2\n {2}leftovers:\n {4}root: \d+ documents in \d+ entries; beyond them: stray files 1 \(5 bytes\)\n {4}fallback root: 0 documents in 2 entries; beyond them: folders outside the key shape 1 \(3 bytes\)\n$/m);
    expect(text.stdout.split('\n').filter(leaks)).toEqual([]);
    const json = await unit(sb, 'diagnose', '--leftovers', '--json');
    expect([json.code, json.stderr]).toEqual([0, '']);
    const lo = JSON.parse(json.stdout).storage.leftovers;
    expect(lo).toMatchObject({ driver: 'posix', namespace: 'unit', root: { state: 'walked' }, fallback: { state: 'walked', entries: 2, keys: 0, documents: 0 } });
    expect(lo.root.kinds.stray_files).toEqual({ count: 1, bytes: 5 });
    expect(lo.fallback.kinds.nonkey_folders).toEqual({ count: 1, bytes: 3 });
    expect(JSON.parse(json.stdout).storage.active_units).toBe(2);
  });

  it('[the-engine-r-lf7vr] diagnose without --leftovers prints no leftovers line and its --json carries no leftovers key; a clean record reads nothing beyond its documents', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'diagnose')).stdout).not.toContain('leftovers');
    expect(JSON.parse((await unit(sb, 'diagnose', '--json')).stdout).storage).not.toHaveProperty('leftovers');
    expect((await unit(sb, 'diagnose', '--leftovers')).stdout).toMatch(/^ {4}root: \d+ documents in \d+ entries, nothing beyond them\n {4}fallback root: absent \(not made yet\)\n$/m);
  });

  it.skipIf(ROOT_USER)('[the-engine-r-lf7vr] diagnose --leftovers reads a probe that refuses as unknown with its message, null in --json, every other line printed, rc 0', async ({ onTestFinished }) => {
    const sb = fresh(sb0);
    chmodPlant(join(sb, '.contexture/modules/unit/data'), 0o000, 0o644, onTestFinished);
    const text = await unit(sb, 'diagnose', '--leftovers');
    expect([text.code, text.stderr]).toEqual([0, '']);
    expect(text.stdout).toMatch(/^ {2}leftovers: {7}unknown \(the data file of namespace 'unit' cannot be read \(ERR_STORAGE_READ\)\)$/m);
    const json = await unit(sb, 'diagnose', '--leftovers', '--json');
    expect(json.code).toBe(0);
    expect(JSON.parse(json.stdout).storage).toMatchObject({ leftovers: null, health: 'error' });
  });

  it('D: diagnose answers rc 0; --json carries the workspace root and the capability descriptor; --diagnose answers rc 0', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'diagnose')).code).toBe(0);
    const json = (await unit(sb, 'diagnose', '--json')).stdout;
    expect(json).toContain('"workspace_root"');
    expect(json).toContain('"descriptor":{"driver":"');
    expect((await unit(sb, '--diagnose')).code).toBe(0);
  });

  it('[the-engine-r24] reads quoted and inline-commented storage.driver with first-match wins and reports source as config without leaking config path', async () => {
    const sb = fresh(sb0);
    writeFileSync(
      join(sb, '.contexture/config'),
      'storage.driver.foo: bogus\nstorage.driver: ""\nstorage.driver = "posix" # primary\nstorage.driver: bogus\n',
    );
    const text = await unit(sb, 'diagnose');
    expect([text.code, text.stderr]).toEqual([0, '']);
    expect(text.stdout).toContain('configuration:   present (storage.driver = posix)');
    expect(text.stdout).toContain('storage driver:  posix (source: config)');
    expect(text.stdout).not.toContain('.contexture/config');
    const json = await unit(sb, 'diagnose', '--json');
    expect([json.code, json.stderr]).toEqual([0, '']);
    expect(JSON.parse(json.stdout)).toMatchObject({
      config: { status: 'present', driver: 'posix' },
      driver: { name: 'posix', source: 'config', status: 'ok' },
    });
  });

  it('[the-engine-r24] falls back to legacy session.storage.driver in config and ignores storage.driver subkeys', async () => {
    const sb = fresh(sb0);
    writeFileSync(join(sb, '.contexture/config'), 'storage.driver.foo: bogus\n');
    let json = await unit(sb, 'diagnose', '--json');
    expect([json.code, json.stderr]).toEqual([0, '']);
    expect(JSON.parse(json.stdout)).toMatchObject({
      config: { status: 'present', driver: 'none' },
      driver: { name: 'posix', source: 'default (posix)', status: 'ok' },
    });
    writeFileSync(join(sb, '.contexture/config'), "session.storage.driver: 'posix' # legacy\n");
    json = await unit(sb, 'diagnose', '--json');
    expect([json.code, json.stderr]).toEqual([0, '']);
    expect(JSON.parse(json.stdout)).toMatchObject({
      config: { status: 'present', driver: 'posix' },
      driver: { name: 'posix', source: 'config', status: 'ok' },
    });
  });

  it('[the-engine-r24] a driver the resolver refuses prints its error on one line: the shell, reading the handshake through a command substitution, had no stray newline inside the parenthesis', async () => {
    const sb = fresh(sb0);
    writeFileSync(join(sb, '.contexture/config'), 'storage.driver: nosuch\n');
    const r = await unit(sb, 'diagnose');
    expect([r.code, r.stderr]).toEqual([0, '']);
    const lines = r.stdout.split('\n');
    const at = lines.findIndex((l) => l.startsWith('  driver status:'));
    expect(lines[at]).toBe("  driver status:   error (driver-resolver: ERROR: storage driver 'nosuch' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND))");
    expect(lines.slice(at + 1, at + 2)).toEqual(['  storage health:  error (the storage driver did not report its health)']);
  });

  it('[the-engine-r24] handles malformed quoted storage.driver gracefully and resolves workspace configuration from a nested subdirectory', async () => {
    const sb = fresh(sb0);
    writeFileSync(join(sb, '.contexture/config'), 'storage.driver: "unclosed\n');
    const bad = await unit(sb, 'diagnose', '--json');
    expect(bad.code).toBe(0);
    expect(JSON.parse(bad.stdout)).toMatchObject({
      config: { status: 'present', driver: 'none' },
      driver: { name: 'posix', source: 'default (posix)', status: 'ok' },
    });
    expect(bad.stdout + bad.stderr).not.toContain('.contexture/config');

    writeFileSync(join(sb, '.contexture/config'), 'storage.driver: posix\n');
    const sub = join(sb, 'sub/folder');
    mkdirSync(sub, { recursive: true });
    const nested = await exec('sh', ['-c', 'cd sub/folder && exec "$0" unit diagnose --json', CTX], { cwd: sb });
    expect([nested.code, nested.stderr]).toEqual([0, '']);
    expect(JSON.parse(nested.stdout)).toMatchObject({
      workspace_root: sb,
      config: { status: 'present', driver: 'posix' },
      driver: { name: 'posix', source: 'config', status: 'ok' },
    });
  });
});
