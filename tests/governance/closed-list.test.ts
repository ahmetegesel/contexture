import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { censusOut } from '../support/case-census';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import {
  HEADER,
  KINDS,
  checkClosedList,
  countLine,
  escapeField,
  parseClosedList,
  scanClosedList,
  unescapeField,
} from '../support/closed-list';

const FIXTURE = join(ROOT, 'tests/ledger/fixtures/closed-list');
const TREE = join(FIXTURE, 'app');
const LEDGER_PATH = join(FIXTURE, 'app.tsv');
const REPORT_PATH = join(FIXTURE, 'app-report.json');
const WILDCARD_TREE = join(FIXTURE, 'wildcard');
const WILDCARD_LEDGER = join(FIXTURE, 'wildcard.tsv');
const WILDCARD_REPORT = join(FIXTURE, 'wildcard-report.json');
const WILDCARD_FILE = 'tests/unit-verbs/siblings.test.ts';
const CHECKER = join(ROOT, 'tests/support/closed-list.ts');

const ledger = (): string => readFileSync(LEDGER_PATH, 'utf8');
const report = (): string => readFileSync(REPORT_PATH, 'utf8');
const wildcardLedger = (): string => readFileSync(WILDCARD_LEDGER, 'utf8');
const wildcardReport = (): string => readFileSync(WILDCARD_REPORT, 'utf8');
const wildcardRow = (title: string, kind = 'logic'): string =>
  ['unit-verbs', WILDCARD_FILE, title, kind, 'the fixture case starts the built program so it needs a real run'].join('\t');

const run = (args: readonly string[]): { status: number | null; stdout: string; stderr: string } => {
  const r = spawnSync('bun', [CHECKER, ...args], { cwd: ROOT, encoding: 'utf8' });
  return { status: r.status, stdout: r.stdout, stderr: r.stderr };
};

const writeLedger = (text: string): string => {
  const dir = sandbox('closed-list-plant');
  const file = join(dir, 'closed-list.tsv');
  writeFileSync(file, text);
  return file;
};

const rowsOf = (text: string): string[] => text.split('\n').filter((l) => l !== '');

describe.concurrent('the closed list parser: the exact schema, escapes, kinds, projects, reasons, duplicates and order', () => {
  it('reads the clean fixture green and prints the count line', () => {
    const parsed = parseClosedList(ledger());
    expect(parsed.errors).toEqual([]);
    expect(parsed.rows).toHaveLength(18);
    const result = checkClosedList({ root: TREE, ledgerText: ledger() });
    expect(result.errors).toEqual([]);
    expect(result.ok).toBe(true);
    expect(result.startingCases).toBe(13);
    expect(result.hookStarts).toBe(2);
    expect(result.cargoStarts).toBe(3);
    expect(result.projects).toBe(4);
    expect(result.rows).toBe(18);
    expect(countLine(result)).toBe('closed list: ok (13 starting cases, 2 hook starts, 3 cargo starts, 4 projects, 18 rows)');
  });

  it('refuses a header that is not the exact five columns', () => {
    const wrong = ledger().replace(HEADER.join('\t'), 'project\tfile\ttitle\tkind\treason');
    const parsed = parseClosedList(wrong);
    expect(parsed.errors.some((e) => e.includes(`the header row must be exactly: ${HEADER.join('\t')}`))).toBe(true);
    expect(parseClosedList('').errors.some((e) => e.includes('the ledger is empty'))).toBe(true);
  });

  it('refuses an unknown project and accepts the extension project path', () => {
    const unknown = ledger().replace(/^cargo-ast-doc-graph\t/m, 'not-a-project\t');
    const errors = parseClosedList(unknown).errors;
    expect(errors.some((e) => e.startsWith("UNKNOWN project 'not-a-project'"))).toBe(true);
    const extRow = parseClosedList(ledger()).rows.find((r) => r.project === 'docs-discipline');
    expect(extRow?.file).toBe('extensions/docs-discipline/tests/unit/ext.test.ts');
    expect(parseClosedList(ledger()).errors).toEqual([]);
  });

  it('refuses a kind outside the six imported from check-ledger.ts', () => {
    expect(KINDS).toEqual(['logic', 'door', 'command-line-own', 'process', 'setup', 'shared']);
    const bad = ledger().replace('\tan_extension_cargo_start_runs_the_cli\tlogic\t', '\tan_extension_cargo_start_runs_the_cli\tnot-a-kind\t');
    const errors = parseClosedList(bad).errors;
    expect(errors.some((e) => e.startsWith("UNKNOWN kind 'not-a-kind'"))).toBe(true);
  });

  it('refuses an empty or placeholder reason', () => {
    const empty = ledger().replace('the fixture cargo test starts a built or placed product program', '');
    expect(parseClosedList(empty).errors.some((e) => e.startsWith('EMPTY reason'))).toBe(true);
    const dash = ledger().replace('the fixture cargo test starts a built or placed product program', '-');
    expect(parseClosedList(dash).errors.some((e) => e.startsWith('EMPTY reason'))).toBe(true);
    const tbd = ledger().replace('the fixture cargo test starts a built or placed product program', 'TBD');
    expect(parseClosedList(tbd).errors.some((e) => e.startsWith('EMPTY reason'))).toBe(true);
    const similar = ledger().replace('the fixture cargo test starts a built or placed product program', 'similar to another case');
    expect(parseClosedList(similar).errors.some((e) => e.startsWith('EMPTY reason'))).toBe(true);
  });

  it('refuses a duplicate row and unsorted rows', () => {
    const lines = rowsOf(ledger());
    const duplicated = [...lines.slice(0, 2), lines[1]!, ...lines.slice(2)].join('\n') + '\n';
    expect(parseClosedList(duplicated).errors.some((e) => e.startsWith('DUPLICATE row'))).toBe(true);
    const swapped = [lines[0], lines[1], lines[3], lines[2], ...lines.slice(4)].join('\n') + '\n';
    expect(parseClosedList(swapped).errors.some((e) => e.startsWith('UNSORTED rows'))).toBe(true);
  });

  it('round-trips escaped fields and refuses an unknown escape', () => {
    const value = 'a\\b\tc\nd\re';
    expect(unescapeField(escapeField(value))).toBe(value);
    const row = ['unit-verbs', 'tests/unit-verbs/cases.test.ts', 'a title\twith tab', 'logic', 'a reason with a \\ backslash'].map(escapeField).join('\t');
    const parsed = parseClosedList(`${HEADER.join('\t')}\n${row}\n`);
    expect(parsed.errors).toEqual([]);
    expect(parsed.rows[0]?.fullTitle).toBe('a title\twith tab');
    expect(parsed.rows[0]?.reason).toBe('a reason with a \\ backslash');
    const bad = parseClosedList(`${HEADER.join('\t')}\nunit-verbs\ttests/unit-verbs/cases.test.ts\ta \\q title\tlogic\ta reason\n`);
    expect(bad.errors.some((e) => e.includes('an unknown escape'))).toBe(true);
  });
});

describe.concurrent('the static scanner: direct calling, wrappers, callbacks, tables, hooks, cargo and host tools', () => {
  it('finds every starting declaration in the fixture tree and leaves the static and host-only cases out', () => {
    const scan = scanClosedList(TREE);
    expect(scan.projects).toEqual(['cargo-ast-doc-graph', 'cargo-base', 'docs-discipline', 'unit-verbs']);
    expect(scan.testFiles).toHaveLength(3);
    expect(scan.startingCases.map((c) => c.title)).toEqual([
      'an extension case starts the program',
      'a posix only suite starts under the posix wrapper',
      'starts under the case skip wrapper',
      'starts under the fixture only wrapper',
      'the fixture suite a for loop case for * starts',
      'the fixture suite a table case for * starts',
      'the fixture suite nested describe starts in a nested describe',
      'the fixture suite spawns a placed storage script directly',
      'the fixture suite spawns the built ctx directly',
      'the fixture suite starts inside a callback passed to a helper',
      'the fixture suite starts through a support wrapper',
      'the fixture suite starts through a unit helper',
      'the fixture suite starts through launch directly',
    ]);
    const titles = scan.startingCases.map((c) => c.title);
    expect(titles).not.toContain('the fixture suite a static case that starts nothing');
    expect(titles).not.toContain('the fixture suite a host only spawn starts nothing');
    expect(titles).not.toContain('a suite case that starts nothing');
    expect(titles).not.toContain('an extension static case starts nothing');
    expect(scan.startingCases.filter((c) => c.isTable).map((c) => c.title)).toEqual([
      'the fixture suite a for loop case for * starts',
      'the fixture suite a table case for * starts',
    ]);
  });

  it('finds the hook starts as file plus hook:<name>, and counts a file hook and a suite hook', () => {
    const scan = scanClosedList(TREE);
    expect(scan.hookStarts.map((h) => h.fullTitle)).toEqual(['hook:suite hooks', 'hook:tests/unit-verbs/hooks.test.ts']);
    expect(scan.hookStarts.every((h) => h.file === 'tests/unit-verbs/hooks.test.ts')).toBe(true);
  });

  it('finds the cargo #[test] functions that start a built or placed program and not the host-only one', () => {
    const scan = scanClosedList(TREE);
    expect(scan.cargoStarts.map((c) => `${c.file} :: ${c.fnName}`)).toEqual([
      'extensions/ast-doc-graph/rust/crates/graph-cli/tests/cli.rs :: an_extension_cargo_start_runs_the_cli',
      'base/crates/probe/tests/probe.rs :: a_cargo_start_uses_a_placed_script',
      'base/crates/probe/tests/probe.rs :: a_cargo_start_uses_the_built_ctx',
    ]);
  });

  it('reads the extension project path and titles as a vitest report spells them', () => {
    const scan = scanClosedList(TREE);
    const ext = scan.startingCases.find((c) => c.title === 'an extension case starts the program');
    expect(ext?.project).toBe('docs-discipline');
    expect(ext?.file).toBe('extensions/docs-discipline/tests/unit/ext.test.ts');
    const nested = scan.startingCases.find((c) => c.title.includes('nested describe'));
    expect(nested?.title).toBe('the fixture suite nested describe starts in a nested describe');
  });
});

describe.concurrent('the checker and its command line: red on every omission and illegal row, green on the clean fixture', () => {
  it('reads the clean fixture green through the command line, plain and with the report', () => {
    const plain = run([`--root=${TREE}`, `--ledger=${LEDGER_PATH}`]);
    expect([plain.status, plain.stderr]).toEqual([0, '']);
    expect(plain.stdout).toContain('closed list: ok (13 starting cases, 2 hook starts, 3 cargo starts, 4 projects, 18 rows)');
    const withReport = run([`--root=${TREE}`, `--ledger=${LEDGER_PATH}`, `--report=${REPORT_PATH}`]);
    expect([withReport.status, withReport.stderr]).toEqual([0, '']);
    expect(withReport.stdout).toContain('closed list: ok (15 starting cases, 2 hook starts, 3 cargo starts, 4 projects, 18 rows)');
    const reportCheck = checkClosedList({ root: TREE, ledgerText: ledger(), report: report() });
    expect(reportCheck.errors).toEqual([]);
    expect(reportCheck.startingCases).toBe(15);
  });

  it('reads an unnamed starting case or a planted row removal red and names it UNNAMED', () => {
    const removed = ledger().split('\n').filter((l) => !l.includes('the fixture suite starts through launch directly')).join('\n') + '\n';
    const result = checkClosedList({ root: TREE, ledgerText: removed });
    expect(result.ok).toBe(false);
    expect(result.errors).toEqual(['UNNAMED starting case tests/unit-verbs/cases.test.ts :: the fixture suite starts through launch directly']);
    const cli = run([`--root=${TREE}`, `--ledger=${writeLedger(removed)}`]);
    expect(cli.status).toBe(1);
    expect(cli.stdout).toBe('');
    expect(cli.stderr).toContain('UNNAMED starting case tests/unit-verbs/cases.test.ts :: the fixture suite starts through launch directly');
  });

  it('reads a planted starting case added to the tree with the clean ledger red UNNAMED', () => {
    const dir = sandbox('closed-list-tree');
    const tree = join(dir, 'app');
    cpSync(TREE, tree, { recursive: true });
    writeFileSync(
      join(tree, 'tests/unit-verbs/planted.test.ts'),
      "import { it } from 'vitest';\nimport { launch } from '../support/exec';\nit('a planted starting case', async () => { await launch('ctx', [], {}); });\n",
    );
    const result = checkClosedList({ root: tree, ledgerText: ledger() });
    expect(result.errors).toEqual(['UNNAMED starting case tests/unit-verbs/planted.test.ts :: a planted starting case']);
  });

  it('reads the report red on an expanded table row the ledger does not cover, and green without the report', () => {
    const partial = ledger().replace('the fixture suite a table case for * starts', 'the fixture suite a table case for alpha starts');
    expect(checkClosedList({ root: TREE, ledgerText: partial }).errors).toEqual([]);
    const result = checkClosedList({ root: TREE, ledgerText: partial, report: report() });
    expect(result.ok).toBe(false);
    expect(result.errors).toEqual(['UNNAMED starting case tests/unit-verbs/cases.test.ts :: the fixture suite a table case for beta starts (report)']);
  });

  it('accepts the expanded table rows in place of the wildcard rows, plain and with the report', () => {
    const rowFor = (title: string): string => `unit-verbs\ttests/unit-verbs/cases.test.ts\t${title}\tlogic\tthe fixture case starts the built program so it needs a real run`;
    const expanded = ledger()
      .split('\n')
      .flatMap((line) => {
        if (line.includes('\tthe fixture suite a for loop case for * starts\t')) {
          return [rowFor('the fixture suite a for loop case for one starts'), rowFor('the fixture suite a for loop case for two starts')];
        }
        if (line.includes('\tthe fixture suite a table case for * starts\t')) {
          return [rowFor('the fixture suite a table case for alpha starts'), rowFor('the fixture suite a table case for beta starts')];
        }
        return [line];
      })
      .join('\n');
    expect(parseClosedList(expanded).errors).toEqual([]);
    expect(checkClosedList({ root: TREE, ledgerText: expanded }).errors).toEqual([]);
    expect(checkClosedList({ root: TREE, ledgerText: expanded, report: report() }).errors).toEqual([]);
  });

  it('never lets a starting wildcard claim a non-starting sibling title that shares its prefix', () => {
    const scan = scanClosedList(WILDCARD_TREE);
    expect(scan.projects).toEqual(['unit-verbs']);
    expect(scan.testFiles).toEqual([WILDCARD_FILE]);
    expect(scan.startingCases.map((c) => c.title)).toEqual([
      'a shared prefix [r7] *',
      'a shared prefix [r7] a pair reads red when its filter is not staged',
    ]);
    const plain = checkClosedList({ root: WILDCARD_TREE, ledgerText: wildcardLedger() });
    expect(plain.errors).toEqual([]);
    expect(plain.startingCases).toBe(2);
    const withReport = checkClosedList({ root: WILDCARD_TREE, ledgerText: wildcardLedger(), report: wildcardReport() });
    expect(withReport.errors).toEqual([]);
    expect(withReport.ok).toBe(true);
    expect(withReport.startingCases).toBe(3);
    expect(countLine(withReport)).toBe('closed list: ok (3 starting cases, 0 hook starts, 0 cargo starts, 1 projects, 2 rows)');
    const cli = run([`--root=${WILDCARD_TREE}`, `--ledger=${WILDCARD_LEDGER}`, `--report=${WILDCARD_REPORT}`]);
    expect([cli.status, cli.stderr]).toEqual([0, '']);
    expect(cli.stdout).toContain('closed list: ok (3 starting cases, 0 hook starts, 0 cargo starts, 1 projects, 2 rows)');
  });

  it('accepts the exact expanded rows of the wildcard plant with the report', () => {
    const exact = [
      HEADER.join('\t'),
      wildcardRow('a shared prefix [r7] a pair reads red when its filter is not staged', 'door'),
      wildcardRow('a shared prefix [r7] cargo-test'),
      wildcardRow('a shared prefix [r7] go-test'),
    ].join('\n') + '\n';
    expect(parseClosedList(exact).errors).toEqual([]);
    expect(checkClosedList({ root: WILDCARD_TREE, ledgerText: exact }).errors).toEqual([]);
    const withReport = checkClosedList({ root: WILDCARD_TREE, ledgerText: exact, report: wildcardReport() });
    expect(withReport.errors).toEqual([]);
    expect(withReport.startingCases).toBe(3);
  });

  it('reads the wildcard plant red on a missing starting row when the report names an unnamed expansion', () => {
    const partial = [
      HEADER.join('\t'),
      wildcardRow('a shared prefix [r7] a pair reads red when its filter is not staged', 'door'),
      wildcardRow('a shared prefix [r7] cargo-test'),
    ].join('\n') + '\n';
    expect(parseClosedList(partial).errors).toEqual([]);
    expect(checkClosedList({ root: WILDCARD_TREE, ledgerText: partial }).errors).toEqual([]);
    const result = checkClosedList({ root: WILDCARD_TREE, ledgerText: partial, report: wildcardReport() });
    expect(result.ok).toBe(false);
    expect(result.errors).toEqual(['UNNAMED starting case tests/unit-verbs/siblings.test.ts :: a shared prefix [r7] go-test (report)']);
  });

  it('reads a stale row red', () => {
    const stale = ledger().trimEnd() + '\nunit-verbs\ttests/unit-verbs/hooks.test.ts\thook:zzz absent hook\tsetup\tthe hook names no current hook start\n';
    const result = checkClosedList({ root: TREE, ledgerText: stale });
    expect(result.ok).toBe(false);
    expect(result.errors).toEqual(['STALE row tests/unit-verbs/hooks.test.ts :: hook:zzz absent hook (line 20)']);
  });

  it('reads a hook start without a row red', () => {
    const missing = ledger().split('\n').filter((l) => !l.includes('\thook:suite hooks\t')).join('\n') + '\n';
    const result = checkClosedList({ root: TREE, ledgerText: missing });
    expect(result.ok).toBe(false);
    expect(result.errors).toEqual(['UNNAMED hook start tests/unit-verbs/hooks.test.ts :: hook:suite hooks (no row)']);
  });

  it('reads a cargo start without a row red and an absent rust fn red', () => {
    const missing = ledger().split('\n').filter((l) => !l.includes('\ta_cargo_start_uses_the_built_ctx\t')).join('\n') + '\n';
    const result = checkClosedList({ root: TREE, ledgerText: missing });
    expect(result.errors).toEqual(['UNNAMED cargo start base/crates/probe/tests/probe.rs :: a_cargo_start_uses_the_built_ctx (no row)']);
    const absent = ledger().replace(
      'cargo-base\tbase/crates/probe/tests/probe.rs\ta_cargo_start_uses_the_built_ctx\tlogic\tthe fixture cargo test starts a built or placed product program',
      'cargo-base\tbase/crates/probe/tests/probe.rs\ta_cargo_start_uses_the_built_ctx\tlogic\tthe fixture cargo test starts a built or placed product program\ncargo-base\tbase/crates/probe/tests/probe.rs\tzz_missing_fn\tlogic\tthe fixture cargo test starts a built or placed product program',
    );
    const r2 = checkClosedList({ root: TREE, ledgerText: absent });
    expect(r2.ok).toBe(false);
    expect(r2.errors.some((e) => e.startsWith('ABSENT rust fn base/crates/probe/tests/probe.rs :: zz_missing_fn'))).toBe(true);
  });

  it('reads a planted unknown kind, empty reason, duplicate row, unsorted rows and unknown project red through the checker', () => {
    const badKind = ledger().replace('\tan_extension_cargo_start_runs_the_cli\tlogic\t', '\tan_extension_cargo_start_runs_the_cli\tnot-a-kind\t');
    expect(checkClosedList({ root: TREE, ledgerText: badKind }).errors.some((e) => e.startsWith("UNKNOWN kind 'not-a-kind'"))).toBe(true);
    const badReason = ledger().replace('the fixture cargo test starts a built or placed product program', '-');
    expect(checkClosedList({ root: TREE, ledgerText: badReason }).errors.some((e) => e.startsWith('EMPTY reason'))).toBe(true);
    const lines = rowsOf(ledger());
    const duplicated = [...lines.slice(0, 2), lines[1]!, ...lines.slice(2)].join('\n') + '\n';
    expect(checkClosedList({ root: TREE, ledgerText: duplicated }).errors.some((e) => e.startsWith('DUPLICATE row'))).toBe(true);
    const swapped = [lines[0], lines[1], lines[3], lines[2], ...lines.slice(4)].join('\n') + '\n';
    expect(checkClosedList({ root: TREE, ledgerText: swapped }).errors.some((e) => e.startsWith('UNSORTED rows'))).toBe(true);
    const badProject = ledger().replace(/^cargo-ast-doc-graph\t/m, 'not-a-project\t');
    expect(checkClosedList({ root: TREE, ledgerText: badProject }).errors.some((e) => e.startsWith("UNKNOWN project 'not-a-project'"))).toBe(true);
  });

  it('exits 2 on a usage or read failure', () => {
    expect(run(['--bogus']).status).toBe(2);
    expect(run([`--root=${TREE}`, join(FIXTURE, 'no-such-ledger.tsv')]).status).toBe(2);
    expect(run([`--root=${TREE}`, `--ledger=${LEDGER_PATH}`, join(FIXTURE, 'no-such-report.json')]).status).toBe(2);
    expect(run([`--root=${TREE}`, `--ledger=${writeLedger(ledger())}`, `--report=${writeLedger('{ not json')}`]).status).toBe(2);
  });

  it('matches a describe.each wildcard hook start against an expanded ledger row and a wildcard row alike', () => {
    const dir = sandbox('closed-list-table-hook');
    const file = 'tests/unit-verbs/table-hook.test.ts';
    mkdirSync(join(dir, 'tests/unit-verbs'), { recursive: true });
    writeFileSync(
      join(dir, file),
      "import { beforeAll, describe } from 'vitest';\n" +
        "describe.each([['posix']])('a table hook on %s', () => {\n" +
        "  beforeAll(async () => { await launch('ctx', [], {}); });\n" +
        '});\n',
    );
    const row = (title: string): string => ['unit-verbs', file, title, 'setup', 'the table hook starts the built program before its suite runs'].join('\t');
    const expanded = `${HEADER.join('\t')}\n${row('hook:a table hook on posix')}\n`;
    expect(checkClosedList({ root: dir, ledgerText: expanded }).errors).toEqual([]);
    const wildcard = `${HEADER.join('\t')}\n${row('hook:a table hook on *')}\n`;
    expect(checkClosedList({ root: dir, ledgerText: wildcard }).errors).toEqual([]);
    const wrong = `${HEADER.join('\t')}\n${row('hook:other')}\n`;
    expect(checkClosedList({ root: dir, ledgerText: wrong }).errors).toEqual([
      'UNNAMED hook start tests/unit-verbs/table-hook.test.ts :: hook:a table hook on * (no row)',
      'STALE row tests/unit-verbs/table-hook.test.ts :: hook:other (line 2)',
    ]);
    const wildcardRowForExactHook = ledger().replace('\thook:suite hooks\t', '\thook:suite*\t');
    expect(checkClosedList({ root: TREE, ledgerText: wildcardRowForExactHook }).errors).toEqual([]);
  });
});

describe.concurrent('the case census runner guard: any lane path under .contexture/tmp is accepted and anything outside refused', () => {
  it('accepts a named or environment folder under .contexture/tmp and refuses one outside it', () => {
    const lane = censusOut('.contexture/tmp/closed-list-scanner-fixes/census', undefined, 'stamp');
    expect(lane.error).toBeUndefined();
    expect(lane.dir).toBe(join(ROOT, '.contexture/tmp/closed-list-scanner-fixes/census'));
    const env = censusOut(undefined, '.contexture/tmp/another-lane/run', 'stamp');
    expect(env.error).toBeUndefined();
    expect(env.dir).toBe(join(ROOT, '.contexture/tmp/another-lane/run'));
    const fallback = censusOut(undefined, undefined, 'stamp');
    expect(fallback.error).toBeUndefined();
    expect(fallback.dir).toBe(join(ROOT, '.contexture/tmp/closed-list-instrument/census/run-stamp'));
    for (const bad of ['.contexture/outside', 'tests/scratch', '.contexture/tmp/../escape']) {
      const refused = censusOut(bad, undefined, 'stamp');
      expect(refused.dir, bad).toBeUndefined();
      expect(refused.error, bad).toBe('the census scratch must stay under .contexture/tmp');
    }
    expect(censusOut(undefined, '.contexture/tmp/../escape', 'stamp').error).toBe('the census scratch must stay under .contexture/tmp');
  });
});

describe.concurrent('the live tree: the real ledger names every starting case of this checkout', () => {
  it('reads the worktree green through the checker and the command line, its counts derived from the ledger and the scanner', () => {
    const ledgerText = readFileSync(join(ROOT, 'tests/ledger/closed-list.tsv'), 'utf8');
    const parsed = parseClosedList(ledgerText);
    expect(parsed.errors).toEqual([]);
    const scan = scanClosedList(ROOT);
    const result = checkClosedList({ root: ROOT, ledgerText });
    expect(result.errors).toEqual([]);
    expect(result.ok).toBe(true);
    expect(result.startingCases).toBe(scan.startingCases.length);
    expect(result.hookStarts).toBe(scan.hookStarts.length);
    expect(result.cargoStarts).toBe(scan.cargoStarts.length);
    expect(result.projects).toBe(scan.projects.length);
    expect(result.rows).toBe(parsed.rows.length);
    const line = `closed list: ok (${result.startingCases} starting cases, ${result.hookStarts} hook starts, ${result.cargoStarts} cargo starts, ${result.projects} projects, ${result.rows} rows)`;
    expect(countLine(result)).toBe(line);
    const cli = run([]);
    expect(cli.status).toBe(0);
    expect(cli.stderr).toBe('');
    expect(cli.stdout).toBe(`${line}\n`);
  });
});
