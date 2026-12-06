import { existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, beforeAll, expect } from 'vitest';
import { CTX, ctx } from '../support/ctx';
import { driverPath } from '../support/driver';
import { exec } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { ROOT_USER } from '../support/plants';
import { setUnwritableSeed, recording, unwritableDrawer } from '../support/record-driver';
import { fresh, seed } from '../support/snapshot';
import { DRIVERS } from '../support/stage';
import { batchPayload, listAnswer } from '../support/store';
import { answer, overridden } from '../support/wire';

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
    setUnwritableSeed(posix);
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

  it('[the-engine-r15, the-engine-r21] refuses require and has rc 2 ERR_DRIVER_NOT_FOUND for a removed bundled driver, whatever fresh verdict it cached', async () => {
    const sb = fresh(posix);
    expect((await rsv(sb, ['require', 'store'])).code).toBe(0);
    const cached = verdicts(sb).filter((v) => v.endsWith('.require.store'));
    expect(cached).toHaveLength(1);
    utimesSync(join(sb, '.contexture/tmp/driver-verdicts', cached[0]), FUTURE, FUTURE);
    const driver = driverPath(sb, 'posix');
    rmSync(driver);
    for (const args of [['require', 'store'], ['has', 'store']]) {
      const r = await rsv(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([2, '', `driver-resolver: ERROR: driver executable '${driver}' not found or not executable (ERR_DRIVER_NOT_FOUND)\n`]);
    }
  });






  it.skipIf(ROOT_USER)('[the-engine-r8] answers with a clean stderr when the drawer is unwritable', async ({ onTestFinished }) => {
    const [sb, w] = unwritableDrawer(onTestFinished);
    answer(await rsv(sb, [`--driver=${w}`, 'store.list', 'unit']), 'store.list');
  });

  it.skipIf(ROOT_USER)('[the-engine-r8] answers a require with a clean stderr and caches nothing when the drawer is unwritable', async ({ onTestFinished }) => {
    const [sb, w] = unwritableDrawer(onTestFinished);
    const r = await rsv(sb, [`--driver=${w}`, 'require', 'store']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
    expect(verdicts(sb)).toEqual([]);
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





    it('[the-engine-r19] the base mirror\'s posix driver serves a drawer without its storage core beside a base folder, and refuses once that posix is gone', async () => {
      const sb = fresh(posix);
      mkdirSync(join(sb, 'base/.contexture'), { recursive: true });
      renameSync(join(sb, '.contexture/storage'), join(sb, 'base/.contexture/storage'));
      const mirror = join(sb, 'base/.contexture/storage/scripts/driver-resolver');
      const run = (args: string[], input = '') => exec(mirror, args, { cwd: sb, input, env: { CTX_ROOT: sb } });
      const r = await run(['resolve', 'posix']);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, `${sb}/.contexture/../base/.contexture/storage/drivers/posix/driver\n`, '']);
      answer(await run(['store.put', 'unit', 'unit/probe/x'], 'mirrored\n'), 'store.put');
      expect((await run(['store.list', 'unit'])).stdout).toBe(listAnswer('unit', ['unit/probe/x']));
      rmSync(join(sb, 'base/.contexture/storage/drivers/posix/driver'));
      const gone = await run(['store.list', 'unit']);
      expect([gone.code, gone.stdout]).toEqual([2, '']);
      expect(gone.stderr).toMatch(/^driver-resolver: ERROR: driver 'posix' executable not found at .* \(ERR_DRIVER_NOT_FOUND\)\n$/);
    });



  });

  describe('the one off overrides read; a write goes through the configured driver', () => {
    const FORMS: readonly [form: string, args: string[], env: Record<string, string>][] = [
      ['--driver=rec', ['--driver=rec'], {}],
      ['-d rec', ['-d', 'rec'], {}],
      ['CTX_STORAGE_DRIVER=rec', [], { CTX_STORAGE_DRIVER: 'rec' }],
    ];
    const READS: readonly [fn: string, args: string[], input: string][] = [
      ['store.list', ['store.list', 'unit'], ''],
      ['store.get', ['store.get', 'unit', 'unit/probe/one'], ''],
      ['store.scan', ['store.scan', 'unit'], ''],
      ['store.search', ['store.search', 'unit', 'exact', '0'], 'query=one\n'],
      ['storage.health', ['storage.health', 'unit'], ''],
      ['storage.leftovers', ['storage.leftovers', 'unit'], ''],
      ['capability', ['exec', 'capability'], ''],
      ['storage.sweep', ['storage.sweep', 'unit', '--dry-run'], ''],
    ];
    const WRITES: readonly [fn: string, args: string[], input: string][] = [
      ['store.put', ['store.put', 'unit', 'unit/probe/two'], 'two\n'],
      ['store.put', ['exec', 'store.put', 'unit', 'unit/probe/two'], 'two\n'],
      ['store.delete', ['store.delete', 'unit', 'unit/probe/one'], ''],
      ['store.batch', ['store.batch', 'unit'], batchPayload([{ action: 'put', key: 'unit/probe/two', value: 'two\n' }])],
      ['store.batch', ['store.batch', 'unit'], batchPayload([{ action: 'delete', key: 'unit/probe/one' }])],
      ['storage.sweep', ['storage.sweep', 'unit'], ''],
      ['store.frobnicate', ['store.frobnicate', 'unit'], ''],
    ];
    const ONE = listAnswer('unit', ['unit/probe/one']);
    const staged = (sb: string) => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('store-gate.'));

    async function workspace(): Promise<{ sb: string; log: () => string[] }> {
      const sb = fresh(posix);
      const log = recording(sb, 'rec');
      answer(await rsv(sb, ['store.put', 'unit', 'unit/probe/one'], 'one\n'), 'store.put');
      return { sb, log };
    }

    for (const [form, flag, env] of FORMS) {
      it(`[the-engine-r25] under ${form} every read passes through the named driver`, async () => {
        const { sb, log } = await workspace();
        for (const [fn, args, input] of READS) {
          const r = await rsv(sb, [...flag, ...args], input, env);
          expect([r.code, r.stderr], fn).toEqual([0, '']);
        }
        expect(log()).toEqual(READS.map(([fn]) => fn).filter((fn) => fn !== 'capability'));
      });

      it(`[the-engine-r25, the-engine-r21] under ${form} a put, a delete, a batch, a sweep, and an unknown function refuse rc 1 with their own line, no driver run, nothing written`, async () => {
        const { sb, log } = await workspace();
        for (const [fn, args, input] of WRITES) overridden(await rsv(sb, [...flag, ...args], input, env), fn, 'rec', 'posix');
        expect(log(), 'the named driver never ran').toEqual([]);
        expect(staged(sb)).toEqual([]);
        expect((await rsv(sb, ['store.list', 'unit'])).stdout).toBe(ONE);
      });
    }

    it('[the-engine-r25] an override naming the configured driver writes, by flag and by environment, and so does the configured driver named otherwise', async () => {
      const { sb, log } = await workspace();
      answer(await rsv(sb, ['--driver=posix', 'store.put', 'unit', 'unit/probe/a'], 'a\n'), 'store.put');
      answer(await rsv(sb, ['-d', 'posix', 'store.delete', 'unit', 'unit/probe/a']), 'store.delete');
      answer(await rsv(sb, ['store.put', 'unit', 'unit/probe/b'], 'b\n', { CTX_STORAGE_DRIVER: 'posix' }), 'store.put');
      expect((await rsv(sb, ['store.list', 'unit'])).stdout).toBe(listAnswer('unit', ['unit/probe/b', 'unit/probe/one']));
      writeFileSync(join(sb, '.contexture/config'), 'storage.driver: rec\n');
      overridden(await rsv(sb, ['--driver=posix', 'store.put', 'unit', 'unit/probe/c'], 'c\n'), 'store.put', 'posix', 'rec');
      overridden(await rsv(sb, ['store.put', 'unit', 'unit/probe/c'], 'c\n', { CTX_STORAGE_DRIVER: 'posix' }), 'store.put', 'posix', 'rec');
      answer(await rsv(sb, ['--driver=rec', 'store.put', 'unit', 'unit/probe/c'], 'c\n'), 'store.put');
      answer(await rsv(sb, ['store.put', 'unit', 'unit/probe/d'], 'd\n'), 'store.put');
      expect(log()).toEqual(['store.put', 'store.put']);
    });

    it('[the-engine-r25, the-engine-r-mvf01] the holder\'s token passes toward the target alone while its freeze lives: a dead holder\'s marker and a wrong token pass nothing', async () => {
      const { sb, log } = await workspace();
      const release = holdMove(sb, 'rec', 'dead', 'posix');
      overridden(await rsv(sb, ['--driver=rec', 'store.put', 'unit', 'unit/probe/two'], 'two\n', moveToken()), 'store.put', 'rec', 'posix');
      overridden(await rsv(sb, ['store.batch', 'unit'], batchPayload([{ action: 'delete', key: 'unit/probe/one' }]), { ...moveToken(), CTX_STORAGE_DRIVER: 'rec' }), 'store.batch', 'rec', 'posix');
      release();
      holdMove(sb, 'rec', 'live', 'posix');
      const wrong = await rsv(sb, ['--driver=rec', 'store.put', 'unit', 'unit/probe/two'], 'two\n', { CTX_STORAGE_MOVE: '1' });
      expect([wrong.code, wrong.stdout, wrong.stderr]).toEqual([2, '', 'store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n']);
      expect(log()).toEqual([]);
      answer(await rsv(sb, ['--driver=rec', 'store.put', 'unit', 'unit/probe/two'], 'two\n', moveToken()), 'store.put');
      expect(log()).toEqual(['store.put']);
    });

    it('[the-engine-r25] a ctx unit write and a ctx store put under CTX_STORAGE_DRIVER naming a driver that is not the configured one refuse rc 1 under their own labels with the override line', async () => {
      const { sb, log } = await workspace();
      const env = { CTX_STORAGE_DRIVER: 'rec' };
      const unit = await exec(CTX, ['unit', 'bootstrap', 'ov-unit', 'the override unit'], { cwd: sb, env });
      overridden(unit, 'session.create', 'rec', 'posix');
      const store = await exec(CTX, ['store', 'put', 'containers/ov', '--description=the override container', '--minting=given'], { cwd: sb, env });
      overridden(store, 'store put', 'rec', 'posix');
      expect(log().filter((fn) => fn !== 'store.list' && fn !== 'store.get' && fn !== 'store.scan')).toEqual([]);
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

