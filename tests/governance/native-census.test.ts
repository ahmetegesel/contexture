import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { type Census, childReach, codeLines, fixtureRustFiles, HELPERS, readTable, rustFiles, scan, sourceKey, TABLE } from './rust-lines';


// The native censuses, the Rust counterparts of the shell censuses that read the storage core's
// retired sh files: every write primitive of the native code stands on the table under its
// class (the durable write census's counterpart), every literal naming the record roots or the
// lock layout stands on an owner row (the drawer literal census's), and every process launch is
// named with its reason, no launch starting sh, bash, or awk but the driver script fallback and
// an extension's own part in today's launch forms (a module part hook by sh, a package hook, a
// point hook, or a search verb by sh when it is not executable, a filter by awk -f), and every
// launch reaches the start's child state (entry::child), directly or through the function that
// starts it.
const rows = readTable(join(ROOT, TABLE));
const WRITE_CLASSES = ['backups', 'cache', 'config', 'helper', 'laws', 'lock', 'overlay', 'scratch', 'stdio', 'store', 'tmp-fallback'];
const LAUNCH_CLASSES = ['command', 'driver', 'extension', 'resolver', 'shell', 'tool'];

const WRITES = 'base/crates/storage/src/posix/write.rs';
const MOVER = 'base/crates/storage/src/mover.rs';
const RESOLVER = 'base/crates/storage/src/resolver/mod.rs';
const SYS = 'base/crates/storage/src/sys.rs';
const PACKAGE = 'base/crates/engine/src/package/mod.rs';
const AUTHORING = 'base/crates/engine/src/package/authoring.rs';
const SEARCH = 'base/crates/engine/src/search.rs';
const UNIT_VERBS = 'base/crates/engine/src/unit_verbs/wire.rs';
const UNIT_RECORD = 'base/crates/engine/src/unit_verbs/record.rs';

// one source copied into a sandbox tree at its own path, the planted lines put first, ahead of
// the source's unit test module
function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('native-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const plantedRemainder = (census: Census, rel: string, lines: readonly string[]): string[] => {
  const p = planted(rel, lines);
  return scan(p.root, census, rows, [p.file]).remainder;
};

describe.concurrent('the native write census: every write of the native code is classed', () => {
  it('[the-record-r10] every write primitive and every helper call in the crates\' sources stands on one table row, the flagged count the rows\' count, no row dead', () => {
    const r = scan(ROOT, 'write', rows);
    expect(r.files).toBeGreaterThanOrEqual(20);
    expect(r.remainder.join('\n')).toBe('');
    expect(r.dead.join('\n')).toBe('');
    expect(r.flagged.length).toBe(rows.filter((x) => x.census === 'write').length);
    expect(r.flagged.length).toBeGreaterThan(100);
    expect([...new Set(r.flagged.map((l) => l.cls))].sort()).toEqual(WRITE_CLASSES);
  });

  it('[the-record-r10] a helper row stands in a helper\'s own body, and every other row outside one', () => {
    const r = scan(ROOT, 'write', rows);
    expect(r.flagged.filter((l) => (l.cls === 'helper') !== HELPERS.includes(l.fn)).map((l) => `${l.file}:${l.at} ${l.fn}`)).toEqual([]);
  });

  it('[the-record-r10] a row no line holds reads dead, and a second row for a line held once reads dead', () => {
    const extra = [
      { census: 'write' as const, cls: 'store', file: WRITES, why: 'a line no file holds', text: 'fs::remove_dir_all(path_of(&gone)).ok();' },
      rows.find((x) => x.census === 'write' && x.file === WRITES && x.text.startsWith('let ok = crate::sys::replace('))!,
    ];
    const r = scan(ROOT, 'write', [...rows, ...extra]);
    expect(r.remainder).toEqual([]);
    expect(r.dead.sort()).toEqual([`DEAD write ${WRITES}: fs::remove_dir_all(path_of(&gone)).ok();`, `DEAD write ${WRITES}: let ok = crate::sys::replace(&tmp, &path).is_ok();`]);
  });

  it('[the-record-r10] an empty census flags nothing, so the floors of the census case read red', () => {
    const r = scan(ROOT, 'write', rows, []);
    expect([r.flagged.length, r.remainder.length]).toEqual([0, 0]);
  });

  it.each([
    ['an fs write', 'fn plant(p: &[u8]) { let _ = std::fs::write(path_of(p), b"x"); }'],
    ['a file create', 'fn plant(p: &[u8]) { let _ = File::create(path_of(p)); }'],
    ['an open for writing', 'fn plant(p: &[u8]) { let _ = std::fs::OpenOptions::new().append(true).open(path_of(p)); }'],
    ['a rename', 'fn plant(a: &[u8], b: &[u8]) { let _ = fs::rename(path_of(a), path_of(b)); }'],
    ['a tree removal', 'fn plant(p: &[u8]) { let _ = std::fs::remove_dir_all(path_of(p)); }'],
    ['a mode change', 'fn plant(p: &[u8], m: std::fs::Permissions) { let _ = std::fs::set_permissions(path_of(p), m); }'],
    ['a link', 'fn plant(a: &[u8], b: &[u8]) { let _ = std::fs::hard_link(path_of(a), path_of(b)); }'],
    ['a helper call', 'fn plant(p: &[u8]) { crate::sys::remove_tree(p); }'],
    ['a helper call without its path', 'fn plant(p: &[u8]) { mkdir_p(p); }'],
    ['a move helper\'s state write', 'fn plant(p: &[u8]) { write_file(p, b"x"); }'],
    ['an fs write called bare after a use import', 'fn plant(a: &[u8], b: &[u8]) { let _ = rename(path_of(a), path_of(b)); }'],
    ['an open file\'s mode change', 'fn plant(f: &File, m: std::fs::Permissions) { let _ = f.set_permissions(m); }'],
    ['an open file\'s truncation', 'fn plant(f: &File) { let _ = f.set_len(0); }'],
    ['an exclusive create', 'fn plant(p: &[u8]) { let _ = std::fs::File::create_new(path_of(p)); }'],
    ['a declared C entry that writes', 'extern "C" { fn unlink(p: *const u8) -> i32; }'],
  ])('[the-record-r10] %s planted in a source reads one remainder', (_name, line) => {
    const rest = plantedRemainder('write', WRITES, [line]);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['a read', 'fn plant(p: &[u8]) -> Vec<u8> { std::fs::read(path_of(p)).unwrap_or_default() }'],
    ['a comment naming a write', '// std::fs::write(path_of(p), b"x")'],
    ['a method of another name', 'fn plant(v: &mut Vec<u8>) { v.write_all_bytes(); }'],
    ['a writer\'s write', 'fn plant(w: &mut Vec<u8>) { let _ = w.write(b"x"); }'],
    ['a formatted write', 'fn plant(o: &mut Vec<u8>) { let _ = write!(o, "x"); }'],
    ['a stream copy', 'fn plant(a: &mut File, b: &mut File) { let _ = std::io::copy(a, b); }'],
  ])('[the-record-r10] %s adds no remainder', (_name, line) => {
    expect(plantedRemainder('write', WRITES, [line])).toEqual([]);
  });

  it('[the-record-r10] a write inside a unit test module adds no remainder', () => {
    const p = planted(WRITES, []);
    appendFileSync(p.file, '#[cfg(test)]\nmod more {\n    fn plant() { let _ = std::fs::write("x", b"x"); }\n}\n');
    expect(scan(p.root, 'write', rows, [p.file]).remainder).toEqual([]);
  });

  it.each([
    ['write', 'fn plant(p: &[u8]) { let _ = std::fs::write(path_of(p), b"x"); }'],
    ['literal', 'fn plant(ws: &[u8]) -> Vec<u8> { q(&[ws, b"/.contexture/units"]) }'],
    ['launch', 'fn plant() { let _ = Command::new("sh").status(); }'],
  ] as const)('[the-record-r10] a %s after a source\'s closing unit test module reads one remainder', (census, line) => {
    const p = planted(MOVER, []);
    appendFileSync(p.file, `${line}\n`);
    const rest = scan(p.root, census, rows, [p.file]).remainder;
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });
});

describe.concurrent('the native drawer literal census: the lock layout and the record roots live on owner lines', () => {
  it('[the-record-r10] every literal naming a lock folder, a lock, the storage moving marker, or a record root stands on an owner row', () => {
    // the shipped crates and the suite's fixture driver, whose part carries the same layout
    const files = [...rustFiles(ROOT), ...fixtureRustFiles(ROOT)];
    const r = scan(ROOT, 'literal', rows, files);
    expect(r.remainder.join('\n')).toBe('');
    expect(r.dead.join('\n')).toBe('');
    expect(r.flagged.length).toBe(rows.filter((x) => x.census === 'literal').length);
    expect(r.flagged.length).toBeGreaterThanOrEqual(10);
    expect([...new Set(r.flagged.filter((l) => l.file.startsWith('tests/fixtures/')).map((l) => l.file))].sort()).toEqual([
      'tests/fixtures/storage-fixture/rust/src/driver/mod.rs',
      'tests/fixtures/storage-fixture/rust/src/driver/read.rs',
      'tests/fixtures/storage-fixture/rust/src/driver/sweep.rs',
      'tests/fixtures/storage-fixture/rust/src/driver/write.rs',
    ]);
  });

  it.each([
    ['a record root', 'fn plant(ws: &[u8]) -> Vec<u8> { q(&[ws, b"/.contexture/units/u/state"]) }'],
    ['the deprecated record root', 'fn plant(ws: &[u8]) -> Vec<u8> { q(&[ws, b"/.contexture/sessions"]) }'],
    ['a lock folder', 'fn plant(ws: &[u8]) -> Vec<u8> { q(&[ws, b"/.contexture/tmp/locks/unit"]) }'],
    ['a lock name', 'fn plant(ws: &[u8]) -> Vec<u8> { q(&[ws, b"/x/store-docs.lock"]) }'],
    ['the marker', 'fn plant(ws: &[u8]) -> Vec<u8> { q(&[ws, b"/x/storage-moving"]) }'],
  ])('[the-record-r10] %s planted in a source reads one remainder', (_name, line) => {
    const rest = plantedRemainder('literal', MOVER, [line]);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });

  it('[the-record-r10] prose naming a lock adds no remainder', () => {
    expect(plantedRemainder('literal', MOVER, ['fn plant() -> &\'static [u8] { b"cannot make the storage layer\'s lock folder" }'])).toEqual([]);
  });
});

describe.concurrent('the native process launch census: every program the native code starts is named', () => {
  it('every launch stands on a row naming what it starts, and only the driver script fallback and an extension part start a shell', () => {
    const r = scan(ROOT, 'launch', rows);
    expect(r.remainder.join('\n')).toBe('');
    expect(r.dead.join('\n')).toBe('');
    expect(r.flagged.length).toBe(rows.filter((x) => x.census === 'launch').length);
    expect([...new Set(r.flagged.map((l) => l.cls))].sort()).toEqual(LAUNCH_CLASSES);
    expect([...new Set(r.flagged.filter((l) => /\b(?:sh|bash|awk)\b/.test(l.text)).map((l) => `${l.file} ${l.cls}`))].sort()).toEqual([`${PACKAGE} extension`, `${SEARCH} extension`, `${RESOLVER} shell`].sort());
    expect([...new Set(r.flagged.filter((l) => l.cls === 'shell').map((l) => l.fn))].sort()).toEqual(['command', 'exec']);
  });

  it.each([
    ['an awk', 'fn plant() { let _ = Command::new("awk").status(); }'],
    ['a shell', 'fn plant() { let _ = std::process::Command::new("sh").arg("-c").arg("true").output(); }'],
    ['a spawn', 'fn plant(c: &mut Command) { let _ = c.spawn(); }'],
    ['a system extern', 'extern "C" { fn system(cmd: *const u8) -> i32; }'],
    ['a fork extern', 'extern "C" { fn fork() -> i32; }'],
    ['a spawn through the Command path', 'fn plant(c: &mut Command) { let _ = Command::spawn(c); }'],
  ])('%s planted in a source reads one remainder', (_name, line) => {
    const rest = plantedRemainder('launch', RESOLVER, [line]);
    expect(rest).toHaveLength(1);
    expect(rest[0]).toContain(line);
  });

  it('[the-engine-r6] every launch reaches entry::child: its function applies the start\'s child state or calls one that does, or, when it only builds the command or only starts one it was handed, every caller does', () => {
    const r = scan(ROOT, 'launch', rows);
    expect(r.flagged.length).toBeGreaterThan(20);
    expect(childReach(ROOT, r.flagged)).toEqual([]);
  });

  it.each([
    ['a launch in a function that applies no child state', ['fn plant_bare() { let _ = Command::new("x").status(); }']],
    ['a builder whose caller starts it without the child state', ['fn plant_make() -> Command { Command::new("x") }', 'fn plant_use() { let _ = plant_make().status(); }']],
    ['a command\'s own spawn in a function that applies no child state', ['fn plant_spawn() { let _ = Command::new("x").spawn(); }']],
    ['a launch beside a thread of std, whose spawn is no start of ours', ['fn plant_thread() { std::thread::spawn(|| ()); let _ = Command::new("x").output(); }']],
    ['a launch that starts its own command, called by a function that reaches the child state elsewhere', ['fn plant_reached() { let mut c = Command::new("y"); crate::entry::child(&mut c); plant_starts(); }', 'fn plant_starts() { let mut c = Command::new("x"); let _ = c.output(); }']],
  ])('[the-engine-r6] %s reads red', (_name, lines) => {
    const p = planted(RESOLVER, lines);
    const flagged = scan(p.root, 'launch', rows, [p.file]).flagged;
    const missed = childReach(p.root, flagged, [p.file]);
    expect(missed.length).toBeGreaterThanOrEqual(1);
    expect(missed.every((m) => m.includes('plant_'))).toBe(true);
  });

  it('[the-engine-r6] null check: a planted launch in a function that applies the child state reaches it', () => {
    const p = planted(RESOLVER, ['fn plant_ok() { let mut c = Command::new("x"); crate::entry::child(&mut c); let _ = c.status(); }']);
    expect(childReach(p.root, scan(p.root, 'launch', rows, [p.file]).flagged, [p.file])).toEqual([]);
  });

  // a literal naming a shell or awk, by its name or by a path ending in it: what a launch could
  // start by a path the PATH never resolves, which the failing shell shims cannot see
  const SHELLISH = /^(?:\S*\/)?(?:sh|bash|dash|zsh|ksh|awk|gawk|mawk|nawk)$/;
  const shellLines = (root: string, files: readonly string[] = rustFiles(root)) =>
    files.flatMap((f) => codeLines(root, f)).filter((l) => [...l.text.matchAll(/b?"((?:[^"\\]|\\.)*)"/g)].some((m) => SHELLISH.test(m[1]!)));
  // the lines that name a POSIX tool or a language selector rather than start one: sys::which
  // reads the name and finds it at the Git for Windows root or on PATH, a launch of the result
  // stands on the rows above, and extension new compares --lang against the shell's name
  const NON_LAUNCH: readonly [file: string, text: string, why: string][] = [
    [SYS, 'const POSIX_TOOLS: &[&[u8]] = &[b"sh", b"bash", b"awk", b"gawk", b"sed", b"env"];', 'the tools a script part may name, resolved by sys::which'],
    [SYS, 'Err(b"sh".to_vec())', 'the name a script with no #! line answers when the host lacks sh'],
    [SYS, 'let Some(f) = which(b"sh") else {', 'the sh fallback a script with no #! line is read by'],
    [SYS, 'return Err(b"sh".to_vec());', 'the name a script with no #! line answers when the host lacks sh'],
    [RESOLVER, 'let Some(sh) = crate::sys::which(b"sh") else {', 'the driver script fallback, sh found through the host'],
    [RESOLVER, 'return Err(b"sh".to_vec());', 'the name the driver script fallback answers when the host lacks sh'],
    [PACKAGE, 'let f = ctx_storage::sys::which(b"sh")?;', 'the sh a package part run by a shell script names, found through the host'],
    [PACKAGE, '_ => Err(b"sh".to_vec()),', 'the name a part answers when the host lacks sh'],
    [AUTHORING, '} else if lang == b"sh" {', 'the --lang language selector, not a shell launch'],
  ];
  const ALLOWED = new Set(NON_LAUNCH.map(([file, text]) => `${file}\n${text}`));
  const shellLiterals = (root: string, files?: readonly string[]): string[] =>
    shellLines(root, files)
      .filter((l) => !rows.some((r) => r.census === 'launch' && (r.cls === 'extension' || r.cls === 'shell') && r.file === l.file && r.text === l.text))
      .filter((l) => !ALLOWED.has(`${l.file}\n${l.text}`))
      .map((l) => `${l.file}:${l.at}: ${l.text}`);

  it('[the-engine-r6] every literal naming a shell or awk, by name or by path, stands on a listed launch or a listed non-launch use, so no other line can start one by a computed path', () => {
    expect([...new Set(shellLines(ROOT).map((l) => l.file))].sort()).toEqual([AUTHORING, PACKAGE, RESOLVER, SEARCH, SYS].sort());
    expect(shellLiterals(ROOT)).toEqual([]);
  });

  it.each([
    ['a shell path held in a constant', 'const SHELL: &str = "/bin/' + 'sh";'],
    ['an awk path in bytes', 'fn plant() -> &\'static [u8] { b"/usr/bin/awk" }'],
    ['a shell by its name', 'fn plant() -> &\'static str { "bash" }'],
  ])('[the-engine-r6] %s planted in a source reads one remainder', (_name, line) => {
    const p = planted(RESOLVER, [line]);
    expect(shellLiterals(p.root, [p.file])).toHaveLength(1);
  });

  it('[the-engine-r6] prose naming a shell adds no remainder', () => {
    const p = planted(RESOLVER, ['fn plant() -> &\'static [u8] { b"run by sh as the shell ran it" }']);
    expect(shellLiterals(p.root, [p.file])).toEqual([]);
  });

  it('a line copied from a listed launch reads one remainder, since a row allows one line', () => {
    const line = rows.find((x) => x.census === 'launch' && x.cls === 'shell' && x.text.startsWith('let mut c'))!.text;
    const rest = plantedRemainder('launch', RESOLVER, [line]);
    expect(rest).toHaveLength(1);
  });
});

describe('the native census table', () => {
  it('names a known census, a known class, a reason, and a line on every row', () => {
    const classes: Record<string, string[]> = { write: WRITE_CLASSES, literal: ['owner'], launch: LAUNCH_CLASSES };
    for (const r of rows) {
      expect(classes[r.census], `${r.census} ${r.file}`).toContain(r.cls);
      expect(r.why.length, `${r.file}: ${r.text}`).toBeGreaterThan(10);
      expect(r.text.length).toBeGreaterThan(0);
    }
    expect(rustFiles(ROOT).map((f) => sourceKey(ROOT, f))).toContain(WRITES);
  });

});
