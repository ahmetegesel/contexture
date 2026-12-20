import { join } from 'node:path';
import { beforeAll } from 'vitest';
import { placed } from '../support/drawer';
import { exec } from '../support/exec';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { posixOnly } from '../support/posix';
import { fresh } from '../support/snapshot';
import { docsStore, store } from '../support/store';
import { refused } from '../support/wire';

const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}) =>
  exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });

// store-contract's POSIX-only half: the two cases whose plants need a value the store cannot read
// and an unreadable module declaration. The contract itself lives unmarked in
// store-contract.test.ts, which holds it on posix alone; the fixture driver keeps its own
// subject cases elsewhere.
const { describe, it } = posixOnly('modes');

for (const driver of ['posix'] as const) {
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
        refused(await rsv(sb, ['storage.health', 'unit']), 'storage.health', 2, 'ERR_STORAGE_READ', "the data file of namespace 'unit' cannot be read");
      });
    });
  });
}
