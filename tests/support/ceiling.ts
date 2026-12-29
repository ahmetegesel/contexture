// The ceiling on program starts: the tracked tests/ledger/ceiling.tsv states, for the everyday
// set (the fast set's 16 projects) and the release set (the heavy set's five projects), the
// highest product_calls (every launch-log call line, one program start), storage_calls (the sum
// of a call's storage entries) and child_starts (the sum of a call's child starts) a logged run
// may make for (all) and for each project. lowest is the floor recorded; ceiling is the current
// limit; reason is '-' when the ceiling equals the floor and a non-placeholder sentence when it
// stands above it, so raising a ceiling above its floor is a visible tracked edit that is refused
// without a reason. A logged run is a folder of worker-*.jsonl files written by
// tests/support/exec.ts. A count above the ceiling exits 1 naming every breach and the
// closed-list cases new for the over-ceiling projects; lowering to a measured run is one command,
// --lower, which never raises. Time printed with a run gates nothing.
//
//   bun tests/support/ceiling.ts --check --set=<everyday|release> --log=<dir>
//       [--ceiling-file=<path>] [--closed-list=<path>] [--previous-closed-list=<path>]
//   bun tests/support/ceiling.ts --lower --set=<everyday|release> --log=<dir>
//       [--ceiling-file=<path>]
//
// The table's header is exact, tab-separated: set project metric lowest ceiling reason. Every cell
// escapes backslash, tab, newline, and carriage return as \\, \t, \n, and \r. Rows sort by set
// (everyday then release), project ((all) first then ascending), metric (product_calls then
// storage_calls then child_starts), and every set, project and metric row is required with no
// extra or duplicate row: 69 rows live. Product calls count every launch call line; storage calls
// add storage.length over calls whose storage is a non-null array (an empty array adds 0 and
// counts as null-storage); child starts add the call line's children, a non-negative safe integer
// required on every call line, whether or not the call carries storage, and a missing, negative
// or non-integer children is a malformed log (exit 1). The library counter runs on every platform,
// so a log whose every call carries null storage prints a notice that storage calls read zero,
// and the ceiling still governs. Call files map tests/<project>/... to that project,
// extensions/<ext>/tests/... to <ext>, and tests/fixtures/worked-package/tests/... to packages;
// any other file or a project outside the set's rows fails naming the file and project. The
// previous closed list is injected as text for pure checks; the command line reads the closed list
// at the last commit touching tests/ledger/ceiling.tsv from git (git log then git show), falling
// back to listing every current closed-list row of the over-ceiling projects with a notice.
//
// Exit codes: 0 clean (or a lowering written, or an equal lowering no-op); 1 a violation (static
// schema or raise-without-reason or ceiling-below-lowest errors, a count above the ceiling, a
// malformed JSONL log, an unknown project file or a project missing from the ceiling rows, a
// refused upward lowering); 2 usage, an unreadable file or log folder, or a log folder with no call
// lines.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { FAST_PROJECTS, HEAVY } from '../sets';
import { escapeField, unescapeField } from './check-ledger';
import { parseClosedList } from './closed-list';

export const ROOT = fileURLToPath(new URL('../..', import.meta.url)).replace(/\/$/, '');

export const HEADER = ['set', 'project', 'metric', 'lowest', 'ceiling', 'reason'] as const;
export const SETS = ['everyday', 'release'] as const;
export type CeilingSetName = (typeof SETS)[number];
export const METRICS = ['product_calls', 'storage_calls', 'child_starts'] as const;
export type CeilingMetricName = (typeof METRICS)[number];
export const ALL = '(all)';

const cmp = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

export const releaseProjects = (): string[] => [...new Set(HEAVY.map((e) => e.project))].sort();

export const setProjects = (set: CeilingSetName): string[] =>
  set === 'everyday' ? [...FAST_PROJECTS].sort() : releaseProjects();

export interface CeilingRow {
  readonly line: number;
  readonly set: string;
  readonly project: string;
  readonly metric: string;
  readonly lowest: number;
  readonly ceiling: number;
  readonly reason: string;
}

export interface CeilingParse {
  readonly header: readonly string[];
  readonly rows: readonly CeilingRow[];
  readonly errors: readonly string[];
}

const isSet = (value: string): value is CeilingSetName => (SETS as readonly string[]).includes(value);
const isMetric = (value: string): value is CeilingMetricName => (METRICS as readonly string[]).includes(value);

// the same placeholder refusal the closed list uses for its reason column
const isPlaceholderReason = (text: string): boolean => {
  const t = text.trim();
  if (t === '') return true;
  if (/^(?:-+|tbd|t\.b\.d\.?|todo|n\/a|none|similar to\b.*|as above|as appropriate|same as\b.*|\?+|\.{2,})$/i.test(t)) return true;
  if (/\b(?:tbd|todo)\b/i.test(t)) return true;
  return false;
};

const setRank = (set: string): number => (set === 'everyday' ? 0 : set === 'release' ? 1 : 2);
const projectRank = (project: string): number => (project === ALL ? 0 : 1);
const metricRank = (metric: string): number =>
  metric === 'product_calls' ? 0 : metric === 'storage_calls' ? 1 : metric === 'child_starts' ? 2 : 3;

const compareRows = (
  a: { set: string; project: string; metric: string },
  b: { set: string; project: string; metric: string },
): number =>
  setRank(a.set) - setRank(b.set) ||
  projectRank(a.project) - projectRank(b.project) ||
  cmp(a.project, b.project) ||
  metricRank(a.metric) - metricRank(b.metric) ||
  cmp(a.metric, b.metric);

const expectedKeys = (): Array<{ set: CeilingSetName; project: string; metric: CeilingMetricName }> => {
  const out: Array<{ set: CeilingSetName; project: string; metric: CeilingMetricName }> = [];
  for (const set of SETS) {
    for (const project of [ALL, ...setProjects(set)]) {
      for (const metric of METRICS) out.push({ set, project, metric });
    }
  }
  return out;
};

const rowKey = (row: { set: string; project: string; metric: string }): string => `${row.set}\u0000${row.project}\u0000${row.metric}`;

export const parseCeiling = (text: string): CeilingParse => {
  const rows: CeilingRow[] = [];
  const errors: string[] = [];
  const lines = text.split('\n');
  while (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  if (lines.length === 0) return { header: [], rows, errors: ['the ceiling file is empty (the header row is required)'] };
  const header = lines[0]!.split('\t');
  if (header.length !== HEADER.length || header.some((h, i) => h !== HEADER[i])) {
    return { header, rows, errors: [`the header row must be exactly: ${HEADER.join('\t')}`] };
  }
  const seen = new Set<string>();
  for (let i = 1; i < lines.length; i += 1) {
    const raw = lines[i]!;
    const line = i + 1;
    if (raw === '') {
      errors.push(`line ${line}: blank row`);
      continue;
    }
    const cells = raw.split('\t');
    if (cells.length !== HEADER.length) {
      errors.push(`line ${line}: expected ${HEADER.length} columns, got ${cells.length}`);
      continue;
    }
    let fields: string[];
    try {
      fields = cells.map(unescapeField);
    } catch (err) {
      errors.push(`line ${line}: ${(err as Error).message}`);
      continue;
    }
    const [set, project, metric, lowestRaw, ceilingRaw, reason] = fields as [string, string, string, string, string, string];
    if (!isSet(set)) errors.push(`UNKNOWN set '${set}' (line ${line})`);
    else if (![ALL, ...setProjects(set)].includes(project)) errors.push(`UNKNOWN project '${project}' for set ${set} (line ${line})`);
    if (!isMetric(metric)) errors.push(`UNKNOWN metric '${metric}' (line ${line})`);
    const lowestOk = /^\d+$/.test(lowestRaw) && Number.isSafeInteger(Number(lowestRaw));
    const ceilingOk = /^\d+$/.test(ceilingRaw) && Number.isSafeInteger(Number(ceilingRaw));
    if (!lowestOk) errors.push(`line ${line}: lowest '${lowestRaw}' is not a non-negative integer`);
    if (!ceilingOk) errors.push(`line ${line}: ceiling '${ceilingRaw}' is not a non-negative integer`);
    if (!lowestOk || !ceilingOk) continue;
    const lowest = Number(lowestRaw);
    const ceiling = Number(ceilingRaw);
    if (ceiling < lowest) {
      errors.push(`line ${line}: ceiling ${ceiling} is below lowest ${lowest} (${set} ${project} ${metric})`);
    } else if (ceiling === lowest) {
      if (reason !== '-') errors.push(`line ${line}: reason must be '-' when ceiling equals lowest (${set} ${project} ${metric})`);
    } else if (isPlaceholderReason(reason) || /[\r\n]/.test(reason)) {
      errors.push(`RAISE without reason: ${set} ${project} ${metric} ${lowest} to ${ceiling} (line ${line})`);
    }
    const key = `${set}\u0000${project}\u0000${metric}`;
    if (seen.has(key)) errors.push(`DUPLICATE row ${set} ${project} ${metric} (line ${line})`);
    seen.add(key);
    rows.push({ line, set, project, metric, lowest, ceiling, reason });
  }
  for (let i = 1; i < rows.length; i += 1) {
    const before = rows[i - 1]!;
    const row = rows[i]!;
    if (compareRows(before, row) > 0) {
      errors.push(
        `UNSORTED rows (line ${row.line}): ${row.set} ${row.project} ${row.metric} sorts before ${before.set} ${before.project} ${before.metric} (line ${before.line})`,
      );
    }
  }
  const expected = expectedKeys();
  const expectedSet = new Set(expected.map(rowKey));
  const present = new Set(rows.map(rowKey));
  for (const item of expected) {
    if (!present.has(rowKey(item))) errors.push(`MISSING row: ${item.set} ${item.project} ${item.metric}`);
  }
  for (const row of rows) {
    const knownShape = isSet(row.set) && isMetric(row.metric) && [ALL, ...setProjects(row.set)].includes(row.project);
    if (knownShape && !expectedSet.has(rowKey(row))) errors.push(`EXTRA row: ${row.set} ${row.project} ${row.metric} (line ${row.line})`);
  }
  return { header, rows, errors };
};

export const ceilingErrors = (text: string): string[] => [...parseCeiling(text).errors];

export interface ProjectCount {
  product_calls: number;
  storage_calls: number;
  child_starts: number;
  null_storage: number;
}

export interface LogCount {
  readonly logDir: string;
  readonly set: string;
  readonly workers: number;
  readonly calls: number;
  readonly projects: Record<string, ProjectCount>;
  readonly totals: ProjectCount;
  readonly callFiles: readonly string[];
  readonly errors: readonly string[];
  readonly readFailure: boolean;
  readonly empty: boolean;
}

// the project a call file belongs to: tests/<project>/... to that project,
// extensions/<ext>/tests/... to <ext>, worked-package fixtures to packages; anything else maps to
// null and fails naming the file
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

export const countLoggedRun = (logDir: string, set: CeilingSetName): LogCount => {
  const zero = (): ProjectCount => ({ product_calls: 0, storage_calls: 0, child_starts: 0, null_storage: 0 });
  const base = {
    logDir,
    set,
    workers: 0,
    calls: 0,
    projects: {} as Record<string, ProjectCount>,
    totals: zero(),
    callFiles: [] as string[],
    errors: [] as string[],
    readFailure: false,
    empty: false,
  };
  if (!isSet(set)) return { ...base, errors: [`unknown set '${set}'`] };
  const known = setProjects(set);
  let names: string[];
  try {
    names = readdirSync(logDir)
      .filter((n) => /^worker-.*\.jsonl$/.test(n))
      .sort();
  } catch (err) {
    return { ...base, errors: [`cannot read log folder ${logDir}: ${(err as Error).message}`], readFailure: true };
  }
  const errors: string[] = [];
  const projects: Record<string, ProjectCount> = {};
  const callFiles = new Set<string>();
  const totals = zero();
  let calls = 0;
  for (const name of names) {
    let content: string;
    try {
      content = readFileSync(join(logDir, name), 'utf8');
    } catch (err) {
      errors.push(`cannot read ${name}: ${(err as Error).message}`);
      continue;
    }
    const lines = content.split('\n');
    for (let i = 0; i < lines.length; i += 1) {
      const raw = lines[i]!;
      if (raw === '') continue;
      let parsed: unknown;
      try {
        parsed = JSON.parse(raw);
      } catch {
        errors.push(`${name}:${i + 1}: malformed JSONL`);
        continue;
      }
      if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
        errors.push(`${name}:${i + 1}: malformed JSONL`);
        continue;
      }
      const line = parsed as Record<string, unknown>;
      if (line.kind === 'run') continue;
      if (line.kind !== 'call') {
        errors.push(`${name}:${i + 1}: malformed JSONL (unknown kind ${JSON.stringify(line.kind)})`);
        continue;
      }
      if (typeof line.file !== 'string') {
        errors.push(`${name}:${i + 1}: malformed JSONL (call line has no file)`);
        continue;
      }
      if (typeof line.children !== 'number' || !Number.isSafeInteger(line.children) || line.children < 0) {
        errors.push(`${name}:${i + 1}: malformed JSONL (call line children must be a non-negative integer)`);
        continue;
      }
      calls += 1;
      totals.product_calls += 1;
      totals.child_starts += line.children;
      const file = line.file;
      const project = projectOfCallFile(file);
      if (project === null) {
        errors.push(`${name}:${i + 1}: UNKNOWN project file '${file}' (maps to no project)`);
        continue;
      }
      if (!known.includes(project)) {
        errors.push(`${name}:${i + 1}: UNKNOWN project '${project}' for file '${file}' outside the ${set} set`);
        continue;
      }
      callFiles.add(file);
      const entry = projects[project] ?? (projects[project] = zero());
      entry.product_calls += 1;
      entry.child_starts += line.children;
      const storage = line.storage;
      if (Array.isArray(storage)) {
        const added = storage.length;
        totals.storage_calls += added;
        entry.storage_calls += added;
        if (added === 0) {
          totals.null_storage += 1;
          entry.null_storage += 1;
        }
      } else {
        totals.null_storage += 1;
        entry.null_storage += 1;
      }
    }
  }
  const empty = calls === 0 && errors.length === 0;
  return {
    logDir,
    set,
    workers: names.length,
    calls,
    projects,
    totals,
    callFiles: [...callFiles].sort(),
    errors,
    readFailure: false,
    empty,
  };
};

export interface CheckCeilingOptions {
  readonly ceilingText: string;
  readonly set: string;
  readonly run?: LogCount;
  readonly logDir?: string;
  readonly closedListText?: string;
  readonly previousClosedListText?: string;
  readonly previousLabel?: string;
  readonly wallText?: string | null;
}

export interface CheckCeilingResult {
  readonly exitCode: number;
  readonly errors: readonly string[];
  readonly above: readonly string[];
  readonly newCases: readonly string[];
  readonly stdout: string;
  readonly stderr: string;
  readonly summary: string;
  readonly timeLine: string | null;
}

const failResult = (exitCode: number, errors: readonly string[]): CheckCeilingResult => ({
  exitCode,
  errors,
  above: [],
  newCases: [],
  stdout: '',
  stderr: errors.length > 0 ? `${errors.join('\n')}\n` : '',
  summary: '',
  timeLine: null,
});

export const checkCeiling = (options: CheckCeilingOptions): CheckCeilingResult => {
  const set = options.set;
  if (!isSet(set)) return failResult(2, [`ceiling: unknown set '${set}'; want ${SETS.join(' or ')}`]);
  const parsed = parseCeiling(options.ceilingText);
  if (parsed.errors.length > 0) return failResult(1, parsed.errors);
  const run =
    options.run ?? (options.logDir !== undefined ? countLoggedRun(resolve(options.logDir), set) : null);
  if (run === null) return failResult(2, ['ceiling: --log=<dir> is required']);
  if (run.readFailure) return failResult(2, run.errors);
  if (run.errors.length > 0) return failResult(1, run.errors);
  if (run.empty) return failResult(2, [`the log folder ${run.logDir} holds no call lines`]);
  const current = parseClosedList(options.closedListText ?? '');
  if (current.errors.length > 0) return failResult(1, current.errors.map((e) => `closed-list: ${e}`));

  const rows = parsed.rows.filter((r) => r.set === set);
  const above: string[] = [];
  const projectBreaches = new Set<string>();
  let allBreach = false;
  for (const row of rows) {
    const metric = row.metric as CeilingMetricName;
    const measured =
      row.project === ALL ? run.totals[metric] : (run.projects[row.project]?.[metric] ?? 0);
    if (measured > row.ceiling) {
      above.push(`ABOVE ceiling: ${set} ${row.project} ${row.metric} ${measured} > ${row.ceiling}`);
      if (row.project === ALL) allBreach = true;
      else projectBreaches.add(row.project);
    }
  }
  if (above.length > 0) {
    const errors: string[] = [...above];
    const newCases: string[] = [];
    const overProjects =
      projectBreaches.size > 0
        ? [...projectBreaches].sort()
        : [...new Set(rows.filter((r) => r.project !== ALL).map((r) => r.project))].sort();
    const currentRows = current.rows.filter((r) => overProjects.includes(r.project));
    if (options.previousClosedListText === undefined) {
      errors.push(
        'CLOSED-LIST snapshot unavailable: listing every current closed-list row of the over-ceiling projects as new',
      );
      for (const r of currentRows) newCases.push(`NEW closed-list case: ${r.project} ${r.file} :: ${r.fullTitle}`);
    } else {
      const previous = parseClosedList(options.previousClosedListText);
      if (previous.errors.length > 0) {
        return failResult(1, previous.errors.map((e) => `previous closed-list: ${e}`));
      }
      const label = options.previousLabel ?? 'previous closed-list';
      errors.push(`closed-list snapshot: ${label} (${previous.rows.length} rows)`);
      const known = new Set(previous.rows.map((r) => `${r.project}\u0000${r.file}\u0000${r.fullTitle}`));
      for (const r of currentRows) {
        if (!known.has(`${r.project}\u0000${r.file}\u0000${r.fullTitle}`)) {
          newCases.push(`NEW closed-list case: ${r.project} ${r.file} :: ${r.fullTitle}`);
        }
      }
    }
    errors.push(...newCases);
    return {
      exitCode: 1,
      errors,
      above,
      newCases,
      stdout: '',
      stderr: `${errors.join('\n')}\n`,
      summary: '',
      timeLine: null,
    };
  }

  const summary = `ceiling: ok (${set}: ${run.totals.product_calls} product calls, ${run.totals.storage_calls} storage calls, ${run.totals.child_starts} child starts, ${run.callFiles.length} files; within ${parsed.rows.length} row ceilings)`;
  const out: string[] = [summary];
  if (run.calls > 0 && run.totals.null_storage === run.calls) {
    out.push('notice: no call carries storage data (every call carries null storage); storage calls read zero');
  }
  let timeLine: string | null = null;
  if (options.wallText !== undefined && options.wallText !== null) {
    timeLine = `time: ${options.wallText.trim()} s (printed, gates nothing)`;
    out.push(timeLine);
  }
  return {
    exitCode: 0,
    errors: [],
    above: [],
    newCases: [],
    stdout: `${out.join('\n')}\n`,
    stderr: '',
    summary,
    timeLine,
  };
};

export interface LowerRowChange {
  readonly set: string;
  readonly project: string;
  readonly metric: string;
  readonly fromLowest: number;
  readonly fromCeiling: number;
  readonly to: number;
}

export interface LowerCeilingOptions {
  readonly ceilingText: string;
  readonly set: string;
  readonly run?: LogCount;
  readonly logDir?: string;
}

export interface LowerCeilingResult {
  readonly exitCode: number;
  readonly errors: readonly string[];
  readonly stdout: string;
  readonly stderr: string;
  readonly changed: readonly LowerRowChange[];
  readonly text: string | null;
  readonly wrote: boolean;
}

const failLower = (exitCode: number, errors: readonly string[]): LowerCeilingResult => ({
  exitCode,
  errors,
  stdout: '',
  stderr: errors.length > 0 ? `${errors.join('\n')}\n` : '',
  changed: [],
  text: null,
  wrote: false,
});

export const lowerCeiling = (options: LowerCeilingOptions): LowerCeilingResult => {
  const set = options.set;
  if (!isSet(set)) return failLower(2, [`ceiling: unknown set '${set}'; want ${SETS.join(' or ')}`]);
  const parsed = parseCeiling(options.ceilingText);
  if (parsed.errors.length > 0) return failLower(1, parsed.errors);
  const run = options.run ?? (options.logDir !== undefined ? countLoggedRun(resolve(options.logDir), set) : null);
  if (run === null) return failLower(2, ['ceiling: --log=<dir> is required']);
  if (run.readFailure) return failLower(2, run.errors);
  if (run.errors.length > 0) return failLower(1, run.errors);
  if (run.empty) return failLower(2, [`the log folder ${run.logDir} holds no call lines`]);

  const measuredOf = (row: CeilingRow): number =>
    row.project === ALL
      ? run.totals[row.metric as CeilingMetricName]
      : (run.projects[row.project]?.[row.metric as CeilingMetricName] ?? 0);

  const upward: string[] = [];
  for (const row of parsed.rows.filter((r) => r.set === set)) {
    const measured = measuredOf(row);
    if (measured > row.ceiling) {
      upward.push(
        `RAISE needed: ${set} ${row.project} ${row.metric} ${measured} > ${row.ceiling} (raise by hand with a reason; --lower only lowers)`,
      );
    }
  }
  if (upward.length > 0) return failLower(1, upward);

  const changed: LowerRowChange[] = [];
  const nextRows: CeilingRow[] = [];
  for (const row of parsed.rows) {
    if (row.set !== set) {
      nextRows.push(row);
      continue;
    }
    const measured = measuredOf(row);
    if (row.lowest !== measured || row.ceiling !== measured || row.reason !== '-') {
      changed.push({ set, project: row.project, metric: row.metric, fromLowest: row.lowest, fromCeiling: row.ceiling, to: measured });
    }
    nextRows.push({ ...row, lowest: measured, ceiling: measured, reason: '-' });
  }
  if (changed.length === 0) {
    return {
      exitCode: 0,
      errors: [],
      stdout: `ceiling: no change (${set}: all rows already at lowest=ceiling=measured, reason '-')\n`,
      stderr: '',
      changed: [],
      text: null,
      wrote: false,
    };
  }
  const text = [
    HEADER.join('\t'),
    ...nextRows.map((r) => [r.set, r.project, r.metric, String(r.lowest), String(r.ceiling), r.reason].map(escapeField).join('\t')),
  ].join('\n');
  const lines = [
    ...changed.map(
      (c) => `lowered: ${c.set} ${c.project} ${c.metric} ${c.fromLowest}/${c.fromCeiling} -> ${c.to}`,
    ),
    `ceiling: lowered ${set}: ${changed.length} rows set to lowest=ceiling=measured, reason '-'`,
  ];
  return {
    exitCode: 0,
    errors: [],
    stdout: `${lines.join('\n')}\n`,
    stderr: '',
    changed,
    text: `${text}\n`,
    wrote: true,
  };
};

// ---------------------------------------------------------------------------
// command line

const CEILING_PATH = join(ROOT, 'tests/ledger/ceiling.tsv');
const CLOSED_LIST_PATH = join(ROOT, 'tests/ledger/closed-list.tsv');

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

function usage(message?: string): never {
  if (message !== undefined) process.stderr.write(`ceiling: ${message}\n`);
  process.stderr.write(
    'usage: bun tests/support/ceiling.ts --check --set=<everyday|release> --log=<dir> [--ceiling-file=<path>] [--closed-list=<path>] [--previous-closed-list=<path>]\n' +
      '       bun tests/support/ceiling.ts --lower --set=<everyday|release> --log=<dir> [--ceiling-file=<path>]\n',
  );
  process.exit(2);
}

interface CliInvocation {
  readonly mode: 'check' | 'lower';
  readonly values: Readonly<Record<string, string>>;
}

const VALUE_FLAGS = ['set', 'log', 'ceiling-file', 'closed-list', 'previous-closed-list'];

function parseCli(argv: readonly string[]): CliInvocation | string {
  let mode: 'check' | 'lower' | null = null;
  const values: Record<string, string> = {};
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i]!;
    if (arg === '--check' || arg === '--lower') {
      const next = arg.slice(2) as 'check' | 'lower';
      if (mode !== null) return '--check and --lower cannot be combined or repeated';
      mode = next;
      continue;
    }
    if (arg.startsWith('--')) {
      const eq = arg.indexOf('=');
      const name = eq >= 0 ? arg.slice(2, eq) : arg.slice(2);
      if (!VALUE_FLAGS.includes(name)) return `unknown argument '${arg}'`;
      let value: string | undefined;
      if (eq >= 0) value = arg.slice(eq + 1);
      else {
        value = argv[i + 1];
        if (value === undefined || value.startsWith('--')) return `${arg} takes a value`;
        i += 1;
      }
      values[name] = value;
      continue;
    }
    return `unknown argument '${arg}'`;
  }
  if (mode === null) return 'one of --check or --lower is required';
  if (values.set === undefined) return '--set=<everyday|release> is required';
  if (values.log === undefined) return '--log=<dir> is required';
  if (mode === 'lower' && (values['closed-list'] !== undefined || values['previous-closed-list'] !== undefined)) {
    return '--lower takes no closed-list flags';
  }
  return { mode, values };
}

const readOrExit = (path: string, label: string): string => {
  try {
    return readFileSync(path, 'utf8');
  } catch (err) {
    process.stderr.write(`ceiling: cannot read ${label} ${path}: ${(err as Error).message}\n`);
    process.exit(2);
  }
};

const snapshotFromGit = (): { text: string; label: string } | null => {
  const top = spawnSync('git', ['rev-parse', '--show-toplevel'], { cwd: process.cwd(), encoding: 'utf8' });
  const repo = (top.stdout ?? '').trim();
  if (top.error || top.status !== 0 || repo === '') return null;
  const log = spawnSync('git', ['log', '-1', '--format=%H', '--', 'tests/ledger/ceiling.tsv'], { cwd: repo, encoding: 'utf8' });
  const sha = (log.stdout ?? '').trim();
  if (log.error || log.status !== 0 || !/^[0-9a-f]{7,40}$/.test(sha)) return null;
  // the closed list is over 1 MiB, so the default 1 MiB spawn buffer fails ENOBUFS on a breach
  const show = spawnSync('git', ['show', `${sha}:tests/ledger/closed-list.tsv`], {
    cwd: repo,
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
  });
  if (show.error || show.status !== 0) return null;
  return { text: show.stdout, label: `commit ${sha}` };
};

function main(): void {
  const parsed = parseCli(process.argv.slice(2));
  if (typeof parsed === 'string') usage(parsed);
  const { mode, values } = parsed;
  const ceilingPath = resolve(values['ceiling-file'] ?? CEILING_PATH);
  const logDir = resolve(values.log!);
  if (mode === 'lower') {
    const ceilingText = readOrExit(ceilingPath, 'ceiling file');
    const result = lowerCeiling({ ceilingText, set: values.set!, logDir });
    if (result.exitCode === 0 && result.text !== null) {
      try {
        const tmp = `${ceilingPath}.tmp-${process.pid}`;
        writeFileSync(tmp, result.text);
        renameSync(tmp, ceilingPath);
      } catch (err) {
        process.stderr.write(`ceiling: cannot write ${ceilingPath}: ${(err as Error).message}\n`);
        process.exit(2);
      }
    }
    if (result.stdout !== '') process.stdout.write(result.stdout);
    if (result.stderr !== '') process.stderr.write(result.stderr);
    process.exit(result.exitCode);
  }
  const ceilingText = readOrExit(ceilingPath, 'ceiling file');
  const closedListPath = resolve(values['closed-list'] ?? CLOSED_LIST_PATH);
  const closedListText = readOrExit(closedListPath, 'closed-list file');
  let previousClosedListText: string | undefined;
  let previousLabel: string | undefined;
  if (values['previous-closed-list'] !== undefined) {
    const previousPath = resolve(values['previous-closed-list']);
    previousClosedListText = readOrExit(previousPath, 'previous closed-list');
    previousLabel = previousPath;
  } else {
    const snapshot = snapshotFromGit();
    if (snapshot !== null) {
      previousClosedListText = snapshot.text;
      previousLabel = snapshot.label;
    }
  }
  let wallText: string | undefined;
  const wallPath = join(logDir, 'wall.txt');
  try {
    if (existsSync(wallPath) && statSync(wallPath).isFile()) wallText = readFileSync(wallPath, 'utf8');
  } catch {
    wallText = undefined;
  }
  const result = checkCeiling({
    ceilingText,
    set: values.set!,
    logDir,
    closedListText,
    previousClosedListText,
    previousLabel,
    wallText,
  });
  if (result.stdout !== '') process.stdout.write(result.stdout);
  if (result.stderr !== '') process.stderr.write(result.stderr);
  process.exit(result.exitCode);
}

if (isMain()) main();
