import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  DOCS_MANIFEST,
  GIT_MANIFEST,
  RHYTHM_MANIFEST,
  SRC,
  docsWords,
  gitWords,
  rhythmWords,
  scan,
  type Words,
} from './core-module-names';

// The core's module-names census (task route-questions-between-modules): the pure core asks
// another module in its own words, so its sources name no other module and no verb of one. Here
// are the tree's zero for the docs module, the git module, and the builtin rhythm module, the
// plants read from each module's own manifest, the decoys that read silent, and the null checks
// that the census cannot scan for nothing.

const WORDS = docsWords(ROOT);
const GIT = gitWords(ROOT);
const RHYTHM = rhythmWords(ROOT);

// the core's contract copied into a sandbox tree at its own path, the planted line put first
function planted(lines: readonly string[], rel = `${SRC}/contract.rs`): { root: string; file: string } {
  const root = sandbox('core-module-names-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (line: string, words: Words = WORDS): string[] =>
  scan(planted([line]).root, words).remainder;

describe('the core-module-names census: the core names no other module and no verb of one', () => {
  it("reads zero over the core's sources for the docs, git, and rhythm modules", () => {
    for (const words of [WORDS, GIT, RHYTHM]) {
      const r = scan(ROOT, words);
      expect(r.scanned.length).toBeGreaterThanOrEqual(20);
      expect(r.scanned).toEqual(
        expect.arrayContaining([
          `${SRC}/contract.rs`,
          `${SRC}/job.rs`,
          `${SRC}/refs.rs`,
          `${SRC}/tasks.rs`,
          `${SRC}/config/assembly.rs`,
        ]),
      );
      expect(r.hits).toEqual([]);
      expect(r.remainder.join('\n'), words.name).toBe('');
    }
  });

  it('the walk is the census: an absent folder scans nothing, so the floor above reads red', () => {
    expect(scan(sandbox('core-module-names-empty'), WORDS).scanned).toEqual([]);
  });

  it("the words are each module's own: its folder name and its declared commands", () => {
    expect(WORDS.name).toBe('docs');
    expect(WORDS.verbs).toEqual(
      expect.arrayContaining(['query', 'get', 'read', 'search', 'audit', 'nudge']),
    );
    expect(WORDS.verbs).toHaveLength(18);
    expect(GIT.name).toBe('git');
    expect(GIT.verbs).toEqual([]);
    expect(RHYTHM.name).toBe('rhythm');
    expect(RHYTHM.verbs).toEqual([]);
    expect(RHYTHM.builtin).toBe(true);
  });

  it('the docs name alone in code reads red, in any casing', () => {
    expect(red('let docs = 1;')).toHaveLength(1);
    expect(red('fn docs() {}')).toHaveLength(1);
    expect(red('let d: Docs;')).toHaveLength(1);
    expect(red('const DOCS: u8 = 0;')).toHaveLength(1);
  });

  it('a capitalised identifier starting with the docs name reads red', () => {
    expect(red('struct DocsIndex;')).toHaveLength(1);
    expect(red('let v = DocsQuery;')).toHaveLength(1);
  });

  it.each(['query', 'get', 'read', 'search', 'audit', 'nudge', 'write', 'entry'])(
    'the docs name qualifying its verb %s in code reads red, in any casing',
    (verb) => {
      const cap = verb.charAt(0).toUpperCase() + verb.slice(1);
      expect(red(`docs_${verb}();`)).toHaveLength(1);
      expect(red(`docs::${verb}();`)).toHaveLength(1);
      expect(red(`let v = Docs${cap};`)).toHaveLength(1);
      expect(red(`let v = Docs_${cap};`)).toHaveLength(1);
      expect(red(`let v = Docs::${cap};`)).toHaveLength(1);
      expect(red(`const DOCS_${verb.toUpperCase()}: u8 = 0;`)).toHaveLength(1);
      expect(red(`let v = DOCS::${verb.toUpperCase()};`)).toHaveLength(1);
    },
  );

  it('the git name in code reads red, alone and as its type', () => {
    expect(red('let git = 1;', GIT)).toHaveLength(1);
    expect(red('fn git() {}', GIT)).toHaveLength(1);
    expect(red('let v = Git;', GIT)).toHaveLength(1);
  });

  it('the rhythm module is named by its presence, and a bare rhythm is the core own word', () => {
    expect(red('let _ = Lacked::RhythmModule;', RHYTHM)).toHaveLength(1);
    expect(red('fn rhythm_module() {}', RHYTHM)).toHaveLength(1);
    expect(red('let v = Ask::RhythmModule { present: true };', RHYTHM)).toHaveLength(1);
    // the core's own vocabulary: the record's rhythm field, the rhythm verbs, their data types
    expect(red('let rhythm = 1;', RHYTHM)).toEqual([]);
    expect(red('let stamp: Option<Rhythm> = None;', RHYTHM)).toEqual([]);
    expect(red('fn decide_rhythm_list() {}', RHYTHM)).toEqual([]);
    expect(red('let _ = Job::RhythmCurrent;', RHYTHM)).toEqual([]);
  });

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

  it.each([
    ['the git name', 'let git = 1;', GIT],
    ['the rhythm module presence', 'fn rhythm_module() {}', RHYTHM],
  ] as const)('a decoy in a unit test module adds no remainder for %s', (_n, line, words) => {
    const p = planted([]);
    appendFileSync(
      p.file,
      `#[cfg(test)]\nmod more {\n    fn plant() { ${line} }\n}\n`,
    );
    expect(scan(p.root, words).remainder).toEqual([]);
  });

  it('a manifest without its commands throws, so the census cannot scan for a verb list the module no longer has', () => {
    const root = sandbox('core-module-names-noverbs');
    const file = join(root, DOCS_MANIFEST);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, readFileSync(join(ROOT, DOCS_MANIFEST), 'utf8').replace(/^# command: .*$/gm, ''));
    expect(() => docsWords(root)).toThrow();
  });

  it('a commandless module reads no verbs and a missing one throws, so the rhythm and git scans cannot be empty', () => {
    const root = sandbox('core-module-names-git');
    const file = join(root, GIT_MANIFEST);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, readFileSync(join(ROOT, GIT_MANIFEST), 'utf8'));
    expect(gitWords(root).verbs).toEqual([]);
    expect(() => gitWords(sandbox('core-module-names-nogit'))).toThrow();
    const rhythmRoot = sandbox('core-module-names-rhythm');
    const rhythmFile = join(rhythmRoot, RHYTHM_MANIFEST);
    mkdirSync(dirname(rhythmFile), { recursive: true });
    writeFileSync(rhythmFile, readFileSync(join(ROOT, RHYTHM_MANIFEST), 'utf8'));
    expect(rhythmWords(rhythmRoot).builtin).toBe(true);
    expect(() => rhythmWords(sandbox('core-module-names-norhythm'))).toThrow();
  });
});
