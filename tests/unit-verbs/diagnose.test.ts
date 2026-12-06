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




















  it.skipIf(ROOT_USER)('X-f [the-engine-r24]: diagnose prints a health the driver cannot report as error with the store absent', async ({ onTestFinished }) => {
    const sb = fresh(sb0);
    chmodPlant(join(sb, '.contexture/modules/unit/data'), 0o000, 0o644, onTestFinished);
    const r = await unit(sb, 'diagnose', '--json');
    expect(r.code).toBe(0);
    expect(JSON.parse(r.stdout).storage).toMatchObject({ health: 'error', store: 'absent' });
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
