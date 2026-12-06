import { existsSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { driverOp } from '../support/driver';
import { lockPath, namespaceLock, unitLock } from '../support/drawer';
import { holdLock, sleepCounter, sleepShim } from '../support/locks';
import { fixtureOnly } from '../support/posix';
import { ALL_DRIVERS, FIXTURE_DRIVER_REASON, FIXTURE_SELECTED, stage } from '../support/stage';
import { answer, payload, refused } from '../support/wire';

const { describe: fixtureDescribe, it: fixtureIt } = fixtureOnly(FIXTURE_SELECTED, FIXTURE_DRIVER_REASON);

const WAIT_S = 60;
// a shell wait polls 600 times, one sleep 0.1 between polls
const POLLS = WAIT_S * 10;

async function timed<T>(call: () => Promise<T>): Promise<[T, number]> {
  const t0 = performance.now();
  const r = await call();
  return [r, performance.now() - t0];
}

const unitPayload = () => payload().kv('objective', 'lock wait').kv('attention', 'lock wait').kv('date', '2026-11-06').toString();
const taskPayload = () => payload().kv('objective', 'a task under the lock').toString();
const entryPayload = () => payload().kv('what', 'an entry under the lock').kv('thread', 'none').kv('date', '2026-11-06').kv('epoch', '1793950000').toString();

async function lockedUnit(): Promise<string> {
  const sb = stage();
  answer(await data(sb, 'session.create', ['lw-unit'], unitPayload()), 'session.create');
  return sb;
}

describe.concurrent('the unit lock wait', () => {
  // the native record layer sleeps in process, so its wait is the whole 60 s wall clock, a lower
  // bound no load breaks; the shell's poll count is not the promise, the wall clock is
  it(`[the-engine-r18] a live holder refuses the next writer ERR_STORAGE_LOCKED after its ${WAIT_S} s wall clock, and nothing lands`, { timeout: (WAIT_S + 60) * 1000 }, async () => {
    const sb = await lockedUnit();
    const release = holdLock(sb, unitLock('lw-unit'), 'live');
    const [r, ms] = await timed(() => data(sb, 'task.add', ['lw-unit', 'lw-task'], taskPayload()));
    refused(r, 'task.add', 2, 'ERR_STORAGE_LOCKED', `the unit lock of 'lw-unit' is held (${WAIT_S} s timeout)`);
    expect(ms, `waited ${ms} ms`).toBeGreaterThanOrEqual(WAIT_S * 1000 * 0.95);
    expect(existsSync(lockPath(sb, unitLock('lw-unit')))).toBe(true);
    release();
    refused(await data(sb, 'task.get', ['lw-unit', 'lw-task']), 'task.get', 1, 'ERR_ENTITY_NOT_FOUND', "task 'lw-task' not found in unit 'lw-unit'");
  });

  it('[the-engine-r18] a lock whose holder pid is gone is removed at once and the write lands', async () => {
    const sb = await lockedUnit();
    holdLock(sb, unitLock('lw-unit'), 'dead');
    answer(await data(sb, 'task.add', ['lw-unit', 'lw-task'], taskPayload()), 'task.add');
    expect(existsSync(lockPath(sb, unitLock('lw-unit')))).toBe(false);
  });

  it('[the-engine-r18] a pid-less lock is removed after its grace and the write lands', async () => {
    const sb = await lockedUnit();
    holdLock(sb, unitLock('lw-unit'), 'pidless');
    answer(await data(sb, 'task.add', ['lw-unit', 'lw-task'], taskPayload(), sleepShim()), 'task.add');
    expect(existsSync(lockPath(sb, unitLock('lw-unit')))).toBe(false);
  });
});

describe.concurrent('the namespace lock wait', () => {
  for (const driver of ALL_DRIVERS) {
    const d = driver === 'fixture' ? fixtureDescribe : describe;
    const i = driver === 'fixture' ? fixtureIt : it;
    d(driver, () => {
      // the shell fixture sleeps through the sleep command, so its wait is counted in polls under
      // the sleep shim; the native posix driver sleeps in process, so its wait is the whole 60 s,
      // a lower bound no load breaks
      i(`[the-engine-r18] a live holder refuses store.put ERR_STORAGE_LOCKED after its ${WAIT_S} s wait, and nothing lands`, { timeout: (WAIT_S + 180) * 1000 }, async () => {
        const sb = stage(driver);
        const release = holdLock(sb, namespaceLock('unit'), 'live');
        const sleep = sleepCounter();
        // a held lock's wait is a real minute and a host stretching a 100 ms sleep takes longer,
        // so the call's own bound leaves room for the wait, never for a hang
        const [r, ms] = await timed(() => driverOp(sb, driver, 'store.put', ['unit', 'lw-unit/note'], 'never lands\n', driver === 'fixture' ? sleep.env : {}, (WAIT_S + 180) * 1000));
        refused(r, 'store.put', 2, 'ERR_STORAGE_LOCKED', `the storage layer's namespace 'unit' is locked (${WAIT_S} s timeout)`);
        if (driver === 'fixture') expect(sleep.calls()).toBe(POLLS);
        else expect(ms, `waited ${ms} ms`).toBeGreaterThanOrEqual(WAIT_S * 1000 * 0.95);
        release();
        refused(await driverOp(sb, driver, 'store.get', ['unit', 'lw-unit/note']), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'lw-unit/note' not found in namespace 'unit'");
      });

      i('[the-engine-r18] a lock whose holder pid is gone is removed at once and store.put lands', async () => {
        const sb = stage(driver);
        holdLock(sb, namespaceLock('unit'), 'dead');
        answer(await driverOp(sb, driver, 'store.put', ['unit', 'lw-unit/note'], 'lands\n'), 'store.put');
        expect(existsSync(lockPath(sb, namespaceLock('unit')))).toBe(false);
      });

      i('[the-engine-r18] a pid-less lock is removed after its grace and store.put lands', async () => {
        const sb = stage(driver);
        holdLock(sb, namespaceLock('unit'), 'pidless');
        answer(await driverOp(sb, driver, 'store.put', ['unit', 'lw-unit/note'], 'lands\n', sleepShim()), 'store.put');
        expect(existsSync(lockPath(sb, namespaceLock('unit')))).toBe(false);
      });
    });
  }
});

describe.concurrent('the unit locks and the namespace locks never share a folder, whatever the unit is named', () => {
  for (const driver of ALL_DRIVERS) {
    const d = driver === 'fixture' ? fixtureDescribe : describe;
    const i = driver === 'fixture' ? fixtureIt : it;
    d(driver, () => {
      i('[the-engine-r18] a unit named store-unit bootstraps and takes writes like any other, and leaves no lock behind', async () => {
        const sb = stage(driver);
        const shim = sleepShim();
        answer(await data(sb, 'session.create', ['store-unit'], unitPayload(), shim), 'session.create');
        answer(await data(sb, 'task.add', ['store-unit', 'su-task'], taskPayload(), shim), 'task.add');
        answer(await data(sb, 'entry.record', ['store-unit'], entryPayload(), shim), 'entry.record');
        expect(answer(await data(sb, 'task.get', ['store-unit', 'su-task']), 'task.get').task.slug).toBe('su-task');
        expect(existsSync(lockPath(sb, unitLock('store-unit')))).toBe(false);
        expect(existsSync(lockPath(sb, namespaceLock('unit')))).toBe(false);
      });
    });
  }

  it('[the-engine-r18] a unit named after another namespace lock (store-docs) writes while a live writer holds that namespace lock', async () => {
    const sb = stage();
    const release = holdLock(sb, namespaceLock('docs'), 'live');
    answer(await data(sb, 'session.create', ['store-docs'], unitPayload(), sleepShim()), 'session.create');
    expect(existsSync(lockPath(sb, namespaceLock('docs')))).toBe(true);
    release();
  });
});
