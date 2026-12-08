import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { MODULE, PLUGIN } from '../support/graph';

const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true })
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .flatMap((d) => {
      if (d.isDirectory()) return files(join(dir, d.name));
      if (d.name === 'ast-doc-graph' || d.name === 'ast-doc-graph.exe') return [];
      return [join(dir, d.name)];
    });

const hits = (pattern: RegExp, text: string, where: string): string[] =>
  text.split('\n').flatMap((line, i) => (pattern.test(line) ? [`${where}:${i + 1}: ${line}`] : []));

const tree = files(MODULE);

// The declared surface: the manifest, the module, the two helps, and the two READMEs.
const surface = [
  join(PLUGIN, 'manifest'),
  join(PLUGIN, 'README.md'),
  join(MODULE, 'module'),
  join(MODULE, 'README.md'),
  join(MODULE, 'help/index'),
  join(MODULE, 'help/query'),
].map((file) => [file, readFileSync(file, 'utf8')] as const);

const RULES: [name: string, pattern: RegExp, plants: string[], miss: string][] = [
  ['[ast-doc-graph-r12] no launcher edits PATH', /(^|[^A-Za-z0-9_])PATH\s*\+?=(?!=)/, ['export PATH="/opt/homebrew/bin:$PATH"', 'PATH+=":/opt/homebrew/bin"'], 'command -v node "$PATH"'],
  ['[ast-doc-graph-r4] no absolute /tmp path', /(^|[^A-Za-z0-9._~}/])\/tmp/, ['    CACHE_DIR="/tmp/ast-doc-graph-$(basename "$REPO_ROOT")"', '  SCRATCH_BASE="${CTX_SCRATCH_ROOT:-${TMPDIR:-/tmp}}"'], 'mkdir -p "$DRAWER/.contexture/tmp" "${base}/tmp" ~/tmp'],
  ['the shipped surface needs no shell runtime', /(needs: (bash|awk|sqlite3)|sqlite3 FTS5|command -v (bash|sqlite3|tsx)|node_modules\/\.bin)/i, ['# needs: bash', '  sqlite3 FTS5 compiles and queries the graph', 'command -v tsx', 'a project-local node_modules/.bin/tsx'], 'needs no bash, no sqlite3 and no TypeScript toolchain'],
  ['no pre-extension-root path', /\.contexture\/modules\/ast-doc-graph/, [' * Emits JSONL conforming to extensions/ast-doc-graph/.contexture/modules/ast-doc-graph/spec.md.'], 'extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/module'],
];

describe('the static census of the module tree', { concurrent: true }, () => {
  it('[ast-doc-graph-r4, ast-doc-graph-r12] the module tree holds the manifest, the two helps, the maintainer map, and the retired shell engine, whose files no command line declares', () => {
    const rel = tree.map((f) => relative(MODULE, f));
    for (const file of ['README.md', 'help/index', 'help/query', 'module', 'bin/ast-doc-index', 'bin/graph-query', 'extractors/ts/extract-ts.ts', 'loader/index-graph.ts', 'schema.sql', 'spec.md']) expect(rel).toContain(file);
    const module = readFileSync(join(MODULE, 'module'), 'utf8');
    const commands = module.split('\n').filter((line) => line.startsWith('# command:'));
    expect(commands).toEqual(['# command: index bin/ast-doc-graph index', '# command: query bin/ast-doc-graph query']);
    for (const line of commands) expect(line).not.toContain('scripts/');
  });

  it('[ast-doc-graph-r14] the manifest declares the module part and exactly the six binary lines, one per release triple', () => {
    const manifest = readFileSync(join(PLUGIN, 'manifest'), 'utf8');
    expect(manifest.split('\n').filter((line) => line.startsWith('# part:'))).toEqual(['# part: module modules/ast-doc-graph']);
    const binaries = manifest.split('\n').filter((line) => line.startsWith('# binary:'));
    expect(binaries).toHaveLength(6);
    for (const triple of ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-musl', 'aarch64-unknown-linux-musl', 'x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc']) {
      expect(binaries.some((line) => line.includes(` ${triple} rust/dist/${triple}/ast-doc-graph`)), triple).toBe(true);
    }
    expect(manifest.split('\n').filter((line) => line.startsWith('# needs:') || line.startsWith('# probe:'))).toEqual([]);
  });

  it.each(RULES)('%s', (name, pattern) => {
    const scanned = name.includes('shipped surface') ? surface : tree.map((file) => [file, readFileSync(file, 'utf8')] as const);
    expect(scanned.flatMap(([file, text]) => hits(pattern, text, relative(MODULE, file)))).toEqual([]);
  });

  it.each(RULES)('null check: %s reads every planted line and passes its near miss', (_name, pattern, plants, miss) => {
    expect(hits(pattern, [miss, ...plants].join('\n'), 'plant')).toEqual(plants.map((p, i) => `plant:${i + 2}: ${p}`));
  });
});
