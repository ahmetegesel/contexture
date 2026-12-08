import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { MODULE, PLUGIN } from '../support/graph';

const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true })
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .flatMap((d) => {
      if (d.isDirectory()) return d.name === 'bin' ? [] : files(join(dir, d.name));
      return [join(dir, d.name)];
    });

const hits = (pattern: RegExp, text: string, where: string): string[] =>
  text.split('\n').flatMap((line, i) => (pattern.test(line) ? [`${where}:${i + 1}: ${line}`] : []));

const RULES: [name: string, pattern: RegExp, plants: string[], miss: string][] = [
  ['[ast-doc-graph-r12] no launcher edits PATH', /(^|[^A-Za-z0-9_])PATH\s*\+?=(?!=)/, ['export PATH="/opt/homebrew/bin:$PATH"', 'PATH+=":/opt/homebrew/bin"'], 'command -v node "$PATH"'],
  ['[ast-doc-graph-r4] no absolute /tmp path', /(^|[^A-Za-z0-9._~}/])\/tmp/, ['    CACHE_DIR="/tmp/ast-doc-graph-$(basename "$REPO_ROOT")"', '  SCRATCH_BASE="${CTX_SCRATCH_ROOT:-${TMPDIR:-/tmp}}"'], 'mkdir -p "$DRAWER/.contexture/tmp" "${base}/tmp" ~/tmp'],
  ['the shipped module needs no shell runtime', /(needs: (bash|awk|sqlite3)|sqlite3 FTS5|command -v (bash|sqlite3|tsx)|node_modules\/\.bin)/i, ['# needs: bash', '  sqlite3 FTS5 compiles and queries the graph', 'command -v tsx', 'a project-local node_modules/.bin/tsx'], 'needs no bash, no sqlite3 and no TypeScript toolchain'],
  ['no pre-extension-root path', /\.contexture\/modules\/ast-doc-graph/, [' * Emits JSONL conforming to extensions/ast-doc-graph/.contexture/modules/ast-doc-graph/spec.md.'], 'extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/module'],
];

const tree = files(MODULE);

describe('the static census of the module tree', { concurrent: true }, () => {
  it('[ast-doc-graph-r4, ast-doc-graph-r12] the module tree holds the manifest, the two helps, and the maintainer map; the command lines name the binary and the manifest the six triples', () => {
    const rel = tree.map((f) => relative(MODULE, f));
    expect(rel.sort()).toEqual(['README.md', 'help/index', 'help/query', 'module']);
    const module = readFileSync(join(MODULE, 'module'), 'utf8');
    expect(module.split('\n').filter((line) => line.startsWith('# command:'))).toEqual(['# command: index bin/ast-doc-graph index', '# command: query bin/ast-doc-graph query']);
    const manifest = readFileSync(join(PLUGIN, 'manifest'), 'utf8');
    const binaries = manifest.split('\n').filter((line) => line.startsWith('# binary:'));
    expect(binaries).toHaveLength(6);
    for (const triple of ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-musl', 'aarch64-unknown-linux-musl', 'x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc']) {
      expect(binaries.some((line) => line.includes(` ${triple} rust/dist/${triple}/ast-doc-graph`)), triple).toBe(true);
    }
    expect(manifest.split('\n').filter((line) => line.startsWith('# needs:') || line.startsWith('# probe:'))).toEqual([]);
  });

  it.each(RULES)('%s', (_name, pattern) => {
    expect(tree.flatMap((f) => hits(pattern, readFileSync(f, 'utf8'), relative(MODULE, f)))).toEqual([]);
  });

  it.each(RULES)('null check: %s reads every planted line and passes its near miss', (_name, pattern, plants, miss) => {
    expect(hits(pattern, [miss, ...plants].join('\n'), 'plant')).toEqual(plants.map((p, i) => `plant:${i + 2}: ${p}`));
  });
});
