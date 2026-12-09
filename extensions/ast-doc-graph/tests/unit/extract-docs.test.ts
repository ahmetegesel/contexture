import { cpSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { binary, CRATE, docs, index, readStore, writeConfiguration } from '../support/graph';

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
  it('[ast-doc-graph-r8] the docs fixture corpus reads EXACT through the engine compare', async () => {
    const r = await exec(binary(), ['docs-compare', '--root', FIXTURE, '--docs-root', 'docs', '--docs', join(FIXTURE, 'reference/docs.jsonl'), '--rules', join(FIXTURE, 'reference/rules.jsonl'), '--pitfalls', join(FIXTURE, 'reference/pitfalls.jsonl')], { cwd: FIXTURE });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('RESULT: EXACT');
  });

  it('[ast-doc-graph-r8] a rule or pitfall before any @doc line is skipped with one warning naming its file', async () => {
    const sb = docsRepoWith('extract-docs-unitless', {
      'docs/guide.md': '# A guide\n\n@contract\n  - rule: "quoted"\n    evidence: "quotedWork"\n',
    });
    const r = await index(sb, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain('Warning: skipping 1 rule or pitfall entry before any @doc line in docs/guide.md');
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
