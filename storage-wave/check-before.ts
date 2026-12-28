#!/usr/bin/env bun
// Validates storage-wave/results/before.json: the schema, the pinned cut and hashes, the daily verb
// rows and inert equality, the sets' ordered-subsequence counter parity, the raw file manifest and
// sha256 sums, and every recomputable sum from the raw rows.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)));
const DEFAULT_BEFORE = join(ROOT, 'storage-wave/results/before.json');
const TASK_ADDR = 'unit#storage-inside-the-process/task/count-what-starts-with-a-counter-that-can-see-it';
const CUT = '624f5d85';

const ROW_NAMES = [
  'version',
  'unit-list',
  'unit-load-page1',
  'unit-load-last',
  'unit-get-task',
  'unit-board',
  'unit-search',
  'unit-refs-to',
  'unit-note-add',
  'unit-diagnose',
  'store-get-detail',
  'store-list-containers',
  'store-search-inside',
  'config-get-search-timeout',
  'rhythm-list',
] as const;

const expectedArgv = (index: number, unit: string, pageCount: number): string[] | null => {
  switch (index) {
    case 0:
      return ['--version'];
    case 1:
      return ['unit', 'list'];
    case 2:
      return ['unit', 'load', unit, '1'];
    case 3:
      return ['unit', 'load', unit, String(pageCount)];
    case 4:
      return ['unit', 'get', TASK_ADDR];
    case 5:
      return ['unit', 'board', 'storage-inside-the-process'];
    case 6:
      return ['unit', 'search', 'record', '--limit=20'];
    case 7:
      return ['unit', 'refs-to', TASK_ADDR];
    case 8:
      return ['unit', 'note', 'add', 'storage-inside-the-process', '--what=census before probe'];
    case 9:
      return ['unit', 'diagnose'];
    case 10:
      return ['store', 'get', 'detail/unified-ecosystem--build-storage-called-inside-the-process--11'];
    case 11:
      return ['store', 'list', 'containers'];
    case 12:
      return ['store', 'search', 'inside', '--container=detail', '--limit=20'];
    case 13:
      return ['config', 'get', 'search.timeout'];
    case 14:
      return ['rhythm', 'list'];
    default:
      return null;
  }
};

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v);
const isStr = (v: unknown): v is string => typeof v === 'string';
const isNonEmptyStr = (v: unknown): v is string => isStr(v) && v.trim() !== '';
const isIntAtLeast = (v: unknown, min: number): v is number =>
  typeof v === 'number' && Number.isSafeInteger(v) && v >= min;
const isNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const isHex64 = (v: unknown): v is string => isStr(v) && /^[0-9a-f]{64}$/.test(v);
const isCommit = (v: unknown): v is string => isStr(v) && /^[0-9a-f]{7,40}$/.test(v);
const isStrArr = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => isStr(x));

const deepEqual = (a: unknown, b: unknown): boolean => {
  if (a === b) return true;
  if (typeof a !== typeof b) return false;
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) return false;
    return a.every((v, i) => deepEqual(v, b[i]));
  }
  if (isObj(a)) {
    if (!isObj(b)) return false;
    const ak = Object.keys(a).sort();
    const bk = Object.keys(b).sort();
    if (ak.length !== bk.length || ak.some((k, i) => k !== bk[i])) return false;
    return ak.every((k) => deepEqual(a[k], b[k]));
  }
  return false;
};

const round3 = (n: number): number => Math.round(n * 1000) / 1000;
const statsOf = (runs: readonly number[]): { median_ms: number; min_ms: number; max_ms: number } => {
  const sorted = [...runs].sort((a, b) => a - b);
  const n = sorted.length;
  const mid = n % 2 === 1 ? sorted[(n - 1) / 2]! : (sorted[n / 2 - 1]! + sorted[n / 2]!) / 2;
  return { median_ms: round3(mid), min_ms: round3(sorted[0]!), max_ms: round3(sorted[n - 1]!) };
};

const sha256 = (bytes: Buffer | string): string => createHash('sha256').update(bytes).digest('hex');

const relInsideRoot = (p: string): string | null => {
  const abs = resolve(ROOT, p);
  const rel = relative(ROOT, abs);
  if (rel === '' || rel.startsWith('..') || rel.startsWith('/') || rel.startsWith('\\')) return null;
  return abs;
};

interface TraceEntry {
  op: string;
  args: string[];
  writes?: number;
}

const validateTraceEntry = (v: unknown, where: string, errors: string[], exactKeys: boolean): TraceEntry | null => {
  if (!isObj(v)) {
    errors.push(`${where}: trace entry is not an object`);
    return null;
  }
  const allowed = exactKeys ? new Set(['op', 'args', 'writes']) : null;
  if (allowed !== null) {
    for (const k of Object.keys(v)) {
      if (!allowed.has(k)) errors.push(`${where}: UNKNOWN trace field '${k}'`);
    }
  }
  if (!isStr(v.op) || v.op === '') {
    errors.push(`${where}: trace op is not a non-empty string`);
    return null;
  }
  if (!isStrArr(v.args)) {
    errors.push(`${where}: trace args is not a string array`);
    return null;
  }
  const entry: TraceEntry = { op: v.op, args: [...v.args] };
  if ('writes' in v) {
    if (!isIntAtLeast(v.writes, 0)) {
      errors.push(`${where}: trace writes is not a non-negative integer`);
      return null;
    }
    entry.writes = v.writes;
  }
  return entry;
};

const parseTraceFile = (file: string, label: string, errors: string[], exactKeys: boolean): TraceEntry[] => {
  let text: string;
  try {
    text = readFileSync(file, 'utf8');
  } catch (err) {
    errors.push(`${label}: cannot read: ${(err as Error).message}`);
    return [];
  }
  const out: TraceEntry[] = [];
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const raw = lines[i]!;
    if (raw.trim() === '') continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(raw);
    } catch {
      errors.push(`${label}:${i + 1}: malformed JSONL`);
      continue;
    }
    const entry = validateTraceEntry(parsed, `${label}:${i + 1}`, errors, exactKeys);
    if (entry !== null) out.push(entry);
  }
  return out;
};

const standingLines = (entries: readonly TraceEntry[]): string[] =>
  entries.map((e) => (e.writes !== undefined ? `${e.op} ${e.writes}` : e.op));

export interface ValidationResult {
  errors: string[];
  summary: string;
}

export const validateBeforeObject = (before: unknown, options?: { skipManifestFiles?: boolean }): ValidationResult => {
  const errors: string[] = [];
  const fail = (msg: string): void => {
    errors.push(msg);
  };
  if (!isObj(before)) return { errors: ['before.json is not a JSON object'], summary: '' };
  const b = before;
  const allowedTop = new Set([
    'schema',
    'cut',
    'branch_head',
    'date',
    'binary',
    'machine',
    'workspace',
    'heaviest_unit',
    'daily_verbs',
    'daily_verb_storage_calls',
    'daily_verb_children',
    'timings',
    'sets',
    'load',
    'search_listing',
    'machine_case',
    'windows_thread_handles',
    'raw_files',
    'big_raw',
    'note',
  ]);
  for (const key of Object.keys(b)) {
    if (!allowedTop.has(key)) fail(`UNKNOWN top-level field '${key}'`);
  }
  if (b.schema !== 'storage-wave-before/1') fail(`schema must be 'storage-wave-before/1'`);
  if (!isStr(b.cut) || !/^[0-9a-f]{7,40}$/.test(b.cut) || !b.cut.startsWith(CUT)) fail(`cut must name ${CUT}`);
  if (!isCommit(b.branch_head)) fail('branch_head must be a 7 to 40 hex commit');
  if (!isNonEmptyStr(b.date)) fail('date must be a non-empty string');
  if (b.note !== undefined && !isStr(b.note)) fail('note must be a string');

  const binary = b.binary;
  if (!isObj(binary)) fail('binary must be an object');
  else {
    const allowed = new Set(['branch_sha256', 'program_of_before_sha256', 'branch_commit']);
    for (const k of Object.keys(binary)) if (!allowed.has(k)) fail(`UNKNOWN binary field '${k}'`);
    if (!isHex64(binary.branch_sha256)) fail('binary.branch_sha256 must be a 64 hex sha256');
    if (!isHex64(binary.program_of_before_sha256)) fail('binary.program_of_before_sha256 must be a 64 hex sha256');
    if (!isCommit(binary.branch_commit)) fail('binary.branch_commit must be a 7 to 40 hex commit');
    else if (isCommit(b.branch_head) && binary.branch_commit !== b.branch_head) fail('binary.branch_commit must equal branch_head');
  }

  const machine = b.machine;
  if (!isObj(machine)) fail('machine must be an object');
  else {
    if (!isNonEmptyStr(machine.uname)) fail('machine.uname must be a non-empty string');
    if (!isNonEmptyStr(machine.cpu)) fail('machine.cpu must be a non-empty string');
    if (!Array.isArray(machine.load_average_before) || machine.load_average_before.length === 0 || !machine.load_average_before.every((x) => isNum(x) && x >= 0)) {
      fail('machine.load_average_before must be a non-empty array of non-negative numbers');
    }
    if (!isHex64(machine.binary_sha256)) fail('machine.binary_sha256 must be a 64 hex sha256');
    else if (isObj(binary) && isHex64(binary.branch_sha256) && machine.binary_sha256 !== binary.branch_sha256) {
      fail('machine.binary_sha256 must equal binary.branch_sha256');
    }
    if (!isNonEmptyStr(machine.version)) fail('machine.version must be a non-empty string');
    if (!isNonEmptyStr(machine.date)) fail('machine.date must be a non-empty string');
    else if (isNonEmptyStr(b.date) && machine.date !== b.date) fail('machine.date must equal date');
  }

  let namespaceKeys: number | null = null;
  const workspace = b.workspace;
  if (!isObj(workspace)) fail('workspace must be an object');
  else {
    if (!isNonEmptyStr(workspace.source)) fail('workspace.source must be a non-empty string');
    if (!isIntAtLeast(workspace.bytes, 0)) fail('workspace.bytes must be a non-negative integer');
    if (!isIntAtLeast(workspace.active_units, 1)) fail('workspace.active_units must be a positive integer');
    if (!isIntAtLeast(workspace.closed_units, 0)) fail('workspace.closed_units must be a non-negative integer');
    if (workspace.record_format !== 2) fail('workspace.record_format must be 2');
    if (!isObj(workspace.extensions) || !Object.values(workspace.extensions).every((v) => isNonEmptyStr(v))) {
      fail('workspace.extensions must be an object of installed versions');
    }
    if (!isIntAtLeast(workspace.unit_namespace_key_count, 0)) fail('workspace.unit_namespace_key_count must be a non-negative integer');
    else namespaceKeys = workspace.unit_namespace_key_count;
  }

  let heaviestUnit = '';
  let pageCount = 0;
  const heaviest = b.heaviest_unit;
  if (!isObj(heaviest)) fail('heaviest_unit must be an object');
  else {
    if (!isNonEmptyStr(heaviest.unit)) fail('heaviest_unit.unit must be a non-empty string');
    else heaviestUnit = heaviest.unit;
    if (!isIntAtLeast(heaviest.page_count, 1)) fail('heaviest_unit.page_count must be a positive integer');
    else pageCount = heaviest.page_count;
    if (!isObj(heaviest.candidates) || Object.keys(heaviest.candidates).length === 0) {
      fail('heaviest_unit.candidates must be a non-empty object of unit page counts');
    } else {
      const cands = heaviest.candidates;
      for (const [name, n] of Object.entries(cands)) {
        if (!isNonEmptyStr(name)) fail('heaviest_unit.candidates has an empty unit name');
        if (!isIntAtLeast(n, 1)) fail(`heaviest_unit.candidates.${name} must be a positive integer`);
      }
      const names = Object.keys(cands).sort();
      if (names.length > 0 && names.every((n) => isIntAtLeast(cands[n], 1))) {
        let bestName = names[0]!;
        let bestCount = cands[bestName] as number;
        for (const name of names.slice(1)) {
          const count = cands[name] as number;
          if (count > bestCount) {
            bestName = name;
            bestCount = count;
          }
        }
        if (heaviest.unit !== bestName || heaviest.page_count !== bestCount) {
          fail(`heaviest_unit selection must be ${bestName} with ${bestCount} pages (largest N, ties by bytewise name)`);
        }
      }
    }
  }

  for (const key of ['raw_files'] as const) {
    if (!Array.isArray(b[key])) fail('raw_files must be an array of {path, sha256}');
  }
  const rawPaths = new Map<string, { rel: string; abs: string; sha: string }>();
  if (Array.isArray(b.raw_files)) {
    const seen = new Set<string>();
    for (let i = 0; i < b.raw_files.length; i += 1) {
      const entry = b.raw_files[i];
      if (!isObj(entry)) {
        fail(`raw_files[${i}] is not an object`);
        continue;
      }
      for (const k of Object.keys(entry)) if (k !== 'path' && k !== 'sha256') fail(`UNKNOWN raw_files[${i}] field '${k}'`);
      if (!isNonEmptyStr(entry.path)) {
        fail(`raw_files[${i}].path must be a non-empty string`);
        continue;
      }
      if (!isHex64(entry.sha256)) {
        fail(`raw_files[${i}].sha256 must be a 64 hex sha256`);
        continue;
      }
      const abs = relInsideRoot(entry.path);
      if (abs === null) {
        fail(`raw_files[${i}].path must stay inside the workspace: ${entry.path}`);
        continue;
      }
      if (seen.has(abs)) {
        fail(`raw_files duplicate path ${entry.path}`);
        continue;
      }
      seen.add(abs);
      const relFromRoot = relative(ROOT, abs).split('\\').join('/');
      rawPaths.set(relFromRoot, { rel: relFromRoot, abs, sha: entry.sha256 });
      if (options?.skipManifestFiles !== true) {
        if (!existsSync(abs)) {
          fail(`raw file missing: ${entry.path}`);
          continue;
        }
        let bytes: Buffer;
        try {
          bytes = readFileSync(abs);
        } catch (err) {
          fail(`raw file unreadable: ${entry.path}: ${(err as Error).message}`);
          continue;
        }
        const actual = sha256(bytes);
        if (actual !== entry.sha256) fail(`raw file sha256 mismatch for ${entry.path}: declared ${entry.sha256}, actual ${actual}`);
      }
    }
  }
  if (b.big_raw !== undefined) {
    if (!Array.isArray(b.big_raw)) fail('big_raw must be an array of {path, sha256}');
    else {
      const seenBig = new Set<string>();
      for (let i = 0; i < b.big_raw.length; i += 1) {
        const entry = b.big_raw[i];
        if (!isObj(entry)) {
          fail(`big_raw[${i}] is not an object`);
          continue;
        }
        for (const k of Object.keys(entry)) if (k !== 'path' && k !== 'sha256') fail(`UNKNOWN big_raw[${i}] field '${k}'`);
        if (!isNonEmptyStr(entry.path)) {
          fail(`big_raw[${i}].path must be a non-empty string`);
          continue;
        }
        if (!isHex64(entry.sha256)) {
          fail(`big_raw[${i}].sha256 must be a 64 hex sha256`);
          continue;
        }
        const abs = relInsideRoot(entry.path);
        if (abs === null) {
          fail(`big_raw[${i}].path must stay inside the workspace: ${entry.path}`);
          continue;
        }
        const relTmp = relative(join(ROOT, '.contexture/tmp'), abs);
        if (relTmp === '' || relTmp.startsWith('..') || relTmp.startsWith('/')) {
          fail(`big_raw[${i}].path must be under .contexture/tmp: ${entry.path}`);
          continue;
        }
        if (seenBig.has(abs)) {
          fail(`big_raw duplicate path ${entry.path}`);
          continue;
        }
        seenBig.add(abs);
        if (!existsSync(abs)) {
          fail(`big raw file missing: ${entry.path}`);
          continue;
        }
        let bytes: Buffer;
        try {
          bytes = readFileSync(abs);
        } catch (err) {
          fail(`big raw file unreadable: ${entry.path}: ${(err as Error).message}`);
          continue;
        }
        const actual = sha256(bytes);
        if (actual !== entry.sha256) fail(`big raw file sha256 mismatch for ${entry.path}: declared ${entry.sha256}, actual ${actual}`);
      }
    }
  }
  const findRaw = (suffix: string): { rel: string; abs: string; sha: string } | null => {
    for (const [rel, value] of rawPaths) {
      if (rel === suffix || rel.endsWith(`/${suffix}`)) return value;
    }
    return null;
  };
  const roleFiles: Record<string, { rel: string; abs: string } | null> = {
    loadPage1: findRaw('raw/load-page1.trace.jsonl'),
    loadLast: findRaw('raw/load-last.trace.jsonl'),
    searchTap: findRaw('raw/search-listing.tap.jsonl'),
    searchTrace: findRaw('raw/search-listing.trace.jsonl'),
    machineCase: findRaw('raw/machine-case.json'),
    trial: findRaw('raw/trial.json'),
    setsFast: findRaw('sets-fast.json'),
    setsHeavy: findRaw('sets-heavy.json'),
  };
  const rolePaths: Record<string, string> = {
    loadPage1: 'raw/load-page1.trace.jsonl',
    loadLast: 'raw/load-last.trace.jsonl',
    searchTap: 'raw/search-listing.tap.jsonl',
    searchTrace: 'raw/search-listing.trace.jsonl',
    machineCase: 'raw/machine-case.json',
    trial: 'raw/trial.json',
    setsFast: 'sets-fast.json',
    setsHeavy: 'sets-heavy.json',
  };
  for (const [role, found] of Object.entries(roleFiles)) {
    if (found === null) fail(`raw_files missing required raw file role ${role} (${rolePaths[role]})`);
  }

  const loadRaw = (role: string): unknown => {
    const found = roleFiles[role];
    if (!found) return null;
    if (!existsSync(found.abs)) return null;
    try {
      return JSON.parse(readFileSync(found.abs, 'utf8'));
    } catch {
      fail(`raw file ${found.rel} is not valid JSON`);
      return null;
    }
  };

  if (roleFiles.trial !== null && existsSync(roleFiles.trial.abs)) {
    const trial = loadRaw('trial');
    if (!isObj(trial)) fail('trial.json must be an object');
    else {
      if (!isNonEmptyStr(trial.command)) fail('trial.json command must be a non-empty string');
      const validateLeg = (leg: unknown, key: string): void => {
        if (!isObj(leg)) {
          fail(`trial.json ${key} must be an object`);
          return;
        }
        if (leg.exit_code !== 0) fail(`trial.json ${key}.exit_code must be 0`);
        if (leg.returned !== false) fail(`trial.json ${key}.returned must be false`);
        if (!isStr(leg.stdout) || !isStr(leg.stderr)) fail(`trial.json ${key}.stdout and stderr must be strings`);
        if (!isObj(leg.markers)) fail(`trial.json ${key}.markers must be an object`);
        else {
          const markers = leg.markers;
          if (!isNonEmptyStr(markers.before)) fail(`trial.json ${key}.markers.before must be a non-empty string`);
          if (!isNonEmptyStr(markers.after)) fail(`trial.json ${key}.markers.after must be a non-empty string`);
          if (markers.before_present !== true) fail(`trial.json ${key}.markers.before_present must be true`);
          if (markers.after_present !== false) fail(`trial.json ${key}.markers.after_present must be false`);
        }
        if (!isObj(leg.control)) fail(`trial.json ${key}.control must be an object`);
        else {
          const control = leg.control;
          if (control.exit_code !== 0) fail(`trial.json ${key}.control.exit_code must be 0`);
          if (!isStr(control.stdout) || !isStr(control.stderr)) fail(`trial.json ${key}.control.stdout and stderr must be strings`);
          if (!isIntAtLeast(control.stdout_bytes, 0)) fail(`trial.json ${key}.control.stdout_bytes must be a non-negative integer`);
          if (control.matches_child_answer !== true) fail(`trial.json ${key}.control.matches_child_answer must be true`);
        }
      };
      validateLeg(trial.get, 'get');
      validateLeg(trial.batch, 'batch');
      if (!Array.isArray(trial.ties)) fail('trial.json ties must be an array');
      else {
        if (trial.ties.length === 0) fail('trial.json ties must be a non-empty array');
        for (let i = 0; i < trial.ties.length; i += 1) {
          const tie = trial.ties[i];
          if (!isObj(tie)) {
            fail(`trial.json ties[${i}] must be an object`);
            continue;
          }
          if (!isNonEmptyStr(tie.id)) fail(`trial.json ties[${i}].id must be a non-empty string`);
          if (!isNonEmptyStr(tie.file)) fail(`trial.json ties[${i}].file must be a non-empty string`);
          if (!isNonEmptyStr(tie.symbol)) fail(`trial.json ties[${i}].symbol must be a non-empty string`);
          if (!isStrArr(tie.cases) || tie.cases.length === 0 || !tie.cases.every((c) => isNonEmptyStr(c))) {
            fail(`trial.json ties[${i}].cases must be a non-empty array of strings`);
          }
          if (typeof tie.observed !== 'boolean') fail(`trial.json ties[${i}].observed must be a boolean`);
        }
      }
      if (!Array.isArray(trial.hidden_ties)) fail('trial.json hidden_ties must be an array');
      else {
        for (let i = 0; i < trial.hidden_ties.length; i += 1) {
          const tie = trial.hidden_ties[i];
          if (!isObj(tie)) {
            fail(`trial.json hidden_ties[${i}] must be an object`);
            continue;
          }
          if (!isNonEmptyStr(tie.id)) fail(`trial.json hidden_ties[${i}].id must be a non-empty string`);
          if (!isNonEmptyStr(tie.file)) fail(`trial.json hidden_ties[${i}].file must be a non-empty string`);
          if (!isNonEmptyStr(tie.symbol)) fail(`trial.json hidden_ties[${i}].symbol must be a non-empty string`);
          if (!isStrArr(tie.cases) || !tie.cases.every((c) => isNonEmptyStr(c))) {
            fail(`trial.json hidden_ties[${i}].cases must be an array of strings`);
          }
          if (typeof tie.observed !== 'boolean') fail(`trial.json hidden_ties[${i}].observed must be a boolean`);
          if ('provisional_answer' in tie && !isNonEmptyStr(tie.provisional_answer)) {
            fail(`trial.json hidden_ties[${i}].provisional_answer must be a non-empty string`);
          }
        }
      }
      if (!isStrArr(trial.withdrawn) || !trial.withdrawn.every((w) => isNonEmptyStr(w))) {
        fail('trial.json withdrawn must be an array of strings');
      }
      if (!isStrArr(trial.added) || !trial.added.every((a) => isNonEmptyStr(a))) {
        fail('trial.json added must be an array of strings');
      }
    }
  }

  const validateTraceArray = (value: unknown, where: string, exactKeys: boolean): TraceEntry[] => {
    if (!Array.isArray(value)) {
      fail(`${where} must be an array`);
      return [];
    }
    const out: TraceEntry[] = [];
    for (let i = 0; i < value.length; i += 1) {
      const entry = validateTraceEntry(value[i], `${where}[${i}]`, errors, exactKeys);
      if (entry !== null) out.push(entry);
    }
    return out;
  };

  const validateRuns = (obj: Record<string, unknown>, where: string): { runs: number[]; stats: { median_ms: number; min_ms: number; max_ms: number } } | null => {
    if (!Array.isArray(obj.runs_ms) || obj.runs_ms.length !== 5 || !obj.runs_ms.every((x) => isNum(x) && x >= 0)) {
      fail(`${where}.runs_ms must be an array of 5 non-negative numbers`);
      return null;
    }
    const runs = obj.runs_ms as number[];
    const stats = statsOf(runs);
    if (!isNum(obj.median_ms) || obj.median_ms !== stats.median_ms) fail(`${where}.median_ms must be ${stats.median_ms}`);
    if (!isNum(obj.min_ms) || obj.min_ms !== stats.min_ms) fail(`${where}.min_ms must be ${stats.min_ms}`);
    if (!isNum(obj.max_ms) || obj.max_ms !== stats.max_ms) fail(`${where}.max_ms must be ${stats.max_ms}`);
    return { runs, stats };
  };

  const validateOutput = (value: unknown, where: string): { stdout_bytes: number; stdout_sha256: string; stdout_lines: number } | null => {
    if (!isObj(value)) {
      fail(`${where} must be an object`);
      return null;
    }
    const allowed = new Set(['stdout_bytes', 'stdout_sha256', 'stdout_lines', 'stderr_bytes', 'stderr_sha256']);
    if (allowed !== null) {
      for (const k of Object.keys(value)) if (!allowed.has(k)) fail(`${where}: UNKNOWN field '${k}'`);
    }
    if (!isIntAtLeast(value.stdout_bytes, 0)) fail(`${where}.stdout_bytes must be a non-negative integer`);
    if (!isHex64(value.stdout_sha256)) fail(`${where}.stdout_sha256 must be a 64 hex sha256`);
    if (!isIntAtLeast(value.stdout_lines, 0)) fail(`${where}.stdout_lines must be a non-negative integer`);
    if (!isIntAtLeast(value.stderr_bytes, 0)) fail(`${where}.stderr_bytes must be a non-negative integer`);
    if (!isHex64(value.stderr_sha256)) fail(`${where}.stderr_sha256 must be a 64 hex sha256`);
    if (
      isIntAtLeast(value.stdout_bytes, 0) &&
      isHex64(value.stdout_sha256) &&
      isIntAtLeast(value.stdout_lines, 0)
    ) {
      return { stdout_bytes: value.stdout_bytes, stdout_sha256: value.stdout_sha256, stdout_lines: value.stdout_lines };
    }
    return null;
  };

  // load block and raw traces
  const load = b.load;
  let page1Raw: TraceEntry[] = [];
  let lastRaw: TraceEntry[] = [];
  if (!isObj(load)) fail('load must be an object');
  else {
    if (load.unit !== heaviestUnit) fail('load.unit must equal heaviest_unit.unit');
    if (load.page_count !== pageCount) fail('load.page_count must equal heaviest_unit.page_count');
    const checkPage = (page: unknown, name: string, rawRole: string, expectedPage: number | null): TraceEntry[] => {
      if (!isObj(page)) {
        fail(`load.${name} must be an object`);
        return [];
      }
      if (!isIntAtLeast(page.storage_count, 0)) fail(`load.${name}.storage_count must be a non-negative integer`);
      if (!isIntAtLeast(page.children, 0)) fail(`load.${name}.children must be a non-negative integer`);
      if (!isNonEmptyStr(page.trace_file)) fail(`load.${name}.trace_file must be a non-empty string`);
      else {
        const abs = relInsideRoot(page.trace_file);
        if (abs === null) fail(`load.${name}.trace_file must stay inside the workspace`);
        else {
          const role = roleFiles[rawRole];
          if (role && resolve(role.abs) !== abs) fail(`load.${name}.trace_file must be the raw file ${role.rel}`);
        }
      }
      if (expectedPage !== null && page.page_number !== expectedPage) fail(`load.${name}.page_number must be ${expectedPage}`);
      else if (expectedPage === null && page.page_number !== undefined) {
        if (!isIntAtLeast(page.page_number, 1)) fail(`load.${name}.page_number must be a positive integer`);
      }
      const calls = validateTraceArray(page.calls, `load.${name}.calls`, false);
      const rawFile = roleFiles[rawRole];
      let rawEntries: TraceEntry[] = [];
      if (rawFile && existsSync(rawFile.abs)) rawEntries = parseTraceFile(rawFile.abs, rawFile.rel, errors, true);
      if (calls.length !== rawEntries.length) fail(`load.${name}.calls length must equal raw trace lines (${rawEntries.length})`);
      const n = Math.min(calls.length, rawEntries.length);
      for (let i = 0; i < n; i += 1) {
        const c = calls[i]!;
        const r = rawEntries[i]!;
        if (c.op !== r.op || !deepEqual(c.args, r.args) || c.writes !== r.writes) {
          fail(`load.${name}.calls[${i}] must match raw trace entry (${r.op} ${JSON.stringify(r.args)})`);
        }
      }
      if (page.storage_count !== rawEntries.length) fail(`load.${name}.storage_count must be ${rawEntries.length} from the raw trace`);
      return rawEntries;
    };
    page1Raw = checkPage(load.page1, 'page1', 'loadPage1', null);
    lastRaw = checkPage(load.last, 'last', 'loadLast', pageCount);
    if (!isObj(load.totals)) fail('load.totals must be an object');
    else {
      const t = load.totals;
      const page1 = isObj(load.page1) ? load.page1 : null;
      const last = isObj(load.last) ? load.last : null;
      const sumStorage = (isIntAtLeast(page1?.storage_count, 0) ? (page1!.storage_count as number) : 0) + (isIntAtLeast(last?.storage_count, 0) ? (last!.storage_count as number) : 0);
      const sumChildren = (isIntAtLeast(page1?.children, 0) ? (page1!.children as number) : 0) + (isIntAtLeast(last?.children, 0) ? (last!.children as number) : 0);
      const sumCalls = page1Raw.length + lastRaw.length;
      if (t.storage_count !== sumStorage) fail(`load.totals.storage_count must be ${sumStorage} (page1 + last)`);
      if (t.children !== sumChildren) fail(`load.totals.children must be ${sumChildren} (page1 + last)`);
      if (t.calls !== sumCalls) fail(`load.totals.calls must be ${sumCalls} (page1 + last)`);
    }
  }

  // daily verbs
  const daily = b.daily_verbs;
  const rowMap = new Map<string, Record<string, unknown>>();
  let sumStorage = 0;
  let sumChildren = 0;
  if (!Array.isArray(daily)) fail('daily_verbs must be an array of 15 rows');
  else {
    if (daily.length !== ROW_NAMES.length) fail(`daily_verbs must have ${ROW_NAMES.length} pinned rows`);
    const seenNames = new Set<string>();
    for (let i = 0; i < daily.length; i += 1) {
      const row = daily[i];
      const expectedName = ROW_NAMES[i];
      if (!isObj(row)) {
        fail(`daily_verbs[${i}] must be an object`);
        continue;
      }
      const allowed = new Set([
        'name',
        'argv',
        'cwd',
        'fresh_copy',
        'rc',
        'runs_ms',
        'median_ms',
        'min_ms',
        'max_ms',
        'storage',
        'storage_count',
        'children',
        'trace',
        'output',
        'counter_inert',
      ]);
      for (const k of Object.keys(row)) if (!allowed.has(k)) fail(`daily_verbs[${i}]: UNKNOWN field '${k}'`);
      if (row.name !== expectedName) fail(`daily_verbs[${i}].name must be '${expectedName}'`);
      if (isStr(row.name)) {
        if (seenNames.has(row.name)) fail(`daily_verbs duplicate name '${row.name}'`);
        seenNames.add(row.name);
        rowMap.set(row.name, row);
      }
      const wantArgv = expectedName ? expectedArgv(i, heaviestUnit, pageCount) : null;
      if (!isStrArr(row.argv)) fail(`daily_verbs[${i}].argv must be an array of strings`);
      else if (wantArgv !== null && !deepEqual(row.argv, wantArgv)) {
        fail(`daily_verbs[${i}].argv must be ${JSON.stringify(wantArgv)}`);
      }
      if (!isNonEmptyStr(row.cwd)) fail(`daily_verbs[${i}].cwd must be a non-empty string`);
      else if (i > 0 && isStr(daily[0]?.cwd) && row.cwd !== daily[0].cwd) fail(`daily_verbs[${i}].cwd must equal the copy root in row 0`);
      if (typeof row.fresh_copy !== 'boolean') fail(`daily_verbs[${i}].fresh_copy must be a boolean`);
      if (!isIntAtLeast(row.rc, 0)) fail(`daily_verbs[${i}].rc must be a non-negative integer`);
      validateRuns(row, `daily_verbs[${i}]`);
      if (!isStrArr(row.storage)) fail(`daily_verbs[${i}].storage must be an array of strings`);
      else if (row.storage_count !== row.storage.length) fail(`daily_verbs[${i}].storage_count must equal storage.length`);
      if (!isIntAtLeast(row.children, 0)) fail(`daily_verbs[${i}].children must be a non-negative integer`);
      else sumChildren += row.children;
      if (isIntAtLeast(row.storage_count, 0)) sumStorage += row.storage_count;
      validateTraceArray(row.trace, `daily_verbs[${i}].trace`, true);
      validateOutput(row.output, `daily_verbs[${i}].output`);
      if (row.counter_inert !== true) fail(`daily_verbs[${i}].counter_inert must be true`);
      const isNoteAdd = i === 8;
      if (isNoteAdd && row.fresh_copy !== true) fail(`daily_verbs[${i}] (write row) fresh_copy must be true`);
      if (!isNoteAdd && row.fresh_copy === true) fail(`daily_verbs[${i}] fresh_copy must be false`);
    }
    const versionRow = daily[0];
    if (isObj(versionRow)) {
      if (!deepEqual(versionRow.argv, ['--version'])) fail('daily_verbs[0] must be the ctx --version control');
      if (!isStrArr(versionRow.storage) || versionRow.storage.length !== 0) fail('daily_verbs[0] control storage must be []');
      if (versionRow.storage_count !== 0) fail('daily_verbs[0] control storage_count must be 0');
      if (versionRow.children !== 0) fail('daily_verbs[0] control children must be 0');
      if (versionRow.rc !== 0) fail('daily_verbs[0] control rc must be 0');
    }
    if (isObj(load)) {
      for (const [rowName, pageKey, raw] of [
        ['unit-load-page1', 'page1', page1Raw],
        ['unit-load-last', 'last', lastRaw],
      ] as const) {
        const row = rowMap.get(rowName);
        const page = load[pageKey];
        if (row && isObj(page)) {
          if (!deepEqual(row.storage, standingLines(raw))) fail(`daily_verbs row ${rowName}.storage must equal the raw trace standing lines`);
          if (row.storage_count !== raw.length) fail(`daily_verbs row ${rowName}.storage_count must equal raw trace lines (${raw.length})`);
          if (row.children !== page.children) fail(`daily_verbs row ${rowName}.children must equal load.${pageKey}.children`);
          const rowTrace = validateTraceArray(row.trace, `daily_verbs row ${rowName}.trace`, true);
          if (!deepEqual(rowTrace, raw)) fail(`daily_verbs row ${rowName}.trace must equal the raw trace entries`);
        }
      }
    }
  }
  if (b.daily_verb_storage_calls !== sumStorage) fail(`daily_verb_storage_calls must be ${sumStorage} (sum of row storage_count)`);
  if (!isIntAtLeast(b.daily_verb_storage_calls, 1)) fail('daily_verb_storage_calls total must be positive');
  if (b.daily_verb_children !== sumChildren) fail(`daily_verb_children must be ${sumChildren} (sum of row children)`);
  if (!isIntAtLeast(b.daily_verb_children, 1)) fail('daily_verb_children total must be positive');

  const timings = b.timings;
  if (!Array.isArray(timings)) fail('timings must be an array of 15 rows');
  else {
    if (timings.length !== ROW_NAMES.length) fail(`timings must have ${ROW_NAMES.length} rows`);
    for (let i = 0; i < timings.length; i += 1) {
      const t = timings[i];
      if (!isObj(t)) {
        fail(`timings[${i}] must be an object`);
        continue;
      }
      const allowed = new Set(['name', 'runs_ms', 'median_ms', 'min_ms', 'max_ms']);
      for (const k of Object.keys(t)) if (!allowed.has(k)) fail(`timings[${i}]: UNKNOWN field '${k}'`);
      if (t.name !== ROW_NAMES[i]) fail(`timings[${i}].name must be '${ROW_NAMES[i]}'`);
      validateRuns(t, `timings[${i}]`);
    }
  }

  // sets
  const validateSet = (value: unknown, label: string, expectedSet: string, rawRole: string): void => {
    if (!isObj(value)) {
      fail(`sets.${label} must be an object`);
      return;
    }
    const allowed = new Set([
      'set',
      'wall_s',
      'ceiling_summary_line',
      'counter_summary_line',
      'product_calls',
      'storage_calls',
      'child_starts',
      'total_program_starts',
      'calls_with_shim',
      'storage_entries_equal',
      'mismatch_calls',
      'killed_shim_only_calls',
      'killed_shim_only_lines',
      'per_project',
    ]);
    for (const k of Object.keys(value)) if (!allowed.has(k)) fail(`sets.${label}: UNKNOWN field '${k}'`);
    if (value.set !== expectedSet) fail(`sets.${label}.set must be '${expectedSet}'`);
    if (!(value.wall_s === null || (isNum(value.wall_s) && value.wall_s >= 0))) fail(`sets.${label}.wall_s must be a non-negative number or null`);
    if (!(value.ceiling_summary_line === null || isStr(value.ceiling_summary_line))) fail(`sets.${label}.ceiling_summary_line must be a string or null`);
    if (!(value.counter_summary_line === null || isStr(value.counter_summary_line))) fail(`sets.${label}.counter_summary_line must be a string or null`);
    const needInt = (k: string, min: number): void => {
      if (!isIntAtLeast(value[k], min)) fail(`sets.${label}.${k} must be an integer at least ${min}`);
    };
    for (const k of [
      'product_calls',
      'storage_calls',
      'child_starts',
      'total_program_starts',
      'calls_with_shim',
      'storage_entries_equal',
      'mismatch_calls',
      'killed_shim_only_calls',
      'killed_shim_only_lines',
    ]) {
      needInt(k, 0);
    }
    const product = isIntAtLeast(value.product_calls, 0) ? value.product_calls : 0;
    const storage = isIntAtLeast(value.storage_calls, 0) ? value.storage_calls : 0;
    const children = isIntAtLeast(value.child_starts, 0) ? value.child_starts : 0;
    const total = isIntAtLeast(value.total_program_starts, 0) ? value.total_program_starts : 0;
    if (total !== product + children) fail(`sets.${label}.total_program_starts must equal product_calls + child_starts (${product + children})`);
    if (product < 1) fail(`sets.${label}.product_calls total must be positive`);
    if (storage < 1) fail(`sets.${label}.storage_calls total must be positive`);
    if (value.mismatch_calls !== 0) fail(`sets.${label}.mismatch_calls must be 0 (got ${String(value.mismatch_calls)})`);
    if (!isIntAtLeast(value.calls_with_shim, 1)) fail(`sets.${label}.calls_with_shim must be positive`);
    if (!isIntAtLeast(value.storage_entries_equal, 1)) fail(`sets.${label}.storage_entries_equal must be positive`);
    if (isIntAtLeast(value.storage_entries_equal, 0) && isIntAtLeast(value.storage_calls, 0) && value.storage_entries_equal > value.storage_calls) {
      fail(`sets.${label}.storage_entries_equal cannot exceed storage_calls`);
    }
    const killedCalls = isIntAtLeast(value.killed_shim_only_calls, 0) ? value.killed_shim_only_calls : null;
    const killedLines = isIntAtLeast(value.killed_shim_only_lines, 0) ? value.killed_shim_only_lines : null;
    if (killedCalls !== null && isIntAtLeast(value.calls_with_shim, 0) && killedCalls > value.calls_with_shim) {
      fail(`sets.${label}.killed_shim_only_calls cannot exceed calls_with_shim (${value.calls_with_shim})`);
    }
    if (killedCalls !== null && killedLines !== null) {
      if (killedLines < killedCalls) {
        fail(`sets.${label}.killed_shim_only_lines must be at least killed_shim_only_calls (${killedCalls})`);
      }
      if ((killedCalls === 0) !== (killedLines === 0)) {
        fail(`sets.${label}.killed_shim_only_lines must be zero exactly when killed_shim_only_calls is zero`);
      }
    }
    if (!isObj(value.per_project) || Object.keys(value.per_project).length === 0) {
      fail(`sets.${label}.per_project must be a non-empty object`);
      return;
    }
    let sumP = 0;
    let sumS = 0;
    let sumC = 0;
    for (const [project, counts] of Object.entries(value.per_project)) {
      if (!isStr(project) || project === '') fail(`sets.${label}.per_project has an empty project name`);
      if (!isObj(counts)) {
        fail(`sets.${label}.per_project.${project} must be an object`);
        continue;
      }
      const allowedP = new Set(['product_calls', 'storage_calls', 'child_starts', 'files']);
      for (const k of Object.keys(counts)) if (!allowedP.has(k)) fail(`sets.${label}.per_project.${project}: UNKNOWN field '${k}'`);
      if (!isIntAtLeast(counts.product_calls, 1)) fail(`sets.${label}.per_project.${project}.product_calls must be positive`);
      if (!isIntAtLeast(counts.storage_calls, 0)) fail(`sets.${label}.per_project.${project}.storage_calls must be a non-negative integer`);
      if (!isIntAtLeast(counts.child_starts, 0)) fail(`sets.${label}.per_project.${project}.child_starts must be a non-negative integer`);
      if (!isIntAtLeast(counts.files, 1)) fail(`sets.${label}.per_project.${project}.files must be positive`);
      if (isIntAtLeast(counts.product_calls, 0)) sumP += counts.product_calls;
      if (isIntAtLeast(counts.storage_calls, 0)) sumS += counts.storage_calls;
      if (isIntAtLeast(counts.child_starts, 0)) sumC += counts.child_starts;
    }
    if (sumP !== product) fail(`sets.${label}.product_calls must equal per_project sum (${sumP})`);
    if (sumS !== storage) fail(`sets.${label}.storage_calls must equal per_project sum (${sumS})`);
    if (sumC !== children) fail(`sets.${label}.child_starts must equal per_project sum (${sumC})`);
    const rawSet = loadRaw(rawRole);
    if (rawSet !== null && !deepEqual(rawSet, value)) fail(`sets.${label} must equal the raw ${rawRole} file`);
  };
  if (!isObj(b.sets)) fail('sets must be an object {fast, heavy}');
  else {
    if (Object.keys(b.sets).some((k) => k !== 'fast' && k !== 'heavy')) fail('sets may hold only fast and heavy');
    validateSet(b.sets.fast, 'fast', 'everyday', 'setsFast');
    validateSet(b.sets.heavy, 'heavy', 'release', 'setsHeavy');
  }

  // search listing
  const search = b.search_listing;
  if (!isObj(search)) fail('search_listing must be an object');
  else {
    const allowed = new Set(['command', 'calls', 'listing', 'runs_ms', 'median_ms', 'min_ms', 'max_ms', 'output', 'wrapper_tap_file']);
    for (const k of Object.keys(search)) if (!allowed.has(k)) fail(`search_listing: UNKNOWN field '${k}'`);
    if (!isNonEmptyStr(search.command)) fail('search_listing.command must be a non-empty string');
    const calls = validateTraceArray(search.calls, 'search_listing.calls', true);
    const searchTraceFile = roleFiles.searchTrace;
    if (searchTraceFile && existsSync(searchTraceFile.abs)) {
      const rawTrace = parseTraceFile(searchTraceFile.abs, searchTraceFile.rel, errors, true);
      if (!deepEqual(calls, rawTrace)) fail('search_listing.calls must equal the raw search-listing.trace.jsonl entries');
    }
    const listingCalls = calls.filter((c) => c.op === 'store.list' && deepEqual(c.args, ['unit', '']));
    if (listingCalls.length !== 1) fail(`search_listing.calls must show exactly one store.list ['unit',''] call (got ${listingCalls.length})`);
    if (!isObj(search.listing)) fail('search_listing.listing must be an object');
    else {
      const allowedL = new Set(['op', 'args', 'keys', 'stdout_bytes']);
      for (const k of Object.keys(search.listing)) if (!allowedL.has(k)) fail(`search_listing.listing: UNKNOWN field '${k}'`);
      if (search.listing.op !== 'store.list') fail("search_listing.listing.op must be 'store.list'");
      if (!deepEqual(search.listing.args, ['unit', ''])) fail("search_listing.listing.args must be ['unit','']");
      if (!isIntAtLeast(search.listing.keys, 0)) fail('search_listing.listing.keys must be a non-negative integer');
      if (!isIntAtLeast(search.listing.stdout_bytes, 0)) fail('search_listing.listing.stdout_bytes must be a non-negative integer');
      if (namespaceKeys !== null && isIntAtLeast(search.listing.keys, 0) && search.listing.keys !== namespaceKeys) {
        fail(`search_listing.listing.keys must equal workspace.unit_namespace_key_count (${namespaceKeys})`);
      }
      const tapFile = roleFiles.searchTap;
      if (tapFile && existsSync(tapFile.abs)) {
        let text: string;
        try {
          text = readFileSync(tapFile.abs, 'utf8');
        } catch (err) {
          fail(`cannot read ${tapFile.rel}: ${(err as Error).message}`);
          text = '';
        }
        const lines = text.split('\n').filter((l) => l.trim() !== '');
        let matches = 0;
        for (let i = 0; i < lines.length; i += 1) {
          let parsed: unknown;
          try {
            parsed = JSON.parse(lines[i]!);
          } catch {
            fail(`${tapFile.rel}:${i + 1}: malformed JSONL`);
            continue;
          }
          if (!isObj(parsed)) {
            fail(`${tapFile.rel}:${i + 1}: tap line is not an object`);
            continue;
          }
          const tapKeys = ['op', 'args', 'keys', 'stdout_bytes', 'stderr_bytes', 'rc'];
          if (Object.keys(parsed).length !== tapKeys.length || Object.keys(parsed).some((k) => !tapKeys.includes(k))) {
            fail(`${tapFile.rel}:${i + 1}: tap line must carry exactly ${tapKeys.join(', ')}`);
            continue;
          }
          if (!isStr(parsed.op) || !isStrArr(parsed.args)) {
            fail(`${tapFile.rel}:${i + 1}: tap op must be a string and args a string array`);
            continue;
          }
          if (!(parsed.keys === null || isIntAtLeast(parsed.keys, 0))) fail(`${tapFile.rel}:${i + 1}: tap keys must be a non-negative integer or null`);
          if (!isIntAtLeast(parsed.stdout_bytes, 0)) fail(`${tapFile.rel}:${i + 1}: tap stdout_bytes must be a non-negative integer`);
          if (!isIntAtLeast(parsed.stderr_bytes, 0)) fail(`${tapFile.rel}:${i + 1}: tap stderr_bytes must be a non-negative integer`);
          if (!isIntAtLeast(parsed.rc, 0)) fail(`${tapFile.rel}:${i + 1}: tap rc must be a non-negative integer`);
          if (parsed.op === 'store.list' && deepEqual(parsed.args, ['unit', ''])) {
            matches += 1;
            if (isObj(search.listing)) {
              if (parsed.keys !== search.listing.keys) fail(`search_listing.listing.keys must equal tap line keys (${String(parsed.keys)})`);
              if (parsed.stdout_bytes !== search.listing.stdout_bytes) fail(`search_listing.listing.stdout_bytes must equal tap line stdout_bytes (${String(parsed.stdout_bytes)})`);
              if (parsed.rc !== 0) fail('search listing tap line rc must be 0');
            }
          }
        }
        if (matches !== 1) fail(`search-listing.tap.jsonl must hold exactly one store.list ['unit',''] line (got ${matches})`);
      }
    }
    validateRuns(search, 'search_listing');
    const out = validateOutput(
      isObj(search.output)
        ? {
            stdout_bytes: search.output.stdout_bytes,
            stdout_sha256: search.output.stdout_sha256,
            stdout_lines: search.output.lines,
            stderr_bytes: 0,
            stderr_sha256: '0'.repeat(64),
          }
        : null,
      'search_listing.output',
    );
    if (isObj(search.output)) {
      const allowedO = new Set(['stdout_bytes', 'stdout_sha256', 'lines']);
      for (const k of Object.keys(search.output)) if (!allowedO.has(k)) fail(`search_listing.output: UNKNOWN field '${k}'`);
      if (!isIntAtLeast(search.output.stdout_bytes, 0)) fail('search_listing.output.stdout_bytes must be a non-negative integer');
      if (!isHex64(search.output.stdout_sha256)) fail('search_listing.output.stdout_sha256 must be a 64 hex sha256');
      if (!isIntAtLeast(search.output.lines, 0)) fail('search_listing.output.lines must be a non-negative integer');
    }
    if (!isNonEmptyStr(search.wrapper_tap_file)) fail('search_listing.wrapper_tap_file must be a non-empty string');
    else {
      const abs = relInsideRoot(search.wrapper_tap_file);
      if (abs === null) fail('search_listing.wrapper_tap_file must stay inside the workspace');
      else if (roleFiles.searchTap && resolve(roleFiles.searchTap.abs) !== abs) {
        fail(`search_listing.wrapper_tap_file must be the raw file ${roleFiles.searchTap.rel}`);
      }
    }
    const row7 = rowMap.get('unit-search');
    if (out !== null && row7 && isObj(row7.output)) {
      if (out.stdout_bytes !== row7.output.stdout_bytes) fail('search_listing.output.stdout_bytes must equal row unit-search output.stdout_bytes');
      if (out.stdout_sha256 !== row7.output.stdout_sha256) fail('search_listing.output.stdout_sha256 must equal row unit-search output.stdout_sha256');
      if (out.stdout_lines !== row7.output.stdout_lines) fail('search_listing.output.lines must equal row unit-search output.stdout_lines');
    }
  }

  // machine case
  const mc = b.machine_case;
  if (!isObj(mc)) fail('machine_case must be an object');
  else {
    const allowed = new Set([
      'file',
      'full_title',
      'product_calls',
      'storage_calls',
      'child_starts',
      'total_program_starts',
      'killed_shim_only_calls',
      'killed_shim_only_lines',
      'wall_ms',
      'calls',
      'raw_log_dir',
      'sha256',
    ]);
    for (const k of Object.keys(mc)) if (!allowed.has(k)) fail(`machine_case: UNKNOWN field '${k}'`);
    if (mc.file !== 'tests/engine/machine.test.ts') fail("machine_case.file must be 'tests/engine/machine.test.ts'");
    if (!isNonEmptyStr(mc.full_title)) fail('machine_case.full_title must be a non-empty string');
    if (!isIntAtLeast(mc.product_calls, 1)) fail('machine_case.product_calls must be positive');
    if (!isIntAtLeast(mc.storage_calls, 1)) fail('machine_case.storage_calls must be positive');
    if (!isIntAtLeast(mc.child_starts, 0)) fail('machine_case.child_starts must be a non-negative integer');
    if (!isIntAtLeast(mc.total_program_starts, 0)) fail('machine_case.total_program_starts must be a non-negative integer');
    else if (
      isIntAtLeast(mc.product_calls, 0) &&
      isIntAtLeast(mc.child_starts, 0) &&
      mc.total_program_starts !== mc.product_calls + mc.child_starts
    ) {
      fail('machine_case.total_program_starts must equal product_calls + child_starts');
    }
    if (!isIntAtLeast(mc.killed_shim_only_calls, 0)) fail('machine_case.killed_shim_only_calls must be a non-negative integer');
    if (!isIntAtLeast(mc.killed_shim_only_lines, 0)) fail('machine_case.killed_shim_only_lines must be a non-negative integer');
    if (isIntAtLeast(mc.killed_shim_only_calls, 0) && isIntAtLeast(mc.product_calls, 0) && mc.killed_shim_only_calls > mc.product_calls) {
      fail(`machine_case.killed_shim_only_calls cannot exceed product_calls (${mc.product_calls})`);
    }
    if (isIntAtLeast(mc.killed_shim_only_calls, 0) && isIntAtLeast(mc.killed_shim_only_lines, 0)) {
      if (mc.killed_shim_only_lines < mc.killed_shim_only_calls) {
        fail(`machine_case.killed_shim_only_lines must be at least killed_shim_only_calls (${mc.killed_shim_only_calls})`);
      }
      if ((mc.killed_shim_only_calls === 0) !== (mc.killed_shim_only_lines === 0)) {
        fail('machine_case.killed_shim_only_lines must be zero exactly when killed_shim_only_calls is zero');
      }
    }
    if (!isNum(mc.wall_ms) || mc.wall_ms < 0) fail('machine_case.wall_ms must be a non-negative number');
    if (!isNonEmptyStr(mc.raw_log_dir)) fail('machine_case.raw_log_dir must be a non-empty string');
    if (!isHex64(mc.sha256)) fail('machine_case.sha256 must be a 64 hex sha256');
    if (!Array.isArray(mc.calls) || mc.calls.length === 0) fail('machine_case.calls must be a non-empty array');
    else {
      let sumS = 0;
      let sumC = 0;
      for (let i = 0; i < mc.calls.length; i += 1) {
        const c = mc.calls[i];
        if (!isObj(c)) {
          fail(`machine_case.calls[${i}] must be an object`);
          continue;
        }
        if (!isStrArr(c.args)) fail(`machine_case.calls[${i}].args must be a string array`);
        if (!isIntAtLeast(c.storage_count, 0)) fail(`machine_case.calls[${i}].storage_count must be a non-negative integer`);
        else sumS += c.storage_count;
        if (!isIntAtLeast(c.children, 0)) fail(`machine_case.calls[${i}].children must be a non-negative integer`);
        else sumC += c.children;
        if ('storage' in c && !(c.storage === null || isStrArr(c.storage))) fail(`machine_case.calls[${i}].storage must be a string array or null`);
        if ('storage' in c && isStrArr(c.storage) && isIntAtLeast(c.storage_count, 0) && c.storage.length !== c.storage_count) {
          fail(`machine_case.calls[${i}].storage_count must equal storage.length`);
        }
        if ('width' in c && (!isIntAtLeast(c.width, 0) || (isIntAtLeast(c.storage_count, 0) && c.width !== c.storage_count))) {
          fail(`machine_case.calls[${i}].width must equal storage_count`);
        }
        if ('file' in c && c.file !== 'tests/engine/machine.test.ts') fail(`machine_case.calls[${i}].file must be tests/engine/machine.test.ts`);
      }
      if (mc.calls.length !== mc.product_calls) fail(`machine_case.product_calls must equal calls.length (${mc.calls.length})`);
      if (sumS !== mc.storage_calls) fail(`machine_case.storage_calls must equal calls storage_count sum (${sumS})`);
      if (sumC !== mc.child_starts) fail(`machine_case.child_starts must equal calls children sum (${sumC})`);
    }
    const rawMc = loadRaw('machineCase');
    if (rawMc !== null && !deepEqual(rawMc, mc)) fail('machine_case must equal raw machine-case.json');
  }

  const win = b.windows_thread_handles;
  if (!isObj(win)) fail('windows_thread_handles must be an object');
  else {
    if (win.status !== 'deferred-hosted' && win.status !== 'ran') fail("windows_thread_handles.status must be 'deferred-hosted' or 'ran'");
    if (!(win.inherited === null || typeof win.inherited === 'boolean')) fail('windows_thread_handles.inherited must be a boolean or null');
    if (!(win.handles_opened_by_library_inherited === null || win.handles_opened_by_library_inherited === false)) {
      fail('windows_thread_handles.handles_opened_by_library_inherited must be false or null');
    }
    if (!isNonEmptyStr(win.command)) fail('windows_thread_handles.command must be a non-empty string');
    if (!isNonEmptyStr(win.notes)) fail('windows_thread_handles.notes must be a non-empty string');
  }

  const summary =
    errors.length === 0
      ? `check-before: ok (cut ${CUT}; 15 daily rows; ${b.daily_verb_storage_calls} daily storage calls; ${b.daily_verb_children} daily children; sets fast ${String((b.sets as Record<string, Record<string, unknown>>).fast?.product_calls)} product/${String((b.sets as Record<string, Record<string, unknown>>).fast?.storage_calls)} storage/${String((b.sets as Record<string, Record<string, unknown>>).fast?.child_starts)} children, heavy ${String((b.sets as Record<string, Record<string, unknown>>).heavy?.product_calls)} product/${String((b.sets as Record<string, Record<string, unknown>>).heavy?.storage_calls)} storage/${String((b.sets as Record<string, Record<string, unknown>>).heavy?.child_starts)} children; listed ${String(namespaceKeys)} unit keys; machine case ${String((b.machine_case as Record<string, unknown>)?.storage_calls)} storage calls; ${Array.isArray(b.raw_files) ? b.raw_files.length : 0} raw files)`
      : '';
  return { errors, summary };
};

const validateBeforeFile = (path: string): { exitCode: number; errors: string[]; summary: string } => {
  const abs = resolve(ROOT, path);
  if (!existsSync(abs)) return { exitCode: 2, errors: [`before file not found: ${path}`], summary: '' };
  let parsed: unknown;
  try {
    parsed = JSON.parse(readFileSync(abs, 'utf8'));
  } catch (err) {
    return { exitCode: 1, errors: [`before file is not valid JSON: ${(err as Error).message}`], summary: '' };
  }
  const result = validateBeforeObject(parsed);
  return { exitCode: result.errors.length === 0 ? 0 : 1, errors: result.errors, summary: result.summary };
};

const runSelfTest = (): number => {
  const scratch = join(ROOT, '.contexture/tmp/build-census-tools/check-before-selftest');
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(join(scratch, 'results/raw'), { recursive: true });
  const lines: string[] = [];
  let pass = true;
  const record = (name: string, green: boolean, detail: string): void => {
    lines.push(`check-before self-test: ${name}: ${green ? 'green' : 'RED'} (${detail})`);
    if (!green) pass = false;
  };

  const page1Trace = [
    { op: 'store.get', args: ['unit', 'u/state'] },
    { op: 'record.list', args: ['unit', ''] },
  ];
  const lastTrace = [{ op: 'store.list', args: ['unit', ''] }];
  const searchTrace = [{ op: 'store.list', args: ['unit', ''] }];
  const tapLines = [{ op: 'store.list', args: ['unit', ''], keys: 5, stdout_bytes: 42, stderr_bytes: 0, rc: 0 }];
  const machineCase = {
    file: 'tests/engine/machine.test.ts',
    full_title: 'a machine drawer: the runtime it starts is the running binary carries no engine entry, record.format 2, and still fires',
    product_calls: 2,
    storage_calls: 3,
    child_starts: 2,
    total_program_starts: 4,
    killed_shim_only_calls: 0,
    killed_shim_only_lines: 0,
    wall_ms: 123.5,
    calls: [
      { file: 'tests/engine/machine.test.ts', args: ['unit', 'begin', 'probe'], storage: ['store.get', 'record.put'], storage_count: 2, children: 1, width: 2 },
      { file: 'tests/engine/machine.test.ts', args: ['unit', 'note', 'add', 'probe'], storage: ['store.batch 1'], storage_count: 1, children: 1, width: 1 },
    ],
    raw_log_dir: '.contexture/tmp/build-census-tools/machine-log',
    sha256: 'b'.repeat(64),
  };
  const fastSet = {
    set: 'everyday',
    wall_s: 10.5,
    ceiling_summary_line: 'ceiling: ok (everyday: 3 product calls, 100 storage calls, 1 files; within 46 row ceilings)',
    counter_summary_line: 'counter-check: ok',
    product_calls: 3,
    storage_calls: 100,
    child_starts: 4,
    total_program_starts: 7,
    calls_with_shim: 3,
    storage_entries_equal: 3,
    mismatch_calls: 0,
    killed_shim_only_calls: 0,
    killed_shim_only_lines: 0,
    per_project: {
      engine: { product_calls: 3, storage_calls: 100, child_starts: 4, files: 2 },
    },
  };
  const heavySet = {
    set: 'release',
    wall_s: 20.5,
    ceiling_summary_line: 'ceiling: ok (release: 2 product calls, 50 storage calls, 1 files; within 10 row ceilings)',
    counter_summary_line: 'counter-check: ok',
    product_calls: 2,
    storage_calls: 50,
    child_starts: 2,
    total_program_starts: 4,
    calls_with_shim: 2,
    storage_entries_equal: 2,
    mismatch_calls: 0,
    killed_shim_only_calls: 1,
    killed_shim_only_lines: 1,
    per_project: {
      engine: { product_calls: 2, storage_calls: 50, child_starts: 2, files: 1 },
    },
  };
  const trialLeg = (name: string) => ({
    exit_code: 0,
    returned: false,
    markers: { before: `BEFORE ${name}`, before_present: true, after: `AFTER ${name}`, after_present: false },
    stdout: `\nrunning 1 test\nBEFORE ${name}\none\n`,
    stderr: '',
    stdout_bytes: 30,
    stderr_bytes: 0,
    control: { exit_code: 0, stdout: 'one\n', stderr: '', stdout_bytes: 4, matches_child_answer: true },
  });
  const trial = {
    command: 'CARGO_TARGET_DIR=.contexture/tmp/step-one-trial-ties/target cargo test --locked --manifest-path .contexture/tmp/step-one-trial-ties/base/Cargo.toml -p ctx-storage --test trial_ties -- --nocapture --test-threads=1',
    workspace: '.contexture/tmp/step-one-trial-ties/workspace',
    get: trialLeg('get'),
    batch: trialLeg('batch'),
    ties: [
      {
        id: 'process_exit',
        file: 'base/crates/storage/src/posix/mod.rs',
        symbol: 'done / finish (std::process::exit)',
        cases: ['get', 'batch'],
        observed: true,
        note: 'both children exited inside main_named',
      },
    ],
    withdrawn: [],
    added: ['hidden_temp_tail_seed', 'hidden_signal_thread_and_mask'],
    hidden_ties: [
      {
        id: 'hidden_temp_tail_seed',
        file: 'base/crates/storage/src/sys.rs',
        symbol: 'temp_tail (static SEED)',
        cases: ['batch'],
        observed: true,
        provisional_answer: 'Keep the temp-name nonce in the call state.',
      },
    ],
  };

  const writeJsonFile = (rel: string, value: unknown): string => {
    const abs = join(scratch, rel);
    mkdirSync(dirname(abs), { recursive: true });
    writeFileSync(abs, `${JSON.stringify(value, null, 2)}\n`);
    return abs;
  };
  const writeTextFile = (rel: string, text: string): string => {
    const abs = join(scratch, rel);
    mkdirSync(dirname(abs), { recursive: true });
    writeFileSync(abs, text);
    return abs;
  };

  const rawPaths: Record<string, string> = {
    loadPage1: 'results/raw/load-page1.trace.jsonl',
    loadLast: 'results/raw/load-last.trace.jsonl',
    searchTap: 'results/raw/search-listing.tap.jsonl',
    searchTrace: 'results/raw/search-listing.trace.jsonl',
    machineCase: 'results/raw/machine-case.json',
    trial: 'results/raw/trial.json',
    setsFast: 'results/sets-fast.json',
    setsHeavy: 'results/sets-heavy.json',
  };
  const absRaw: Record<string, string> = {};
  absRaw.loadPage1 = writeTextFile(rawPaths.loadPage1!, page1Trace.map((e) => JSON.stringify(e)).join('\n') + '\n');
  absRaw.loadLast = writeTextFile(rawPaths.loadLast!, lastTrace.map((e) => JSON.stringify(e)).join('\n') + '\n');
  absRaw.searchTap = writeTextFile(rawPaths.searchTap!, tapLines.map((e) => JSON.stringify(e)).join('\n') + '\n');
  absRaw.searchTrace = writeTextFile(rawPaths.searchTrace!, searchTrace.map((e) => JSON.stringify(e)).join('\n') + '\n');
  absRaw.machineCase = writeJsonFile(rawPaths.machineCase!, machineCase);
  writeJsonFile('results/machine-case.json', machineCase);
  absRaw.trial = writeJsonFile(rawPaths.trial!, trial);
  absRaw.setsFast = writeJsonFile(rawPaths.setsFast!, fastSet);
  absRaw.setsHeavy = writeJsonFile(rawPaths.setsHeavy!, heavySet);

  const relScratch = scratch.slice(ROOT.length + 1).split('\\').join('/');
  const rawFiles = Object.entries(rawPaths).map(([role, rel]) => ({
    path: `${relScratch}/${rel}`,
    role,
    sha256: sha256(readFileSync(absRaw[role]!)),
  }));

  const shaOut = sha256('search output bytes\n');
  const rowNames = [...ROW_NAMES];
  const rowArgv = (i: number): string[] => expectedArgv(i, 'u-heavy', 2)!;
  const emptyOutput = { stdout_bytes: 0, stdout_sha256: sha256(''), stdout_lines: 0, stderr_bytes: 0, stderr_sha256: sha256('') };
  const searchOut = { stdout_bytes: 19, stdout_sha256: shaOut, stdout_lines: 1, stderr_bytes: 0, stderr_sha256: sha256('') };
  const runsFor = (i: number): number[] => [10 + i, 12 + i, 11 + i, 13 + i, 9 + i];
  const rowFor = (i: number, over: Partial<Record<string, unknown>> = {}): Record<string, unknown> => {
    const runs = (over.runs_ms as number[] | undefined) ?? runsFor(i);
    const stats = statsOf(runs);
    return {
      name: rowNames[i]!,
      argv: rowArgv(i),
      cwd: '.contexture/tmp/build-census-tools/check-before-selftest/copy',
      fresh_copy: i === 8,
      rc: 0,
      runs_ms: runs,
      median_ms: stats.median_ms,
      min_ms: stats.min_ms,
      max_ms: stats.max_ms,
      storage: [],
      storage_count: 0,
      children: 0,
      trace: [],
      output: i === 6 ? searchOut : emptyOutput,
      counter_inert: true,
      ...over,
    };
  };
  const dailyRows: Record<string, unknown>[] = [];
  for (let i = 0; i < 15; i += 1) dailyRows.push(rowFor(i));
  dailyRows[2] = rowFor(2, { storage: standingLines(page1Trace), storage_count: page1Trace.length, children: 1, trace: page1Trace });
  dailyRows[3] = rowFor(3, { storage: standingLines(lastTrace), storage_count: lastTrace.length, children: 2, trace: lastTrace });
  const timings = rowNames.map((name, i) => {
    const runs = runsFor(i);
    return { name, runs_ms: runs, ...statsOf(runs) };
  });
  const before: Record<string, unknown> = {
    schema: 'storage-wave-before/1',
    cut: CUT,
    branch_head: 'c'.repeat(40),
    date: '2026-12-28T12:00:00.000Z',
    binary: {
      branch_sha256: 'a'.repeat(64),
      program_of_before_sha256: 'd'.repeat(64),
      branch_commit: 'c'.repeat(40),
    },
    machine: {
      uname: 'Darwin test 25.0 arm64',
      cpu: 'Apple test',
      load_average_before: [1.5, 1.4, 1.3],
      binary_sha256: 'a'.repeat(64),
      version: 'ctx 0.96.0',
      date: '2026-12-28T12:00:00.000Z',
    },
    workspace: {
      source: '.contexture/tmp/build-census-tools/check-before-selftest/workspace',
      bytes: 12345,
      active_units: 14,
      closed_units: 98,
      record_format: 2,
      extensions: { 'docs-discipline': '1.15.1', 'ast-doc-graph': '1.8.0' },
      unit_namespace_key_count: 5,
    },
    heaviest_unit: { unit: 'u-heavy', page_count: 2, candidates: { 'u-heavy': 2, 'u-light': 1 } },
    daily_verbs: dailyRows,
    daily_verb_storage_calls: page1Trace.length + lastTrace.length,
    daily_verb_children: 3,
    timings,
    sets: { fast: fastSet, heavy: heavySet },
    load: {
      unit: 'u-heavy',
      page_count: 2,
      page1: {
        storage_count: page1Trace.length,
        children: 1,
        trace_file: `${relScratch}/${rawPaths.loadPage1!}`,
        calls: page1Trace,
      },
      last: {
        page_number: 2,
        storage_count: lastTrace.length,
        children: 2,
        trace_file: `${relScratch}/${rawPaths.loadLast!}`,
        calls: lastTrace,
      },
      totals: { storage_count: 3, children: 3, calls: 3 },
    },
    search_listing: {
      command: 'ctx unit search record --limit=20',
      calls: searchTrace,
      listing: { op: 'store.list', args: ['unit', ''], keys: 5, stdout_bytes: 42 },
      runs_ms: runsFor(6),
      ...statsOf(runsFor(6)),
      output: { stdout_bytes: 19, stdout_sha256: shaOut, lines: 1 },
      wrapper_tap_file: `${relScratch}/${rawPaths.searchTap!}`,
    },
    machine_case: machineCase,
    windows_thread_handles: {
      status: 'deferred-hosted',
      inherited: null,
      handles_opened_by_library_inherited: null,
      command: 'cargo test -p ctx --test windows_thread_handles',
      notes: 'deferred to the hosted Windows row; conservative non-inheritable handle design',
    },
    raw_files: rawFiles.map((r) => ({ path: r.path, sha256: r.sha256 })),
  };

  const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;
  const validation = validateBeforeObject(clone(before));
  record('valid fixture', validation.errors.length === 0, validation.errors.length === 0 ? validation.summary : validation.errors.join('; '));

  const plant = (name: string, mutate: (copy: Record<string, unknown>) => void, expectSubstring: string): void => {
    const bad = clone(before);
    mutate(bad);
    const r = validateBeforeObject(bad);
    const hit = r.errors.some((e) => e.includes(expectSubstring));
    record(`planted ${name} reads red`, r.errors.length > 0 && hit, r.errors.join('; ') || 'no error');
  };
  plant('wrong binary sha', (copy) => {
    ((copy.binary as Record<string, unknown>).branch_sha256 = 'abc');
  }, 'binary.branch_sha256');
  plant('wrong daily sum', (copy) => {
    copy.daily_verb_storage_calls = (copy.daily_verb_storage_calls as number) + 1;
  }, 'daily_verb_storage_calls must be');
  plant('wrong cut', (copy) => {
    copy.cut = 'deadbeef';
  }, 'cut must name');
  plant('counter mismatch', (copy) => {
    ((copy.sets as Record<string, Record<string, unknown>>).fast!).mismatch_calls = 1;
  }, 'mismatch_calls must be 0');
  plant('counter entries exceed storage calls', (copy) => {
    ((copy.sets as Record<string, Record<string, unknown>>).fast!).storage_entries_equal = 101;
  }, 'cannot exceed storage_calls');
  plant('killed field negative', (copy) => {
    ((copy.sets as Record<string, Record<string, unknown>>).fast!).killed_shim_only_lines = -1;
  }, 'killed_shim_only_lines must be an integer at least 0');
  plant('killed calls exceed shim calls', (copy) => {
    ((copy.sets as Record<string, Record<string, unknown>>).fast!).killed_shim_only_calls = 4;
  }, 'cannot exceed calls_with_shim');
  plant('killed lines below killed calls', (copy) => {
    const heavy = (copy.sets as Record<string, Record<string, unknown>>).heavy!;
    heavy.killed_shim_only_calls = 2;
    heavy.killed_shim_only_lines = 1;
  }, 'at least killed_shim_only_calls');
  plant('machine_case killed calls exceed product calls', (copy) => {
    const mc = copy.machine_case as Record<string, unknown>;
    mc.killed_shim_only_calls = 3;
    mc.killed_shim_only_lines = 3;
  }, 'machine_case.killed_shim_only_calls cannot exceed product_calls');
  const wrongMachinePath = clone(before);
  const machineEntry = (wrongMachinePath.raw_files as { path: string; sha256: string }[]).find((r) =>
    r.path.endsWith('/results/raw/machine-case.json'),
  );
  if (machineEntry) machineEntry.path = `${relScratch}/results/machine-case.json`;
  const wrongMachinePathRes = validateBeforeObject(wrongMachinePath);
  record(
    'planted machine-case raw role at results copy reads red',
    wrongMachinePathRes.errors.some((e) => e.includes('missing required raw file role machineCase')),
    wrongMachinePathRes.errors.join('; '),
  );
  plant('counter_inert false', (copy) => {
    ((copy.daily_verbs as Record<string, unknown>[])[1]!).counter_inert = false;
  }, 'counter_inert must be true');
  plant('tap keys mismatch', (copy) => {
    ((copy.search_listing as Record<string, unknown>).listing as Record<string, unknown>).keys = 6;
  }, 'tap line keys');
  plant('wrong set total', (copy) => {
    ((copy.sets as Record<string, Record<string, unknown>>).fast!).product_calls = 99;
  }, 'per_project sum');
  const plantTrial = (name: string, mutate: (bad: Record<string, unknown>) => void, expectSubstring: string): void => {
    const trialAbs = absRaw.trial!;
    const original = readFileSync(trialAbs);
    const badTrial = clone(trial) as Record<string, unknown>;
    mutate(badTrial);
    writeFileSync(trialAbs, `${JSON.stringify(badTrial, null, 2)}\n`);
    const badBefore = clone(before);
    const entry = (badBefore.raw_files as { path: string; sha256: string }[]).find((r) => r.path.endsWith('/results/raw/trial.json'));
    if (entry) entry.sha256 = sha256(readFileSync(trialAbs));
    const r = validateBeforeObject(badBefore);
    writeFileSync(trialAbs, original);
    const hit = r.errors.some((e) => e.includes(expectSubstring));
    record(`planted ${name} reads red`, r.errors.length > 0 && hit, r.errors.join('; ') || 'no error');
  };
  plantTrial('trial ties removed from top level', (bad) => {
    delete bad.ties;
  }, 'trial.json ties must be an array');
  plantTrial('trial marker after present', (bad) => {
    ((bad.get as Record<string, unknown>).markers as Record<string, unknown>).after_present = true;
  }, 'after_present must be false');
  const missingManifest = clone(before);
  (missingManifest.raw_files as { path: string; sha256: string }[]).push({
    path: `${relScratch}/results/raw/does-not-exist.json`,
    sha256: 'e'.repeat(64),
  });
  const missingRes = validateBeforeObject(missingManifest);
  record(
    'planted missing raw file reads red',
    missingRes.errors.some((e) => e.includes('raw file missing')),
    missingRes.errors.join('; '),
  );
  const wrongRawSha = clone(before);
  ((wrongRawSha.raw_files as { path: string; sha256: string }[])[0]!).sha256 = 'f'.repeat(64);
  const wrongShaRes = validateBeforeObject(wrongRawSha);
  record(
    'planted wrong raw file sha reads red',
    wrongShaRes.errors.some((e) => e.includes('sha256 mismatch')),
    wrongShaRes.errors.join('; '),
  );
  const restored = validateBeforeObject(clone(before));
  record('restored fixture green', restored.errors.length === 0, restored.errors.length === 0 ? 'no errors' : restored.errors.join('; '));

  const beforePath = writeJsonFile('before.json', before);
  const fileRun = validateBeforeFile(beforePath);
  record('file validation green', fileRun.exitCode === 0, fileRun.summary);
  for (const line of lines) process.stdout.write(`${line}\n`);
  return pass ? 0 : 1;
};

const main = (): number => {
  const argv = process.argv.slice(2);
  if (argv.includes('--self-test')) return runSelfTest();
  let beforePath = DEFAULT_BEFORE;
  for (const arg of argv) {
    if (arg.startsWith('--before=')) beforePath = arg.slice('--before='.length);
    else {
      process.stderr.write('usage: bun storage-wave/check-before.ts [--before=<file>] [--self-test]\n');
      return 2;
    }
  }
  const run = validateBeforeFile(beforePath);
  if (run.exitCode === 0) {
    process.stdout.write(`${run.summary}\n`);
    return 0;
  }
  for (const e of run.errors) process.stderr.write(`check-before: ${e}\n`);
  return run.exitCode;
};

process.exit(main());
