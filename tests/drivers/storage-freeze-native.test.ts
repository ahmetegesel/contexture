import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { it, describe, beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { lockPath, moveMarker, namespaceLock } from '../support/drawer';
import { exec, launch, type Run } from '../support/exec';
import { exitedPid, holdLock, holdMove, moveToken } from '../support/locks';
import { ROOT_USER, chmodPlant, shimPath } from '../support/plants';
import { alive } from '../support/procs';
import { sandbox } from '../support/sandbox';
import { fresh, seed } from '../support/snapshot';
import { DRIVERS, type Driver, stage } from '../support/stage';
import { batchPayload, listAnswer } from '../support/store';
import { waitFor } from '../support/unit';
import { answer, overridden, refused } from '../support/wire';


const FROZEN = 'storage is being moved to another driver; retry after the move ends';
const LOCKED = 'ERR_STORAGE_LOCKED';
const DRAIN_CEILING = 300_000;
const resolver = (sb: string) => join(sb, '.contexture/storage/scripts/driver-resolver');
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}, timeout?: number): Promise<Run> =>
  exec(resolver(sb), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env }, timeout });
const marker = (sb: string) => lockPath(sb, moveMarker());
const held = (sb: string): Record<string, string> | undefined =>
  existsSync(marker(sb)) ? Object.fromEntries(readdirSync(marker(sb)).sort().map((f) => [f, readFileSync(join(marker(sb), f), 'utf8')])) : undefined;
const staged = (sb: string) => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('store-gate.'));
const own = (message: string, code: string) => `driver-resolver: ERROR: ${message} (${code})\n`;
const other = (driver: Driver): string => (driver === 'posix' ? 'fixture' : 'posix');
const PID = String(process.pid);

function frozen(r: Run, fn: string): void {
  refused(r, fn, 2, LOCKED, FROZEN);
}

const MV = 'key: <c>/<id>\n';

function seeded(driver: Driver, label: string): Promise<string> {
  return seed(async (sb) => {
    dataFile(sb, 'modules', 'mv', MV);
    answer(await rsv(sb, ['store.put', 'mv', 'a/one'], 'one\n'), 'store.put');
  }, driver, label);
}

async function unchanged(sb: string, env: Record<string, string> = {}): Promise<void> {
  expect((await rsv(sb, ['store.list', 'mv'], '', env)).stdout).toBe(listAnswer('mv', ['a/one']));
  expect((await rsv(sb, ['store.get', 'mv', 'a/one'], '', env)).stdout).toBe('one\n');
  expect(staged(sb), 'no staged payload is left').toEqual([]);
}

const WRITES: readonly [fn: string, args: string[], input: string][] = [
  ['store.put', ['store.put', 'mv', 'a/two'], 'two\n'],
  ['store.delete', ['store.delete', 'mv', 'a/one'], ''],
  ['store.batch', ['store.batch', 'mv'], batchPayload([{ action: 'put', key: 'a/two', value: 'two\n' }])],
  ['store.batch', ['store.batch', 'mv'], batchPayload([{ action: 'delete', key: 'a/one' }])],
  ['store.promote', ['store.promote', 'mv', 'a/'], ''],
  ['storage.sweep', ['storage.sweep', 'mv'], ''],
  ['storage.sweep', ['storage.sweep', 'mv', '--delete'], ''],
  ['store.changes', ['store.changes', 'mv'], ''],
  ['store.put', ['exec', 'store.put', 'mv', 'a/two'], 'two\n'],
];

const READS: readonly [args: string[], input: string][] = [
  [['store.list', 'mv'], ''],
  [['store.get', 'mv', 'a/one'], ''],
  [['store.scan', 'mv'], ''],
  [['store.search', 'mv', 'exact', '0'], 'query=one\n'],
  [['storage.health', 'mv'], ''],
  [['storage.leftovers', 'mv'], ''],
  [['exec', 'capability'], ''],
  [['storage.sweep', 'mv', '--dry-run'], ''],
  [['exec', 'storage.sweep', 'mv', '--delete', '--dry-run'], ''],
];

describe('the drain reads the namespaces of the workspace it freezes', () => {
  it('[the-engine-r-mvf01] with CTX_STORE_WORKSPACE exported toward another workspace, a live lock on a namespace only this one declares still holds the take to the bound', { timeout: DRAIN_CEILING }, async () => {
    const sb = fresh(await seeded('posix', 'freeze-ws'));
    const elsewhere = stage('posix', 'freeze-elsewhere');
    holdLock(sb, namespaceLock('mv'), 'live');
    const r = await rsv(sb, ['move-freeze', PID, 'posix'], '', { CTX_STORE_WORKSPACE: elsewhere }, DRAIN_CEILING - 10_000);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', own("the storage layer's namespace 'mv' is still locked by a writer (60 s timeout)", LOCKED)]);
    expect(held(sb)).toBeUndefined();
  });
});

describe('the move\'s own writes between two drivers', { concurrent: true }, () => {
  for (const [source, target] of [['posix', 'fixture'], ['fixture', 'posix']] as const) {
    describe(`${source} to ${target}`, { concurrent: true }, () => {
      let base: string;
      beforeAll(async () => {
        base = await seed(async (sb) => {
          dataFile(sb, 'modules', 'mv', MV);
          writeFileSync(join(sb, '.contexture/config'), `storage.driver: ${source}\n`);
          answer(await rsv(sb, ['store.put', 'mv', 'a/one'], 'one\n'), 'store.put');
          writeFileSync(join(sb, '.contexture/config'), `storage.driver: ${target}\n`);
          answer(await rsv(sb, ['store.put', 'mv', 'a/old'], 'old\n'), 'store.put');
          answer(await rsv(sb, ['store.delete', 'mv', 'a/old']), 'store.delete');
          writeFileSync(join(sb, '.contexture/config'), `storage.driver: ${source}\n`);
        }, 'fixture', `freeze-${source}-${target}`);
      });
      const at = (sb: string, driver: string, ...args: string[]) => rsv(sb, [`--driver=${driver}`, ...args]);

      it('[the-engine-r-mvf01] the holder\'s token passes toward the target by flag or environment; another process toward the target refuses, with or without an override', async () => {
        const sb = fresh(base);
        holdMove(sb, target, 'live', source);
        answer(await rsv(sb, [`--driver=${target}`, 'store.put', 'mv', 'a/one'], 'one\n', moveToken()), 'store.put');
        answer(await rsv(sb, ['store.put', 'mv', 'a/two'], 'two\n', { ...moveToken(), CTX_STORAGE_DRIVER: target }), 'store.put');
        expect((await at(sb, target, 'store.list', 'mv')).stdout).toBe(listAnswer('mv', ['a/one', 'a/two']));
        expect((await at(sb, source, 'store.list', 'mv')).stdout).toBe(listAnswer('mv', ['a/one']));
        frozen(await rsv(sb, [`--driver=${target}`, 'store.put', 'mv', 'a/three'], 'three\n'), 'store.put');
        frozen(await rsv(sb, ['store.put', 'mv', 'a/three'], 'three\n', { CTX_STORAGE_DRIVER: target }), 'store.put');
        frozen(await rsv(sb, [`--driver=${target}`, 'store.put', 'mv', 'a/three'], 'three\n', { CTX_STORAGE_MOVE: '1' }), 'store.put');
        frozen(await rsv(sb, ['store.put', 'mv', 'a/three'], 'three\n', moveToken()), 'store.put');
      });

      it('[the-engine-r-mvf01] toward the source the holder\'s delete only batch passes; its put, its delete, and a batch holding a put refuse, nothing staged left', async () => {
        const sb = fresh(base);
        holdMove(sb, target, 'live', source);
        frozen(await rsv(sb, ['store.delete', 'mv', 'a/one'], '', moveToken()), 'store.delete');
        frozen(await rsv(sb, ['store.put', 'mv', 'a/two'], 'two\n', moveToken()), 'store.put');
        frozen(await rsv(sb, ['store.batch', 'mv'], batchPayload([{ action: 'delete', key: 'a/one' }, { action: 'put', key: 'a/two', value: 'two\n' }]), moveToken()), 'store.batch');
        frozen(await rsv(sb, ['store.batch', 'mv'], '\n', moveToken()), 'store.batch');
        frozen(await rsv(sb, ['store.batch', 'mv'], batchPayload([{ action: 'delete', key: 'a/one' }])), 'store.batch');
        await unchanged(sb, { CTX_STORAGE_DRIVER: source });
        answer(await rsv(sb, ['store.batch', 'mv'], batchPayload([{ action: 'delete', key: 'a/one' }]), moveToken()), 'store.batch');
        expect((await at(sb, source, 'store.list', 'mv')).stdout).toBe(listAnswer('mv', []));
        expect(staged(sb)).toEqual([]);
      });

      it('[the-engine-r-mvf01] after the storage.driver switch the freeze still holds: another process refuses, the holder writes the target and retires the source by delete only batches', async () => {
        const sb = fresh(base);
        holdMove(sb, target, 'live', source);
        writeFileSync(join(sb, '.contexture/config'), `storage.driver: ${target}\n`);
        frozen(await rsv(sb, ['store.put', 'mv', 'a/two'], 'two\n'), 'store.put');
        frozen(await rsv(sb, [`--driver=${source}`, 'store.batch', 'mv'], batchPayload([{ action: 'delete', key: 'a/one' }])), 'store.batch');
        answer(await rsv(sb, ['store.put', 'mv', 'a/two'], 'two\n', moveToken()), 'store.put');
        frozen(await rsv(sb, [`--driver=${source}`, 'store.put', 'mv', 'a/two'], 'two\n', moveToken()), 'store.put');
        answer(await rsv(sb, [`--driver=${source}`, 'store.batch', 'mv'], batchPayload([{ action: 'delete', key: 'a/one' }]), moveToken()), 'store.batch');
        expect((await at(sb, source, 'store.list', 'mv')).stdout).toBe(listAnswer('mv', []));
        expect((await at(sb, target, 'store.list', 'mv')).stdout).toBe(listAnswer('mv', ['a/two']));
      });
    });
  }
});
