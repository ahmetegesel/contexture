import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { binary, CRATE } from '../support/graph';

const FIXTURES = join(CRATE, 'crates/graph/tests/fixtures');
const EDGE_CASES = join(FIXTURES, 'edge-cases');

describe('the TypeScript extractor through the binary', { concurrent: true }, () => {
  it('[ast-doc-graph-r1] the edge-case corpus reads EXACT: signatures, objects, classes, computed keys, exports, types, and line maps', async () => {
    const r = await exec(binary(), ['compare', '--root', EDGE_CASES, '--files', join(EDGE_CASES, 'files.txt'), '--symbols', join(EDGE_CASES, 'reference/symbols.jsonl'), '--edges', join(EDGE_CASES, 'reference/edges.jsonl')], { cwd: EDGE_CASES });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('RESULT: EXACT');
  });
});
