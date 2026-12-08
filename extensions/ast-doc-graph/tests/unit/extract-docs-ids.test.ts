import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { index, pitfalls, readStore, rules, writeConfiguration } from '../support/graph';

const pitfall = (id: string, summary: string): string[] => [`  - id: ${id}`, `    summary: "${summary}"`, '    class: gotcha', '    severity: low', '    trigger: "A trigger"', '    consequence: "A consequence"', '    evidence: "pitSym"'];

const DOC = [
  '@doc structural eg',
  '  repo: workspace',
  '  description: "A doc keyed in both id forms"',
  '  sources: [src/eg/**]',
  '',
  '@contract',
  '  - rule: "The numbered rule holds"',
  '    id: eg-r2',
  '    evidence: "numberedSym"',
  '  - rule: "The opaque rule holds"',
  '    id: eg-r-k3x9m',
  '    evidence: "opaqueSym"',
  '',
  '@pitfalls',
  ...pitfall('eg-p3', 'A numbered pitfall'),
  ...pitfall('eg-p-a1b2c', 'An opaque pitfall'),
  '',
].join('\n');

describe('the docs extractor over a corpus keyed in either id form', () => {
  it('[ast-doc-graph-r8] skips the id line of a numbered and an opaque contract rule, and keys each pitfall by its id less the doc slug', async () => {
    const repo = sandbox('extract-docs-ids');
    writeConfiguration(repo);
    mkdirSync(join(repo, 'docs/workspace'), { recursive: true });
    writeFileSync(join(repo, 'docs/workspace/eg.md'), DOC);
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(rules(readStore(repo)).map((rule) => [rule.id, rule.statement, rule.evidence_symbols, rule.detail])).toEqual([
      ['rule:eg:the-numbered-rule-holds', 'The numbered rule holds', ['numberedSym'], null],
      ['rule:eg:the-opaque-rule-holds', 'The opaque rule holds', ['opaqueSym'], null],
    ]);
    expect(pitfalls(readStore(repo)).map((p) => [p.id, p.statement, p.severity])).toEqual([
      ['pitfall:eg:p3', 'A numbered pitfall', 'low'],
      ['pitfall:eg:p-a1b2c', 'An opaque pitfall', 'low'],
    ]);
  });
});
