import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  ALLOWED,
  CTX_MAIN,
  ENGINE_FLOOR,
  ENGINE_SRC,
  FLOOR,
  RULES,
  scan,
} from './command-line-writes';

// The command-line write census (task hand-the-command-lines-text-back): every engine source below
// the outermost entry hands its text to the passed-in Output sink, and only the sink's
// implementation (engine/src/stream.rs) and the outermost entry (ctx/src/main.rs) write the
// process's streams directly. Here are the real tree's zero, the floor and named files, the
// plants on seven production files, the allowed files clean, the decoys, the terminal read, the
// Stdio and file or child stdin non-sites, the empty-folder floor, and the disabled-rule plant.

// one source copied into a sandbox tree at its own path, the planted lines put first
function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('command-line-writes-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

describe('the command-line write census: no engine function below the outermost entry writes the streams', () => {
  it('reads zero over the engine sources plus the outermost entry, with a floor of 104 engine files plus ctx main', () => {
    const r = scan(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.files).toEqual(r.scanned);
    expect(r.scanned.filter((f) => f.startsWith(`${ENGINE_SRC}/`)).length).toBeGreaterThanOrEqual(ENGINE_FLOOR);
    expect(r.scanned).toContain(CTX_MAIN);
    expect(r.scanned).toEqual(
      expect.arrayContaining([
        `${ENGINE_SRC}/ctx.rs`,
        `${ENGINE_SRC}/help.rs`,
        `${ENGINE_SRC}/package/verbs.rs`,
        `${ENGINE_SRC}/run.rs`,
        `${ENGINE_SRC}/unit_verbs/task.rs`,
        `${ENGINE_SRC}/store_verbs/wire.rs`,
        `${ENGINE_SRC}/stream.rs`,
        CTX_MAIN,
      ]),
    );
    expect(r.remainder).toEqual([]);
    expect(r.hits).toEqual([]);
  });

  it('allows only the sink implementation and the outermost entry to write the streams', () => {
    expect(ALLOWED).toEqual([`${ENGINE_SRC}/stream.rs`, CTX_MAIN]);
    expect(RULES.map(([kind]) => kind)).toEqual(['stdout-writer', 'write-all', 'print', 'stream-write']);
  });

  it('the walk is the census: an empty folder scans nothing, so the floor reads red', () => {
    const empty = scan(sandbox('command-line-writes-empty'));
    expect(empty.files).toEqual([]);
    expect(empty.scanned).toEqual([]);
    expect(empty.scanned.length).toBeLessThan(FLOOR);
    expect(empty.scanned.filter((f) => f.startsWith(`${ENGINE_SRC}/`)).length).toBeLessThan(ENGINE_FLOOR);
    expect(empty.remainder).toEqual([]);
  });

  it.each([
    ['unit_verbs/task.rs', 'print', 'eprintln!("plant");'],
    ['store_verbs/wire.rs', 'write-all', 'let _ = std::io::stderr().write_all(b"plant");'],
    ['help.rs', 'print', 'println!("plant");'],
    ['package/verbs.rs', 'stdout-writer', 'let _ = ctx_storage::sys::stdout_writer();'],
    ['run.rs', 'print', 'eprint!("plant");'],
    ['data.rs', 'stream-write', 'let _ = std::io::stderr();'],
    ['hooks.rs', 'print', 'dbg!(1);'],
  ] as const)('a direct write planted in %s reads one remainder naming its file, line, and kind', (name, kind, line) => {
    const rel = `${ENGINE_SRC}/${name}`;
    const p = planted(rel, [line]);
    const r = scan(p.root);
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]!.startsWith(`${rel}:1: ${kind}: `)).toBe(true);
    expect(r.remainder[0]).toContain(line);
    expect(r.hits).toEqual([{ kind, file: rel, at: 1, text: line }]);
  });

  it.each([
    [`${ENGINE_SRC}/stream.rs`, 'eprintln!("plant");'],
    [`${ENGINE_SRC}/stream.rs`, 'let _ = std::io::stderr().write_all(b"plant");'],
    [CTX_MAIN, 'eprintln!("plant");'],
    [CTX_MAIN, 'let _ = std::io::stderr().write_all(b"plant");'],
    [CTX_MAIN, 'let _ = ctx_storage::sys::stdout_writer();'],
  ] as const)('the same line planted in the allowed file %s reads clean', (rel, line) => {
    const r = scan(planted(rel, [line]).root);
    expect(r.remainder).toEqual([]);
    expect(r.hits).toEqual([]);
  });

  it.each([
    ['a line comment', '// eprintln!("plant");'],
    ['a trailing comment', 'let ok = true; // std::io::stderr().write_all(b"plant");'],
    ['a block comment', '/* eprintln!("plant"); */'],
    ['a nested block comment', '/* outer /* eprintln!("plant") */ inner */'],
    ['a plain string', 'let s = "eprintln!(\\"plant\\");";'],
    ['a byte string', 'let s = b"std::io::stderr().write_all(b\\"plant\\");";'],
    ['a raw string', 'let s = r#"eprintln!("plant");"#;'],
    ['a byte raw string', 'let s = br#"std::io::stderr();"#;'],
    ['a char literal', "let c = 's'; let t = \"dbg!(1);\";"],
    ['identifiers', 'let printer = 1; let stdout_line = 2; let stderr_note = 3;'],
    ['a lifetime', "let x: &'a str = \"eprintln!(\\\"plant\\\");\";"],
  ] as const)('a decoy in %s adds no remainder', (_name, line) => {
    expect(scan(planted(`${ENGINE_SRC}/help.rs`, [line]).root).remainder).toEqual([]);
  });

  it('a lifetime stays code, so a direct write after one still reads red', () => {
    const line = "fn take<'a>(x: &'a str) { eprintln!(\"{}\", x); }";
    const rest = scan(planted(`${ENGINE_SRC}/help.rs`, [line]).root).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${ENGINE_SRC}/help.rs:1: print: `)).toBe(true);
  });

  it('a multi-line block comment hides its body and no site after it', () => {
    const p = planted(`${ENGINE_SRC}/help.rs`, [
      '/*',
      'eprintln!("plant");',
      '"',
      '*/',
      'eprintln!("real");',
    ]);
    const rest = scan(p.root).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${ENGINE_SRC}/help.rs:5: print: `)).toBe(true);
    expect(rest[0]).toContain('eprintln!("real")');
  });

  it('a string continued with a trailing backslash closes on the next line and hides no site after it', () => {
    const p = planted(`${ENGINE_SRC}/help.rs`, [
      'let s = "abc\\',
      '"; eprintln!("real");',
    ]);
    const rest = scan(p.root).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${ENGINE_SRC}/help.rs:2: print: `)).toBe(true);
  });

  it('a multi-line raw string hides its body and no site after it', () => {
    const p = planted(`${ENGINE_SRC}/help.rs`, [
      'let s = r#"',
      'eprintln!("plant");',
      '"#;',
      'eprintln!("real");',
    ]);
    const rest = scan(p.root).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${ENGINE_SRC}/help.rs:4: print: `)).toBe(true);
  });

  it('a direct write in a cfg(test) module adds no remainder, braces balanced through nested blocks', () => {
    const p = planted(`${ENGINE_SRC}/unit_verbs/task.rs`, [
      '#[cfg(test)]',
      'mod more {',
      '    fn plant() {',
      '        if true { eprintln!("plant"); }',
      '    }',
      '}',
    ]);
    expect(scan(p.root).remainder).toEqual([]);
  });

  it('a direct write in a one-line cfg(test) module adds no remainder', () => {
    const p = planted(`${ENGINE_SRC}/unit_verbs/task.rs`, [
      '#[cfg(test)] mod more { fn plant() { std::io::stderr().write_all(b"plant"); } }',
    ]);
    expect(scan(p.root).remainder).toEqual([]);
  });

  it('the terminal read in config/answer.rs stays clean, and the real file keeps it', () => {
    const rel = `${ENGINE_SRC}/config/answer.rs`;
    const source = readFileSync(join(ROOT, rel), 'utf8');
    expect(source).toContain('std::io::stderr().is_terminal()');
    expect(scan(ROOT).hits.filter((h) => h.file === rel)).toEqual([]);
    expect(scan(planted(rel, ['let tty = std::io::stderr().is_terminal();']).root).remainder).toEqual([]);
  });

  it.each([
    ['a Stdio inherit stdout builder', 'let c = Command::new("ctx").stdout(Stdio::inherit()).stderr(Stdio::inherit());'],
    ['a Stdio piped builder', 'c.stdout(Stdio::piped()).stderr(Stdio::null());'],
    ['a Stdio from file builder', 'c.stdout(Stdio::from(of)).stderr(Stdio::from(ef));'],
    ['a file write_all', 'let _ = f.write_all(&body);'],
    ['a child stdin write_all', 'let _ = child.stdin.write_all(&input);'],
    ['a File write_all chain', 'File::create(path)?.write_all(b"x");'],
    ['a stdout and stderr field named without a call', 'let stdout = out.stdout; let stderr = out.stderr;'],
  ] as const)('%s adds no remainder', (_name, line) => {
    expect(scan(planted(`${ENGINE_SRC}/help.rs`, [line]).root).remainder).toEqual([]);
  });

  it('a disabled rule misses the planted write, so the rule is the detector', () => {
    const p = planted(`${ENGINE_SRC}/help.rs`, ['eprintln!("plant");']);
    expect(scan(p.root).remainder).toHaveLength(1);
    const withoutPrint = RULES.map(([kind]) => kind).filter((kind) => kind !== 'print');
    expect(scan(p.root, withoutPrint).remainder).toEqual([]);
  });
});
