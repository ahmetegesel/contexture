#!/usr/bin/env bun
// Counts one logged test run: the launch log's worker-*.jsonl files, mapped to projects as
// tests/support/ceiling.ts does, with product calls, storage calls, child starts and the counter
// against the shim. Also reads one machine case from its logged run.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)));

const RUN_FIELDS = new Set(['kind', 'root', 'worktree', 'today', 'tz', 'pid', 'binary', 'binarySha256', 'commit']);
const CALL_FIELDS = new Set([
  'kind',
  'file',
  'place',
  'task',
  'case',
  'fixture',
  'folder',
  'overlap',
  'cmd',
  'args',
  'env',
  'stdin',
  'code',
  'signal',
  'pid',
  'timedOut',
  'stdout',
  'stderr',
  'tb',
  'ta',
  'storage',
  'storage_shim',
  'children',
  'tbt',
  'tat',
]);

const MACHINE_FILE = 'tests/engine/machine.test.ts';
const MACHINE_TITLE = 'carries no engine entry, record.format 2, and still fires';

interface CallEntry {
  readonly line: number;
  readonly file: string;
  readonly args: readonly string[];
  readonly storage: readonly string[] | null;
  readonly storageShim: readonly string[] | null;
  readonly children: number;
  readonly killed: boolean;
}

interface ParsedLog {
  readonly logDir: string;
  readonly workers: readonly string[];
  readonly calls: readonly CallEntry[];
  readonly errors: readonly string[];
  readonly readFailure: boolean;
}

const isObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);

export const projectOfCallFile = (file: string): string | null => {
  const f = file.replace(/\\/g, '/');
  if (f === '') return null;
  if (f.startsWith('tests/fixtures/worked-package/tests/')) return 'packages';
  const ext = /^extensions\/([^/]+)\/tests\//.exec(f);
  if (ext !== null) return ext[1]!;
  const project = /^tests\/([^/]+)\//.exec(f);
  if (project !== null) return project[1]!;
  return null;
};

const isStringArray = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => typeof x === 'string');

const parseLog = (logDirArg: string): ParsedLog => {
  const logDir = resolve(logDirArg);
  const errors: string[] = [];
  let names: string[];
  try {
    if (!statSync(logDir).isDirectory()) {
      return { logDir, workers: [], calls: [], errors: [`not a log folder: ${logDirArg}`], readFailure: true };
    }
    names = readdirSync(logDir)
      .filter((n) => /^worker-.*\.jsonl$/.test(n))
      .sort();
  } catch (err) {
    return {
      logDir,
      workers: [],
      calls: [],
      errors: [`cannot read log folder ${logDirArg}: ${(err as Error).message}`],
      readFailure: true,
    };
  }
  const calls: CallEntry[] = [];
  for (const name of names) {
    let content: string;
    try {
      content = readFileSync(join(logDir, name), 'utf8');
    } catch (err) {
      errors.push(`${name}: cannot read: ${(err as Error).message}`);
      continue;
    }
    const lines = content.split('\n');
    for (let i = 0; i < lines.length; i += 1) {
      const raw = lines[i]!;
      if (raw.trim() === '') continue;
      const where = `${name}:${i + 1}`;
      let parsed: unknown;
      try {
        parsed = JSON.parse(raw);
      } catch {
        errors.push(`${where}: malformed JSONL`);
        continue;
      }
      if (!isObject(parsed)) {
        errors.push(`${where}: malformed JSONL (not an object)`);
        continue;
      }
      const kind = parsed.kind;
      if (kind === 'run') {
        for (const key of Object.keys(parsed)) {
          if (!RUN_FIELDS.has(key)) errors.push(`${where}: UNKNOWN field '${key}' on a run line`);
        }
        continue;
      }
      if (kind !== 'call') {
        errors.push(`${where}: malformed JSONL (unknown kind ${JSON.stringify(kind)})`);
        continue;
      }
      for (const key of Object.keys(parsed)) {
        if (!CALL_FIELDS.has(key)) errors.push(`${where}: UNKNOWN field '${key}' on a call line`);
      }
      if (typeof parsed.file !== 'string' || parsed.file === '') {
        errors.push(`${where}: call line has no file`);
        continue;
      }
      if (!('storage' in parsed) || !(parsed.storage === null || isStringArray(parsed.storage))) {
        errors.push(`${where}: call line storage must be a string array or null`);
        continue;
      }
      let shim: string[] | null = null;
      if ('storage_shim' in parsed) {
        if (parsed.storage_shim === null || isStringArray(parsed.storage_shim)) shim = parsed.storage_shim;
        else {
          errors.push(`${where}: call line storage_shim must be a string array or null`);
          continue;
        }
      }
      let children = 0;
      if ('children' in parsed) {
        if (typeof parsed.children !== 'number' || !Number.isSafeInteger(parsed.children) || parsed.children < 0) {
          errors.push(`${where}: call line children must be a non-negative integer`);
          continue;
        }
        children = parsed.children;
      }
      const args = isStringArray(parsed.args) ? parsed.args : [];
      calls.push({
        line: i + 1,
        file: parsed.file.replace(/\\/g, '/'),
        args,
        storage: parsed.storage as string[] | null,
        storageShim: shim,
        children,
        killed: typeof parsed.signal === 'string' && parsed.signal !== '',
      });
    }
  }
  return { logDir, workers: names, calls, errors, readFailure: false };
};

type ShimClassification =
  | { kind: 'equal'; unmatched: number }
  | { kind: 'killed_trailing'; unmatched: number }
  | { kind: 'mismatch'; unmatched: number };

// equal when every shim line matches in order; killed_trailing when the call was killed, its
// matched shim lines form a prefix of shim, and no unmatched suffix shim line appears anywhere in
// storage outside the matched positions; otherwise mismatch
const classifyShim = (storage: readonly string[], shim: readonly string[], killed: boolean): ShimClassification => {
  let at = 0;
  let matched = 0;
  const matchedPositions = new Set<number>();
  while (matched < shim.length) {
    let scan = at;
    while (scan < storage.length && storage[scan] !== shim[matched]) scan += 1;
    if (scan >= storage.length) break;
    matchedPositions.add(scan);
    matched += 1;
    at = scan + 1;
  }
  if (matched === shim.length) return { kind: 'equal', unmatched: 0 };
  const unmatched = shim.slice(matched);
  if (!killed) return { kind: 'mismatch', unmatched: unmatched.length };
  if (storage.some((line, index) => !matchedPositions.has(index) && unmatched.includes(line))) {
    return { kind: 'mismatch', unmatched: unmatched.length };
  }
  return { kind: 'killed_trailing', unmatched: unmatched.length };
};

interface CounterTotals {
  product_calls: number;
  storage_calls: number;
  child_starts: number;
  total_program_starts: number;
  calls_with_shim: number;
  storage_entries_equal: number;
  mismatch_calls: number;
  killed_shim_only_calls: number;
  killed_shim_only_lines: number;
}

const countCounter = (calls: readonly CallEntry[], logName: string): { totals: CounterTotals; errors: string[] } => {
  const totals: CounterTotals = {
    product_calls: calls.length,
    storage_calls: 0,
    child_starts: 0,
    total_program_starts: 0,
    calls_with_shim: 0,
    storage_entries_equal: 0,
    mismatch_calls: 0,
    killed_shim_only_calls: 0,
    killed_shim_only_lines: 0,
  };
  const errors: string[] = [];
  for (const call of calls) {
    if (Array.isArray(call.storage)) totals.storage_calls += call.storage.length;
    totals.child_starts += call.children;
    if (Array.isArray(call.storageShim)) {
      totals.calls_with_shim += 1;
      const verdict =
        Array.isArray(call.storage) ? classifyShim(call.storage, call.storageShim, call.killed) : null;
      if (verdict !== null && verdict.kind === 'equal') {
        totals.storage_entries_equal += call.storageShim.length;
      } else if (verdict !== null && verdict.kind === 'killed_trailing') {
        totals.killed_shim_only_calls += 1;
        totals.killed_shim_only_lines += verdict.unmatched;
      } else {
        totals.mismatch_calls += 1;
        errors.push(
          `${logName}:${call.line}: storage_shim MISMATCH on ${call.file}: counter=${JSON.stringify(call.storage)} shim=${JSON.stringify(call.storageShim)}`,
        );
      }
    }
  }
  totals.total_program_starts = totals.product_calls + totals.child_starts;
  return { totals, errors };
};

interface ProjectCount {
  product_calls: number;
  storage_calls: number;
  child_starts: number;
  files: number;
}

interface SetResult extends CounterTotals {
  set: string;
  wall_s: number | null;
  ceiling_summary_line: string | null;
  counter_summary_line: string | null;
  per_project: Record<string, ProjectCount>;
}

interface SetRun {
  exitCode: number;
  errors: string[];
  result: SetResult | null;
  summary: string;
}

const readOptionalLine = (value: string | null, file: string): string | null => {
  if (value !== null) return value;
  if (!existsSync(file)) return null;
  const text = readFileSync(file, 'utf8').trim();
  return text === '' ? null : text;
};

const analyzeSet = (
  logDirArg: string,
  set: string,
  options: { ceilingSummary: string | null; counterSummary: string | null },
): SetRun => {
  const fail = (exitCode: number, errors: string[]): SetRun => ({ exitCode, errors, result: null, summary: '' });
  if (set !== 'everyday' && set !== 'release') return fail(2, [`unknown set '${set}'; want everyday or release`]);
  const log = parseLog(logDirArg);
  if (log.readFailure) return fail(2, [...log.errors]);
  if (log.errors.length > 0) return fail(1, [...log.errors]);
  if (log.calls.length === 0) return fail(2, [`the log folder ${logDirArg} holds no call lines`]);
  const counter = countCounter(log.calls, logDirArg);
  if (counter.errors.length > 0) return fail(1, counter.errors);
  const projects = new Map<string, { counts: ProjectCount; files: Set<string> }>();
  for (const call of log.calls) {
    const project = projectOfCallFile(call.file);
    if (project === null) {
      return fail(1, [`UNKNOWN project file '${call.file}' (maps to no project)`]);
    }
    const entry = projects.get(project) ?? {
      counts: { product_calls: 0, storage_calls: 0, child_starts: 0, files: 0 },
      files: new Set<string>(),
    };
    entry.files.add(call.file);
    entry.counts.product_calls += 1;
    if (Array.isArray(call.storage)) entry.counts.storage_calls += call.storage.length;
    entry.counts.child_starts += call.children;
    projects.set(project, entry);
  }
  const perProject: Record<string, ProjectCount> = {};
  for (const name of [...projects.keys()].sort()) {
    const entry = projects.get(name)!;
    perProject[name] = { ...entry.counts, files: entry.files.size };
  }
  let wall: number | null = null;
  const wallFile = join(log.logDir, 'wall.txt');
  if (existsSync(wallFile)) {
    const n = Number(readFileSync(wallFile, 'utf8').trim());
    if (Number.isFinite(n)) wall = n;
  }
  const result: SetResult = {
    set,
    wall_s: wall,
    ceiling_summary_line: readOptionalLine(options.ceilingSummary, join(log.logDir, 'ceiling-summary.txt')),
    counter_summary_line: readOptionalLine(options.counterSummary, join(log.logDir, 'counter-summary.txt')),
    ...counter.totals,
    per_project: perProject,
  };
  const summary = `count-log: ok (${set}: ${result.product_calls} product calls, ${result.storage_calls} storage calls, ${result.child_starts} child starts, ${result.storage_entries_equal} storage entries equal, ${result.mismatch_calls} mismatches, ${result.killed_shim_only_calls} killed shim-only calls, ${result.killed_shim_only_lines} killed shim-only lines)`;
  return { exitCode: 0, errors: [], result, summary };
};

interface MachineCall {
  file: string;
  args: readonly string[];
  storage: readonly string[] | null;
  storage_count: number;
  children: number;
  width: number;
}

interface MachineCaseResult {
  file: string;
  full_title: string;
  product_calls: number;
  storage_calls: number;
  child_starts: number;
  total_program_starts: number;
  killed_shim_only_calls: number;
  killed_shim_only_lines: number;
  wall_ms: number;
  calls: MachineCall[];
  raw_log_dir: string;
  sha256: string;
}

const displayPath = (p: string): string => {
  const rel = relative(ROOT, p).split(sep).join('/');
  return rel.startsWith('..') ? p : rel;
};

const rawLogSha = (logDir: string, workers: readonly string[]): string => {
  const hash = createHash('sha256');
  for (const name of workers) {
    hash.update(Buffer.from(`${name}\0`, 'utf8'));
    hash.update(readFileSync(join(logDir, name)));
  }
  return hash.digest('hex');
};

const findMachineCase = (reportPath: string): { fullTitle: string; wallMs: number } | { error: string; exitCode: number } => {
  if (!existsSync(reportPath)) return { error: `last report not found: ${reportPath}`, exitCode: 2 };
  let parsed: unknown;
  try {
    parsed = JSON.parse(readFileSync(reportPath, 'utf8'));
  } catch (err) {
    return { error: `cannot parse last report ${reportPath}: ${(err as Error).message}`, exitCode: 2 };
  }
  if (!isObject(parsed) || !Array.isArray(parsed.testResults)) {
    return { error: `last report ${reportPath} has no testResults array`, exitCode: 2 };
  }
  for (const suite of parsed.testResults) {
    if (!isObject(suite) || typeof suite.name !== 'string') continue;
    if (!suite.name.replace(/\\/g, '/').endsWith(MACHINE_FILE)) continue;
    if (!Array.isArray(suite.assertionResults)) continue;
    for (const assertion of suite.assertionResults) {
      if (!isObject(assertion)) continue;
      const full = typeof assertion.fullName === 'string' ? assertion.fullName : '';
      const title = typeof assertion.title === 'string' ? assertion.title : '';
      if (!`${full} ${title}`.includes(MACHINE_TITLE)) continue;
      if (typeof assertion.duration !== 'number' || !Number.isFinite(assertion.duration)) {
        return { error: `machine case assertion has no numeric duration in ${reportPath}`, exitCode: 1 };
      }
      return { fullTitle: full !== '' ? full : title, wallMs: assertion.duration };
    }
  }
  return { error: `no assertion matching '${MACHINE_TITLE}' in ${reportPath}`, exitCode: 1 };
};

const analyzeMachineCase = (
  logDirArg: string,
  lastReport: string,
): { exitCode: number; errors: string[]; result: MachineCaseResult | null; summary: string } => {
  const fail = (exitCode: number, errors: string[]) => ({ exitCode, errors, result: null, summary: '' });
  const log = parseLog(logDirArg);
  if (log.readFailure) return fail(2, [...log.errors]);
  if (log.errors.length > 0) return fail(1, [...log.errors]);
  if (log.calls.length === 0) return fail(2, [`the log folder ${logDirArg} holds no call lines`]);
  const counter = countCounter(log.calls, logDirArg);
  if (counter.errors.length > 0) return fail(1, counter.errors);
  const machineCalls = log.calls.filter((c) => c.file.endsWith(MACHINE_FILE));
  if (machineCalls.length === 0) return fail(2, [`no call lines for ${MACHINE_FILE} in ${logDirArg}`]);
  const report = findMachineCase(resolve(lastReport));
  if ('error' in report) return fail(report.exitCode, [report.error]);
  const calls: MachineCall[] = machineCalls.map((c) => {
    const storageCount = Array.isArray(c.storage) ? c.storage.length : 0;
    return {
      file: c.file,
      args: c.args,
      storage: c.storage,
      storage_count: storageCount,
      children: c.children,
      width: storageCount,
    };
  });
  const storageCalls = calls.reduce((n, c) => n + c.storage_count, 0);
  const childStarts = calls.reduce((n, c) => n + c.children, 0);
  const machineCounter = countCounter(machineCalls, logDirArg);
  const result: MachineCaseResult = {
    file: MACHINE_FILE,
    full_title: report.fullTitle,
    product_calls: calls.length,
    storage_calls: storageCalls,
    child_starts: childStarts,
    total_program_starts: calls.length + childStarts,
    killed_shim_only_calls: machineCounter.totals.killed_shim_only_calls,
    killed_shim_only_lines: machineCounter.totals.killed_shim_only_lines,
    wall_ms: report.wallMs,
    calls,
    raw_log_dir: displayPath(log.logDir),
    sha256: rawLogSha(log.logDir, log.workers),
  };
  const summary = `count-log: ok (machine case: ${result.product_calls} product calls, ${result.storage_calls} storage calls, ${result.child_starts} child starts, ${result.killed_shim_only_calls} killed shim-only calls, ${result.killed_shim_only_lines} killed shim-only lines, ${result.wall_ms} ms)`;
  return { exitCode: 0, errors: [], result, summary };
};

const writeJson = (outPath: string, value: unknown): void => {
  const abs = resolve(outPath);
  const rel = relative(ROOT, abs);
  if (rel.startsWith('..') || rel === '') {
    throw new Error(`refusing an output outside the workspace: ${outPath}`);
  }
  mkdirSync(dirname(abs), { recursive: true });
  writeFileSync(abs, `${JSON.stringify(value, null, 2)}\n`);
};

const usage = (): never => {
  process.stderr.write(
    [
      'usage:',
      '  bun storage-wave/count-log.ts <log-dir> --set=<everyday|release> [--out=<file>] [--ceiling-summary=<line>] [--counter-summary=<line>]',
      '  bun storage-wave/count-log.ts <log-dir> --machine-case [--out=<file>] [--last-report=<file>]',
      '    (raw role path: storage-wave/results/raw/machine-case.json; results/machine-case.json may stay as a copy)',
      '  bun storage-wave/count-log.ts --self-test',
    ].join('\n') + '\n',
  );
  process.exit(2);
};

const runSelfTest = (): number => {
  const scratch = join(ROOT, '.contexture/tmp/build-census-tools/count-log-selftest');
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(join(scratch, 'log'), { recursive: true });
  const log = join(scratch, 'log');
  const runLine = { kind: 'run', root: '/scratch', worktree: ROOT, today: '2026-12-28', tz: '', pid: 1, binary: 'ctx', binarySha256: 'a'.repeat(64), commit: '624f5d85' };
  const call = (over: Record<string, unknown>): Record<string, unknown> => ({
    kind: 'call',
    file: 'tests/engine/a.test.ts',
    place: 'body',
    task: 'test',
    case: null,
    fixture: null,
    folder: '.',
    overlap: false,
    cmd: 'ctx',
    args: ['--version'],
    env: {},
    stdin: null,
    code: 0,
    signal: null,
    pid: 1,
    timedOut: false,
    stdout: '',
    stderr: '',
    tb: null,
    ta: null,
    storage: [],
    storage_shim: [],
    children: 0,
    ...over,
  });
  const lines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', storage: ['store.get', 'store.list'], storage_shim: ['store.get', 'store.list'], children: 1 }),
    call({ file: 'tests/unit-verbs/b.test.ts', storage: null, storage_shim: null, children: 2 }),
    call({ file: 'extensions/docs-discipline/tests/c.test.ts', storage: ['record.list', 'store.get'], storage_shim: ['record.list', 'store.get'], children: 0 }),
    call({ file: 'tests/fixtures/worked-package/tests/d.test.ts', storage: [], storage_shim: [], children: 1 }),
  ];
  writeFileSync(join(log, 'worker-1.jsonl'), `${lines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  writeFileSync(join(log, 'wall.txt'), '12.5\n');
  const checks: string[] = [];
  const ok = (name: string, cond: boolean, detail: string): boolean => {
    checks.push(`${name}: ${cond ? 'green' : 'RED'} (${detail})`);
    return cond;
  };
  let pass = true;

  const good = analyzeSet(log, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('fixture counts', good.exitCode === 0 && good.result !== null && good.result.product_calls === 4 && good.result.storage_calls === 4 && good.result.child_starts === 4 && good.result.total_program_starts === 8, JSON.stringify(good.result ? { rc: good.exitCode, p: good.result.product_calls, s: good.result.storage_calls, c: good.result.child_starts } : good.errors)) && pass;
  pass = ok('per-project mapping', good.result !== null && good.result.per_project.engine?.product_calls === 1 && good.result.per_project.engine?.storage_calls === 2 && good.result.per_project.engine?.child_starts === 1 && good.result.per_project['unit-verbs']?.child_starts === 2 && good.result.per_project['unit-verbs']?.storage_calls === 0 && good.result.per_project['docs-discipline']?.storage_calls === 2 && good.result.per_project.packages?.files === 1, JSON.stringify(good.result?.per_project ?? {})) && pass;
  pass = ok('counter equality zero mismatches', good.result !== null && good.result.mismatch_calls === 0 && good.result.calls_with_shim === 3 && good.result.storage_entries_equal === 4 && good.result.killed_shim_only_calls === 0 && good.result.killed_shim_only_lines === 0 && good.result.wall_s === 12.5, good.result ? `mismatch=${good.result.mismatch_calls} shim=${good.result.calls_with_shim} entries=${good.result.storage_entries_equal} killed=${good.result.killed_shim_only_calls}/${good.result.killed_shim_only_lines}` : 'no result') && pass;

  const badLog = join(scratch, 'bad-log');
  mkdirSync(badLog, { recursive: true });
  const badLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', storage: ['store.get'], storage_shim: ['store.list'], children: 0 }),
  ];
  writeFileSync(join(badLog, 'worker-1.jsonl'), `${badLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const mismatch = analyzeSet(badLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('planted storage_shim mismatch', mismatch.exitCode === 1 && mismatch.errors.some((e) => e.includes('MISMATCH')), `rc=${mismatch.exitCode} ${mismatch.errors.join('; ')}`) && pass;

  const extraLog = join(scratch, 'extra-counter-log');
  mkdirSync(extraLog, { recursive: true });
  const extraLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', storage: ['record.list', 'store.list', 'capability', 'storage.health', 'store.list', 'store.get', 'store.get'], storage_shim: ['record.list', 'store.list', 'store.list', 'store.get', 'store.get'], children: 2 }),
    call({ file: 'tests/unit-verbs/b.test.ts', storage: ['store.get', 'store.list', 'modes'], storage_shim: ['store.get', 'store.list'], children: 0 }),
  ];
  writeFileSync(join(extraLog, 'worker-1.jsonl'), `${extraLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const extra = analyzeSet(extraLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('ordered subsequence allows extra counter lines', extra.exitCode === 0 && extra.result !== null && extra.result.mismatch_calls === 0 && extra.result.calls_with_shim === 2 && extra.result.storage_entries_equal === 7 && extra.result.storage_calls === 10, extra.result ? `rc=${extra.exitCode} mismatch=${extra.result.mismatch_calls} shim=${extra.result.calls_with_shim} entries=${extra.result.storage_entries_equal} storage=${extra.result.storage_calls}` : extra.errors.join('; ')) && pass;

  const droppedLog = join(scratch, 'dropped-shim-log');
  mkdirSync(droppedLog, { recursive: true });
  const droppedLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', storage: ['store.get', 'store.list'], storage_shim: ['store.get', 'store.batch 1', 'store.list'], children: 0 }),
  ];
  writeFileSync(join(droppedLog, 'worker-1.jsonl'), `${droppedLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const dropped = analyzeSet(droppedLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('planted dropped shim line reads red', dropped.exitCode === 1 && dropped.errors.some((e) => e.includes('MISMATCH')), `rc=${dropped.exitCode} ${dropped.errors.join('; ')}`) && pass;

  const reorderedLog = join(scratch, 'reordered-shim-log');
  mkdirSync(reorderedLog, { recursive: true });
  const reorderedLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', storage: ['store.get', 'store.list'], storage_shim: ['store.list', 'store.get'], children: 0 }),
  ];
  writeFileSync(join(reorderedLog, 'worker-1.jsonl'), `${reorderedLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const reordered = analyzeSet(reorderedLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('planted reordered shim line reads red', reordered.exitCode === 1 && reordered.errors.some((e) => e.includes('MISMATCH')), `rc=${reordered.exitCode} ${reordered.errors.join('; ')}`) && pass;

  const restored = analyzeSet(extraLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('restored ordered subsequence fixture green', restored.exitCode === 0 && restored.result !== null && restored.result.mismatch_calls === 0, `rc=${restored.exitCode} mismatch=${restored.result?.mismatch_calls ?? 'none'}`) && pass;

  const killedTrailingLog = join(scratch, 'killed-trailing-log');
  mkdirSync(killedTrailingLog, { recursive: true });
  const killedTrailingLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', signal: 'SIGKILL', storage: ['store.get', 'store.list'], storage_shim: ['store.get', 'store.list', 'record.get'], children: 1 }),
    call({ file: 'tests/engine/b.test.ts', signal: 'SIGKILL', storage: [], storage_shim: ['record.get'], children: 0 }),
    call({ file: 'tests/unit-verbs/c.test.ts', signal: null, storage: ['store.get'], storage_shim: ['store.get'], children: 2 }),
  ];
  writeFileSync(join(killedTrailingLog, 'worker-1.jsonl'), `${killedTrailingLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const killedTrailing = analyzeSet(killedTrailingLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('killed trailing shim-only lines read green', killedTrailing.exitCode === 0 && killedTrailing.result !== null && killedTrailing.result.mismatch_calls === 0 && killedTrailing.result.storage_entries_equal === 1 && killedTrailing.result.killed_shim_only_calls === 2 && killedTrailing.result.killed_shim_only_lines === 2, killedTrailing.result ? `rc=${killedTrailing.exitCode} mismatch=${killedTrailing.result.mismatch_calls} entries=${killedTrailing.result.storage_entries_equal} killed=${killedTrailing.result.killed_shim_only_calls}/${killedTrailing.result.killed_shim_only_lines}` : killedTrailing.errors.join('; ')) && pass;

  const killedNonTrailingLog = join(scratch, 'killed-non-trailing-log');
  mkdirSync(killedNonTrailingLog, { recursive: true });
  const killedNonTrailingLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', signal: 'SIGKILL', storage: ['store.get', 'store.list'], storage_shim: ['store.get', 'store.batch 1', 'store.list'], children: 0 }),
  ];
  writeFileSync(join(killedNonTrailingLog, 'worker-1.jsonl'), `${killedNonTrailingLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const killedNonTrailing = analyzeSet(killedNonTrailingLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('planted killed non-trailing shim line reads red', killedNonTrailing.exitCode === 1 && killedNonTrailing.errors.some((e) => e.includes('MISMATCH')), `rc=${killedNonTrailing.exitCode} ${killedNonTrailing.errors.join('; ')}`) && pass;

  const killedReorderedLog = join(scratch, 'killed-reordered-log');
  mkdirSync(killedReorderedLog, { recursive: true });
  const killedReorderedLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', signal: 'SIGKILL', storage: ['store.get', 'store.list'], storage_shim: ['store.list', 'store.get'], children: 0 }),
  ];
  writeFileSync(join(killedReorderedLog, 'worker-1.jsonl'), `${killedReorderedLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const killedReordered = analyzeSet(killedReorderedLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('planted killed reordered shim line reads red', killedReordered.exitCode === 1 && killedReordered.errors.some((e) => e.includes('MISMATCH')), `rc=${killedReordered.exitCode} ${killedReordered.errors.join('; ')}`) && pass;

  const nonKilledTrailingLog = join(scratch, 'non-killed-trailing-log');
  mkdirSync(nonKilledTrailingLog, { recursive: true });
  const nonKilledTrailingLines = [
    runLine,
    call({ file: 'tests/engine/a.test.ts', signal: null, storage: ['store.get'], storage_shim: ['store.get', 'record.get'], children: 0 }),
  ];
  writeFileSync(join(nonKilledTrailingLog, 'worker-1.jsonl'), `${nonKilledTrailingLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const nonKilledTrailing = analyzeSet(nonKilledTrailingLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('planted non-killed trailing shim line reads red', nonKilledTrailing.exitCode === 1 && nonKilledTrailing.errors.some((e) => e.includes('MISMATCH')), `rc=${nonKilledTrailing.exitCode} ${nonKilledTrailing.errors.join('; ')}`) && pass;

  const emptyLog = join(scratch, 'empty-log');
  mkdirSync(emptyLog, { recursive: true });
  writeFileSync(join(emptyLog, 'worker-1.jsonl'), `${JSON.stringify(runLine)}\n`);
  const empty = analyzeSet(emptyLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('empty log exits 2', empty.exitCode === 2, `rc=${empty.exitCode} ${empty.errors.join('; ')}`) && pass;
  const noDir = analyzeSet(join(scratch, 'no-such-dir'), 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('missing log folder exits 2', noDir.exitCode === 2, `rc=${noDir.exitCode}`) && pass;

  const unknownLog = join(scratch, 'unknown-log');
  mkdirSync(unknownLog, { recursive: true });
  writeFileSync(
    join(unknownLog, 'worker-1.jsonl'),
    `${JSON.stringify(runLine)}\n${JSON.stringify(call({ file: 'tests/engine/a.test.ts', bogus_field: 1 }))}\n`,
  );
  const unknown = analyzeSet(unknownLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('unknown field refused', unknown.exitCode === 1 && unknown.errors.some((e) => e.includes("UNKNOWN field 'bogus_field'")), `rc=${unknown.exitCode} ${unknown.errors.join('; ')}`) && pass;

  const malformedLog = join(scratch, 'malformed-log');
  mkdirSync(malformedLog, { recursive: true });
  writeFileSync(join(malformedLog, 'worker-1.jsonl'), `${JSON.stringify(runLine)}\n{"kind":"call",\n`);
  const malformed = analyzeSet(malformedLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('malformed line refused', malformed.exitCode === 1 && malformed.errors.some((e) => e.includes('malformed JSONL')), `rc=${malformed.exitCode}`) && pass;

  const unknownProjectLog = join(scratch, 'unknown-project-log');
  mkdirSync(unknownProjectLog, { recursive: true });
  writeFileSync(
    join(unknownProjectLog, 'worker-1.jsonl'),
    `${JSON.stringify(runLine)}\n${JSON.stringify(call({ file: 'somewhere/else.test.ts' }))}\n`,
  );
  const unknownProject = analyzeSet(unknownProjectLog, 'everyday', { ceilingSummary: null, counterSummary: null });
  pass = ok('unknown project file refused', unknownProject.exitCode === 1 && unknownProject.errors.some((e) => e.includes('UNKNOWN project file')), `rc=${unknownProject.exitCode}`) && pass;

  const machineLog = join(scratch, 'machine-log');
  mkdirSync(machineLog, { recursive: true });
  const machineLines = [
    runLine,
    call({ file: MACHINE_FILE, args: ['unit', 'begin', 'probe', '--objective=a machine unit'], storage: ['store.get', 'record.put'], storage_shim: ['store.get', 'record.put'], children: 1 }),
    call({ file: MACHINE_FILE, args: ['unit', 'note', 'add', 'probe', '--what=ref owner'], storage: ['store.batch 1'], storage_shim: ['store.batch 1'], children: 2 }),
    call({ file: 'tests/engine/other.test.ts', storage: ['store.get'], storage_shim: ['store.get'], children: 9 }),
  ];
  writeFileSync(join(machineLog, 'worker-1.jsonl'), `${machineLines.map((l) => JSON.stringify(l)).join('\n')}\n`);
  const report = join(scratch, 'last.json');
  writeFileSync(
    report,
    JSON.stringify({
      testResults: [
        {
          name: join(ROOT, 'tests/engine/machine.test.ts'),
          assertionResults: [
            { fullName: `a machine drawer: the runtime it starts is the running binary ${MACHINE_TITLE}`, title: MACHINE_TITLE, duration: 1234.5 },
          ],
        },
      ],
    }),
  );
  const machine = analyzeMachineCase(machineLog, report);
  const mr = machine.result;
  pass = ok(
    'machine-case fixture',
    machine.exitCode === 0 &&
      mr !== null &&
      mr.product_calls === 2 &&
      mr.storage_calls === 3 &&
      mr.child_starts === 3 &&
      mr.total_program_starts === 5 &&
      mr.wall_ms === 1234.5 &&
      mr.full_title.includes(MACHINE_TITLE) &&
      mr.calls.length === 2 &&
      mr.killed_shim_only_calls === 0 &&
      mr.killed_shim_only_lines === 0 &&
      mr.calls[0]!.storage_count === 2 &&
      mr.calls[0]!.width === 2 &&
      mr.calls[0]!.children === 1 &&
      mr.sha256.length === 64 &&
      mr.raw_log_dir.startsWith('.contexture/tmp/'),
    mr ? `rc=${machine.exitCode} p=${mr.product_calls} s=${mr.storage_calls} c=${mr.child_starts} killed=${mr.killed_shim_only_calls}/${mr.killed_shim_only_lines} wall=${mr.wall_ms}` : machine.errors.join('; '),
  ) && pass;

  const machineMismatchLog = join(scratch, 'machine-mismatch-log');
  mkdirSync(machineMismatchLog, { recursive: true });
  writeFileSync(
    join(machineMismatchLog, 'worker-1.jsonl'),
    `${JSON.stringify(runLine)}\n${JSON.stringify(call({ file: MACHINE_FILE, storage: ['store.get'], storage_shim: ['store.list'] }))}\n`,
  );
  const machineMismatch = analyzeMachineCase(machineMismatchLog, report);
  pass = ok('planted machine-case storage_shim mismatch', machineMismatch.exitCode === 1, `rc=${machineMismatch.exitCode}`) && pass;

  for (const line of checks) process.stdout.write(`count-log self-test: ${line}\n`);
  return pass ? 0 : 1;
};

const main = (): number => {
  const argv = process.argv.slice(2);
  if (argv.includes('--self-test')) return runSelfTest();
  let logArg: string | null = null;
  let set: string | null = null;
  let out: string | null = null;
  let machineCase = false;
  let lastReport = join(ROOT, 'tests/.reports/last.json');
  let ceilingSummary: string | null = null;
  let counterSummary: string | null = null;
  for (const arg of argv) {
    if (arg.startsWith('--set=')) set = arg.slice('--set='.length);
    else if (arg.startsWith('--out=')) out = arg.slice('--out='.length);
    else if (arg === '--machine-case') machineCase = true;
    else if (arg.startsWith('--last-report=')) lastReport = arg.slice('--last-report='.length);
    else if (arg.startsWith('--ceiling-summary=')) ceilingSummary = arg.slice('--ceiling-summary='.length);
    else if (arg.startsWith('--counter-summary=')) counterSummary = arg.slice('--counter-summary='.length);
    else if (arg.startsWith('--')) return usage();
    else if (logArg === null) logArg = arg;
    else return usage();
  }
  if (logArg === null || (!machineCase && set === null)) return usage();
  if (machineCase) {
    const run = analyzeMachineCase(logArg, lastReport);
    if (run.exitCode !== 0) {
      for (const e of run.errors) process.stderr.write(`count-log: ${e}\n`);
      return run.exitCode;
    }
    if (out !== null) {
      try {
        writeJson(out, run.result);
      } catch (err) {
        process.stderr.write(`count-log: ${(err as Error).message}\n`);
        return 2;
      }
    } else {
      process.stdout.write(`${JSON.stringify(run.result, null, 2)}\n`);
    }
    process.stdout.write(`${run.summary}\n`);
    return 0;
  }
  const run = analyzeSet(logArg, set!, { ceilingSummary, counterSummary });
  if (run.exitCode !== 0) {
    for (const e of run.errors) process.stderr.write(`count-log: ${e}\n`);
    return run.exitCode;
  }
  if (out !== null) {
    try {
      writeJson(out, run.result);
    } catch (err) {
      process.stderr.write(`count-log: ${(err as Error).message}\n`);
      return 2;
    }
  } else {
    process.stdout.write(`${JSON.stringify(run.result, null, 2)}\n`);
  }
  process.stdout.write(`${run.summary}\n`);
  return 0;
};

process.exit(main());
