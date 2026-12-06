import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { stage } from '../support/stage';
import { store } from '../support/store';
import { answer } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// the posix delete, alone or as a batch action, removes each folder it empties above the
// deleted key, never the root itself, and leaves a folder still holding anything

function plant(sb: string, rel: string, bytes: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

const tree = (dir: string): string[] => (existsSync(dir) ? readdirSync(dir, { recursive: true }).map(String).sort() : []);

async function probeStore(label: string, keys: readonly string[]): Promise<string> {
  const sb = stage('posix', label);
  dataFile(sb, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
  const s = store(sb, 'posix');
  for (const key of keys) answer(await s.put('probe', key, `${key}\n`), 'store.put');
  return sb;
}

describe('the posix delete removes the folders it empties', { concurrent: true }, () => {




  it.skipIf(ROOT_USER)('[the-engine-r-ov2vq, the-engine-r18] a batch rolled back after its delete restores the key into its folder, since the folders go only once the whole commit landed', async ({ onTestFinished }) => {
    const sb = await probeStore('prune-rollback', ['c/a', 'd/x']);
    chmodPlant(join(sb, 'probe-root/d'), 0o555, 0o755, onTestFinished);
    const r = await store(sb, 'posix').batch('probe', [
      { action: 'delete', key: 'c/a' },
      { action: 'put', key: 'd/y', value: 'refused\n' },
    ]);
    expect(r.code).toBe(2);
    expect(r.stderr).toMatch(/^store\.batch: error: action 2 \(put 'd\/y'\): .*\(ERR_STORAGE_WRITE\)\n$/);
    expect(readFileSync(join(sb, 'probe-root/c/a'), 'utf8')).toBe('c/a\n');
  });
});
