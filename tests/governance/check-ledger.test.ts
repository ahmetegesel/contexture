import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { checkLedger, escapeField, parseLedger, unescapeField } from '../support/check-ledger';

const CHECKER = join(ROOT, 'tests/support/check-ledger.ts');
const REPORT = join(ROOT, 'tests/ledger/fixtures/report.json');
const CLEAN = join(ROOT, 'tests/ledger/fixtures/task-verbs.tsv');
const CLI_OWN = join(ROOT, 'tests/ledger/fixtures/cli-own.tsv');

const report = (): string => readFileSync(REPORT, 'utf8');
const clean = (): string => readFileSync(CLEAN, 'utf8');
const cliOwn = (): string => readFileSync(CLI_OWN, 'utf8');
const CLI_OWN_STAY = 'rust:base/crates/engine/tests/command_line.rs::task_list_refuses_a_bogus_status_with_the_fixed_line_and_rc_one';

const runChecker = (reportPath: string, ledgerPath: string, complete = true): { status: number | null; stdout: string; stderr: string } => {
  const args = [CHECKER, reportPath, ledgerPath, ...(complete ? ['--complete'] : [])];
  const r = spawnSync('bun', args, { cwd: ROOT, encoding: 'utf8' });
  return { status: r.status, stdout: r.stdout, stderr: r.stderr };
};

const plant = (content: string): string => {
  const dir = sandbox('check-ledger-plant');
  const file = join(dir, 'task-verbs.tsv');
  writeFileSync(file, content);
  return file;
};

describe.concurrent('the outside-case ledger checker: staying present, retired absent, nothing unnamed', () => {
  it('reads the clean fixture green: every kept case present and passed, the retired case absent, every staying test present', () => {
    const r = checkLedger(report(), clean(), 'task-verbs', { complete: true });
    expect(r.errors).toEqual([]);
    expect(r.ok).toBe(true);
    expect(r.rows).toHaveLength(6);
    expect(r.kept).toBe(5);
    expect(r.retired).toBe(1);
    expect(r.reportTests).toBe(5);
    const cli = runChecker(REPORT, CLEAN);
    expect([cli.status, cli.stderr]).toEqual([0, '']);
    expect(cli.stdout).toContain('ledger task-verbs: ok (5 kept, 1 retired, 5 report tests)');
  });

  it('the planted missing row reads red: deleting a kept row leaves its report case unnamed', () => {
    const lines = clean().split('\n');
    const without = lines.filter((l) => !l.includes('the demo keeps the one command line door case for task add')).join('\n');
    expect(without).not.toBe(clean());
    const file = plant(without);
    const r = checkLedger(report(), without, 'task-verbs', { complete: true });
    expect(r.ok).toBe(false);
    expect(r.errors).toContain('UNNAMED present case tests/unit-verbs/demo.test.ts :: the demo keeps the one command line door case for task add');
    const cli = runChecker(REPORT, file);
    expect(cli.status).toBe(1);
    expect(cli.stderr).toContain('UNNAMED present case tests/unit-verbs/demo.test.ts :: the demo keeps the one command line door case for task add');
  });

  it('a kept case absent from the report reads red, naming the absent case', () => {
    const lines = clean().split('\n').filter((l) => !l.includes('the demo retired logic case')).join('\n');
    const keptAbsent = lines.replace(
      'the demo keeps the door-wide data program case\tdoor\tdata-program\tkept',
      'the demo absent kept case\tdoor\tdata-program\tkept',
    );
    const r = checkLedger(report(), keptAbsent, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.startsWith('ABSENT kept case tests/unit-verbs/demo.test.ts :: the demo absent kept case'))).toBe(true);
  });

  it('a retired case still present in the report reads red', () => {
    const content = clean()
      .replace(/^task-verbs\ttests\/unit-verbs\/demo\.test\.ts\tthe demo keeps the staying renderer golden\tcommand-line-own[^\n]*\n/m, '')
      .replace(
        'task-verbs\ttests/unit-verbs/demo.test.ts\tthe demo retired logic case\tlogic\tdata-program\tretired',
        'task-verbs\ttests/unit-verbs/demo.test.ts\tthe demo keeps the staying renderer golden\tlogic\tdata-program\tretired',
      );
    const r = checkLedger(report(), content, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors).toContain('RETIRED case still present tests/unit-verbs/demo.test.ts :: the demo keeps the staying renderer golden');
  });

  it('a staying test absent from the report reads red', () => {
    const content = clean().replace(
      'vitest:tests/unit-verbs/demo.test.ts::the demo keeps the staying renderer golden',
      'vitest:tests/unit-verbs/demo.test.ts::the demo absent staying golden',
    );
    const r = checkLedger(report(), content, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.startsWith('ABSENT staying test tests/unit-verbs/demo.test.ts :: the demo absent staying golden'))).toBe(true);
  });

  it('a retired data-program door row without a record-crate rust staying test reads red', () => {
    const content = clean()
      .replace(
        'the demo retired logic case\tlogic\tdata-program\tretired',
        'the demo retired logic case\tdoor\tdata-program\tretired',
      )
      .replace(
        'vitest:tests/unit-verbs/demo.test.ts::the demo keeps the staying renderer golden || rust:tests/ledger/fixtures/demo.rs::core_case',
        'vitest:tests/unit-verbs/demo.test.ts::the demo keeps the staying renderer golden',
      );
    const r = checkLedger(report(), content, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes('retired data-program door row names the record crate'))).toBe(true);
  });

  it('a shared row with a missing owner_family reads red', () => {
    const content = clean().replace(
      'the demo shared logic case\tshared\tdata-program\tkept\treading-verbs',
      'the demo shared logic case\tshared\tdata-program\tkept\t-',
    );
    const r = checkLedger(report(), content, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes('a shared row must name its owner_family'))).toBe(true);
  });

  it('a shared row with an invalid owner_family reads red', () => {
    const content = clean().replace(
      'the demo shared logic case\tshared\tdata-program\tkept\treading-verbs',
      'the demo shared logic case\tshared\tdata-program\tkept\tnot-a-family',
    );
    const r = checkLedger(report(), content, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes("owner_family 'not-a-family' is not one of the eight family slugs"))).toBe(true);
  });

  it('a non-shared row naming an owner_family reads red', () => {
    const content = clean().replace(
      'the demo record core case\tlogic\tdata-program\tkept\t-',
      'the demo record core case\tlogic\tdata-program\tkept\ttask-verbs',
    );
    const r = checkLedger(report(), content, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes("a non-shared row writes '-' for owner_family"))).toBe(true);
  });

  it('an unsorted ledger and a family mismatch read red', () => {
    const lines = clean().split('\n');
    const swapped = [lines[0], lines[3], lines[2], lines[1], lines[4], lines[5], lines[6], ''].join('\n');
    const r = checkLedger(report(), swapped, 'task-verbs', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes('rows must sort by file, full_title'))).toBe(true);
    const wrongFamily = clean().replace(/^task-verbs\t/m, 'other-family\t');
    const r2 = checkLedger(report(), wrongFamily, 'task-verbs', { complete: false });
    expect(r2.errors.some((e) => e.includes("does not equal the ledger file stem 'task-verbs'"))).toBe(true);
  });

  it('a retired command-line-own row with a direct engine rust staying test and a plant reads green', () => {
    const r = checkLedger(report(), cliOwn(), 'cli-own', { complete: true });
    expect(r.errors).toEqual([]);
    expect(r.ok).toBe(true);
    expect(r.rows).toHaveLength(6);
    expect(r.kept).toBe(5);
    expect(r.retired).toBe(1);
    const dir = sandbox('check-ledger-cli-own');
    const file = join(dir, 'cli-own.tsv');
    writeFileSync(file, cliOwn());
    const cli = runChecker(REPORT, file);
    expect([cli.status, cli.stderr]).toEqual([0, '']);
    expect(cli.stdout).toContain('ledger cli-own: ok (5 kept, 1 retired, 5 report tests)');
  });

  it('a retired command-line-own row with only a vitest staying test reads red', () => {
    const content = cliOwn().replace(
      CLI_OWN_STAY,
      'vitest:tests/unit-verbs/demo.test.ts::the demo keeps the staying renderer golden',
    );
    const r = checkLedger(report(), content, 'cli-own', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes('a retired command-line-own row names a direct engine test under base/crates/engine/tests/'))).toBe(true);
  });

  it('a retired command-line-own row with no plant reads red', () => {
    const content = cliOwn().replace(/\tcommand line: task\.rs list status canon plant demo-canon [^\n]*/m, '\t-');
    expect(content).not.toBe(cliOwn());
    const r = checkLedger(report(), content, 'cli-own', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes('a retired row names its plants'))).toBe(true);
  });

  it('a retired command-line-own row with a rust staying test outside base/crates/engine/tests reads red', () => {
    const content = cliOwn().replace(
      CLI_OWN_STAY,
      'rust:base/crates/ctx-core/tests/tasks.rs::list_filters_and_answers_items',
    );
    expect(content).not.toBe(cliOwn());
    const r = checkLedger(report(), content, 'cli-own', { complete: false });
    expect(r.ok).toBe(false);
    expect(r.errors.some((e) => e.includes('a retired command-line-own row names a direct engine test under base/crates/engine/tests/'))).toBe(true);
  });

  it('a retired setup or shared row reads red', () => {
    for (const kind of ['setup', 'shared']) {
      const owner = kind === 'shared' ? 'reading-verbs' : '-';
      const content = cliOwn().replace(
        'the demo keeps the staying renderer golden\tcommand-line-own\tcommand-line\tkept\t-\t-\t-',
        `the demo keeps the staying renderer golden\t${kind}\tcommand-line\tretired\t${owner}\t${CLI_OWN_STAY}\tplant:demo`,
      );
      expect(content).not.toBe(cliOwn());
      const r = checkLedger(report(), content, 'cli-own', { complete: false });
      expect(r.ok).toBe(false);
      expect(r.errors.some((e) => e.includes(`only a logic, door, command-line-own, or process row may retire, not kind '${kind}'`))).toBe(true);
    }
  });

  it('a retired process row with a rust staying test under base/crates reads green, and without one reads red', () => {
    const processRow = [
      'cli-own',
      'tests/unit-verbs/zz-absent-process.test.ts',
      'the demo retired process case',
      'process',
      'command-line',
      'retired',
      '-',
      'rust:base/crates/storage/tests/stop_points.rs::lock_pid_file_carries_the_handed_pid_value_while_the_lock_stands',
      'plant:demo process lock pid',
    ].join('\t');
    const content = cliOwn().replace(
      'cli-own\ttests/unit-verbs/demo.test.ts\tthe demo keeps the staying renderer golden\tcommand-line-own\tcommand-line\tkept\t-\t-\t-',
      processRow,
    );
    expect(content).not.toBe(cliOwn());
    const green = checkLedger(report(), content, 'cli-own', { complete: false });
    expect(green.errors).toEqual([]);
    expect(green.ok).toBe(true);
    const vitestOnly = content.replace(
      'rust:base/crates/storage/tests/stop_points.rs::lock_pid_file_carries_the_handed_pid_value_while_the_lock_stands',
      'vitest:tests/unit-verbs/demo.test.ts::the demo keeps the staying renderer golden',
    );
    const red = checkLedger(report(), vitestOnly, 'cli-own', { complete: false });
    expect(red.ok).toBe(false);
    expect(red.errors.some((e) => e.includes('a retired process row names a rust: staying test under base/crates/'))).toBe(true);
    const wrongTree = content.replace(
      'rust:base/crates/storage/tests/stop_points.rs::lock_pid_file_carries_the_handed_pid_value_while_the_lock_stands',
      'rust:tests/ledger/fixtures/demo.rs::core_case',
    );
    const redTree = checkLedger(report(), wrongTree, 'cli-own', { complete: false });
    expect(redTree.ok).toBe(false);
    expect(redTree.errors.some((e) => e.includes('a retired process row names a rust: staying test under base/crates/'))).toBe(true);
  });

  it('an exact duplicate row reads red, naming the duplicate', () => {
    const lines = clean().split('\n');
    const dup = [lines[0], lines[1], lines[1], ...lines.slice(2)].join('\n');
    const parsed = parseLedger(dup, 'task-verbs');
    expect(parsed.errors).toContain('line 3: duplicate row for tests/unit-record/demo.test.ts :: the demo record core case (logic/data-program/kept)');
    const file = plant(dup);
    const cli = runChecker(REPORT, file);
    expect(cli.status).toBe(1);
    expect(cli.stderr).toContain('duplicate row for tests/unit-record/demo.test.ts :: the demo record core case (logic/data-program/kept)');
  });

  it('two mixed same-case rows differing only in staying_tests and plants read green', () => {
    const lines = cliOwn().split('\n');
    const title = 'ctx unit demo: a retired command-line-own case';
    const idx = lines.findIndex((l) => l.includes(`\t${title}\t`));
    expect(idx).toBeGreaterThan(0);
    const first = lines[idx]!;
    const second = ['cli-own', 'tests/unit-verbs/demo.test.ts', title, 'command-line-own', 'command-line', 'retired', '-', 'rust:base/crates/engine/tests/command_line.rs::record_refuses_missing_what_and_lands_the_typed_flags', 'command line: task.rs record typed flags plant demo-mixed'].join('\t');
    const mixed = [...lines.slice(0, idx), first, second, ...lines.slice(idx + 1)].join('\n');
    const parsed = parseLedger(mixed, 'cli-own');
    expect(parsed.errors).toEqual([]);
    expect(parsed.rows.filter((r) => r.fullTitle === title)).toHaveLength(2);
    const r = checkLedger(report(), mixed, 'cli-own', { complete: true });
    expect(r.errors).toEqual([]);
    expect(r.ok).toBe(true);
    expect(r.rows).toHaveLength(7);
    expect(r.kept).toBe(5);
    expect(r.retired).toBe(2);
    const dir = sandbox('check-ledger-cli-own-mixed');
    const file = join(dir, 'cli-own.tsv');
    writeFileSync(file, mixed);
    const cli = runChecker(REPORT, file);
    expect([cli.status, cli.stderr]).toEqual([0, '']);
    expect(cli.stdout).toContain('ledger cli-own: ok (5 kept, 2 retired, 5 report tests)');
  });

  it('escapes backslash, tab, newline, and carriage return round trip, and an unknown escape refuses', () => {
    const value = 'a\\b\tc\nd\re';
    expect(unescapeField(escapeField(value))).toBe(value);
    expect(() => parseLedger('family\tfile\tfull_title\tkind\tdoor\tdisposition\towner_family\tstaying_tests\tplants\n', 'task-verbs')).not.toThrow();
    const bad = parseLedger(clean().replace('the demo record core case', 'the demo \\q case'), 'task-verbs');
    expect(bad.errors.some((e) => e.includes('an unknown escape'))).toBe(true);
  });
});
