import { appendFileSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { docs, hasSymbol, index, query, queryOn, readStore, STORE, writeConfiguration, writeFiles } from '../support/graph';

const unitDoc = (slug: string) =>
  [
    `@doc structural ${slug}`,
    '  repo: workspace',
    `  description: "${slug} probe"`,
    '  sources: [src/**]',
    `  keywords: [${slug}]`,
    '@contract',
    `  - rule: "${slug} holds"`,
    `    evidence: "${slug}Work"`,
    '',
  ].join('\n');

const fn = (name: string) => `export function ${name}(): number {\n  return 1;\n}\n`;

function twoDocs(repo: string): string {
  writeConfiguration(repo);
  return writeFiles(repo, { 'docs/workspace/alpha.md': unitDoc('alpha'), 'docs/workspace/beta.md': unitDoc('beta') });
}

function sourcesRepo(label: string): string {
  const repo = sandbox(label);
  writeConfiguration(repo);
  return writeFiles(repo, { 'src/orders/order.ts': fn('orderWork'), 'tools/a.ts': fn('toolWork') });
}

function later(repo: string, store: string, rel: string, text = ''): void {
  if (text) appendFileSync(join(repo, rel), text);
  const t = new Date(statSync(store).mtimeMs + 10_000);
  utimesSync(join(repo, rel), t, t);
}

const noRecord = (guess: string) =>
  `[ast-doc-graph: the graph records no repository root, so its refresh takes ${guess} as a guess and removes no file. Run a full ctx ast-doc-graph index of the repository to record its root]\n`;

const symbolsIn = (repo: string, prefix: string): number => readStore(repo).symbols.filter((s) => s.file.startsWith(prefix)).length;

async function indexed(repo: string, args: string[]): Promise<void> {
  const r = await index(repo, args);
  expect(r.code, r.stderr).toBe(0);
}

function outsideStore(label: string, slugs = ['alpha', 'beta']): { repo: string; other: string; db: string } {
  const repo = sandbox(`${label}-repo`);
  writeConfiguration(repo);
  writeFiles(repo, Object.fromEntries(slugs.map((s) => [`docs/workspace/${s}.md`, unitDoc(s)])));
  const other = sandbox(`${label}-store`);
  writeConfiguration(other);
  writeFiles(other, { 'docs/workspace/alpha.md': unitDoc('alpha') });
  return { repo, other, db: join(other, 'store', 'graph.json') };
}

describe('the recorded repository root', { concurrent: true }, () => {
  it('[ast-doc-graph-r1] a full index records the repository root and the source scan root as absolute paths, one record a later full index replaces', async () => {
    const repo = twoDocs(sandbox('recorded-row'));
    mkdirSync(join(repo, 'src'));
    await indexed(repo, ['--clean', '--src-dir', 'src']);
    expect(`${readStore(repo).graph_meta?.repo_root}|${readStore(repo).graph_meta?.src_root}`).toBe(`${repo}|${repo}/src`);
    await indexed(repo, []);
    expect(`${readStore(repo).graph_meta?.repo_root}|${readStore(repo).graph_meta?.src_root}`).toBe(`${repo}|${repo}`);
  });

  it('[ast-doc-graph-r16] a store kept outside its repository, queried where its folder holds only some of the indexed docs, answers from the recorded root and keeps them all', async () => {
    const { repo, db } = outsideStore('recorded-outside');
    await indexed(repo, ['--clean', '--db', db]);
    const r = await queryOn(db, repo, ['stats']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n')).toContain('  DOCS: 2');
    const raw = JSON.parse(readFileSync(db, 'utf8'));
    expect(raw.docs.length).toBe(2);
  });

  it('[ast-doc-graph-r1] a delta given --no-reconcile re-indexes only its named or newer files: a gone file keeps its rows and an old unindexed one in a covered folder stays out', async () => {
    const repo = twoDocs(sandbox('no-reconcile'));
    const store = STORE(repo);
    await indexed(repo, ['--clean']);
    rmSync(join(repo, 'docs/workspace/beta.md'));
    writeFiles(repo, { 'docs/workspace/gamma.md': unitDoc('gamma') });
    const old = new Date(statSync(store).mtimeMs - 10_000);
    utimesSync(join(repo, 'docs/workspace/gamma.md'), old, old);
    later(repo, store, 'docs/workspace/alpha.md', '  - rule: "alpha also holds"\n    evidence: "alphaWork"\n');
    const r = await index(repo, ['--delta', '--no-reconcile']);
    expect(r.code, r.stderr).toBe(0);
    expect(docs(readStore(repo)).map((d) => d.id).sort()).toEqual(['doc:workspace:alpha', 'doc:workspace:beta']);
    expect(readStore(repo).rules?.filter((rule) => rule.doc_id === 'doc:workspace:alpha').length).toBe(2);
  });

  it('[ast-doc-graph-r1] a delta whose repository root differs from the recorded one refuses rc 1 naming both and leaves the graph', async () => {
    const { repo, other, db } = outsideStore('recorded-other');
    await indexed(repo, ['--clean', '--db', db]);
    const r = await index(other, ['--delta', '--db', db]);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`the graph records the repository root ${repo}, not ${other}`);
    expect(JSON.parse(readFileSync(db, 'utf8')).docs.length).toBe(2);
  });

  it('[ast-doc-graph-r1, ast-doc-graph-r16] a repository moved with its graph: a query names the absent recorded root and answers from the graph, and a delta there refuses until a full index records the new root', async () => {
    const base = sandbox('recorded-moved');
    const [before, after] = [join(base, 'before'), join(base, 'after')];
    twoDocs(before);
    await indexed(before, ['--clean']);
    renameSync(before, after);
    const store = STORE(after);
    later(after, store, 'docs/workspace/beta.md', '\n');
    const q = await query(after, ['stats']);
    expect(q.code).toBe(0);
    expect(q.stderr).toBe(`[ast-doc-graph: the repository root the graph records, ${before}, is absent; answering from the graph as it stands. Run a full ctx ast-doc-graph index of the repository to rebuild it]\n`);
    expect(q.stdout.split('\n')).toContain('  DOCS: 2');
    const d = await index(after, ['--delta']);
    expect(d.code).toBe(1);
    expect(d.stderr).toContain(`the graph records the repository root ${before}, not ${after}`);
    await indexed(after, []);
    await indexed(after, ['--delta']);
  });

  it('[ast-doc-graph-r16] a store without the record, built before it, keeps the guessed root: a query in its repository syncs a dirty doc and prints the one notice', async () => {
    const repo = twoDocs(sandbox('recorded-none'));
    const store = STORE(repo);
    await indexed(repo, ['--clean']);
    const raw = JSON.parse(readFileSync(store, 'utf8'));
    delete raw.graph_meta;
    writeFileSync(store, JSON.stringify(raw));
    later(repo, store, 'docs/workspace/beta.md', '  - rule: "beta also holds"\n    evidence: "betaWork"\n');
    const r = await query(repo, ['stats']);
    expect([r.code, r.stderr]).toEqual([0, noRecord(repo)]);
    expect(r.stdout.split('\n')).toContain('  RULES: 3');
  });

  it("[ast-doc-graph-r16] a store without the record loses no row through the query's refresh: a newer file under a guessed root holding only some of its paths still syncs, and the rest stay", async () => {
    const { repo, other, db } = outsideStore('recorded-none-outside');
    await indexed(repo, ['--clean', '--db', db]);
    const raw = JSON.parse(readFileSync(db, 'utf8'));
    delete raw.graph_meta;
    writeFileSync(db, JSON.stringify(raw));
    later(other, db, 'docs/workspace/alpha.md', '  - rule: "alpha also holds"\n    evidence: "alphaWork"\n');
    const r = await queryOn(db, repo, ['stats']);
    expect(r.code).toBe(0);
    expect(r.stdout.split('\n')).toContain('  DOCS: 2');
    expect(JSON.parse(readFileSync(db, 'utf8')).rules.length).toBe(3);
    expect(r.stderr).toBe(noRecord(other));
  });

  it('[ast-doc-graph-r16] a store without the record counts no gone file: three paths the guessed root lacks print the notice alone, never the advisory', async () => {
    const { repo, other, db } = outsideStore('recorded-none-gone', ['alpha', 'beta', 'gamma', 'delta']);
    await indexed(repo, ['--clean', '--db', db]);
    const raw = JSON.parse(readFileSync(db, 'utf8'));
    delete raw.graph_meta;
    writeFileSync(db, JSON.stringify(raw));
    const r = await queryOn(db, repo, ['stats']);
    expect([r.code, r.stderr]).toEqual([0, noRecord(other)]);
    expect(JSON.parse(readFileSync(db, 'utf8')).docs.length).toBe(4);
  });

  it('[ast-doc-graph-r1] a delta on a store with no recorded root whose folder holds none of the indexed files refuses rc 1 and leaves the graph', async () => {
    const repo = twoDocs(sandbox('other-root'));
    await indexed(repo, ['--clean']);
    const raw = JSON.parse(readFileSync(STORE(repo), 'utf8'));
    delete raw.graph_meta;
    writeFileSync(STORE(repo), JSON.stringify(raw));
    const other = sandbox('other-root-elsewhere');
    writeConfiguration(other);
    const r = await index(other, ['--delta', '--db', STORE(repo)]);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`every file the graph indexed is absent under ${other}`);
    expect(JSON.parse(readFileSync(STORE(repo), 'utf8')).docs.length).toBe(2);
  });
});

describe('the recorded source root', { concurrent: true }, () => {
  it('[ast-doc-graph-r1, ast-doc-graph-r16] a graph built with --src-dir stays inside it: a newer file outside joins neither a bare delta nor a query\'s inline delta, while one inside still syncs', async () => {
    const repo = sourcesRepo('recorded-src');
    const store = STORE(repo);
    await indexed(repo, ['--clean', '--src-dir', 'src']);
    later(repo, store, 'tools/a.ts', fn('toolMore'));
    await indexed(repo, ['--delta']);
    expect(symbolsIn(repo, 'tools/')).toBe(0);
    later(repo, store, 'tools/a.ts', '\n');
    const quiet = await query(repo, ['stats']);
    expect([quiet.code, quiet.stderr]).toEqual([0, '']);
    expect(symbolsIn(repo, 'tools/')).toBe(0);
    later(repo, store, 'src/orders/order.ts', fn('orderMore'));
    const synced = await query(repo, ['stats']);
    expect([synced.code, synced.stderr]).toEqual([0, '']);
    expect(hasSymbol(repo, 'orderMore')).toBe(true);
    expect(symbolsIn(repo, 'tools/')).toBe(0);
  });

  it('[ast-doc-graph-r1] a delta naming a TypeScript file outside the recorded source root skips it with a warning', async () => {
    const repo = sourcesRepo('recorded-named');
    await indexed(repo, ['--clean', '--src-dir', 'src']);
    const r = await index(repo, ['--delta', 'tools/a.ts']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toBe(`Warning: outside the graph's source root ${repo}/src, skipping: tools/a.ts\n`);
    expect(symbolsIn(repo, 'tools/')).toBe(0);
  });

  it('[ast-doc-graph-r1] a delta given a --src-dir other than the recorded source root refuses rc 1 naming both and leaves the graph', async () => {
    const repo = sourcesRepo('recorded-srcdir-other');
    const store = STORE(repo);
    await indexed(repo, ['--clean', '--src-dir', 'src']);
    later(repo, store, 'tools/a.ts', '\n');
    const r = await index(repo, ['--delta', '--src-dir', 'tools']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`the graph records the source root ${repo}/src, not ${repo}/tools`);
    expect(symbolsIn(repo, 'tools/')).toBe(0);
    expect(symbolsIn(repo, 'src/')).toBe(1);
  });
});
