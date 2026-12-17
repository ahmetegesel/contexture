import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The composed-text census's reader (composed-text.test.ts holds its cases): the core composes
// no sentence of a refusal, a notice, or an answer line. The text it rightly composes is stored
// text and the wire, and each has a named home: the document model's module, the entries' text
// module, and the wire's module. Every source outside the homes holds no text literal
// with two words and a space between them; a literal that names a value or a key (no space) is
// no sentence.

export const CORE = 'base/crates/ctx-core/src';
export const CONTRACT = `${CORE}/contract.rs`;
export const WIRE = `${CORE}/wire.rs`;
export const HOMES = [`${CORE}/model.rs`, `${CORE}/entry_text.rs`, WIRE];

// two word characters with a space or a tab between them: a literal that holds two words
export const RULE = /[A-Za-z0-9][ \t]+[A-Za-z0-9]/;

// every text literal's contents on one line: a raw string first, then the plain and byte strings
export function literals(line: string): string[] {
  const out: string[] = [];
  const rest = line.replace(/(?<![\w])b?r(#*)".*?"\1/g, (m) => {
    out.push(m.slice(m.indexOf('"') + 1, m.lastIndexOf('"')));
    return ' '.repeat(m.length);
  });
  for (const m of rest.matchAll(/b?"((?:[^"\\]|\\.)*)"/g)) out.push(m[1]!);
  return out;
}

export type Hit = { file: string; at: number; text: string; literal: string };
export type Scan = { files: string[]; scanned: string[]; homes: string[]; hits: Hit[]; remainder: string[] };

export function scan(root: string): Scan {
  const files = walk(join(root, CORE))
    .filter((f) => f.endsWith('.rs'))
    .map((f) => sourceKey(root, f))
    .sort();
  const scanned: string[] = [];
  const hits: Hit[] = [];
  for (const file of files) {
    if (HOMES.includes(file)) continue;
    scanned.push(file);
    let attr = false;
    for (const l of codeLines(root, join(root, file))) {
      // a compiler attribute's reason is a lint note, never a byte the core emits
      if (attr) {
        if (/\]\s*$/.test(l.text)) attr = false;
        continue;
      }
      if (l.text.startsWith('#[')) {
        if (!/\]\s*$/.test(l.text)) attr = true;
        continue;
      }
      for (const lit of literals(l.text)) {
        if (!RULE.test(lit)) continue;
        hits.push({ file: l.file, at: l.at, text: l.text, literal: lit });
        break;
      }
    }
  }
  return {
    files,
    scanned,
    homes: HOMES,
    hits,
    remainder: hits.map((h) => `${h.file}:${h.at}: ${h.text}`),
  };
}

// The refusal's fields, read from its declaration: no field may hold bytes the core composed.
// A missing or renamed struct throws, so the check cannot quietly pass over nothing.
export function refusalFields(root: string): string[] {
  const source = readFileSync(join(root, CONTRACT), 'utf8');
  const open = /pub struct Refusal \{/.exec(source);
  if (open === null) throw new Error(`${CONTRACT} holds no 'pub struct Refusal {'`);
  const close = source.indexOf('\n}', open.index + open[0].length);
  if (close < 0) throw new Error('the Refusal struct is not closed at column 0');
  return [...source.slice(open.index, close).matchAll(/\bpub (\w+):/g)].map((m) => m[1]!);
}
