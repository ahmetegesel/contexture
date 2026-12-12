import { readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The purity census's reader (core-purity.test.ts holds its cases): the pure core decides and
// answers with the data it is handed, so its sources read no environment, clock, process id,
// folder, binary path, file, or standard input, write no stream or file, exit nowhere, start no
// program, set no signal, hold no state in a static, and name none of the loop's or the command
// line's crates. Its tests start no program and read or write no file, and the golden table's
// fixture bytes are embedded at compile time. The manifests hold the direction. A comment, a
// string, a char literal, and a #[cfg(test)] module carry no site.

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
// them; a bare name after a use import is the same site as its path
export const RULES: readonly [Kind, RegExp][] = [
  ['env', /\b(?:std::)?env::(?:var|var_os|vars|vars_os|set_var|remove_var)\s*\(|\b(?:var|var_os|vars|vars_os)\s*\(/],
  ['clock', /\b(?:SystemTime|Instant)::now\s*\(/],
  ['pid', /\bprocess::id\s*\(/],
  ['folder', /\b(?:env::)?(?:current_dir|set_current_dir)\s*\(/],
  ['exe', /\bcurrent_exe\s*\(/],
  ['stdin', /\b(?:io::)?stdin\s*\(/],
  ['stream', /\b(?:print|println|eprint|eprintln)!\s*\(|\b(?:io::)?(?:stdout|stderr)\s*\(/],
  ['file', /(?<![\w.:])(?:std::)?fs::|\bFile::(?:open|create|create_new|options)\b|\bOpenOptions::new\s*\(/],
  ['exit', /\bprocess::(?:exit|abort)\s*\(/],
  ['spawn', /\bCommand::new\s*\(|\.(?:spawn|exec|output)\s*\(\s*\)|\bCommand(?:Ext)?::(?:spawn|output|status|exec)\s*\(/],
  ['signal', /\b(?:signal|sigaction|sigprocmask|pthread_sigmask|sigemptyset|sigfillset|sigaddset|kill|raise)\s*\(/],
  ['static', /^(?:pub(?:\([^)]*\))?\s+)?static\s+mut\b|^(?:pub(?:\([^)]*\))?\s+)?static\s+\w+\s*:[^=]*\b(?:Mutex|RwLock|Atomic\w*|Once|OnceLock|LazyLock|Cell|RefCell|UnsafeCell)\b|\bthread_local!\s*\(/],
  ['foreign', /\bctx_(?!core\b)(?:loop|engine|storage|record)\b|\bctx::|\bextern\s+crate\b/],
];

// the tests folder carries the two edges a test may not make: a program started, a file read or
// written; a test that reads its data hands it in as bytes, never through the file system
export const TEST_KINDS: readonly Kind[] = ['spawn', 'file'];

// z: every string, byte string, raw string, and char literal blanked at its own length, so no
// pattern reads text inside one and a trailing comment still cuts where it did
function z(line: string): string {
  return line
    .replace(/b?r#*".*?"#*/g, (m) => ' '.repeat(m.length))
    .replace(/b?"(?:[^"\\]|\\.)*"/g, (m) => ' '.repeat(m.length))
    .replace(/'(?:\\.|[^'\\])'/g, '  ');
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
    for (const l of codeLines(root, file)) {
      const code = z(l.text).replace(/\/\/.*$/, '');
      for (const [kind, rule] of rules) {
        if (!rule.test(code)) continue;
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
