#!/usr/bin/env bun
// Step five's two-versions proof: the program of before (ctx built from cut 624f5d85) and the
// new branch program write one format-2 workspace at once, kills included, each way, and lose
// nothing. Scratch lives under .contexture/tmp; the program of before stays read-only; no
// extensions or hooks are bound; paths outside the worktree refuse rc 2.
import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
  type Stats,
} from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)));
const SELF = fileURLToPath(import.meta.url);
const TEMP_ROOT = join(ROOT, '.contexture/tmp');
const DEFAULT_BEFORE = join(TEMP_ROOT, 'storage-inside-the-process/program-of-before/ctx-624f5d85');
const DEFAULT_AFTER = join(TEMP_ROOT, 'step-five-two-versions/target/release/ctx');
const DEFAULT_SCRATCH = join(TEMP_ROOT, 'step-five-two-versions/run');
const DEFAULT_OUT = join(ROOT, 'storage-wave/results/step-five-two-versions.json');
const BEFORE_SHA = '97d5616446f4526f83d91bd3e0ec0ec7797d0b683488b2389fefdde722dd4b25';
const CUT = '624f5d85';
const NS = 'notes';
const ENTRIES = ['ctx', 'driver-resolver', 'driver', 'data', 'store-data', 'store-clear', 'store-move', 'driver-behavior'] as const;
const WRITER_BATCH_ACTIONS = 800;
const SCHEMA = 'storage-wave-two-versions/1';

type Side = 'old' | 'new';
type LegName = 'solo' | 'concurrent' | 'kills' | 'forms';

class ToolError extends Error {
  readonly exitCode: number;
  constructor(message: string, exitCode: number) {
    super(message);
    this.exitCode = exitCode;
  }
}

const fail = (message: string, exitCode = 2): never => {
  throw new ToolError(message, exitCode);
};

const insideRoot = (p: string): string | null => {
  const abs = resolve(ROOT, p);
  const rel = relative(ROOT, abs);
  if (rel === '' || rel.startsWith('..') || rel.startsWith(sep) || rel.startsWith('/')) return null;
  return abs;
};

const relOrAbs = (p: string): string => {
  const rel = relative(ROOT, resolve(p)).split(sep).join('/');
  if (rel === '' || rel.startsWith('..')) return resolve(p);
  return rel;
};

const assertInside = (p: string, label: string): string => {
  const abs = insideRoot(p);
  if (abs === null) return fail(`${label} must stay inside the worktree: ${p}`);
  return abs;
};

const assertScratch = (p: string): string => {
  const abs = assertInside(p, '--scratch');
  const rel = relative(TEMP_ROOT, abs);
  if (rel === '' || rel.startsWith('..') || rel.startsWith(sep) || rel.startsWith('/')) {
    fail(`--scratch must be under .contexture/tmp: ${p}`);
  }
  return abs;
};

const sha256 = (bytes: Buffer | string): string => createHash('sha256').update(bytes).digest('hex');
const sha256File = (path: string): string => sha256(readFileSync(path));
const round3 = (n: number): number => Math.round(n * 1000) / 1000;
const sleep = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms));

const ensureDir = (dir: string): void => {
  mkdirSync(dir, { recursive: true });
};

const putText = (path: string, text: string, mode = 0o644): void => {
  ensureDir(dirname(path));
  writeFileSync(path, text, { mode });
};

const TS_RE = /\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z/g;
const FP_RE = /^fingerprint: "[0-9a-f]{64}"$/gm;
const normalizeBytes = (bytes: Buffer): Buffer => {
  if (bytes.includes(0)) return bytes;
  const text = bytes.toString('utf8').replace(TS_RE, '<TIMESTAMP>').replace(FP_RE, 'fingerprint: "<FINGERPRINT>"');
  return Buffer.from(text, 'utf8');
};

interface TreeEntry {
  readonly path: string;
  readonly kind: 'd' | 'f';
  readonly mode: string;
  readonly sha256: string;
  readonly normalized_sha256: string;
}

interface TreeDigest {
  readonly entries: TreeEntry[];
  readonly exact_sha256: string;
  readonly normalized_sha256: string;
  readonly files: number;
}

const recordTree = (root: string): TreeDigest => {
  const entries: TreeEntry[] = [];
  const walk = (dir: string): void => {
    for (const name of readdirSync(dir).sort()) {
      const p = join(dir, name);
      const rel = relative(root, p).split(sep).join('/');
      if (rel === '.contexture/tmp') continue;
      const st = lstatSync(p);
      const mode = (st.mode & 0o777).toString(8);
      if (st.isDirectory()) {
        entries.push({ path: rel, kind: 'd', mode, sha256: '', normalized_sha256: '' });
        walk(p);
      } else {
        const bytes = readFileSync(p);
        const hash = sha256(bytes);
        const norm = sha256(normalizeBytes(bytes));
        entries.push({ path: rel, kind: 'f', mode, sha256: hash, normalized_sha256: norm });
      }
    }
  };
  walk(root);
  entries.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
  const line = (e: TreeEntry, normalized: boolean): string =>
    e.kind === 'd' ? `${e.path}/ ${e.mode}` : `${e.path} ${e.mode} ${normalized ? e.normalized_sha256 : e.sha256}`;
  const exact = sha256(entries.map((e) => line(e, false)).join('\n'));
  const normalized = sha256(entries.map((e) => line(e, true)).join('\n'));
  return { entries, exact_sha256: exact, normalized_sha256: normalized, files: entries.filter((e) => e.kind === 'f').length };
};

const treeDiff = (a: TreeDigest, b: TreeDigest): string[] => {
  const out: string[] = [];
  const mapA = new Map(a.entries.map((e) => [e.path, e]));
  const mapB = new Map(b.entries.map((e) => [e.path, e]));
  const paths = [...new Set([...mapA.keys(), ...mapB.keys()])].sort();
  for (const p of paths) {
    const ea = mapA.get(p);
    const eb = mapB.get(p);
    if (ea === undefined) out.push(`only new: ${p}`);
    else if (eb === undefined) out.push(`only old: ${p}`);
    else if (ea.kind !== eb.kind || ea.mode !== eb.mode || ea.sha256 !== eb.sha256) out.push(`differs: ${p}`);
  }
  return out;
};

interface StepSpec {
  readonly bin: 'resolver' | 'ctx';
  readonly args: readonly string[];
  readonly input?: string;
  readonly note?: string;
}

interface RunResult {
  readonly command: string;
  readonly args: readonly string[];
  readonly rc: number;
  readonly signal: string | null;
  readonly stdout: Buffer;
  readonly stderr: Buffer;
  readonly durationMs: number;
  readonly timedOut: boolean;
}

const resultView = (r: RunResult): Record<string, unknown> => ({
  command: relOrAbs(r.command),
  args: r.args,
  rc: r.rc,
  signal: r.signal,
  stdout_bytes: r.stdout.length,
  stdout_sha256: sha256(r.stdout),
  stderr_bytes: r.stderr.length,
  stderr_sha256: sha256(r.stderr),
  duration_ms: round3(r.durationMs),
  timed_out: r.timedOut,
  stderr_preview: r.stderr.length === 0 ? '' : r.stderr.toString('utf8').slice(0, 300),
});

const stepView = (s: StepSpec): Record<string, unknown> => ({
  bin: s.bin,
  args: s.args,
  input_bytes: s.input === undefined ? 0 : Buffer.byteLength(s.input),
  input_sha256: s.input === undefined ? null : sha256(s.input),
  note: s.note ?? null,
});

const batchPayload = (pairs: readonly (readonly [string, string])[]): string =>
  pairs.map(([key, value]) => `action=put\nkey=${key}\nvalue_b64=${Buffer.from(value).toString('base64')}\n`).join('');

const writerSteps = (side: Side): StepSpec[] => {
  const batch: [string, string][] = Array.from({ length: WRITER_BATCH_ACTIONS }, (_, i) => {
    const n = String(i + 1).padStart(3, '0');
    return [`${side}-b-${n}`, `${side} batch ${n}\n`];
  });
  return [
    { bin: 'resolver', args: ['store.put', NS, `${side}-put-1`], input: `${side} put one\n` },
    { bin: 'resolver', args: ['store.put', NS, `${side}-put-2`], input: `${side} put two\n` },
    { bin: 'resolver', args: ['store.delete', NS, `${side}-del`] },
    { bin: 'resolver', args: ['store.batch', NS], input: batchPayload(batch), note: `batch of ${WRITER_BATCH_ACTIONS} puts` },
  ];
};

const writerExpectedValues = (side: Side): Map<string, string> => {
  const map = new Map<string, string>();
  map.set(`${side}-put-1`, `${side} put one\n`);
  map.set(`${side}-put-2`, `${side} put two\n`);
  for (let i = 0; i < WRITER_BATCH_ACTIONS; i += 1) {
    const n = String(i + 1).padStart(3, '0');
    map.set(`${side}-b-${n}`, `${side} batch ${n}\n`);
  }
  return map;
};

const TEMPLATE_SEEDED: readonly (readonly [string, string])[] = [
  ['seed-get', 'seed value\n'],
  ['seed-del', 'seed delete\n'],
  ['seed-list-a', 'a\n'],
  ['seed-list-b', 'b\n'],
  ['old-del', 'old delete\n'],
  ['new-del', 'new delete\n'],
];

const MODULE_STORE_DATA = "# the store module's store declaration: one value per record (the namespace is the folder name)\nroot: .contexture/store\nkey: <container>/<id>\n";
const MODULE_UNIT_DATA = "# the unit module's store declaration: the record as one value per artifact file\nroot: .contexture/units\nfallback_root: .contexture/sessions\nsuffix: .md\nkey: <unit...>\n";
const MODULE_NOTES_DATA = 'root: .contexture/notes\nsuffix: .md\nkey: <p...>\n';

const UNIT_DECL = `module: "unit"
parent: ""
name: "unit"
description: "one unit of work, its state, objective, outcome, and the rhythm stamp it carries"
minting: "given"
fields: "title: optional line"
fields: "objective: required line"
fields: "status: required line one-of active|closed"
fields: "outcome: optional line"
fields: "part_of: optional line"
fields: "repos: optional line list"
fields: "ref_units: optional line list"
fields: "rhythm_stamp: optional block"
fields: "original: optional block never"
moves: "begin from none to active needs objective"
moves: "close from active to closed needs outcome"
moves: "reopen from closed to active needs how, why"
remove: "never"
_born: "2026-12-25T08:00:00.000000Z"
_changed: "2026-12-25T08:00:00.000000Z"
_change: "not_said"
_version: "1"
`;

const SCOPE_DECL = `module: "unit"
parent: "unit"
name: "scope"
description: "a scope of work inside a unit"
minting: "given"
fields: "objective: required line"
fields: "criteria: optional line"
fields: "plan: optional block"
fields: "status: required line one-of waiting|in_hand|concluded|dropped"
fields: "part_of: required line"
fields: "outcome: optional line"
fields: "dropped_why: optional line"
fields: "title: optional line"
fields: "description: optional line"
fields: "details: optional line"
fields: "original: optional block never"
moves: "begin from none to in_hand|waiting needs objective"
moves: "turn to from waiting to in_hand"
moves: "park from in_hand to waiting"
moves: "conclude from in_hand|waiting to concluded needs outcome"
moves: "drop from waiting|in_hand to dropped needs why"
moves: "reopen from concluded|dropped to waiting needs how, why"
remove: "never"
_born: "2026-12-25T08:00:00.000000Z"
_changed: "2026-12-25T08:00:00.000000Z"
_change: "not_said"
_version: "1"
`;

const NOTE_DECL = `module: "unit"
parent: "unit"
name: "note"
description: "a note of what was said, in front until it is put right, digested, or let go"
minting: "generated"
fields: "text: required line never"
fields: "said_by: optional line never"
fields: "about: optional line list"
fields: "puts_right: optional line never"
fields: "status: required line one-of in_front|put_right|digested|let_go"
fields: "left_why: optional line"
moves: "add from none to in_front needs text"
moves: "put right from in_front to put_right"
moves: "digest from in_front to digested"
moves: "let go from in_front to let_go needs why"
moves: "back from digested to in_front"
remove: "never"
_born: "2026-12-25T08:00:00.000000Z"
_changed: "2026-12-25T08:00:00.000000Z"
_change: "not_said"
_version: "1"
`;

const UNIT_DEMO_RECORD = `title: "demo"
objective: "the demo unit"
status: "active"
_born: "2026-12-25T08:00:00.000000Z"
_changed: "2026-12-25T08:00:00.000000Z"
_change: "not_said"
_version: "1"
`;

const CONTAINER_NOTES_DECL = `module: "store"
parent: ""
name: "notes"
description: "the notes"
minting: "given"
fields: "text: optional line"
_born: "2026-12-25T08:00:00.000000Z"
_changed: "2026-12-25T08:00:00.000000Z"
_change: "not_said"
_version: "1"
`;

interface Paths {
  readonly before: string;
  readonly after: string;
  readonly scratch: string;
  readonly out: string;
}

interface Options {
  readonly paths: Paths;
  readonly only: LegName[];
  readonly dryRun: boolean;
  readonly selfTest: boolean;
  readonly keepScratch: boolean;
  readonly outGiven: boolean;
}

const parseArgs = (argv: readonly string[]): Options => {
  let before = DEFAULT_BEFORE;
  let after = DEFAULT_AFTER;
  let scratch = DEFAULT_SCRATCH;
  let out = DEFAULT_OUT;
  let outGiven = false;
  const only: LegName[] = [];
  let dryRun = false;
  let selfTest = false;
  let keepScratch = false;
  for (const arg of argv) {
    if (arg.startsWith('--before=')) before = resolve(ROOT, arg.slice('--before='.length));
    else if (arg.startsWith('--after=')) after = resolve(ROOT, arg.slice('--after='.length));
    else if (arg.startsWith('--scratch=')) scratch = resolve(ROOT, arg.slice('--scratch='.length));
    else if (arg.startsWith('--out=')) {
      out = resolve(ROOT, arg.slice('--out='.length));
      outGiven = true;
    } else if (arg.startsWith('--only=')) {
      for (const part of arg.slice('--only='.length).split(',')) {
        const name = part.trim();
        if (name === '') continue;
        if (name !== 'solo' && name !== 'concurrent' && name !== 'kills' && name !== 'forms') {
          fail(`unknown leg in --only: ${name} (solo, concurrent, kills, forms)`);
        }
        only.push(name as LegName);
      }
    } else if (arg === '--dry-run') dryRun = true;
    else if (arg === '--self-test') selfTest = true;
    else if (arg === '--keep-scratch') keepScratch = true;
    else {
      fail('usage: bun storage-wave/two-versions.ts --before=<ctx-624f5d85> --after=<branch ctx> --scratch=<dir under .contexture/tmp> [--out=<file inside worktree>] [--only=solo,concurrent,kills,forms] [--keep-scratch] [--dry-run] [--self-test]');
    }
  }
  return { paths: { before, after, scratch, out }, only, dryRun, selfTest, keepScratch, outGiven };
};

const validatePaths = (paths: Paths): void => {
  const before = assertInside(paths.before, '--before');
  const after = assertInside(paths.after, '--after');
  const scratch = assertScratch(paths.scratch);
  assertInside(paths.out, '--out');
  const relBefore = relative(scratch, before);
  if (relBefore === '' || (!relBefore.startsWith('..') && !relBefore.startsWith(sep) && !relBefore.startsWith('/'))) {
    fail(`--scratch must not contain --before: ${paths.scratch}`);
  }
  const relAfter = relative(scratch, after);
  if (relAfter === '' || (!relAfter.startsWith('..') && !relAfter.startsWith(sep) && !relAfter.startsWith('/'))) {
    fail(`--scratch must not contain --after: ${paths.scratch}`);
  }
  if (!existsSync(before)) fail(`--before not found: ${paths.before}`);
  if (!existsSync(after)) fail(`--after not found: ${paths.after}`);
  if (!statSync(before).isFile()) fail(`--before is not a file: ${paths.before}`);
  if (!statSync(after).isFile()) fail(`--after is not a file: ${paths.after}`);
  const got = sha256File(before);
  if (got !== BEFORE_SHA) {
    fail(`--before sha256 mismatch: expected ${BEFORE_SHA} (program of before ctx-624f5d85), got ${got}`);
  }
};

const makeEnv = (ws: string, tmpdir: string, side: Side, treeDir: string): Record<string, string> => {
  const env: Record<string, string> = {
    PATH: process.env.PATH ?? '/usr/bin:/bin',
    HOME: process.env.HOME ?? '',
    USER: process.env.USER ?? 'user',
    TZ: process.env.TZ ?? 'UTC',
    LC_ALL: 'C',
    TMPDIR: tmpdir,
    TEMP: tmpdir,
    TMP: tmpdir,
    CTX_CEILING_DIRECTORIES: ws,
  };
  if (side === 'old') env.CTX_STORE_RESOLVER = join(treeDir, 'driver-resolver');
  return env;
};

interface SpawnOpts {
  readonly cwd: string;
  readonly env: Record<string, string>;
  readonly input?: string | Buffer;
  readonly timeoutMs?: number;
  readonly detached?: boolean;
}

interface StartedChild {
  readonly child: ChildProcess;
  readonly done: Promise<RunResult>;
}

const killChild = (child: ChildProcess, detached: boolean, signal: NodeJS.Signals = 'SIGKILL'): void => {
  if (detached && child.pid !== undefined) {
    try {
      process.kill(-child.pid, signal);
      return;
    } catch {
      // the group has no member or already ended
    }
  }
  try {
    child.kill(signal);
  } catch {
    // already ended
  }
};

const startCommand = (command: string, argv: readonly string[], opts: SpawnOpts): StartedChild => {
  const start = performance.now();
  const child = spawn(command, [...argv], {
    cwd: opts.cwd,
    env: opts.env,
    stdio: ['pipe', 'pipe', 'pipe'],
    detached: opts.detached ?? false,
  });
  const outChunks: Buffer[] = [];
  const errChunks: Buffer[] = [];
  let timedOut = false;
  const timeout = setTimeout(() => {
    timedOut = true;
    killChild(child, opts.detached ?? false);
  }, opts.timeoutMs ?? 120000);
  const done = new Promise<RunResult>((resolveDone, rejectDone) => {
    child.on('error', (e) => {
      clearTimeout(timeout);
      rejectDone(e);
    });
    child.stdout?.on('data', (c: Buffer) => outChunks.push(c));
    child.stderr?.on('data', (c: Buffer) => errChunks.push(c));
    child.stdin?.on('error', () => undefined);
    child.on('close', (code, signal) => {
      clearTimeout(timeout);
      resolveDone({
        command,
        args: [...argv],
        rc: code ?? -1,
        signal: signal ?? null,
        stdout: Buffer.concat(outChunks),
        stderr: Buffer.concat(errChunks),
        durationMs: performance.now() - start,
        timedOut,
      });
    });
  });
  if (opts.input !== undefined) child.stdin?.end(opts.input);
  else child.stdin?.end();
  return { child, done };
};

const runCommand = (command: string, argv: readonly string[], opts: SpawnOpts): Promise<RunResult> => startCommand(command, argv, opts).done;

const stepCommand = (side: Side, treeDir: string, step: StepSpec): string => join(treeDir, step.bin === 'ctx' ? 'ctx' : 'driver-resolver');

const runStep = (side: Side, ws: string, tmpdir: string, treeDir: string, step: StepSpec, extraEnv: Record<string, string> = {}): Promise<RunResult> =>
  runCommand(stepCommand(side, treeDir, step), step.args, {
    cwd: ws,
    env: { ...makeEnv(ws, tmpdir, side, treeDir), ...extraEnv },
    input: step.input,
    timeoutMs: 120000,
  });

const runSteps = async (
  side: Side,
  ws: string,
  tmpdir: string,
  treeDir: string,
  steps: readonly StepSpec[],
  extraEnv: Record<string, string> = {},
): Promise<{ results: RunResult[]; elapsedMs: number }> => {
  const results: RunResult[] = [];
  const start = performance.now();
  for (const step of steps) {
    const r = await runStep(side, ws, tmpdir, treeDir, step, extraEnv);
    results.push(r);
    if (r.timedOut) break;
  }
  return { results, elapsedMs: performance.now() - start };
};

const stepDiffs = (actual: readonly RunResult[], expected: readonly RunResult[]): string[] => {
  const diffs: string[] = [];
  if (actual.length !== expected.length) {
    diffs.push(`step count ${actual.length} vs ${expected.length}`);
    return diffs;
  }
  for (let i = 0; i < actual.length; i += 1) {
    const a = actual[i]!;
    const e = expected[i]!;
    if (a.rc !== e.rc) diffs.push(`step ${i + 1}: rc ${a.rc} vs ${e.rc}`);
    if (!a.stdout.equals(e.stdout)) diffs.push(`step ${i + 1}: stdout ${sha256(a.stdout)} vs ${sha256(e.stdout)}`);
    if (!a.stderr.equals(e.stderr)) diffs.push(`step ${i + 1}: stderr ${sha256(a.stderr)} vs ${sha256(e.stderr)}`);
  }
  return diffs;
};

const stepsEqual = (actual: readonly RunResult[], expected: readonly RunResult[]): boolean => stepDiffs(actual, expected).length === 0;

const stepsAllZero = (results: readonly RunResult[]): boolean => results.every((r) => r.rc === 0 && r.signal === null && !r.timedOut);

const stepsView = (result: { results: RunResult[]; elapsedMs: number }): Record<string, unknown> => ({
  commands: result.results.map((r) => resultView(r)),
  elapsed_ms: round3(result.elapsedMs),
});

const stageProgramTree = (treeDir: string, binary: string): string[] => {
  ensureDir(treeDir);
  for (const name of ENTRIES) {
    const dest = join(treeDir, name);
    copyFileSync(binary, dest);
    chmodSync(dest, 0o755);
    if (sha256File(dest) !== sha256File(binary)) fail(`program tree copy differs from its binary: ${relOrAbs(dest)}`);
  }
  return [...ENTRIES];
};

const stageTemplate = (template: string, beforeBinary: string): void => {
  rmSync(template, { recursive: true, force: true });
  putText(join(template, '.contexture/config'), 'record.format: 2\n');
  putText(join(template, '.contexture/modules/store/data'), MODULE_STORE_DATA);
  putText(join(template, '.contexture/modules/unit/data'), MODULE_UNIT_DATA);
  putText(join(template, '.contexture/modules/notes/data'), MODULE_NOTES_DATA);
  putText(join(template, '.contexture/units/_decl/unit.md'), UNIT_DECL);
  putText(join(template, '.contexture/units/_decl/unit/scope.md'), SCOPE_DECL);
  putText(join(template, '.contexture/units/_decl/unit/note.md'), NOTE_DECL);
  putText(join(template, '.contexture/units/demo.md'), UNIT_DEMO_RECORD);
  putText(join(template, '.contexture/store/_decl/notes'), CONTAINER_NOTES_DECL);
  for (const [key, value] of TEMPLATE_SEEDED) putText(join(template, '.contexture/notes', `${key}.md`), value);
  ensureDir(join(template, '.contexture/tmp'));
  const driver = join(template, '.contexture/storage/drivers/posix/driver');
  ensureDir(dirname(driver));
  copyFileSync(beforeBinary, driver);
  chmodSync(driver, 0o755);
  if (sha256File(driver) !== BEFORE_SHA) fail('template driver copy does not match the program of before');
};

interface Workspace {
  readonly ws: string;
  readonly tmpdir: string;
  readonly label: string;
}

const makeWorkspace = (work: string, template: string, label: string, fallback: boolean): Workspace => {
  const base = join(work, 'runs', label);
  rmSync(base, { recursive: true, force: true });
  const ws = join(base, 'ws');
  const tmpdir = join(base, 'tmp');
  cpSync(template, ws, { recursive: true });
  ensureDir(join(ws, '.contexture/tmp'));
  ensureDir(tmpdir);
  if (fallback) chmodSync(join(ws, '.contexture/tmp'), 0o555);
  return { ws, tmpdir, label };
};

const removeWorkspace = (workspace: Workspace, fallback: boolean): void => {
  if (fallback) {
    try {
      chmodSync(join(workspace.ws, '.contexture/tmp'), 0o755);
    } catch {
      // already removed or restored
    }
  }
  rmSync(join(workspace.ws, '..'), { recursive: true, force: true });
};

const listDirs = (dir: string): string[] => {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => {
      try {
        return lstatSync(join(dir, name)).isDirectory();
      } catch {
        return false;
      }
    })
    .sort();
};

const listNames = (dir: string): string[] => {
  if (!existsSync(dir)) return [];
  return readdirSync(dir).sort();
};

const findLeftovers = (ws: string, tmpdir: string): { locks_left: string[]; stages_left: string[]; scanned: string[]; guard_files: string[] } => {
  const roots = [join(ws, '.contexture/tmp'), join(tmpdir, `contexture-${process.env.USER ?? 'user'}`)];
  const locks: string[] = [];
  const stages: string[] = [];
  const guards: string[] = [];
  for (const root of roots) {
    if (!existsSync(root)) continue;
    const walk = (dir: string): void => {
      for (const name of readdirSync(dir).sort()) {
        const p = join(dir, name);
        let st;
        try {
          st = lstatSync(p);
        } catch {
          continue;
        }
        if (!st.isDirectory()) {
          if (name.endsWith('.lock.take')) guards.push(relOrAbs(p));
          continue;
        }
        if (/^store-.*\.lock$/.test(name)) locks.push(relOrAbs(p));
        if (name.startsWith('store-batch.')) stages.push(relOrAbs(p));
        walk(p);
      }
    };
    walk(root);
  }
  return { locks_left: locks, stages_left: stages, scanned: roots.map(relOrAbs), guard_files: guards };
};

const filesInNotes = (ws: string): string[] => {
  const root = join(ws, '.contexture', NS);
  if (!existsSync(root)) return [];
  const out: string[] = [];
  const walk = (dir: string): void => {
    for (const name of readdirSync(dir).sort()) {
      const p = join(dir, name);
      const st = lstatSync(p);
      if (st.isDirectory()) walk(p);
      else out.push(relative(root, p).split(sep).join('/'));
    }
  };
  walk(root);
  return out.sort();
};

const keysExact = (ws: string, expected: Map<string, string>): { exact: boolean; problems: string[]; count: number } => {
  const root = join(ws, '.contexture', NS);
  const problems: string[] = [];
  for (const [key, value] of expected) {
    const p = join(root, `${key}.md`);
    if (!existsSync(p)) {
      problems.push(`missing ${key}`);
      continue;
    }
    if (!readFileSync(p).equals(Buffer.from(value))) problems.push(`content differs ${key}`);
  }
  const listed = filesInNotes(ws);
  const expectedFiles = new Set([...expected.keys()].map((k) => `${k}.md`));
  for (const file of listed) if (!expectedFiles.has(file)) problems.push(`extra ${file}`);
  for (const file of expectedFiles) if (!listed.includes(file)) problems.push(`absent ${file}`);
  return { exact: problems.length === 0, problems: problems.slice(0, 20), count: listed.length };
};

const headerParse = (headerLine: string): { ok: boolean; tokens: string[]; version: string | null; pid: string | null; ns: string | null; ws: string | null; reason: string } => {
  const line = headerLine.endsWith('\n') ? headerLine.slice(0, -1) : headerLine;
  const tokens = line.split(' ');
  if (tokens.length !== 5) return { ok: false, tokens, version: null, pid: null, ns: null, ws: null, reason: `expected 5 space separated fields, got ${tokens.length}` };
  const [head, version, pid, ns, ws] = tokens as [string, string, string, string, string];
  if (head !== 'posix-batch') return { ok: false, tokens, version, pid: null, ns: null, ws: null, reason: `header token '${head}' is not posix-batch` };
  if (version !== '1') return { ok: false, tokens, version, pid: null, ns: null, ws: null, reason: `header version '${version}' is not 1` };
  if (!/^\d+$/.test(pid)) return { ok: false, tokens, version, pid, ns, ws, reason: 'pid is not digits' };
  if (ns !== NS) return { ok: false, tokens, version, pid, ns, ws, reason: `namespace '${ns}' is not ${NS}` };
  return { ok: true, tokens, version, pid, ns, ws, reason: 'parsed' };
};

const pidFileParse = (bytes: Buffer): { ok: boolean; pid: string | null; exact: boolean; reason: string } => {
  const text = bytes.toString('utf8');
  const match = /^(\d+)\n$/.exec(text);
  if (match === null) return { ok: false, pid: null, exact: false, reason: `pid file is not one digits field and newline: ${JSON.stringify(text)}` };
  return { ok: true, pid: match[1]!, exact: true, reason: 'one pid field and newline' };
};

const gitHead = (): string => {
  const r = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT, encoding: 'utf8' });
  if (r.status !== 0) return 'unknown';
  return (r.stdout ?? '').trim();
};

interface SoloRowDef {
  readonly name: string;
  readonly steps: readonly StepSpec[];
  readonly normalized: boolean;
}

const SOLO_ROWS: readonly SoloRowDef[] = [
  { name: 'store.put', steps: [{ bin: 'resolver', args: ['store.put', NS, 'solo-put'], input: 'solo value\n' }], normalized: false },
  { name: 'store.get', steps: [{ bin: 'resolver', args: ['store.get', NS, 'seed-get'] }], normalized: false },
  { name: 'store.list', steps: [{ bin: 'resolver', args: ['store.list', NS] }], normalized: false },
  { name: 'store.delete', steps: [{ bin: 'resolver', args: ['store.delete', NS, 'seed-del'] }], normalized: false },
  {
    name: 'store.batch',
    steps: [
      {
        bin: 'resolver',
        args: ['store.batch', NS],
        input: batchPayload([
          ['solo-batch-a', 'solo batch a\n'],
          ['solo-batch-b', 'solo batch b\n'],
        ]),
        note: 'batch of 2 puts',
      },
    ],
    normalized: false,
  },
  {
    name: 'unit.note-add',
    steps: [{ bin: 'ctx', args: ['unit', 'note', 'add', 'demo', '--what=hello from two-versions', '--about=none'] }],
    normalized: true,
  },
];

interface DiskForm {
  readonly pid: number;
  readonly header_line: string;
  readonly header_tokens: string[];
  readonly header_ok: boolean;
  readonly header_reason: string;
  readonly version: string | null;
  readonly namespace: string | null;
  readonly header_workspace: string | null;
  readonly header_workspace_matches: boolean;
  readonly pid_file: string;
  readonly pid_file_ok: boolean;
  readonly pid_file_exact: boolean;
  readonly pid_file_reason: string;
  readonly lock_folder: string;
  readonly lock_entries: string[];
  readonly stage_folder: string;
  readonly stage_entries: string[];
}

interface KillLegResult {
  readonly leg: string;
  readonly killed: Side;
  readonly recoverer: Side;
  readonly batch_actions: number;
  readonly killed_batch: Record<string, unknown>;
  readonly left_form: DiskForm;
  readonly before_recovery_keys: { a: boolean; b: boolean };
  readonly recovery_solo: Record<string, unknown>;
  readonly recovery: Record<string, unknown>;
  readonly recovery_matches_solo: boolean;
  readonly killed_keys_after: { a: boolean; b: boolean; all_or_nothing: boolean };
  readonly recovery_writes_exact: boolean;
  readonly leftovers: Record<string, unknown>;
  readonly cross_reads: Record<string, unknown>;
  readonly reads_equal: boolean;
  readonly process_gone: boolean;
  readonly timing_ms: Record<string, number>;
  readonly checks: Record<string, boolean>;
}

const killLeg = async (
  work: string,
  template: string,
  trees: Record<Side, string>,
  killed: Side,
  recoverer: Side,
  check: (label: string, ok: boolean, detail: string) => boolean,
): Promise<KillLegResult> => {
  const legName = killed === 'old' ? 'old_killed_new_recovers' : 'new_killed_old_recovers';
  const workspace = makeWorkspace(work, template, `kill-${killed}`, false);
  const ws = workspace.ws;
  const tmpdir = workspace.tmpdir;
  const start = performance.now();
  const killedKeys = [`${killed}-kill-a`, `${killed}-kill-b`];
  const killPayload = batchPayload([
    [killedKeys[0]!, `${killed} kill a\n`],
    [killedKeys[1]!, `${killed} kill b\n`],
  ]);
  const resolver = join(trees[killed], 'driver-resolver');
  const killEnv = { ...makeEnv(ws, tmpdir, killed, trees[killed]), CTX_BATCH_TEST_STOP: 'action:1' };
  const started = startCommand(resolver, ['store.batch', NS], { cwd: ws, env: killEnv, input: killPayload, detached: true, timeoutMs: 120000 });
  const pid = started.child.pid ?? -1;
  const keyA = join(ws, '.contexture/notes', `${killedKeys[0]}.md`);
  const keyB = join(ws, '.contexture/notes', `${killedKeys[1]}.md`);
  const stageDirs = (): string[] => listDirs(join(ws, '.contexture/tmp')).filter((n) => n.startsWith('store-batch.')).map((n) => join(ws, '.contexture/tmp', n));
  const waitStart = performance.now();
  let heldReady = false;
  while (performance.now() - waitStart < 30000) {
    const stages = stageDirs();
    const st = stages[0];
    if (st !== undefined && existsSync(join(st, 'log')) && !existsSync(join(st, 'val.1')) && existsSync(keyA)) {
      heldReady = true;
      break;
    }
    if (started.child.exitCode !== null) break;
    await sleep(2);
  }
  const waitMs = performance.now() - waitStart;
  let stoppedAlive = false;
  let beforeRecoveryA = false;
  let beforeRecoveryB = false;
  if (heldReady) {
    await sleep(150);
    stoppedAlive = started.child.exitCode === null && started.child.signalCode === null;
    beforeRecoveryA = existsSync(keyA);
    beforeRecoveryB = existsSync(keyB);
    if (stoppedAlive) {
      killChild(started.child, true, 'SIGKILL');
      await started.done;
    }
  } else {
    killChild(started.child, true, 'SIGKILL');
    await started.done;
  }
  const killedResult = await started.done;
  let processGone = true;
  if (pid > 0) {
    try {
      process.kill(pid, 0);
      processGone = false;
    } catch {
      processGone = true;
    }
  }
  check(`${legName}: killed batch held at action:1 and killed by group`, heldReady && stoppedAlive && killedResult.signal === 'SIGKILL', `held_ready=${heldReady} alive_at_stop=${stoppedAlive} signal=${killedResult.signal} rc=${killedResult.rc} wait_ms=${round3(waitMs)}`);
  check(`${legName}: killed process group gone`, processGone, `pid=${pid}`);

  const stagesAfterKill = stageDirs();
  const lockFolder = join(ws, '.contexture/tmp/locks', `store-${NS}.lock`);
  const lockExists = existsSync(lockFolder) && lstatSync(lockFolder).isDirectory();
  const stageExists = stagesAfterKill.length === 1;
  const lockPidBytes = lockExists && existsSync(join(lockFolder, 'pid')) ? readFileSync(join(lockFolder, 'pid')) : Buffer.alloc(0);
  const stageFolder = stagesAfterKill[0] ?? '';
  const logPath = stageFolder === '' ? '' : join(stageFolder, 'log');
  const logBytes = logPath !== '' && existsSync(logPath) ? readFileSync(logPath) : Buffer.alloc(0);
  const logText = logBytes.toString('utf8');
  const headerLine = logText.split('\n')[0] ?? '';
  const headerFull = `${headerLine}\n`;
  const parsedHeader = headerParse(headerFull);
  const parsedPid = pidFileParse(lockPidBytes);
  const lockEntries = lockExists ? listNames(lockFolder) : [];
  const stageEntries = stageExists ? listNames(stageFolder) : [];
  const wsMatches = parsedHeader.ws === ws;
  const pidMatch = parsedHeader.pid === String(pid) && parsedPid.pid === String(pid);
  const form: DiskForm = {
    pid,
    header_line: headerFull,
    header_tokens: parsedHeader.tokens,
    header_ok: parsedHeader.ok,
    header_reason: parsedHeader.reason,
    version: parsedHeader.version,
    namespace: parsedHeader.ns,
    header_workspace: parsedHeader.ws,
    header_workspace_matches: wsMatches,
    pid_file: lockPidBytes.toString('utf8'),
    pid_file_ok: parsedPid.ok,
    pid_file_exact: parsedPid.exact,
    pid_file_reason: parsedPid.reason,
    lock_folder: relOrAbs(lockFolder),
    lock_entries: lockEntries,
    stage_folder: stageFolder === '' ? '' : relOrAbs(stageFolder),
    stage_entries: stageEntries,
  };
  check(`${legName}: lock and stage remain after kill with killed pid`, lockExists && stageExists && parsedHeader.ok && parsedPid.ok && pidMatch && wsMatches, `lock=${lockExists} stage=${stageExists} pid_match=${pidMatch} header_ok=${parsedHeader.ok} pid_file_ok=${parsedPid.ok} ws_match=${wsMatches}`);
  check(`${legName}: disk form version 1 namespace ${NS} and pid file one field`, parsedHeader.version === '1' && parsedHeader.ns === NS && parsedHeader.tokens.length === 5 && parsedPid.exact, `tokens=${parsedHeader.tokens.length} version=${parsedHeader.version} pid_file=${JSON.stringify(form.pid_file)}`);
  check(`${legName}: killed batch partial before recovery (action 1 taken, action 2 not)`, beforeRecoveryA && !beforeRecoveryB, `a=${beforeRecoveryA} b=${beforeRecoveryB}`);

  const recoverySteps: StepSpec[] = [
    { bin: 'resolver', args: ['store.put', NS, `${recoverer}-after-kill-put`], input: `${recoverer} after kill put\n` },
    {
      bin: 'resolver',
      args: ['store.batch', NS],
      input: batchPayload([
        [`${recoverer}-after-kill-a`, `${recoverer} after kill a\n`],
        [`${recoverer}-after-kill-b`, `${recoverer} after kill b\n`],
      ]),
      note: 'batch of 2 puts',
    },
  ];
  const soloLabel = `kill-${killed}-recovery-solo`;
  const soloWs = makeWorkspace(work, template, soloLabel, false);
  const recoverySoloRun = await runSteps(recoverer, soloWs.ws, soloWs.tmpdir, trees[recoverer], recoverySteps);
  removeWorkspace(soloWs, false);
  const recoveryRun = await runSteps(recoverer, ws, tmpdir, trees[recoverer], recoverySteps);
  const recoveryMatchesSolo = stepsEqual(recoveryRun.results, recoverySoloRun.results);
  check(`${legName}: recovery put and batch exit 0 with exact solo bytes`, stepsAllZero(recoveryRun.results) && recoveryMatchesSolo, `diffs=${stepDiffs(recoveryRun.results, recoverySoloRun.results).join('; ') || 'none'} rc=${recoveryRun.results.map((r) => r.rc).join(',')}`);

  const afterA = existsSync(keyA);
  const afterB = existsSync(keyB);
  const allOrNothing = afterA === afterB;
  check(`${legName}: killed actions all-or-nothing rolled back to absent`, allOrNothing && !afterA && !afterB, `a=${afterA} b=${afterB}`);
  const expected = new Map<string, string>();
  for (const [k, v] of TEMPLATE_SEEDED) expected.set(k, v);
  expected.set(`${recoverer}-after-kill-put`, `${recoverer} after kill put\n`);
  expected.set(`${recoverer}-after-kill-a`, `${recoverer} after kill a\n`);
  expected.set(`${recoverer}-after-kill-b`, `${recoverer} after kill b\n`);
  const exact = keysExact(ws, expected);
  check(`${legName}: recovery writes present exact and killed keys absent`, exact.exact, `problems=${exact.problems.join(',') || 'none'} keys=${exact.count}`);
  const leftovers = findLeftovers(ws, tmpdir);
  check(`${legName}: no lock or stage left after recovery`, leftovers.locks_left.length === 0 && leftovers.stages_left.length === 0, `locks=${leftovers.locks_left.length} stages=${leftovers.stages_left.length}`);

  const expectedKeys = [...expected.keys()].sort();
  const expectedList = `${JSON.stringify({ namespace: NS, keys: expectedKeys })}\n`;
  const readGetKey = `${recoverer}-after-kill-put`;
  const readGetValue = `${recoverer} after kill put\n`;
  const oldGet = await runStep('old', ws, tmpdir, trees.old, { bin: 'resolver', args: ['store.get', NS, readGetKey] });
  const oldList = await runStep('old', ws, tmpdir, trees.old, { bin: 'resolver', args: ['store.list', NS] });
  const newGet = await runStep('new', ws, tmpdir, trees.new, { bin: 'resolver', args: ['store.get', NS, readGetKey] });
  const newList = await runStep('new', ws, tmpdir, trees.new, { bin: 'resolver', args: ['store.list', NS] });
  const readsEqual = oldGet.rc === 0 && newGet.rc === 0 && oldList.rc === 0 && newList.rc === 0 && oldGet.stdout.equals(newGet.stdout) && oldList.stdout.equals(newList.stdout) && oldGet.stdout.equals(Buffer.from(readGetValue)) && oldList.stdout.equals(Buffer.from(expectedList));
  check(`${legName}: old and new read recovery writes equal bytes`, readsEqual, `old_get=${oldGet.rc} new_get=${newGet.rc} old_list=${oldList.rc} new_list=${newList.rc} list_equal=${oldList.stdout.equals(newList.stdout)}`);
  const timing = {
    total_ms: round3(performance.now() - start),
    kill_wait_ms: round3(waitMs),
    recovery_ms: round3(recoveryRun.elapsedMs),
  };
  removeWorkspace(workspace, false);
  return {
    leg: legName,
    killed,
    recoverer,
    batch_actions: 2,
    killed_batch: {
      ...resultView(killedResult),
      wait_ms: round3(waitMs),
      held_ready: heldReady,
      alive_at_stop: stoppedAlive,
      group_killed: killedResult.signal === 'SIGKILL',
      process_gone: processGone,
      lock_remained: lockExists,
      stage_remained: stageExists,
      lock_pid_bytes: form.pid_file,
      header: headerFull,
    },
    left_form: form,
    before_recovery_keys: { a: beforeRecoveryA, b: beforeRecoveryB },
    recovery_solo: stepsView(recoverySoloRun),
    recovery: stepsView(recoveryRun),
    recovery_matches_solo: recoveryMatchesSolo,
    killed_keys_after: { a: afterA, b: afterB, all_or_nothing: allOrNothing },
    recovery_writes_exact: exact.exact,
    leftovers: { ...leftovers },
    cross_reads: {
      old_get: resultView(oldGet),
      new_get: resultView(newGet),
      old_list: resultView(oldList),
      new_list: resultView(newList),
      expected_list_sha256: sha256(expectedList),
      equal_bytes: readsEqual,
    },
    reads_equal: readsEqual,
    process_gone: processGone,
    timing_ms: timing,
    checks: {
      held_and_killed: heldReady && stoppedAlive && killedResult.signal === 'SIGKILL',
      process_gone: processGone,
      lock_stage_remain: lockExists && stageExists && pidMatch,
      disk_form: parsedHeader.version === '1' && parsedHeader.ns === NS && parsedHeader.tokens.length === 5 && parsedPid.exact && wsMatches,
      partial_before_recovery: beforeRecoveryA && !beforeRecoveryB,
      recovery_exit_solo_bytes: stepsAllZero(recoveryRun.results) && recoveryMatchesSolo,
      killed_all_or_nothing: allOrNothing && !afterA && !afterB,
      recovery_writes_exact: exact.exact,
      no_leftovers: leftovers.locks_left.length === 0 && leftovers.stages_left.length === 0,
      reads_equal: readsEqual,
    },
  };
};

interface SoloRowResult {
  readonly name: string;
  readonly normalized_tree: boolean;
  readonly old: Record<string, unknown>;
  readonly new: Record<string, unknown>;
  readonly outputs_equal: boolean;
  readonly diff_stdout: boolean;
  readonly diff_stderr: boolean;
  readonly diff_rc: boolean;
  readonly tree_exact_equal: boolean;
  readonly tree_normalized_equal: boolean;
  readonly tree_equal: boolean;
  readonly tree_diff: string[];
  readonly old_tree_exact_sha256: string;
  readonly old_tree_normalized_sha256: string;
  readonly new_tree_exact_sha256: string;
  readonly new_tree_normalized_sha256: string;
  readonly timing_ms: Record<string, number>;
}

const runSoloLeg = async (
  work: string,
  template: string,
  trees: Record<Side, string>,
  check: (label: string, ok: boolean, detail: string) => boolean,
): Promise<{ rows: SoloRowResult[]; green: boolean }> => {
  const rows: SoloRowResult[] = [];
  for (const def of SOLO_ROWS) {
    const sideRuns: Record<Side, { results: RunResult[]; elapsedMs: number; tree: TreeDigest; seconds: number }> = { old: undefined as never, new: undefined as never };
    for (const side of ['old', 'new'] as const) {
      const workspace = makeWorkspace(work, template, `solo-${def.name.replace(/\./g, '-')}-${side}`, false);
      const t0 = performance.now();
      const run = await runSteps(side, workspace.ws, workspace.tmpdir, trees[side], def.steps);
      const tree = recordTree(workspace.ws);
      sideRuns[side] = { ...run, tree, seconds: performance.now() - t0 };
      removeWorkspace(workspace, false);
    }
    const oldRun = sideRuns.old;
    const newRun = sideRuns.new;
    const oldZero = stepsAllZero(oldRun.results);
    const newZero = stepsAllZero(newRun.results);
    const diffRc = oldRun.results.length !== newRun.results.length || oldRun.results.some((r, i) => r.rc !== newRun.results[i]!.rc);
    const diffOut = oldRun.results.length !== newRun.results.length || oldRun.results.some((r, i) => !r.stdout.equals(newRun.results[i]!.stdout));
    const diffErr = oldRun.results.length !== newRun.results.length || oldRun.results.some((r, i) => !r.stderr.equals(newRun.results[i]!.stderr));
    const outputsEqual = !diffRc && !diffOut && !diffErr;
    const exactEqual = oldRun.tree.exact_sha256 === newRun.tree.exact_sha256;
    const normEqual = oldRun.tree.normalized_sha256 === newRun.tree.normalized_sha256;
    const treeEqual = def.normalized ? normEqual : exactEqual;
    const diffs = treeDiff(oldRun.tree, newRun.tree);
    check(`solo ${def.name}: old and new rc/stdout/stderr bytes equal and rc 0`, outputsEqual && oldZero && newZero, `rc=${oldZero && newZero} stdout_equal=${!diffOut} stderr_equal=${!diffErr}`);
    check(`solo ${def.name}: final record tree ${def.normalized ? 'bytes equal after clock normalization' : 'bytes equal'}`, treeEqual, `exact_equal=${exactEqual} normalized_equal=${normEqual} files=${oldRun.tree.files}/${newRun.tree.files}${diffs.length > 0 ? ` diffs=${diffs.slice(0, 5).join(',')}` : ''}`);
    rows.push({
      name: def.name,
      normalized_tree: def.normalized,
      old: { ...stepsView(oldRun), tree_exact_sha256: oldRun.tree.exact_sha256, tree_normalized_sha256: oldRun.tree.normalized_sha256, tree_files: oldRun.tree.files },
      new: { ...stepsView(newRun), tree_exact_sha256: newRun.tree.exact_sha256, tree_normalized_sha256: newRun.tree.normalized_sha256, tree_files: newRun.tree.files },
      outputs_equal: outputsEqual,
      diff_stdout: diffOut,
      diff_stderr: diffErr,
      diff_rc: diffRc,
      tree_exact_equal: exactEqual,
      tree_normalized_equal: normEqual,
      tree_equal: treeEqual,
      tree_diff: diffs.slice(0, 20),
      old_tree_exact_sha256: oldRun.tree.exact_sha256,
      old_tree_normalized_sha256: oldRun.tree.normalized_sha256,
      new_tree_exact_sha256: newRun.tree.exact_sha256,
      new_tree_normalized_sha256: newRun.tree.normalized_sha256,
      timing_ms: { old: round3(oldRun.seconds), new: round3(newRun.seconds) },
    });
  }
  return { rows, green: rows.every((r) => r.outputs_equal && r.tree_equal) };
};

interface ConcurrentRound {
  readonly mode: 'normal' | 'fallback';
  readonly round: number;
  readonly first_started: Side;
  readonly old: Record<string, unknown>;
  readonly new: Record<string, unknown>;
  readonly old_matches_solo: boolean;
  readonly new_matches_solo: boolean;
  readonly both_exit_zero: boolean;
  readonly final_tree_exact_sha256: string;
  readonly final_tree_normalized_sha256: string;
  readonly sequential_tree_exact_sha256: string;
  readonly sequential_tree_normalized_sha256: string;
  readonly tree_equal: boolean;
  readonly tree_normalized_equal: boolean;
  readonly tree_diff: string[];
  readonly keys_exact: boolean;
  readonly keys_problems: string[];
  readonly key_count: number;
  readonly cross_reads: Record<string, unknown>;
  readonly reads_equal: boolean;
  readonly leftovers: Record<string, unknown>;
  readonly timing_ms: Record<string, number>;
  readonly writer_spans_ms: Record<string, number>;
}

const runConcurrentLeg = async (
  work: string,
  template: string,
  trees: Record<Side, string>,
  check: (label: string, ok: boolean, detail: string) => boolean,
): Promise<{ solo_writers: Record<string, unknown>; sequential: Record<string, unknown>; rounds: ConcurrentRound[]; green: boolean }> => {
  const soloWriter: Record<Side, { run: { results: RunResult[]; elapsedMs: number }; tree: TreeDigest }> = { old: undefined as never, new: undefined as never };
  for (const side of ['old', 'new'] as const) {
    const w = makeWorkspace(work, template, `writer-solo-${side}`, false);
    const run = await runSteps(side, w.ws, w.tmpdir, trees[side], writerSteps(side));
    const tree = recordTree(w.ws);
    soloWriter[side] = { run, tree };
    removeWorkspace(w, false);
    check(`concurrent writer solo ${side}: exits 0`, stepsAllZero(run.results), `rc=${run.results.map((r) => r.rc).join(',')}`);
  }
  const sequentialReference: Record<'normal' | 'fallback', { tree: TreeDigest; oldRun: { results: RunResult[]; elapsedMs: number }; newRun: { results: RunResult[]; elapsedMs: number } }> = { normal: undefined as never, fallback: undefined as never };
  for (const mode of ['normal', 'fallback'] as const) {
    const w = makeWorkspace(work, template, `sequential-${mode}`, mode === 'fallback');
    const oldRun = await runSteps('old', w.ws, w.tmpdir, trees.old, writerSteps('old'));
    const newRun = await runSteps('new', w.ws, w.tmpdir, trees.new, writerSteps('new'));
    const tree = recordTree(w.ws);
    sequentialReference[mode] = { tree, oldRun, newRun };
    removeWorkspace(w, mode === 'fallback');
    check(`concurrent sequential reference ${mode}: old then new exit 0`, stepsAllZero(oldRun.results) && stepsAllZero(newRun.results), `old=${oldRun.results.map((r) => r.rc).join(',')} new=${newRun.results.map((r) => r.rc).join(',')}`);
  }
  const rounds: ConcurrentRound[] = [];
  for (const mode of ['normal', 'fallback'] as const) {
    for (let round = 0; round < 5; round += 1) {
      const label = `concurrent-${mode}-r${round + 1}`;
      const w = makeWorkspace(work, template, label, mode === 'fallback');
      const first: Side = round % 2 === 0 ? 'old' : 'new';
      const t0 = performance.now();
      const starts: Record<Side, number> = { old: 0, new: 0 };
      const startSide = (side: Side): Promise<{ results: RunResult[]; elapsedMs: number }> => {
        starts[side] = performance.now() - t0;
        return side === 'old' ? runSteps('old', w.ws, w.tmpdir, trees.old, writerSteps('old')) : runSteps('new', w.ws, w.tmpdir, trees.new, writerSteps('new'));
      };
      const firstPromise = startSide(first);
      const secondPromise = startSide(first === 'old' ? 'new' : 'old');
      const firstResult = await firstPromise;
      const secondResult = await secondPromise;
      const oldResult = first === 'old' ? firstResult : secondResult;
      const newResult = first === 'new' ? firstResult : secondResult;
      const elapsed = performance.now() - t0;
      const oldStart = starts.old;
      const newStart = starts.new;
      const oldEnd = oldStart + oldResult.elapsedMs;
      const newEnd = newStart + newResult.elapsedMs;
      const overlap = Math.max(0, Math.min(oldEnd, newEnd) - Math.max(oldStart, newStart));
      const oldMatchesSolo = stepsEqual(oldResult.results, soloWriter.old.run.results);
      const newMatchesSolo = stepsEqual(newResult.results, soloWriter.new.run.results);
      const bothZero = stepsAllZero(oldResult.results) && stepsAllZero(newResult.results);
      check(`concurrent ${mode} round ${round + 1}: both writers exit 0 with exact solo stdout/stderr`, bothZero && oldMatchesSolo && newMatchesSolo, `first=${first} old_diffs=${stepDiffs(oldResult.results, soloWriter.old.run.results).join('; ') || 'none'} new_diffs=${stepDiffs(newResult.results, soloWriter.new.run.results).join('; ') || 'none'}`);

      const finalTree = recordTree(w.ws);
      const ref = sequentialReference[mode].tree;
      const exactEqual = finalTree.exact_sha256 === ref.exact_sha256;
      const normEqual = finalTree.normalized_sha256 === ref.normalized_sha256;
      const diffs = treeDiff(finalTree, ref);
      check(`concurrent ${mode} round ${round + 1}: final record tree equals sequential reference`, exactEqual, `exact_equal=${exactEqual} normalized_equal=${normEqual} files=${finalTree.files}/${ref.files}${diffs.length > 0 ? ` diffs=${diffs.slice(0, 5).join(',')}` : ''}`);

      const expected = new Map<string, string>();
      for (const [k, v] of TEMPLATE_SEEDED) expected.set(k, v);
      expected.delete('old-del');
      expected.delete('new-del');
      for (const [k, v] of writerExpectedValues('old')) expected.set(k, v);
      for (const [k, v] of writerExpectedValues('new')) expected.set(k, v);
      const exactKeys = keysExact(w.ws, expected);
      check(`concurrent ${mode} round ${round + 1}: all keys present exact`, exactKeys.exact, `keys=${exactKeys.count} problems=${exactKeys.problems.join(',') || 'none'}`);

      const expectedKeys = [...expected.keys()].sort();
      const expectedList = `${JSON.stringify({ namespace: NS, keys: expectedKeys })}\n`;
      const reads: { reader: Side; against: Side; getKey: string; getValue: string }[] = [
        { reader: 'old', against: 'new', getKey: 'new-put-1', getValue: 'new put one\n' },
        { reader: 'old', against: 'new', getKey: 'new-b-001', getValue: 'new batch 001\n' },
        { reader: 'new', against: 'old', getKey: 'old-put-1', getValue: 'old put one\n' },
        { reader: 'new', against: 'old', getKey: 'old-b-001', getValue: 'old batch 001\n' },
      ];
      const readRows: Record<string, unknown>[] = [];
      let readsEqual = true;
      for (const rd of reads) {
        const get = await runStep(rd.reader, w.ws, w.tmpdir, trees[rd.reader], { bin: 'resolver', args: ['store.get', NS, rd.getKey] });
        const okGet = get.rc === 0 && get.stdout.equals(Buffer.from(rd.getValue)) && get.stderr.length === 0;
        readsEqual &&= okGet;
        readRows.push({ reader: rd.reader, against: rd.against, op: 'store.get', key: rd.getKey, ...resultView(get), matches: okGet });
      }
      const oldList = await runStep('old', w.ws, w.tmpdir, trees.old, { bin: 'resolver', args: ['store.list', NS] });
      const newList = await runStep('new', w.ws, w.tmpdir, trees.new, { bin: 'resolver', args: ['store.list', NS] });
      const listEqual = oldList.rc === 0 && newList.rc === 0 && oldList.stdout.equals(newList.stdout) && oldList.stdout.equals(Buffer.from(expectedList)) && oldList.stderr.length === 0 && newList.stderr.length === 0;
      readsEqual &&= listEqual;
      readRows.push({ reader: 'old', op: 'store.list', ...resultView(oldList), expected_sha256: sha256(expectedList), matches: oldList.stdout.equals(Buffer.from(expectedList)) });
      readRows.push({ reader: 'new', op: 'store.list', ...resultView(newList), expected_sha256: sha256(expectedList), matches: newList.stdout.equals(Buffer.from(expectedList)) });
      check(`concurrent ${mode} round ${round + 1}: old and new read each other equal bytes`, readsEqual, `gets_equal=${readRows.filter((r) => r.op === 'store.get').every((r) => r.matches === true)} list_equal=${listEqual}`);

      const leftovers = findLeftovers(w.ws, w.tmpdir);
      check(`concurrent ${mode} round ${round + 1}: no lock and no store-batch left`, leftovers.locks_left.length === 0 && leftovers.stages_left.length === 0, `locks=${leftovers.locks_left.length} stages=${leftovers.stages_left.length} scanned=${leftovers.scanned.length}`);
      removeWorkspace(w, mode === 'fallback');
      rounds.push({
        mode,
        round: round + 1,
        first_started: first,
        old: stepsView(oldResult),
        new: stepsView(newResult),
        old_matches_solo: oldMatchesSolo,
        new_matches_solo: newMatchesSolo,
        both_exit_zero: bothZero,
        final_tree_exact_sha256: finalTree.exact_sha256,
        final_tree_normalized_sha256: finalTree.normalized_sha256,
        sequential_tree_exact_sha256: ref.exact_sha256,
        sequential_tree_normalized_sha256: ref.normalized_sha256,
        tree_equal: exactEqual,
        tree_normalized_equal: normEqual,
        tree_diff: diffs.slice(0, 20),
        keys_exact: exactKeys.exact,
        keys_problems: exactKeys.problems,
        key_count: exactKeys.count,
        cross_reads: { rows: readRows, equal: readsEqual },
        reads_equal: readsEqual,
        leftovers,
        timing_ms: {
          total: round3(elapsed),
          old_writer: round3(oldResult.elapsedMs),
          new_writer: round3(newResult.elapsedMs),
        },
        writer_spans_ms: {
          old_start: round3(oldStart),
          new_start: round3(newStart),
          old_end: round3(oldEnd),
          new_end: round3(newEnd),
          overlap: round3(overlap),
        },
      });
    }
  }
  const green = rounds.every((r) => r.both_exit_zero && r.old_matches_solo && r.new_matches_solo && r.tree_equal && r.keys_exact && r.reads_equal && (r.leftovers as { locks_left: string[]; stages_left: string[] }).locks_left.length === 0 && (r.leftovers as { stages_left: string[] }).stages_left.length === 0);
  return {
    solo_writers: {
      old: { ...stepsView(soloWriter.old.run), tree_exact_sha256: soloWriter.old.tree.exact_sha256, tree_normalized_sha256: soloWriter.old.tree.normalized_sha256 },
      new: { ...stepsView(soloWriter.new.run), tree_exact_sha256: soloWriter.new.tree.exact_sha256, tree_normalized_sha256: soloWriter.new.tree.normalized_sha256 },
    },
    sequential: {
      normal: { tree_exact_sha256: sequentialReference.normal.tree.exact_sha256, tree_normalized_sha256: sequentialReference.normal.tree.normalized_sha256, old: stepsView(sequentialReference.normal.oldRun), new: stepsView(sequentialReference.normal.newRun) },
      fallback: { tree_exact_sha256: sequentialReference.fallback.tree.exact_sha256, tree_normalized_sha256: sequentialReference.fallback.tree.normalized_sha256, old: stepsView(sequentialReference.fallback.oldRun), new: stepsView(sequentialReference.fallback.newRun) },
    },
    rounds,
    green,
  };
};

const diskFormComparison = (oldForm: DiskForm, newForm: DiskForm): Record<string, unknown> => {
  const shape = (f: DiskForm): Record<string, unknown> => ({
    token0: f.header_tokens[0] ?? null,
    token1: f.version,
    token3: f.namespace,
    token_count: f.header_tokens.length,
    header_ok: f.header_ok,
    pid_file_ok: f.pid_file_ok,
    pid_file_exact: f.pid_file_exact,
    lock_entries: f.lock_entries,
    stage_entries: f.stage_entries,
  });
  const oldShape = shape(oldForm);
  const newShape = shape(newForm);
  const sameForms = JSON.stringify(oldShape) === JSON.stringify(newShape) && oldForm.header_ok && newForm.header_ok && oldForm.pid_file_exact && newForm.pid_file_exact && oldForm.header_workspace_matches && newForm.header_workspace_matches;
  return {
    old_left: oldForm,
    new_left: newForm,
    old_shape: oldShape,
    new_shape: newShape,
    stage_entries_equal: JSON.stringify(oldForm.stage_entries) === JSON.stringify(newForm.stage_entries),
    lock_entries_equal: JSON.stringify(oldForm.lock_entries) === JSON.stringify(newForm.lock_entries),
    version_is_1_both: oldForm.version === '1' && newForm.version === '1',
    namespace_is_notes_both: oldForm.namespace === NS && newForm.namespace === NS,
    header_five_tokens_both: oldForm.header_tokens.length === 5 && newForm.header_tokens.length === 5,
    pid_file_one_field_both: oldForm.pid_file_exact && newForm.pid_file_exact,
    workspace_matches_both: oldForm.header_workspace_matches && newForm.header_workspace_matches,
    same_forms: sameForms,
  };
};

const dryRunLines = (paths: Paths, trees: { old: string; new: string }, work: string): string[] => {
  const t = (p: string): string => relOrAbs(p);
  const lines: string[] = [];
  lines.push(`two-versions: dry-run: worktree ${ROOT}`);
  lines.push(`two-versions: dry-run: before ${t(paths.before)} sha256 ${BEFORE_SHA}`);
  lines.push(`two-versions: dry-run: after ${t(paths.after)}`);
  lines.push(`two-versions: dry-run: scratch ${t(paths.scratch)}; work ${t(work)}`);
  lines.push(`two-versions: dry-run: old tree ${t(trees.old)}: copy before binary to plain files ${ENTRIES.join(' ')}`);
  lines.push(`two-versions: dry-run: new tree ${t(trees.new)}: copy after binary to plain files ${ENTRIES.join(' ')}`);
  lines.push(`two-versions: dry-run: template workspace ${t(join(work, 'template'))}: .contexture/config record.format: 2; modules notes/store/unit data; notes namespace root .contexture/notes key <p...>; notes store container declaration; unit/scope/note declarations and demo unit; seeded notes keys ${TEMPLATE_SEEDED.map(([k]) => k).join(',')}; workspace driver copy of before binary`);
  for (const row of SOLO_ROWS) {
    lines.push(`two-versions: dry-run: leg solo ${row.name}: ${row.steps.map((s) => `${s.bin} ${s.args.join(' ')}${s.input === undefined ? '' : ` < ${JSON.stringify(s.input.slice(0, 60))}`}`).join(' ; ')} on fresh old and new copies; compare rc/stdout/stderr ${row.normalized ? 'bytes and normalized tree' : 'bytes and exact tree'}`);
  }
  lines.push(`two-versions: dry-run: leg concurrent: old/new writer each runs resolver ${writerSteps('old').map((s) => `${s.args.join(' ')}`).join(' ; ')} on notes namespace; 5 rounds each normal drawer tmp and fallback tmp (chmod .contexture/tmp 0555, shared TMPDIR/contexture-$USER); CTX_STORE_RESOLVER=${t(join(trees.old, 'driver-resolver'))} for old side, unset for new side; cwd shared workspace; compare exact solo bytes, sequential reference tree, key set, cross reads, no lock or stage left`);
  lines.push(`two-versions: dry-run: leg old_killed_new_recovers: old resolver store.batch ${NS} with CTX_BATCH_TEST_STOP=action:1 and 2 puts; wait stage/log and action 1 effect; SIGKILL process group; assert lock pid and stage remain; new resolver store.put and store.batch recover; assert solo bytes, all-or-nothing killed keys, new writes present, no lock/stage, old read same`);
  lines.push(`two-versions: dry-run: leg new_killed_old_recovers: new resolver store.batch ${NS} with CTX_BATCH_TEST_STOP=action:1 and 2 puts; SIGKILL process group; assert lock pid and stage remain; old resolver store.put and store.batch recover; assert solo bytes, all-or-nothing killed keys, old writes present, no lock/stage, new read same`);
  lines.push(`two-versions: dry-run: leg disk_form_interchange: parse stage log header line posix-batch 1 <pid> ${NS} <escaped ws> and lock pid file <pid>\\n left by old and new before recovery; assert version 1, namespace ${NS}, five tokens, one pid field, same forms`);
  lines.push(`two-versions: dry-run: results out ${t(paths.out)}`);
  lines.push('two-versions: dry-run: no product invoked');
  return lines;
};

const runSelfTest = (): number => {
  const scratch = join(TEMP_ROOT, 'step-five-two-versions/selftest');
  rmSync(scratch, { recursive: true, force: true });
  ensureDir(scratch);
  const lines: string[] = [];
  let pass = true;
  const record = (name: string, green: boolean, detail: string): void => {
    lines.push(`two-versions self-test: ${name}: ${green ? 'green' : 'RED'} (${detail})`);
    if (!green) pass = false;
  };
  const fakeBefore = join(scratch, 'fake-before');
  const fakeAfter = join(scratch, 'fake-after');
  writeFileSync(fakeBefore, 'not the program of before\n');
  writeFileSync(fakeAfter, 'not the branch program\n');
  const spawnSelf = (args: readonly string[]): { status: number | null; out: string; err: string } => {
    const r = spawnSync(process.execPath, [SELF, ...args], { cwd: ROOT, encoding: 'utf8' });
    return { status: r.status, out: r.stdout ?? '', err: r.stderr ?? '' };
  };
  const outside = spawnSelf(['--dry-run', `--before=${fakeBefore}`, `--after=${fakeAfter}`, '--scratch=/tmp/outside-two-versions']);
  record('path outside worktree refuses rc 2', outside.status === 2 && outside.err.includes('must stay inside the worktree'), `rc=${outside.status} stderr=${outside.err.trim().split('\n')[0] ?? ''}`);
  const outsideScratch = spawnSelf(['--dry-run', `--before=${fakeBefore}`, `--after=${fakeAfter}`, `--scratch=${join(ROOT, 'storage-wave/README.md')}`]);
  record('scratch outside .contexture/tmp refuses rc 2', outsideScratch.status === 2 && outsideScratch.err.includes('.contexture/tmp'), `rc=${outsideScratch.status}`);
  const badBefore = spawnSelf(['--dry-run', `--before=${fakeBefore}`, `--after=${fakeAfter}`, `--scratch=${join(scratch, 'run')}`]);
  record('before sha256 mismatch refuses rc 2', badBefore.status === 2 && badBefore.err.includes('sha256 mismatch'), `rc=${badBefore.status} stderr=${badBefore.err.trim().split('\n')[0] ?? ''}`);
  const missingAfter = spawnSelf(['--dry-run', `--before=${fakeBefore}`, `--after=${join(scratch, 'missing')}`, `--scratch=${join(scratch, 'run')}`]);
  record('missing after refuses rc 2', missingAfter.status === 2, `rc=${missingAfter.status}`);
  const headerOk = headerParse('posix-batch 1 4242 notes /a/b/ws\n');
  const headerVersion = headerParse('posix-batch 2 4242 notes /a/b/ws\n');
  const headerExtra = headerParse('posix-batch 1 4242 notes /a/b/ws extra\n');
  record('stage header parser accepts posix-batch 1 five fields', headerOk.ok && headerOk.version === '1' && headerOk.pid === '4242' && headerOk.ns === NS && headerOk.ws === '/a/b/ws', headerOk.reason);
  record('stage header parser rejects wrong version and extra field', !headerVersion.ok && headerVersion.version === '2' && !headerExtra.ok, `version_ok=${headerVersion.ok} extra_ok=${headerExtra.ok}`);
  const pidOk = pidFileParse(Buffer.from('4242\n'));
  const pidExtra = pidFileParse(Buffer.from('4242 extra\n'));
  const pidNoNewline = pidFileParse(Buffer.from('4242'));
  record('pid file parser accepts one pid and newline only', pidOk.ok && pidOk.exact && pidOk.pid === '4242' && !pidExtra.ok && !pidNoNewline.ok, `ok=${pidOk.ok} extra_ok=${pidExtra.ok} nonewline_ok=${pidNoNewline.ok}`);
  const sample = Buffer.from('_born: "2026-12-25T08:00:00.000000Z"\nchanged: "2026-12-25T08:00:00.123456Z"\nfingerprint: "' + 'a'.repeat(64) + '"\nplain: x\n');
  const norm = normalizeBytes(sample).toString('utf8');
  const stable = normalizeBytes(Buffer.from('plain: x\n')).toString('utf8');
  record('clock normalization masks timestamps and fingerprints only', norm.includes('<TIMESTAMP>') && norm.includes('<FINGERPRINT>') && norm.includes('plain: x') && stable === 'plain: x\n', norm.replace(/\n/g, ' | '));
  const b64 = batchPayload([['k', 'v\n']]);
  record('batch payload is action/key/value_b64 lines', b64 === `action=put\nkey=k\nvalue_b64=${Buffer.from('v\n').toString('base64')}\n`, JSON.stringify(b64));
  const plan = dryRunLines({ before: DEFAULT_BEFORE, after: DEFAULT_AFTER, scratch: DEFAULT_SCRATCH, out: DEFAULT_OUT }, { old: join(scratch, 'trees/old'), new: join(scratch, 'trees/new') }, join(scratch, 'work'));
  record('dry-run plan names all legs and invokes no product', plan.some((l) => l.includes('leg solo')) && plan.some((l) => l.includes('leg concurrent')) && plan.some((l) => l.includes('old_killed_new_recovers')) && plan.some((l) => l.includes('new_killed_old_recovers')) && plan.some((l) => l.includes('disk_form_interchange')) && plan[plan.length - 1] === 'two-versions: dry-run: no product invoked', `lines=${plan.length}`);
  for (const line of lines) process.stdout.write(`${line}\n`);
  for (const line of plan) process.stdout.write(`${line}\n`);
  rmSync(scratch, { recursive: true, force: true });
  return pass ? 0 : 1;
};

const main = async (): Promise<number> => {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.selfTest) return runSelfTest();
  const { paths } = opts;
  if (opts.dryRun) {
    validatePaths(paths);
    const work = join(paths.scratch, 'work');
    const lines = dryRunLines(paths, { old: join(work, 'trees/old'), new: join(work, 'trees/new') }, work);
    for (const line of lines) process.stdout.write(`${line}\n`);
    return 0;
  }
  validatePaths(paths);
  const selected: LegName[] = opts.only.length === 0 ? ['solo', 'concurrent', 'kills', 'forms'] : [...new Set(opts.only)];
  const full = opts.only.length === 0;
  const beforeStat = statSync(paths.before);
  const beforeShaStart = sha256File(paths.before);
  const afterSha = sha256File(paths.after);
  const work = join(paths.scratch, 'work');
  rmSync(paths.scratch, { recursive: true, force: true });
  ensureDir(work);
  const trees: Record<Side, string> = { old: join(work, 'trees/old'), new: join(work, 'trees/new') };
  const template = join(work, 'template');
  const failures: string[] = [];
  const checkCounts = { green: 0, red: 0 };
  const head = gitHead();
  const check = (label: string, ok: boolean, detail: string): boolean => {
    process.stdout.write(`two-versions: ${label}: ${ok ? 'green' : 'RED'} (${detail})\n`);
    if (ok) checkCounts.green += 1;
    else {
      checkCounts.red += 1;
      failures.push(`${label}: ${detail}`);
    }
    return ok;
  };
  let results: Record<string, unknown> = {};
  try {
    const treeFilesOld = stageProgramTree(trees.old, paths.before);
    const treeFilesNew = stageProgramTree(trees.new, paths.after);
    stageTemplate(template, paths.before);
    check('program trees staged as plain copies', ENTRIES.every((n) => !lstatSync(join(trees.old, n)).isSymbolicLink() && !lstatSync(join(trees.new, n)).isSymbolicLink()) && treeFilesOld.length === 8 && treeFilesNew.length === 8, `old=${treeFilesOld.length} new=${treeFilesNew.length} entries=${ENTRIES.join(',')}`);
    check('template workspace format 2 staged under scratch', readFileSync(join(template, '.contexture/config'), 'utf8') === 'record.format: 2\n', `scratch=${relOrAbs(paths.scratch)}`);
    const oldEnvProbe = makeEnv('/w', '/t', 'old', '/old');
    const newEnvProbe = makeEnv('/w', '/t', 'new', '/new');
    check(
      'old env carries CTX_STORE_RESOLVER and new env leaves it unset',
      oldEnvProbe.CTX_STORE_RESOLVER === '/old/driver-resolver' && !('CTX_STORE_RESOLVER' in newEnvProbe) && newEnvProbe.CTX_CEILING_DIRECTORIES === '/w',
      `old=${oldEnvProbe.CTX_STORE_RESOLVER ?? 'missing'} new=${'CTX_STORE_RESOLVER' in newEnvProbe ? 'set' : 'unset'}`,
    );

    let soloRows: SoloRowResult[] = [];
    let soloGreen = false;
    if (selected.includes('solo')) {
      const solo = await runSoloLeg(work, template, trees, check);
      soloRows = solo.rows;
      soloGreen = solo.green;
    }
    let concurrent: { solo_writers: Record<string, unknown>; sequential: Record<string, unknown>; rounds: ConcurrentRound[]; green: boolean } | null = null;
    if (selected.includes('concurrent')) {
      concurrent = await runConcurrentLeg(work, template, trees, check);
    }
    let oldKill: KillLegResult | null = null;
    let newKill: KillLegResult | null = null;
    if (selected.includes('kills') || selected.includes('forms')) {
      oldKill = await killLeg(work, template, trees, 'old', 'new', check);
      newKill = await killLeg(work, template, trees, 'new', 'old', check);
    }
    let forms: Record<string, unknown> | null = null;
    if (selected.includes('forms') && oldKill !== null && newKill !== null) {
      forms = diskFormComparison(oldKill.left_form, newKill.left_form);
      check('disk form interchange: old and new leave the same parseable form', forms.same_forms === true, `old_shape=${JSON.stringify(forms.old_shape)} new_shape=${JSON.stringify(forms.new_shape)}`);
    }
    const beforeStatAfter = statSync(paths.before);
    const beforeShaEnd = sha256File(paths.before);
    const beforeUnchanged = beforeShaStart === beforeShaEnd && beforeShaBefore(beforeStat, beforeStatAfter);
    check('program of before stays read-only and unchanged', beforeUnchanged, `sha_equal=${beforeShaStart === beforeShaEnd} mode_equal=${(beforeStat.mode & 0o777) === (beforeStatAfter.mode & 0o777)}`);
    results = {
      schema: SCHEMA,
      unit: 'storage-inside-the-process',
      step: 'five',
      lane: 'harden-step-five',
      cut: CUT,
      date: new Date().toISOString(),
      worktree_head: head,
      worktree: '.',
      provenance: {
        measurement_head: head,
        measurement_head_note: 'git HEAD when the tool ran; the after binary is a release build of the product source at this head, storage-wave edits not changing the product binary',
        after_path_note: 'after.path is the scratch release build path under .contexture/tmp, removed by cleanup; a release build of ctx at measurement_head has after.sha256',
      },
      binaries: {
        before: {
          path: relOrAbs(paths.before),
          sha256: beforeShaStart,
          pinned_sha256: BEFORE_SHA,
          matches_pin: beforeShaStart === BEFORE_SHA,
          bytes: beforeStat.size,
          mode: (beforeStat.mode & 0o777).toString(8),
          mode_after: (beforeStatAfter.mode & 0o777).toString(8),
          sha256_after: beforeShaEnd,
          unchanged_readonly: beforeUnchanged,
        },
        after: {
          path: relOrAbs(paths.after),
          sha256: afterSha,
          bytes: statSync(paths.after).size,
        },
      },
      invocation: {
        argv: process.argv.slice(2),
        scratch: relOrAbs(paths.scratch),
        only: selected,
      },
      environment: {
        old: {
          executable: relOrAbs(join(trees.old, 'ctx')),
          driver_resolver: relOrAbs(join(trees.old, 'driver-resolver')),
          CTX_STORE_RESOLVER: relOrAbs(join(trees.old, 'driver-resolver')),
          behavior: 'old ctx and resolver launched from old tree; workspace driver copy of the program of before runs as the old resolver child',
        },
        new: {
          executable: relOrAbs(join(trees.new, 'ctx')),
          driver_resolver: relOrAbs(join(trees.new, 'driver-resolver')),
          CTX_STORE_RESOLVER: 'unset',
          behavior: 'new ctx and resolver launched from new tree with CTX_STORE_RESOLVER unset; file driver called in process',
        },
        workspace: {
          format: 2,
          notes_namespace: 'root .contexture/notes, suffix .md, key <p...>',
          store_container: 'notes declared in store namespace _decl/notes',
          unit_declarations: '_decl/unit, _decl/unit/scope, _decl/unit/note and demo unit record',
          seeded_keys: TEMPLATE_SEEDED.map(([k]) => k),
          old_driver_copy: 'template .contexture/storage/drivers/posix/driver is a plain copy of the program of before',
        },
        child_env: 'built fresh per command: PATH, HOME, USER, TZ, LC_ALL, TMPDIR, TEMP, TMP inside scratch, CTX_CEILING_DIRECTORIES=<workspace>; no CTX_DIR, CTX_ROOT, CTX_STORE_ROOT, CTX_HELP, CTX_STORAGE_MOVE, CTX_SCRATCH_ROOT',
        batch_test_stop: 'CTX_BATCH_TEST_STOP=action:1 on killed batch legs only',
      },
      normalization: 'record tree excludes .contexture/tmp; normalized tree replaces RFC3339 UTC timestamps with <TIMESTAMP> and fingerprint lines with <FINGERPRINT>; raw driver rows compare exact bytes, record-plan rows compare normalized tree bytes and exact stdout/stderr',
      selected_legs: selected,
      solo: { rows: soloRows, green: soloGreen },
      concurrent: concurrent === null ? null : { batch_actions: WRITER_BATCH_ACTIONS, ...concurrent },
      old_killed_new_recovers: oldKill,
      new_killed_old_recovers: newKill,
      disk_form_interchange: forms,
      cleanup: { scratch: relOrAbs(paths.scratch), removed: !opts.keepScratch },
      checks: { green: checkCounts.green, red: checkCounts.red },
      failures,
      all_green: failures.length === 0,
    };
  } finally {
    if (!opts.keepScratch) rmSync(paths.scratch, { recursive: true, force: true });
  }
  const writeResults = full || opts.outGiven;
  if (writeResults) {
    const outPath = assertInside(paths.out, '--out');
    if (existsSync(dirname(outPath))) {
      writeFileSync(outPath, `${JSON.stringify(results, null, 2)}\n`);
      const sha = sha256File(outPath);
      process.stdout.write(`two-versions: results ${relOrAbs(outPath)} sha256 ${sha}\n`);
    } else {
      check('results output folder exists', false, relOrAbs(outPath));
      results = { ...results, all_green: false };
    }
  }
  if (failures.length === 0) {
    process.stdout.write(`two-versions: ok (legs ${selected.join(',')}, all checks green)\n`);
    return 0;
  }
  process.stdout.write(`two-versions: FAIL (${failures.length} checks red: ${failures.map((f) => f.split(':')[0]).join(', ')})\n`);
  return 1;
};

const beforeShaBefore = (a: Stats, b: Stats): boolean =>
  a.mode === b.mode && a.size === b.size && a.mtimeMs === b.mtimeMs && (a.mode & 0o777) === (b.mode & 0o777);

main()
  .then((code) => process.exit(code))
  .catch((e: unknown) => {
    if (e instanceof ToolError) {
      process.stderr.write(`two-versions: error: ${e.message}\n`);
      process.exit(e.exitCode);
    }
    process.stderr.write(`two-versions: internal error: ${e instanceof Error ? e.stack ?? e.message : String(e)}\n`);
    process.exit(2);
  });
