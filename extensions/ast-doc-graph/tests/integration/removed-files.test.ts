import { mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { docs, edgesOf, edgesTouching, hasSymbol, index, indexed, miniRepo, pitfalls, query, readStore, rules, STORE, writeConfiguration, writeFiles } from '../support/graph';

const unitDoc = (slug: string, header = '') =>
  [
    `@doc structural ${slug}`,
    '  repo: workspace',
    `  description: "${slug} probe"`,
    '  sources: [src/**]',
    `  keywords: [${slug}]`,
    header,
    '@contract',
    `  - rule: "${slug} holds"`,
    `    id: ${slug}-r1`,
    `    evidence: "${slug}Work"`,
    '',
    '@pitfalls',
    `  - id: ${slug}-p1`,
    `    summary: "${slug} trips"`,
    '    class: gotcha',
    '    severity: medium',
    '    trigger: "a trigger"',
    '    consequence: "a consequence"',
    `    evidence: "${slug}Work"`,
    '',
  ]
    .filter((line) => line !== '')
    .join('\n');

function twoDocs(label: string, beta = 'docs/workspace/beta.md'): string {
  const repo = sandbox(label);
  writeConfiguration(repo);
  mkdirSync(join(repo, 'docs/workspace'), { recursive: true });
  writeFileSync(join(repo, 'docs/workspace/alpha.md'), unitDoc('alpha'));
  writeFileSync(join(repo, beta), unitDoc('beta'));
  return repo;
}

function rowsOf(repo: string, unit: string, file: string): number[] {
  const store = readStore(repo);
  const files = indexed(store);
  return [
    docs(store).filter((d) => d.id === unit).length,
    rules(store).filter((r) => r.doc_id === unit).length,
    pitfalls(store).filter((p) => p.doc_id === unit).length,
    files[file] ? 1 : 0,
  ];
}

async function runIndex(repo: string, args: string[] = ['--clean']): Promise<void> {
  const r = await index(repo, args);
  expect(r.code, r.stderr).toBe(0);
}

const runs: [string, (repo: string, removed: string) => Promise<void>][] = [
  ['a full run without --clean', (repo) => indexed(repo, [])],
  ['a bare delta', (repo) => indexed(repo, ['--delta'])],
  ['a delta naming the removed file', async (repo, removed) => {
    const r = await index(repo, ['--delta', removed]);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).not.toContain('skipping');
  }],
  ["a query's inline delta", async (repo) => {
    const r = await query(repo, ['stats']);
    expect([r.code, r.stderr]).toEqual([0, '']);
  }],
];

describe('a removed corpus doc leaves the graph', { concurrent: true }, () => {
  it.each(runs)('[ast-doc-graph-r1] two docs, one removed, then %s: DOCS 1, the removed unit with its rules, pitfalls, and indexed row gone', async (_run, run) => {
    const repo = twoDocs('removed-doc');
    await runIndex(repo);
    expect(rowsOf(repo, 'doc:workspace:beta', 'docs/workspace/beta.md')).toEqual([1, 1, 1, 1]);
    rmSync(join(repo, 'docs/workspace/beta.md'));
    await run(repo, 'docs/workspace/beta.md');
    expect(docs(readStore(repo)).length).toBe(1);
    expect(rowsOf(repo, 'doc:workspace:beta', 'docs/workspace/beta.md')).toEqual([0, 0, 0, 0]);
    expect(rowsOf(repo, 'doc:workspace:alpha', 'docs/workspace/alpha.md')).toEqual([1, 1, 1, 1]);
  });

  it.each(runs.slice(1, 3))('[ast-doc-graph-r1] a removed depth-1 doc, whose unit id comes from its header, leaves after %s', async (_run, run) => {
    const repo = twoDocs('removed-flat', 'docs/beta.md');
    await runIndex(repo);
    expect(rowsOf(repo, 'doc:workspace:beta', 'docs/beta.md')).toEqual([1, 1, 1, 1]);
    rmSync(join(repo, 'docs/beta.md'));
    await run(repo, 'docs/beta.md');
    expect(rowsOf(repo, 'doc:workspace:beta', 'docs/beta.md')).toEqual([0, 0, 0, 0]);
  });

  it.each(runs.slice(1))('[ast-doc-graph-r1] a removed doc whose unit id comes from its header and differs from its file name leaves after %s', async (_run, run) => {
    const repo = twoDocs('removed-header');
    writeFileSync(join(repo, 'docs/guide.md'), unitDoc('user-guide'));
    await runIndex(repo);
    expect(rowsOf(repo, 'doc:workspace:user-guide', 'docs/guide.md')).toEqual([1, 1, 1, 1]);
    rmSync(join(repo, 'docs/guide.md'));
    await run(repo, 'docs/guide.md');
    expect(rowsOf(repo, 'doc:workspace:user-guide', 'docs/guide.md')).toEqual([0, 0, 0, 0]);
    expect(docs(readStore(repo)).length).toBe(2);
  });

  it('[ast-doc-graph-r1] a unit two files hold stays while one of them remains', async () => {
    const repo = twoDocs('removed-shared');
    writeFileSync(join(repo, 'docs/one.md'), unitDoc('shared'));
    writeFileSync(join(repo, 'docs/two.md'), unitDoc('shared'));
    await runIndex(repo);
    rmSync(join(repo, 'docs/two.md'));
    await runIndex(repo, ['--delta']);
    expect(docs(readStore(repo)).filter((d) => d.id === 'doc:workspace:shared').length).toBe(1);
    rmSync(join(repo, 'docs/one.md'));
    await runIndex(repo, ['--delta']);
    expect(docs(readStore(repo)).filter((d) => d.id === 'doc:workspace:shared').length).toBe(0);
  });

  it('[ast-doc-graph-r1] a renamed doc reads as the old removed and the new added after a bare delta, its time unchanged', async () => {
    const repo = twoDocs('renamed-doc');
    await runIndex(repo);
    renameSync(join(repo, 'docs/workspace/beta.md'), join(repo, 'docs/workspace/gamma.md'));
    await runIndex(repo, ['--delta']);
    expect(rowsOf(repo, 'doc:workspace:beta', 'docs/workspace/beta.md')).toEqual([0, 0, 0, 0]);
    expect(rowsOf(repo, 'doc:workspace:gamma', 'docs/workspace/gamma.md')).toEqual([1, 1, 1, 1]);
  });

  it('[ast-doc-graph-r1] a full run records every markdown file it walks, so a later delta finds nothing to do and leaves the store untouched', async () => {
    const repo = twoDocs('recorded-docs');
    writeFileSync(join(repo, 'docs/workspace/notes.md'), '# Notes without a unit\n');
    await runIndex(repo);
    expect(indexed(readStore(repo))['docs/workspace/notes.md']).toBeDefined();
    const before = statSync(STORE(repo)).mtimeMs;
    const r = await index(repo, ['--delta']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
    expect(statSync(STORE(repo)).mtimeMs).toBe(before);
  });

  it('[ast-doc-graph-r1] a named file the graph never held and the disk lacks is still warned and skipped', async () => {
    const repo = twoDocs('named-unknown');
    await runIndex(repo);
    const r = await index(repo, ['--delta', 'docs/workspace/nope.md']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain('Warning: target file not found, skipping: docs/workspace/nope.md');
    expect(docs(readStore(repo)).length).toBe(2);
  });

  async function removesMany(count: number): Promise<void> {
    const repo = twoDocs('removed-many');
    await runIndex(repo);
    const store = JSON.parse(readFileSync(STORE(repo), 'utf8'));
    for (let i = 0; i < count; i += 1) {
      store.indexed_files[`docs/workspace/archive/a-folder-long-enough-to-fill-a-command-line/entry-${i}.md`] = { mtime: 0, hash: '', mode: 'walk' };
    }
    writeFileSync(STORE(repo), JSON.stringify(store));
    rmSync(join(repo, 'docs/workspace/beta.md'));
    const r = await index(repo, ['--delta']);
    expect(r.code, r.stderr).toBe(0);
    expect(Object.keys(indexed(readStore(repo))).length).toBe(1);
    expect(rowsOf(repo, 'doc:workspace:beta', 'docs/workspace/beta.md')).toEqual([0, 0, 0, 0]);
  }

  it('[ast-doc-graph-r1] a delta that removes more files than one command line holds removes them all', () => removesMany(25_000));

  it('[ast-doc-graph-r1] a delta removes them all when the indexed list passes 1 MB', () => removesMany(35_000));

  it('[ast-doc-graph-r1] a delta on a graph without the recorded root (built before it) whose repository root holds none of the indexed files refuses rc 1 and leaves the graph', async () => {
    const repo = twoDocs('other-root');
    await runIndex(repo);
    const raw = JSON.parse(readFileSync(STORE(repo), 'utf8'));
    delete raw.graph_meta;
    writeFileSync(STORE(repo), JSON.stringify(raw));
    const other = sandbox('other-root-elsewhere');
    writeConfiguration(other);
    const r = await index(other, ['--delta', '--db', STORE(repo)]);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`every file the graph indexed is absent under ${other}`);
    expect(docs(readStore(repo)).length).toBe(2);
  });
});

describe('a removed or renamed TypeScript source leaves the graph', { concurrent: true }, () => {
  const symbolsIn = (repo: string, file: string): number => readStore(repo).symbols.filter((s) => s.file === file).length;

  it.each(runs)("[ast-doc-graph-r1] a removed source's symbols, edges, and indexed row leave after %s", async (_run, run) => {
    const repo = miniRepo('removed-ts');
    await runIndex(repo);
    expect(symbolsIn(repo, 'src/cart/store.ts')).toBeGreaterThan(0);
    rmSync(join(repo, 'src/cart/store.ts'));
    await run(repo, 'src/cart/store.ts');
    expect(symbolsIn(repo, 'src/cart/store.ts')).toBe(0);
    expect(edgesTouching(readStore(repo), 'src/cart/store.ts')).toEqual([]);
    expect(indexed(readStore(repo))['src/cart/store.ts']).toBeUndefined();
    expect(hasSymbol(repo, 'validateCart')).toBe(true);
  });

  it.each(runs)('[ast-doc-graph-r1] a source renamed with its time unchanged moves its rows after %s, its governance kept', async (_run, run) => {
    const repo = miniRepo('renamed-ts');
    await runIndex(repo);
    renameSync(join(repo, 'src/orders/validate.ts'), join(repo, 'src/orders/check.ts'));
    await run(repo, 'src/orders/validate.ts');
    expect(symbolsIn(repo, 'src/orders/validate.ts')).toBe(0);
    expect(edgesTouching(readStore(repo), 'src/orders/validate.ts')).toEqual([]);
    expect(readStore(repo).symbols.filter((s) => s.qname === 'validateCart').map((s) => s.file)).toEqual(['src/orders/check.ts']);
    const semantic = readStore(repo).edges.filter((e) => ['GOVERNS', 'COVERS'].includes(e.kind) && e.target === 'sym:src/orders/check.ts:validateCart');
    expect(semantic.length).toBe(2);
  });

  it('[ast-doc-graph-r1] after a removed source a query still answers the remaining symbols and reports the removed one missing', async () => {
    const repo = miniRepo('removed-query');
    await runIndex(repo);
    rmSync(join(repo, 'src/cart/store.ts'));
    const delta = await index(repo, ['--delta']);
    expect(delta.code, delta.stderr).toBe(0);
    expect((await query(repo, ['symbol', 'CartStore.save', '--no-sync'])).code).toBe(1);
    expect((await query(repo, ['symbol', 'validateCart', '--no-sync'])).code).toBe(0);
  });

  it('[ast-doc-graph-r1] a delta adds an unindexed file with an old time only inside the folders the graph covers, so an old file outside a --src-dir graph stays out', async () => {
    const repo = miniRepo('scoped-ts');
    mkdirSync(join(repo, 'tools'));
    writeFileSync(join(repo, 'tools/extra.ts'), 'export function extraWork(): number {\n  return 1;\n}\n');
    await runIndex(repo, ['--clean', '--src-dir', 'src']);
    writeFiles(repo, { 'src/orders/added.ts': 'export function addedWork(): number {\n  return 2;\n}\n' });
    const old = new Date(statSync(STORE(repo)).mtimeMs - 60_000);
    const { utimesSync } = await import('node:fs');
    for (const f of ['src/orders/added.ts', 'tools/extra.ts']) utimesSync(join(repo, f), old, old);
    await runIndex(repo, ['--delta']);
    expect(symbolsIn(repo, 'src/orders/added.ts')).toBe(1);
    expect(symbolsIn(repo, 'tools/extra.ts')).toBe(0);
  });
});
