#!/usr/bin/env bun
// Step one's census: the 15 pinned daily verbs on a scratch workspace copy, run once with the
// three CTX_TEST_ counter files and once with them unset for inert equality, then one warm and five
// timed runs env-unset; the heaviest unit by load page count; the load page traces; and the search
// listing through storage-wave/bin/resolver-tap.ts.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { accessSync, chmodSync, constants, cpSync, existsSync, mkdirSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)));
const SELF = fileURLToPath(import.meta.url);
const TEMP_ROOT = join(ROOT, '.contexture/tmp');
const TASK_ADDR = 'unit#storage-inside-the-process/task/count-what-starts-with-a-counter-that-can-see-it';

interface RowDef {
  readonly name: string;
  readonly argv: readonly string[];
  readonly fresh: boolean;
}

export const ROW_DEFS: readonly RowDef[] = [
  { name: 'version', argv: ['--version'], fresh: false },
  { name: 'unit-list', argv: ['unit', 'list'], fresh: false },
  { name: 'unit-load-page1', argv: ['unit', 'load', '<heaviest>', '1'], fresh: false },
  { name: 'unit-load-last', argv: ['unit', 'load', '<heaviest>', '<last>'], fresh: false },
  { name: 'unit-get-task', argv: ['unit', 'get', TASK_ADDR], fresh: false },
  { name: 'unit-board', argv: ['unit', 'board', 'storage-inside-the-process'], fresh: false },
  { name: 'unit-search', argv: ['unit', 'search', 'record', '--limit=20'], fresh: false },
  { name: 'unit-refs-to', argv: ['unit', 'refs-to', TASK_ADDR], fresh: false },
  { name: 'unit-note-add', argv: ['unit', 'note', 'add', 'storage-inside-the-process', '--what=census before probe'], fresh: true },
  { name: 'unit-diagnose', argv: ['unit', 'diagnose'], fresh: false },
  { name: 'store-get-detail', argv: ['store', 'get', 'detail/unified-ecosystem--build-storage-called-inside-the-process--11'], fresh: false },
  { name: 'store-list-containers', argv: ['store', 'list', 'containers'], fresh: false },
  { name: 'store-search-inside', argv: ['store', 'search', 'inside', '--container=detail', '--limit=20'], fresh: false },
  { name: 'config-get-search-timeout', argv: ['config', 'get', 'search.timeout'], fresh: false },
  { name: 'rhythm-list', argv: ['rhythm', 'list'], fresh: false },
];

export const parsePageCount = (stdout: string): number => {
  const incomplete = /LOAD INCOMPLETE \(page (\d+) of (\d+)\)/.exec(stdout);
  if (incomplete !== null) {
    const page = Number(incomplete[1]);
    const total = Number(incomplete[2]);
    if (Number.isSafeInteger(page) && Number.isSafeInteger(total) && page >= 1 && total >= 1 && page <= total) return total;
    throw new Error(`malformed load page count line: ${incomplete[0]}`);
  }
  const complete = /LOAD COMPLETE: pages (\d+)\/(\d+)/.exec(stdout);
  if (complete !== null) {
    const page = Number(complete[1]);
    const total = Number(complete[2]);
    if (Number.isSafeInteger(page) && Number.isSafeInteger(total) && total >= 1 && page === total) return total;
    throw new Error(`malformed LOAD COMPLETE page line: ${complete[0]}`);
  }
  throw new Error('malformed load output: no page count line');
};

export const parseActiveUnits = (stdout: string): string[] => {
  const names: string[] = [];
  for (const line of stdout.split('\n')) {
    if (line === '' || line.startsWith(' ') || line.startsWith('\t')) continue;
    if (line.startsWith('closed:')) continue;
    if (/^[A-Za-z0-9._-]+$/.test(line)) names.push(line);
  }
  return [...new Set(names)];
};

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);
const isStr = (v: unknown): v is string => typeof v === 'string';
const isStrArr = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => isStr(x));
const isIntAtLeast = (v: unknown, min: number): v is number =>
  typeof v === 'number' && Number.isSafeInteger(v) && v >= min;

const round3 = (n: number): number => Math.round(n * 1000) / 1000;
const statsOf = (runs: readonly number[]): { median_ms: number; min_ms: number; max_ms: number } => {
  const sorted = [...runs].sort((a, b) => a - b);
  const n = sorted.length;
  const mid = n % 2 === 1 ? sorted[(n - 1) / 2]! : (sorted[n / 2 - 1]! + sorted[n / 2]!) / 2;
  return { median_ms: round3(mid), min_ms: round3(sorted[0]!), max_ms: round3(sorted[n - 1]!) };
};

const sha256 = (bytes: Buffer | string): string => createHash('sha256').update(bytes).digest('hex');
const sha256File = (path: string): string => sha256(readFileSync(path));

class CensusError extends Error {
  readonly exitCode: number;
  constructor(message: string, exitCode: number) {
    super(message);
    this.exitCode = exitCode;
  }
}
function fail(message: string, exitCode = 1): never {
  throw new CensusError(message, exitCode);
}

const relOrAbs = (p: string): string => {
  const rel = relative(ROOT, resolve(p)).split(sep).join('/');
  if (rel === '' || rel.startsWith('..')) return p;
  return rel;
};

const insideRoot = (p: string): string | null => {
  const abs = resolve(p);
  const rel = relative(ROOT, abs);
  if (rel === '' || rel.startsWith('..') || rel.startsWith('/')) return null;
  return abs;
};

const assertScratchPath = (p: string, label: string): string => {
  const abs = resolve(ROOT, p);
  if (insideRoot(abs) === null) fail(`${label} must stay inside the workspace: ${p}`, 2);
  const rel = relative(TEMP_ROOT, abs);
  if (rel === '' || rel.startsWith('..') || rel.startsWith('/')) {
    fail(`${label} must be under .contexture/tmp: ${p}`, 2);
  }
  return abs;
};

const quoteArg = (arg: string): string => (/^[A-Za-z0-9_./:=#-]+$/.test(arg) ? arg : JSON.stringify(arg));

const fillArgv = (def: RowDef, unit: string, pageCount: number | null): string[] =>
  def.argv.map((a) => {
    if (a === '<heaviest>') return unit;
    if (a === '<last>') return pageCount === null ? '<last>' : String(pageCount);
    return a;
  });

interface Options {
  copyRoot: string;
  binary: string;
  scratch: string;
  rawDir: string;
  out: string | null;
  merge: string | null;
  dryRun: boolean;
  heaviest: string | null;
  pageCount: number | null;
}

const parseArgs = (argv: readonly string[]): Options => {
  let copyRoot = '';
  let binary = '';
  let scratch = join(ROOT, '.contexture/tmp/build-census-tools/census-run');
  let rawDir = join(ROOT, 'storage-wave/results/raw');
  let out: string | null = null;
  let merge: string | null = null;
  let dryRun = false;
  let heaviest: string | null = null;
  let pageCount: number | null = null;
  for (const arg of argv) {
    if (arg === '--dry-run') dryRun = true;
    else if (arg.startsWith('--copy=')) copyRoot = arg.slice('--copy='.length);
    else if (arg.startsWith('--binary=')) binary = arg.slice('--binary='.length);
    else if (arg.startsWith('--scratch=')) scratch = arg.slice('--scratch='.length);
    else if (arg.startsWith('--raw-dir=')) rawDir = arg.slice('--raw-dir='.length);
    else if (arg.startsWith('--out=')) out = arg.slice('--out='.length);
    else if (arg.startsWith('--merge=')) merge = arg.slice('--merge='.length);
    else if (arg.startsWith('--heaviest=')) heaviest = arg.slice('--heaviest='.length);
    else if (arg.startsWith('--page-count=')) {
      const n = Number(arg.slice('--page-count='.length));
      if (!isIntAtLeast(n, 1)) fail('--page-count must be a positive integer', 2);
      pageCount = n;
    } else fail(`unknown option '${arg}'`, 2);
  }
  if (copyRoot === '' || binary === '') fail('--copy=<copy root> and --binary=<ctx binary> are required', 2);
  return {
    copyRoot: assertScratchPath(copyRoot, '--copy'),
    binary: resolve(ROOT, binary),
    scratch: assertScratchPath(scratch, '--scratch'),
    rawDir: (() => {
      const abs = resolve(ROOT, rawDir);
      if (insideRoot(abs) === null) fail(`--raw-dir must stay inside the workspace: ${rawDir}`, 2);
      return abs;
    })(),
    out: out === null ? null : insideRoot(out) ?? fail(`--out must stay inside the workspace: ${out}`, 2),
    merge: merge === null ? null : insideRoot(merge) ?? fail(`--merge must stay inside the workspace: ${merge}`, 2),
    dryRun,
    heaviest,
    pageCount,
  };
};

const dryRunPlan = (opts: Options): string => {
  const out: string[] = [];
  const unit = opts.heaviest ?? '<heaviest>';
  const page = opts.pageCount;
  const binary = relOrAbs(opts.binary);
  const copy = relOrAbs(opts.copyRoot);
  const scratch = relOrAbs(opts.scratch);
  const rawDir = relOrAbs(opts.rawDir);
  out.push('dry-run: census plan (no product invoked)');
  out.push(`copy: ${copy}`);
  out.push(`binary: ${binary}`);
  out.push(`scratch: ${scratch}`);
  out.push(`raw-dir: ${rawDir}`);
  out.push(`discover: ${binary} unit list (cwd=${copy})`);
  out.push(`discover: ${binary} unit load <each active unit> 1 (cwd=${copy}; parse page count; select largest N, ties by bytewise unit name)`);
  for (let i = 0; i < ROW_DEFS.length; i += 1) {
    const def = ROW_DEFS[i]!;
    const argv = fillArgv(def, unit, page);
    const display = argv.map(quoteArg).join(' ');
    const tag = `row ${String(i + 1).padStart(2, '0')}`;
    out.push(
      `${tag} (${def.name}, fresh_copy=${def.fresh}): ${binary} ${display}; cwd=${copy}; env CTX_CEILING_DIRECTORIES=${copy} CTX_TEST_STORAGE_LOG=${scratch}/runs/${def.name}/env-on/storage.log CTX_TEST_STORAGE_TRACE=${scratch}/runs/${def.name}/env-on/trace.jsonl CTX_TEST_CHILD_LOG=${scratch}/runs/${def.name}/env-on/children.log; then env-unset inert equality check; then timing warm x1 + timed x5 env-unset`,
    );
    if (def.fresh) out.push(`${tag}: fresh copy per run for env-on, inert, warm and each of the 5 timed runs`);
    if (i === 6) {
      out.push(
        `${tag}: probe run with CTX_STORE_RESOLVER=${relOrAbs(join(ROOT, 'storage-wave/bin/resolver-tap.ts'))} CENSUS_REAL_RESOLVER=${copy}/.contexture/storage/scripts/driver-resolver CENSUS_TAP_LOG=${scratch}/runs/${def.name}/probe/search.tap.jsonl`,
      );
    }
    if (i === 2) out.push(`${tag}: page count N parsed from this run; row 04 uses N`);
  }
  return `${out.join('\n')}\n`;
};

interface OutputInfo {
  stdout_bytes: number;
  stdout_sha256: string;
  stdout_lines: number;
  stderr_bytes: number;
  stderr_sha256: string;
}

interface TraceEntry {
  op: string;
  args: string[];
  writes?: number;
}

interface RawRun {
  rc: number;
  stdout: Buffer;
  stderr: Buffer;
  output: OutputInfo;
  storage: string[];
  storageRaw: string;
  children: number;
  trace: TraceEntry[];
  traceRaw: string;
  durationMs: number;
}

const outputInfo = (stdout: Buffer, stderr: Buffer): OutputInfo => {
  const text = stdout.toString('utf8');
  const lines = text === '' ? 0 : text.replace(/\n$/, '').split('\n').length;
  return {
    stdout_bytes: stdout.length,
    stdout_sha256: sha256(stdout),
    stdout_lines: lines,
    stderr_bytes: stderr.length,
    stderr_sha256: sha256(stderr),
  };
};

const parseTraceText = (text: string, label: string): TraceEntry[] => {
  const out: TraceEntry[] = [];
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const raw = lines[i]!;
    if (raw.trim() === '') continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(raw);
    } catch {
      fail(`${label}:${i + 1}: malformed trace JSONL`);
    }
    if (!isObj(parsed)) fail(`${label}:${i + 1}: trace line is not an object`);
    const allowed = new Set(['op', 'args', 'writes']);
    for (const k of Object.keys(parsed)) if (!allowed.has(k)) fail(`${label}:${i + 1}: UNKNOWN trace field '${k}'`);
    if (!isStr(parsed.op) || parsed.op === '') fail(`${label}:${i + 1}: trace op must be a non-empty string`);
    if (!isStrArr(parsed.args)) fail(`${label}:${i + 1}: trace args must be a string array`);
    const entry: TraceEntry = { op: parsed.op, args: [...parsed.args] };
    if ('writes' in parsed) {
      if (!isIntAtLeast(parsed.writes, 0)) fail(`${label}:${i + 1}: trace writes must be a non-negative integer`);
      entry.writes = parsed.writes;
    }
    out.push(entry);
  }
  return out;
};

const parseTapLine = (text: string, label: string): {
  op: string;
  args: string[];
  keys: number | null;
  stdout_bytes: number;
  stderr_bytes: number;
  rc: number;
}[] => {
  const out: {
    op: string;
    args: string[];
    keys: number | null;
    stdout_bytes: number;
    stderr_bytes: number;
    rc: number;
  }[] = [];
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const raw = lines[i]!;
    if (raw.trim() === '') continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(raw);
    } catch {
      fail(`${label}:${i + 1}: malformed tap JSONL`);
    }
    if (!isObj(parsed)) fail(`${label}:${i + 1}: tap line is not an object`);
    const keys = ['op', 'args', 'keys', 'stdout_bytes', 'stderr_bytes', 'rc'];
    if (Object.keys(parsed).length !== keys.length || Object.keys(parsed).some((k) => !keys.includes(k))) {
      fail(`${label}:${i + 1}: tap line must carry exactly ${keys.join(', ')}`);
    }
    if (!isStr(parsed.op) || !isStrArr(parsed.args)) fail(`${label}:${i + 1}: malformed tap op or args`);
    if (!(parsed.keys === null || isIntAtLeast(parsed.keys, 0))) fail(`${label}:${i + 1}: tap keys must be a non-negative integer or null`);
    if (!isIntAtLeast(parsed.stdout_bytes, 0)) fail(`${label}:${i + 1}: tap stdout_bytes must be a non-negative integer`);
    if (!isIntAtLeast(parsed.stderr_bytes, 0)) fail(`${label}:${i + 1}: tap stderr_bytes must be a non-negative integer`);
    if (!isIntAtLeast(parsed.rc, 0)) fail(`${label}:${i + 1}: tap rc must be a non-negative integer`);
    out.push({
      op: parsed.op,
      args: [...parsed.args],
      keys: parsed.keys as number | null,
      stdout_bytes: parsed.stdout_bytes,
      stderr_bytes: parsed.stderr_bytes,
      rc: parsed.rc,
    });
  }
  return out;
};

const makeBaseEnv = (runRoot: string, tmpDir: string): Record<string, string> => {
  const env: Record<string, string> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (v === undefined) continue;
    if (k.startsWith('CTX_')) continue;
    env[k] = v;
  }
  env.CTX_CEILING_DIRECTORIES = runRoot;
  env.TMPDIR = tmpDir;
  env.TEMP = tmpDir;
  env.TMP = tmpDir;
  return env;
};

const counterEnv = (runDir: string): Record<string, string> => ({
  CTX_TEST_STORAGE_LOG: join(runDir, 'storage.log'),
  CTX_TEST_STORAGE_TRACE: join(runDir, 'trace.jsonl'),
  CTX_TEST_CHILD_LOG: join(runDir, 'children.log'),
});

const runProcess = (
  binary: string,
  args: readonly string[],
  runRoot: string,
  env: Record<string, string>,
  runDir: string | null,
): RawRun => {
  if (runDir !== null) mkdirSync(runDir, { recursive: true });
  const started = performance.now();
  const r = spawnSync(binary, [...args], {
    cwd: runRoot,
    env,
    encoding: null,
    maxBuffer: 512 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  const durationMs = round3(performance.now() - started);
  if (r.error) fail(`cannot run ${relOrAbs(binary)} ${args.join(' ')}: ${r.error.message}`);
  const stdout = Buffer.isBuffer(r.stdout) ? r.stdout : Buffer.alloc(0);
  const stderr = Buffer.isBuffer(r.stderr) ? r.stderr : Buffer.alloc(0);
  const rc = r.status ?? 1;
  let storageRaw = '';
  let storage: string[] = [];
  let children = 0;
  let traceRaw = '';
  let trace: TraceEntry[] = [];
  if (runDir !== null) {
    const storageFile = join(runDir, 'storage.log');
    if (existsSync(storageFile)) {
      storageRaw = readFileSync(storageFile, 'utf8');
      storage = storageRaw.split('\n').filter((line) => line !== '');
    }
    const childFile = join(runDir, 'children.log');
    if (existsSync(childFile)) {
      const lines = readFileSync(childFile, 'utf8').split('\n').filter((line) => line !== '');
      for (const line of lines) if (line !== 'child') fail(`malformed child log line in ${relOrAbs(childFile)}: ${JSON.stringify(line)}`);
      children = lines.length;
    }
    const traceFile = join(runDir, 'trace.jsonl');
    if (existsSync(traceFile)) {
      traceRaw = readFileSync(traceFile, 'utf8');
      trace = parseTraceText(traceRaw, relOrAbs(traceFile));
    }
  }
  return {
    rc,
    stdout,
    stderr,
    output: outputInfo(stdout, stderr),
    storage,
    storageRaw,
    children,
    trace,
    traceRaw,
    durationMs,
  };
};

const plainCapture = (binary: string, args: readonly string[], runRoot: string, tmpDir: string): { rc: number; stdout: string; stderr: string } => {
  const r = spawnSync(binary, [...args], {
    cwd: runRoot,
    env: makeBaseEnv(runRoot, tmpDir),
    encoding: 'utf8',
    maxBuffer: 512 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (r.error) fail(`cannot run ${relOrAbs(binary)} ${args.join(' ')}: ${r.error.message}`);
  return { rc: r.status ?? 1, stdout: r.stdout ?? '', stderr: r.stderr ?? '' };
};

const withFreshCopy = <T>(copyRoot: string, freshRoot: string, fn: (root: string) => T): T => {
  rmSync(freshRoot, { recursive: true, force: true });
  mkdirSync(dirname(freshRoot), { recursive: true });
  cpSync(copyRoot, freshRoot, { recursive: true, verbatimSymlinks: true });
  try {
    return fn(freshRoot);
  } finally {
    rmSync(freshRoot, { recursive: true, force: true });
  }
};

const runWithRoot = <T>(copyRoot: string, scratch: string, rowName: string, tag: string, fresh: boolean, fn: (root: string) => T): T => {
  if (!fresh) return fn(copyRoot);
  return withFreshCopy(copyRoot, join(scratch, 'fresh', rowName, tag), fn);
};

const machineBlock = (loadAverage: number[], binarySha: string, version: string, date: string): Record<string, unknown> => {
  const uname = spawnSync('uname', ['-a'], { encoding: 'utf8' });
  const unameText = uname.status === 0 && typeof uname.stdout === 'string' && uname.stdout.trim() !== ''
    ? uname.stdout.trim()
    : `${os.type()} ${os.hostname()} ${os.release()} ${os.machine()}`;
  const firstCpu = os.cpus()[0];
  const counters = os.cpus().length;
  return {
    uname: unameText,
    cpu: `${counters} x ${firstCpu?.model ?? 'unknown'}`,
    load_average_before: loadAverage,
    binary_sha256: binarySha,
    version,
    date,
  };
};

const checkRuntime = (copyRoot: string, binary: string): void => {
  const anchor = join(copyRoot, '.contexture/runtime');
  if (!existsSync(anchor)) fail(`copy runtime anchor missing: ${relOrAbs(anchor)}`, 2);
  const anchorReal = (() => {
    try {
      return realpathSync(anchor);
    } catch {
      return '';
    }
  })();
  if (anchorReal === '' || !existsSync(anchorReal)) {
    fail(`copy runtime anchor ${relOrAbs(anchor)} resolves to no runnable binary`, 1);
  }
  if (sha256File(anchorReal) !== sha256File(binary)) {
    fail(
      `copy runtime anchor ${relOrAbs(anchor)} resolves to ${relOrAbs(anchorReal)}, whose bytes differ from the run binary ${relOrAbs(binary)}; re-point the copy anchor to the branch binary with the counter code before census`,
      1,
    );
  }
  for (const rel of [
    '.contexture/storage/scripts/driver-resolver',
    '.contexture/storage/drivers/posix/driver',
  ]) {
    const tool = join(copyRoot, rel);
    if (!existsSync(tool)) fail(`copy placed tool missing: .contexture/${rel}`, 1);
    let real = '';
    try {
      real = realpathSync(tool);
    } catch {
      real = '';
    }
    if (real !== anchorReal) fail(`copy placed tool .contexture/${rel} does not resolve through the runtime anchor`, 1);
  }
};

const runCensus = (opts: Options): void => {
  if (!existsSync(opts.copyRoot) || !statSync(opts.copyRoot).isDirectory()) fail(`copy root not found: ${relOrAbs(opts.copyRoot)}`, 2);
  if (!existsSync(join(opts.copyRoot, '.contexture'))) fail(`copy root has no .contexture drawer: ${relOrAbs(opts.copyRoot)}`, 2);
  if (insideRoot(opts.binary) === null) fail('--binary must stay inside the workspace', 2);
  if (!existsSync(opts.binary) || !statSync(opts.binary).isFile()) fail(`binary not found: ${relOrAbs(opts.binary)}`, 2);
  try {
    accessSync(opts.binary, constants.X_OK);
  } catch {
    fail(`binary is not executable: ${relOrAbs(opts.binary)}`, 2);
  }
  checkRuntime(opts.copyRoot, opts.binary);
  const loadAverage = os.loadavg().map((n) => round3(n));
  const date = new Date().toISOString();
  const binarySha = sha256File(opts.binary);
  rmSync(opts.scratch, { recursive: true, force: true });
  const tmpDir = join(opts.scratch, 'tmp');
  mkdirSync(tmpDir, { recursive: true });
  mkdirSync(join(opts.scratch, 'runs'), { recursive: true });

  const listRun = plainCapture(opts.binary, ['unit', 'list'], opts.copyRoot, tmpDir);
  if (listRun.rc !== 0) fail(`unit list discovery failed rc=${listRun.rc}: ${listRun.stderr.trim()}`);
  const active = parseActiveUnits(listRun.stdout);
  if (active.length === 0) fail('unit list discovery found no active units');
  const candidates: Record<string, number> = {};
  for (const name of active) {
    const loadRun = plainCapture(opts.binary, ['unit', 'load', name, '1'], opts.copyRoot, tmpDir);
    if (loadRun.rc !== 0) fail(`unit load ${name} 1 discovery failed rc=${loadRun.rc}: ${loadRun.stderr.trim()}`);
    candidates[name] = parsePageCount(loadRun.stdout);
  }
  const sortedNames = Object.keys(candidates).sort();
  let heaviestUnit = sortedNames[0]!;
  let heaviestPages = candidates[heaviestUnit]!;
  for (const name of sortedNames.slice(1)) {
    const pages = candidates[name]!;
    if (pages > heaviestPages) {
      heaviestUnit = name;
      heaviestPages = pages;
    }
  }
  const sortedCandidates: Record<string, number> = {};
  for (const name of sortedNames) sortedCandidates[name] = candidates[name]!;

  interface RowResult {
    name: string;
    argv: string[];
    cwd: string;
    fresh_copy: boolean;
    rc: number;
    runs_ms: number[];
    median_ms: number;
    min_ms: number;
    max_ms: number;
    storage: string[];
    storage_count: number;
    children: number;
    trace: TraceEntry[];
    output: OutputInfo;
    counter_inert: boolean;
  }
  const rows: RowResult[] = [];
  let pageCount = 0;
  let row3TraceRaw = '';
  let row4TraceRaw = '';
  let row1Version = '';
  let searchProbeCalls: TraceEntry[] = [];
  let searchProbeTapRaw = '';
  let searchProbeTraceRaw = '';

  for (let i = 0; i < ROW_DEFS.length; i += 1) {
    const def = ROW_DEFS[i]!;
    const argv = fillArgv(def, heaviestUnit, pageCount > 0 || i > 3 ? pageCount : null);
    if (i === 3 && pageCount < 1) fail('internal: page count not parsed before the last page row');
    const rowScratch = join(opts.scratch, 'runs', def.name);
    const tmpForRow = tmpDir;

    const envOn = runWithRoot(opts.copyRoot, opts.scratch, def.name, 'env-on', def.fresh, (root) => {
      const runDir = join(rowScratch, 'env-on');
      const env = { ...makeBaseEnv(root, tmpForRow), ...counterEnv(runDir) };
      return runProcess(opts.binary, argv, root, env, runDir);
    });
    if (i === 0) {
      const first = envOn.stdout.toString('utf8').trim().split('\n')[0] ?? '';
      if (first === '') fail('row version produced empty stdout');
      row1Version = first;
    }
    if (i === 2) {
      pageCount = parsePageCount(envOn.stdout.toString('utf8'));
      if (pageCount !== heaviestPages) fail(`row unit-load-page1 page count ${pageCount} differs from heaviest_unit.page_count ${heaviestPages}`);
      row3TraceRaw = envOn.traceRaw;
    }
    if (i === 3) row4TraceRaw = envOn.traceRaw;

    const inert = runWithRoot(opts.copyRoot, opts.scratch, def.name, 'inert', def.fresh, (root) => {
      const runDir = join(rowScratch, 'inert');
      const env = makeBaseEnv(root, tmpForRow);
      return runProcess(opts.binary, argv, root, env, runDir);
    });
    if (
      inert.rc !== envOn.rc ||
      inert.output.stdout_sha256 !== envOn.output.stdout_sha256 ||
      inert.output.stderr_sha256 !== envOn.output.stderr_sha256
    ) {
      fail(
        `row ${def.name} env-unset output differs from env-on: rc ${envOn.rc} vs ${inert.rc}, stdout ${envOn.output.stdout_sha256} vs ${inert.output.stdout_sha256}, stderr ${envOn.output.stderr_sha256} vs ${inert.output.stderr_sha256}; the counter is not inert`,
      );
    }

    runWithRoot(opts.copyRoot, opts.scratch, def.name, 'warm', def.fresh, (root) => {
      runProcess(opts.binary, argv, root, makeBaseEnv(root, tmpForRow), null);
    });
    const runs: number[] = [];
    for (let n = 1; n <= 5; n += 1) {
      const duration = runWithRoot(opts.copyRoot, opts.scratch, def.name, `timed-${n}`, def.fresh, (root) => {
        return runProcess(opts.binary, argv, root, makeBaseEnv(root, tmpForRow), null).durationMs;
      });
      runs.push(duration);
    }
    const stats = statsOf(runs);
    rows.push({
      name: def.name,
      argv,
      cwd: relOrAbs(opts.copyRoot),
      fresh_copy: def.fresh,
      rc: envOn.rc,
      runs_ms: runs,
      median_ms: stats.median_ms,
      min_ms: stats.min_ms,
      max_ms: stats.max_ms,
      storage: envOn.storage,
      storage_count: envOn.storage.length,
      children: envOn.children,
      trace: envOn.trace,
      output: envOn.output,
      counter_inert: true,
    });
  }

  const searchRow = rows[6]!;
  const searchRowDef = ROW_DEFS[6]!;
  const wrapper = join(ROOT, 'storage-wave/bin/resolver-tap.ts');
  if (!existsSync(wrapper)) fail('storage-wave/bin/resolver-tap.ts is missing', 1);
  try {
    accessSync(wrapper, constants.X_OK);
  } catch {
    fail('storage-wave/bin/resolver-tap.ts is not executable', 1);
  }
  const realResolver = join(opts.copyRoot, '.contexture/storage/scripts/driver-resolver');
  if (!existsSync(realResolver)) fail('copy driver-resolver is missing', 1);
  const probeDir = join(opts.scratch, 'runs', 'unit-search', 'probe');
  mkdirSync(probeDir, { recursive: true });
  const probeEnv = {
    ...makeBaseEnv(opts.copyRoot, tmpDir),
    CTX_TEST_STORAGE_TRACE: join(probeDir, 'trace.jsonl'),
    CTX_TEST_STORAGE_LOG: join(probeDir, 'storage.log'),
    CTX_TEST_CHILD_LOG: join(probeDir, 'children.log'),
    CTX_STORE_RESOLVER: wrapper,
    CENSUS_REAL_RESOLVER: realResolver,
    CENSUS_TAP_LOG: join(probeDir, 'search.tap.jsonl'),
  };
  const probe = runProcess(opts.binary, fillArgv(searchRowDef, heaviestUnit, pageCount), opts.copyRoot, probeEnv, null);
  const probeTraceFile = join(probeDir, 'trace.jsonl');
  const probetapFile = join(probeDir, 'search.tap.jsonl');
  if (!existsSync(probeTraceFile)) fail('search probe wrote no trace file', 1);
  if (!existsSync(probetapFile)) fail('search probe wrote no tap file', 1);
  searchProbeTraceRaw = readFileSync(probeTraceFile, 'utf8');
  searchProbeTapRaw = readFileSync(probetapFile, 'utf8');
  searchProbeCalls = parseTraceText(searchProbeTraceRaw, 'search probe trace');
  const tapLines = parseTapLine(searchProbeTapRaw, 'search probe tap');
  const listings = tapLines.filter((l) => l.op === 'store.list' && JSON.stringify(l.args) === JSON.stringify(['unit', '']));
  if (listings.length !== 1) fail(`search probe must log exactly one store.list ["unit",""] tap line (got ${listings.length})`);
  const listing = listings[0]!;
  if (listing.rc !== 0) fail(`search probe store.list tap rc must be 0 (got ${listing.rc})`);
  if (listing.keys === null) fail('search probe store.list tap keys must be an integer');
  const traceListings = searchProbeCalls.filter((c) => c.op === 'store.list' && JSON.stringify(c.args) === JSON.stringify(['unit', '']));
  if (traceListings.length !== 1) fail(`search probe trace must show exactly one store.list ["unit",""] call (got ${traceListings.length})`);
  if (searchRow.rc !== probe.rc) fail(`search probe rc ${probe.rc} differs from census row rc ${searchRow.rc}`);

  mkdirSync(opts.rawDir, { recursive: true });
  const writeRaw = (name: string, text: string): string => {
    const file = join(opts.rawDir, name);
    writeFileSync(file, text);
    return file;
  };
  const page1RawFile = writeRaw('load-page1.trace.jsonl', row3TraceRaw);
  const lastRawFile = writeRaw('load-last.trace.jsonl', row4TraceRaw);
  writeRaw('search-listing.trace.jsonl', searchProbeTraceRaw);
  const searchTapRawFile = writeRaw('search-listing.tap.jsonl', searchProbeTapRaw);

  const page1Row = rows[2]!;
  const lastRow = rows[3]!;
  const load = {
    unit: heaviestUnit,
    page_count: pageCount,
    page1: {
      storage_count: page1Row.storage_count,
      children: page1Row.children,
      trace_file: relOrAbs(page1RawFile),
      calls: page1Row.trace,
    },
    last: {
      page_number: pageCount,
      storage_count: lastRow.storage_count,
      children: lastRow.children,
      trace_file: relOrAbs(lastRawFile),
      calls: lastRow.trace,
    },
    totals: {
      storage_count: page1Row.storage_count + lastRow.storage_count,
      children: page1Row.children + lastRow.children,
      calls: page1Row.trace.length + lastRow.trace.length,
    },
  };
  const searchListing = {
    command: `ctx ${searchRow.argv.map(quoteArg).join(' ')}`,
    calls: searchProbeCalls,
    listing: {
      op: 'store.list',
      args: ['unit', ''],
      keys: listing.keys,
      stdout_bytes: listing.stdout_bytes,
    },
    runs_ms: searchRow.runs_ms,
    median_ms: searchRow.median_ms,
    min_ms: searchRow.min_ms,
    max_ms: searchRow.max_ms,
    output: {
      stdout_bytes: searchRow.output.stdout_bytes,
      stdout_sha256: searchRow.output.stdout_sha256,
      lines: searchRow.output.stdout_lines,
    },
    wrapper_tap_file: relOrAbs(searchTapRawFile),
  };
  const timings = rows.map((r) => ({
    name: r.name,
    runs_ms: r.runs_ms,
    median_ms: r.median_ms,
    min_ms: r.min_ms,
    max_ms: r.max_ms,
  }));
  const fragment: Record<string, unknown> = {
    machine: machineBlock(loadAverage, binarySha, row1Version, date),
    heaviest_unit: {
      unit: heaviestUnit,
      page_count: heaviestPages,
      candidates: sortedCandidates,
    },
    daily_verbs: rows,
    daily_verb_storage_calls: rows.reduce((n, r) => n + r.storage_count, 0),
    daily_verb_children: rows.reduce((n, r) => n + r.children, 0),
    timings,
    load,
    search_listing: searchListing,
  };
  let result: Record<string, unknown> = fragment;
  if (opts.merge !== null) {
    if (!existsSync(opts.merge)) fail(`--merge file not found: ${relOrAbs(opts.merge)}`, 2);
    let base: unknown;
    try {
      base = JSON.parse(readFileSync(opts.merge, 'utf8'));
    } catch (err) {
      fail(`--merge file is not valid JSON: ${(err as Error).message}`, 2);
    }
    if (!isObj(base)) fail('--merge file must hold a JSON object', 2);
    result = { ...base, ...fragment };
  }
  const target = opts.out ?? opts.merge;
  if (target === null) {
    process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
    return;
  }
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, `${JSON.stringify(result, null, 2)}\n`);
  process.stdout.write(
    `census: wrote ${relOrAbs(target)} (heaviest ${heaviestUnit} ${heaviestPages} pages; ${rows.length} rows; ${fragment.daily_verb_storage_calls} daily storage calls; ${fragment.daily_verb_children} daily children)\n`,
  );
};

const runSelfTest = (): number => {
  const scratch = join(ROOT, '.contexture/tmp/build-census-tools/census-selftest');
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(join(scratch, 'fixture-copy/.contexture'), { recursive: true });
  const lines: string[] = [];
  let pass = true;
  const record = (name: string, green: boolean, detail: string): void => {
    lines.push(`census self-test: ${name}: ${green ? 'green' : 'RED'} (${detail})`);
    if (!green) pass = false;
  };
  const checkParse = (name: string, fn: () => number, expected: number | 'reject'): void => {
    try {
      const got = fn();
      if (expected === 'reject') record(name, false, `expected rejection, got ${got}`);
      else record(name, got === expected, `got ${got}`);
    } catch (err) {
      if (expected === 'reject') record(name, true, `rejected: ${(err as Error).message}`);
      else record(name, false, `rejected: ${(err as Error).message}`);
    }
  };
  checkParse('page count page 1 of 4', () => parsePageCount('LOAD INCOMPLETE (page 1 of 4): keep calling\n'), 4);
  checkParse('page count LOAD COMPLETE 1/1', () => parsePageCount('LOAD COMPLETE: pages 1/1\n'), 1);
  checkParse('page count LOAD COMPLETE 4/4', () => parsePageCount('LOAD COMPLETE: pages 4/4; done\n'), 4);
  checkParse('malformed page count rejected', () => parsePageCount('LOAD COMPLETE: pages 2/4\n'), 'reject');
  checkParse('malformed output rejected', () => parsePageCount('some unexpected output\n'), 'reject');
  const units = parseActiveUnits(
    'alpha\n  status: active\n  next: the unit > s1\n  objective: First\n\nbeta\n  status: active\n  next: nothing\n  objective: Second\nclosed: 3\n',
  );
  record('active unit names parsed', units.length === 2 && units[0] === 'alpha' && units[1] === 'beta', JSON.stringify(units));

  const badScratch = join(ROOT, 'storage-wave');
  let guardRefused = false;
  try {
    assertScratchPath(badScratch, '--scratch');
  } catch {
    guardRefused = true;
  }
  record('path outside .contexture/tmp refused', guardRefused, guardRefused ? 'refused storage-wave/' : 'accepted');

  const fakeBin = join(scratch, 'fake-ctx');
  const marker = `${fakeBin}.invoked`;
  writeFileSync(fakeBin, `#!/bin/sh\necho invoked >> "${marker}"\nexit 0\n`);
  chmodSync(fakeBin, 0o755);
  const fakeCopy = join(scratch, 'fixture-copy');
  const rawDir = join(scratch, 'raw');
  const r = spawnSync(
    process.execPath,
    [
      SELF,
      '--dry-run',
      `--copy=${fakeCopy}`,
      `--binary=${fakeBin}`,
      `--scratch=${join(scratch, 'run')}`,
      `--raw-dir=${rawDir}`,
      '--heaviest=u-heavy',
      '--page-count=3',
    ],
    { cwd: ROOT, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 },
  );
  const plan = r.stdout ?? '';
  const rowLines = plan.split('\n').filter((l) => /^row \d\d /.test(l));
  record('dry-run exit 0', r.status === 0, `rc=${r.status} stderr=${(r.stderr ?? '').trim()}`);
  record('dry-run prints 15 command rows', rowLines.length === 15, `rows=${rowLines.length}`);
  record(
    'dry-run prints the pinned commands and env',
    plan.includes('--version') &&
      plan.includes('--what=census before probe') &&
      plan.includes('CTX_TEST_STORAGE_LOG=') &&
      plan.includes('CTX_TEST_STORAGE_TRACE=') &&
      plan.includes('CTX_TEST_CHILD_LOG=') &&
      plan.includes('unit load u-heavy 3') &&
      plan.includes('CTX_STORE_RESOLVER=') &&
      plan.includes('fresh copy per run'),
    'commands, env, probe and write-row fresh copy present',
  );
  record('dry-run invokes no product', !existsSync(marker), existsSync(marker) ? 'fake binary was invoked' : 'fake binary marker absent');
  for (const line of lines) process.stdout.write(`${line}\n`);
  return pass ? 0 : 1;
};

const main = (): number => {
  const argv = process.argv.slice(2);
  if (argv.includes('--self-test')) return runSelfTest();
  try {
    const opts = parseArgs(argv);
    if (opts.dryRun) {
      process.stdout.write(dryRunPlan(opts));
      return 0;
    }
    if (opts.heaviest !== null || opts.pageCount !== null) {
      fail('--heaviest and --page-count are dry-run display options only; the census selects the heaviest unit mechanically', 2);
    }
    runCensus(opts);
    return 0;
  } catch (err) {
    if (err instanceof CensusError) {
      process.stderr.write(`census: error: ${err.message}\n`);
      return err.exitCode;
    }
    process.stderr.write(`census: error: ${(err as Error).message}\n`);
    return 1;
  }
};

process.exit(main());
