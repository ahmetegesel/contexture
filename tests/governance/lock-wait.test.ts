import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { rustFiles, sourceKey } from './rust-lines';

// The lock and turn wait census (task hand-in-every-wait-and-keep-one-full-wait): every bound of
// the product's lock and turn waits is the one constant ctx_storage::LOCK_WAIT in the storage
// crate root, handed in at every caller as the constant or a named wait parameter, with no
// second constant or literal bound and no environment variable, CLI flag or configuration key
// that changes it. The scan reads the product crates' sources outside their #[cfg(test)]
// modules; comments and strings are blanked where only code matters, so a comment or a message
// naming the 60 s line is no definition, and a sandbox plant proves each rule read red.

const STORAGE_LIB = 'base/crates/storage/src/lib.rs';
const TURN = 'base/crates/ctx-loop/src/turn.rs';
const WIRE = 'base/crates/engine/src/unit_verbs/wire.rs';
const INPUTS = 'base/crates/engine/src/inputs.rs';

type Line = { file: string; at: number; text: string; code: string; plain: string };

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

function productLines(root: string): Line[] {
  const out: Line[] = [];
  for (const file of rustFiles(root)) {
    const { raw, code, plain } = maskedLines(file);
    const key = sourceKey(root, file);
    for (let i = 0; i < raw.length; i += 1) {
      if (code[i]!.trim() === '') continue;
      out.push({ file: key, at: i + 1, text: raw[i]!.trim(), code: code[i]!, plain: plain[i]! });
    }
  }
  return out;
}

// the raw source for call parsing, with comments and cfg(test) modules blanked and line count
// preserved
function maskedText(root: string, file: string): { joined: string; raw: string[] } {
  const { raw, code } = maskedLines(file);
  return { joined: code.join('\n'), raw };
}

function lineAt(joined: string, index: number): number {
  let n = 1;
  for (let i = 0; i < index; i += 1) if (joined[i] === '\n') n += 1;
  return n;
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

type Waiter = { api: string; re: RegExp; arg: number; bare: boolean };

const WAITERS: readonly Waiter[] = [
  { api: 'lockdir::take', re: /\blockdir::take\s*\(/g, arg: 2, bare: false },
  { api: 'lockdir::take_steps_owned', re: /\blockdir::take_steps_owned\s*\(/g, arg: 3, bare: false },
  { api: 'registry::acquire', re: /\bregistry::acquire\s*\(/g, arg: 2, bare: false },
  { api: 'Turn::take_waiting', re: /\bTurn::take_waiting\s*\(/g, arg: 3, bare: false },
  { api: 'LibLock::take_waiting', re: /\bLibLock::take_waiting\s*\(/g, arg: 3, bare: false },
  { api: 'FileTurn::take', re: /\bFileTurn::take\s*\(/g, arg: 3, bare: false },
  { api: 'Turns::take', re: /\bTurns::take\s*\(/g, arg: 3, bare: false },
  { api: 'Loop::new', re: /\bLoop::new\s*\(/g, arg: 3, bare: false },
  { api: 'Loop::door', re: /\bLoop::door\s*\(/g, arg: 2, bare: false },
  { api: 'freeze_drain_inner', re: /\bfreeze_drain_inner\s*\(/g, arg: 0, bare: false },
  { api: 'drain_namespaces', re: /\bdrain_namespaces\s*\(/g, arg: 0, bare: false },
  { api: 'take_namespace_lock', re: /\btake_namespace_lock\s*\(/g, arg: 3, bare: false },
  { api: 'take_namespace_lock_recording', re: /\btake_namespace_lock_recording\s*\(/g, arg: 2, bare: false },
  { api: 'Drv::new', re: /\bDrv::new\s*\(/g, arg: 1, bare: false },
  { api: 'writer::apply', re: /\bwriter::apply\s*\(/g, arg: 3, bare: false },
  { api: 'apply', re: /(?<![\w:.])apply\s*\(/g, arg: 3, bare: true },
  { api: 'writer::write', re: /\bwriter::write\s*\(/g, arg: 3, bare: false },
];

// a wait value the product may hand in: the one constant or a named wait parameter
const ALLOWED_WAIT = /^(?:ctx_storage::LOCK_WAIT|crate::LOCK_WAIT|LOCK_WAIT|self\.wait|disk_wait|wait)$/;

type WaitCall = { api: string; file: string; at: number; arg: string | null; text: string };

function scanWaits(root: string): { scanned: string[]; calls: WaitCall[]; remainder: string[] } {
  const scanned: string[] = [];
  const calls: WaitCall[] = [];
  const remainder: string[] = [];
  for (const file of rustFiles(root)) {
    const key = sourceKey(root, file);
    scanned.push(key);
    const { joined, raw } = maskedText(root, file);
    for (const w of WAITERS) {
      if (w.bare && !key.startsWith('base/crates/engine/src/')) continue;
      w.re.lastIndex = 0;
      const m = w.re.exec(joined);
      if (m === null) continue;
      const matches: RegExpExecArray[] = [m];
      let next = w.re.exec(joined);
      while (next !== null) {
        matches.push(next);
        next = w.re.exec(joined);
      }
      for (const hit of matches) {
        const before = joined.slice(Math.max(0, hit.index - 12), hit.index).trimEnd();
        if (/\bfn$/.test(before)) continue;
        const open = joined.indexOf('(', hit.index);
        if (open < 0) continue;
        const args = callArgs(joined, open);
        const at = lineAt(joined, hit.index);
        const arg = args?.[w.arg] ?? null;
        const value = (arg ?? '').replace(/\s+/g, '');
        const ok = arg !== null && ALLOWED_WAIT.test(value);
        const call: WaitCall = { api: w.api, file: key, at, arg, text: raw[at - 1]?.trim() ?? '' };
        calls.push(call);
        if (!ok) {
          remainder.push(`${key}:${at}: ${w.api}: ${arg === null ? 'missing wait argument' : arg}`);
        }
      }
    }
  }
  scanned.sort();
  calls.sort((a, b) => a.file.localeCompare(b.file) || a.at - b.at || a.api.localeCompare(b.api));
  return { scanned, calls, remainder };
}

type BoundHit = { kind: string; file: string; at: number; text: string };

const DEF = /^(?:pub\s+)?const\s+LOCK_WAIT\s*:\s*Duration\s*=\s*Duration::from_secs\(60\)\s*;$/;

function scanBounds(root: string): { scanned: string[]; defs: Line[]; hits: BoundHit[]; remainder: string[] } {
  const lines = productLines(root);
  const scanned = [...new Set(lines.map((l) => l.file))].sort();
  const defs = lines.filter((l) => /\bconst\s+LOCK_WAIT\b/.test(l.plain));
  const hits: BoundHit[] = [];
  if (defs.length !== 1) {
    for (const d of defs) hits.push({ kind: 'definition-count', file: d.file, at: d.at, text: d.text });
    if (defs.length === 0) hits.push({ kind: 'definition-missing', file: STORAGE_LIB, at: 0, text: 'no LOCK_WAIT definition' });
  }
  for (const d of defs) {
    if (d.file !== STORAGE_LIB || !DEF.test(d.plain.trim())) {
      hits.push({ kind: 'definition-shape', file: d.file, at: d.at, text: d.text });
    }
  }
  const ADJACENT = new Set([
    'POLL_MS',
    'GRACE',
    'RELEASE_TRIES',
    'RELEASE_MS',
    'GRACE_POLLS',
    'GRACE_POLL_MS',
    'QUIET_ROUNDS',
    'TEST_STOP_HOLD',
  ]);
  for (const l of lines) {
    const c = l.plain;
    const con = /\b(?:const|static)\s+([A-Z][A-Z0-9_]*)/.exec(c);
    if (con !== null) {
      const name = con[1]!;
      const durationConst = /\b(?:const|static)\s+\w+\s*:\s*(?:std::time::)?Duration\b/.test(c);
      const textConstant = /:\s*[^=]*\b(?:u8|str)\b/.test(c);
      if (
        name !== 'LOCK_WAIT' &&
        !ADJACENT.has(name) &&
        !textConstant &&
        (durationConst || /(?:^|_)WAIT(?:_|$)/.test(name) || /POLLS/.test(name))
      ) {
        hits.push({ kind: 'second-constant', file: l.file, at: l.at, text: l.text });
      }
    }
    if (/from_secs\s*\(\s*60\s*\)/.test(c)) {
      const isDef = l.file === STORAGE_LIB && DEF.test(c.trim());
      const adjacent = l.file === 'base/crates/engine/src/package/authoring/check.rs' && l.text.includes('children::bounded');
      if (!isDef && !adjacent) {
        hits.push({ kind: 'literal-60', file: l.file, at: l.at, text: l.text });
      }
    }
  }
  return { scanned, defs, hits, remainder: hits.map((h) => `${h.file}:${h.at}: ${h.kind}: ${h.text}`) };
}

type SwitchHit = { kind: 'env' | 'flag' | 'config'; file: string; at: number; text: string; literal: string };

const ENV_CALL = /\b(?:env_bytes|env::var|env::var_os|std::env::var|std::env::var_os)\s*\(/;
const FLAG_CALL = /\bflags::(?:value|word|flag|short)\s*\(/;
const CONF_CALL = /\b(?:conf|config)::|\bget_file\s*\(/;
const KEY_SHAPE = /^[a-z][a-z0-9_-]*(?:\.[a-z][a-z0-9_-]*)+$/i;
const BARE_WAIT_KEY = /^(?:wait|lock_wait|lock-wait|lock\.wait|wait-seconds)$/i;

function scanSwitches(root: string): { scanned: string[]; hits: SwitchHit[]; remainder: string[] } {
  const lines = productLines(root);
  const scanned = [...new Set(lines.map((l) => l.file))].sort();
  const hits: SwitchHit[] = [];
  for (const l of lines) {
    const lits = [...l.code.matchAll(/b?"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!);
    const seen = new Set<string>();
    for (const lit of lits) {
      const names = /wait|lock/i.test(lit);
      const add = (kind: SwitchHit['kind']): void => {
        if (seen.has(kind)) return;
        seen.add(kind);
        hits.push({ kind, file: l.file, at: l.at, text: l.text, literal: lit });
      };
      if (names && ENV_CALL.test(l.code)) add('env');
      if (names && (FLAG_CALL.test(l.code) || lit.startsWith('--'))) add('flag');
      if (
        names &&
        !FLAG_CALL.test(l.code) &&
        CONF_CALL.test(l.code) &&
        ((lit.includes('.') && KEY_SHAPE.test(lit)) || BARE_WAIT_KEY.test(lit))
      ) {
        add('config');
      }
    }
  }
  return { scanned, hits, remainder: hits.map((h) => `${h.file}:${h.at}: ${h.kind}: ${h.literal}`) };
}

function planted(files: readonly string[], plants: Record<string, readonly string[]>): string {
  const root = sandbox('lock-wait-plant');
  for (const rel of files) {
    const dst = join(root, rel);
    mkdirSync(dirname(dst), { recursive: true });
    const pre = plants[rel]?.length ? `${plants[rel]!.join('\n')}\n` : '';
    writeFileSync(dst, pre + readFileSync(join(ROOT, rel), 'utf8'));
  }
  return root;
}

const withLib = [STORAGE_LIB] as const;

describe('the lock wait census: one constant, every caller handed it, no second bound', () => {
  it('reads one LOCK_WAIT definition at the storage crate root and no second constant or 60 s literal', () => {
    const r = scanBounds(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(100);
    expect(r.scanned).toContain(STORAGE_LIB);
    expect(r.defs).toHaveLength(1);
    expect(r.defs[0]!.file).toBe(STORAGE_LIB);
    expect(r.defs[0]!.text).toBe('pub const LOCK_WAIT: Duration = Duration::from_secs(60);');
    expect(r.remainder).toEqual([]);
    expect(r.hits).toEqual([]);
  });

  it('every product caller of a lock or turn wait passes the constant or a named wait parameter', () => {
    const r = scanWaits(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(100);
    expect(r.calls.length).toBeGreaterThanOrEqual(50);
    const apis = new Set(r.calls.map((c) => c.api));
    for (const api of [
      'lockdir::take_steps_owned',
      'registry::acquire',
      'Turn::take_waiting',
      'LibLock::take_waiting',
      'FileTurn::take',
      'Turns::take',
      'Loop::new',
      'Loop::door',
      'freeze_drain_inner',
      'drain_namespaces',
      'writer::apply',
      'writer::write',
    ]) {
      expect(apis).toContain(api);
    }
    expect(r.calls.some((c) => c.file === TURN && c.api === 'lockdir::take_steps_owned' && c.arg?.replace(/\s+/g, '') === 'wait')).toBe(true);
    expect(r.calls.some((c) => c.file === TURN && c.api === 'registry::acquire' && c.arg?.replace(/\s+/g, '') === 'wait')).toBe(true);
    expect(r.calls.some((c) => c.file === 'base/crates/engine/src/config/writer.rs' && c.api === 'lockdir::take_steps_owned' && c.arg?.replace(/\s+/g, '') === 'wait')).toBe(true);
    expect(r.calls.some((c) => c.file === 'base/crates/engine/src/config/writer.rs' && c.api === 'registry::acquire' && c.arg?.replace(/\s+/g, '') === 'wait')).toBe(true);
    expect(r.calls.some((c) => c.file === STORAGE_LIB || c.file === 'base/crates/storage/src/posix/mod.rs' || c.file === 'base/crates/storage/src/resolver/mod.rs')).toBe(true);
    expect(r.remainder).toEqual([]);
  });

  it('refuses an environment variable, CLI flag or configuration key for a lock or turn wait', () => {
    const r = scanSwitches(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(100);
    expect(r.remainder).toEqual([]);
    expect(r.hits).toEqual([]);
  });

  it('the walk is the census: an empty tree scans nothing and its definition reads missing', () => {
    const empty = sandbox('lock-wait-empty');
    expect(scanWaits(empty).scanned).toEqual([]);
    const b = scanBounds(empty);
    expect(b.scanned).toEqual([]);
    expect(b.defs).toEqual([]);
    expect(b.remainder.some((r) => r.includes('definition-missing'))).toBe(true);
    expect(scanSwitches(empty).scanned).toEqual([]);
  });

  it('a second wait constant planted in a caller reads red, and its restore stays green', () => {
    const rel = TURN;
    const root = planted([...withLib, rel], { [rel]: ['const WAIT: Duration = Duration::from_secs(60);'] });
    const r = scanBounds(root);
    expect(r.remainder.some((x) => x.startsWith(`${rel}:1: second-constant:`))).toBe(true);
    expect(r.remainder.some((x) => x.startsWith(`${rel}:1: literal-60:`))).toBe(true);
    expect(scanBounds(ROOT).remainder).toEqual([]);
  });

  it('a second LOCK_WAIT definition in another file reads red as a definition-count', () => {
    const rel = TURN;
    const root = planted([...withLib, rel], { [rel]: ['pub const LOCK_WAIT: Duration = Duration::from_secs(60);'] });
    const r = scanBounds(root);
    expect(r.remainder.some((x) => x.startsWith(`${rel}:1: definition-count:`))).toBe(true);
    expect(r.remainder.some((x) => x.startsWith(`${rel}:1: definition-shape:`))).toBe(true);
    expect(scanBounds(ROOT).remainder).toEqual([]);
  });

  it('a caller passing a literal short wait reads red', () => {
    const rel = TURN;
    const root = planted([...withLib, rel], {
      [rel]: ['fn plant() { let _ = Turn::take_waiting(b"r", b"u", 1, Duration::from_millis(150)); }'],
    });
    const r = scanWaits(root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain(`${rel}:1: Turn::take_waiting: Duration::from_millis(150)`);
    expect(scanWaits(ROOT).remainder).toEqual([]);
  });

  it('a caller omitting the wait argument reads red', () => {
    const rel = WIRE;
    const root = planted([...withLib, rel], {
      [rel]: ['fn plant() { let _ = Loop::new(store, who, bin); }'],
    });
    const r = scanWaits(root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain(`${rel}:1: Loop::new: missing wait argument`);
    expect(scanWaits(ROOT).remainder).toEqual([]);
  });

  it.each([
    ['env', 'fn plant_env() { let _ = ctx_storage::sys::env_bytes("CTX_LOCK_WAIT"); }', 'CTX_LOCK_WAIT'],
    ['flag', 'fn plant_flag() { let _ = ctx_storage::flags::value(b"wait"); }', 'wait'],
    ['config', 'fn plant_key() { let _ = ctx_storage::conf::get_file(b"x", b"lock.wait"); }', 'lock.wait'],
  ] as const)('a planted %s switch reads red', (kind, line, literal) => {
    const rel = INPUTS;
    const root = planted([...withLib, rel], { [rel]: [line] });
    const r = scanSwitches(root);
    expect(r.hits).toEqual([
      expect.objectContaining({ kind, file: rel, at: 1, literal }),
    ]);
    expect(scanSwitches(ROOT).hits).toEqual([]);
  });

  it('a WAIT-named text constant reads green while a numeric wait constant reads red', () => {
    const rel = TURN;
    const green = planted([...withLib, rel], {
      [rel]: [
        'pub const ACT_WAIT_ON: &[u8] = b"wait on";',
        'const WAIT_PARTS: [&[u8]; 2] = [b"on", b"for"];',
      ],
    });
    expect(scanBounds(green).remainder).toEqual([]);
    const redRoot = planted([...withLib, rel], {
      [rel]: ['const TURN_WAIT_MS: u64 = 60_000;'],
    });
    expect(scanBounds(redRoot).remainder.some((x) => x.startsWith(`${rel}:1: second-constant:`))).toBe(true);
  });

  it('a wait word in an ordinary string adds no config switch, while a config lookup does', () => {
    const rel = TURN;
    const green = planted([...withLib, rel], {
      [rel]: ['fn plant() -> &\'static [u8] { b"wait.on" }', 'fn plant2() { let _ = b"wait"; }'],
    });
    expect(scanSwitches(green).hits).toEqual([]);
    const redRoot = planted([...withLib, rel], {
      [rel]: ['fn plant() { let _ = ctx_storage::conf::get_file(b"x", b"wait.seconds"); }'],
    });
    expect(scanSwitches(redRoot).hits).toEqual([
      expect.objectContaining({ kind: 'config', file: rel, at: 1, literal: 'wait.seconds' }),
    ]);
  });

  it('a comment or a message string naming the bound adds no definition or literal', () => {
    const rel = TURN;
    const root = planted([...withLib, rel], {
      [rel]: [
        '// const WAIT: Duration = Duration::from_secs(60);',
        '/// the bound of 60 seconds is one constant handed in from its caller',
        'fn plant() -> &\'static [u8] { b"the lock is held (60 s timeout)" }',
      ],
    });
    expect(scanBounds(root).remainder).toEqual([]);
    expect(scanSwitches(root).hits).toEqual([]);
  });
});
