import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { fileKey } from '../support/keys';
import { stage } from '../support/stage';
import { store } from '../support/store';
import { answer } from '../support/wire';


// the posix delete, alone or as a batch action, removes each folder it empties above the
// deleted key, never the root itself, and leaves a folder still holding anything. The prune's
// grammar and the delete-then-failed-put rollback live in ctx/tests/batch_recovery.rs; this file
// keeps the shipped batch answer through the store door.

// the record spelling: a tree entry is compared by its forward-slashed key, never the host path
const tree = (dir: string): string[] => (existsSync(dir) ? readdirSync(dir, { recursive: true }).map(String).map(fileKey).sort() : []);

async function probeStore(label: string, keys: readonly string[]): Promise<string> {
  const sb = stage('posix', label);
  dataFile(sb, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
  const s = store(sb, 'posix');
  for (const key of keys) answer(await s.put('probe', key, `${key}\n`), 'store.put');
  return sb;
}

describe('the posix delete removes the folders it empties', { concurrent: true }, () => {
  it('[the-engine-r-ov2vq] a batch emptying two folders removes both and keeps the folder its put fills and the one it leaves holding a record', async () => {
    const sb = await probeStore('prune-batch', ['x/1', 'y/1', 'z/1', 'z/2']);
    const r = await store(sb, 'posix').batch('probe', [
      { action: 'delete', key: 'x/1' },
      { action: 'delete', key: 'y/1' },
      { action: 'delete', key: 'z/1' },
      { action: 'delete', key: 'z/2' },
      { action: 'put', key: 'z/3', value: 'refill\n' },
    ]);
    expect(answer(r, 'store.batch')).toEqual({ namespace: 'probe', actions: 5 });
    expect(tree(join(sb, 'probe-root'))).toEqual(['z', 'z/3']);
  });
});
