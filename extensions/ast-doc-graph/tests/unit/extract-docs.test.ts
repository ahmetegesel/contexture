import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { binary, CRATE, docs, index, pitfalls, readStore, rules, writeConfiguration } from '../support/graph';

const FIXTURE = join(CRATE, 'crates/graph/tests/fixtures/docs');

function docsRepoWith(label: string, files: Record<string, string> = {}): string {
  const repo = sandbox(label);
  writeConfiguration(repo);
  cpSync(join(FIXTURE, 'docs'), join(repo, 'docs'), { recursive: true });
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(join(repo, rel, '..'), { recursive: true });
    writeFileSync(join(repo, rel), text);
  }
  return repo;
}

describe('the docs extractor through the binary', () => {
  let repo: string;
  beforeAll(async () => {
    repo = docsRepoWith('extract-docs');
    const r = await index(repo, ['--clean']);
    if (r.code !== 0) throw new Error(`index: rc ${r.code}: ${r.stderr}`);
  });

  it('[ast-doc-graph-r8] the docs fixture corpus reads EXACT through the engine compare', async () => {
    const r = await exec(binary(), ['docs-compare', '--root', FIXTURE, '--docs-root', 'docs', '--docs', join(FIXTURE, 'reference/docs.jsonl'), '--rules', join(FIXTURE, 'reference/rules.jsonl'), '--pitfalls', join(FIXTURE, 'reference/pitfalls.jsonl')], { cwd: FIXTURE });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('RESULT: EXACT');
  });

  it('[ast-doc-graph-r8] every unit carries its id, repo, kind, summary, sources, keywords, and file', () => {
    const unit = docs(readStore(repo)).find((d) => d.id === 'doc:demo:order-flow');
    expect(unit).toEqual({
      id: 'doc:demo:order-flow',
      repo: 'shop',
      kind: 'capability',
      summary: 'Cart validation and order persistence for the demo storefront',
      sources: ['src/orders/**', 'src/cart/**'],
      keywords: ['orders', 'checkout', 'pricing'],
      file: 'docs/demo/order-flow.md',
    });
  });

  it('[ast-doc-graph-r8] a rule extracts every evidence token from its qname and bare-name list', () => {
    const rule = rules(readStore(repo)).find((r) => r.id === 'rule:order-flow:a-cart-is-validated-before-it-is-priced');
    expect(rule?.evidence_symbols).toEqual(['validateCart', 'priceCart', 'OrderService.save']);
    expect(rule?.evidence_raw).toBe('validateCart; priceCart, OrderService.save');
  });

  it('[ast-doc-graph-r8] a pitfall carries its severity, its class, its trigger, and its detail', () => {
    const pitfall = pitfalls(readStore(repo)).find((p) => p.id === 'pitfall:order-flow:p1');
    expect([pitfall?.severity, pitfall?.type, pitfall?.trigger]).toEqual(['high', 'bug', 'A client retries POST /orders after a timeout']);
    expect(pitfall?.detail).toContain('Two order rows land for one cart');
  });

  it('[ast-doc-graph-r8] the header repo and the path disagree; the unit id, the file, and the record keep the path form and the header', () => {
    const unit = docs(readStore(repo)).find((d) => d.file === 'docs/demo/order-flow.md');
    expect(unit?.id).toBe('doc:demo:order-flow');
    expect(unit?.repo).toBe('shop');
  });

  it('[ast-doc-graph-r8] a scalar sources field and a bracket list both parse into the unit sources', () => {
    const scalars = docs(readStore(repo)).find((d) => d.file === 'docs/edge/scalars.md');
    expect(scalars?.sources.length).toBeGreaterThan(0);
  });

  it('[ast-doc-graph-r8] an evidence token that names no symbol keeps the rule and adds no governing edge', async () => {
    const sb = docsRepoWith('extract-docs-nosym', {
      'docs/workspace/nosym.md': '@doc structural nosym\n  repo: workspace\n  description: "no symbol"\n  sources: [src/**]\n\n@contract\n  - rule: "a rule of no symbol"\n    evidence: "ghostWork"\n',
    });
    expect((await index(sb, ['--clean'])).code).toBe(0);
    const rule = rules(readStore(sb)).find((r) => r.statement === 'a rule of no symbol');
    expect(rule).toBeDefined();
    expect(readStore(sb).edges.filter((e) => e.kind === 'GOVERNS' && e.source === rule?.id)).toEqual([]);
  });

  it('[ast-doc-graph-r8] a rule or pitfall before any @doc line is skipped with one warning naming its file', async () => {
    const sb = docsRepoWith('extract-docs-unitless', {
      'docs/guide.md': '# A guide\n\n@contract\n  - rule: "quoted"\n    evidence: "quotedWork"\n',
    });
    const r = await index(sb, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain('Warning: skipping 1 rule or pitfall entry before any @doc line in docs/guide.md');
  });

  it('[ast-doc-graph-r8] a CRLF corpus reads the same units, rules, and pitfalls as its LF twin', async () => {
    const lf = docsRepoWith('extract-docs-lf');
    const crlf = docsRepoWith('extract-docs-crlf');
    for (const rel of ['docs/demo/order-flow.md', 'docs/edge/evidence.md']) {
      const text = readFileSync(join(lf, rel), 'utf8');
      writeFileSync(join(crlf, rel), text.replace(/\n/g, '\r\n'));
    }
    expect((await index(lf, ['--clean'])).code).toBe(0);
    expect((await index(crlf, ['--clean'])).code).toBe(0);
    expect(readStore(crlf).docs).toEqual(readStore(lf).docs);
    expect(readStore(crlf).rules).toEqual(readStore(lf).rules);
    expect(readStore(crlf).pitfalls).toEqual(readStore(lf).pitfalls);
  });

  it('[ast-doc-graph-r2] the walk reads the docs folder whole and never a markdown file beside it', async () => {
    const sb = docsRepoWith('extract-docs-whole', { 'README.md': '@doc structural readme\n  repo: workspace\n  description: "outside docs"\n  sources: [src/**]\n' });
    expect((await index(sb, ['--clean'])).code).toBe(0);
    expect(docs(readStore(sb)).some((d) => d.file === 'README.md')).toBe(false);
    expect(docs(readStore(sb)).some((d) => d.file.startsWith('docs/'))).toBe(true);
  });

  it('[ast-doc-graph-r8] a doc unit with no summary keeps an empty summary rather than refusing', async () => {
    const sb = docsRepoWith('extract-docs-nosummary', {
      'docs/workspace/plain.md': '@doc structural plain\n  repo: workspace\n  sources: [src/**]\n',
    });
    const r = await index(sb, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(docs(readStore(sb)).find((d) => d.file === 'docs/workspace/plain.md')?.summary).toBe('');
  });
});

