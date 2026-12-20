import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  ALLOWED,
  EXPECTED_FILES,
  FIXTURE,
  FLOOR,
  PER_ROOT_FLOOR,
  ROOTS,
  SRC,
  scan,
  splitLine,
} from './driver-nature';

// The driver-nature source census (task decide-the-four-rules-above-the-driver, review finding
// F2): the posix driver and its fixture copy hold none of the four rules above the driver,
// except the named Q3 leftovers/sweep classifier and plain-fact health present check. Here are
// the real tree's zero, the exact allow-list, the file floors, the planted forbidden rule lines
// reading red, the allowed exceptions remaining green, the occurrence precision, the decoys,
// and the missing walk failing the floor.

function copied(rel: string): { root: string; file: string } {
  const root = sandbox('driver-nature-copy');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  copyFileSync(join(ROOT, rel), file);
  return { root, file };
}

function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('driver-nature-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const allowedFiles = [...new Set(ALLOWED.map((a) => a.file))].sort();
const allowedSymbols = [...new Set(ALLOWED.map((a) => a.symbol))].sort();

describe('the driver-nature census: the file driver holds none of the four rules above the driver', () => {
  it('reads zero over both driver sources with every expected file and floor, and its hits are exactly the allowed sites', () => {
    const r = scan(ROOT);
    expect(r.files).toEqual(r.scanned);
    expect(r.scanned.length).toBeGreaterThanOrEqual(FLOOR);
    for (const rel of ROOTS) {
      expect(r.scanned.filter((f) => f.startsWith(`${rel}/`)).length).toBeGreaterThanOrEqual(
        PER_ROOT_FLOOR,
      );
    }
    expect(r.scanned).toEqual(expect.arrayContaining([...EXPECTED_FILES]));
    expect(r.files.length).toBeGreaterThanOrEqual(EXPECTED_FILES.length);
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([]);
    expect(r.allowed).toBe(ALLOWED.length);
    expect(r.matched).toBe(ALLOWED.length);
    expect(r.hits).toHaveLength(ALLOWED.length);
  });

  it('allows only the named Q3 sweep classifier and plain-fact health present exceptions', () => {
    expect(allowedFiles).toEqual(
      [
        `${SRC}/read.rs`,
        `${SRC}/sweep.rs`,
        `${SRC}/walk.rs`,
        `${FIXTURE}/read.rs`,
        `${FIXTURE}/sweep.rs`,
        `${FIXTURE}/walk.rs`,
      ].sort(),
    );
    expect(allowedSymbols).toEqual(
      [
        'KeyFacts',
        'admits',
        'key_admits',
        'key_ok',
        'multi',
        'pattern_admits',
        'segments',
        'whole_prefix_ok',
      ].sort(),
    );
    expect(new Set(ALLOWED.map((a) => a.kind))).toEqual(new Set(['symbol']));
  });

  it('the walk is the census: an absent tree scans nothing, so the floors read red', () => {
    const empty = scan(sandbox('driver-nature-empty'));
    expect(empty.files).toEqual([]);
    expect(empty.scanned).toEqual([]);
    expect(empty.scanned.length).toBeLessThan(FLOOR);
    for (const rel of ROOTS) {
      expect(empty.scanned.filter((f) => f.startsWith(`${rel}/`)).length).toBeLessThan(
        PER_ROOT_FLOOR,
      );
    }
    expect(empty.hits).toEqual([]);
    expect(empty.remainder).toEqual([]);
    expect(empty.dead).toEqual([]);
    expect(empty.matched).toBe(0);
  });

  it.each([
    [
      `${SRC}/mod.rs`,
      'let _ = ctx_core::store_rule::key_admits(&facts, k);',
      'symbol key_admits',
    ],
    [`${SRC}/walk.rs`, 'fn parse_declaration() {}', 'symbol parse_declaration'],
    [
      `${SRC}/read.rs`,
      'let _ = exact_search(&schema, &values, &q, 0);',
      'symbol exact_search',
    ],
    [`${SRC}/write.rs`, 'let _ = health_verdict(&facts);', 'symbol health_verdict'],
    [`${SRC}/mod.rs`, 'b"store.search" => 0,', 'method-arm store.search'],
    [
      `${SRC}/read.rs`,
      'let _ = "the storage layer is writable and unlocked for the namespace";',
      'sentence health-writable-unlocked',
    ],
    [
      `${SRC}/mod.rs`,
      'let s = "unknown field \'x\' in the data file";',
      'refusal-text unknown-field',
    ],
    [`${SRC}/mod.rs`, 'let j = r#"{"total_matches":1}"#;', 'search-json total_matches'],
    [`${FIXTURE}/mod.rs`, 'let _ = key_ok(key, sfx, false);', 'symbol key_ok'],
  ] as const)(
    'a forbidden site planted in %s reads one remainder naming its file, line, kind, and symbol',
    (rel, line, marker) => {
      const p = planted(rel, [line]);
      const r = scan(p.root);
      expect(r.remainder).toHaveLength(1);
      expect(r.remainder[0]!.startsWith(`${rel}:1: ${marker} (`)).toBe(true);
      expect(r.remainder[0]).toContain(line);
      expect(r.hits.some((h) => h.file === rel && h.at === 1 && h.text === line)).toBe(true);
    },
  );

  it('the allowed Q3 and health exceptions remain green with the exact allow-list matches', () => {
    const root = sandbox('driver-nature-allowed');
    for (const rel of allowedFiles) {
      const file = join(root, rel);
      mkdirSync(dirname(file), { recursive: true });
      copyFileSync(join(ROOT, rel), file);
    }
    const r = scan(root);
    expect(r.scanned).toEqual(allowedFiles);
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([]);
    expect(r.matched).toBe(ALLOWED.length);
    expect(r.hits).toHaveLength(ALLOWED.length);
  });

  it('an extra occurrence of an allowed symbol in an allowed file reads red, so the allow-list is per occurrence', () => {
    const p = planted(`${SRC}/walk.rs`, ['let _ = key_admits(&facts, k);']);
    const r = scan(p.root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain(`${SRC}/walk.rs:150: symbol key_admits (3):`);
    expect(r.hits.some((h) => h.file === `${SRC}/walk.rs` && h.at === 1)).toBe(true);
  });

  it('an allowed site no code line takes reads dead', () => {
    const { root, file } = copied(`${SRC}/sweep.rs`);
    const text = readFileSync(file, 'utf8');
    const stripped = text
      .split('\n')
      .filter((line) => !line.includes('whole_prefix_ok(&prefix, b"", false)'))
      .join('\n');
    writeFileSync(file, stripped);
    const r = scan(root);
    expect(r.dead).toContain(`${SRC}/sweep.rs: symbol whole_prefix_ok (2)`);
    expect(r.remainder).toEqual([]);
  });

  it.each([
    ['a comment line', '// key_admits key_ok exact_search health_verdict'],
    ['a plain string', 'let s = "key_admits key_ok exact_search health_verdict";'],
    ['a raw string', 'let s = r#"key_admits list_prefix_ok whole_prefix_ok"#;'],
    ['a char literal', "let c = 'k'; let t = \"pattern_admits\";"],
  ] as const)('a decoy in %s adds no remainder', (_name, line) => {
    expect(scan(planted(`${SRC}/mod.rs`, [line]).root).remainder).toEqual([]);
  });

  it('a comment mentioning store.search adds no remainder while the driver method arm reads red', () => {
    expect(
      scan(planted(`${SRC}/mod.rs`, ['// the removed store.search method']).root).remainder,
    ).toEqual([]);
    const r = scan(planted(`${SRC}/mod.rs`, ['b"store.search" => read::scan(d, a),']).root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain('method-arm store.search');
  });

  it('splits code from comments, strings, raw strings, and char literals without losing lifetimes', () => {
    expect(splitLine('let x = key_admits(&f, k);').code).toContain('key_admits');
    expect(splitLine('let x = "key_admits"; // key_ok').code).not.toContain('key_admits');
    expect(splitLine('let x = r#"key_admits"#;').code).not.toContain('key_admits');
    expect(splitLine("let c = 'k';").code).not.toContain('key_admits');
    expect(splitLine("fn take<'a>(x: &'a str) {}").code).toContain("'a");
  });
});
