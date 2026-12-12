import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { DOCS_MANIFEST, docsWords, SRC, scan } from './core-module-names';

// The core's module-names census (task route-questions-between-modules): the pure core asks
// another module in its own words, so its sources name no other module and no verb of one. Here
// are the tree's zero, the plants of the name and of each verb read from the docs module's own
// manifest, the decoys that read silent, and the null checks that the census cannot scan for
// nothing.

const WORDS = docsWords(ROOT);

// the core's contract copied into a sandbox tree at its own path, the planted line put first
function planted(lines: readonly string[], rel = `${SRC}/contract.rs`): { root: string; file: string } {
  const root = sandbox('core-module-names-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (line: string): string[] => scan(planted([line]).root, WORDS).remainder;

describe('the core-module-names census: the core names no other module and no verb of one', () => {
  it("reads zero over the core's sources outside its tests", () => {
    const r = scan(ROOT, WORDS);
    expect(r.scanned.length).toBeGreaterThanOrEqual(20);
    expect(r.scanned).toEqual(
      expect.arrayContaining([
        `${SRC}/contract.rs`,
        `${SRC}/job.rs`,
        `${SRC}/refs.rs`,
        `${SRC}/tasks.rs`,
      ]),
    );
    expect(r.hits).toEqual([]);
    expect(r.remainder.join('\n')).toBe('');
  });

  it('the walk is the census: an absent folder scans nothing, so the floor above reads red', () => {
    expect(scan(sandbox('core-module-names-empty'), WORDS).scanned).toEqual([]);
  });

  it("the words are the module's own: its folder name and its declared commands", () => {
    expect(WORDS.name).toBe('docs');
    expect(WORDS.verbs).toEqual(
      expect.arrayContaining(['query', 'get', 'read', 'search', 'audit', 'nudge']),
    );
    expect(WORDS.verbs).toHaveLength(18);
  });

  it('the name alone in code reads red', () => {
    expect(red('let docs = 1;')).toHaveLength(1);
    expect(red('fn docs() {}')).toHaveLength(1);
  });

  it.each(['query', 'get', 'read', 'search', 'audit', 'nudge', 'write', 'entry'])(
    'the name qualifying its verb %s in code reads red',
    (verb) => {
      expect(red(`docs_${verb}();`)).toHaveLength(1);
      expect(red(`docs::${verb}();`)).toHaveLength(1);
      expect(red(`let v = Docs${verb.charAt(0).toUpperCase()}${verb.slice(1)};`)).toHaveLength(1);
    },
  );

  it.each([
    ['a comment', '// docs query the index'],
    ['a trailing comment', 'let ok = true; // docs query'],
    ['a string', 'let s = "docs query --index";'],
    ['a raw string', 'let s = r#"docs/query"#;'],
    ['a char literal', "let c = 'd';"],
  ] as const)('a decoy in %s adds no remainder', (_name, line) => {
    expect(red(line)).toEqual([]);
  });

  it('a decoy in a unit test module adds no remainder', () => {
    const p = planted([]);
    appendFileSync(
      p.file,
      '#[cfg(test)]\nmod more {\n    fn plant() { let docs = 1; docs_query(); }\n}\n',
    );
    expect(scan(p.root, WORDS).remainder).toEqual([]);
  });

  it('a manifest without its commands throws, so the census cannot scan for a verb list the module no longer has', () => {
    const root = sandbox('core-module-names-noverbs');
    const file = join(root, DOCS_MANIFEST);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, readFileSync(join(ROOT, DOCS_MANIFEST), 'utf8').replace(/^# command: .*$/gm, ''));
    expect(() => docsWords(root)).toThrow();
  });
});
