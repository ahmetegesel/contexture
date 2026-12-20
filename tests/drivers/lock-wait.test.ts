import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { driverOp } from '../support/driver';
import { lockPath, namespaceLock, unitLock } from '../support/drawer';
import { holdLock, sleepShim } from '../support/locks';
import { stage } from '../support/stage';
import { answer, payload } from '../support/wire';

const unitPayload = () => payload().kv('objective', 'lock wait').kv('attention', 'lock wait').kv('date', '2026-11-06').toString();
const taskPayload = () => payload().kv('objective', 'a task under the lock').toString();
const entryPayload = () => payload().kv('what', 'an entry under the lock').kv('thread', 'none').kv('date', '2026-11-06').kv('epoch', '1793950000').toString();

async function lockedUnit(): Promise<string> {
  const sb = stage();
  answer(await data(sb, 'session.create', ['lw-unit'], unitPayload()), 'session.create');
  return sb;
}

describe.concurrent('the unit lock wait', () => {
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
  for (const driver of ['posix'] as const) {
    describe(driver, () => {
      it('[the-engine-r18] a lock whose holder pid is gone is removed at once and store.put lands', async () => {
        const sb = stage(driver);
        holdLock(sb, namespaceLock('unit'), 'dead');
        answer(await driverOp(sb, driver, 'store.put', ['unit', 'lw-unit/note'], 'lands\n'), 'store.put');
        expect(existsSync(lockPath(sb, namespaceLock('unit')))).toBe(false);
      });

      it('[the-engine-r18] a pid-less lock is removed after its grace and store.put lands', async () => {
        const sb = stage(driver);
        holdLock(sb, namespaceLock('unit'), 'pidless');
        answer(await driverOp(sb, driver, 'store.put', ['unit', 'lw-unit/note'], 'lands\n', sleepShim()), 'store.put');
        expect(existsSync(lockPath(sb, namespaceLock('unit')))).toBe(false);
      });
    });
  }
});

describe.concurrent('the unit locks and the namespace locks never share a folder, whatever the unit is named', () => {
  for (const driver of ['posix'] as const) {
    describe(driver, () => {
      it('[the-engine-r18] a unit named store-unit bootstraps and takes writes like any other, and leaves no lock behind', async () => {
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
