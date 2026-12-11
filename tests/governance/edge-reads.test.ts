import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { codeLines, sourceKey, type RustLine } from './rust-lines';
import { walk } from './walk';

// The edge census over the unit, lane, rhythm, store, and configuration verb folders: the four
// reads a verb may not make for itself, the clock, the process id (a name or a slug's source), the
// environment (a verb's own gate, never the read only flag), and the configuration file or a
// schema, stand only on the exact rows below. A comment line, a trailing comment, a string or char
// literal, and a #[cfg(test)] module carry no site; a folder that scans nothing reads red.

const FOLDERS = [
  'base/crates/engine/src/unit_verbs',
  'base/crates/engine/src/lane_verbs',
  'base/crates/engine/src/rhythm_verbs',
  'base/crates/engine/src/store_verbs',
  'base/crates/engine/src/config',
];

type Kind = 'clock' | 'pid' | 'env' | 'config';

// the files left as they are, each with the command it answers
const FILES: readonly [file: string, why: string][] = [
  [
    'base/crates/engine/src/unit_verbs/migrate.rs',
    'the command left as it is, task separate-transfer-and-the-sweeps: the sweep backup stamps its day and pid, its held child waits on a clock read, and the sweep reads the roots CTX_STORE_ROOT and CTX_SCRATCH_ROOT; its own sites are scanned apart below, so the exclusion cannot outlive them',
  ],
];

type Allow = { kind: Kind; file: string; text: string; why: string };

// every site a rule flags on the tree, exact by file and line text: the edge reaches inside the
// scan, the configuration's schema and hook readers, the gates the verbs answer under, and the
// configuration writer's lock and stage pids
const ALLOW: readonly Allow[] = [
  { kind: 'pid', file: 'base/crates/engine/src/config/writer.rs', text: 'ctx_storage::lockdir::release(&l, std::process::id().to_string().as_bytes());', why: 'the locked writer releases its lock under the holder pid, never an id or a slug; the configuration task owns the writer' },
  { kind: 'pid', file: 'base/crates/engine/src/config/writer.rs', text: 'let pid = std::process::id().to_string();', why: 'the locked writer names its lock holder and stage with the pid, never an id or a slug; the configuration task owns the writer' },
  { kind: 'env', file: 'base/crates/engine/src/unit_verbs/search.rs', text: 'let fanout = std::env::var_os("CTX_SEARCH_FANOUT")', why: 'the search fan-out marker, a gate the verb answers under, not the read only flag' },
  { kind: 'env', file: 'base/crates/engine/src/store_verbs/search.rs', text: 'let fanout = !ctx_storage::sys::env_bytes("CTX_SEARCH_FANOUT").is_empty();', why: 'the search fan-out marker, a gate the verb answers under, not the read only flag' },
  { kind: 'env', file: 'base/crates/engine/src/store_verbs/declaration.rs', text: 'let gate = ctx_storage::sys::env_bytes("CTX_EXTENSION_INSTALL");', why: 'the private _store door answers the extension installer alone: its gate, not the read only flag' },
  { kind: 'env', file: 'base/crates/engine/src/store_verbs/declaration.rs', text: 'let gate = ctx_storage::sys::env_bytes("CTX_EXTENSION_INSTALL");', why: 'the private _store door answers the extension uninstaller alone: its gate, not the read only flag' },
  { kind: 'env', file: 'base/crates/engine/src/config/answer.rs', text: 'let seam = env_bytes("CTX_PACKAGE_TTY");', why: 'the package question\'s terminal seam, the extension installer left as it is' },
  { kind: 'env', file: 'base/crates/engine/src/config/storage.rs', text: 'let given = env_bytes("CTX_STORE_RESOLVER");', why: 'the store config hook finds the storage core it asks, the hook\'s own identity' },
  { kind: 'env', file: 'base/crates/engine/src/config/storage.rs', text: 'for (k, _) in std::env::vars_os() {', why: 'the store config hook strips CTX_STORAGE_ variables from its child, a read of the caller\'s environment it must not pass on' },
  { kind: 'config', file: 'base/crates/engine/src/store_verbs/declaration.rs', text: 'let inputs = crate::inputs::gather(&drawer.root, &drawer.dir);', why: 'the private _store door\'s edge, one of the five sites the value is built at' },
  { kind: 'config', file: 'base/crates/engine/src/config/assembly.rs', text: 'let inputs = crate::inputs::gather(&root_dir(&ctx), &ctx);', why: 'the untouched owner config path of ctx run config and ctx search config, left as it is' },
  { kind: 'config', file: 'base/crates/engine/src/config/assembly.rs', text: 'Some(f) => schema::parse_file(&f, lbl)?,', why: 'a schema file, the configuration assembly\'s own: the Config value never carries the schemas' },
  { kind: 'config', file: 'base/crates/engine/src/config/assembly.rs', text: 'for k in schema::parse_file(&f, &q(&[lbl, b" (", &drv, b")"]))? {', why: 'a driver\'s schema file, the configuration assembly\'s own: the Config value never carries the schemas' },
  { kind: 'config', file: 'base/crates/engine/src/config/assembly.rs', text: 'return schema::parse_file(&f, &q(&[lbl, b" (", ns, b")"]))', why: 'a module\'s schema file, the configuration assembly\'s own: the Config value never carries the schemas' },
  { kind: 'config', file: 'base/crates/engine/src/config/assembly.rs', text: 'let keys = schema::parse_file(&f, &q(&[lbl, b" (", &m, b")"]))?;', why: 'a module\'s schema file, the configuration assembly\'s own: the Config value never carries the schemas' },
  { kind: 'config', file: 'base/crates/engine/src/config/assembly.rs', text: 'let keys = match schema::parse_file(file, lbl) {', why: 'a schema file of a set\'s pre-write check, the configuration assembly\'s own' },
  { kind: 'config', file: 'base/crates/engine/src/config/storage.rs', text: '&& schema::parse_file(&f, b"config").is_ok_and(|ks| ks.iter().any(|k| k.key == key))', why: 'a driver\'s schema file the store config hook reads, the configuration assembly\'s own' },
  { kind: 'config', file: 'base/crates/engine/src/config/mod.rs', text: 'ctx_storage::conf::driver(ctx).unwrap_or_else(|| b"posix".to_vec())', why: 'the effective driver read of the hook\'s unset notice and the store config hook, the configuration task\'s own' },
  { kind: 'config', file: 'base/crates/engine/src/config/writer.rs', text: 'let existing = match text(conf) {', why: 'the locked writer\'s read of the configuration it rewrites, kept byte for byte: the configuration task owns the writer' },
];

// every site of an excluded file, scanned apart by the test below: the exclusion is a command
// left as it is, never a blind reach. A row no line holds reads dead, and a new site reads red
const EXCLUDED: readonly Allow[] = [
  { kind: 'clock', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: 'let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);', why: 'the held child\'s 10 s wait, the command left as it is: task separate-transfer-and-the-sweeps' },
  { kind: 'clock', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: 'while std::time::Instant::now() < deadline && ctx_storage::sys::alive(&p) {', why: 'the held child\'s 10 s wait, the command left as it is: task separate-transfer-and-the-sweeps' },
  { kind: 'clock', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: '&ctx_storage::sys::local_time("%Y-%m-%d"),', why: 'the sweep backup stamp\'s day, the command left as it is: task separate-transfer-and-the-sweeps' },
  { kind: 'pid', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: 'let t = cat(&[&p, b".", std::process::id().to_string().as_bytes()]);', why: 'the leftovers mark\'s temp name, the command left as it is: task separate-transfer-and-the-sweeps' },
  { kind: 'pid', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: 'std::process::id().to_string().as_bytes(),', why: 'the sweep backup stamp\'s pid, the command left as it is: task separate-transfer-and-the-sweeps' },
  { kind: 'env', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: 'let s = env_bytes("CTX_STORE_ROOT");', why: 'the leftovers mark\'s root override, the command left as it is: task separate-transfer-and-the-sweeps' },
  { kind: 'env', file: 'base/crates/engine/src/unit_verbs/migrate.rs', text: 'let given = env_bytes("CTX_SCRATCH_ROOT");', why: 'the sweep\'s scratch root override, the command left as it is: task separate-transfer-and-the-sweeps' },
];

const CLOCK = /\b(?:local_time|SystemTime::now|Instant::now)\s*\(/;
const PID = /\bprocess::id\s*\(/;
const ENV = /\benv_bytes\s*\(|\b(?:std::)?env::(?:var|var_os|vars|vars_os)\s*\(/;
const CONF = /\b(?:conf::(?:text|get_file|driver)|schema::parse_file|inputs::gather)\s*\(/;
// a reader a source imports from the shared configuration reader, called bare: the writer's
// `text(conf)` is this shape
const BARE = /(?<![\w.:])(?:text|get_file|driver)\s*\(/;

const RULES: readonly [Kind, RegExp][] = [
  ['clock', CLOCK],
  ['pid', PID],
  ['env', ENV],
  ['config', CONF],
];

// z: the line with every string, byte string, raw string, and char literal blanked at its own
// length, so no pattern reads text inside one and a trailing comment still cuts where it did
function z(line: string): string {
  return line
    .replace(/b?r#*".*?"#*/g, (m) => ' '.repeat(m.length))
    .replace(/b?"(?:[^"\\]|\\.)*"/g, (m) => ' '.repeat(m.length))
    .replace(/'(?:\\.|[^'\\])'/g, '  ');
}

// the shared configuration readers a source imports by name
function bare(file: string): RegExp | undefined {
  const body = readFileSync(file, 'utf8');
  const names = [...body.matchAll(/^use ctx_storage::conf::\{([^}]*)\};\r?$/gm)]
    .flatMap((m) => m[1]!.split(',').map((n) => n.trim()))
    .filter((n) => ['text', 'get_file', 'driver'].includes(n));
  for (const m of body.matchAll(/^use ctx_storage::conf::(text|get_file|driver);\r?$/gm)) names.push(m[1]!);
  return names.length > 0 ? BARE : undefined;
}

type Scan = { scanned: string[]; hits: (RustLine & { kind: Kind })[]; remainder: string[]; dead: string[] };

const key = (h: { kind: Kind; file: string; text: string }): string => `${h.kind}\n${h.file}\n${h.text}`;

function scan(root: string, rows: readonly Allow[] = ALLOW, files?: readonly string[], apart = false): Scan {
  const skip = new Set(FILES.map(([f]) => f));
  const all = files ?? FOLDERS.flatMap((f) => walk(join(root, f))).filter((f) => f.endsWith('.rs'));
  const scanned: string[] = [];
  const hits: Scan['hits'] = [];
  const remainder: string[] = [];
  for (const file of all) {
    const rel = sourceKey(root, file);
    if (!apart && skip.has(rel)) continue;
    scanned.push(rel);
    const bareRule = bare(file);
    for (const l of codeLines(root, file)) {
      const code = z(l.text).replace(/\/\/.*$/, '');
      for (const [kind, rule] of RULES) {
        if (!rule.test(code) && !(kind === 'config' && bareRule?.test(code))) continue;
        hits.push({ ...l, kind });
        if (!rows.some((r) => r.kind === kind && r.file === l.file && r.text === l.text)) remainder.push(`${l.file}:${l.at}: ${l.text}`);
      }
    }
  }
  const dead = rows.filter((r) => scanned.includes(r.file) && !hits.some((h) => key(h) === key(r))).map((r) => `DEAD ${r.kind} ${r.file}: ${r.text}`);
  return { scanned, hits, remainder, dead };
}

// one source copied into a sandbox tree at its own path; the planted lines stand before the source
function planted(rel: string, lines: readonly string[]): { root: string; file: string } {
  const root = sandbox('edge-plant');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, `${lines.join('\n')}\n${readFileSync(join(ROOT, rel), 'utf8')}`);
  return { root, file };
}

const red = (rel: string, line: string): string[] => {
  const p = planted(rel, [line]);
  return scan(p.root, ALLOW, [p.file]).remainder;
};

const silence = (rel: string, line: string): string[] => {
  const p = planted(rel, [line]);
  return scan(p.root, ALLOW, [p.file]).remainder;
};

describe('the verb edge census: the five families hand their edge reads in', () => {
  it('[the-record-r10] reads zero: every clock, pid, environment, and configuration site stands on an exact row, no row dead', () => {
    const r = scan(ROOT);
    expect(r.scanned.length).toBeGreaterThanOrEqual(40);
    expect(r.remainder.join('\n')).toBe('');
    expect(r.dead.join('\n')).toBe('');
    expect(r.hits.map(key).sort()).toEqual(ALLOW.map(key).sort());
    // the clock has no site and the read only flag none: the edge reads the clock in inputs.rs,
    // and no verb decides on read only, so nothing reads its flag
    expect([...new Set(r.hits.map((h) => h.kind))].sort()).toEqual(['config', 'env', 'pid']);
    expect(r.hits.filter((h) => h.text.includes('CTX_HELP'))).toEqual([]);
  });

  it('every folder holds a source, so the scan is the five families and not a missing walk', () => {
    for (const folder of FOLDERS) expect(walk(join(ROOT, folder)).filter((f) => f.endsWith('.rs')), folder).not.toEqual([]);
    for (const [file, why] of FILES) {
      expect(existsSync(join(ROOT, file)), file).toBe(true);
      expect(why.length, file).toBeGreaterThan(20);
    }
  });

  it('[the-record-r10] an excluded file scans apart, so the exclusion cannot outlive the sites its reason names', () => {
    for (const [file, why] of FILES) {
      const rows = EXCLUDED.filter((r) => r.file === file);
      const r = scan(ROOT, rows, [join(ROOT, file)], true);
      expect(r.scanned).toEqual([file]);
      // its sites still stand: dead among them means the reason outlived one, and an unlisted
      // new site means the exclusion hides one
      expect(r.hits.length, file).toBeGreaterThan(0);
      expect(r.remainder.join('\n')).toBe('');
      expect(r.dead.join('\n')).toBe('');
      expect(r.hits.map(key).sort()).toEqual(rows.map(key).sort());
      const hits = r.hits.map((h) => h.text).join('\n');
      expect(hits).toContain('CTX_STORE_ROOT');
      expect(hits).toContain('CTX_SCRATCH_ROOT');
      expect(why).toContain('separate-transfer-and-the-sweeps');
    }
  });

  it.each([
    ['clock', 'base/crates/engine/src/lane_verbs/record.rs', 'let t = ctx_storage::sys::local_time("%s");'],
    ['pid', 'base/crates/engine/src/rhythm_verbs/show.rs', 'let who = std::process::id();'],
    ['env', 'base/crates/engine/src/unit_verbs/task.rs', 'let ro = ctx_storage::sys::env_bytes("CTX_HELP");'],
    ['config', 'base/crates/engine/src/store_verbs/records.rs', 'let t = ctx_storage::conf::text(&file);'],
  ] as const)('[the-record-r10] a %s line planted in a source reads one remainder naming its file and line', (_kind, rel, line) => {
    const rest = red(rel, line);
    expect(rest).toHaveLength(1);
    expect(rest[0]!.startsWith(`${rel}:1: `)).toBe(true);
    expect(rest[0]).toContain(line);
  });

  it.each([
    ['comment', 'base/crates/engine/src/lane_verbs/record.rs', '// let t = std::time::SystemTime::now();'],
    ['trailing comment', 'base/crates/engine/src/lane_verbs/record.rs', 'let ok = true; // let who = std::process::id();'],
    ['string', 'base/crates/engine/src/store_verbs/records.rs', 'let s = "ctx_storage::conf::text(&file)";'],
    ['char literal', 'base/crates/engine/src/rhythm_verbs/show.rs', "let c = 'p'; let s = \"std::env::var_os\";"],
  ] as const)('[the-record-r10] a decoy in a %s adds no remainder', (_name, rel, line) => {
    expect(silence(rel, line)).toEqual([]);
  });

  it('[the-record-r10] a decoy in a unit test module adds no remainder', () => {
    const p = planted('base/crates/engine/src/lane_verbs/record.rs', []);
    appendFileSync(p.file, '#[cfg(test)]\nmod more {\n    fn plant() { let _ = std::process::id(); }\n}\n');
    expect(scan(p.root, ALLOW, [p.file]).remainder).toEqual([]);
  });

  it('[the-record-r10] a row no line holds reads dead, so an allow cannot outlive the site it named', () => {
    const extra: Allow = { kind: 'clock', file: 'base/crates/engine/src/lane_verbs/record.rs', text: 'let t = gone();', why: 'a site no file holds' };
    const r = scan(ROOT, [...ALLOW, extra]);
    expect(r.remainder).toEqual([]);
    expect(r.dead).toEqual([`DEAD clock base/crates/engine/src/lane_verbs/record.rs: let t = gone();`]);
  });

  it('the table names a known kind, a file the scan walks, a line, and a reason on every row', () => {
    const kinds = new Set<Kind>(['clock', 'pid', 'env', 'config']);
    const files = new Set(FOLDERS.flatMap((f) => walk(join(ROOT, f))).filter((f) => f.endsWith('.rs')).map((f) => sourceKey(ROOT, f)));
    for (const r of [...ALLOW, ...EXCLUDED]) {
      expect(kinds.has(r.kind), r.file).toBe(true);
      expect(files.has(r.file), r.file).toBe(true);
      expect(r.text.length, r.file).toBeGreaterThan(0);
      expect(r.why.length, r.file).toBeGreaterThan(20);
    }
    // an excluded row names an excluded file, so a row cannot drift into the main scan or out
    const excluded = new Set(FILES.map(([f]) => f));
    for (const r of EXCLUDED) expect(excluded.has(r.file), r.file).toBe(true);
  });
});

// The pid's edges (finding AMENDED_AFTER_THE_GROUND_PASS, holder and caller): the holder of a
// lock, today the process id, is read once at an edge and handed down. The command line's edge
// is inputs::gather; a data door, an edge of its own, reads it once at the loop it starts, and a
// door file serving several functions reads it once per function. The loop hands it on and reads
// it nowhere outside its tests, where the clock's wait and the resolver's environment are its own
// reads.
const LOOP = 'base/crates/ctx-loop/src';
// each door file and the number of functions it serves, one loop start and one pid read each
const DOORS: readonly (readonly [string, number])[] = [
  ['base/crates/record/src/tasks_door.rs', 1],
  ['base/crates/record/src/sessions_door.rs', 14],
  ['base/crates/record/src/lanes_door.rs', 1],
  ['base/crates/record/src/transfer_door.rs', 1],
];

const loopSources = (root: string): string[] => walk(join(root, LOOP)).filter((f) => f.endsWith('.rs'));

const pidSites = (root: string, files: readonly string[]): RustLine[] =>
  files.flatMap((file) => codeLines(root, file).filter((l) => PID.test(z(l.text).replace(/\/\/.*$/, ''))));

const doorCopy = (rel: string, edit: (body: string) => string): { root: string; file: string } => {
  const root = sandbox('pid-edge');
  const file = join(root, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, edit(readFileSync(join(ROOT, rel), 'utf8')));
  return { root, file };
};

describe('the pid edges: the holder is read at an edge and handed down', () => {
  it('[the-record-r10] the loop reads no process id outside its tests, and the walk sees every source', () => {
    const files = loopSources(ROOT);
    // a walk that reads nothing would pass the zero below by accident
    expect(files.length).toBeGreaterThanOrEqual(10);
    const keys = files.map((f) => sourceKey(ROOT, f));
    for (const named of ['run.rs', 'store.rs', 'turn.rs', 'land.rs']) {
      expect(keys.some((k) => k.endsWith(named)), named).toBe(true);
    }
    expect(pidSites(ROOT, files).map((l) => `${l.file}:${l.at}`)).toEqual([]);
  });

  it('[the-record-r10] each data door reads the process id once for each function it serves, as the holder of the loop it starts', () => {
    for (const [rel, count] of DOORS) {
      const sites = pidSites(ROOT, [join(ROOT, rel)]);
      expect(sites.length, rel).toBe(count);
      for (const site of sites) {
        expect(site.text, rel).toBe('let outcome = Loop::door(store, std::process::id()).run(&job);');
      }
    }
  });

  it('[the-record-r10] a pid read planted in a loop source reads one remainder at its file and line', () => {
    const p = planted(`${LOOP}/run.rs`, ['fn plant() { let _ = std::process::id(); }']);
    const sites = pidSites(p.root, [p.file]);
    expect(sites.map((l) => `${l.file}:${l.at}: ${l.text}`)).toEqual([`${LOOP}/run.rs:1: fn plant() { let _ = std::process::id(); }`]);
  });

  it.each([
    ['comment', '// let _ = std::process::id();'],
    ['trailing comment', 'let ok = true; // let _ = std::process::id();'],
    ['string', 'let s = "std::process::id()";'],
  ] as const)('[the-record-r10] a pid decoy in a %s of a loop source reads silent', (_name, line) => {
    const p = planted(`${LOOP}/run.rs`, [line]);
    expect(pidSites(p.root, [p.file])).toEqual([]);
  });

  it('[the-record-r10] a pid decoy in a unit test module of a loop source reads silent', () => {
    const p = planted(`${LOOP}/run.rs`, []);
    appendFileSync(p.file, '#[cfg(test)]\nmod more {\n    fn plant() { let _ = std::process::id(); }\n}\n');
    expect(pidSites(p.root, [p.file])).toEqual([]);
  });

  it('[the-record-r10] a door reading the id twice reads red, and a door reading it none reads red', () => {
    for (const [rel, count] of DOORS) {
      const twice = doorCopy(rel, (b) => b.replace('let outcome = Loop::door(store, std::process::id()).run(&job);', 'let _again = std::process::id();\n    let outcome = Loop::door(store, std::process::id()).run(&job);'));
      expect(pidSites(twice.root, [twice.file]).length, rel).toBe(count + 1);
      const none = doorCopy(rel, (b) => b.replace('Loop::door(store, std::process::id())', 'Loop::door(store, 4242)'));
      expect(pidSites(none.root, [none.file]).length, rel).toBe(count - 1);
    }
  });
});
