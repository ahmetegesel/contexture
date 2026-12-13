import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The core's module-names census's reader (core-module-names.test.ts holds its cases): the pure
// core asks other modules in its own words, so its sources name no other module and no verb of
// one. Each module's name and its declared verbs are read from the module's own manifest, never a
// list that could drift from it; a comment, a string, a char literal, and a unit test module
// carry no site.
//
// Two kinds of module are read. A module the core does not implement (the docs extension module,
// the git module) is another module: its name as a whole identifier, or its name qualifying one
// of its declared verbs, in any casing, is a site. A builtin module answers in the core's own process (the
// rhythm module's three verbs are the core's rhythm verbs), so its name is the core's own
// vocabulary, the record's rhythm concept among it; the site is the module's presence, the one
// shape in which the core names the module as a module, `<Name>Module` or `<name>_module`.
//
// The configuration family is the same case from the other side: its namespaces (search, run,
// record, storage, catalog) are the core's own schema data, and the binary's builtin module names
// and reserved module names reach it as names handed in at the edge, so the core names no module
// there and this census reads none of its words.

export const CORE = 'base/crates/ctx-core';
export const SRC = `${CORE}/src`;
export const DOCS_MANIFEST = 'extensions/docs-discipline/.contexture/extensions/modules/docs/module';
export const GIT_MANIFEST = 'extensions/git/.contexture/extensions/modules/git/module';
export const RHYTHM_MANIFEST = 'base/.contexture/modules/rhythm/module';

export type Words = { name: string; verbs: string[]; builtin: boolean };

// the module's own declaration: the folder name and every `# command: <verb> ...` line
export function moduleWords(
  root: string,
  manifest: string,
  { builtin = false, requireVerbs = false } = {},
): Words {
  const file = join(root, manifest);
  const source = readFileSync(file, 'utf8');
  const name = basename(join(file, '..'));
  const verbs = [
    ...new Set(
      [...source.matchAll(/^# command: ([a-z][a-z-]*)\b/gm)].map((m) => m[1]!),
    ),
  ];
  if (name === '') throw new Error(`${manifest} names no module`);
  if (requireVerbs && verbs.length === 0) {
    throw new Error(`${manifest} names no verb`);
  }
  return { name, verbs, builtin };
}

// the docs module's own declaration: the folder name and every `# command: <verb> ...` line; a
// module that declares verbs but loses them throws, so the census never scans for an empty list
export function docsWords(root: string): Words {
  return moduleWords(root, DOCS_MANIFEST, { requireVerbs: true });
}

export function gitWords(root: string): Words {
  return moduleWords(root, GIT_MANIFEST);
}

export function rhythmWords(root: string): Words {
  return moduleWords(root, RHYTHM_MANIFEST, { builtin: true });
}

// z: every string, byte string, raw string, and char literal blanked at its own length, so a
// refusal's own words in a literal and a comment read clean and only a code name remains
function z(line: string): string {
  return line
    .replace(/b?r#*".*?"#*/g, (m) => ' '.repeat(m.length))
    .replace(/b?"(?:[^"\\]|\\.)*"/g, (m) => ' '.repeat(m.length))
    .replace(/'(?:\\.|[^'\\])'/g, '  ');
}

// A module the core does not implement: the name alone in any casing (`docs`, `Docs`, `DOCS`), or
// the name qualifying one of its verbs in any casing (docs_query, docs::query, docs.query,
// DocsQuery, Docs_Query, Docs::Query, DOCS_QUERY, DOCS::QUERY); a bare verb word is the core's
// own vocabulary and is not this census's site. A builtin module: its presence, `<Name>Module` or
// `<name>_module`.
export function rule({ name, verbs, builtin }: Words): RegExp {
  const cap = name.charAt(0).toUpperCase() + name.slice(1);
  const upper = name.toUpperCase();
  if (builtin) {
    return new RegExp(`\\b${cap}Module\\b|\\b${name}_module\\b`);
  }
  if (verbs.length === 0) {
    return new RegExp(`\\b${name}\\b|\\b${cap}\\b|\\b${upper}\\b`);
  }
  const verb = verbs.join('|');
  const capVerbs = verbs.map((v) => v.charAt(0).toUpperCase() + v.slice(1));
  const upperVerbs = verbs.map((v) => v.toUpperCase());
  return new RegExp(
    [
      `\\b${name}\\b|\\b${cap}\\b|\\b${upper}\\b`,
      `\\b${name}(?:_|::|\\.)(?:${verb})\\b`,
      // a capitalised identifier that starts with the name is the name too: DocsIndex, DocsQuery
      `\\b${cap}(?:[A-Z]\\w*|(?:_|::|\\.)(?:${capVerbs.join('|')}))\\b`,
      `\\b${upper}(?:_|::|\\.)(?:${upperVerbs.join('|')})\\b`,
    ].join('|'),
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
