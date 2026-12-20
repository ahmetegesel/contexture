import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  ALLOWED,
  BOUNDARY,
  CORE_SRC,
  DOCS_CORE_SRC,
  DOCS_SRC,
  ENGINE_DATA,
  ENGINE_DATA_DIR,
  FLOOR,
  LOOP_SRC,
  RECORD_DATA_DOOR,
  ROOTS,
  isDriverQuery,
  lexLines,
  scan,
} from './posix-name';

// The posix-name source census (task answer-the-place-of-data-at-the-private-door-alone,
// provisional Q6): the core, the engine data door, the shared loop, the record data door, the
// docs source and docs-core source decide no answer by testing for the driver name posix or by
// starting the store-config-get-driver query. Here are the real tree's six exact allowed hits,
// the allow-list rows and boundary, the allowed exceptions and clean or decoy lines remaining
// green, forbidden literals planted in each scanned area and the query argv planted reading red,
// a dead allow-list row reading red, in-crate test modules excluded, and a missing or empty root
// failing its file floor.

const ASSEMBLY = `${CORE_SRC}/config/assembly.rs`;
const DIAGNOSE = `${CORE_SRC}/diagnose.rs`;

function copied(rel: string): { root: string; file: string } {
  const root = sandbox('posix-name-copy');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  copyFileSync(join(ROOT, rel), file);
  return { root, file };
}

function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('posix-name-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const allowedFiles = [...new Set(ALLOWED.map((a) => a.file))].sort();

describe('the posix-name census: no answer is decided by the driver name posix at the private door', () => {
  it('reads exactly the six allowed hits over the real tree, every root above its floor, with no remainder or dead row', () => {
    const r = scan(ROOT);
    expect(r.files).toEqual(r.scanned);
    expect(r.files.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.short).toEqual([]);
    for (const entry of ROOTS) {
      const count = r.roots.find((x) => x.root === entry.rel);
      expect(count, entry.rel).toBeDefined();
      expect(count!.files, entry.rel).toBeGreaterThanOrEqual(entry.floor);
      expect(count!.floor, entry.rel).toBe(entry.floor);
    }
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([]);
    expect(r.allowed).toBe(ALLOWED.length);
    expect(r.matched).toBe(ALLOWED.length);
    expect(r.hits).toHaveLength(ALLOWED.length);
    for (const a of ALLOWED) {
      expect(
        r.hits.some(
          (h) => h.kind === a.kind && h.file === a.file && h.at === a.at && h.text === a.text,
        ),
        `${a.file}:${a.at}`,
      ).toBe(true);
    }
  });

  it('names the six exact allowed core lines and their reasons, and the explicit boundary', () => {
    expect(ALLOWED.map((a) => `${a.file}:${a.at}: ${a.text}`)).toEqual([
      `${ASSEMBLY}:235: let mut drivers = vec![b"posix".to_vec()];`,
      `${ASSEMBLY}:239: .filter(|d| d.as_slice() != b"posix"),`,
      `${ASSEMBLY}:247: let p = if drv.as_slice() == b"posix" {`,
      `${ASSEMBLY}:794: Ok(driver_from_texts(config, legacy).unwrap_or_else(|| b"posix".to_vec()))`,
      `${ASSEMBLY}:801: if drv.as_slice() == b"posix" {`,
      `${DIAGNOSE}:26: (b"posix".to_vec(), DriverSource::Default)`,
    ]);
    expect(ALLOWED.filter((a) => a.file === ASSEMBLY)).toHaveLength(5);
    expect(ALLOWED.filter((a) => a.file === DIAGNOSE)).toHaveLength(1);
    expect(ALLOWED.every((a) => a.kind === 'posix-literal' && a.occurrence === 1)).toBe(true);
    expect(ALLOWED.every((a) => a.reason.length > 20)).toBe(true);
    expect(BOUNDARY.map((b) => b.area).sort()).toEqual(
      ['card', 'driver resolver', 'installer', 'move', 'tests'].sort(),
    );
    for (const b of BOUNDARY) {
      expect(b.reason.length, b.area).toBeGreaterThan(20);
      expect(b.paths.length, b.area).toBeGreaterThan(0);
    }
  });

  it('each allowed exception stays green in a copy of its two files with every allow row matched', () => {
    const root = sandbox('posix-name-allowed');
    for (const rel of allowedFiles) {
      const file = join(root, rel);
      mkdirSync(dirname(file), { recursive: true });
      copyFileSync(join(ROOT, rel), file);
    }
    const r = scan(root);
    expect(r.scanned).toEqual(allowedFiles);
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([]);
    expect(r.allowed).toBe(ALLOWED.length);
    expect(r.matched).toBe(ALLOWED.length);
    expect(r.hits).toHaveLength(ALLOWED.length);
    expect(r.hits.map((h) => `${h.file}:${h.at}: ${h.text}`).sort()).toEqual(
      ALLOWED.map((a) => `${a.file}:${a.at}: ${a.text}`).sort(),
    );
  });

  it('an allowed site no code line takes reads dead (the assembly legacy default removed)', () => {
    const { root, file } = copied(ASSEMBLY);
    const before =
      'Ok(driver_from_texts(config, legacy).unwrap_or_else(|| b"posix".to_vec()))';
    const text = readFileSync(file, 'utf8');
    expect(text).toContain(before);
    writeFileSync(file, text.replace(before, before.replace('b"posix"', 'b"other"')));
    const assemblyRows = ALLOWED.filter((a) => a.file === ASSEMBLY).length;
    const r = scan(root);
    expect(r.remainder).toEqual([]);
    expect(r.hits).toHaveLength(assemblyRows - 1);
    expect(r.matched).toBe(assemblyRows - 1);
    expect(r.dead).toEqual([`${ASSEMBLY}:794: posix-literal (1): ${before}`]);
  });

  it.each([
    ['double-quoted', 'let x = "posix";'],
    ['byte', 'let x = b"posix";'],
    ['raw', 'let x = r"posix";'],
    ['raw with hashes', 'let x = r#"posix"#;'],
    ['byte raw', 'let x = br"posix";'],
    ['byte raw with hashes', 'let x = br#"posix"#;'],
  ] as const)('a %s posix literal planted in the loop reads red', (_name, line) => {
    const rel = `${LOOP_SRC}/store.rs`;
    const r = scan(planted(rel, [line]).root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${rel}:1: posix-literal (1): `)).toBe(true);
    expect(r.remainder[0]).toContain(line);
    expect(r.hits).toHaveLength(1);
    expect(r.matched).toBe(0);
    expect(r.dead).toEqual([]);
  });

  it.each([
    ['core comparison', `${CORE_SRC}/config/mod.rs`, 'let _ = name == "posix";'],
    [
      'core assembly new comparison',
      ASSEMBLY,
      'let _ = drv.as_slice() == b"posix";',
    ],
    ['engine data door data.rs', ENGINE_DATA, 'let builtin = driver == b"posix";'],
    ['engine data door ops.rs', `${ENGINE_DATA_DIR}/ops.rs`, 'if c.driver == "posix" {'],
    ['ctx-loop', `${LOOP_SRC}/store.rs`, 'if name == "posix" {'],
    ['record data door', RECORD_DATA_DOOR, 'if name == b"posix" {'],
    [
      'docs lifecycle',
      `${DOCS_SRC}/lifecycle.rs`,
      'if driver == "posix" {',
    ],
    ['docs-core', `${DOCS_CORE_SRC}/check.rs`, 'let _ = root == "posix";'],
  ] as const)('a planted posix comparison in %s reads red', (name, rel, line) => {
    const r = scan(planted(rel, [line]).root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${rel}:1: posix-literal (1): `)).toBe(true);
    expect(r.remainder[0]).toContain(line);
    if (name === 'core assembly new comparison') {
      const assemblyRows = ALLOWED.filter((a) => a.file === ASSEMBLY).length;
      expect(r.hits).toHaveLength(assemblyRows + 1);
      expect(r.matched).toBe(assemblyRows);
    } else {
      expect(r.hits).toHaveLength(1);
      expect(r.matched).toBe(0);
    }
    expect(r.dead).toEqual([]);
  });

  it.each([
    [
      'plain literals in docs lifecycle',
      `${DOCS_SRC}/lifecycle.rs`,
      'let argv = ["store", "config", "get", "driver"];',
    ],
    [
      'byte literals in the engine data door',
      ENGINE_DATA,
      'let argv = [b"store", b"config", b"get", b"driver"];',
    ],
    [
      'chained arg literals in the loop',
      `${LOOP_SRC}/store.rs`,
      'c.arg("store").arg("config").arg("get").arg("driver");',
    ],
  ] as const)('a planted store-config-get-driver query argv in %s reads red', (_name, rel, line) => {
    const r = scan(planted(rel, [line]).root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${rel}:1: driver-query (1): `)).toBe(true);
    expect(r.remainder[0]).toContain(line);
    expect(r.hits).toHaveLength(1);
    expect(r.hits[0]!.kind).toBe('driver-query');
    expect(r.matched).toBe(0);
  });

  it('comment and decoy shapes stay green: comments, longer strings, identifiers, char literals, short argv', () => {
    const rel = `${LOOP_SRC}/store.rs`;
    const decoys = [
      '// a comment naming "posix" and store config get driver',
      '/// doc comment with b"posix" and the query argv',
      '/* a one line comment with "posix" */',
      'let s = "posix-touch";',
      'let path = "storage/drivers/posix/config";',
      'let up = "POSIX";',
      'let ident = posix;',
      'let posix = "other";',
      'fn posix_name() {}',
      "let c = 'p';",
      'let raw = r"posix-touch";',
      'let spaced = "store config get driver extra";',
      'let short_argv = ["store", "config", "get"];',
    ];
    const r = scan(planted(rel, decoys).root);
    expect(r.remainder).toEqual([]);
    expect(r.hits).toEqual([]);
    expect(r.dead).toEqual([]);
  });

  it('strips nested block comments across lines, keeps a string comment marker from hiding a later literal, and closes raw strings', () => {
    const rel = `${LOOP_SRC}/store.rs`;
    const across = [
      '/* outer /* nested "posix" and store config get driver */ still "posix"',
      ' * block comment body "posix"',
      ' */ let value = "posix";',
    ];
    const r = scan(planted(rel, across).root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${rel}:3: posix-literal (1): `)).toBe(true);
    const inline = scan(
      planted(rel, ['let url = "http://example"; let name = "posix";']).root,
    );
    expect(inline.remainder).toHaveLength(1);
    expect(inline.remainder[0]).toContain(`${rel}:1: posix-literal (1):`);
    const raw = scan(
      planted(rel, ['let a = r#"posix-touch"#; let b = "posix";']).root,
    );
    expect(raw.remainder).toHaveLength(1);
    expect(raw.hits).toHaveLength(1);
  });

  it('excludes an in-crate cfg(test) module as tests, while code after it is still scanned', () => {
    const rel = `${LOOP_SRC}/store.rs`;
    const withTests = [
      '#[cfg(test)]',
      'mod census_plant_tests {',
      '    fn helper() { let _ = "posix"; }',
      '}',
    ];
    expect(scan(planted(rel, withTests).root).remainder).toEqual([]);
    const afterTests = [...withTests, 'let kept = "posix";'];
    const r = scan(planted(rel, afterTests).root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${rel}:5: posix-literal (1): `)).toBe(true);
  });

  it('a missing or empty root fails its file floor, so a walk that reads nothing reads red', () => {
    const empty = scan(sandbox('posix-name-empty'));
    expect(empty.files).toEqual([]);
    expect(empty.scanned).toEqual([]);
    expect(empty.short).toEqual(ROOTS.map((entry) => entry.rel));
    expect(empty.hits).toEqual([]);
    expect(empty.remainder).toEqual([]);
    expect(empty.dead).toEqual([]);
    expect(empty.matched).toBe(0);
    expect(empty.files.length).toBeLessThan(FLOOR);
    const shape = sandbox('posix-name-empty-roots');
    for (const entry of ROOTS.filter((x) => x.kind === 'dir')) {
      mkdirSync(join(shape, entry.rel), { recursive: true });
    }
    const presentEmpty = scan(shape);
    expect(presentEmpty.scanned).toEqual([]);
    expect(presentEmpty.short).toEqual(ROOTS.map((entry) => entry.rel));
  });

  it('lexes comments and string forms without losing a literal and detects only the exact query argv', () => {
    expect(lexLines(['let a = "posix"; // "posix"'])[0]!.literals).toEqual(['posix']);
    expect(lexLines(['let a = r#"posix"#;'])[0]!.literals).toEqual(['posix']);
    expect(lexLines(['let a = b"posix";'])[0]!.literals).toEqual(['posix']);
    expect(lexLines(['let a = br#"posix"#;'])[0]!.literals).toEqual(['posix']);
    expect(isDriverQuery(['store', 'config', 'get', 'driver'])).toBe(true);
    expect(isDriverQuery(['store', 'config', 'get'])).toBe(false);
    expect(isDriverQuery(['store', 'config', 'get', 'driver', 'x'])).toBe(true);
    expect(isDriverQuery(['store config get driver'])).toBe(true);
  });
});
