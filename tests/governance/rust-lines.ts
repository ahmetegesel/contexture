import { existsSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { kids, walk } from './walk';

// The shared reader of the native censuses (native-census.test.ts): the Rust sources the build
// compiles into the shipped binary, each read as its code lines alone (no comment line, no
// unit test module), the line text trimmed, with the function it stands in.

export type RustLine = { file: string; at: number; text: string; fn: string };
export type Census = 'write' | 'literal' | 'launch';
export type Row = { census: Census; cls: string; file: string; why: string; text: string };

export const TABLE = 'tests/governance/native-census.txt';

// the functions that write a path their caller names, so each call is a write of the caller's
// own: the sys helpers, the move engine's state file helpers, the behavior test's part copy, and
// the private tools' call from files (its stdout and stderr files)
export const HELPERS = [
  'mkdir_p', 'create_new', 'mkdir_private', 'move_entry', 'copy_tree', 'copy_file', 'remove_tree', 'remove_scratch', 'open_up', 'mktemp', 'mktemp_dir',
  'write_file', 'cp', 'remove_glob', 'cp_r', 'run_files', 'cp_p',
];

// the std::fs writers, called through fs:: or bare after a use import (never another path's
// function of the same name, such as io::copy)
const FS_WRITE = String.raw`(?<![\w.:])(?:(?:std::)?fs::)?(?:write|create_dir_all|create_dir|remove_file|remove_dir_all|remove_dir|rename|copy|hard_link|soft_link|set_permissions)`;
const STD_WRITE = String.raw`\b(?:File::create(?:_new)?|OpenOptions::new|File::options|DirBuilder::new|symlink|set_times)|\.(?:set_permissions|set_len)`;
export const WRITE = new RegExp(String.raw`(?:${FS_WRITE}|${STD_WRITE}|(?<![\w.])(?:\w+::)*(?:${HELPERS.join('|')}))\s*\(`);
// a declared C entry that writes a path or a descriptor's file
export const CWRITE = /\bfn\s+(?:unlink\w*|rename\w*|mkdir\w*|rmdir|open\w*|creat|chmod|fchmod\w*|lchmod|chown|fchown\w*|lchown|link\w*|symlink\w*|truncate|ftruncate|mkdtemp|mkstemp\w*|mkfifo\w*|mknod\w*|utimes|futimes|lutimes|utimensat|futimens|remove)\s*\([^)]*\)[^{]*;/;
export const LAUNCH = /\bCommand::new\s*\(|\.(?:spawn|exec|status|output)\s*\(\s*\)|\bCommand(?:Ext)?::(?:spawn|output|status|exec)\s*\(/;
// a declared C entry that starts a program: a signature closed by a semicolon, never a body
export const EXTERN = /\bfn\s+(?:exec\w*|fork|vfork|posix_spawn\w*|system|popen)\s*\([^)]*\)[^{]*;/;
// a literal naming the record roots or the lock layout: a locks folder segment, a .lock name,
// the storage moving marker, a sessions or units root
export const LITERAL = /(?:^|\/)locks(?:\/|$| )|\.lock\b|storage-moving|(?:^|\/)(?:sessions|units)(?:\/|$| )/;

export function rustFiles(root: string): string[] {
  return kids(join(root, 'base/crates'))
    .flatMap((crate) => walk(join(crate, 'src')))
    .filter((f) => f.endsWith('.rs'));
}

const COMMENT = /^\s*\/\//;
const TESTS = /^\s*#\[cfg\(test\)\]\s*$/;
const MOD = /^(\s*)mod\s+\w+\s*\{(\s*\}\s*$)?/;
const FN = /\bfn\s+(\w+)/;

// the code lines of one source: a unit test module (a #[cfg(test)] line opening a mod, through
// the closing brace at the mod line's own indentation) left out, the code after it still read
export function codeLines(root: string, file: string): RustLine[] {
  const lines = readFileSync(file, 'utf8').split('\n');
  const out: RustLine[] = [];
  let fn = '';
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const mod = TESTS.test(line) ? MOD.exec(lines[i + 1] ?? '') : null;
    if (mod) {
      i += 1;
      if (!mod[2]) while (i + 1 < lines.length && lines[++i]!.trimEnd() !== `${mod[1]}}`);
      continue;
    }
    if (COMMENT.test(line) || line.trim() === '') continue;
    fn = FN.exec(line)?.[1] ?? fn;
    out.push({ file: relative(root, file), at: i + 1, text: line.trim(), fn });
  }
  return out;
}

// the byte and text literals one line holds, their contents joined by a blank
export function literals(text: string): string {
  return [...text.matchAll(/b?"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]).join(' ');
}

export function flags(census: Census, l: RustLine): boolean {
  if (census === 'literal') return LITERAL.test(literals(l.text));
  // a function's own signature names it, never a call
  const t = l.text.replace(/\bfn\s+\w+\s*(?:<[^>]*>)?\s*\(/, 'fn (');
  return census === 'write' ? WRITE.test(t) || CWRITE.test(l.text) : LAUNCH.test(t) || EXTERN.test(l.text);
}

export function readTable(path: string): Row[] {
  if (!existsSync(path)) return [];
  return readFileSync(path, 'utf8')
    .split('\n')
    .filter((l) => l !== '' && !l.startsWith('#'))
    .map((l) => {
      const [census, cls, file, why, ...text] = l.split('\t');
      return { census: census as Census, cls: cls!, file: file!, why: why!, text: text.join('\t') };
    });
}

export type Result = { files: number; flagged: (RustLine & { cls?: string })[]; remainder: string[]; dead: string[] };

// one census over the given sources: each flagged line takes one table row of its file and
// text (a row allows one line), the rest is the remainder; a row of a scanned file no line takes
// is dead
export function scan(root: string, census: Census, rows: readonly Row[], files: readonly string[] = rustFiles(root)): Result {
  const free = new Map<string, Row[]>();
  for (const r of rows.filter((r) => r.census === census)) {
    const k = `${r.file}\n${r.text}`;
    free.set(k, [...(free.get(k) ?? []), r]);
  }
  const flagged: Result['flagged'] = [];
  const remainder: string[] = [];
  const scanned = new Set<string>();
  for (const f of files) {
    scanned.add(relative(root, f));
    for (const l of codeLines(root, f).filter((l) => flags(census, l))) {
      const row = free.get(`${l.file}\n${l.text}`)?.shift();
      flagged.push({ ...l, cls: row?.cls });
      if (!row) remainder.push(`${l.file}:${l.at}: ${l.text}`);
    }
  }
  const dead = [...free.values()].flat().filter((r) => scanned.has(r.file)).map((r) => `DEAD ${r.census} ${r.file}: ${r.text}`);
  return { files: files.length, flagged, remainder, dead };
}
