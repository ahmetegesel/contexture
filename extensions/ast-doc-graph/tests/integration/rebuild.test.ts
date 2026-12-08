import { chmodSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { index, miniRepo, readStore, STORE } from '../support/graph';

type RawStore = { symbols: { id: string }[]; format: string; sources: string[]; edges: unknown[] };

describe('a full load rebuilds the store whole', { concurrent: true }, () => {
  it('[ast-doc-graph-r6] a full run replaces every row: a stray symbol written into the store leaves on the next run', async () => {
    const repo = miniRepo('rebuild-whole');
    expect((await index(repo, ['--clean'])).code).toBe(0);
    const good = readStore(repo);
    const raw = JSON.parse(readFileSync(STORE(repo), 'utf8')) as RawStore;
    raw.symbols.push({ id: 'sym:stray.ts:stray' });
    writeFileSync(STORE(repo), JSON.stringify(raw));
    const r = await index(repo);
    expect(r.code, r.stderr).toBe(0);
    const after = readStore(repo);
    expect(after.symbols.map((s) => s.id)).toEqual(good.symbols.map((s) => s.id));
    expect(after.edges.length).toBe(good.edges.length);
  });

  it('[ast-doc-graph-r6] a load whose store write fails leaves the previous store byte equal', async () => {
    const repo = miniRepo('rebuild-atomic');
    const folder = join(repo, 'store-folder');
    const db = join(folder, 'graph.json');
    const first = await index(repo, ['--clean', '--db', db]);
    expect(first.code, first.stderr).toBe(0);
    const before = readFileSync(db);
    chmodSync(folder, 0o500);
    try {
      const r = await index(repo, ['--db', db]);
      expect(r.code).toBe(2);
      expect(r.stderr).toContain('Permission denied');
      expect(readFileSync(db).equals(before)).toBe(true);
    } finally {
      chmodSync(folder, 0o755);
    }
  });
});
