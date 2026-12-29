// The outside-case ledger checker: pairs a family's ledger (tests/ledger/<family>.tsv)
// with a named vitest JSON report (tests/.reports/last.json, or any report the same reporter
// writes) and exits 0 only when every staying case is present and passed, every retired case is
// absent, and every case the report carries is named when --complete is given.
//
//   bun tests/support/check-ledger.ts <report.json> <ledger.tsv> [--complete]
//
// The ledger is one TSV per family with the header row
//   family  file  full_title  kind  door  disposition  owner_family  staying_tests  plants
// and every field escapes backslash, tab, newline, and carriage return as \\, \t, \n, and \r.
// Rows are sorted by file then full_title, ties broken by kind, door, and disposition.
// A file's family cell equals its file stem. full_title is the vitest JSON reporter's
// assertionResult.fullName for the case (the ancestor titles and the title it emits).
//
// Kinds: logic, door, command-line-own (the command line's own), process, setup, shared.
// Doors: command-line, data-program, other, private. Dispositions: kept, retired. Only logic,
// door, command-line-own, and process rows may retire; a setup or shared row stays untouched.
// A retired row names the staying test of every layer it crosses and its plants. A retired
// command-line-own row names at least one rust: staying test under base/crates/engine/tests/
// (the direct engine-crate test that calls the command line's function and reads its text and
// exit code) and at least one plant. A retired process row names at least one rust: staying test
// under base/crates/ (the in-process Rust proof of the signal, lock, or stop path it leaves) and
// at least one plant. A retired data-program door row names at least one rust: staying test, the
// record crate's in-process door wiring test the master's data-door word requires.
// Owner families: a shared row names the family that owns its logic, one of the eight family
// slugs; every non-shared row writes '-' for owner_family. Once all eight families are taken no
// shared row remains and every case appears in exactly one family ledger, its owner, so the
// family column of its single row names the owner; checkLedgerOwnership enforces that cross-ledger
// rule and the baseline's distinct-case sums rely on it.
// A mixed case is split per assertion into rows sharing file and full_title: if any row of the
// case is kept the case must be present and passed in the report, and only a case whose rows
// are all retired must be absent.
//
// staying_tests entries, separated by ||: vitest:<file>::<full_title> (present and passed in
// the report) or rust:<path>::<fn name> (declared in that source file). plants entries are free
// text separated by ||; a retired row names at least one plant. Kept rows write '-' for either
// empty column. With --complete every test in the report must be named by a ledger row, so a row
// deleted from a clean ledger reads red. Exit 0 clean, 1 a finding, 2 usage or read failure.
import { existsSync, readFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const HEADER = ['family', 'file', 'full_title', 'kind', 'door', 'disposition', 'owner_family', 'staying_tests', 'plants'] as const;
export const KINDS = ['logic', 'door', 'command-line-own', 'process', 'setup', 'shared'] as const;
export const DOORS = ['command-line', 'data-program', 'other', 'private'] as const;
export const DISPOSITIONS = ['kept', 'retired'] as const;
export const FAMILIES = [
  'task-verbs',
  'unit-writing-verbs',
  'entries-and-findings',
  'reading-verbs',
  'transfer-and-sweeps',
  'lanes-and-rhythms',
  'store-verbs-and-configuration',
  'reference-check-and-turns',
] as const;

const ROOT = fileURLToPath(new URL('../..', import.meta.url)).replace(/\/$/, '');
const NONE = '-';

export interface LedgerRow {
  readonly line: number;
  readonly family: string;
  readonly file: string;
  readonly fullTitle: string;
  readonly kind: string;
  readonly door: string;
  readonly disposition: string;
  readonly ownerFamily: string;
  readonly stayingTests: readonly string[];
  readonly plants: readonly string[];
  readonly stayingRaw: string;
  readonly plantsRaw: string;
}

export interface ReportTest {
  readonly file: string;
  readonly fullTitle: string;
  readonly status: string;
}

export interface LedgerResult {
  readonly ok: boolean;
  readonly errors: readonly string[];
  readonly rows: readonly LedgerRow[];
  readonly kept: number;
  readonly retired: number;
  readonly reportTests: number;
}

export const escapeField = (value: string): string =>
  value.replace(/\\/g, '\\\\').replace(/\t/g, '\\t').replace(/\n/g, '\\n').replace(/\r/g, '\\r');

export const unescapeField = (raw: string): string => {
  let out = '';
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i]!;
    if (ch !== '\\') {
      out += ch;
      continue;
    }
    const next = raw[i + 1];
    if (next === undefined) throw new Error('a trailing backslash');
    i += 1;
    if (next === '\\') out += '\\';
    else if (next === 't') out += '\t';
    else if (next === 'n') out += '\n';
    else if (next === 'r') out += '\r';
    else throw new Error(`an unknown escape \\${next}`);
  }
  return out;
};

const cmp = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

const splitEntries = (raw: string): string[] => raw.split('||').map((s) => s.trim()).filter((s) => s.length > 0);

const normalizeFile = (path: string): string => {
  const p = path.replace(/\\/g, '/');
  const ext = p.lastIndexOf('/extensions/');
  if (ext >= 0) return p.slice(ext + 1);
  const t = p.lastIndexOf('/tests/');
  if (t >= 0) return p.slice(t + 1);
  return p;
};

export const parseReport = (jsonText: string): ReportTest[] => {
  const parsed = JSON.parse(jsonText) as {
    testResults?: Array<{
      name?: string;
      assertionResults?: Array<{ fullName?: string; title?: string; ancestorTitles?: string[]; status?: string }>;
    }>;
  };
  if (!Array.isArray(parsed.testResults)) throw new Error('the report has no testResults array');
  const tests: ReportTest[] = [];
  for (const suite of parsed.testResults) {
    const file = normalizeFile(suite.name ?? '');
    for (const a of suite.assertionResults ?? []) {
      const fullTitle = a.fullName ?? [...(a.ancestorTitles ?? []), a.title ?? ''].join(' ').trim();
      tests.push({ file, fullTitle, status: a.status ?? 'unknown' });
    }
  }
  return tests;
};

export const parseLedger = (text: string, family: string): { rows: LedgerRow[]; errors: string[] } => {
  const rows: LedgerRow[] = [];
  const errors: string[] = [];
  const lines = text.split('\n');
  while (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  if (lines.length === 0) return { rows, errors: ['the ledger is empty (the header row is required)'] };
  const header = lines[0]!.split('\t');
  if (header.length !== HEADER.length || header.some((h, i) => h !== HEADER[i])) {
    errors.push(`the header row must be exactly: ${HEADER.join('\t')}`);
    return { rows, errors };
  }
  for (let i = 1; i < lines.length; i += 1) {
    const raw = lines[i]!;
    if (raw === '') {
      errors.push(`line ${i + 1}: blank row`);
      continue;
    }
    const cells = raw.split('\t');
    if (cells.length !== HEADER.length) {
      errors.push(`line ${i + 1}: expected ${HEADER.length} columns, got ${cells.length}`);
      continue;
    }
    let fields: string[];
    try {
      fields = cells.map(unescapeField);
    } catch (err) {
      errors.push(`line ${i + 1}: ${(err as Error).message}`);
      continue;
    }
    const [fam, file, fullTitle, kind, door, disposition, ownerFamily, stayingRaw, plantsRaw] = fields as [
      string, string, string, string, string, string, string, string, string,
    ];
    if (fam !== family) errors.push(`line ${i + 1}: family '${fam}' does not equal the ledger file stem '${family}'`);
    if (!/^(?:tests|extensions)\/.+\.test\.ts$/.test(file)) errors.push(`line ${i + 1}: file '${file}' is not a test path from the repository root`);
    if (!(KINDS as readonly string[]).includes(kind)) errors.push(`line ${i + 1}: kind '${kind}' is not one of ${KINDS.join(', ')}`);
    if (!(DOORS as readonly string[]).includes(door)) errors.push(`line ${i + 1}: door '${door}' is not one of ${DOORS.join(', ')}`);
    if (!(DISPOSITIONS as readonly string[]).includes(disposition)) errors.push(`line ${i + 1}: disposition '${disposition}' is not one of ${DISPOSITIONS.join(', ')}`);
    if (kind === 'shared') {
      if (ownerFamily === NONE) {
        errors.push(`line ${i + 1}: a shared row must name its owner_family, one of the eight family slugs, not '-'`);
      } else if (!(FAMILIES as readonly string[]).includes(ownerFamily)) {
        errors.push(`line ${i + 1}: owner_family '${ownerFamily}' is not one of the eight family slugs: ${FAMILIES.join(', ')}`);
      }
    } else if (ownerFamily !== NONE) {
      errors.push(`line ${i + 1}: a non-shared row writes '-' for owner_family, not '${ownerFamily}'`);
    }
    const retired = disposition === 'retired';
    if (retired && kind !== 'logic' && kind !== 'door' && kind !== 'command-line-own' && kind !== 'process') {
      errors.push(`line ${i + 1}: only a logic, door, command-line-own, or process row may retire, not kind '${kind}'`);
    }
    const stayingTests = stayingRaw === NONE ? [] : splitEntries(stayingRaw);
    const plants = plantsRaw === NONE ? [] : splitEntries(plantsRaw);
    if (retired) {
      if (stayingTests.length === 0) errors.push(`line ${i + 1}: a retired row names its staying tests`);
      if (plants.length === 0) errors.push(`line ${i + 1}: a retired row names its plants`);
      if (kind === 'command-line-own' && !stayingTests.some((s) => s.startsWith('rust:base/crates/engine/tests/'))) {
        errors.push(`line ${i + 1}: a retired command-line-own row names a direct engine test under base/crates/engine/tests/ (rust: staying test)`);
      }
      if (kind === 'process' && !stayingTests.some((s) => s.startsWith('rust:base/crates/'))) {
        errors.push(`line ${i + 1}: a retired process row names a rust: staying test under base/crates/`);
      }
      if (kind === 'door' && door === 'data-program' && !stayingTests.some((s) => s.startsWith('rust:'))) {
        errors.push(`line ${i + 1}: a retired data-program door row names the record crate's in-process rust: wiring test`);
      }
    }
    for (const entry of stayingTests) {
      if (entry.startsWith('vitest:')) {
        if (!entry.slice(7).includes('::')) errors.push(`line ${i + 1}: staying test '${entry}' must be vitest:<file>::<full_title>`);
      } else if (entry.startsWith('rust:')) {
        if (!entry.slice(5).includes('::')) errors.push(`line ${i + 1}: staying test '${entry}' must be rust:<path>::<fn name>`);
      } else {
        errors.push(`line ${i + 1}: staying test '${entry}' starts with vitest: or rust:`);
      }
    }
    rows.push({ line: i + 1, family: fam, file, fullTitle, kind, door, disposition, ownerFamily, stayingTests, plants, stayingRaw, plantsRaw });
  }
  // a row repeated in all nine columns is a duplicate; two mixed assertion rows of one case that
  // carry the same kind, door, and disposition stay distinct by their staying tests and plants
  const seen = new Set<string>();
  for (let i = 0; i < rows.length; i += 1) {
    const r = rows[i]!;
    const dupKey = [r.family, r.file, r.fullTitle, r.kind, r.door, r.disposition, r.ownerFamily, r.stayingRaw, r.plantsRaw].join('\u0000');
    if (seen.has(dupKey)) errors.push(`line ${r.line}: duplicate row for ${r.file} :: ${r.fullTitle} (${r.kind}/${r.door}/${r.disposition})`);
    seen.add(dupKey);
    if (i > 0) {
      const p = rows[i - 1]!;
      const order = cmp(p.file, r.file) || cmp(p.fullTitle, r.fullTitle) || cmp(p.kind, r.kind) || cmp(p.door, r.door) || cmp(p.disposition, r.disposition);
      if (order > 0) errors.push(`line ${r.line}: rows must sort by file, full_title, kind, door, disposition (after line ${p.line})`);
    }
  }
  return { rows, errors };
};

// The one-owner convention across the eight family ledgers: all eight families are taken, so no
// shared row remains; every case belongs to exactly one family ledger, whose family column names
// the owner. A case may carry several rows inside that one ledger only when it is a mixed case
// split by assertion. Returns every violation, empty when the convention holds.
export const checkLedgerOwnership = (ledgerTexts: ReadonlyMap<string, string>): string[] => {
  const errors: string[] = [];
  const keyFamilies = new Map<string, Set<string>>();
  for (const [family, text] of ledgerTexts) {
    const { rows, errors: ledgerErrors } = parseLedger(text, family);
    if (ledgerErrors.length > 0) {
      errors.push(...ledgerErrors.map((e) => `${family}: ${e}`));
      continue;
    }
    for (const row of rows) {
      if (row.kind === 'shared') {
        errors.push(`ledger ${family} line ${row.line}: shared row ${row.file} :: ${row.fullTitle} remains although all eight families are taken; classify it in the owner family ledger ${row.ownerFamily}`);
      }
      const key = `${row.file} :: ${row.fullTitle}`;
      const families = keyFamilies.get(key) ?? new Set<string>();
      families.add(family);
      keyFamilies.set(key, families);
    }
  }
  for (const [key, families] of [...keyFamilies.entries()].sort()) {
    if (families.size > 1) {
      errors.push(`case ${key} appears in ${families.size} family ledgers (${[...families].sort().join(', ')}): one case has one owning family`);
    }
  }
  return errors;
};

export interface CheckOptions {
  readonly complete?: boolean;
  readonly root?: string;
  readonly siblingLedgers?: ReadonlyMap<string, string>;
}

export const checkLedger = (reportText: string, ledgerText: string, family: string, options: CheckOptions = {}): LedgerResult => {
  const root = options.root ?? ROOT;
  const errors: string[] = [];
  let tests: ReportTest[] = [];
  try {
    tests = parseReport(reportText);
  } catch (err) {
    errors.push(`report: ${(err as Error).message}`);
  }
  const { rows, errors: ledgerErrors } = parseLedger(ledgerText, family);
  errors.push(...ledgerErrors);

  const byKey = new Map<string, ReportTest[]>();
  const reportFiles = new Set<string>();
  for (const t of tests) {
    reportFiles.add(t.file);
    const key = `${t.file} :: ${t.fullTitle}`;
    const arr = byKey.get(key) ?? [];
    arr.push(t);
    byKey.set(key, arr);
  }
  const namedKeys = new Set<string>();
  for (const row of rows) {
    const key = `${row.file} :: ${row.fullTitle}`;
    namedKeys.add(key);
  }
  // A family-scoped report covers its own files; a case its report carries that belongs to
  // another family's ledger is named there, so --complete accepts it as owned elsewhere.
  const siblingKeys = new Set<string>();
  for (const [sibFamily, sibText] of options.siblingLedgers ?? new Map<string, string>()) {
    const parsed = parseLedger(sibText, sibFamily);
    if (parsed.errors.length > 0) continue;
    for (const row of parsed.rows) siblingKeys.add(`${row.file} :: ${row.fullTitle}`);
  }
  const group = new Map<string, LedgerRow[]>();
  for (const row of rows) {
    const key = `${row.file} :: ${row.fullTitle}`;
    const arr = group.get(key) ?? [];
    arr.push(row);
    group.set(key, arr);
  }
  for (const [key, groupRows] of group) {
    const present = byKey.get(key);
    const covered = groupRows.some((r) => reportFiles.has(r.file));
    if (covered) {
      const anyKept = groupRows.some((r) => r.disposition === 'kept');
      if (anyKept) {
        if (present === undefined) {
          errors.push(`ABSENT kept case ${key}`);
        } else if (present.some((t) => t.status !== 'passed')) {
          const statuses = [...new Set(present.map((t) => t.status))].join(',');
          errors.push(`NOT PASSED kept case ${key} (${statuses})`);
        }
      } else if (present !== undefined) {
        errors.push(`RETIRED case still present ${key}`);
      }
    }
    for (const row of groupRows) {
      for (const entry of row.stayingTests) {
        if (entry.startsWith('vitest:')) {
          const rest = entry.slice(7);
          const sep = rest.indexOf('::');
          const sFile = rest.slice(0, sep);
          const sTitle = rest.slice(sep + 2);
          if (!reportFiles.has(sFile)) continue;
          const sKey = `${sFile} :: ${sTitle}`;
          const sTests = byKey.get(sKey);
          if (sTests === undefined) errors.push(`ABSENT staying test ${sKey} (line ${row.line})`);
          else if (sTests.some((t) => t.status !== 'passed')) errors.push(`NOT PASSED staying test ${sKey} (line ${row.line})`);
        } else if (entry.startsWith('rust:')) {
          const rest = entry.slice(5);
          const sep = rest.indexOf('::');
          const sPath = rest.slice(0, sep);
          const fnName = rest.slice(sep + 2);
          const abs = join(root, sPath);
          if (!existsSync(abs)) {
            errors.push(`ABSENT staying rust test file ${sPath} (line ${row.line})`);
          } else {
            const name = fnName.split('::').pop() ?? fnName;
            const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
            if (!new RegExp(`fn\\s+${escaped}\\s*\\(`).test(readFileSync(abs, 'utf8'))) {
              errors.push(`ABSENT staying rust test ${sPath}::${name} (line ${row.line})`);
            }
          }
        }
      }
    }
  }
  if (options.complete) {
    for (const key of [...byKey.keys()].sort()) {
      if (!namedKeys.has(key) && !siblingKeys.has(key)) errors.push(`UNNAMED present case ${key}`);
    }
  }
  const kept = rows.filter((r) => r.disposition === 'kept').length;
  const retired = rows.filter((r) => r.disposition === 'retired').length;
  return { ok: errors.length === 0, errors, rows, kept, retired, reportTests: tests.length };
};

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

const main = (): void => {
  const args = process.argv.slice(2);
  const complete = args.includes('--complete');
  const positional = args.filter((a) => a !== '--complete');
  if (positional.length !== 2 || args.some((a) => a.startsWith('-') && a !== '--complete')) {
    process.stderr.write('usage: bun tests/support/check-ledger.ts <report.json> <ledger.tsv> [--complete]\n');
    process.exit(2);
  }
  const [reportPath, ledgerPath] = positional as [string, string];
  let reportText: string;
  let ledgerText: string;
  try {
    reportText = readFileSync(reportPath, 'utf8');
  } catch (err) {
    process.stderr.write(`check-ledger: cannot read report ${reportPath}: ${(err as Error).message}\n`);
    process.exit(2);
  }
  try {
    ledgerText = readFileSync(ledgerPath, 'utf8');
  } catch (err) {
    process.stderr.write(`check-ledger: cannot read ledger ${ledgerPath}: ${(err as Error).message}\n`);
    process.exit(2);
  }
  const family = basename(ledgerPath).replace(/\.tsv$/, '');
  const ledgerDir = dirname(resolve(ledgerPath));
  const siblings = new Map<string, string>();
  for (const f of FAMILIES) {
    if (f === family) continue;
    const p = join(ledgerDir, `${f}.tsv`);
    if (existsSync(p)) siblings.set(f, readFileSync(p, 'utf8'));
  }
  const result = checkLedger(reportText, ledgerText, family, { complete, siblingLedgers: siblings });
  const errors = [...result.errors];
  if (siblings.size === FAMILIES.length - 1) {
    const all = new Map<string, string>(siblings);
    all.set(family, ledgerText);
    errors.push(...checkLedgerOwnership(all));
  }
  if (errors.length > 0) {
    for (const e of errors) process.stderr.write(`${e}\n`);
    process.exit(1);
  }
  process.stdout.write(`ledger ${family}: ok (${result.kept} kept, ${result.retired} retired, ${result.reportTests} report tests)\n`);
};

if (isMain()) main();
