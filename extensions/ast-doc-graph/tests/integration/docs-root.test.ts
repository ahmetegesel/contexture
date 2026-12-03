import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { ROOT } from '@support/root';
import { sqlite } from '@support/sqlite';
import { stage, type Driver } from '@support/stage';
import { astDocIndex, compilerApi, count, FIXTURES, graphQuery, MODULE, miniRepo, NO_NODE_SQLITE, fallbackReachable, sqliteFts5, TYPESCRIPT } from '../support/graph';

// The docs side through the docs module's read verb: the installed docs module's logical
// addresses docs/<repo>/<slug>.md and sha256 are the source, the bytes materialize into the
// run folder, indexed_files records the address and the hash, --delta and the query compare
// the hash form, and with no docs module the repository's docs folder is walked as before.

const DOCS_PLUGIN = join(ROOT, 'extensions/docs-discipline');
const DB = (repo: string) => join(repo, 'graph.db');
const FIXTURE_DOC = readFileSync(join(FIXTURES, 'mini-repo/docs/orders/order-flow.md'), 'utf8');
const FIXTURE_HASH = createHash('sha256').update(FIXTURE_DOC).digest('hex');

async function docsVerb(repo: string, args: string[], input = ''): Promise<Run> {
  return exec('./.contexture/ctx', args, { cwd: repo, input });
}

async function installDocs(repo: string): Promise<void> {
  const install = await docsVerb(repo, ['extension', 'install', DOCS_PLUGIN]);
  if (install.code !== 0) throw new Error(`docs install: rc ${install.code}: ${install.stdout}${install.stderr}`);
  const write = await docsVerb(repo, ['docs', 'write', 'orders', 'order-flow'], FIXTURE_DOC);
  if (write.code !== 0) throw new Error(`docs write: rc ${write.code}: ${write.stdout}${write.stderr}`);
}

function withCompiler(repo: string): void {
  mkdirSync(join(repo, 'node_modules'), { recursive: true });
  symlinkSync(TYPESCRIPT, join(repo, 'node_modules/typescript'));
}

function withCode(repo: string): void {
  cpSync(join(FIXTURES, 'mini-repo/src'), join(repo, 'src'), { recursive: true });
}

function drawer(label: string, driver: Driver = 'posix'): string {
  const repo = stage(driver, label);
  withCompiler(repo);
  return repo;
}

async function indexed(repo: string, ...args: string[]): Promise<string> {
  const r = await astDocIndex(repo, ['--clean', ...args]);
  if (r.code !== 0) throw new Error(`ast-doc-index: rc ${r.code}: ${r.stderr}`);
  return repo;
}

// the query under ctx dispatch: the docs freshness runs only with CTX_ROOT set
function queryCtx(repo: string, ...args: string[]): Promise<Run> {
  return exec(join(MODULE, 'bin/graph-query'), [...args, '--db', DB(repo)], { cwd: repo, env: { CTX_ROOT: repo, CTX_BIN: join(repo, '.contexture/ctx') } });
}

const rows = (repo: string, sql: string): string[] => sqlite(DB(repo), sql).trim().split('\n').filter(Boolean);
const docs = (repo: string): string[] => rows(repo, 'SELECT id FROM docs ORDER BY id;');
const docEdges = (repo: string): string[] => rows(repo, "SELECT source || ' ' || kind || ' ' || target FROM edges WHERE kind IN ('GOVERNS', 'WARNS', 'COVERS') ORDER BY 1;");
const meta = (repo: string): string => sqlite(DB(repo), "SELECT coalesce(docs_root, 'null') || '|' || coalesce(docs_mode, 'null') FROM graph_meta;").trim();
const docFiles = (repo: string): string[] => rows(repo, "SELECT file || ' ' || hash FROM indexed_files WHERE file LIKE 'docs/%' ORDER BY file;");

describe.skipIf(!sqliteFts5 || !compilerApi())('the docs side through the read verb', { concurrent: true }, () => {
  it('[ast-doc-graph-r2, ast-doc-graph-r8, ast-doc-graph-r1] the installed docs module is the source: the same unit ids, rules, pitfalls, and governance edges a root docs walk gives, the repo docs page unread, the logical address and the sha256 recorded', async () => {
    const [control, repo] = await Promise.all([
      indexed(miniRepo('read-control')),
      (async () => {
        const r = drawer('read-equals');
        await installDocs(r);
        withCode(r);
        mkdirSync(join(r, 'docs/notes'), { recursive: true });
        writeFileSync(join(r, 'docs/notes/page.md'), '@doc capability page\n  repo: notes\n  description: "an adopter page"\n  sources: [src/**]\n');
        return indexed(r);
      })(),
    ]);
    expect(docs(repo)).toEqual(['doc:orders:order-flow']);
    expect(docs(repo)).toEqual(docs(control));
    expect(rows(repo, 'SELECT id FROM rules ORDER BY id;')).toEqual(rows(control, 'SELECT id FROM rules ORDER BY id;'));
    expect(rows(repo, 'SELECT id FROM pitfalls ORDER BY id;')).toEqual(rows(control, 'SELECT id FROM pitfalls ORDER BY id;'));
    expect(docEdges(repo).length).toBeGreaterThan(0);
    expect(docEdges(repo)).toEqual(docEdges(control));
    expect(docFiles(repo)).toEqual([`docs/orders/order-flow.md ${FIXTURE_HASH}`]);
    expect(rows(repo, "SELECT source FROM edges WHERE kind = 'DEFINES' AND target LIKE 'doc:%';")).toEqual(['docs/orders/order-flow.md']);
    expect(meta(repo)).toBe('docs|read');
    expect(meta(control)).toBe('docs|walk');
  });

  it('[ast-doc-graph-r16] a corpus edit through the docs verb refreshes through the query\'s inline delta under ctx dispatch', async () => {
    const repo = drawer('read-fresh');
    await installDocs(repo);
    withCode(repo);
    await indexed(repo);
    const edit = await docsVerb(repo, ['docs', 'replace', 'orders', 'order-flow', '--old=A cart is validated before it is priced', '--new=A refreshed rule holds', '--count=1']);
    expect(edit.code, edit.stderr).toBe(0);
    expect(count(DB(repo), "SELECT count(*) FROM rules WHERE statement = 'A refreshed rule holds';")).toBe(0);
    const r = await queryCtx(repo, 'stats');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toBe('');
    expect(count(DB(repo), "SELECT count(*) FROM rules WHERE statement = 'A refreshed rule holds';")).toBe(1);
    expect(docFiles(repo)).toEqual([`docs/orders/order-flow.md ${createHash('sha256').update((await docsVerb(repo, ['docs', 'read', 'orders', 'order-flow'])).bytes).digest('hex')}`]);
  });

  it('[ast-doc-graph-r1, ast-doc-graph-r6] a doc removed through the docs verb leaves the graph on a delta', async () => {
    const repo = drawer('read-removed');
    await installDocs(repo);
    withCode(repo);
    await indexed(repo);
    const removed = await docsVerb(repo, ['docs', 'remove', 'orders', 'order-flow']);
    expect(removed.code, removed.stderr).toBe(0);
    const r = await astDocIndex(repo, ['--delta']);
    expect(r.code, r.stderr).toBe(0);
    expect(count(DB(repo), 'SELECT count(*) FROM docs;')).toBe(0);
    expect(count(DB(repo), 'SELECT count(*) FROM rules;')).toBe(0);
    expect(docFiles(repo)).toEqual([]);
  });

  it('[ast-doc-graph-r2, ast-doc-graph-r5] a docs read storage failure stops the index rc 2 with its line, before any database is written', async () => {
    const repo = drawer('read-failure');
    await installDocs(repo);
    withCode(repo);
    const r = await astDocIndex(repo, ['--clean'], { env: { CTX_STORAGE_DRIVER: 'no-such-driver' } });
    expect(r.code).toBe(2);
    expect(r.stderr).toMatch(/^Error: the docs read verb failed \(rc 2\): .+$/m);
    expect(existsSync(DB(repo))).toBe(false);
  });

  it('[ast-doc-graph-r2] a child repository indexes the drawer\'s corpus at the logical addresses, its own code beside it', async () => {
    const workspace = drawer('read-child');
    await installDocs(workspace);
    const child = join(workspace, 'projects/child');
    cpSync(join(FIXTURES, 'mini-repo/src'), join(child, 'src'), { recursive: true });
    withCompiler(child);
    const r = await astDocIndex(child, ['--clean'], { cwd: workspace, env: { CTX_ROOT: workspace } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.split('\n')).toContain('  DOCS: 1');
    expect(docs(child)).toEqual(['doc:orders:order-flow']);
    expect(docFiles(child)).toEqual([`docs/orders/order-flow.md ${FIXTURE_HASH}`]);
    expect(count(DB(child), "SELECT count(*) FROM symbols WHERE qname = 'validateCart';")).toBe(1);
    expect(meta(child)).toBe('docs|read');
  });

  it('[ast-doc-graph-r2] a repository with no docs module keeps the generic walk of the docs folder', async () => {
    const repo = await indexed(miniRepo('read-undeclared'));
    expect(docs(repo)).toEqual(['doc:orders:order-flow']);
    expect(meta(repo)).toBe('docs|walk');
    expect(docFiles(repo)).toHaveLength(1);
  });

  it('[ast-doc-graph-r2] a docs module installed under an alias is the read source under that installed name', async () => {
    const repo = drawer('read-alias');
    const install = await docsVerb(repo, ['extension', 'install', DOCS_PLUGIN, '--as=docs=mydocs']);
    expect(install.code, install.stdout + install.stderr).toBe(0);
    const write = await docsVerb(repo, ['mydocs', 'write', 'orders', 'order-flow'], FIXTURE_DOC);
    expect(write.code, write.stderr).toBe(0);
    for (const [r, slug] of [['notes', 'page'], ['guides', 'start']]) {
      const body = `@doc capability ${slug}\n  repo: ${r}\n  description: "an alias corpus page"\n  sources: [src/**]\n`;
      const extra = await docsVerb(repo, ['mydocs', 'write', r, slug], body);
      expect(extra.code, extra.stderr).toBe(0);
    }
    withCode(repo);
    await indexed(repo);
    expect(docs(repo)).toEqual(['doc:guides:start', 'doc:notes:page', 'doc:orders:order-flow']);
    expect(docFiles(repo)).toHaveLength(3);
    expect(docFiles(repo)).toContain(`docs/orders/order-flow.md ${FIXTURE_HASH}`);
    expect(meta(repo)).toBe('docs|read');
    const edit = await docsVerb(repo, ['mydocs', 'replace', 'orders', 'order-flow', '--old=A cart is validated before it is priced', '--new=A refreshed rule holds', '--count=1']);
    expect(edit.code, edit.stderr).toBe(0);
    const q = await queryCtx(repo, 'stats');
    expect(q.code, q.stderr).toBe(0);
    expect(q.stderr).toBe('');
    expect(count(DB(repo), "SELECT count(*) FROM rules WHERE statement = 'A refreshed rule holds';")).toBe(1);
  });

  it('[ast-doc-graph-r2] a TypeScript source under a docs folder stays out of the docs hash comparison', async () => {
    const repo = drawer('read-docs-ts');
    await installDocs(repo);
    withCode(repo);
    mkdirSync(join(repo, 'docs'), { recursive: true });
    writeFileSync(join(repo, 'docs/tool.ts'), 'export const docsTool = (x: number): number => x + 1;\n');
    await indexed(repo);
    expect(rows(repo, "SELECT file FROM indexed_files WHERE file = 'docs/tool.ts';")).toEqual(['docs/tool.ts']);
    expect(count(DB(repo), "SELECT count(*) FROM symbols WHERE qname = 'docsTool';")).toBe(1);
    const d = await astDocIndex(repo, ['--delta']);
    expect(d.code, d.stderr).toBe(0);
    expect(count(DB(repo), "SELECT count(*) FROM symbols WHERE qname = 'docsTool';")).toBe(1);
    expect(rows(repo, "SELECT file FROM indexed_files WHERE file = 'docs/tool.ts';")).toEqual(['docs/tool.ts']);
  });

  it.each([[{}], [NO_NODE_SQLITE]])('[ast-doc-graph-r1, ast-doc-graph-r16] a graph whose graph_meta lacks the docs columns answers its queries and gains them on its next load (%j)', async (env) => {
    if (Object.keys(env).length && !fallbackReachable) return;
    const repo = await indexed(miniRepo('read-oldmeta'));
    sqlite(DB(repo), 'CREATE TABLE gm AS SELECT repo_root, src_root FROM graph_meta; DROP TABLE graph_meta; CREATE TABLE graph_meta (repo_root TEXT NOT NULL, src_root TEXT NOT NULL); INSERT INTO graph_meta SELECT repo_root, src_root FROM gm; DROP TABLE gm;');
    expect(rows(repo, "SELECT name FROM pragma_table_info('graph_meta');")).toEqual(['repo_root', 'src_root']);
    const q = await graphQuery(repo, DB(repo), 'stats');
    expect(q.code, q.stderr).toBe(0);
    appendTouched(repo);
    const d = await astDocIndex(repo, ['--delta'], { env });
    expect(d.code, d.stderr).toBe(0);
    expect(rows(repo, "SELECT name FROM pragma_table_info('graph_meta');")).toEqual(['repo_root', 'src_root', 'docs_root', 'docs_mode']);
    expect(meta(repo)).toBe('null|null');
    const f = await astDocIndex(repo, [], { env });
    expect(f.code, f.stderr).toBe(0);
    expect(meta(repo)).toBe('docs|walk');
  });
});

function appendTouched(repo: string): void {
  const file = join(repo, 'src/cart/store.ts');
  writeFileSync(file, readFileSync(file, 'utf8') + '\nexport const touched = 1;\n');
  const now = new Date(Date.now() + 10_000);
  // the delta's newer-than scan needs a file newer than the database
  utimesSync(file, now, now);
}

describe.skipIf(!sqliteFts5 || !compilerApi())('the docs read verb under a store driver', () => {
  it('[ast-doc-graph-r2] the corpus in the store materializes through the read verb and indexes at its logical addresses', async () => {
    const repo = drawer('read-store', 'fixture');
    const install = await docsVerb(repo, ['extension', 'install', DOCS_PLUGIN]);
    expect(install.code, install.stdout + install.stderr).toBe(0);
    const written = await docsVerb(repo, ['docs', 'write', 'workspace', 'conventions'], readFileSync(join(ROOT, 'extensions/docs-discipline/tests/sample/docs/workspace/conventions.md'), 'utf8'));
    expect(written.code, written.stderr).toBe(0);
    withCode(repo);
    const r = await astDocIndex(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    for (const line of ['  DOCS: 1']) expect(r.stdout.split('\n')).toContain(line);
    expect(rows(repo, 'SELECT id FROM docs;')).toEqual(['doc:workspace:conventions']);
    expect(docFiles(repo)).toHaveLength(1);
    expect(docFiles(repo)[0]).toMatch(/^docs\/workspace\/conventions\.md [0-9a-f]{64}$/);
    expect(meta(repo)).toBe('docs|read');
    expect(count(DB(repo), "SELECT count(*) FROM symbols WHERE qname = 'validateCart';")).toBe(1);
    expect(existsSync(join(repo, '.contexture/docs/workspace/conventions.md'))).toBe(false);
  });
});
