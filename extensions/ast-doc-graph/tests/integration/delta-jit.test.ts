import { readFileSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { binary, docsRepo, hasSymbol, index, indexed, miniRepo, query, readStore, STORE, touch } from '../support/graph';

function edit(repo: string, rel: string, text: string): void {
  const path = join(repo, rel);
  writeFileSync(path, readFileSync(path, 'utf8') + text);
  const later = new Date(statSync(STORE(repo)).mtimeMs + 10_000);
  utimesSync(path, later, later);
}

describe('the delta index and the just-in-time freshness', { concurrent: true }, () => {
  async function indexedMini(): Promise<string> {
    const sb = miniRepo('mini-delta');
    const r = await index(sb, ['--clean']);
    if (r.code !== 0) throw new Error(`index: rc ${r.code}: ${r.stderr}`);
    return sb;
  }

  it('VP11 [ast-doc-graph-r1, ast-doc-graph-r6] --delta on one file adds its new symbol, keeps an unrelated one, and refreshes its indexed_files row', async () => {
    const sb = await indexedMini();
    const before = indexed(readStore(sb))['src/orders/validate.ts'].mtime;
    edit(sb, 'src/orders/validate.ts', '\nexport function checkCart(cart: { id: string }): boolean {\n  return validateCart(cart);\n}\n');
    const r = await index(sb, ['--delta', 'src/orders/validate.ts']);
    expect(r.code, r.stderr).toBe(0);
    expect(hasSymbol(sb, 'checkCart')).toBe(true);
    expect(hasSymbol(sb, 'CartStore.save')).toBe(true);
    expect(indexed(readStore(sb))['src/orders/validate.ts'].mtime).not.toBe(before);
  });

  it('VP12 [ast-doc-graph-r16] a query micro-syncs one dirty file before it answers', async () => {
    const sb = await indexedMini();
    edit(sb, 'src/cart/store.ts', '\nexport function emptyCart(): number[] {\n  return [];\n}\n');
    expect(hasSymbol(sb, 'emptyCart')).toBe(false);
    const r = await query(sb, ['symbol', 'emptyCart']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('LOCATION: src/cart/store.ts:');
    expect(hasSymbol(sb, 'emptyCart')).toBe(true);
  });

  it('VP13 [ast-doc-graph-r16] three dirty files print the advisory and sync nothing', async () => {
    const sb = await indexedMini();
    edit(sb, 'src/cart/store.ts', '\nexport const one = 1;\n');
    edit(sb, 'src/orders/price.ts', '\nexport const two = 2;\n');
    edit(sb, 'src/orders/validate.ts', '\nexport const three = 3;\n');
    const r = await query(sb, ['stats']);
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('[ast-doc-graph: 3 files modified since last index. Run ctx ast-doc-graph index --delta to refresh]');
    expect(hasSymbol(sb, 'one')).toBe(false);
  });

  it('[ast-doc-graph-r16] null check: a clean graph prints no advisory and syncs nothing', async () => {
    const sb = await indexedMini();
    const r = await query(sb, ['stats']);
    expect([r.code, r.stderr]).toEqual([0, '']);
  });

  it('[ast-doc-graph-r1] a delta summary names the changed file, the updated symbols, and the total edges', async () => {
    const sb = await indexedMini();
    edit(sb, 'src/orders/price.ts', '\nexport function priceAgain(): number {\n  return 1;\n}\n');
    const r = await index(sb, ['--delta', '--file', 'src/orders/price.ts']);
    expect(r.code, r.stderr).toBe(0);
    for (const line of ['@graph_loaded', '  MODE: delta', '  MODIFIED_FILES: 1', '    src/orders/price.ts', '  UPDATED_SYMBOLS: ', '  TOTAL_EDGES: ']) expect(r.stdout.split('\n').some((l) => l.startsWith(line))).toBe(true);
  });

  it('[ast-doc-graph-r1] a delta with no dirty file prints nothing and leaves the store byte equal', async () => {
    const sb = await indexedMini();
    const before = readFileSync(STORE(sb));
    const r = await index(sb, ['--delta']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
    expect(readFileSync(STORE(sb)).equals(before)).toBe(true);
  });

  it('[ast-doc-graph-r16] a failed inline delta prints one stderr line naming the failure and the delta to run, and the query answers rc 0 from the graph as it stands', async () => {
    const sb = docsRepo('sync-failed');
    const full = await index(sb, ['--clean']);
    expect(full.code, full.stderr).toBe(0);
    edit(sb, 'docs/orders/order-flow.md', '\n');
    const stray = sandbox('sync-failed-stray');
    const r = await exec(binary(), ['query', 'stats', '--db', STORE(sb)], { cwd: sb, env: { CTX_ROOT: stray } });
    expect(r.code).toBe(0);
    expect(r.stdout.split('\n')).toContain('  RULES: 2');
    expect(r.stderr).toContain('[ast-doc-graph: the inline delta index failed (rc 1: Error: ');
    expect(r.stderr).toContain('answering from the graph as it stands');
  });
});
