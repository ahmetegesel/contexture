import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '@support/ctx';
import { type Run, exec } from '@support/exec';
import { ROOT } from '@support/root';
import { stage, type Driver } from '@support/stage';
import { docs, hasSymbol, index, indexed, miniRepo, query, readStore, rules, pitfalls, STORE, writeConfiguration } from '../support/graph';

const DOCS_PLUGIN = join(ROOT, 'extensions/docs-discipline');
const FIXTURE_DOC = readFileSync(join(ROOT, 'extensions/ast-doc-graph/tests/fixtures/mini-repo/docs/orders/order-flow.md'), 'utf8');
const FIXTURE_HASH = createHash('sha256').update(FIXTURE_DOC).digest('hex');

const docsVerb = (repo: string, args: string[], input = ''): Promise<Run> => exec(CTX, args, { cwd: repo, input });

async function installDocs(repo: string): Promise<void> {
  const install = await docsVerb(repo, ['extension', 'install', DOCS_PLUGIN]);
  if (install.code !== 0) throw new Error(`docs install: rc ${install.code}: ${install.stdout}${install.stderr}`);
  const write = await docsVerb(repo, ['docs', 'write', 'orders', 'order-flow'], FIXTURE_DOC);
  if (write.code !== 0) throw new Error(`docs write: rc ${write.code}: ${write.stdout}${write.stderr}`);
}

function drawer(label: string, driver: Driver = 'posix'): string {
  return stage(driver, label);
}

function withCode(repo: string): void {
  cpSync(join(ROOT, 'extensions/ast-doc-graph/tests/fixtures/mini-repo/src'), join(repo, 'src'), { recursive: true });
}

async function runIndex(repo: string, ...args: string[]): Promise<string> {
  const r = await index(repo, ['--clean', ...args]);
  if (r.code !== 0) throw new Error(`index: rc ${r.code}: ${r.stderr}`);
  return repo;
}

const queryCtx = (repo: string, ...args: string[]) => query(repo, args, { env: { CTX_ROOT: repo } });

const docIds = (repo: string): string[] => docs(readStore(repo)).map((d) => d.id).sort();
const semantic = (repo: string): string[] => readStore(repo).edges.filter((e) => ['GOVERNS', 'WARNS', 'COVERS'].includes(e.kind)).map((e) => `${e.source} ${e.kind} ${e.target}`).sort();
const docsFiles = (repo: string): string[] => Object.entries(indexed(readStore(repo))).filter(([file]) => file.startsWith('docs/')).map(([file, row]) => `${file} ${row.hash}`).sort();
const meta = (repo: string): string => {
  const m = readStore(repo).graph_meta;
  return `${m?.docs_root ?? 'null'}|${m?.docs_mode ?? 'null'}`;
};

describe('the docs side through the read verb', { concurrent: true }, () => {
  it('[ast-doc-graph-r2, ast-doc-graph-r8, ast-doc-graph-r1] the installed docs module is the source: the same unit ids, rules, pitfalls, and governance edges a root docs walk gives, the repo docs page unread, the logical address and the sha256 recorded', async () => {
    const control = await runIndex(miniRepo('read-control'));
    const repo = drawer('read-equals');
    await installDocs(repo);
    withCode(repo);
    mkdirSync(join(repo, 'docs/notes'), { recursive: true });
    writeFileSync(join(repo, 'docs/notes/page.md'), '@doc capability page\n  repo: notes\n  description: "an adopter page"\n  sources: [src/**]\n');
    await runIndex(repo);
    expect(docIds(repo)).toEqual(['doc:orders:order-flow']);
    expect(docIds(repo)).toEqual(docIds(control));
    expect(rules(readStore(repo)).map((r) => r.id).sort()).toEqual(rules(readStore(control)).map((r) => r.id).sort());
    expect(pitfalls(readStore(repo)).map((p) => p.id).sort()).toEqual(pitfalls(readStore(control)).map((p) => p.id).sort());
    expect(semantic(repo)).toEqual(semantic(control));
    expect(docsFiles(repo)).toEqual([`docs/orders/order-flow.md ${FIXTURE_HASH}`]);
    expect(readStore(repo).edges.filter((e) => e.kind === 'DEFINES' && e.target.startsWith('doc:')).map((e) => e.source)).toEqual(['docs/orders/order-flow.md']);
    expect(meta(repo)).toBe('docs|read');
    expect(meta(control)).toBe('docs|walk');
  });

  it('[ast-doc-graph-r16] a corpus edit through the docs verb refreshes through the query\'s inline delta under ctx dispatch', async () => {
    const repo = drawer('read-fresh');
    await installDocs(repo);
    withCode(repo);
    await runIndex(repo);
    const edit = await docsVerb(repo, ['docs', 'replace', 'orders', 'order-flow', '--old=A cart is validated before it is priced', '--new=A refreshed rule holds', '--count=1']);
    expect(edit.code, edit.stderr).toBe(0);
    expect(rules(readStore(repo)).some((r) => r.statement === 'A refreshed rule holds')).toBe(false);
    const r = await queryCtx(repo, 'stats');
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('');
    expect(rules(readStore(repo)).some((rule) => rule.statement === 'A refreshed rule holds')).toBe(true);
  });

  it('[ast-doc-graph-r1, ast-doc-graph-r6] a doc removed through the docs verb leaves the graph on a delta', async () => {
    const repo = drawer('read-removed');
    await installDocs(repo);
    withCode(repo);
    await runIndex(repo);
    const before = semantic(repo);
    expect(before.some((edge) => edge.includes(' GOVERNS '))).toBe(true);
    expect(before.some((edge) => edge.includes(' WARNS '))).toBe(true);
    expect(before.some((edge) => edge.includes(' COVERS '))).toBe(true);
    const removed = await docsVerb(repo, ['docs', 'remove', 'orders', 'order-flow', '--reason=a delta removal test']);
    expect(removed.code, removed.stderr).toBe(0);
    const r = await index(repo, ['--delta']);
    expect(r.code, r.stderr).toBe(0);
    expect(docs(readStore(repo))).toEqual([]);
    expect(rules(readStore(repo))).toEqual([]);
    expect(semantic(repo)).toEqual([]);
    expect(docsFiles(repo)).toEqual([]);
  });

  it('[ast-doc-graph-r2, ast-doc-graph-r5] a docs read storage failure stops the index rc 2 with its line, before any store is written', async () => {
    const repo = drawer('read-failure');
    await installDocs(repo);
    withCode(repo);
    const r = await index(repo, ['--clean'], { env: { CTX_STORAGE_DRIVER: 'no-such-driver' } });
    expect(r.code).toBe(2);
    expect(r.stderr).toMatch(/^ast-doc-graph: the docs read verb failed \(rc 2\): .+$/m);
    expect(existsSync(STORE(repo))).toBe(false);
  });

  it('[ast-doc-graph-r2] a child repository indexes the drawer\'s corpus at the logical addresses, its own code beside it', async () => {
    const workspace = drawer('read-child');
    await installDocs(workspace);
    const child = join(workspace, 'projects/child');
    cpSync(join(ROOT, 'extensions/ast-doc-graph/tests/fixtures/mini-repo/src'), join(child, 'src'), { recursive: true });
    writeConfiguration(child);
    const r = await index(child, ['--clean'], { cwd: workspace, env: { CTX_ROOT: workspace } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.split('\n')).toContain('  DOCS: 1');
    expect(docIds(child)).toEqual(['doc:orders:order-flow']);
    expect(docsFiles(child)).toEqual([`docs/orders/order-flow.md ${FIXTURE_HASH}`]);
    expect(hasSymbol(child, 'validateCart')).toBe(true);
    expect(meta(child)).toBe('docs|read');
  });

  it('[ast-doc-graph-r2] a repository with no docs module keeps the generic walk of the docs folder', async () => {
    const repo = await runIndex(miniRepo('read-undeclared'));
    expect(docIds(repo)).toEqual(['doc:orders:order-flow']);
    expect(meta(repo)).toBe('docs|walk');
    expect(docsFiles(repo)).toHaveLength(1);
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
    await runIndex(repo);
    expect(docIds(repo)).toEqual(['doc:guides:start', 'doc:notes:page', 'doc:orders:order-flow']);
    expect(docsFiles(repo)).toHaveLength(3);
    expect(docsFiles(repo)).toContain(`docs/orders/order-flow.md ${FIXTURE_HASH}`);
    expect(meta(repo)).toBe('docs|read');
    const edit = await docsVerb(repo, ['mydocs', 'replace', 'orders', 'order-flow', '--old=A cart is validated before it is priced', '--new=A refreshed rule holds', '--count=1']);
    expect(edit.code, edit.stderr).toBe(0);
    const q = await queryCtx(repo, 'stats');
    expect(q.code).toBe(0);
    expect(rules(readStore(repo)).some((rule) => rule.statement === 'A refreshed rule holds')).toBe(true);
  });

  it('[ast-doc-graph-r2] a TypeScript source under a docs folder stays out of the docs hash comparison', async () => {
    const repo = drawer('read-docs-ts');
    await installDocs(repo);
    withCode(repo);
    mkdirSync(join(repo, 'docs'), { recursive: true });
    writeFileSync(join(repo, 'docs/tool.ts'), 'export const docsTool = (x: number): number => x + 1;\n');
    await runIndex(repo);
    expect(indexed(readStore(repo))['docs/tool.ts']).toBeDefined();
    expect(hasSymbol(repo, 'docsTool')).toBe(true);
    const d = await index(repo, ['--delta']);
    expect(d.code, d.stderr).toBe(0);
    expect(hasSymbol(repo, 'docsTool')).toBe(true);
    expect(indexed(readStore(repo))['docs/tool.ts']).toBeDefined();
  });

  it('[ast-doc-graph-r2] a read mode doc at a nested address keeps its forward-slash logical address, its id, and its hash', async () => {
    const repo = drawer('read-nested');
    await installDocs(repo);
    withCode(repo);
    const body = '@doc capability nested\n  repo: guides\n  description: "a nested guide"\n  sources: [src/**]\n\n@contract\n  - rule: "nested holds"\n    evidence: "validateCart"\n';
    const write = await docsVerb(repo, ['docs', 'write', 'guides', 'nested'], body);
    expect(write.code, write.stderr).toBe(0);
    await runIndex(repo);
    expect(docsFiles(repo)).toContain(`docs/guides/nested.md ${createHash('sha256').update(body).digest('hex')}`);
    expect(docIds(repo)).toContain('doc:guides:nested');
    expect(rules(readStore(repo)).length).toBeGreaterThanOrEqual(3);
  });

  it('[ast-doc-graph-r2] the corpus in a store driver materializes through the read verb and indexes at its logical addresses', async () => {
    const repo = drawer('read-store', 'fixture');
    const install = await docsVerb(repo, ['extension', 'install', DOCS_PLUGIN]);
    expect(install.code, install.stdout + install.stderr).toBe(0);
    const sample = readFileSync(join(ROOT, 'extensions/docs-discipline/tests/sample/docs/workspace/conventions.md'), 'utf8');
    const written = await docsVerb(repo, ['docs', 'write', 'workspace', 'conventions'], sample);
    expect(written.code, written.stderr).toBe(0);
    withCode(repo);
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.split('\n')).toContain('  DOCS: 1');
    expect(docIds(repo)).toEqual(['doc:workspace:conventions']);
    expect(docsFiles(repo)).toHaveLength(1);
    expect(docsFiles(repo)[0]).toMatch(/^docs\/workspace\/conventions\.md [0-9a-f]{64}$/);
    expect(meta(repo)).toBe('docs|read');
    expect(existsSync(join(repo, '.contexture/docs/workspace/conventions.md'))).toBe(false);
  });

  it('[ast-doc-graph-r16] a store without graph_meta answers with the guessed-root notice and its refresh removes no file', async () => {
    const repo = await runIndex(miniRepo('read-no-meta'));
    const raw = JSON.parse(readFileSync(STORE(repo), 'utf8')) as { graph_meta?: unknown };
    delete raw.graph_meta;
    writeFileSync(STORE(repo), JSON.stringify(raw));
    const r = await query(repo, ['stats']);
    expect(r.code).toBe(0);
    expect(r.stderr).toBe(`[ast-doc-graph: the graph records no repository root, so its refresh takes ${repo} as a guess and removes no file. Run a full ctx ast-doc-graph index of the repository to record its root]\n`);
    expect(r.stdout.split('\n')).toContain('  DOCS: 1');
  });
});
