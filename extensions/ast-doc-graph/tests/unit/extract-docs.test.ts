import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { binary, CRATE } from '../support/graph';

const FIXTURE = join(CRATE, 'crates/graph/tests/fixtures/docs');

describe('the docs extractor through the binary', () => {
  it('[ast-doc-graph-r8] the docs fixture corpus reads EXACT through the engine compare', async () => {
    const r = await exec(binary(), ['docs-compare', '--root', FIXTURE, '--docs-root', 'docs', '--docs', join(FIXTURE, 'reference/docs.jsonl'), '--rules', join(FIXTURE, 'reference/rules.jsonl'), '--pitfalls', join(FIXTURE, 'reference/pitfalls.jsonl')], { cwd: FIXTURE });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('RESULT: EXACT');
  });
});
