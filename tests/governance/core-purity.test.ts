import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  ABOVE,
  CORE_MANIFEST,
  fixturePaths,
  goldenPaths,
  manifest,
  manifests,
  problems,
  SRC,
  TESTS,
  TEST_KINDS,
  type Kind,
  scan,
} from './core-purity';

// The purity census of the pure core (finding AMENDED_AFTER_THE_GROUND_PASS, task
// hold-the-core-pure-by-a-check): the reader is core-purity.ts, its rules and their reach in its
// header. Here are the tree's zero, the plants of every kind, the decoys that read silent, the
// tests folder's two edges, the manifests' direction, and the embedded golden table against the
// fixture folder it stands for.

// one source copied into a sandbox tree at its own path, the planted lines put first
function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('core-purity-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (kind: Kind, line: string, folder = SRC): string[] => {
  const p = planted(join(folder, 'tasks.rs'), [line]);
  return scan(p.root, folder, [kind]).remainder;
};

describe('the core purity census: the pure core decides and answers, and touches nothing', () => {
  it('reads zero over the core\'s sources: no edge read, no write, no exit, no start, no signal, no state, no foreign crate', () => {
    const r = scan(ROOT, SRC);
    expect(r.scanned.length).toBeGreaterThanOrEqual(7);
    expect(r.scanned).toEqual(expect.arrayContaining([`${SRC}/contract.rs`, `${SRC}/model.rs`, `${SRC}/tasks.rs`, `${SRC}/bootstrap.rs`]));
    expect(r.remainder.join('\n')).toBe('');
    expect(r.hits).toEqual([]);
  });

  it('reads zero over the core\'s tests: no program started, no file read or written', () => {
    const r = scan(ROOT, TESTS, TEST_KINDS);
    expect(r.scanned.length).toBeGreaterThanOrEqual(3);
    expect(r.scanned).toEqual(expect.arrayContaining([`${TESTS}/bootstrap.rs`, `${TESTS}/golden.rs`, `${TESTS}/tasks.rs`]));
    expect(r.remainder.join('\n')).toBe('');
    expect(r.hits).toEqual([]);
  });

  it('the walk is the census: an absent folder scans nothing, so the floors above read red', () => {
    const dir = sandbox('core-purity-empty');
    expect(scan(dir, SRC).scanned).toEqual([]);
    expect(scan(dir, TESTS, TEST_KINDS).scanned).toEqual([]);
  });

  it.each([
    ['env', 'let home = std::env::var_os("HOME");'],
    ['clock', 'let now = std::time::SystemTime::now();'],
    ['pid', 'let pid = std::process::id();'],
    ['folder', 'let dir = std::env::current_dir();'],
    ['exe', 'let exe = std::env::current_exe();'],
    ['stdin', 'let input = std::io::stdin();'],
    ['stream', 'println!("{}", 1);'],
    ['file', 'let bytes = std::fs::read(path).unwrap_or_default();'],
    ['exit', 'std::process::exit(2);'],
    ['spawn', 'let mut c = std::process::Command::new("sh");'],
    ['signal', 'signal(2, 0);'],
    ['static', 'static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);'],
    ['foreign', 'use ctx_loop::run;'],
  ] as const)('a planted %s line in a source reads one remainder naming its file and line', (kind, line) => {
    const rest = red(kind, line);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/tasks.rs:1: `)).toBe(true);
    expect(rest[0]).toContain(line.trim());
  });

  it.each([
    ['env', 'let arg = std::env::args_os().next();'],
    ['env', 'let tmp = std::env::temp_dir();'],
    ['env', 'let tmp = temp_dir();'],
    ['folder', 'let p = std::path::absolute("x");'],
    ['stream', 'dbg!(1);'],
    ['file', 'let here = std::path::Path::new("x").exists();'],
    ['signal', 'sigwait(&set);'],
  ] as const)('the sharpened %s form reads one remainder', (kind, line) => {
    const rest = red(kind, line);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/tasks.rs:1: `)).toBe(true);
  });

  it.each([
    ['a condition variable', 'static CV: std::sync::Condvar = std::sync::Condvar::new();'],
    ['a barrier', 'static B: std::sync::Barrier = std::sync::Barrier::new(1);'],
  ] as const)('a static holding %s reads one remainder', (_name, line) => {
    const rest = red('static', line);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/tasks.rs:1: `)).toBe(true);
  });

  it.each([
    ['a comment', 'pid', '// let pid = std::process::id();'],
    ['a trailing comment', 'env', 'let ok = true; // std::env::var_os("HOME")'],
    ['a block comment', 'pid', '/* let pid = std::process::id(); */'],
    ['a nested block comment', 'env', '/* outer /* std::env::var_os("HOME") */ inner */'],
    ['a string', 'env', 'let s = "std::env::var_os(\\"HOME\\")";'],
    ['a raw string', 'pid', 'let s = r#"std::process::id()"#;'],
    ['a byte raw string', 'env', 'let s = br#"std::env::var_os("HOME")"#;'],
    ['a char literal', 'pid', "let c = 's'; let t = \"std::process::id\";"],
  ] as const)('a decoy in %s adds no remainder', (_name, kind, line) => {
    expect(red(kind, line)).toEqual([]);
  });

  it('a quote inside a block comment hides no site on the same line', () => {
    const rest = red('env', '/* an odd " quote */ let home = std::env::var_os("HOME");');
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain('let home = std::env::var_os');
  });

  it('the absolute ::std:: spelling of a file read reads one remainder', () => {
    const rest = red('file', 'let x = ::std::fs::read("x");');
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain('::std::fs::read');
  });

  it('an aliased import and its call read one remainder at the import', () => {
    const p = planted(`${SRC}/tasks.rs`, ['use std::fs as f;', 'let x = f::read("x");']);
    const rest = scan(p.root, SRC, ['file']).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/tasks.rs:1: `)).toBe(true);
    expect(rest[0]).toContain('use std::fs as f');
  });

  it('an aliased process type reads one remainder', () => {
    const rest = red('spawn', 'use std::process::Command as C;');
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain('use std::process::Command as C');
  });

  it('an aliased environment value reads one remainder', () => {
    const rest = red('env', 'let f = std::env::var; f("HOME");');
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain('let f = std::env::var');
  });

  it.each([
    ['stdin', 'use std::io as i;'],
    ['clock', 'use std::time as t;'],
    ['file', 'use std::os as o;'],
  ] as const)('a bare %s root import reads one remainder', (kind, line) => {
    const rest = red(kind, line);
    expect(rest).toHaveLength(1);
  });

  it.each([
    ['a comment', '// use std::fs as f;'],
    ['a string', 'let s = "use std::fs as f;";'],
  ] as const)('a decoy naming a sensitive root in %s adds no remainder', (_name, line) => {
    expect(red('file', line)).toEqual([]);
  });

  it('a harmless std root naming adds no remainder', () => {
    const p = planted(`${SRC}/tasks.rs`, ['use std::collections::BTreeMap;', 'let m = std::path::Path::new("x");']);
    expect(scan(p.root, SRC).remainder).toEqual([]);
  });

  it('a multi-line block comment hides its body and no site after it', () => {
    const p = planted(`${SRC}/tasks.rs`, ['/*', 'let pid = std::process::id();', '"', '*/', 'let home = std::env::var_os("HOME");']);
    const rest = scan(p.root, SRC, ['env', 'pid']).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain('std::env::var_os');
  });

  it('a string continued with a trailing backslash closes on the next line and hides no site after it', () => {
    const p = planted(`${SRC}/tasks.rs`, ['let s = "abc\\', '"; let pid = std::process::id();']);
    const rest = scan(p.root, SRC, ['pid']).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${SRC}/tasks.rs:2: `)).toBe(true);
    expect(rest[0]).toContain('std::process::id');
  });

  it('a decoy in a unit test module adds no remainder', () => {
    const p = planted(`${SRC}/tasks.rs`, []);
    appendFileSync(p.file, '#[cfg(test)]\nmod more {\n    fn plant() { let _ = std::process::id(); }\n}\n');
    expect(scan(p.root, SRC).remainder).toEqual([]);
  });

  it('a decoy in a one-line unit test module adds no remainder', () => {
    const p = planted(`${SRC}/tasks.rs`, ['#[cfg(test)] mod more { fn plant() { let _ = std::process::id(); } }']);
    expect(scan(p.root, SRC).remainder).toEqual([]);
  });

  it.each([
    ['spawn', 'let mut c = std::process::Command::new("ctx");'],
    ['file', 'let bytes = std::fs::read("x").unwrap_or_default();'],
  ] as const)('a planted %s line in the core\'s tests reads one remainder', (kind, line) => {
    const rest = red(kind, line, TESTS);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${TESTS}/tasks.rs:1: `)).toBe(true);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['a comment', 'spawn', '// Command::new("ctx")'],
    ['a string', 'file', 'let s = "std::fs::read";'],
  ] as const)('a decoy in %s in the core\'s tests adds no remainder', (_name, kind, line) => {
    expect(red(kind, line, TESTS)).toEqual([]);
  });

  it('the manifests hold the direction: the core declares no dependency, and the storage, the loop, the record, and the engine stand above it', () => {
    expect(problems(ROOT)).toEqual([]);
    const core = manifest(ROOT, CORE_MANIFEST);
    expect(core.name).toBe('ctx-core');
    expect(core.deps).toEqual([]);
    const holders = manifests(ROOT)
      .filter((m) => m.deps.some((d) => d.name === 'ctx-core'))
      .map((m) => m.name)
      .sort();
    expect(holders).toEqual(ABOVE);
  });

  it.each(['ctx-loop', 'ctx-engine', 'ctx'])('a %s dependency planted in the core\'s manifest reads red, naming the crate the core would reach', (dep) => {
    const root = sandbox('core-purity-manifest');
    const file = join(root, CORE_MANIFEST);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, `[dependencies]\n${dep} = { path = "../${dep}" }\n${readFileSync(join(ROOT, CORE_MANIFEST), 'utf8')}`);
    const found = problems(root);
    expect(found).toContain(`the core's manifest declares ${dep}`);
    expect(found).toContain(`the core reaches ${dep}`);
  });

  it('the golden table embeds every fixture file the legacy folder holds, so a compile-time read loses no case', () => {
    expect(goldenPaths(ROOT)).toEqual(fixturePaths(ROOT));
    expect(goldenPaths(ROOT).filter((f) => f.startsWith('golden/'))).toHaveLength(23);
    expect(goldenPaths(ROOT).filter((f) => f.startsWith('units/'))).toHaveLength(8);
  });
});
