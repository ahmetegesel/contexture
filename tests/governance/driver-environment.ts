import { existsSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { walk } from './walk';

// The driver-environment source census: no product source reads an environment value for the
// file driver's name or place. It scans every Rust source under base/crates/*/src, code and
// comments alike, for the two names, with no allowed site. Each crate's src folder carries its
// own file-count floor, so a missing or empty root reads red.

export const SOURCE_ROOT = 'base/crates';

export const NAMES = ['CTX_DRIVER_NAME', 'CTX_DRIVER_PLACE'] as const;

export const ROOTS: readonly { crate: string; floor: number }[] = [
  { crate: 'ctx', floor: 1 },
  { crate: 'ctx-core', floor: 44 },
  { crate: 'ctx-loop', floor: 15 },
  { crate: 'engine', floor: 104 },
  { crate: 'record', floor: 13 },
  { crate: 'storage', floor: 33 },
] as const;

export const FLOOR = ROOTS.reduce((sum, entry) => sum + entry.floor, 0);

export type RootCount = { root: string; files: number; floor: number };

export type Hit = { file: string; at: number; name: string; text: string };

export type Scan = {
  files: string[];
  scanned: string[];
  roots: RootCount[];
  short: string[];
  floor: number;
  hits: Hit[];
};

export function sourceFiles(root: string): { files: string[]; roots: RootCount[] } {
  const files: string[] = [];
  const roots: RootCount[] = [];
  for (const entry of ROOTS) {
    const rel = `${SOURCE_ROOT}/${entry.crate}/src`;
    const dir = join(root, rel);
    let count = 0;
    if (existsSync(dir) && statSync(dir).isDirectory()) {
      for (const f of walk(dir)) {
        if (!f.endsWith('.rs')) continue;
        files.push(relative(root, f).replaceAll('\\', '/'));
        count += 1;
      }
    }
    roots.push({ root: rel, files: count, floor: entry.floor });
  }
  return { files: files.sort(), roots };
}

// One census over the tree at root: every line holding either name is a hit, whether it is code,
// a comment, or a string; a crate whose src holds fewer files than its floor reads in short.
export function scan(root: string): Scan {
  const { files, roots } = sourceFiles(root);
  const short = roots.filter((r) => r.files < r.floor).map((r) => r.root);
  const hits: Hit[] = [];
  for (const file of files) {
    const lines = readFileSync(join(root, file), 'utf8').split('\n');
    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i]!;
      for (const name of NAMES) {
        if (line.includes(name)) {
          hits.push({ file, at: i + 1, name, text: line.trim() });
        }
      }
    }
  }
  return {
    files,
    scanned: [...files],
    roots,
    short,
    floor: FLOOR,
    hits,
  };
}
