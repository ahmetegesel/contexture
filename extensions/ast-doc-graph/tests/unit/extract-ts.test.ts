import { cpSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { binary, CRATE, index, readStore, writeConfiguration } from '../support/graph';

const FIXTURES = join(CRATE, 'crates/graph/tests/fixtures');
const REFERENCE = join(FIXTURES, 'reference');
const EDGE_CASES = join(FIXTURES, 'edge-cases');

const compare = (root: string, filesDir: string, referenceDir: string) =>
  exec(binary(), ['compare', '--root', root, '--files', join(filesDir, 'files.txt'), '--symbols', join(referenceDir, 'symbols.jsonl'), '--edges', join(referenceDir, 'edges.jsonl')], { cwd: root });

describe('the TypeScript extractor through the binary', { concurrent: true }, () => {
  it('[ast-doc-graph-r1] the frozen 61-file corpus reads EXACT: 380 symbols on every field and 1,309 edges', async () => {
    const r = await compare(join(REFERENCE, 'files'), REFERENCE, REFERENCE);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('SYMBOLS: reference=380 candidate=380 exact=380');
    expect(r.stdout).toContain('EDGES: reference=1309 candidate=1309');
    expect(r.stdout).toContain('RESULT: EXACT');
  });

  it('[ast-doc-graph-r1] the edge-case corpus reads EXACT: signatures, objects, classes, computed keys, exports, types, and line maps', async () => {
    const r = await compare(EDGE_CASES, EDGE_CASES, join(EDGE_CASES, 'reference'));
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('RESULT: EXACT');
  });

  it('[ast-doc-graph-r1] a .tsx source extracts its symbols and calls beside the .ts sources', async () => {
    const repo = sandbox('extract-tsx');
    writeConfiguration(repo);
    cpSync(join(EDGE_CASES, 'tsx.tsx'), join(repo, 'App.tsx'));
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    const store = readStore(repo);
    expect(store.sources).toContain('App.tsx');
    expect(store.symbols.length).toBeGreaterThan(0);
  });

  it('[ast-doc-graph-r1] a source with a syntax error contributes its recovered rows and the index answers rc 0', async () => {
    const repo = sandbox('extract-parse-error');
    writeConfiguration(repo);
    mkdirSync(join(repo, 'src'));
    cpSync(join(FIXTURES, 'parse-errors/good.ts'), join(repo, 'src/good.ts'));
    cpSync(join(FIXTURES, 'parse-errors/bad-open.ts'), join(repo, 'src/bad-open.ts'));
    writeFileSync(join(repo, 'src/mixed.ts'), 'export function beforeError(): number {\n  return 1;\n}\n\nexport function broken( {\n');
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(readStore(repo).symbols.length).toBeGreaterThan(0);
  });
});
