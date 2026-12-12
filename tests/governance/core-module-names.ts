import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The core's module-names census's reader (core-module-names.test.ts holds its cases): the pure
// core asks other modules in its own words, so its sources name no other module and no verb of
// one. The module's name and its declared verbs are read from the docs module's own manifest,
// never a list that could drift from it; a comment, a string, a char literal, and a unit test
// module carry no site.

export const CORE = 'base/crates/ctx-core';
export const SRC = `${CORE}/src`;
export const DOCS_MANIFEST = 'extensions/docs-discipline/.contexture/extensions/modules/docs/module';

export type Words = { name: string; verbs: string[] };

// the module's own declaration: the folder name and every `# command: <verb> ...` line
export function docsWords(root: string): Words {
  const file = join(root, DOCS_MANIFEST);
  const source = readFileSync(file, 'utf8');
  const name = basename(join(file, '..'));
  const verbs = [
    ...new Set(
      [...source.matchAll(/^# command: ([a-z][a-z-]*)\b/gm)].map((m) => m[1]!),
    ),
  ];
  if (name === '' || verbs.length === 0) throw new Error(`${DOCS_MANIFEST} names no module or verb`);
  return { name, verbs };
}

// z: every string, byte string, raw string, and char literal blanked at its own length, so a
// refusal's own words in a literal and a comment read clean and only a code name remains
function z(line: string): string {
  return line
    .replace(/b?r#*".*?"#*/g, (m) => ' '.repeat(m.length))
    .replace(/b?"(?:[^"\\]|\\.)*"/g, (m) => ' '.repeat(m.length))
    .replace(/'(?:\\.|[^'\\])'/g, '  ');
}

// the name alone, or the name qualifying one of its verbs: docs_query, docs::query, docs.query,
// DocsQuery; a bare verb word is the core's own vocabulary and is not this census's site
export function rule({ name, verbs }: Words): RegExp {
  const cap = name.charAt(0).toUpperCase() + name.slice(1);
  const verb = verbs.join('|');
  return new RegExp(
    `\\b${name}\\b|\\b${name}(?:_|::|\\.)(?:${verb})\\b|\\b${cap}(?:${verbs
      .map((v) => v.charAt(0).toUpperCase() + v.slice(1))
      .join('|')})\\b`,
  );
}

export type Hit = { file: string; at: number; text: string };
export type Scan = { scanned: string[]; hits: Hit[]; remainder: string[] };

export function scan(root: string, words: Words, folder = SRC): Scan {
  const regex = rule(words);
  const files = walk(join(root, folder)).filter((f) => f.endsWith('.rs'));
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const remainder: string[] = [];
  for (const file of files) {
    scanned.push(sourceKey(root, file));
    for (const l of codeLines(root, file)) {
      const code = z(l.text).replace(/\/\/.*$/, '');
      if (!regex.test(code)) continue;
      hits.push({ file: l.file, at: l.at, text: l.text });
      remainder.push(`${l.file}:${l.at}: ${l.text}`);
    }
  }
  return { scanned, hits, remainder };
}
