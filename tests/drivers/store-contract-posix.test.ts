import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { namespaceLock, placed } from '../support/drawer';
import { holdLock, sleepShim } from '../support/locks';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { posixOnly } from '../support/posix';
import { sandbox } from '../support/sandbox';
import { fresh } from '../support/snapshot';
import { DRIVERS } from '../support/stage';
import { docsStore, store } from '../support/store';
import { answer, refused, refusedLike } from '../support/wire';

// store-contract's POSIX-only half: the three cases whose plants need file modes, a value the
// store cannot read, an unreadable module declaration, and the lock found by the one folder rule
// with an unwritable scratch folder. The contract itself lives unmarked in
// store-contract.test.ts, so the hosted Windows rows run it on the native posix driver; the
// fixture half joins that walk locally, where both drivers are selected.
const { describe, it } = posixOnly('modes');

async function healthOf(s: ReturnType<typeof store>, namespace: string): Promise<{ driver: string; health: string; detail: string; store: string }> {
  const a = answer(await s.op('storage.health', [namespace]), 'storage.health');
  expect(a.detail, 'a health detail names no folder').not.toMatch(/[\\/]/);
  return a;
}

for (const driver of DRIVERS) {
  describe(`the store contract's POSIX modes on ${driver}`, { concurrent: true }, () => {
    let empty: string;
    let keyed: string;
    beforeAll(async () => {
      [empty, keyed] = await Promise.all([docsStore(driver, false), docsStore(driver, true)]);
    });

    describe('faults the driver re-frames', () => {
      it.skipIf(ROOT_USER)('[the-engine-r21] a value the store cannot read leaves no partial scan answer and names the first such key', async ({ onTestFinished }) => {
        const sb = fresh(keyed);
        chmodPlant(join(sb, placed(driver, 'docs/workspace/a.md')), 0o000, 0o644, onTestFinished);
        const r = await store(sb, driver).scan('docs');
        refused(r, 'store.scan', 2, 'ERR_STORAGE_READ', "cannot read key 'workspace/a' in namespace 'docs'");
      });
    });

    describe('the card and the health', () => {
      it.skipIf(ROOT_USER)('[the-engine-r24] refuses rc 2 ERR_STORAGE_READ naming why when the core cannot read the namespace\'s declaration', async ({ onTestFinished }) => {
        const sb = fresh(empty);
        chmodPlant(join(sb, '.contexture/modules/unit/data'), 0o000, 0o644, onTestFinished);
        refused(await store(sb, driver).op('storage.health', ['unit']), 'storage.health', 2, 'ERR_STORAGE_READ', "the data file of namespace 'unit' cannot be read");
      });

      it.skipIf(ROOT_USER)('[the-engine-r24] finds the lock by the one folder rule: with the drawer\'s scratch folder unwritable, under the per-user folder in the system temp', async ({ onTestFinished }) => {
        const sb = fresh(keyed);
        const temp = sandbox('lock-temp');
        const s = store(sb, driver, { TMPDIR: temp });
        answer(await s.put('docs', 'workspace/held', 'x\n'), 'store.put');
        holdLock(sb, namespaceLock('docs'), 'live');
        chmodPlant(join(sb, '.contexture/tmp'), 0o555, 0o755, onTestFinished);
        expect((await healthOf(s, 'docs')).health).toBe('ok');
        const lock = join(temp, `contexture-${process.env.USER ?? ''}`, 'locks', namespaceLock('docs'));
        mkdirSync(lock, { recursive: true });
        writeFileSync(join(lock, 'pid'), `${process.pid}\n`);
        expect((await healthOf(s, 'docs')).health).toBe('locked');
        // a held lock's wait is a real minute and a host stretching a 100 ms sleep takes longer,
        // so the call's own bound leaves room for the wait, never for a hang
        refusedLike(await store(sb, driver, { ...sleepShim(), TMPDIR: temp }, 240_000).put('docs', 'workspace/held', 'y\n'), 'store.put', 2, 'ERR_STORAGE_LOCKED');
      });
    });
  });
}
