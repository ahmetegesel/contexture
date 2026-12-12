import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The loop-parts census's reader (loop-parts.test.ts holds its cases): storage is asked in the
// store contract's words over the core's own keys, so the loop's sources outside their tests hold
// none of the unit module's part names in a text literal. The words are read from the core's own
// Part impl, never a list that could drift from it; a comment, an identifier, and a #[cfg(test)]
// module carry no literal.

export const LOOP = 'base/crates/ctx-loop';
export const SRC = `${LOOP}/src`;
export const CONTRACT = 'base/crates/ctx-core/src/contract.rs';

// the part vocabulary the core's Part admits, read from its impl's own byte literals: the four
// constructor names and the match arms, one set; a renamed or missing impl throws, so the census
// cannot quietly scan for nothing
export function partWords(root: string): string[] {
  const source = readFileSync(join(root, CONTRACT), 'utf8');
  const open = /^impl Part \{$/m.exec(source);
  if (open === null) throw new Error(`${CONTRACT} holds no 'impl Part {' at column 0`);
  const close = source.indexOf('\n}', open.index + open[0].length);
  if (close < 0) throw new Error('the Part impl is not closed at column 0');
  const words = [
    ...new Set(
      [...source.slice(open.index, close).matchAll(/b"([a-z]+)"/g)].map((m) => m[1]!),
    ),
  ];
  if (words.length === 0) throw new Error('the Part impl names no part');
  return words;
}

// a whole part word, never a longer word that holds it (statements) and never a hyphenated
// storage method that carries it (move-state, the resolver's own word): a part stands as a key
// segment, after a slash or at the literal's edge
export function rule(words: readonly string[]): RegExp {
  return new RegExp(`(?:^|[^A-Za-z0-9_-])(?:${words.join('|')})(?:[^A-Za-z0-9_-]|$)`);
}

// every text literal's contents on one line: a raw string first, then the plain and byte strings
function literals(line: string): string[] {
  const out: string[] = [];
  const rest = line.replace(/b?r(#*)".*?"\1/g, (m) => {
    out.push(m.slice(m.indexOf('"') + 1, m.lastIndexOf('"')));
    return ' '.repeat(m.length);
  });
  for (const m of rest.matchAll(/b?"((?:[^"\\]|\\.)*)"/g)) out.push(m[1]!);
  return out;
}

export type Hit = { file: string; at: number; text: string; word: string };
export type Scan = { scanned: string[]; hits: Hit[]; remainder: string[] };

export function scan(root: string, words: readonly string[], folder = SRC): Scan {
  const regex = rule(words);
  const files = walk(join(root, folder)).filter((f) => f.endsWith('.rs'));
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const remainder: string[] = [];
  for (const file of files) {
    scanned.push(sourceKey(root, file));
    for (const l of codeLines(root, file)) {
      for (const lit of literals(l.text)) {
        const m = regex.exec(lit);
        if (m === null) continue;
        const word = words.find((w) => m[0].includes(w))!;
        hits.push({ file: l.file, at: l.at, text: l.text, word });
        remainder.push(`${l.file}:${l.at}: ${l.text}`);
        break;
      }
    }
  }
  return { scanned, hits, remainder };
}
