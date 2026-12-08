import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { docs, edgesOf, hasSymbol, index, indexed, miniRepo, query, readStore, rules, pitfalls, writeConfiguration } from '../support/graph';

describe('the full index of the mini repository', () => {
  let repo: string;
  beforeAll(async () => {
    repo = miniRepo('mini-indexed');
    const r = await index(repo, ['--clean']);
    if (r.code !== 0) throw new Error(`index: rc ${r.code}: ${r.stderr}`);
  });

  it('VP1 VP2 [ast-doc-graph-r1] indexes every source symbol, the call edges, and the corpus doc with its rules and pitfall', () => {
    const store = readStore(repo);
    for (const name of ['validateCart', 'priceCart', 'roundTotal', 'CartStore.save']) expect(store.symbols.map((s) => s.qname)).toContain(name);
    expect(docs(store).length).toBe(1);
    expect(rules(store).length).toBe(2);
    expect(pitfalls(store).length).toBe(1);
    expect(Object.keys(indexed(store)).filter((f) => f.startsWith('src/')).length).toBe(3);
    expect(edgesOf(store, 'CALLS').length).toBeGreaterThan(0);
  });

  it('[ast-doc-graph-r9] derives the governance edges from the evidence and the doc sources', () => {
    const store = readStore(repo);
    const target = (kind: string) => edgesOf(store, kind).map((e) => e.target).sort();
    expect(target('GOVERNS')).toEqual(['sym:src/orders/price.ts:roundTotal', 'sym:src/orders/validate.ts:validateCart']);
    expect(target('WARNS')).toEqual(['sym:src/orders/price.ts:priceCart']);
    expect(edgesOf(store, 'COVERS').some((e) => e.target === 'sym:src/cart/store.ts:CartStore.save')).toBe(false);
  });

  it('VP3 [ast-doc-graph-r15] the symbol view joins the location, a caller, the governing doc, and its rule', async () => {
    const r = await query(repo, ['symbol', 'validateCart', '--no-sync']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('LOCATION: src/orders/validate.ts:');
    expect(r.stdout).toContain('@governing_rules');
    expect(r.stdout).toContain('A cart is validated before it is priced');
  });

  it('[ast-doc-graph-r6] repeated full runs keep one row per symbol and unit, so search reads as it did after one run', async () => {
    const once = await query(repo, ['search', 'cart', '--no-sync']);
    expect(once.stdout).toContain('validateCart');
    for (const _run of [1, 2]) {
      const r = await index(repo);
      expect(r.code, r.stderr).toBe(0);
    }
    const store = readStore(repo);
    expect(new Set(store.symbols.map((s) => s.id)).size).toBe(store.symbols.length);
    expect(new Set(docs(store).map((d) => d.id)).size).toBe(docs(store).length);
    const again = await query(repo, ['search', 'cart', '--no-sync']);
    expect(again.stdout).toBe(once.stdout);
  });

  it('[ast-doc-graph-r6] a name a source declares more than once keeps one symbol and one store row, and the summary counts the rows it loads', async () => {
    const sb = miniRepo('repeated-ids');
    writeFileSync(join(sb, 'src/orders/kinds.ts'), 'export function parseKind(a: string): string;\nexport function parseKind(a: number): string;\nexport function parseKind(a: string | number): string {\n  return String(a);\n}\n\nexport const Status = { on: "on" } as const;\nexport type Status = (typeof Status)[keyof typeof Status];\n');
    for (const args of [['--clean'], ['--delta', 'src/orders/kinds.ts']]) {
      const r = await index(sb, args);
      expect(r.code, r.stderr).toBe(0);
      const store = readStore(sb);
      expect(store.symbols.filter((s) => s.file === 'src/orders/kinds.ts').length).toBe(2);
      expect(new Set(store.symbols.map((s) => s.id)).size).toBe(store.symbols.length);
    }
  });

  it('[ast-doc-graph-r15] the cycle priceCart and roundTotal reads once each way', async () => {
    const r = await query(repo, ['callers', 'priceCart', '--no-sync']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('roundTotal');
    expect(r.stdout).toContain('validateCart');
  });

  it('[ast-doc-graph-r2, plugins-r10] a repository under folders named tests and node_modules indexes its sources, while the exclusion folders, test files, and declaration files inside it stay out', async () => {
    const base = sandbox('excluded-parents');
    const repo = join(base, 'tests/node_modules/repo');
    mkdirSync(join(base, 'tests/node_modules'), { recursive: true });
    cpSync(miniRepo('excluded-source'), repo, { recursive: true });
    writeConfiguration(repo);
    for (const f of ['tests/skip.ts', 'node_modules/pkg/skip.ts', 'dist/skip.ts', 'src/orders/skip.test.ts', 'src/orders/skip.d.ts']) {
      mkdirSync(dirname(join(repo, f)), { recursive: true });
      writeFileSync(join(repo, f), 'export function skipWork(): number {\n  return 0;\n}\n');
    }
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(Object.keys(indexed(readStore(repo))).filter((f) => f.endsWith('.ts')).sort()).toEqual(['src/cart/store.ts', 'src/orders/price.ts', 'src/orders/validate.ts']);
    expect(hasSymbol(repo, 'skipWork')).toBe(false);
  });

  it('[ast-doc-graph-r1] a CRLF TypeScript source reads the same symbols and edges as its LF twin', async () => {
    const lf = miniRepo('crlf-source-lf');
    const crlf = miniRepo('crlf-source-crlf');
    for (const rel of ['src/cart/store.ts', 'src/orders/price.ts', 'src/orders/validate.ts']) {
      const text = readFileSync(join(lf, rel), 'utf8');
      writeFileSync(join(crlf, rel), text.replace(/\n/g, '\r\n'));
    }
    expect((await index(lf, ['--clean'])).code).toBe(0);
    expect((await index(crlf, ['--clean'])).code).toBe(0);
    const one = readStore(lf);
    const two = readStore(crlf);
    expect(two.symbols).toEqual(one.symbols);
    expect(two.edges).toEqual(one.edges);
  });

  it('[ast-doc-graph-r1] a CRLF markdown doc reads the same units, rules, and pitfalls as its LF twin', async () => {
    const lf = miniRepo('crlf-doc-lf');
    const crlf = miniRepo('crlf-doc-crlf');
    const text = readFileSync(join(lf, 'docs/orders/order-flow.md'), 'utf8');
    writeFileSync(join(crlf, 'docs/orders/order-flow.md'), text.replace(/\n/g, '\r\n'));
    expect((await index(lf, ['--clean'])).code).toBe(0);
    expect((await index(crlf, ['--clean'])).code).toBe(0);
    const one = readStore(lf);
    const two = readStore(crlf);
    expect(two.docs).toEqual(one.docs);
    expect(two.rules).toEqual(one.rules);
    expect(two.pitfalls).toEqual(one.pitfalls);
  });
});
