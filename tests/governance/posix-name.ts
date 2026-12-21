import { existsSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { sourceKey } from './rust-lines';
import { walk } from './walk';

// The posix-name source census: no function of the pure core, the engine data door, the shared
// loop, the record data door, or the docs module decides an answer by testing for the driver name
// posix or by asking the store for its configuration driver. It reads plain files through node fs
// only, never starting a product process. Code lines are read with Rust comments stripped and
// string literals kept, so the forbidden shapes are the exact string literal posix in its plain,
// byte, raw, and byte raw forms and the store-config-get-driver query argv form. The only allowed
// sites are the six exact lines of core configuration assembly and core diagnose where the driver
// name itself is the subject, matched by exact relative path, trimmed line text, and occurrence;
// the flagged count equals the allow-list so a dead row reads red. Each root is walked by
// directory (or named file) with its own file-count floor so a missing or empty root reads red.

export const CORE_SRC = 'base/crates/ctx-core/src';
export const ENGINE_DATA = 'base/crates/engine/src/data.rs';
export const ENGINE_DATA_DIR = 'base/crates/engine/src/data';
export const LOOP_SRC = 'base/crates/ctx-loop/src';
export const RECORD_DATA_DOOR = 'base/crates/record/src/data_door.rs';
export const DOCS_SRC = 'extensions/docs-discipline/rust/crates/docs/src';
export const DOCS_CORE_SRC = 'extensions/docs-discipline/rust/crates/docs-core/src';

export type ScanRoot = { rel: string; kind: 'dir' | 'file'; floor: number };

// each root carries the count of .rs files it held when this census was written; adding files
// keeps the floor green, and losing a file or walking an empty or missing root fails it
export const ROOTS: readonly ScanRoot[] = [
  { rel: CORE_SRC, kind: 'dir', floor: 44 },
  { rel: ENGINE_DATA, kind: 'file', floor: 1 },
  { rel: ENGINE_DATA_DIR, kind: 'dir', floor: 3 },
  { rel: LOOP_SRC, kind: 'dir', floor: 15 },
  { rel: RECORD_DATA_DOOR, kind: 'file', floor: 1 },
  { rel: DOCS_SRC, kind: 'dir', floor: 13 },
  { rel: DOCS_CORE_SRC, kind: 'dir', floor: 18 },
] as const;

export const FLOOR = ROOTS.reduce((sum, root) => sum + root.floor, 0);

// The explicit boundary of this census: the places where the driver name itself is the subject,
// and the tests, stay outside. Widening the census later must add their exact rows here and to
// the allow-list.
export const BOUNDARY: readonly { area: string; paths: readonly string[]; reason: string }[] = [
  {
    area: 'installer',
    paths: ['base/crates/engine/src/package', 'base/crates/engine/src/init.rs'],
    reason: 'extension install and uninstall handle a driver extension by name, so the driver name is the subject it installs or removes',
  },
  {
    area: 'move',
    paths: ['base/crates/engine/src/migrate.rs', 'base/crates/storage/src/mover.rs'],
    reason: 'the storage move moves a namespace between named drivers, so the driver name is the subject of the move',
  },
  {
    area: 'driver resolver',
    paths: ['base/crates/storage/src/resolver'],
    reason: 'the resolver resolves a driver by its name and gates driver methods, so the driver name is the subject of resolution',
  },
  {
    area: 'card',
    paths: ['base/crates/storage/src/resolver/card.rs'],
    reason: 'the capability card states the driver contract and its version, so the driver name is the subject of the card',
  },
  {
    area: 'tests',
    paths: ['tests', 'base/crates/*/tests'],
    reason: 'tests prove the rules and never decide an answer, and the census scans shipped sources alone',
  },
];

export type Allowed = {
  kind: 'posix-literal';
  file: string;
  at: number;
  occurrence: number;
  text: string;
  reason: string;
};

// The six exact allowed lines: the core configuration assembly's default driver list, its
// filter, its configuration path choice, its legacy default, and its key_driver skip, and the
// core diagnose default driver display. Every row names why the driver name is the subject.
export const ALLOWED: readonly Allowed[] = [
  {
    kind: 'posix-literal',
    file: `${CORE_SRC}/config/assembly.rs`,
    at: 235,
    occurrence: 1,
    text: 'let mut drivers = vec![b"posix".to_vec()];',
    reason: 'the default driver list starts with posix, the driver name itself being the subject',
  },
  {
    kind: 'posix-literal',
    file: `${CORE_SRC}/config/assembly.rs`,
    at: 239,
    occurrence: 1,
    text: '.filter(|d| d.as_slice() != b"posix"),',
    reason: 'the default driver list filter keeps a single posix entry, the driver name itself being the subject',
  },
  {
    kind: 'posix-literal',
    file: `${CORE_SRC}/config/assembly.rs`,
    at: 247,
    occurrence: 1,
    text: 'let p = if drv.as_slice() == b"posix" {',
    reason: 'the configuration path choice selects the built in posix driver path beside an extension driver path',
  },
  {
    kind: 'posix-literal',
    file: `${CORE_SRC}/config/assembly.rs`,
    at: 794,
    occurrence: 1,
    text: 'Ok(driver_from_texts(config, legacy).unwrap_or_else(|| b"posix".to_vec()))',
    reason: 'the legacy configuration default driver when neither configuration nor legacy file names one',
  },
  {
    kind: 'posix-literal',
    file: `${CORE_SRC}/config/assembly.rs`,
    at: 801,
    occurrence: 1,
    text: 'if drv.as_slice() == b"posix" {',
    reason: 'the key_driver settings read skips the built in posix driver, the driver name itself being the subject',
  },
  {
    kind: 'posix-literal',
    file: `${CORE_SRC}/diagnose.rs`,
    at: 26,
    occurrence: 1,
    text: '(b"posix".to_vec(), DriverSource::Default)',
    reason: 'the default driver display in ctx unit diagnose reports the driver name itself',
  },
] as const;

export type HitKind = 'posix-literal' | 'driver-query';

export type Hit = {
  kind: HitKind;
  file: string;
  at: number;
  occurrence: number;
  text: string;
};

export type RootCount = { root: string; files: number; floor: number };

export type Scan = {
  files: string[];
  scanned: string[];
  roots: RootCount[];
  short: string[];
  allowed: number;
  hits: Hit[];
  matched: number;
  dead: string[];
  remainder: string[];
};

type LineLex = { code: string; literals: string[] };

// One raw string's opening at i: its hash count and the characters it spends, or null when the
// text at i is not a raw string prefix; a prefix glued to an identifier is no prefix.
function rawAt(line: string, i: number): { hashes: number; width: number } | null {
  if (i > 0 && /[A-Za-z0-9_]/.test(line[i - 1]!)) return null;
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
  j += 1;
  return { hashes, width: j - i };
}

// Lexes Rust lines across the file: comments (line and nested block) are stripped, string and
// char literals are kept so their contents are read, and each line returns its string literal
// contents in order plus its comment and string blanked code for brace matching. Plain strings
// continued with a trailing backslash spend the newline; raw, byte, and byte raw strings keep
// their contents until their matching closing quote and hashes.
export function lexLines(lines: readonly string[]): LineLex[] {
  const out: LineLex[] = [];
  let block = 0;
  let plain = false;
  let escape = false;
  let raw: number | null = null;
  let lit = '';
  for (const line of lines) {
    const code = Array.from({ length: line.length }, () => ' ');
    const literals: string[] = [];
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
            literals.push(lit);
            lit = '';
            i += raw;
            raw = null;
            continue;
          }
        }
        lit += c;
        continue;
      }
      if (plain) {
        if (escape) {
          lit += c;
          escape = false;
          continue;
        }
        if (c === '\\') {
          escape = true;
          lit += c;
          continue;
        }
        if (c === '"') {
          literals.push(lit);
          lit = '';
          plain = false;
          continue;
        }
        lit += c;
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
        lit = '';
        i += r.width - 1;
        continue;
      }
      const prevIdent = i > 0 && /[A-Za-z0-9_]/.test(line[i - 1]!);
      if (c === '"' || (c === 'b' && d === '"' && !prevIdent)) {
        if (c === 'b') i += 1;
        plain = true;
        lit = '';
        escape = false;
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
    if (plain) escape = false;
    out.push({ code: code.join(''), literals });
  }
  return out;
}

const CFG_LINE = /^\s*#\[cfg\(test\)\]\s*$/;
const CFG_MOD = /^\s*#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/;
const MOD = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/;

export type CodeLine = { file: string; at: number; text: string; literals: string[] };

// One source's code lines: comments stripped and string literals kept, a #[cfg(test)] module
// left out whole (its lines still lexed so no state leaks), blank and comment-only lines skipped.
export function codeLines(root: string, file: string): CodeLine[] {
  const raw = readFileSync(file, 'utf8').split('\n');
  const lexed = lexLines(raw);
  const modEnd = (head: number): number => {
    let depth = 0;
    for (let j = head; j < lexed.length; j += 1) {
      for (const ch of lexed[j]!.code) {
        if (ch === '{') depth += 1;
        else if (ch === '}') depth -= 1;
      }
      if (depth <= 0) return j;
    }
    return lexed.length - 1;
  };
  const out: CodeLine[] = [];
  const key = sourceKey(root, file);
  for (let i = 0; i < raw.length; i += 1) {
    const line = raw[i]!;
    const next = raw[i + 1] ?? '';
    let head = -1;
    if (CFG_LINE.test(line) && (CFG_MOD.test(next) || MOD.test(next))) head = i + 1;
    else if (CFG_MOD.test(line)) head = i;
    if (head >= 0) {
      i = modEnd(head);
      continue;
    }
    const text = line.trim();
    if (text === '') continue;
    const literals = lexed[i]!.literals;
    if (lexed[i]!.code.trim() === '' && literals.length === 0) continue;
    out.push({ file: key, at: i + 1, text, literals });
  }
  return out;
}

// A line carrying the store-config-get-driver query argv: the four literal contents in order,
// or one literal whose whitespace words are exactly those four.
export function isDriverQuery(literals: readonly string[]): boolean {
  for (let i = 0; i + 4 <= literals.length; i += 1) {
    if (
      literals[i] === 'store' &&
      literals[i + 1] === 'config' &&
      literals[i + 2] === 'get' &&
      literals[i + 3] === 'driver'
    ) {
      return true;
    }
  }
  for (const lit of literals) {
    if (lit.trim().split(/\s+/).join(' ') === 'store config get driver') return true;
  }
  return false;
}

export function sourceFiles(root: string): { files: string[]; roots: RootCount[] } {
  const files: string[] = [];
  const roots: RootCount[] = [];
  for (const entry of ROOTS) {
    const path = join(root, entry.rel);
    let count = 0;
    if (entry.kind === 'file') {
      if (existsSync(path) && statSync(path).isFile()) {
        if (path.endsWith('.rs')) {
          files.push(relative(root, path).replaceAll('\\', '/'));
          count = 1;
        }
      }
    } else {
      for (const f of walk(path)) {
        if (!f.endsWith('.rs')) continue;
        files.push(relative(root, f).replaceAll('\\', '/'));
        count += 1;
      }
    }
    roots.push({ root: entry.rel, files: count, floor: entry.floor });
  }
  return { files: files.sort(), roots };
}

// One census over the tree at root: every forbidden site not on the exact allow-list reads in
// remainder; an allow-list row no scanned line takes reads dead; a root below its file floor
// reads in short.
export function scan(root: string): Scan {
  const { files, roots } = sourceFiles(root);
  const short = roots.filter((r) => r.files < r.floor).map((r) => r.root);
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const allowedLeft = ALLOWED.map((site) => ({ ...site, used: false }));
  for (const file of files) {
    scanned.push(file);
    const counts = new Map<string, number>();
    const next = (key: string): number => {
      const value = (counts.get(key) ?? 0) + 1;
      counts.set(key, value);
      return value;
    };
    for (const line of codeLines(root, join(root, file))) {
      for (const lit of line.literals) {
        if (lit === 'posix') {
          const occurrence = next(`posix-literal:${line.text}`);
          hits.push({ kind: 'posix-literal', file, at: line.at, occurrence, text: line.text });
        }
      }
      if (isDriverQuery(line.literals)) {
        const occurrence = next(`driver-query:${line.text}`);
        hits.push({ kind: 'driver-query', file, at: line.at, occurrence, text: line.text });
      }
    }
  }
  const remainder: string[] = [];
  let matched = 0;
  for (const hit of hits) {
    const site = allowedLeft.find(
      (a) =>
        !a.used &&
        a.kind === hit.kind &&
        a.file === hit.file &&
        a.text === hit.text &&
        a.occurrence === hit.occurrence,
    );
    if (site) {
      site.used = true;
      matched += 1;
    } else {
      remainder.push(`${hit.file}:${hit.at}: ${hit.kind} (${hit.occurrence}): ${hit.text}`);
    }
  }
  const scannedSet = new Set(scanned);
  const dead = allowedLeft
    .filter((a) => !a.used && scannedSet.has(a.file))
    .map((a) => `${a.file}:${a.at}: ${a.kind} (${a.occurrence}): ${a.text}`);
  return {
    files,
    scanned,
    roots,
    short,
    allowed: ALLOWED.length,
    hits,
    matched,
    dead,
    remainder,
  };
}
