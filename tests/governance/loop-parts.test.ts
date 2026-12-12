import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { CONTRACT, partWords, SRC, scan } from './loop-parts';

// The loop-parts census (finding AMENDED_AFTER_THE_GROUND_PASS, lack's): the core asks storage in
// the store contract's words over its module's keys, and the loop knows no module's layout, so
// the loop's sources outside their tests hold none of the unit module's part names in a text
// literal. Here are the tree's zero, the words read from the core's own Part impl, the plants of
// each word, the decoys that read silent, and the null checks that the census cannot scan for
// nothing.

const WORDS = partWords(ROOT);

// the loop's fetch copied into a sandbox tree at its own path, the planted line put first
function planted(lines: readonly string[], rel = `${SRC}/fetch.rs`): { root: string; file: string } {
  const root = sandbox('loop-parts-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (line: string): string[] => scan(planted([line]).root, WORDS).remainder;

describe('the loop-parts census: the shared loop names no part of the unit module', () => {
  it("reads zero over the loop's sources outside its tests", () => {
    const r = scan(ROOT, WORDS);
    expect(r.scanned.length).toBeGreaterThanOrEqual(10);
    expect(r.scanned).toEqual(
      expect.arrayContaining([
        `${SRC}/fetch.rs`,
        `${SRC}/run.rs`,
        `${SRC}/store.rs`,
        `${SRC}/turn.rs`,
        `${SRC}/land.rs`,
      ]),
    );
    expect(r.remainder.join('\n')).toBe('');
    expect(r.hits).toEqual([]);
  });

  it('the walk is the census: an absent folder scans nothing, so the floor above reads red', () => {
    expect(scan(sandbox('loop-parts-empty'), WORDS).scanned).toEqual([]);
  });

  it("the words are the core's own: the four parts Part admits today", () => {
    expect(WORDS).toEqual(['state', 'backlog', 'knowledge', 'journal']);
  });

  it.each(['state', 'backlog', 'knowledge', 'journal'])(
    'a planted %s in a loop literal reads one remainder naming its file and line',
    (word) => {
      const line = `let key = b"u/${word}";`;
      const rest = red(line);
      expect(rest).toHaveLength(1);
      expect(rest[0]!.startsWith(`${SRC}/fetch.rs:1: `)).toBe(true);
      expect(rest[0]).toContain(line);
    },
  );

  it.each([
    ['a bare key prefix', 'let p = b"u/";'],
    ['a longer word holding one', 'let s = b"statements";'],
    ['another module name', 'let s = b"lanes";'],
    ['a hyphenated storage method carrying one', 'let s = b"move-state";'],
  ] as const)('a literal of %s adds no remainder', (_name, line) => {
    expect(red(line)).toEqual([]);
  });

  it('a decoy in a comment and an identifier named for a part add no remainder', () => {
    expect(red('// the state and the journal are the core\'s now')).toEqual([]);
    expect(red('let state = 1;')).toEqual([]);
  });

  it('a decoy in a unit test module adds no remainder', () => {
    const p = planted([]);
    appendFileSync(
      p.file,
      '#[cfg(test)]\nmod more {\n    fn plant() -> &\'static [u8] { b"u/state" }\n}\n',
    );
    expect(scan(p.root, WORDS).remainder).toEqual([]);
  });

  it('a renamed Part impl throws, so the census cannot scan for a name the code no longer has', () => {
    const root = sandbox('loop-parts-renamed');
    const file = join(root, CONTRACT);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(
      file,
      readFileSync(join(ROOT, CONTRACT), 'utf8').replace('impl Part {', 'impl Piece {'),
    );
    expect(() => partWords(root)).toThrow(/holds no 'impl Part \{'/);
  });
});
