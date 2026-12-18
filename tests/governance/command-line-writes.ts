import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sourceKey } from './rust-lines';
import { walk } from './walk';

// The command-line write census's reader (command-line-writes.test.ts holds its cases): every
// engine source below the outermost entry hands its text to the Output sink, so no function of a
// verb writes the process's standard output or standard error directly. The scope is every Rust
// source under base/crates/engine/src plus the outermost base/crates/ctx/src/main.rs; only the
// sink's implementation (engine/src/stream.rs) and the outermost entry (ctx/src/main.rs) may
// write the streams. A comment (line or nested block), a string (plain, byte, raw, byte raw), a
// char literal, a lifetime kept as code, and a #[cfg(test)] module carry no site. A command's
// Stdio inherit, piped, or null configuration and a file or child stdin write_all are not direct
// writes of the process's streams and read silent.
//
// The rules flag: the storage stream writer token stdout_writer; a write_all on a process stream
// (stdout_writer(), io::stdout(), io::stderr(), stdout(), or stderr(), with any chain between);
// the print macros print!, println!, eprint!, eprintln!, and dbg!; and a process stream handle
// std::io::stdout(), std::io::stderr(), io::stdout(), io::stderr(), stdout(), or stderr(). The
// terminal read stderr().is_terminal() is no write and reads silent.

export const ENGINE_SRC = 'base/crates/engine/src';
export const CTX_MAIN = 'base/crates/ctx/src/main.rs';
export const ALLOWED = [`${ENGINE_SRC}/stream.rs`, CTX_MAIN];
export const ENGINE_FLOOR = 104;
export const FLOOR = ENGINE_FLOOR + 1;

export type Kind = 'stdout-writer' | 'write-all' | 'print' | 'stream-write';

// a process stream handle, never a command builder's .stdout(...) or .stderr(...) method, and
// never the terminal read is_terminal(), which reads the descriptor and writes no byte
const STREAM = String.raw`(?<![.\w])(?:std::io::|io::)?(?:stdout|stderr)\s*\(\s*\)(?!\s*\.\s*is_terminal\s*\(\s*\))`;

export const RULES: readonly [Kind, RegExp][] = [
  ['stdout-writer', /\bstdout_writer\b/],
  ['write-all', new RegExp(String.raw`(?:\bstdout_writer\s*\(|${STREAM})[^\n;]*\.\s*write_all\s*\(`)],
  ['print', /\b(?:print|println|eprint|eprintln|dbg)!\s*[(\[{]/],
  ['stream-write', new RegExp(STREAM)],
];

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
const CFG_MOD = /^\s*#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/;
const MOD = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/;

export type CodeLine = { file: string; at: number; text: string; code: string };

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
export function codeLines(root: string, file: string): CodeLine[] {
  const lines = readFileSync(file, 'utf8').split('\n');
  const code = lex(lines);
  const out: CodeLine[] = [];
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
    out.push({ file: sourceKey(root, file), at: i + 1, text, code: body });
  }
  return out;
}

export type Hit = { kind: Kind; file: string; at: number; text: string };
export type Scan = {
  files: string[];
  scanned: string[];
  allowed: string[];
  hits: Hit[];
  remainder: string[];
};

// every source in the census's scope: the engine's sources plus the outermost entry
function sourceFiles(root: string): string[] {
  const engine = walk(join(root, ENGINE_SRC)).filter((f) => f.endsWith('.rs'));
  const main = existsSync(join(root, CTX_MAIN)) ? [join(root, CTX_MAIN)] : [];
  return [...engine, ...main].map((f) => sourceKey(root, f)).sort();
}

// one census over the scope; a kinds list narrows the rules so a disabled-rule plant can prove
// the rule is the detector. Each code line takes at most one hit, its first matching rule in
// RULES order, so one planted write reads one remainder naming file, line, kind, and text.
export function scan(root: string, kinds: readonly Kind[] = RULES.map(([k]) => k)): Scan {
  const rules = RULES.filter(([kind]) => kinds.includes(kind));
  const files = sourceFiles(root);
  const scanned: string[] = [];
  const hits: Hit[] = [];
  for (const file of files) {
    scanned.push(file);
    if (ALLOWED.includes(file)) continue;
    for (const l of codeLines(root, join(root, file))) {
      for (const [kind, rule] of rules) {
        if (!rule.test(l.code)) continue;
        hits.push({ kind, file: l.file, at: l.at, text: l.text });
        break;
      }
    }
  }
  return {
    files,
    scanned,
    allowed: [...ALLOWED],
    hits,
    remainder: hits.map((h) => `${h.file}:${h.at}: ${h.kind}: ${h.text}`),
  };
}
