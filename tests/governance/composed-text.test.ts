import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { ALLOWED, CONTRACT, CORE, HOMES, literals, refusalFields, RULE, scan } from './composed-text';
// The composed-text census (finding AMENDED_AFTER_THE_GROUND_PASS, the refusals): the core
// composes no sentence of a refusal, a notice, or an answer line; the text it rightly composes
// is stored text and the wire, with named homes. Here are the tree's zero, the homes, the plants,
// the decoys, and the refusal's own no-bytes check.

// a source copied into a sandbox tree at its own path, the planted lines put first
function planted(lines: readonly string[], rel = `${CORE}/tasks.rs`): { root: string; file: string } {
  const root = sandbox('composed-text-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (line: string, rel = `${CORE}/tasks.rs`): string[] => scan(planted([line], rel).root).remainder;

describe('the composed-text census: the core composes no sentence outside its named homes', () => {
  it('reads zero over the core sources outside its tests and homes', () => {
    const r = scan(ROOT);
    expect(r.files.length).toBeGreaterThanOrEqual(7);
    expect(r.scanned).toEqual(
      expect.arrayContaining([
        `${CORE}/tasks.rs`,
        `${CORE}/bootstrap.rs`,
        `${CORE}/job.rs`,
        `${CORE}/text.rs`,
        `${CORE}/lib.rs`,
      ]),
    );
    expect(r.homes).toEqual(HOMES);
    expect(r.remainder.join('\n')).toBe('');
  });

  it('the walk is the census: an absent folder scans nothing, so the floor above reads red', () => {
    expect(scan(sandbox('composed-text-empty')).scanned).toEqual([]);
  });

  it('the lack-description grammar in the contract is the only allowed text outside the homes, every row lives, and a planted sentence there reads red', () => {
    const source = readFileSync(join(ROOT, CONTRACT), 'utf8');
    expect(ALLOWED).toHaveLength(5);
    expect(ALLOWED.every((a) => a.file === CONTRACT && a.reason.length > 20)).toBe(true);
    for (const a of ALLOWED) expect(source.includes(a.text), a.text).toBe(true);
    const p = planted(['let msg = b"the unit is gone";'], CONTRACT);
    const rest = scan(p.root).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${CONTRACT}:1: `)).toBe(true);
  });

  it('the three named homes are the document model, the entries text, and the wire', () => {
    expect(HOMES).toEqual([
      `${CORE}/model.rs`,
      `${CORE}/entry_text.rs`,
      `${CORE}/wire.rs`,
    ]);
  });

  it.each(['tasks.rs', 'bootstrap.rs', 'job.rs', 'text.rs', 'lib.rs'])(
    'a two-word literal planted in %s reads one remainder naming its file and line',
    (name) => {
      const line = 'let msg = b"the unit is gone";';
      const rest = red(line, `${CORE}/${name}`);
      expect(rest).toHaveLength(1);
      expect(rest[0]!.startsWith(`${CORE}/${name}:1: `)).toBe(true);
      expect(rest[0]).toContain(line);
    },
  );

  it.each(['model.rs', 'entry_text.rs', 'wire.rs'])(
    'a two-word literal in the home %s reads silent',
    (name) => {
      expect(red('let t = b"backlog/ t: DONE";', `${CORE}/${name}`)).toEqual([]);
    },
  );

  it.each([
    ['a one-word literal', 'let s = b"state";'],
    ['a dotted name with no space', 'let s = b"task.add";'],
    ['a key with a slash and no space', 'let s = b"u/backlog";'],
    ['a literal whose blank is escaped', 'let s = b"a\\nb";'],
    ['a raw string of one word', 'let s = br#"refusal"#;'],
    [
      'a one-word literal ending in r beside another literal',
      'let s = matches!(t, b"string" | b"integer" | b"boolean");',
    ],
  ] as const)('%s adds no remainder', (_name, line) => {
    expect(red(line)).toEqual([]);
  });

  it('a decoy in a comment and an identifier shaped like a sentence add no remainder', () => {
    expect(red('// the unit is gone is a sentence the core may not make')).toEqual([]);
    expect(red('let the_unit_is_gone = 1;')).toEqual([]);
  });

  it('a compiler attribute beside a lint reason adds no remainder', () => {
    expect(red('#[expect(clippy::large_enum_variant, reason = "one answer is built per verb")]')).toEqual([]);
    expect(
      red(
        '#[expect(\n    clippy::large_enum_variant,\n    reason = "one answer is built per verb, moved once"\n)]',
      ),
    ).toEqual([]);
  });

  it('a decoy in a unit test module adds no remainder', () => {
    const p = planted([]);
    appendFileSync(
      p.file,
      '#[cfg(test)]\nmod more {\n    fn plant() -> &\'static [u8] { b"the unit is gone" }\n}\n',
    );
    expect(scan(p.root).remainder).toEqual([]);
  });

  it('the rule is the sharp edge: two words with a space read red, a glued value reads clean', () => {
    expect(RULE.test('the unit')).toBe(true);
    expect(RULE.test('task.add')).toBe(false);
    expect(literals('let s = b"the unit";')).toEqual(['the unit']);
  });

  it('the refusal type has no field of bytes the core composed: function, code, and kind', () => {
    expect(refusalFields(ROOT)).toEqual(['function', 'code', 'kind']);
  });

  it('a planted reason field reads red, so the no-bytes check cannot pass over one', () => {
    const root = sandbox('composed-text-refusal');
    const file = join(root, CONTRACT);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(
      file,
      readFileSync(join(ROOT, CONTRACT), 'utf8').replace(
        'pub kind: RefusalKind,',
        'pub kind: RefusalKind,\n    pub reason: Bytes,',
      ),
    );
    expect(refusalFields(root)).toEqual(['function', 'code', 'kind', 'reason']);
  });

  it('a renamed struct throws, so the check cannot scan for a shape the code no longer has', () => {
    const root = sandbox('composed-text-renamed');
    const file = join(root, CONTRACT);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(
      file,
      readFileSync(join(ROOT, CONTRACT), 'utf8').replace('pub struct Refusal {', 'pub struct Refused {'),
    );
    expect(() => refusalFields(root)).toThrow(/holds no 'pub struct Refusal \{'/);
  });
});
