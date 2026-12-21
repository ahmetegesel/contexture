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
  'sys::replace', 'sys::remove_file', 'sys::remove_dir_all_retry',  'write_file', 'cp', 'remove_glob', 'cp_r', 'run_files', 'cp_p',
];

// the std::fs writers, called through fs:: or bare after a use import (never another path's
// function of the same name, such as io::copy)
const FS_WRITE = String.raw`(?<![\w.:])(?:(?:std::)?fs::)?(?:write|create_dir_all|create_dir|remove_file|remove_dir_all|remove_dir|rename|copy|hard_link|soft_link|set_permissions)`;
const STD_WRITE = String.raw`\b(?:File::create(?:_new)?|OpenOptions::new|File::options|DirBuilder::new|symlink|set_times)|\.(?:set_permissions|set_len)`;
export const WRITE = new RegExp(String.raw`(?:${FS_WRITE}|${STD_WRITE}|(?<![\w.])(?:\w+::)*(?:${HELPERS.join('|')}))\s*\(`);
// a declared C entry that writes a path or a descriptor's file
export const CWRITE = /\bfn\s+(?:unlink\w*|rename\w*|mkdir\w*|rmdir|open\w*|creat|chmod|fchmod\w*|lchmod|chown|fchown\w*|lchown|link\w*|symlink\w*|truncate|ftruncate|mkdtemp|mkstemp\w*|mkfifo\w*|mknod\w*|utimes|futimes|lutimes|utimensat|futimens|remove)\s*\([^)]*\)[^{]*;/;
// a process start: a command built, or a start on a command or child, never a domain method
// that shares a name (a record item's status()); the receivers of a bare status() are the names
// a command or child takes here (c, cmd, command, child)
export const LAUNCH = /\bCommand::new\s*\(|\.(?:spawn|exec|output)\s*\(\s*\)|\)\.status\s*\(\s*\)|\b(?:c|cmd|command|child)\.status\s*\(\s*\)|\bCommand(?:Ext)?::(?:spawn|output|status|exec)\s*\(/;
// a declared C entry that starts a program: a signature closed by a semicolon, never a body
export const EXTERN = /\bfn\s+(?:exec\w*|fork|vfork|posix_spawn\w*|system|popen)\s*\([^)]*\)[^{]*;/;
// a literal naming the record roots or the lock layout: a locks folder segment, a .lock name,
// the storage moving marker, a sessions or units root; a root name counts only inside a path, so
// a token pattern such as "sessions/" in the migration's scan is no drawer literal
export const LITERAL = /(?:^|\/)locks(?:\/|$| )|\.lock\b|storage-moving|\/(?:sessions|units)(?:\/|$| )/;

export function rustFiles(root: string): string[] {
  return kids(join(root, 'base/crates'))
    .flatMap((crate) => walk(join(crate, 'src')))
    .filter((f) => f.endsWith('.rs'));
}

// the suite's fixture driver is a thin second driver forwarding to the product file driver; its
// source holds no lock layout or record root literal, and the literal census reads it beside the
// shipped crates to hold that absence, while the write and launch censuses stay on what the
// binary ships
export function fixtureRustFiles(root: string): string[] {
  return walk(join(root, 'tests/fixtures/storage-fixture/rust/src')).filter((f) => f.endsWith('.rs'));
}

// the file key every census row and every line reads: the repository-relative path with forward
// slashes on a Windows host too, so the table's keys and the walk's paths meet
export const sourceKey = (root: string, file: string): string => relative(root, file).replaceAll('\\', '/');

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
    out.push({ file: sourceKey(root, file), at: i + 1, text: line.trim(), fn });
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
    scanned.add(sourceKey(root, f));
    for (const l of codeLines(root, f).filter((l) => flags(census, l))) {
      const row = free.get(`${l.file}\n${l.text}`)?.shift();
      flagged.push({ ...l, cls: row?.cls });
      if (!row) remainder.push(`${l.file}:${l.at}: ${l.text}`);
    }
  }
  const dead = [...free.values()].flat().filter((r) => scanned.has(r.file)).map((r) => `DEAD ${r.census} ${r.file}: ${r.text}`);
  return { files: files.length, flagged, remainder, dead };
}

// The launch census rule: a flagged launch line reaches entry::child when its function applies
// the start's child state (an entry::child call) or calls a function that reaches it; a builder
// (a function returning the command it makes) reaches it when it has callers and every one of
// them does. A call resolves as rustc resolves the name: a bare name to its own file's function
// or to the item a use line imports, a path through crate, super, self, a crate's name, or an
// imported module to that module's file; a method of another value (a command's own spawn) and a
// function of std are no call of ours. The result is each launch line that reaches no child
// state.
const CRATES: Record<string, string> = { ctx: 'ctx', engine: 'ctx_engine', storage: 'ctx_storage' };

// the module path of a source: its crate's name, then its folders and its file's stem (lib.rs,
// main.rs, and mod.rs naming their folder)
function modPath(root: string, file: string): string[] {
  // a Windows host hands the relative path with backslashes; the module path is the same
  const [crate, , ...rest] = relative(join(root, 'base/crates'), file).split(/[\\/]/);
  const segs = rest.map((s) => s.replace(/\.rs$/, ''));
  if (['lib', 'main', 'mod'].includes(segs[segs.length - 1] ?? '')) segs.pop();
  return [CRATES[crate ?? ''] ?? crate ?? '', ...segs];
}

// the names a source's use lines bring in scope, each with the absolute path it names
function imports(lines: readonly string[], self: string[]): Map<string, string[]> {
  const out = new Map<string, string[]>();
  const abs = (p: string[]): string[] => (p[0] === 'crate' ? [self[0]!, ...p.slice(1)] : p[0] === 'super' ? [...self.slice(0, -1), ...p.slice(1)] : p[0] === 'self' ? [...self, ...p.slice(1)] : p);
  for (const t of lines) {
    const m = /^(?:pub(?:\([^)]*\))?\s+)?use\s+([\w:]+?)(?:::\{([^}]*)\})?\s*;/.exec(t);
    if (!m) continue;
    const base = abs(m[1]!.split('::'));
    if (m[2] === undefined) out.set(base[base.length - 1]!, base);
    else for (const n of m[2].split(',').map((x) => x.trim()).filter(Boolean)) out.set(n.split(/\s+as\s+/).pop()!, [...base, n.split(/\s+as\s+/)[0]!]);
  }
  return out;
}

export function childReach(root: string, launches: readonly RustLine[], files: readonly string[] = rustFiles(root)): string[] {
  const key = (path: string[], name: string): string => `${path.join('::')}::${name}`;
  const body = new Map<string, string[]>();
  const fileKey = new Map<string, string[]>();
  const uses = new Map<string, Map<string, string[]>>();
  for (const f of files) {
    const path = modPath(root, f);
    const lines = codeLines(root, f);
    fileKey.set(sourceKey(root, f), path);
    uses.set(path.join('::'), imports(readFileSync(f, 'utf8').split('\n').map((l) => l.trim()), path));
    for (const l of lines) if (l.fn) body.set(key(path, l.fn), [...(body.get(key(path, l.fn)) ?? []), l.text]);
  }
  const resolve = (at: string[], segs: string[], g: string): string => {
    const used = uses.get(at.join('::')) ?? new Map<string, string[]>();
    if (segs.length === 0) return used.has(g) ? key(used.get(g)!.slice(0, -1), g) : key(at, g);
    const [head, ...rest] = segs;
    const base = head === 'crate' ? [at[0]!] : head === 'super' ? at.slice(0, -1) : head === 'self' ? at : Object.values(CRATES).includes(head!) ? [head!] : used.get(head!) ?? [...at, head!];
    return key([...base, ...rest], g);
  };
  const calls = (k: string): string[] => {
    const at = k.split('::').slice(0, -1);
    const found = new Set<string>();
    for (const t of body.get(k) ?? []) {
      for (const m of t.replace(/\bfn\s+\w+/, 'fn').matchAll(/(?:(?<![\w.:])|(?<=\bself\.))((?:[a-z_]+::)*)([a-z_]\w*)\s*\(/g)) {
        const segs = (m[1] ?? '').split('::').filter(Boolean);
        if (['std', 'core', 'alloc'].includes(segs[0] ?? '')) continue;
        const target = resolve(at, segs, m[2]!);
        if (target !== k && body.has(target)) found.add(target);
      }
    }
    return [...found];
  };
  const graph = new Map([...body.keys()].map((k) => [k, calls(k)]));
  const reach = new Set([...body.keys()].filter((k) => (body.get(k) ?? []).some((t) => /\bentry::child\s*\(/.test(t))));
  for (let grew = true; grew; ) {
    grew = false;
    for (const [k, out] of graph) if (!reach.has(k) && out.some((g) => reach.has(g))) grew = reach.add(k).size > 0;
  }
  const callers = (k: string): string[] => [...graph].filter(([, out]) => out.includes(k)).map(([h]) => h);
  // a builder hands its command to a caller to start, and a starter starts one its caller built, so
  // either leans on its callers; a function that builds and starts its own command has no caller to lean on
  const has = (k: string, re: RegExp): boolean => (body.get(k) ?? []).some((t) => re.test(t));
  const own = (k: string): boolean => has(k, /\bCommand::new\s*\(/) && has(k, /\.(spawn|status|output)\s*\(/);
  const safe = new Set(reach);
  for (let grew = true; grew; ) {
    grew = false;
    for (const k of body.keys()) {
      if (safe.has(k)) continue;
      const cs = callers(k);
      if (!own(k) && cs.length > 0 && cs.every((h) => safe.has(h))) grew = safe.add(k).size > 0;
    }
  }
  return launches.filter((l) => !safe.has(key(fileKey.get(l.file) ?? [], l.fn))).map((l) => `${l.file}:${l.at}: ${l.fn}: ${l.text}`);
}
