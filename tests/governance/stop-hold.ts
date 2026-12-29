import { readFileSync, statSync, existsSync } from 'node:fs';
import { join, relative } from 'node:path';
import { walk } from './walk';

// The stop-hold census (task end-the-test-stops-hold-on-the-clock): both internal test stops
// end by the wall clock at one hold constant instead of a count of sleeps. It reads the product
// crates' Rust sources outside their #[cfg(test)] modules through node fs only, never starting a
// product process: one TEST_STOP_HOLD definition at the storage crate root as 120 s, both stop
// sites (the engine package test_stop and the storage Stop::hit HoldAction arm) calling
// hold_by_clock with the hold handed to them, no count loop over 12_000 and no other 10 ms sleep
// site but the named bounded child-wait poll, the shell selector parsed by Stop::from_edge at
// its four existing edges, and no environment variable, CLI flag or configuration key naming or
// changing the hold besides the two existing stop selectors. Comments and strings are blanked
// where only code matters, so a commented-out loop or a string naming the hold is no site. Each
// crate's src carries its own file-count floor so a missing or empty root reads red.

export const STORAGE_LIB = 'base/crates/storage/src/lib.rs';
export const STORAGE_SYS = 'base/crates/storage/src/sys.rs';
export const STOP_FILE = 'base/crates/storage/src/stop.rs';
export const PACKAGE_MOD = 'base/crates/engine/src/package/mod.rs';
export const POSIX_BATCH = 'base/crates/storage/src/posix/batch.rs';
export const POSIX_MOD = 'base/crates/storage/src/posix/mod.rs';
export const RESOLVER_MOD = 'base/crates/storage/src/resolver/mod.rs';
export const ENGINE_INPUTS = 'base/crates/engine/src/inputs.rs';
export const RECORD_LIB = 'base/crates/record/src/lib.rs';
export const EDGES = [POSIX_MOD, RESOLVER_MOD, ENGINE_INPUTS, RECORD_LIB] as const;
export const CHILDREN_CHILD_WAIT = 'base/crates/engine/src/children.rs';
export const SOURCE_ROOT = 'base/crates';

export const CRATES: readonly { crate: string; floor: number }[] = [
  { crate: 'ctx', floor: 1 },
  { crate: 'ctx-core', floor: 44 },
  { crate: 'ctx-loop', floor: 15 },
  { crate: 'engine', floor: 104 },
  { crate: 'record', floor: 12 },
  { crate: 'storage', floor: 33 },
] as const;

export const FLOOR = CRATES.reduce((sum, entry) => sum + entry.floor, 0);

export const HOLD = 'TEST_STOP_HOLD';
export const DEF_TEXT = 'pub const TEST_STOP_HOLD: Duration = Duration::from_secs(120);';
export const SELECTORS = ['CTX_PACKAGE_TEST_STOP', 'CTX_BATCH_TEST_STOP'] as const;

// the two existing stop selectors are the only literals naming a stop or a hold in an env, flag
// or configuration context; the package selector stands once in its home file, the batch
// selector once at each of its four shell edges, each read parsed by Stop::from_edge into the
// call's stop value
export const SELECTOR_ALLOW: readonly { file: string; literal: string; occurrence: number; reason: string }[] = [
  {
    file: PACKAGE_MOD,
    literal: 'CTX_PACKAGE_TEST_STOP',
    occurrence: 1,
    reason: 'the package install and uninstall test stop selector, naming the stage or plan point and no hold value',
  },
  {
    file: POSIX_MOD,
    literal: 'CTX_BATCH_TEST_STOP',
    occurrence: 1,
    reason: 'the posix batch action test stop selector at the shell edge, parsed by Stop::from_edge into the call stop value, naming the action point and no hold value',
  },
  {
    file: RESOLVER_MOD,
    literal: 'CTX_BATCH_TEST_STOP',
    occurrence: 1,
    reason: 'the resolver shell edge test stop selector, parsed by Stop::from_edge into the front call stop value, naming the action point and no hold value',
  },
  {
    file: ENGINE_INPUTS,
    literal: 'CTX_BATCH_TEST_STOP',
    occurrence: 1,
    reason: 'the engine app edge test stop selector, parsed by Stop::from_edge into the opened call stop value, naming the action point and no hold value',
  },
  {
    file: RECORD_LIB,
    literal: 'CTX_BATCH_TEST_STOP',
    occurrence: 1,
    reason: 'the record data entry app edge test stop selector, parsed by Stop::from_edge into the opened call stop value, naming the action point and no hold value',
  },
];

// the one 10 ms sleep site outside the hold helper: the bounded child wait polls try_wait on a
// 10 ms slice against an optional deadline long before the test stops
export const SLEEP_ALLOW: readonly { file: string; text: string; occurrence: number; reason: string }[] = [
  {
    file: CHILDREN_CHILD_WAIT,
    text: 'std::thread::sleep(Duration::from_millis(10));',
    occurrence: 1,
    reason: 'the bounded child-wait poll of children::bounded, an optional deadline wait unrelated to the test stops',
  },
];

export type RootCount = { root: string; files: number; floor: number };

type Line = { file: string; at: number; text: string; code: string; plain: string };

type Masked = { raw: string[]; code: string[]; plain: string[]; joined: string };

type Loaded = { files: string[]; roots: RootCount[]; short: string[]; byFile: Map<string, Masked>; lines: Line[] };

export type LineHit = { kind: string; file: string; at: number; text: string };

export type DefScan = { scanned: string[]; defs: LineHit[]; issues: string[] };

export type LiteralScan = { scanned: string[]; hits: LineHit[] };

export type LoopScan = {
  scanned: string[];
  hits: LineHit[];
  remainder: string[];
  deadAllow: string[];
};

export type SwitchHit = { kind: 'env' | 'flag' | 'config'; file: string; at: number; text: string; literal: string };

export type SwitchScan = { scanned: string[]; hits: SwitchHit[]; remainder: string[]; deadAllow: string[] };

export type HoldCall = { file: string; at: number; arg: string | null; allowed: boolean };

export type SiteInfo = { fn: 'test_stop' | 'stop_hit'; file: string; at: number; arg: string | null; ok: boolean };

export type SiteScan = {
  scanned: string[];
  sites: SiteInfo[];
  calls: HoldCall[];
  defs: LineHit[];
  issues: string[];
};

export type Scan = {
  files: string[];
  scanned: string[];
  roots: RootCount[];
  short: string[];
  floor: number;
  defs: DefScan;
  literals: LiteralScan;
  loops: LoopScan;
  sites: SiteScan;
  switches: SwitchScan;
  remainder: string[];
  ok: boolean;
};

export function sourceFiles(root: string): { files: string[]; roots: RootCount[] } {
  const files: string[] = [];
  const roots: RootCount[] = [];
  for (const entry of CRATES) {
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

// a raw string's opening at i (r"..." or br#"..."#): its hash count and the width it spends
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

// one source's code outside its cfg(test) modules: code keeps the strings and blanks the
// comments, plain blanks both strings and comments, and both blank a #[cfg(test)] mod block by
// its braces; line indexes are kept so a hit reports its source line
function maskedLines(file: string): { raw: string[]; code: string[]; plain: string[] } {
  const raw = readFileSync(file, 'utf8').split('\n');
  const code: string[] = [];
  const plain: string[] = [];
  let block = 0;
  let string = false;
  let escape = false;
  let rawHashes: number | null = null;
  for (const line of raw) {
    const c = Array.from({ length: line.length }, () => ' ');
    const p = Array.from({ length: line.length }, () => ' ');
    for (let i = 0; i < line.length; i += 1) {
      const ch = line[i]!;
      const d = line[i + 1];
      if (block > 0) {
        if (ch === '/' && d === '*') {
          block += 1;
          i += 1;
        } else if (ch === '*' && d === '/') {
          block -= 1;
          i += 1;
        }
        continue;
      }
      if (rawHashes !== null) {
        c[i] = ch;
        if (ch === '"') {
          let closes = true;
          for (let k = 0; k < rawHashes; k += 1) {
            if (line[i + 1 + k] !== '#') {
              closes = false;
              break;
            }
          }
          if (closes) {
            for (let k = 1; k <= rawHashes; k += 1) c[i + k] = '#';
            i += rawHashes;
            rawHashes = null;
          }
        }
        continue;
      }
      if (string) {
        c[i] = ch;
        if (escape) escape = false;
        else if (ch === '\\') escape = true;
        else if (ch === '"') string = false;
        continue;
      }
      if (ch === '/' && d === '/') break;
      if (ch === '/' && d === '*') {
        block = 1;
        i += 1;
        continue;
      }
      const r = rawAt(line, i);
      if (r !== null) {
        for (let k = 0; k < r.width; k += 1) {
          c[i + k] = line[i + k]!;
          p[i + k] = ' ';
        }
        rawHashes = r.hashes;
        i += r.width - 1;
        continue;
      }
      if (ch === '"') {
        c[i] = ch;
        string = true;
        continue;
      }
      if (ch === "'") {
        const isChar =
          line[i + 2] === "'" ||
          (line[i + 1] === '\\' && (line[i + 3] === "'" || (line[i + 2] === 'u' && line[i + 7] === "'")));
        if (isChar) {
          const end = line[i + 1] === '\\' ? (line[i + 2] === 'u' ? i + 7 : i + 3) : i + 2;
          for (let k = i; k <= end; k += 1) {
            c[k] = line[k]!;
            p[k] = ' ';
          }
          i = end;
          continue;
        }
      }
      c[i] = ch;
      p[i] = ch;
    }
    if (string) escape = false;
    code.push(c.join(''));
    plain.push(p.join(''));
  }
  // blank each #[cfg(test)] mod block through its closing brace
  for (let i = 0; i < raw.length; i += 1) {
    const t = raw[i]!.trim();
    if (!t.startsWith('#[cfg(test)]')) continue;
    let modLine = /(?:^|\s)mod\s+\w+/.test(t) ? i : -1;
    if (modLine < 0) {
      let j = i + 1;
      while (j < raw.length && raw[j]!.trim() === '') j += 1;
      if (/^(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+/.test(raw[j]?.trim() ?? '')) modLine = j;
    }
    if (modLine < 0) continue;
    let depth = 0;
    let started = false;
    let end = modLine;
    for (let k = modLine; k < raw.length; k += 1) {
      for (const ch of plain[k]!) {
        if (ch === '{') {
          depth += 1;
          started = true;
        } else if (ch === '}') {
          depth -= 1;
        }
      }
      if (started && depth <= 0) {
        end = k;
        break;
      }
    }
    for (let k = i; k <= end; k += 1) {
      code[k] = '';
      plain[k] = '';
    }
    i = end;
  }
  return { raw, code, plain };
}

// one read of every product source for one census pass
function load(root: string): Loaded {
  const { files, roots } = sourceFiles(root);
  const short = roots.filter((r) => r.files < r.floor).map((r) => r.root);
  const byFile = new Map<string, Masked>();
  const lines: Line[] = [];
  for (const rel of files) {
    const m = maskedLines(join(root, rel));
    const text: Masked = { ...m, joined: m.code.join('\n') };
    byFile.set(rel, text);
    for (let i = 0; i < m.raw.length; i += 1) {
      if (m.code[i]!.trim() === '' && m.plain[i]!.trim() === '') continue;
      lines.push({ file: rel, at: i + 1, text: m.raw[i]!.trim(), code: m.code[i]!, plain: m.plain[i]! });
    }
  }
  return { files, roots, short, byFile, lines };
}

function lineAt(joined: string, index: number): number {
  let n = 1;
  for (let i = 0; i < index; i += 1) if (joined[i] === '\n') n += 1;
  return n;
}

// the end of the brace block opening at open, double-quoted strings skipped
function braceEnd(joined: string, open: number): number {
  let depth = 0;
  let i = open;
  while (i < joined.length) {
    const ch = joined[i]!;
    if (ch === '"') {
      i += 1;
      let esc = false;
      while (i < joined.length) {
        const c = joined[i]!;
        if (esc) esc = false;
        else if (c === '\\') esc = true;
        else if (c === '"') break;
        i += 1;
      }
      i += 1;
      continue;
    }
    if (ch === '{') depth += 1;
    else if (ch === '}') {
      depth -= 1;
      if (depth === 0) return i;
    }
    i += 1;
  }
  return -1;
}

// the top-level arguments of the call whose opening parenthesis is at open; strings are skipped
function callArgs(joined: string, open: number): string[] | null {
  let depth = 1;
  let cur = '';
  const args: string[] = [];
  let i = open + 1;
  while (i < joined.length) {
    const ch = joined[i]!;
    if (ch === '"') {
      let j = i + 1;
      let esc = false;
      while (j < joined.length) {
        const c = joined[j]!;
        if (esc) esc = false;
        else if (c === '\\') esc = true;
        else if (c === '"') break;
        j += 1;
      }
      cur += joined.slice(i, j + 1);
      i = j + 1;
      continue;
    }
    if (ch === '(' || ch === '[' || ch === '{') depth += 1;
    else if (ch === ')' || ch === ']' || ch === '}') {
      depth -= 1;
      if (depth === 0) {
        if (cur.trim() !== '' || args.length > 0) args.push(cur.trim());
        return args;
      }
    } else if (ch === ',' && depth === 1) {
      args.push(cur.trim());
      cur = '';
      i += 1;
      continue;
    }
    cur += ch;
    i += 1;
  }
  return null;
}

const HOLD_CALL = '(?:[A-Za-z_]\\w*::)*hold_by_clock\\s*\\(';
const HOLD_ARG = /^(?:(?:ctx_storage|crate)::)?TEST_STOP_HOLD$/;
const HIT_HOLD_ARG = /^hold$/;
const FROM_EDGE = /Stop\s*::\s*from_edge\s*\(\s*&\s*env_bytes\s*\(\s*"CTX_BATCH_TEST_STOP"\s*\)\s*\)/;
const ACTION_PARSE_EDGE = /strip_prefix\s*\(\s*b"action:"\s*\)/;

type RawCall = { file: string; index: number; at: number; arg: string | null };

function holdCallsIn(rel: string, masked: Masked | undefined): RawCall[] {
  if (masked === undefined) return [];
  const { joined } = masked;
  const out: RawCall[] = [];
  const re = new RegExp(HOLD_CALL, 'g');
  for (const m of joined.matchAll(re)) {
    const pre = joined.slice(Math.max(0, m.index - 12), m.index).trimEnd();
    if (/\bfn$/.test(pre)) continue;
    const open = m.index + m[0].length - 1;
    const args = callArgs(joined, open);
    out.push({ file: rel, index: m.index, at: lineAt(joined, m.index), arg: args?.[0] ?? null });
  }
  return out;
}

function definitionFrom(loaded: Loaded): DefScan {
  const defs: LineHit[] = [];
  const issues: string[] = [];
  for (const l of loaded.lines) {
    const t = l.plain.trim();
    if (!/\b(?:pub\s+)?const\s+TEST_STOP_HOLD\b/.test(t)) continue;
    defs.push({ kind: 'definition', file: l.file, at: l.at, text: t });
  }
  if (defs.length === 0) {
    issues.push(`${STORAGE_LIB}:0: definition-missing: no TEST_STOP_HOLD definition`);
  }
  if (defs.length !== 1) {
    for (const d of defs) issues.push(`${d.file}:${d.at}: definition-count: ${d.text}`);
  }
  for (const d of defs) {
    if (d.file !== STORAGE_LIB || d.text !== DEF_TEXT) {
      issues.push(`${d.file}:${d.at}: definition-shape: ${d.text}`);
    }
  }
  return { scanned: loaded.files, defs, issues };
}

function literalsFrom(loaded: Loaded): LiteralScan {
  const hits: LineHit[] = [];
  for (const l of loaded.lines) {
    const t = l.plain.trim();
    if (t === '') continue;
    for (const m of t.matchAll(/\bDuration\s*::\s*from_secs\s*\(\s*([0-9][0-9_]*)\s*\)/g)) {
      const n = Number.parseInt((m[1] ?? '').replaceAll('_', ''), 10);
      if (!Number.isFinite(n) || n < 120) continue;
      const isDef = l.file === STORAGE_LIB && t === DEF_TEXT;
      if (!isDef) hits.push({ kind: 'literal-seconds', file: l.file, at: l.at, text: t });
    }
    for (const m of t.matchAll(/\bDuration\s*::\s*from_millis\s*\(\s*([0-9][0-9_]*)\s*\)/g)) {
      const n = Number.parseInt((m[1] ?? '').replaceAll('_', ''), 10);
      if (!Number.isFinite(n) || n < 120_000) continue;
      hits.push({ kind: 'literal-millis', file: l.file, at: l.at, text: t });
    }
    for (const m of t.matchAll(
      /\b(?:pub\s+)?(?:const|static)\s+([A-Z][A-Z0-9_]*)\s*:\s*(?:std::time::)?(Duration|u64|u32|usize|i64|i32|isize)\b/g,
    )) {
      const name = m[1] ?? '';
      if (name !== HOLD && /(?:STOP|HOLD)/.test(name)) {
        hits.push({ kind: 'second-constant', file: l.file, at: l.at, text: t });
      }
    }
  }
  return { scanned: loaded.files, hits };
}

function loopsFrom(loaded: Loaded): LoopScan {
  const hits: LineHit[] = [];
  for (const l of loaded.lines) {
    const t = l.plain.trim();
    if (t === '') continue;
    if (/\b(?:12_000|12000)\b/.test(t)) {
      hits.push({ kind: 'count-loop', file: l.file, at: l.at, text: t });
    }
    if (/\bsleep\s*\(\s*(?:std::time::)?Duration\s*::\s*from_millis\s*\(\s*10\s*\)\s*\)/.test(t)) {
      hits.push({ kind: 'sleep-10ms', file: l.file, at: l.at, text: t });
    }
  }
  const remainder: string[] = [];
  const left = new Map<string, number>();
  const matched = new Map<string, number>();
  for (const row of SLEEP_ALLOW) left.set(`${row.file}\n${row.text}`, row.occurrence);
  for (const h of hits) {
    if (h.kind === 'count-loop') {
      remainder.push(`${h.file}:${h.at}: count-loop: ${h.text}`);
      continue;
    }
    const key = `${h.file}\n${h.text}`;
    const lim = left.get(key) ?? 0;
    if (lim > 0) {
      left.set(key, lim - 1);
      matched.set(key, (matched.get(key) ?? 0) + 1);
    } else {
      remainder.push(`${h.file}:${h.at}: sleep-10ms: ${h.text}`);
    }
  }
  const deadAllow: string[] = [];
  for (const row of SLEEP_ALLOW) {
    const key = `${row.file}\n${row.text}`;
    const got = matched.get(key) ?? 0;
    if (got < row.occurrence) deadAllow.push(`${row.file}: sleep-10ms allow row matched ${got} of ${row.occurrence}: ${row.text}`);
  }
  return { scanned: loaded.files, hits, remainder, deadAllow };
}

function sitesFrom(loaded: Loaded): SiteScan {
  const files = loaded.files;
  const issues: string[] = [];
  const sites: SiteInfo[] = [];
  const defs: LineHit[] = [];
  const allowedKeys = new Map<string, RegExp>();
  const calls: HoldCall[] = [];

  // hold_by_clock's one definition at the storage sys module
  for (const rel of files) {
    const masked = loaded.byFile.get(rel);
    if (masked === undefined) continue;
    const lines = masked.joined.split('\n');
    for (let i = 0; i < lines.length; i += 1) {
      if (/\bfn\s+hold_by_clock\b/.test(lines[i]!)) {
        defs.push({ kind: 'helper-definition', file: rel, at: i + 1, text: lines[i]!.trim() });
      }
    }
  }
  if (defs.length !== 1) {
    for (const d of defs) issues.push(`${d.file}:${d.at}: helper-definition-count: ${d.text}`);
    if (defs.length === 0) issues.push(`${STORAGE_SYS}:0: helper-definition-missing: no fn hold_by_clock`);
  }
  for (const d of defs) {
    if (d.file !== STORAGE_SYS) issues.push(`${d.file}:${d.at}: helper-definition-home: ${d.text}`);
  }

  // stop 1: the engine package test_stop, the hold inside its matched env branch
  const pkg = loaded.byFile.get(PACKAGE_MOD);
  if (pkg === undefined) {
    issues.push(`${PACKAGE_MOD}:0: test-stop-missing: file absent`);
  } else {
    const { joined } = pkg;
    const fn = /\bfn\s+test_stop\s*\(/.exec(joined);
    if (fn === null) {
      issues.push(`${PACKAGE_MOD}:0: test-stop-missing: no fn test_stop`);
    } else {
      const open = joined.indexOf('{', fn.index + fn[0].length);
      const close = open >= 0 ? braceEnd(joined, open) : -1;
      if (open < 0 || close < 0) {
        issues.push(`${PACKAGE_MOD}:${lineAt(joined, fn.index)}: test-stop-shape: no function body`);
      } else {
        const body = joined.slice(open, close + 1);
        const localCalls = [...body.matchAll(new RegExp(HOLD_CALL, 'g'))];
        const sel = body.indexOf('"CTX_PACKAGE_TEST_STOP"');
        const cmp = sel >= 0 ? /!=\s*point\b/.exec(body.slice(sel)) : null;
        const ret = cmp !== null ? /\breturn\s*;/.exec(body.slice(sel + cmp.index)) : null;
        const call = localCalls.length === 1 ? localCalls[0]! : null;
        const callOpen = call !== null ? call.index! + call[0].length - 1 : -1;
        const arg = call !== null && callOpen >= 0 ? (callArgs(body, callOpen)?.[0] ?? null) : null;
        const argNorm = (arg ?? '').replace(/\s+/g, '');
        let ok = true;
        if (sel < 0) {
          ok = false;
          issues.push(`${PACKAGE_MOD}:${lineAt(joined, fn.index)}: test-stop-selector: no CTX_PACKAGE_TEST_STOP guard`);
        }
        if (cmp === null || ret === null) {
          ok = false;
          issues.push(`${PACKAGE_MOD}:${lineAt(joined, fn.index)}: test-stop-guard: no env-mismatch early return`);
        }
        if (localCalls.length !== 1) {
          ok = false;
          issues.push(
            localCalls.length === 0
              ? `${PACKAGE_MOD}:${lineAt(joined, fn.index)}: test-stop-hold-missing: test_stop calls no hold_by_clock`
              : `${PACKAGE_MOD}:${lineAt(joined, fn.index)}: test-stop-hold-count: ${localCalls.length} hold_by_clock calls`,
          );
        } else if (!HOLD_ARG.test(argNorm)) {
          ok = false;
          issues.push(
            `${PACKAGE_MOD}:${lineAt(joined, open + call!.index)}: test-stop-hold-arg: ${arg ?? 'missing argument'}`,
          );
        }
        if (ok && call !== null && ret !== null) {
          const guardEnd = sel + cmp!.index + ret.index;
          if (call.index! <= guardEnd) {
            ok = false;
            issues.push(`${PACKAGE_MOD}:${lineAt(joined, open + call.index)}: test-stop-branch: hold_by_clock before the guard return`);
          }
        }
        const at = call !== null ? lineAt(joined, open + call.index!) : lineAt(joined, fn.index);
        sites.push({ fn: 'test_stop', file: PACKAGE_MOD, at, arg: argNorm, ok });
        if (call !== null && ok) allowedKeys.set(`${PACKAGE_MOD}\n${open + call.index!}`, HOLD_ARG);
      }
    }
  }

  // stop 2: the storage Stop::hit HoldAction arm, the hold inside its matched batch action
  // condition, with the shell selector parsed by Stop::from_edge in the same file and the four
  // existing edges handing its value in
  const stop_file = loaded.byFile.get(STOP_FILE);
  if (stop_file === undefined) {
    issues.push(`${STOP_FILE}:0: batch-stop-missing: file absent`);
  } else {
    const { joined } = stop_file;
    if (joined.indexOf('"CTX_BATCH_TEST_STOP"') >= 0) {
      issues.push(`${STOP_FILE}:0: batch-stop-selector-home: the selector belongs at the shell edges`);
    }
    if (!/strip_prefix\s*\(\s*b"action:"\s*\)/.test(joined)) {
      issues.push(`${STOP_FILE}:0: stop-from-edge-parse: no action:<n> prefix parse in Stop::from_edge`);
    }
    if (!/\.parse\s*::\s*<\s*usize\s*>\s*\(\s*\)/.test(joined)) {
      issues.push(`${STOP_FILE}:0: stop-from-edge-parse: no usize parse in Stop::from_edge`);
    }
    const hitFn = /\bfn\s+hit\s*\(/.exec(joined);
    if (hitFn === null) {
      issues.push(`${STOP_FILE}:0: stop-hit-missing: no fn hit`);
    } else {
      const hitOpen = joined.indexOf('{', hitFn.index + hitFn[0].length);
      const hitClose = hitOpen >= 0 ? braceEnd(joined, hitOpen) : -1;
      if (hitOpen < 0 || hitClose < 0) {
        issues.push(`${STOP_FILE}:${lineAt(joined, hitFn.index)}: stop-hit-shape: no function body`);
      } else {
        const body = joined.slice(hitOpen, hitClose + 1);
        const localCalls = [...body.matchAll(new RegExp(HOLD_CALL, 'g'))].filter((m) => {
          const pre = body.slice(Math.max(0, m.index! - 12), m.index!).trimEnd();
          return !/\bfn$/.test(pre);
        });
        const arm = /\bStop::HoldAction\b/.exec(body);
        const armArrow = arm !== null ? body.indexOf('=>', arm.index) : -1;
        const armOpen = armArrow >= 0 ? body.indexOf('{', armArrow) : -1;
        const armClose = armOpen >= 0 ? braceEnd(body, armOpen) : -1;
        const armBody = armOpen >= 0 && armClose >= 0 ? body.slice(armOpen, armClose + 1) : '';
        const call = localCalls.length === 1 ? localCalls[0]! : null;
        const callOpen = call !== null ? call.index! + call[0].length - 1 : -1;
        const callAbs = call !== null ? hitOpen + call.index! : -1;
        const arg = call !== null && callOpen >= 0 ? (callArgs(body, callOpen)?.[0] ?? null) : null;
        const argNorm = (arg ?? '').replace(/\s+/g, '');
        let ok = true;
        if (localCalls.length !== 1) {
          ok = false;
          issues.push(
            localCalls.length === 0
              ? `${STOP_FILE}:0: stop-hit-hold-missing: Stop::hit calls no hold_by_clock`
              : `${STOP_FILE}:0: stop-hit-hold-count: ${localCalls.length} hold_by_clock calls in Stop::hit`,
          );
        } else if (!HIT_HOLD_ARG.test(argNorm)) {
          ok = false;
          issues.push(
            `${STOP_FILE}:${lineAt(joined, callAbs)}: stop-hit-hold-arg: ${arg ?? 'missing argument'}`,
          );
        }
        const cond = /if\s+point\s*==\s*StopPoint::BatchAction\(\s*\*action\s*\)\s*\{/.exec(armBody);
        const condOpen = cond !== null ? cond.index + cond[0].length - 1 : -1;
        const condClose = condOpen >= 0 ? braceEnd(armBody, condOpen) : -1;
        if (call === null || armOpen < 0 || armClose < 0 || call.index! < armOpen || call.index! > armClose) {
          ok = false;
          issues.push(`${STOP_FILE}:${lineAt(joined, callAbs >= 0 ? callAbs : hitFn.index)}: stop-hit-branch: hold_by_clock outside the Stop::HoldAction arm`);
        } else if (condOpen < 0 || condClose < 0 || call.index! - armOpen < condOpen || call.index! - armOpen > condClose) {
          ok = false;
          issues.push(`${STOP_FILE}:${lineAt(joined, callAbs)}: stop-hit-branch: hold_by_clock outside the matched batch action condition`);
        }
        const at = call !== null && callAbs >= 0 ? lineAt(joined, callAbs) : 0;
        sites.push({ fn: 'stop_hit', file: STOP_FILE, at, arg: argNorm, ok });
        if (call !== null && ok) allowedKeys.set(`${STOP_FILE}\n${callAbs}`, HIT_HOLD_ARG);
      }
    }
  }
  for (const edgeFile of EDGES) {
    const edge = loaded.byFile.get(edgeFile);
    if (edge === undefined) {
      issues.push(`${edgeFile}:0: batch-stop-edge-missing: file absent`);
      continue;
    }
    if (!FROM_EDGE.test(edge.joined)) {
      issues.push(`${edgeFile}:0: batch-stop-from-edge: no Stop::from_edge over the CTX_BATCH_TEST_STOP read at this edge`);
    }
    if (ACTION_PARSE_EDGE.test(edge.joined)) {
      issues.push(`${edgeFile}:0: batch-stop-parse-home: the action:<n> parse belongs in stop.rs`);
    }
    if (/\btest_stop\b/.test(edge.joined)) {
      issues.push(`${edgeFile}:0: batch-stop-field: the edge still carries the test_stop field`);
    }
  }
  const batch = loaded.byFile.get(POSIX_BATCH);
  if (batch === undefined) {
    issues.push(`${POSIX_BATCH}:0: batch-stop-missing: file absent`);
  } else {
    const { joined } = batch;
    const localCalls = [...joined.matchAll(new RegExp(HOLD_CALL, 'g'))].filter((m) => {
      const pre = joined.slice(Math.max(0, m.index! - 12), m.index!).trimEnd();
      return !/\bfn$/.test(pre);
    });
    if (joined.indexOf('"CTX_BATCH_TEST_STOP"') >= 0) {
      issues.push(`${POSIX_BATCH}:0: batch-stop-selector-home: the selector belongs at the shell edge`);
    }
    if (localCalls.length !== 0) {
      issues.push(`${POSIX_BATCH}:0: batch-stop-hold-home: the hold call belongs in Stop::hit`);
    }
    const guard = /if\s+steps\.get\(\s*i\s*\+\s*1\s*\)\.is_none_or\(\s*\|next\|\s*next\.n\s*!=\s*s\.n\s*\)\s*\{/.exec(joined);
    const guardOpen = guard !== null ? guard.index + guard[0].length - 1 : -1;
    const guardClose = guardOpen >= 0 ? braceEnd(joined, guardOpen) : -1;
    const guardBody = guardOpen >= 0 && guardClose >= 0 ? joined.slice(guardOpen, guardClose + 1) : '';
    const hitRe = /d\.stop\s*\.\s*hit\(\s*StopPoint::BatchAction\(\s*s\.n\s*\)\s*,\s*d\.waits\.test_stop_hold\s*,?\s*\)\s*;/;
    const batchHits = [...joined.matchAll(/StopPoint::BatchAction/g)];
    if (guard === null || !hitRe.test(guardBody)) {
      issues.push(`${POSIX_BATCH}:0: batch-stop-hit: no Stop::hit over StopPoint::BatchAction(s.n) with d.waits.test_stop_hold at the last step boundary`);
    }
    if (batchHits.length !== 1) {
      issues.push(`${POSIX_BATCH}:0: batch-stop-hit-count: found ${batchHits.length} StopPoint::BatchAction hits`);
    }
  }

  // every hold_by_clock call in every product source must be one of those two allowed sites
  for (const rel of files) {
    for (const c of holdCallsIn(rel, loaded.byFile.get(rel))) {
      const argNorm = (c.arg ?? '').replace(/\s+/g, '');
      const expected = allowedKeys.get(`${rel}\n${c.index}`);
      const allowed = expected !== undefined && expected.test(argNorm);
      calls.push({ file: rel, at: c.at, arg: argNorm, allowed });
      if (!allowed) {
        issues.push(`${rel}:${c.at}: hold-call-outside-stop-sites: ${argNorm === '' ? 'missing argument' : argNorm}`);
      }
    }
  }
  if (sites.length !== 2) {
    issues.push(`${SOURCE_ROOT}:0: stop-sites-count: found ${sites.length} of 2 stop sites`);
  }
  return { scanned: files, sites, calls, defs, issues };
}

const ENV_CALL = /\b(?:env_bytes|env::var|env::var_os|std::env::var|std::env::var_os)\s*\(/;
const FLAG_CALL = /\bflags::(?:value|word|flag|short)\s*\(/;
const KEY_SHAPE = /^[a-z][a-z0-9_-]*(?:\.[a-z][a-z0-9_-]*)+$/i;
const BARE_KEY = /^(?:hold|stop|test_stop|test-stop|stop_hold|stop-hold|hold_seconds|hold-seconds|hold_ms|hold-ms)$/i;

function switchesFrom(loaded: Loaded): SwitchScan {
  const hits: SwitchHit[] = [];
  for (const l of loaded.lines) {
    const lits = [...l.code.matchAll(/b?"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!);
    const seen = new Set<string>();
    for (const lit of lits) {
      if (!/stop|hold/i.test(lit)) continue;
      const add = (kind: SwitchHit['kind']): void => {
        const key = `${kind}\n${lit}`;
        if (seen.has(key)) return;
        seen.add(key);
        hits.push({ kind, file: l.file, at: l.at, text: l.text, literal: lit });
      };
      if (ENV_CALL.test(l.code)) add('env');
      if (FLAG_CALL.test(l.code) || lit.startsWith('--')) add('flag');
      if (!FLAG_CALL.test(l.code) && ((lit.includes('.') && KEY_SHAPE.test(lit)) || BARE_KEY.test(lit))) add('config');
    }
  }
  const remainder: string[] = [];
  const left = new Map<string, number>();
  const matched = new Map<string, number>();
  for (const row of SELECTOR_ALLOW) left.set(`${row.file}\n${row.literal}`, row.occurrence);
  for (const h of hits) {
    const key = `${h.file}\n${h.literal}`;
    const lim = left.get(key) ?? 0;
    if (lim > 0) {
      left.set(key, lim - 1);
      matched.set(key, (matched.get(key) ?? 0) + 1);
    } else {
      remainder.push(`${h.file}:${h.at}: ${h.kind}: ${h.literal}`);
    }
  }
  const deadAllow: string[] = [];
  for (const row of SELECTOR_ALLOW) {
    const key = `${row.file}\n${row.literal}`;
    const got = matched.get(key) ?? 0;
    if (got !== row.occurrence) {
      deadAllow.push(`${row.file}: selector allow row matched ${got} of ${row.occurrence}: ${row.literal}`);
    }
  }
  return { scanned: loaded.files, hits, remainder, deadAllow };
}

export function scanDefinition(root: string): DefScan {
  return definitionFrom(load(root));
}

export function scanLiterals(root: string): LiteralScan {
  return literalsFrom(load(root));
}

export function scanLoops(root: string): LoopScan {
  return loopsFrom(load(root));
}

export function scanSites(root: string): SiteScan {
  return sitesFrom(load(root));
}

export function scanSwitches(root: string): SwitchScan {
  return switchesFrom(load(root));
}

export function scan(root: string): Scan {
  const loaded = load(root);
  const defs = definitionFrom(loaded);
  const literals = literalsFrom(loaded);
  const loops = loopsFrom(loaded);
  const sites = sitesFrom(loaded);
  const switches = switchesFrom(loaded);
  const remainder: string[] = [
    ...defs.issues,
    ...literals.hits.map((h) => `${h.file}:${h.at}: ${h.kind}: ${h.text}`),
    ...loops.remainder,
    ...loops.deadAllow,
    ...sites.issues,
    ...switches.remainder,
    ...switches.deadAllow,
    ...loaded.short.map((s) => `${s}:0: root-short: fewer files than the floor`),
  ];
  const ok =
    loaded.files.length >= FLOOR &&
    loaded.short.length === 0 &&
    remainder.length === 0 &&
    defs.defs.length === 1 &&
    sites.sites.length === 2 &&
    sites.sites.every((s) => s.ok) &&
    sites.defs.length === 1 &&
    sites.calls.length === 2 &&
    sites.calls.every((c) => c.allowed);
  return {
    files: loaded.files,
    scanned: [...loaded.files],
    roots: loaded.roots,
    short: loaded.short,
    floor: FLOOR,
    defs,
    literals,
    loops,
    sites,
    switches,
    remainder,
    ok,
  };
}
