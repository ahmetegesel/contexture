// The outside-case ledger baseline: counts for each ledger file, its family, outside cases,
// product calls from the launch log, and project walls from the raw logs, written beside the
// eight family ledgers as tests/ledger/baseline.tsv.
//
//   bun tests/support/ledger-baseline.ts            print the generated baseline
//   bun tests/support/ledger-baseline.ts --write    write tests/ledger/baseline.tsv
//   bun tests/support/ledger-baseline.ts --check    compare with tests/ledger/baseline.tsv
//
// Every raw input is named by workspace-relative path and sha256 in the baseline's raw rows.
// A launch log's sha256 is the tree digest of its worker-*.jsonl files: sha256 of the sorted
// lines "<file sha256>  <file name>\n". The script refuses a family file absent from the stored
// launch logs, so a missing file is run logged and never left as a silent gap.
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { FAMILIES, checkLedgerOwnership, parseLedger } from './check-ledger';

const ROOT = fileURLToPath(new URL('../..', import.meta.url)).replace(/\/$/, '');
const OUT = join(ROOT, 'tests/ledger/baseline.tsv');

export const BASELINE_HEADER = [
  'record',
  'run',
  'family',
  'file',
  'project',
  'outside_cases',
  'ledger_rows',
  'product_calls',
  'null_storage_calls',
  'storage_calls',
  'log_sources',
  'wall_s',
  'wall_source',
  'files',
  'tests',
  'name',
  'kind',
  'path',
  'sha256',
  'reads',
  'report_expanded',
  'report_distinct',
  'ledger_distinct',
  'remainder',
  'note',
] as const;

export type BaselineColumn = (typeof BASELINE_HEADER)[number];
export type BaselineRow = Record<BaselineColumn, string>;

const FRESH_PROJECTS = ['unit-record', 'unit-verbs', 'store-module', 'engine', 'hooks'] as const;
type FreshProject = (typeof FRESH_PROJECTS)[number];

const AREA_PROJECT: Record<string, string> = {
  base: 'base',
  'driver-smoke': 'driver-smoke',
  drivers: 'drivers',
  engine: 'engine',
  hooks: 'hooks',
  integration: 'integration',
  'store-module': 'store-module',
  'unit-record': 'unit-record',
  'unit-verbs': 'unit-verbs',
};

interface RawInput {
  readonly name: string;
  readonly path: string;
  readonly kind: string;
  readonly note: string;
}

const RAW_INPUTS: readonly RawInput[] = [
  {
    name: 'fast-after-end',
    path: '.contexture/tmp/end-gate-after-side/fast-after-end',
    kind: 'launch-log-tree',
    note: 'stored end-gate fast launch log at cut de8ffb61; worker-*.jsonl tree digest',
  },
  {
    name: 'heavy-after-end',
    path: '.contexture/tmp/end-gate-after-side/heavy-after-end',
    kind: 'launch-log-tree',
    note: 'stored end-gate heavy launch log at cut de8ffb61; worker-*.jsonl tree digest',
  },
  {
    name: 'concurrency-log',
    path: '.contexture/tmp/ledger-close-baseline/log-concurrency',
    kind: 'launch-log-tree',
    note: 'fresh logged pass for tests/unit-verbs/concurrency.test.ts (18 passed, 79 calls) in the ledger close because that family file is absent from the stored end logs; worker-*.jsonl tree digest',
  },
  ...FRESH_PROJECTS.flatMap((project): RawInput[] => [
    {
      name: `${project}-report`,
      path: `.contexture/tmp/core-separation-inward-ledger/reports/${project}.json`,
      kind: 'vitest-json-report',
      note: `fresh full vitest JSON report of the ${project} project at cut de8ffb61; expanded cases and file membership`,
    },
    {
      name: `${project}-timing`,
      path: `.contexture/tmp/core-separation-inward-ledger/reports/${project}.timing.json`,
      kind: 'vitest-timing-report',
      note: `fresh full vitest timing report of the ${project} project at cut de8ffb61; single-run project wall`,
    },
  ]),
  {
    name: 'gate-fast-nolog',
    path: '.contexture/tmp/end-gate-machines-landing-head/gate/fast-nolog.out',
    kind: 'gate-output',
    note: 'stored no-log fast set output at cut de8ffb61; 16 project timing lines; single run',
  },
  {
    name: 'nolog-summary',
    path: '.contexture/tmp/end-gate-machines-landing-head/gate/nolog-summary.txt',
    kind: 'gate-summary',
    note: 'stored no-log fast set summary at cut de8ffb61; start and rc lines; single run',
  },
  {
    name: 'heavy-after',
    path: '.contexture/tmp/end-gate-after-side/heavy-after.out',
    kind: 'heavy-output',
    note: 'stored heavy set output after side at cut de8ffb61; 30 entry timing lines; single run',
  },
  {
    name: 'heavy-summary',
    path: '.contexture/tmp/end-gate-after-side/heavy-summary.txt',
    kind: 'heavy-summary',
    note: 'stored heavy set summary after side at cut de8ffb61; start and rc lines; single run',
  },
];

const sha256 = (data: Buffer | string): string => createHash('sha256').update(data).digest('hex');

class NoRawLogsError extends Error {}

const locateWorkspaceRoot = (): string => {
  const candidates = [ROOT, resolve(ROOT, '../..')];
  for (const candidate of candidates) {
    if (existsSync(join(candidate, '.contexture/tmp/end-gate-after-side/fast-after-end'))) return candidate;
  }
  throw new NoRawLogsError(`ledger-baseline: no raw logs under ${ROOT} or ${resolve(ROOT, '../..')}; run it where .contexture/tmp holds the cut raw logs`);
};

const normalizeFile = (path: string): string => {
  const p = path.replace(/\\/g, '/');
  const t = p.lastIndexOf('/tests/');
  return t >= 0 ? p.slice(t + 1) : p;
};

interface CallCount {
  calls: number;
  nulls: number;
  storage: number;
}

interface LaunchLog {
  readonly perFile: Map<string, CallCount>;
  readonly sha256: string;
  readonly files: number;
  readonly commit: string;
  readonly binarySha256: string;
}

const readLaunchLog = (workspace: string, rawPath: string): LaunchLog => {
  const abs = join(workspace, rawPath);
  const names = readdirSync(abs).filter((n) => n.endsWith('.jsonl')).sort();
  const perFile = new Map<string, CallCount>();
  const digestLines: string[] = [];
  let commit = '';
  let binarySha256 = '';
  for (const name of names) {
    const buf = readFileSync(join(abs, name));
    digestLines.push(`${sha256(buf)}  ${name}\n`);
    for (const line of buf.toString('utf8').split('\n')) {
      if (line.length === 0) continue;
      let parsed: { kind?: string; file?: string; storage?: unknown; commit?: string; binarySha256?: string };
      try {
        parsed = JSON.parse(line) as typeof parsed;
      } catch {
        continue;
      }
      if (parsed.kind === 'run') {
        if (commit === '' && typeof parsed.commit === 'string') commit = parsed.commit;
        if (binarySha256 === '' && typeof parsed.binarySha256 === 'string') binarySha256 = parsed.binarySha256;
        continue;
      }
      if (parsed.kind !== 'call' || typeof parsed.file !== 'string') continue;
      const entry = perFile.get(parsed.file) ?? { calls: 0, nulls: 0, storage: 0 };
      entry.calls += 1;
      if (Array.isArray(parsed.storage) && parsed.storage.length > 0) entry.storage += parsed.storage.length;
      else entry.nulls += 1;
      perFile.set(parsed.file, entry);
    }
  }
  return { perFile, sha256: sha256(digestLines.join('')), files: names.length, commit, binarySha256 };
};

const fileSha = (workspace: string, rawPath: string): string => sha256(readFileSync(join(workspace, rawPath)));

const blankRow = (record: string): BaselineRow => {
  const row = {} as Record<BaselineColumn, string>;
  for (const col of BASELINE_HEADER) row[col] = '';
  row.record = record;
  return row;
};

const parseTime = (clock: string): number => {
  const [h, m, s] = clock.split(':').map(Number);
  return (h ?? 0) * 3600 + (m ?? 0) * 60 + (s ?? 0);
};

interface ReportInfo {
  readonly files: Set<string>;
  readonly keys: Set<string>;
  readonly assertions: number;
}

const readReport = (workspace: string, project: FreshProject): ReportInfo => {
  const path = `.contexture/tmp/core-separation-inward-ledger/reports/${project}.json`;
  const parsed = JSON.parse(readFileSync(join(workspace, path), 'utf8')) as {
    numTotalTests?: number;
    testResults?: Array<{ name?: string; assertionResults?: Array<{ fullName?: string; title?: string; ancestorTitles?: string[] }> }>;
  };
  const files = new Set<string>();
  const keys = new Set<string>();
  let assertions = 0;
  for (const suite of parsed.testResults ?? []) {
    const file = normalizeFile(suite.name ?? '');
    files.add(file);
    for (const a of suite.assertionResults ?? []) {
      assertions += 1;
      const title = a.fullName ?? [...(a.ancestorTitles ?? []), a.title ?? ''].join(' ').trim();
      keys.add(`${file} :: ${title}`);
    }
  }
  return { files, keys, assertions: parsed.numTotalTests ?? assertions };
};

interface FreshWall {
  readonly project: FreshProject;
  readonly files: string;
  readonly tests: string;
  readonly wallS: string;
}

const readFreshWall = (workspace: string, project: FreshProject): FreshWall => {
  const path = `.contexture/tmp/core-separation-inward-ledger/reports/${project}.timing.json`;
  const parsed = JSON.parse(readFileSync(join(workspace, path), 'utf8')) as {
    wallMs?: number;
    projects?: Array<{ wallMs?: number; files?: number; tests?: number }>;
  };
  const p = parsed.projects?.[0] ?? {};
  const ms = parsed.wallMs ?? p.wallMs ?? 0;
  return {
    project,
    files: String(p.files ?? 0),
    tests: String(p.tests ?? 0),
    wallS: (ms / 1000).toFixed(1),
  };
};

interface FastProjectWall {
  readonly project: string;
  readonly wallS: string;
  readonly files: string;
  readonly tests: string;
}

const parseFastNolog = (text: string): FastProjectWall[] => {
  const out: FastProjectWall[] = [];
  const re = /^ {2}(\S+) ([\d.]+) s \([\d.]+ s to [\d.]+ s\) (\d+) files (\d+) tests$/;
  for (const line of text.split('\n')) {
    const m = re.exec(line);
    if (m) out.push({ project: m[1]!, wallS: m[2]!, files: m[3]!, tests: m[4]! });
  }
  return out;
};

interface HeavyEntryWall {
  readonly file: string;
  readonly tests: string;
  readonly wallS: string;
  readonly rc: string;
}

const parseHeavyEntries = (text: string): HeavyEntryWall[] => {
  const out: HeavyEntryWall[] = [];
  const lines = text.split('\n');
  let current: string | null = null;
  let tests = '';
  let wallS = '';
  for (const line of lines) {
    const start = /^heavy: (.+\.test\.ts)$/.exec(line);
    if (start) {
      current = start[1]!;
      tests = '';
      wallS = '';
      continue;
    }
    const timing = /^timing: (\d+) tests in 1 projects, ([\d.]+) s from/.exec(line);
    if (timing && current !== null) {
      tests = timing[1]!;
      wallS = timing[2]!;
      continue;
    }
    const done = /^heavy: (.+\.test\.ts) rc=(\d+)$/.exec(line);
    if (done && current !== null && done[1] === current) {
      out.push({ file: current, tests, wallS, rc: done[2]! });
      current = null;
    }
  }
  return out;
};

const projectOfFile = (file: string, reportFileSets: Map<FreshProject, Set<string>>): string => {
  for (const p of FRESH_PROJECTS) {
    if (reportFileSets.get(p)?.has(file)) return p;
  }
  const area = file.split('/')[1] ?? '';
  return AREA_PROJECT[area] ?? area;
};

export interface BaselineData {
  readonly rows: BaselineRow[];
  readonly text: string;
}

export const generateBaseline = (): BaselineData => {
  const workspace = locateWorkspaceRoot();
  const rawByName = new Map<string, RawInput>(RAW_INPUTS.map((r) => [r.name, r]));

  const fastLog = readLaunchLog(workspace, rawByName.get('fast-after-end')!.path);
  const heavyLog = readLaunchLog(workspace, rawByName.get('heavy-after-end')!.path);
  const concurrencyLog = readLaunchLog(workspace, rawByName.get('concurrency-log')!.path);
  const logs: ReadonlyArray<readonly [string, LaunchLog]> = [
    ['fast-after-end', fastLog],
    ['heavy-after-end', heavyLog],
    ['concurrency-log', concurrencyLog],
  ];

  const reportInfos = new Map<FreshProject, ReportInfo>();
  const reportFileSets = new Map<FreshProject, Set<string>>();
  for (const p of FRESH_PROJECTS) {
    const info = readReport(workspace, p);
    reportInfos.set(p, info);
    reportFileSets.set(p, info.files);
  }

  const freshWalls = new Map<FreshProject, FreshWall>();
  for (const p of FRESH_PROJECTS) freshWalls.set(p, readFreshWall(workspace, p));

  const fastNologText = readFileSync(join(workspace, rawByName.get('gate-fast-nolog')!.path), 'utf8');
  const fastNolog = parseFastNolog(fastNologText);
  if (fastNolog.length !== 16) throw new Error(`ledger-baseline: expected 16 fast-nolog project walls, read ${fastNolog.length}`);
  const nologSummary = readFileSync(join(workspace, rawByName.get('nolog-summary')!.path), 'utf8');
  const nologStart = /^fast-nolog start (\d\d:\d\d:\d\d)/m.exec(nologSummary);
  const nologRc = /^fast-nolog rc=(\d+) (\d\d:\d\d:\d\d)/m.exec(nologSummary);
  if (!nologStart || !nologRc) throw new Error('ledger-baseline: cannot read the fast-nolog start and rc lines');
  const nologWallS = String(parseTime(nologRc[2]!) - parseTime(nologStart[1]!));

  const heavyText = readFileSync(join(workspace, rawByName.get('heavy-after')!.path), 'utf8');
  const heavyEntries = parseHeavyEntries(heavyText);
  if (heavyEntries.length !== 30) throw new Error(`ledger-baseline: expected 30 heavy entries, read ${heavyEntries.length}`);
  const heavySummary = readFileSync(join(workspace, rawByName.get('heavy-summary')!.path), 'utf8');
  const heavyStart = /^start (\d\d:\d\d:\d\d)/m.exec(heavySummary);
  const heavyRc = /^heavy-after rc=(\d+) (\d\d:\d\d:\d\d)/m.exec(heavySummary);
  if (!heavyStart || !heavyRc) throw new Error('ledger-baseline: cannot read the heavy start and rc lines');
  const heavyWallS = String(parseTime(heavyRc[2]!) - parseTime(heavyStart[1]!));
  const heavyEntryByFile = new Map(heavyEntries.map((e) => [`tests/${e.file}`, e]));
  const heavyEntrySumS = heavyEntries.reduce((sum, e) => sum + Number(e.wallS), 0).toFixed(1);

  const rows: BaselineRow[] = [];

  // raw inputs, with the hash of each raw log or report read
  for (const raw of RAW_INPUTS) {
    const row = blankRow('raw');
    row.name = raw.name;
    row.path = raw.path;
    row.kind = raw.kind;
    row.note = raw.note;
    if (raw.kind === 'launch-log-tree') {
      const log = raw.name === 'fast-after-end' ? fastLog : raw.name === 'heavy-after-end' ? heavyLog : concurrencyLog;
      row.sha256 = log.sha256;
      row.note = `${raw.note} (${log.files} worker files; commit ${log.commit}; product ${log.binarySha256})`;
    } else {
      row.sha256 = fileSha(workspace, raw.path);
    }
    rows.push(row);
  }

  // fresh full project walls (single run each)
  for (const p of FRESH_PROJECTS) {
    const wall = freshWalls.get(p)!;
    const row = blankRow('project');
    row.run = 'fresh-full';
    row.project = p;
    row.files = wall.files;
    row.tests = wall.tests;
    row["wall_s"] = wall.wallS;
    row["wall_source"] = `${p}-timing`;
    row.reads = 'single run';
    row.note = `fresh full vitest project report at cut ${fastLog.commit}; product ${fastLog.binarySha256}`;
    rows.push(row);
  }

  // fast-nolog project walls (single run each) and the run total
  for (const wall of fastNolog) {
    const row = blankRow('project');
    row.run = 'fast-nolog';
    row.project = wall.project;
    row.files = wall.files;
    row.tests = wall.tests;
    row["wall_s"] = wall.wallS;
    row["wall_source"] = 'gate-fast-nolog';
    row.reads = 'single run';
    row.note = `no-log fast set project wall at cut ${fastLog.commit}; one project per invocation`;
    rows.push(row);
  }
  {
    const row = blankRow('project');
    row.run = 'fast-nolog-total';
    row.project = '(all-fast)';
    row.files = String(fastNolog.reduce((s, w) => s + Number(w.files), 0));
    row.tests = String(fastNolog.reduce((s, w) => s + Number(w.tests), 0));
    row["wall_s"] = nologWallS;
    row["wall_source"] = 'nolog-summary';
    row.reads = 'single run';
    row.note = `16 projects, start ${nologStart[1]}, rc=${nologRc[1]} ${nologRc[2]}, single run`;
    rows.push(row);
  }

  // heavy entry walls (single run each) and the run total
  for (const entry of heavyEntries) {
    const area = entry.file.split('/')[0] ?? '';
    const row = blankRow('project');
    row.run = 'heavy-entry';
    row.project = AREA_PROJECT[area] ?? area;
    row.file = `tests/${entry.file}`;
    row.tests = entry.tests;
    row["wall_s"] = entry.wallS;
    row["wall_source"] = 'heavy-after';
    row.reads = 'single run';
    row.note = `heavy set entry wall at cut ${fastLog.commit}; rc=${entry.rc}`;
    rows.push(row);
  }
  {
    const row = blankRow('project');
    row.run = 'heavy-total';
    row.project = '(all-heavy)';
    row.files = String(heavyEntries.length);
    row.tests = String(heavyEntries.reduce((s, e) => s + Number(e.tests), 0));
    row["wall_s"] = heavyWallS;
    row["wall_source"] = 'heavy-summary';
    row.reads = 'single run';
    row.note = `30 entries, all rc 0; start ${heavyStart[1]}, end ${heavyRc[2]}; sum of entry timing walls ${heavyEntrySumS} s; no heavy per-project wall exists in the raw output`;
    rows.push(row);
  }

  // ledger rows grouped by family and file
  const familyRows = new Map<string, ReturnType<typeof parseLedger>['rows']>();
  const ledgerTexts = new Map<string, string>();
  for (const family of FAMILIES) {
    const text = readFileSync(join(ROOT, 'tests/ledger', `${family}.tsv`), 'utf8');
    ledgerTexts.set(family, text);
    const parsed = parseLedger(text, family);
    if (parsed.errors.length > 0) throw new Error(`ledger-baseline: ${family}.tsv has errors: ${parsed.errors[0]}`);
    familyRows.set(family, parsed.rows);
  }
  const ownershipErrors = checkLedgerOwnership(ledgerTexts);
  if (ownershipErrors.length > 0) throw new Error(`ledger-baseline: ${ownershipErrors[0]}`);

  interface FileCallTotals {
    calls: number;
    nulls: number;
    storage: number;
    sources: string[];
  }
  const fileCallTotals = new Map<string, FileCallTotals>();
  const allLedgerFiles = new Set<string>();
  for (const rowsOfFamily of familyRows.values()) for (const r of rowsOfFamily) allLedgerFiles.add(r.file);
  for (const file of [...allLedgerFiles].sort()) {
    const totals: FileCallTotals = { calls: 0, nulls: 0, storage: 0, sources: [] };
    for (const [source, log] of logs) {
      const c = log.perFile.get(file);
      if (c !== undefined && c.calls > 0) {
        totals.calls += c.calls;
        totals.nulls += c.nulls;
        totals.storage += c.storage;
        totals.sources.push(source);
      }
    }
    if (totals.calls === 0) {
      throw new Error(`ledger-baseline: family file ${file} is missing from the stored launch logs; run it logged and add its log to RAW_INPUTS`);
    }
    fileCallTotals.set(file, totals);
  }

  const wallForFile = (file: string): { wallS: string; wallSource: string; project: string } => {
    const project = projectOfFile(file, reportFileSets);
    if ((FRESH_PROJECTS as readonly string[]).includes(project)) {
      return { wallS: freshWalls.get(project as FreshProject)!.wallS, wallSource: `${project}-timing`, project };
    }
    const heavy = heavyEntryByFile.get(file);
    if (heavy !== undefined) return { wallS: heavy.wallS, wallSource: 'heavy-after', project };
    const fast = fastNolog.find((w) => w.project === project);
    if (fast !== undefined) return { wallS: fast.wallS, wallSource: 'gate-fast-nolog', project };
    throw new Error(`ledger-baseline: no project wall for ${file} (project ${project})`);
  };

  // family rows and file rows
  const familyFileRows = new Map<string, Array<{ file: string; rows: number; distinct: number }>>();
  for (const family of FAMILIES) {
    const rowsOfFamily = familyRows.get(family)!;
    const byFile = new Map<string, { rows: number; keys: Set<string> }>();
    for (const r of rowsOfFamily) {
      const entry = byFile.get(r.file) ?? { rows: 0, keys: new Set<string>() };
      entry.rows += 1;
      entry.keys.add(`${r.file} :: ${r.fullTitle}`);
      byFile.set(r.file, entry);
    }
    const fileStats = [...byFile.entries()]
      .map(([file, v]) => ({ file, rows: v.rows, distinct: v.keys.size }))
      .sort((a, b) => (a.file < b.file ? -1 : a.file > b.file ? 1 : 0));
    familyFileRows.set(family, fileStats);

    const famRow = blankRow('family');
    famRow.family = family;
    famRow.files = String(fileStats.length);
    famRow.ledger_rows = String(rowsOfFamily.length);
    famRow.outside_cases = String(fileStats.reduce((s, f) => s + f.distinct, 0));
    famRow.product_calls = String(fileStats.reduce((s, f) => s + (fileCallTotals.get(f.file)?.calls ?? 0), 0));
    famRow.null_storage_calls = String(fileStats.reduce((s, f) => s + (fileCallTotals.get(f.file)?.nulls ?? 0), 0));
    famRow.storage_calls = String(fileStats.reduce((s, f) => s + (fileCallTotals.get(f.file)?.storage ?? 0), 0));
    famRow.note = 'distinct cases in this family ledger; product calls are the sum over the family\'s distinct files';
    rows.push(famRow);

    for (const stat of fileStats) {
      const calls = fileCallTotals.get(stat.file)!;
      const wall = wallForFile(stat.file);
      const row = blankRow('file');
      row.family = family;
      row.file = stat.file;
      row.project = wall.project;
      row.outside_cases = String(stat.distinct);
      row.ledger_rows = String(stat.rows);
      row.product_calls = String(calls.calls);
      row.null_storage_calls = String(calls.nulls);
      row.storage_calls = String(calls.storage);
      row.log_sources = calls.sources.join(',');
      row["wall_s"] = wall.wallS;
      row["wall_source"] = wall.wallSource;
      rows.push(row);
    }
  }

  // project distinct-case sums and remainders
  const distinctKeys = new Set<string>();
  for (const rowsOfFamily of familyRows.values()) {
    for (const r of rowsOfFamily) distinctKeys.add(`${r.file} :: ${r.fullTitle}`);
  }
  const ledgerDistinctByProject = new Map<string, number>();
  for (const key of distinctKeys) {
    const file = key.slice(0, key.indexOf(' :: '));
    const p = projectOfFile(file, reportFileSets);
    ledgerDistinctByProject.set(p, (ledgerDistinctByProject.get(p) ?? 0) + 1);
  }
  let totalExpanded = 0;
  let totalDistinct = 0;
  let totalLedgerDistinct = 0;
  for (const p of FRESH_PROJECTS) {
    const expanded = reportInfos.get(p)!.assertions;
    const distinctReport = reportInfos.get(p)!.keys.size;
    const distinct = ledgerDistinctByProject.get(p) ?? 0;
    totalExpanded += expanded;
    totalDistinct += distinctReport;
    totalLedgerDistinct += distinct;
    const row = blankRow('sum');
    row.project = p;
    row.report_expanded = String(expanded);
    row.report_distinct = String(distinctReport);
    row.ledger_distinct = String(distinct);
    row.remainder = String(distinctReport - distinct);
    row.note = expanded === distinctReport
      ? 'distinct report file::full_title cases minus distinct ledger cases; one owning family per case and a mixed case split by assertion counts once'
      : 'distinct report file::full_title cases minus distinct ledger cases; one owning family per case and expanded results exceed distinct keys by duplicate-title multiplicity named in tests/ledger/README.md';
    rows.push(row);
  }
  {
    const row = blankRow('sum');
    row.project = '(five-projects)';
    row.report_expanded = String(totalExpanded);
    row.report_distinct = String(totalDistinct);
    row.ledger_distinct = String(totalLedgerDistinct);
    row.remainder = String(totalDistinct - totalLedgerDistinct);
    row.note = `unit-record + unit-verbs + store-module + engine + hooks distinct report cases ${totalDistinct}; expanded results ${totalExpanded} with unit-verbs multiplicity 4; one owning family per case, distinct ledger cases ${totalLedgerDistinct}; remainder ${totalDistinct - totalLedgerDistinct}`;
    rows.push(row);
  }
  {
    const otherCounts = new Map<string, number>();
    for (const key of distinctKeys) {
      const file = key.slice(0, key.indexOf(' :: '));
      const p = projectOfFile(file, reportFileSets);
      if (!(FRESH_PROJECTS as readonly string[]).includes(p)) otherCounts.set(p, (otherCounts.get(p) ?? 0) + 1);
    }
    const otherTotal = [...otherCounts.values()].reduce((s, n) => s + n, 0);
    const row = blankRow('sum');
    row.project = '(other-projects)';
    row.report_expanded = '-';
    row.report_distinct = String(otherTotal);
    row.ledger_distinct = String(otherTotal);
    row.remainder = '0';
    row.note = `distinct ledger cases outside the five fresh family projects: ${[...otherCounts.entries()].sort().map(([p, n]) => `${p} ${n}`).join(', ')}`;
    rows.push(row);
  }

  const header = [
    `# tests/ledger/baseline.tsv: the outside-case ledger baseline at cut ${fastLog.commit} (product sha256 ${fastLog.binarySha256})`,
    '# generated by tests/support/ledger-baseline.ts from the raw logs named in the raw rows; do not edit by hand',
    '# regenerate: bun tests/support/ledger-baseline.ts --write    check: bun tests/support/ledger-baseline.ts --check',
    '# a launch log raw row sha256 is the tree digest of its worker-*.jsonl files: sha256 over sorted "<file sha256>  <file name>\\n" lines',
    '# cells escape backslash, tab, newline, and carriage return as \\\\, \\t, \\n, \\r',
  ];
  const escape = (v: string): string => v.replace(/\\/g, '\\\\').replace(/\t/g, '\\t').replace(/\n/g, '\\n').replace(/\r/g, '\\r');
  const body = [
    BASELINE_HEADER.join('\t'),
    ...rows.map((r) => BASELINE_HEADER.map((c) => escape(r[c])).join('\t')),
  ];
  return { rows, text: `${[...header, ...body].join('\n')}\n` };
};

const unescape = (raw: string): string => {
  let out = '';
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i]!;
    if (ch !== '\\') {
      out += ch;
      continue;
    }
    const next = raw[i + 1];
    if (next === '\\') out += '\\';
    else if (next === 't') out += '\t';
    else if (next === 'n') out += '\n';
    else if (next === 'r') out += '\r';
    else out += `\\${next ?? ''}`;
    i += 1;
  }
  return out;
};

export interface ParsedBaseline {
  readonly header: readonly string[];
  readonly rows: BaselineRow[];
  readonly errors: string[];
}

export const parseBaseline = (text: string): ParsedBaseline => {
  const errors: string[] = [];
  const lines = text.split('\n').filter((l) => l.length > 0 && !l.startsWith('#'));
  if (lines.length === 0) return { header: [], rows: [], errors: ['the baseline is empty'] };
  const header = lines[0]!.split('\t');
  if (header.join('\t') !== BASELINE_HEADER.join('\t')) errors.push(`the header row must be exactly: ${BASELINE_HEADER.join('\t')}`);
  const rows: BaselineRow[] = [];
  for (let i = 1; i < lines.length; i += 1) {
    const cells = lines[i]!.split('\t');
    if (cells.length !== BASELINE_HEADER.length) {
      errors.push(`line ${i + 1}: expected ${BASELINE_HEADER.length} columns, got ${cells.length}`);
      continue;
    }
    const row = {} as Record<BaselineColumn, string>;
    BASELINE_HEADER.forEach((col, j) => {
      row[col] = unescape(cells[j]!);
    });
    rows.push(row);
  }
  return { header, rows, errors };
};

export const baselineConsistencyErrors = (text: string, ledgerTexts: ReadonlyMap<string, string>): string[] => {
  const parsed = parseBaseline(text);
  const errors = [...parsed.errors];
  if (errors.length > 0) return errors;
  errors.push(...checkLedgerOwnership(ledgerTexts));
  const raw = parsed.rows.filter((r) => r.record === 'raw');
  const projects = parsed.rows.filter((r) => r.record === 'project');
  const families = parsed.rows.filter((r) => r.record === 'family');
  const files = parsed.rows.filter((r) => r.record === 'file');
  const sums = parsed.rows.filter((r) => r.record === 'sum');

  for (const r of raw) {
    if (!/^[0-9a-f]{64}$/.test(r.sha256)) errors.push(`raw row ${r.name}: sha256 must be 64 lowercase hex digits`);
    if (r.path === '' || !r.path.startsWith('.contexture/tmp/')) errors.push(`raw row ${r.name}: path must name a workspace scratch raw log`);
  }

  interface ExpectedFamilyFile {
    family: string;
    file: string;
    rows: number;
    distinct: number;
  }
  const expected = new Map<string, ExpectedFamilyFile>();
  const distinctKeysByProjectSource = new Map<string, string>();
  const fileProject = new Map<string, string>();
  for (const r of files) {
    if (fileProject.has(r.file) && fileProject.get(r.file) !== r.project) {
      errors.push(`file ${r.file}: project differs between family rows (${fileProject.get(r.file)} and ${r.project})`);
    }
    fileProject.set(r.file, r.project);
    if (!/^\d+$/.test(r.outside_cases) || Number(r.outside_cases) === 0) errors.push(`file row ${r.family} ${r.file}: outside_cases must be a positive integer`);
    if (!/^\d+$/.test(r.product_calls) || Number(r.product_calls) === 0) errors.push(`file row ${r.family} ${r.file}: product_calls must be a positive integer`);
    if (!/^\d+\.\d$/.test(r.wall_s)) errors.push(`file row ${r.family} ${r.file}: wall_s must be a one-decimal number`);
    if (r.wall_source === '') errors.push(`file row ${r.family} ${r.file}: wall_source is required`);
    if (!r.log_sources.split(',').every((s) => raw.some((x) => x.name === s))) errors.push(`file row ${r.family} ${r.file}: log_sources names an unlisted raw log`);
  }
  for (const [family, ledgerText] of ledgerTexts) {
    const ledger = parseLedger(ledgerText, family);
    if (ledger.errors.length > 0) {
      errors.push(...ledger.errors);
      continue;
    }
    const byFile = new Map<string, { rows: number; keys: Set<string> }>();
    for (const lr of ledger.rows) {
      const entry = byFile.get(lr.file) ?? { rows: 0, keys: new Set<string>() };
      entry.rows += 1;
      entry.keys.add(`${lr.file} :: ${lr.fullTitle}`);
      byFile.set(lr.file, entry);
      const key = `${lr.file} :: ${lr.fullTitle}`;
      if (!distinctKeysByProjectSource.has(key)) distinctKeysByProjectSource.set(key, lr.file);
    }
    const actualFamily = families.find((f) => f.family === family);
    if (actualFamily === undefined) {
      errors.push(`ledger ${family}: no family row in the baseline`);
      continue;
    }
    if (actualFamily.files !== String(byFile.size)) errors.push(`family ${family}: files ${actualFamily.files} does not match ledger file count ${byFile.size}`);
    if (actualFamily.ledger_rows !== String(ledger.rows.length)) errors.push(`family ${family}: ledger_rows ${actualFamily.ledger_rows} does not match ledger rows ${ledger.rows.length}`);
    const distinct = [...byFile.values()].reduce((s, v) => s + v.keys.size, 0);
    if (actualFamily.outside_cases !== String(distinct)) errors.push(`family ${family}: outside_cases ${actualFamily.outside_cases} does not match ledger distinct cases ${distinct}`);
    for (const [file, stat] of byFile) {
      expected.set(`${family}\u0000${file}`, { family, file, rows: stat.rows, distinct: stat.keys.size });
    }
  }
  const actualFileKeys = new Set(files.map((f) => `${f.family}\u0000${f.file}`));
  for (const [key, exp] of expected) {
    if (!actualFileKeys.has(key)) {
      errors.push(`missing file row for ${exp.family} ${exp.file}`);
      continue;
    }
    const row = files.find((f) => `${f.family}\u0000${f.file}` === key)!;
    if (row.ledger_rows !== String(exp.rows)) errors.push(`file row ${exp.family} ${exp.file}: ledger_rows ${row.ledger_rows} does not match ledger rows ${exp.rows}`);
    if (row.outside_cases !== String(exp.distinct)) errors.push(`file row ${exp.family} ${exp.file}: outside_cases ${row.outside_cases} does not match ledger distinct cases ${exp.distinct}`);
  }
  for (const key of actualFileKeys) {
    if (!expected.has(key)) {
      const [family, file] = key.split('\u0000');
      errors.push(`file row ${family} ${file} is not in ledger ${family}`);
    }
  }

  for (const r of projects) {
    if (r.reads !== 'single run') errors.push(`project row ${r.run} ${r.project} ${r.file}: reads must say single run`);
    if (!/^\d+(\.\d+)?$/.test(r.wall_s)) errors.push(`project row ${r.run} ${r.project}: wall_s must be numeric`);
    if (!raw.some((x) => x.name === r.wall_source)) errors.push(`project row ${r.run} ${r.project}: wall_source names an unlisted raw log`);
  }

  const freshTotals = new Map<string, number>();
  for (const r of projects.filter((p) => p.run === 'fresh-full')) freshTotals.set(r.project, Number(r.tests));
  const distinctByProject = new Map<string, number>();
  for (const file of distinctKeysByProjectSource.values()) {
    const p = fileProject.get(file) ?? (AREA_PROJECT[file.split('/')[1] ?? ''] ?? file.split('/')[1] ?? '');
    distinctByProject.set(p, (distinctByProject.get(p) ?? 0) + 1);
  }
  let sumExpanded = 0;
  let sumDistinct = 0;
  let sumLedger = 0;
  for (const p of FRESH_PROJECTS) {
    const row = sums.find((s) => s.project === p);
    if (row === undefined) {
      errors.push(`sum row for project ${p} is missing`);
      continue;
    }
    const expanded = freshTotals.get(p);
    const distinct = distinctByProject.get(p) ?? 0;
    if (expanded === undefined) errors.push(`fresh-full project row for ${p} is missing`);
    else if (row.report_expanded !== String(expanded)) errors.push(`sum ${p}: report_expanded ${row.report_expanded} does not match fresh report results ${expanded}`);
    if (row.ledger_distinct !== String(distinct)) errors.push(`sum ${p}: ledger_distinct ${row.ledger_distinct} does not match distinct ledger cases ${distinct}`);
    if (Number(row.report_distinct) !== Number(row.ledger_distinct) + Number(row.remainder)) errors.push(`sum ${p}: remainder ${row.remainder} is not report_distinct ${row.report_distinct} minus ledger_distinct ${row.ledger_distinct}`);
    if (!(Number(row.report_distinct) <= Number(row.report_expanded))) errors.push(`sum ${p}: report_distinct ${row.report_distinct} exceeds expanded results ${row.report_expanded}`);
    sumExpanded += Number(row.report_expanded);
    sumDistinct += Number(row.report_distinct);
    sumLedger += Number(row.ledger_distinct);
  }
  const five = sums.find((s) => s.project === '(five-projects)');
  if (five === undefined) errors.push('sum row for (five-projects) is missing');
  else {
    if (five.report_expanded !== String(sumExpanded)) errors.push(`sum (five-projects): report_expanded ${five.report_expanded} does not match ${sumExpanded}`);
    if (five.report_distinct !== String(sumDistinct)) errors.push(`sum (five-projects): report_distinct ${five.report_distinct} does not match ${sumDistinct}`);
    if (five.ledger_distinct !== String(sumLedger)) errors.push(`sum (five-projects): ledger_distinct ${five.ledger_distinct} does not match ${sumLedger}`);
    if (Number(five.report_distinct) !== Number(five.ledger_distinct) + Number(five.remainder)) errors.push(`sum (five-projects): remainder ${five.remainder} is not report_distinct ${five.report_distinct} minus ledger_distinct ${five.ledger_distinct}`);
  }
  return errors;
};

// The --check fallback when every raw cut input is absent (for example after scratch
// cleanup): verify the tracked baseline against the current ledgers and raw-row declarations.
export const checkWithoutRawLogs = (workspace: string): string[] => {
  const baselinePath = join(workspace, 'tests/ledger/baseline.tsv');
  if (!existsSync(baselinePath)) return ['tests/ledger/baseline.tsv is absent'];
  const ledgers = new Map<string, string>();
  const missing: string[] = [];
  for (const family of FAMILIES) {
    const path = join(workspace, 'tests/ledger', `${family}.tsv`);
    if (!existsSync(path)) {
      missing.push(`tests/ledger/${family}.tsv is absent`);
      continue;
    }
    ledgers.set(family, readFileSync(path, 'utf8'));
  }
  if (missing.length > 0) return missing;
  return baselineConsistencyErrors(readFileSync(baselinePath, 'utf8'), ledgers);
};

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

const main = (): void => {
  const args = process.argv.slice(2);
  if (args.some((a) => a !== '--write' && a !== '--check') || args.length > 1) {
    process.stderr.write('usage: bun tests/support/ledger-baseline.ts [--write|--check]\n');
    process.exit(2);
  }
  if (args.includes('--write')) {
    const generated = generateBaseline().text;
    writeFileSync(OUT, generated);
    process.stdout.write(`ledger baseline: wrote ${OUT}\n`);
    return;
  }
  if (args.includes('--check')) {
    let generated: string | null = null;
    try {
      generated = generateBaseline().text;
    } catch (error) {
      if (!(error instanceof NoRawLogsError)) throw error;
    }
    if (generated === null) {
      process.stderr.write('ledger baseline: the raw cut inputs are absent; byte-for-byte regeneration was skipped; checking tests/ledger/baseline.tsv against the current ledgers and raw-row declarations\n');
      const errors = checkWithoutRawLogs(ROOT);
      if (errors.length > 0) {
        for (const error of errors) process.stderr.write(`ledger baseline: ${error}\n`);
        process.exit(1);
      }
      process.stdout.write('ledger baseline: tracked file is consistent with the current ledgers and raw-row declarations\n');
      return;
    }
    if (!existsSync(OUT)) {
      process.stderr.write(`ledger baseline: ${OUT} is absent\n`);
      process.exit(1);
    }
    if (generated !== readFileSync(OUT, 'utf8')) {
      process.stderr.write('ledger baseline: the tracked baseline differs from the raw logs; regenerate with --write\n');
      process.exit(1);
    }
    process.stdout.write('ledger baseline: tracked file matches the raw logs byte for byte\n');
    return;
  }
  process.stdout.write(generateBaseline().text);
};

if (isMain()) main();
