import { copyFileSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync, utimesSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, beforeAll, expect } from 'vitest';
import { ctx } from '../support/ctx';
import { driverPath } from '../support/driver';
import { exec } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { placedName } from '../support/native';
import { fresh, seed } from '../support/snapshot';
import { DRIVERS } from '../support/stage';
import { listAnswer } from '../support/store';
import { answer } from '../support/wire';

const resolver = (sb: string) => join(sb, '.contexture/storage/scripts/driver-resolver');
const rsv = (sb: string, args: string[], input = '', env: Record<string, string> = {}) => exec(resolver(sb), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });
const notFound = (name: string) => `driver-resolver: ERROR: storage driver '${name}' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n`;
const FUTURE = new Date('2030-01-01T00:00:00Z');

const verdicts = (sb: string) => {
  const dir = join(sb, '.contexture/tmp/driver-verdicts');
  return existsSync(dir) && statSync(dir).isDirectory() ? readdirSync(dir).sort() : [];
};

describe('the resolver', { concurrent: true }, () => {
  let posix: string;
  beforeAll(async () => {
    posix = await seed(async () => undefined, 'posix', 'resolver');
  });

  it('[the-engine-r8] modes prints the registry, one name TAB description line per mode, from the posix card', async () => {
    const r = await rsv(fresh(posix), ['modes']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe('exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n');
  });


  it('[modules-r1] the storage core is no module: ctx help --all never lists it', async () => {
    const r = await ctx(fresh(posix), 'help', '--all');
    expect(r.code).toBe(0);
    expect(r.stdout).not.toContain('module storage:');
  });

  it.each([
    ['require store', ['require', 'store'], 0],
    ['require store.promote', ['require', 'store.promote'], 0],
    ['require store.cond', ['require', 'store.cond'], 0],
    ['require store.changelog', ['require', 'store.changelog'], 2],
    ['has store', ['has', 'store'], 0],
    ['has store.cond', ['has', 'store.cond'], 0],
    ['has store.changelog', ['has', 'store.changelog'], 1],
    ['has search.schema', ['has', 'search.schema'], 1],
    ['has search.mode.exact', ['has', 'search.mode.exact'], 0],
    ['has search.mode.hybrid', ['has', 'search.mode.hybrid'], 1],
    ['require with no capability', ['require'], 1],
    ['has with two capabilities', ['has', 'store', 'store.promote'], 1],
    ['require a malformed token', ['require', 'Bad!'], 1],
  ])('[the-engine-r15] answers %s on the configured posix driver', async (_, args, rc) => {
    expect((await rsv(fresh(posix), args)).code).toBe(rc);
  });

  it('[the-engine-r15, the-engine-r21] refuses require and has rc 2 ERR_DRIVER_NOT_FOUND for a removed extension driver, whatever fresh verdict it cached, and names no drawer path', async () => {
    const sb = fresh(posix, 'copy');
    const dir = join(sb, '.contexture/extensions/storage/drivers/gone');
    mkdirSync(dir, { recursive: true });
    copyFileSync(driverPath(sb, 'posix'), join(dir, placedName('driver')));
    const gone = 'gone';
    const env = { CTX_STORAGE_DRIVER: gone };
    expect((await rsv(sb, ['require', 'store'], '', env)).code).toBe(0);
    const cached = verdicts(sb).filter((v) => v.includes('.require.'));
    expect(cached).toHaveLength(1);
    utimesSync(join(sb, '.contexture/tmp/driver-verdicts', cached[0]), FUTURE, FUTURE);
    rmSync(join(dir, placedName('driver')));
    for (const args of [['require', 'store'], ['has', 'store'], ['store.list', 'unit']]) {
      const r = await rsv(sb, args, '', env);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([2, '', notFound(gone)]);
      expect(r.stderr, args.join(' ')).not.toContain(sb);
    }
  });

  it('[the-engine-r15, the-engine-r19] require and has answer the core posix driver rc 0 with the placed posix driver removed and need no verdict', async () => {
    const sb = fresh(posix, 'copy');
    rmSync(driverPath(sb, 'posix'));
    const cases: readonly [string[], number][] = [
      [['require', 'store'], 0],
      [['has', 'store'], 0],
      [['has', 'store.changelog'], 1],
    ];
    for (const [args, rc] of cases) {
      const r = await rsv(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([rc, '', '']);
    }
    expect(verdicts(sb)).toEqual([]);
    expect((await rsv(sb, ['resolve', 'posix'])).stdout).toBe(`${driverPath(sb, 'posix')}\n`);
  });






  it('[the-engine-r21] keeps its own ERROR line for a driver found nowhere, the one shape exception, naming the core posix driver and the installed driver packages and no place', async () => {
    const r = await rsv(fresh(posix), ['resolve', 'no-such-driver']);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', notFound('no-such-driver')]);
  });

  it.for(['store.put', 'store.delete', 'store.batch', 'store.promote', 'storage.sweep'])('[the-engine-r-helpm] in help mode (CTX_HELP=1) %s refuses rc 1 with one line before the driver runs, in the direct and the exec form', async (method) => {
    const sb = fresh(posix);
    const line = `driver-resolver: ERROR: ${method} refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n`;
    for (const args of [[method, 'unit', 'unit/probe/x'], ['exec', method, 'unit', 'unit/probe/x']]) {
      const r = await rsv(sb, args, 'help mode probe\n', { CTX_HELP: '1' });
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', line]);
    }
  });

  it('[the-engine-r-helpm] in help mode a read passes and nothing is written; null check: the same put lands outside help mode', async () => {
    const sb = fresh(posix);
    expect((await rsv(sb, ['store.put', 'unit', 'unit/probe/x'], 'help mode probe\n', { CTX_HELP: '1' })).code).toBe(1);
    const absent = await rsv(sb, ['store.get', 'unit', 'unit/probe/x'], '', { CTX_HELP: '1' });
    expect(absent.stderr).not.toContain('help mode');
    expect(absent.stdout).not.toContain('help mode probe');
    answer(await rsv(sb, ['store.put', 'unit', 'unit/probe/x'], 'help mode probe\n'), 'store.put');
    const landed = await rsv(sb, ['store.get', 'unit', 'unit/probe/x'], '', { CTX_HELP: '1' });
    expect([landed.code, landed.stderr]).toEqual([0, '']);
    expect(landed.stdout).toContain('help mode probe');
  });

  it("[the-engine-r-helpm, the-engine-r-mvf01] help mode refuses ahead of the storage moving freeze and the override rule: under a live holder's marker a help mode put refuses with the help line, the move's own token and an override included, and lands nothing; null check: outside help mode the same marker refuses ERR_STORAGE_LOCKED and the holder's own put lands", async () => {
    const sb = fresh(posix);
    const help = 'driver-resolver: ERROR: store.put refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n';
    const release = holdMove(sb, 'posix', 'live', 'posix');
    try {
      const envs: Record<string, string>[] = [{ CTX_HELP: '1' }, { CTX_HELP: '1', ...moveToken() }, { CTX_HELP: '1', CTX_STORAGE_DRIVER: 'nosuch' }];
      for (const env of envs) {
        const r = await rsv(sb, ['store.put', 'unit', 'unit/probe/x'], 'frozen help probe\n', env);
        expect([r.code, r.stdout, r.stderr], JSON.stringify(env)).toEqual([1, '', help]);
      }
      const frozen = await rsv(sb, ['store.put', 'unit', 'unit/probe/x'], 'frozen probe\n');
      expect([frozen.code, frozen.stdout, frozen.stderr]).toEqual([2, '', 'store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n']);
      expect((await rsv(sb, ['store.get', 'unit', 'unit/probe/x'])).stdout).not.toContain('probe');
      answer(await rsv(sb, ['store.put', 'unit', 'unit/probe/x'], 'holder probe\n', moveToken()), 'store.put');
    } finally {
      release();
    }
    expect((await rsv(sb, ['store.get', 'unit', 'unit/probe/x'])).stdout).toContain('holder probe');
  });


  describe('the two places and the name precedence', () => {
    const resolved = async (sb: string, args: string[], env: Record<string, string> = {}) => {
      const r = await rsv(sb, ['resolve', ...args], '', env);
      expect(r.stderr).toBe('');
      return r.stdout.trim();
    };





    it('[the-engine-r19] the core posix driver serves a drawer whose storage core moved under a base folder and keeps serving after a mirror driver is deleted', async () => {
      const sb = fresh(posix, 'copy');
      mkdirSync(join(sb, 'base/.contexture'), { recursive: true });
      renameSync(join(sb, '.contexture/storage'), join(sb, 'base/.contexture/storage'));
      const mirror = join(sb, 'base/.contexture/storage/scripts/driver-resolver');
      const run = (args: string[], input = '') => exec(mirror, args, { cwd: sb, input, env: { CTX_ROOT: sb } });
      const r = await run(['resolve', 'posix']);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, `${driverPath(sb, 'posix')}\n`, '']);
      answer(await run(['store.put', 'unit', 'unit/probe/x'], 'mirrored\n'), 'store.put');
      expect((await run(['store.list', 'unit'])).stdout).toBe(listAnswer('unit', ['unit/probe/x']));
      rmSync(placedName(join(sb, 'base/.contexture/storage/drivers/posix/driver')));
      const after = await run(['store.list', 'unit']);
      expect([after.code, after.stdout, after.stderr]).toEqual([0, listAnswer('unit', ['unit/probe/x']), '']);
      expect((await run(['store.get', 'unit', 'unit/probe/x'])).stdout).toBe('mirrored\n');
    });



  });

});

for (const driver of DRIVERS) {
  describe(`the dispatch handshake serving ${driver}`, { concurrent: true }, () => {
    let snap: string;
    beforeAll(async () => {
      snap = await seed(async () => undefined, driver, 'handshake');
    });

    it('[the-engine-r15] resolves the configured driver and answers its optional capabilities', async () => {
      const sb = fresh(snap);
      expect((await rsv(sb, ['resolve'])).stdout).toBe(`${driverPath(sb, driver)}\n`);
      expect((await rsv(sb, ['has', 'store'])).code).toBe(0);
      expect((await rsv(sb, ['has', 'search.mode.exact'])).code).toBe(0);
      for (const retired of ['store.changelog', 'search.schema', 'search.mode.hybrid', 'search.mode.trigram']) expect([retired, (await rsv(sb, ['has', retired])).code]).toEqual([retired, 1]);
      expect((await rsv(sb, ['has', 'store.promote'])).code).toBe(0);
    });



  });
}

