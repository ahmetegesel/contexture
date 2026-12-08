import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { stage } from '@support/stage';
import { binary, index, miniRepo, readStore, STORE } from '../support/graph';

describe('the shipped index grammar', { concurrent: true }, () => {
  it('[ast-doc-graph-r6] --clean removes a stale store before the load, so the new graph replaces it', async () => {
    const repo = miniRepo('surface-clean');
    const first = await index(repo, ['--clean']);
    expect(first.code).toBe(0);
    writeFileSync(STORE(repo), 'not a store\n');
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(readStore(repo).format).toBe('graph/1');
    expect(readStore(repo).symbols.length).toBeGreaterThan(0);
  });

  it('[ast-doc-graph-r6] --clean with --delta refuses rc 1 in the shell\'s words and leaves the store', async () => {
    const repo = miniRepo('surface-refuse');
    expect((await index(repo, ['--clean'])).code).toBe(0);
    const before = readFileSync(STORE(repo));
    const r = await index(repo, ['--clean', '--delta']);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe('Error: --clean and --delta cannot be used together.\n');
    expect(readFileSync(STORE(repo)).equals(before)).toBe(true);
  });

  it('[ast-doc-graph-r6, ast-doc-graph-r3, ast-doc-graph-r5] --clean keeps a store outside the refused repository or source root, so the refusal writes nothing', async () => {
    const cwd = stage('posix', 'surface-clean-refuse-cwd');
    const bare = sandbox('surface-clean-refuse-bare');
    const outsideStore = join(sandbox('surface-clean-refuse-store'), 'graph.json');
    writeFileSync(outsideStore, 'old store\n');
    const outside = await index(bare, ['--clean', '--db', outsideStore], { cwd });
    expect(outside.code).toBe(1);
    expect(outside.stderr).toContain('runs inside a contexture drawer');
    expect(readFileSync(outsideStore, 'utf8')).toBe('old store\n');
    const repo = miniRepo('surface-clean-refuse-src');
    const srcStore = join(sandbox('surface-clean-refuse-src-store'), 'graph.json');
    writeFileSync(srcStore, 'old store\n');
    const badSrc = await index(repo, ['--clean', '--db', srcStore, '--src-dir', 'missing']);
    expect(badSrc.code).toBe(1);
    expect(badSrc.stderr).toContain('source directory');
    expect(readFileSync(srcStore, 'utf8')).toBe('old store\n');
  });

  it('[ast-doc-graph-r14] help, --help, and -h print the shipped usage rc 0, naming index and query', async () => {
    const repo = miniRepo('surface-help');
    for (const args of [['help'], ['--help'], ['-h']]) {
      const r = await exec(binary(), args, { cwd: repo });
      expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
      expect(r.stdout).toContain('ast-doc-graph index [--repo-root <path>]');
      expect(r.stdout).toContain('ast-doc-graph query symbol|search|callers|callees|rules|pitfalls|stats');
      expect(r.stdout).toContain('engine verbs (maintainers; not the shipped commands)');
    }
  });

  it('[ast-doc-graph-r14] --repo-root and --src-dir are the shipped spellings, and the engine spellings still parse', async () => {
    const repo = miniRepo('surface-flags');
    const shipped = await index(repo, ['--clean', '--repo-root', repo, '--src-dir', 'src', '--db', STORE(repo)]);
    expect(shipped.code, shipped.stderr).toBe(0);
    const engine = await exec(binary(), ['index', '--root', repo, '--src-root', 'src', '--db', STORE(repo)], { cwd: repo });
    expect(engine.code, engine.stderr).toBe(0);
    expect(readStore(repo).graph_meta?.src_root).toBe(`${repo}/src`);
  });

  it('[ast-doc-graph-r15] the index summary prints the database, format, mode, sources, symbols, edges, docs, rules, pitfalls, and indexed files', async () => {
    const repo = miniRepo('surface-summary');
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    const lines = r.stdout.split('\n');
    for (const prefix of ['  DATABASE: ', '  FORMAT: graph/1', '  MODE: walk', '  SOURCES: ', '  SYMBOLS: ', '  EDGES: ', '    CALLS: ', '  DOCS: ', '  RULES: ', '  PITFALLS: ', '  INDEXED_FILES: ']) {
      expect(lines.some((line) => line.startsWith(prefix)), prefix).toBe(true);
    }
    expect(lines).toContain('@graph_loaded');
  });

  it('[ast-doc-graph-r14] --file names delta targets and an unknown option refuses rc 1 with the usage', async () => {
    const repo = miniRepo('surface-file');
    expect((await index(repo, ['--clean'])).code).toBe(0);
    appendFileSync(join(repo, 'src/orders/price.ts'), '\nexport const priced = 1;\n');
    const r = await index(repo, ['--delta', '--file', 'src/orders/price.ts']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('  MODIFIED_FILES: 1');
    const bad = await index(repo, ['--nope']);
    expect(bad.code).toBe(1);
    expect(bad.stderr).toContain("unknown option '--nope'");
    expect(bad.stderr).toContain('usage:');
  });
});
