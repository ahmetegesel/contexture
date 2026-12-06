import { mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, beforeAll, expect } from 'vitest';
import { fileKey } from '../support/keys';
import { ROOT_USER } from '../support/plants';
import { manifestPlant } from '../support/record-driver';
import { fresh } from '../support/snapshot';
import { DRIVERS, type Driver } from '../support/stage';
import { docsStore, store } from '../support/store';
import { answer, refused, refusedLike } from '../support/wire';


function walk(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? [join(dir, e.name), ...walk(join(dir, e.name))] : [join(dir, e.name)]));
}

const batchStages = (sb: string) => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('store-batch.'));

async function seeded(snapshot: string, driver: Driver, keys: Record<string, string>): Promise<string> {
  const sb = fresh(snapshot);
  const s = store(sb, driver);
  for (const [key, value] of Object.entries(keys)) answer(await s.put('docs', key, value), 'store.put');
  return sb;
}

async function bytesOf(sb: string, driver: Driver, keys: string[]): Promise<string[]> {
  return Promise.all(keys.map(async (k) => (await store(sb, driver).get('docs', k)).stdout));
}

const OLD = { 'workspace/x': 'old x\n', 'workspace/y': 'old y\n' };
const NEW = [{ action: 'put', key: 'workspace/x', value: 'new x\n' }, { action: 'put', key: 'workspace/y', value: 'new y\n' }] as const;

describe.skipIf(ROOT_USER)('posix write faults', { concurrent: true }, () => {
  let empty: string;
  beforeAll(async () => {
    empty = await docsStore('posix', false);
  });


  it('[the-engine-r19] a landed put leaves no temp under the store root', async () => {
    const sb = await seeded(empty, 'posix', { 'workspace/a': 'a\n', 'workspace/b': 'b\n' });
    answer(await store(sb, 'posix').put('docs', 'workspace/a', 'a2\n'), 'store.put');
    expect(walk(join(sb, 'docs')).map((p) => fileKey(p).slice(fileKey(sb).length))).toEqual(['/docs/workspace', '/docs/workspace/a.md', '/docs/workspace/b.md']);
  });


  it('[the-engine-r18, the-engine-r19] a rename failing between the batch renames rolls the first back and leaves no stage', async () => {
    const sb = await seeded(empty, 'posix', { 'workspace/x': 'old x\n' });
    mkdirSync(join(sb, 'docs/workspace/y.md/held'), { recursive: true });
    const r = await store(sb, 'posix').batch('docs', NEW);
    refused(r, 'store.batch', 2, 'ERR_STORAGE_WRITE', "action 2 (put 'workspace/y'): the storage write of key 'workspace/y' failed");
    expect(await bytesOf(sb, 'posix', ['workspace/x'])).toEqual(['old x\n']);
    expect(batchStages(sb)).toEqual([]);
  });


});

// the native posix driver keeps its batch manifest in process, so the planted append failure is
// never read there; the case proves the batch still lands whole through the native driver
for (const driver of DRIVERS.filter((d) => d === 'posix')) {
  describe.skipIf(ROOT_USER)(`a batch on ${driver} whose manifest append fails after its first action`, { concurrent: true }, () => {
    let empty: string;
    beforeAll(async () => {
      empty = await docsStore(driver, false);
    });

    it('[the-engine-r18, the-engine-r21] lands whole or refuses rc 2 with its one line and nothing written', async () => {
      const sb = await seeded(empty, driver, OLD);
      const r = await store(sb, driver, manifestPlant()).batch('docs', NEW);
      const after = await bytesOf(sb, driver, Object.keys(OLD));
      expect([Object.values(OLD), NEW.map((a) => a.value)], `rc ${r.code} [${r.stdout}] [${r.stderr}]`).toContainEqual(after);
      if (r.code === 0) {
        answer(r, 'store.batch');
        expect(after).toEqual(NEW.map((a) => a.value));
      } else {
        refusedLike(r, 'store.batch', 2, 'ERR_STORAGE_WRITE', "action 2 (put 'workspace/y'): ");
        expect(after).toEqual(Object.values(OLD));
      }
    });
  });
}
