import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { docs, edgesOf, edgesTouching, hasSymbol, index, indexed, miniRepo, pitfalls, readStore, rules, symbolsOf, touch } from '../support/graph';

const SRC = (repo: string) => join(repo, 'src');

describe('the graph store over the mini repository', () => {
  let repo: string;
  beforeAll(async () => {
    repo = miniRepo('schema-store');
    const r = await index(repo, ['--clean']);
    if (r.code !== 0) throw new Error(`index: rc ${r.code}: ${r.stderr}`);
  });

  it('TD1 a full index writes one versioned JSON store with the graph keys', () => {
    const store = readStore(repo);
    expect(store.format).toBe('graph/1');
    for (const key of ['sources', 'symbols', 'edges', 'docs', 'rules', 'pitfalls', 'graph_meta', 'indexed_files']) expect(store).toHaveProperty(key);
    expect(store.sources).toEqual(['src/cart/store.ts', 'src/orders/price.ts', 'src/orders/validate.ts']);
  });

  it('TD3 [ast-doc-graph-r15] every symbol row carries the id, the name, the qualified name, the file, and its lines', () => {
    const store = readStore(repo);
    expect(store.symbols.length).toBeGreaterThan(0);
    for (const symbol of store.symbols) {
      expect(symbol.id).toBe(`sym:${symbol.file}:${symbol.qname}`);
      expect(symbol.line_start).toBeLessThanOrEqual(symbol.line_end);
    }
    for (const name of ['validateCart', 'priceCart', 'roundTotal', 'CartStore.save']) expect(store.symbols.map((s) => s.qname)).toContain(name);
  });

  it('TD4 the docs side carries the unit, its two rules, and its pitfall', () => {
    const store = readStore(repo);
    expect(docs(store).map((d) => d.id)).toEqual(['doc:orders:order-flow']);
    expect(rules(store).length).toBe(2);
    expect(pitfalls(store).length).toBe(1);
    for (const rule of rules(store)) expect(rule.doc_id).toBe('doc:orders:order-flow');
    expect(pitfalls(store)[0].type).toBe('gotcha');
  });

  it('TD7 [ast-doc-graph-r9] the derived edges link the rule and the pitfall to the symbol and the doc to its coverage', () => {
    const store = readStore(repo);
    const target = (kind: string) => edgesOf(store, kind).map((e) => e.target);
    expect(target('GOVERNS').sort()).toEqual(['sym:src/orders/price.ts:roundTotal', 'sym:src/orders/validate.ts:validateCart']);
    expect(target('WARNS')).toEqual(['sym:src/orders/price.ts:priceCart']);
    expect(edgesOf(store, 'COVERS').some((e) => e.target === 'sym:src/cart/store.ts:CartStore.save')).toBe(false);
  });

  it('TD8 [ast-doc-graph-r6] a second full run replaces the store whole: one row per id, the same counts', async () => {
    const once = readStore(repo);
    const r = await index(repo);
    expect(r.code, r.stderr).toBe(0);
    const twice = readStore(repo);
    expect(twice.symbols.length).toBe(once.symbols.length);
    expect(new Set(twice.symbols.map((s) => s.id)).size).toBe(twice.symbols.length);
    expect(twice.edges.length).toBe(once.edges.length);
    expect(twice.sources).toEqual(once.sources);
  });

  it('TD9 [ast-doc-graph-r6] indexed_files holds every discovered source and the doc file, each with its mtime, hash, and mode', () => {
    const files = indexed(readStore(repo));
    expect(Object.keys(files).sort()).toEqual(['docs/orders/order-flow.md', 'src/cart/store.ts', 'src/orders/price.ts', 'src/orders/validate.ts']);
    for (const row of Object.values(files)) {
      expect(row.hash).toMatch(/^[0-9a-f]{64}$/);
      expect(row.mode).toBe('walk');
      expect(row.mtime).toBeGreaterThan(0);
    }
  });

  it('TD10 [ast-doc-graph-r6] a delta that removes a source removes its symbol, its inbound and outbound edges, and its indexed row', async () => {
    const before = readStore(repo);
    expect(edgesTouching(before, 'src/orders/validate.ts').length).toBeGreaterThan(0);
    rmSync(join(SRC(repo), 'orders/validate.ts'));
    touch(repo, 'src/orders/price.ts');
    const r = await index(repo, ['--delta']);
    expect(r.code, r.stderr).toBe(0);
    const after = readStore(repo);
    expect(hasSymbol(repo, 'validateCart')).toBe(false);
    expect(edgesTouching(after, 'src/orders/validate.ts')).toEqual([]);
    expect(indexed(after)['src/orders/validate.ts']).toBeUndefined();
    expect(hasSymbol(repo, 'priceCart')).toBe(true);
  });

  it('TD11 [ast-doc-graph-r6] a delta that removes the doc removes its rules, pitfall, and semantic edges', async () => {
    rmSync(join(repo, 'docs/orders/order-flow.md'));
    touch(repo, 'src/cart/store.ts');
    const r = await index(repo, ['--delta']);
    expect(r.code, r.stderr).toBe(0);
    const after = readStore(repo);
    expect(docs(after)).toEqual([]);
    expect(rules(after)).toEqual([]);
    expect(pitfalls(after)).toEqual([]);
    expect(after.edges.filter((e) => ['GOVERNS', 'WARNS', 'COVERS'].includes(e.kind))).toEqual([]);
    expect(symbolsOf(after, 'priceCart').length).toBe(1);
  });
});
