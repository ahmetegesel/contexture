import { chmodSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { docs, index, indexed, miniRepo, readStore, rules, writeConfiguration } from '../support/graph';

const GUIDE = [
  '# A guide page quoting the grammar',
  '',
  '@contract',
  '  - rule: "A quoted grammar rule"',
  '    evidence: "quotedWork"',
  '',
  '! [high/bug] guide-p1: A quoted bang pitfall',
  '',
].join('\n');

describe('the docs walk', { concurrent: true }, () => {
  it.each([[[]], [['--clean']]])('[ast-doc-graph-r7] a rule or pitfall block before any @doc line is skipped with one warning naming its file, and the rest of the corpus indexes (%j)', async (args) => {
    const repo = miniRepo('walk-unitless');
    writeFileSync(join(repo, 'docs/guide.md'), GUIDE);
    const r = await index(repo, args);
    expect(r.code, r.stderr).toBe(0);
    for (const line of ['  DOCS: 1', '  RULES: 2', '  PITFALLS: 1']) expect(r.stdout.split('\n')).toContain(line);
    const named = r.stderr.split('\n').filter((l) => l.includes('guide.md'));
    expect(named).toEqual(['Warning: skipping 2 rule or pitfall entries before any @doc line in docs/guide.md']);
    expect(rules(readStore(repo)).filter((rule) => rule.doc_id === 'doc:orders:order-flow').length).toBe(2);
  });

  it('[ast-doc-graph-r1] a walked markdown with no doc is stamped like any walked file, so a later delta reads it as indexed', async () => {
    const repo = miniRepo('walk-plain-doc');
    writeFileSync(join(repo, 'docs/orders/plain.md'), '# just notes\n');
    const full = await index(repo, ['--clean']);
    expect(full.code, full.stderr).toBe(0);
    const stamp = indexed(readStore(repo))['docs/orders/plain.md'];
    expect(stamp).toBeDefined();
    expect(stamp.mode).toBe('walk');
    expect(stamp.hash).toMatch(/^[0-9a-f]{64}$/);
    const delta = await index(repo, ['--delta']);
    expect(delta.code, delta.stderr).toBe(0);
    expect(delta.stdout).toBe('');
  });

  it('[ast-doc-graph-r2] a repository with no docs folder walks its root outside the exclusion folders, so no node_modules or tests markdown is read or recorded', async () => {
    const repo = sandbox('walk-root');
    writeConfiguration(repo);
    const doc = (slug: string) => `@doc structural ${slug}\n  repo: workspace\n  description: "${slug} probe"\n  sources: [src/**]\n  keywords: [${slug}]\n`;
    for (const [rel, slug] of [['README.md', 'readme'], ['guide/intro.md', 'intro'], ['node_modules/pkg/README.md', 'pkg'], ['tests/notes.md', 'notes']]) {
      mkdirSync(join(repo, rel, '..'), { recursive: true });
      writeFileSync(join(repo, rel), doc(slug));
    }
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.split('\n')).toContain('  DOCS: 2');
    expect(Object.keys(indexed(readStore(repo))).filter((f) => f.endsWith('.md')).sort()).toEqual(['README.md', 'guide/intro.md']);
  });

  it.skipIf(process.getuid?.() === 0)('[ast-doc-graph-r2] an unreadable folder under an excluded path never stops the walk: the drawer\'s scratch and node_modules are pruned, never entered', async () => {
    const repo = sandbox('walk-locked');
    writeConfiguration(repo);
    writeFileSync(join(repo, 'README.md'), '@doc structural readme\n  repo: workspace\n  description: "readme probe"\n  sources: [src/**]\n  keywords: [readme]\n');
    const locked = ['.contexture/tmp/locked', 'node_modules/locked'].map((rel) => join(repo, rel));
    for (const dir of locked) {
      mkdirSync(join(dir, 'inner'), { recursive: true });
      chmodSync(dir, 0o000);
    }
    try {
      const r = await index(repo, ['--clean']);
      expect(r.code, r.stderr).toBe(0);
      expect(r.stderr).not.toContain('Permission denied');
      expect(r.stdout.split('\n')).toContain('  DOCS: 1');
    } finally {
      for (const dir of locked) chmodSync(dir, 0o755);
    }
  });

  it.each<[string, (repo: string) => void]>([
    ['no docs folder and no markdown under the root', (repo) => rmSync(join(repo, 'docs'), { recursive: true })],
    ['a docs folder holding no markdown', (repo) => {
      rmSync(join(repo, 'docs'), { recursive: true });
      mkdirSync(join(repo, 'docs/orders'), { recursive: true });
      writeFileSync(join(repo, 'docs/orders/notes.txt'), 'not markdown\n');
    }],
  ])('[ast-doc-graph-r2] a repository with %s indexes its code and an empty docs side, rc 0', async (_shape, shape) => {
    const repo = miniRepo('walk-nomd');
    shape(repo);
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    for (const line of ['  DOCS: 0', '  RULES: 0', '  PITFALLS: 0']) expect(r.stdout.split('\n')).toContain(line);
    expect(docs(readStore(repo))).toEqual([]);
    expect(readStore(repo).symbols.some((s) => s.qname === 'validateCart')).toBe(true);
  });
});
