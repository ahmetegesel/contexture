import { appendFileSync, cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { RECORD_ROOT } from '../support/drawer';
import { fileKey } from '../support/keys';
import { sandbox } from '../support/sandbox';
import { moduleDirs, text, walk } from './walk';

const STORE_REACH = /\.contexture\/(sessions|units)|storage\/drivers\/|drivers\/[a-z0-9_-]+\/driver|driver-resolver[^|;]* resolve([^a-z]|$)|sqlite3|tmp\/locks/;
const COMMENT = /^[ \t]*(#|\/\/)/;

const UNIT = 'base/.contexture/modules/unit';
const GRAPH = 'extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph';

const ALLOW: readonly [file: string, line: string, why: string][] = [
  [`${UNIT}/data`, 'root: .contexture/units', 'the unit namespace declaration the storage core reads'],
  [`${UNIT}/data`, 'fallback_root: .contexture/sessions', 'the unit namespace declaration the storage core reads'],
  [`${GRAPH}/bin/graph-query`, 'SQLITE_BIN="/usr/bin/sqlite3"', 'the graph module queries its own graph database'],
  [`${GRAPH}/bin/graph-query`, '  SQLITE_BIN="$(command -v sqlite3 || true)"', 'the graph module queries its own graph database'],
  [`${GRAPH}/bin/graph-query`, '  echo "Error: sqlite3 binary not found." >&2', 'the graph module queries its own graph database'],
  [`${GRAPH}/loader/index-graph.ts`, "    const sqliteBin = fs.existsSync('/usr/bin/sqlite3') ? '/usr/bin/sqlite3' : 'sqlite3';", 'the graph loader writes its own graph database'],
  [`${GRAPH}/bin/ast-doc-index`, '    SQLITE_BIN="${SQLITE_BIN:-$(command -v sqlite3 || true)}"', 'the graph module reads its docs index from its own graph database'],
  [`${GRAPH}/bin/ast-doc-index`, `      echo "Error: sqlite3 is not on the PATH, so the graph's docs index cannot be read" >&2`, 'the graph module reads its docs index from its own graph database'],
];

const allowed = new Set(ALLOW.map(([file, line]) => `${file}\n${line}`));

function scan(root: string) {
  const files = moduleDirs(root)
    .flatMap((d) => walk(d))
    .filter((f) => !f.endsWith('.md') && !fileKey(f).includes('/help/'))
    .filter((f) => !readFileSync(f).subarray(0, 4096).includes(0));
  let flagged = 0;
  const remainder: string[] = [];
  for (const file of files) {
    const rel = fileKey(relative(root, file));
    text(file)
      .split('\n')
      .forEach((line, i) => {
        if (COMMENT.test(line) || !STORE_REACH.test(line.replace(/["'\\]/g, ''))) return;
        flagged++;
        if (!allowed.has(`${rel}\n${line}`)) remainder.push(`${rel}:${i + 1}: ${line}`);
      });
  }
  return { files: files.length, flagged, remainder };
}

function plantedTree(line: string): string {
  const tree = sandbox('bypass-plant');
  cpSync(join(ROOT, 'base/.contexture/modules/unit'), join(tree, 'base/.contexture/modules/unit'), { recursive: true });
  appendFileSync(join(tree, 'base/.contexture/modules/unit/scripts/board'), `${line}\n`);
  return tree;
}

// a plant under the extensions folder, so the census's extension walk is the one that reads it;
// the module script is written fresh, since the docs shell scripts retired with the binary
const EXTENSION_PLANT = 'extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/scripts/probe-bypass';

function plantedExtension(line: string): string {
  const tree = sandbox('bypass-extension-plant');
  mkdirSync(dirname(join(tree, EXTENSION_PLANT)), { recursive: true });
  writeFileSync(join(tree, EXTENSION_PLANT), `#!/bin/sh\n${line}\n`);
  return tree;
}

describe.concurrent('the static store-bypass check: module code reaches the store only through the storage core', () => {
  it('[the-record-r10] every module line naming the store, a driver, the resolver answer, sqlite3, or the lock area is allow-listed by its exact text', () => {
    const r = scan(ROOT);
    // the docs module's shell scripts retired with its binary; the graph's loader and bins and
    // the base modules' scripts stand at 46
    expect(r.files).toBeGreaterThan(40);
    expect(r.flagged).toBeGreaterThan(0);
    expect(r.remainder.join('\n')).toBe('');
    expect(r.flagged).toBe(ALLOW.length);
  });

  it.each([
    ['a direct read of the posix record store', 'cat "$CTX_ROOT/.contexture/sessions/$1/journal.md"'],
    ['a direct posix driver call', '"$CTX_ROOT/.contexture/storage/drivers/posix/driver" store.get unit "$1/state"'],
    ['a name split by quoting', 'cat "$CTX_ROOT/.contexture/"sess"ions/$1/state.md"'],
  ])('[the-record-r10] %s planted in a verb reads red', (_name, line) => {
    const r = scan(plantedTree(line));
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain(line);
  });

  it('[the-record-r10] a bypass line planted in an extension module reads red through the extensions/ walk', () => {
    const line = `cat "$CTX_ROOT/${RECORD_ROOT}/$1/state"`;
    const r = scan(plantedExtension(line));
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain(line);
  });
});
