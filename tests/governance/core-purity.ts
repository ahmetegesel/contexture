import { readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { sourceKey } from './rust-lines';
import { walk } from './walk';

// The purity census's reader (core-purity.test.ts holds its cases): the pure core decides and
// answers with the data it is handed, so its sources read no environment, clock, process id,
// folder, binary path, file, or standard input, write no stream or file, exit nowhere, start no
// program, set no signal, hold no state in a static, and name none of the loop's or the command
// line's crates. Its tests start no program and read or write no file, and the golden table's
// fixture bytes are embedded at compile time. The manifests hold the direction. A comment
// (line or nested block), a string (plain, byte, raw, byte raw), a char literal, and a
// #[cfg(test)] module carry no site.

export const CORE = 'base/crates/ctx-core';
export const SRC = `${CORE}/src`;
export const TESTS = `${CORE}/tests`;
export const CORE_MANIFEST = `${CORE}/Cargo.toml`;
export const FIXTURES = 'tests/fixtures/compliance';
export const GOLDEN = `${TESTS}/golden.rs`;

export type Kind =
  | 'env'
  | 'clock'
  | 'pid'
  | 'folder'
  | 'exe'
  | 'stdin'
  | 'stream'
  | 'file'
  | 'exit'
  | 'spawn'
  | 'signal'
  | 'static'
  | 'foreign';

// the six reads the core may not make for itself, the two writes, and the five edges beside
// them; a bare name after a use import is the same site as its path, and a sensitive std root
// named anywhere (an import, a value, an alias's source) is a site too, since an alias would
// otherwise hide the call it renames
export const RULES: readonly [Kind, RegExp][] = [
  ['env', /\b(?:std::)?env::(?:var|var_os|vars|vars_os|set_var|remove_var|home_dir|temp_dir|args|args_os)\s*\(|\b(?:var|var_os|vars|vars_os|set_var|remove_var|temp_dir)\s*\(|\bstd::env\b/],
  ['clock', /\b(?:SystemTime|Instant)::now\s*\(|\bstd::time\b/],
  ['pid', /\bprocess::id\s*\(|\bstd::process\b/],
  ['folder', /\b(?:env::)?(?:current_dir|set_current_dir)\s*\(|\bpath::absolute\s*\(/],
  ['exe', /\bcurrent_exe\s*\(/],
  ['stdin', /\b(?:io::)?stdin\s*\(|\bstd::io\b/],
  ['stream', /\b(?:print|println|eprint|eprintln|dbg)!\s*\(|\b(?:io::)?(?:stdout|stderr)\s*\(|\bstd::io\b/],
  ['file', /(?<![\w.])(?:std::)?fs::|\bFile::(?:open|create|create_new|options)\b|\bOpenOptions::new\s*\(|\bPath::(?:exists|try_exists|is_file|is_dir|is_symlink|metadata|symlink_metadata|canonicalize|read_dir|read_link)\s*\(|\.(?:exists|try_exists|is_file|is_dir|is_symlink|metadata|symlink_metadata|canonicalize|read_dir|read_link)\s*\(|\bstd::fs\b|\bstd::os\b/],
  ['exit', /\bprocess::(?:exit|abort)\s*\(|\bstd::process\b/],
  ['spawn', /\bCommand::new\s*\(|\.(?:spawn|exec|output)\s*\(\s*\)|\bCommand(?:Ext)?::(?:spawn|output|status|exec)\s*\(|\bstd::process\b|\bstd::os\b/],
  ['signal', /\b(?:signal|sigaction|sigprocmask|pthread_sigmask|sigemptyset|sigfillset|sigaddset|kill|raise|sigwait|sigtimedwait|sigwaitinfo|pthread_kill|sigaltstack|sigpending|sigsuspend|sigismember)\s*\(/],
  ['static', /^(?:pub(?:\([^)]*\))?\s+)?static\s+mut\b|^(?:pub(?:\([^)]*\))?\s+)?static\s+\w+\s*:[^=]*\b(?:Mutex|RwLock|Atomic\w*|Once|OnceLock|LazyLock|Cell|RefCell|UnsafeCell|Condvar|Barrier)\b|\bthread_local!\s*\(/],
  ['foreign', /\bctx_(?!core\b)(?:loop|engine|storage|record)\b|\bctx::|\bextern\s+crate\b/],
];

// the tests folder carries the two edges a test may not make: a program started, a file read or
// written; a test that reads its data hands it in as bytes, never through the file system
export const TEST_KINDS: readonly Kind[] = ['spawn', 'file'];

// a raw string's opening at i: its hash count and the characters it spends (r"..." or br#"..."#)
function rawAt(line: string, i: number): { hashes: number; width: number } | null {
  let j = i;
  if (line[j] === 'b') j += 1;
  if (line[j] !== 'r') return null;
  j += 1;
  let hashes = 0;
  while (line[j] === '#') {
    hashes += 1;
    j += 1;
  }
  if (line[j] !== '"') return null;
  return { hashes, width: j - i + 1 };
}

// the code of every line with each comment, string, and char literal blanked in place: a line's
// tail after //, a block comment even nested and across lines, a plain or byte string, a raw or
// byte raw string, and a char literal; a lifetime is no char literal. The state runs across the
// file, so a multi-line string or block comment blanks its body and a quote inside a comment
// never pairs with one in code to hide a site after it; a string continued with a trailing
// backslash spends the newline, so the next line's first character starts unescaped.
function lex(lines: readonly string[]): string[] {
  const out: string[] = [];
  let block = 0;
  let string = false;
  let escape = false;
  let raw: number | null = null;
  for (const line of lines) {
    const code = Array.from({ length: line.length }, () => ' ');
    for (let i = 0; i < line.length; i += 1) {
      const c = line[i]!;
      const d = line[i + 1];
      if (block > 0) {
        if (c === '/' && d === '*') {
          block += 1;
          i += 1;
        } else if (c === '*' && d === '/') {
          block -= 1;
          i += 1;
        }
        continue;
      }
      if (raw !== null) {
        if (c === '"') {
          let closes = true;
          for (let k = 0; k < raw; k += 1) {
            if (line[i + 1 + k] !== '#') {
              closes = false;
              break;
            }
          }
          if (closes) {
            i += raw;
            raw = null;
          }
        }
        continue;
      }
      if (string) {
        if (escape) escape = false;
        else if (c === '\\') escape = true;
        else if (c === '"') string = false;
        continue;
      }
      if (c === '/' && d === '/') break;
      if (c === '/' && d === '*') {
        block = 1;
        i += 1;
        continue;
      }
      const r = rawAt(line, i);
      if (r !== null) {
        raw = r.hashes;
        i += r.width - 1;
        continue;
      }
      if (c === '"') {
        string = true;
        continue;
      }
      if (c === "'") {
        let j = i + 1;
        if (line[j] === '\\') {
          j += 1;
          const e = line[j];
          if (e === 'u' || e === 'x') while (j < line.length && line[j] !== "'") j += 1;
          else j += 1;
        } else {
          j += 1;
        }
        if (line[j] === "'" && j > i + 1) {
          i = j;
          continue;
        }
      }
      code[i] = c;
    }
    if (string) escape = false;
    out.push(code.join(''));
  }
  return out;
}

const CFG = /^\s*#\[cfg\(test\)\]\s*$/;
const CFG_MOD = /^\s*#\[cfg\(test\)\]\s*mod\s+\w+\s*\{/;
const MOD = /^\s*mod\s+\w+\s*\{/;
const FN = /\bfn\s+(\w+)/;

export type CodeLine = { file: string; at: number; text: string; fn: string; code: string };

// the mod's last line: its braces balanced over the code lines, so a one-line module and a
// module spanning lines both end where the module does
function modEnd(code: readonly string[], head: number): number {
  let depth = 0;
  for (let j = head; j < code.length; j += 1) {
    for (const ch of code[j]!) {
      if (ch === '{') depth += 1;
      else if (ch === '}') depth -= 1;
    }
    if (depth <= 0) return j;
  }
  return code.length - 1;
}

// one source's code lines: a #[cfg(test)] module, attributed on its own line or on the mod line,
// left out whole; its lines still pass the lexer so no state leaks out of it; a blank or
// comment-only line carries no code and is left out
export function coreLines(root: string, file: string): CodeLine[] {
  const lines = readFileSync(file, 'utf8').split('\n');
  const code = lex(lines);
  const out: CodeLine[] = [];
  let fn = '';
  for (let i = 0; i < lines.length; i += 1) {
    let mod: RegExpExecArray | null = null;
    let head = i;
    if (CFG.test(lines[i]!)) {
      const next = lines[i + 1] ?? '';
      mod = CFG_MOD.exec(next) ?? MOD.exec(next);
      head = i + 1;
    } else {
      mod = CFG_MOD.exec(lines[i]!);
      head = i;
    }
    if (mod) {
      i = modEnd(code, head);
      continue;
    }
    const text = lines[i]!.trim();
    const body = code[i]!.trim();
    if (text === '' || body === '') continue;
    fn = FN.exec(text)?.[1] ?? fn;
    out.push({ file: sourceKey(root, file), at: i + 1, text, fn, code: body });
  }
  return out;
}

export type Hit = { kind: Kind; file: string; at: number; text: string };
export type Scan = { scanned: string[]; hits: Hit[]; remainder: string[] };

export function scan(root: string, folder: string, kinds: readonly Kind[] = RULES.map(([k]) => k)): Scan {
  const rules = RULES.filter(([kind]) => kinds.includes(kind));
  const files = walk(join(root, folder)).filter((f) => f.endsWith('.rs'));
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const remainder: string[] = [];
  for (const file of files) {
    scanned.push(sourceKey(root, file));
    for (const l of coreLines(root, file)) {
      for (const [kind, rule] of rules) {
        if (!rule.test(l.code)) continue;
        hits.push({ kind, file: l.file, at: l.at, text: l.text });
        remainder.push(`${l.file}:${l.at}: ${l.text}`);
      }
    }
  }
  return { scanned, hits, remainder };
}

// ---------------------------------------------------------------- the manifests

export type Dep = { table: string; name: string };
export type Manifest = { file: string; name: string; deps: Dep[] };

const DEP_TABLE = /(?:^|\.)(?:dependencies|dev-dependencies|build-dependencies)$/;
const DEP_ITEM = /^(?:dependencies|dev-dependencies|build-dependencies)\.([A-Za-z0-9_.-]+)$/;

export function manifest(root: string, file: string): Manifest {
  const text = readFileSync(join(root, file), 'utf8');
  const deps: Dep[] = [];
  let name = '';
  let table = '';
  for (const raw of text.split('\n')) {
    const line = raw.replace(/(^|\s)#.*$/, '').trim();
    if (line === '') continue;
    const head = /^\[([^\]]+)\]$/.exec(line);
    if (head) {
      table = head[1]!;
      const item = DEP_ITEM.exec(table);
      if (item) deps.push({ table, name: item[1]! });
      continue;
    }
    const entry = /^([A-Za-z0-9_.-]+)\s*=/.exec(line);
    if (!entry) continue;
    if (table === 'package' && entry[1] === 'name') name = line.slice(line.indexOf('"') + 1, line.lastIndexOf('"'));
    if (DEP_TABLE.test(table)) deps.push({ table, name: entry[1]! });
  }
  return { file, name, deps };
}

export function manifests(root: string): Manifest[] {
  return walk(join(root, 'base/crates'))
    .filter((f) => f.endsWith('Cargo.toml'))
    .map((f) => manifest(root, sourceKey(root, f)));
}

// the crates that may stand above the core, naming it: the loop and the two that carry it
export const ABOVE = ['ctx-engine', 'ctx-loop', 'ctx-record', 'ctx-storage'];

// the core's manifest declares no dependency, so no edge leaves the core; every crate that names
// the core is one of the three above it. The loop and the command line are never below it.
export function problems(root: string): string[] {
  const all = manifests(root);
  const core = all.find((m) => m.file === CORE_MANIFEST);
  if (core === undefined) return [`${CORE_MANIFEST} is missing`];
  const out: string[] = [];
  if (core.deps.length > 0) out.push(`the core's manifest declares ${core.deps.map((d) => d.name).join(', ')}`);
  const below = core.deps.filter((d) => ['ctx-loop', 'ctx-engine', 'ctx', 'ctx-record', 'ctx-storage'].includes(d.name)).map((d) => d.name);
  if (below.length > 0) out.push(`the core reaches ${below.join(', ')}`);
  const holders = all.filter((m) => m.deps.some((d) => d.name === 'ctx-core')).map((m) => m.name).sort();
  if (holders.join(',') !== [...ABOVE].sort().join(',')) out.push(`the crates naming the core are ${holders.join(', ') || 'none'}`);
  return out;
}

// ---------------------------------------------------------------- the golden table

// the embedded fixture paths, resolved from the test source, against every file the legacy
// fixture folder holds: an added fixture the table never embeds reads red
export function goldenPaths(root: string): string[] {
  const file = join(root, GOLDEN);
  const source = readFileSync(file, 'utf8');
  return [...source.matchAll(/include_bytes!\(\s*"([^"]+)"\s*\)/g)]
    .map((m) => relative(join(root, FIXTURES), resolve(dirname(file), m[1]!)).replaceAll('\\', '/'))
    .sort();
}

export function fixturePaths(root: string): string[] {
  return [...walk(join(root, FIXTURES, 'golden/legacy-u')), ...walk(join(root, FIXTURES, 'units/legacy-u'))]
    .map((f) => relative(join(root, FIXTURES), f).replaceAll('\\', '/'))
    .sort();
}
