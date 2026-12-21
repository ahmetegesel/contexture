import { copyFileSync } from 'node:fs';
import { join } from 'node:path';
import { DOCS_SHAPED, dataFile } from './data-file';
import { driverOp } from './driver';
import type { Run } from './exec';
import { isLinkedToBinary, replacePlaced, restorePlaced } from './placed';
import { seed } from './snapshot';
import type { Driver } from './stage';
import { answer, b64 } from './wire';

export type Action = { action: 'put'; key: string; value: Buffer | string } | { action: 'delete'; key: string };

export function batchPayload(actions: readonly Action[]): string {
  return actions.map((a) => (a.action === 'put' ? `action=put\nkey=${a.key}\nvalue_b64=${b64(a.value)}\n` : `action=delete\nkey=${a.key}\n`)).join('');
}

export function store(sb: string, driver: Driver, env: Record<string, string> = {}, timeout?: number) {
  const op = (name: string, args: readonly string[], input: string | Buffer = '') => driverOp(sb, driver, name, args, input, env, timeout);
  return {
    put: (ns: string, key: string, value: Buffer | string, ...flags: string[]): Promise<Run> => op('store.put', [ns, key, ...flags], value),
    get: (ns: string, key: string): Promise<Run> => op('store.get', [ns, key]),
    del: (ns: string, key: string, ...flags: string[]): Promise<Run> => op('store.delete', [ns, key, ...flags]),
    list: (...args: string[]): Promise<Run> => op('store.list', args),
    scan: (...args: string[]): Promise<Run> => op('store.scan', args),
    batch: (ns: string, actions: readonly Action[] | string): Promise<Run> =>
      op('store.batch', [ns], typeof actions === 'string' ? actions : batchPayload(actions)),
    search: (ns: string, mode: string, limit: string, input: string): Promise<Run> => op('store.search', [ns, mode, limit], input),
    op,
  };
}

export const DOCS_KEYS: [string, Buffer][] = [
  ['workspace/B', Buffer.from('B\n')],
  ['workspace/a', Buffer.from('a\n')],
  ['workspace/aa', Buffer.from('aa\n')],
  ['workspace/binary', Buffer.from([0x61, 0x00, 0x62, 0xff])],
  ['workspace/q.uote', Buffer.from('quote\n')],
  ['workspace/u_n-1', Buffer.from('turkce\n')],
];

export const listAnswer = (ns: string, keys: readonly string[]) => `${JSON.stringify({ namespace: ns, keys })}\n`;

export function docsStore(driver: Driver, withKeys: boolean): Promise<string> {
  return seed(async (sb) => {
    dataFile(sb, 'extensions', 'docs', DOCS_SHAPED);
    if (!withKeys) return;
    const s = store(sb, driver);
    for (const [key, value] of DOCS_KEYS) answer(await s.put('docs', key, value), 'store.put');
  }, driver, withKeys ? 'docs-keys' : 'docs-store');
}

// plantScript: one storage core helper replaced in the sandbox; the product file driver is the
// one implementation (the fixture driver is the thin second driver with no scripts folder of its
// own); the plant must run on a copy-mode sandbox
// (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the placed entry is a private
// copy, never a hard link to the shared binary; replacePlaced and restorePlaced refuse a target
// link loudly, and the restore copies the saved file back
export function plantScript(sb: string, script: string, body: string, driver: Driver = 'posix'): () => void {
  const path = join(sb, driver === 'fixture' ? '.contexture/extensions/storage/drivers/fixture/scripts' : '.contexture/storage/scripts', script);
  if (isLinkedToBinary(path)) {
    throw new Error(`plantScript: ${path} is a hard link to the shared binary; the sandbox must be staged in copy mode before planting`);
  }
  const saved = `${path}.real`;
  copyFileSync(path, saved);
  const linked = false;
  replacePlaced(path, `#!/bin/sh\n${body}\n`);
  return () => restorePlaced(path, saved, linked);
}
