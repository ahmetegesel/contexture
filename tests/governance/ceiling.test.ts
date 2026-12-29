import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FAST_PROJECTS, HEAVY } from '../sets';
import { ALL, HEADER, METRICS, SETS, ceilingErrors, checkCeiling, countLoggedRun, lowerCeiling, parseCeiling, setProjects } from '../support/ceiling';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';

const FIXTURE = join(ROOT, 'tests/ledger/fixtures/ceiling');
const CHECKER = join(ROOT, 'tests/support/ceiling.ts');
const FIXTURE_CEILING = join(FIXTURE, 'ceiling.tsv');
const FIXTURE_CURRENT = join(FIXTURE, 'closed-list-current.tsv');
const FIXTURE_BEFORE = join(FIXTURE, 'closed-list-before.tsv');
const fixture = (name: string): string => readFileSync(join(FIXTURE, name), 'utf8');
const ceilingText = (): string => fixture('ceiling.tsv');
const closedCurrent = (): string => fixture('closed-list-current.tsv');
const closedBefore = (): string => fixture('closed-list-before.tsv');

const writeLog = (label: string, workerLines: string, wall?: string): string => {
  const dir = sandbox(label);
  writeFileSync(join(dir, 'worker-1.jsonl'), workerLines);
  if (wall !== undefined) writeFileSync(join(dir, 'wall.txt'), wall);
  return dir;
};
const fixtureLog = (label: string, worker: string, wall?: string): string => writeLog(label, fixture(worker), wall);

const runCli = (args: readonly string[]): { status: number | null; stdout: string; stderr: string } => {
  const r = spawnSync('bun', [CHECKER, ...args], { cwd: ROOT, encoding: 'utf8' });
  return { status: r.status, stdout: r.stdout, stderr: r.stderr };
};

// git discovery is stopped at the scratch folder's parent, so the checker sees no history and
// falls back to naming every current row of the over-ceiling projects with its notice
const runCliNoGit = (args: readonly string[]): { status: number | null; stdout: string; stderr: string } => {
  const dir = sandbox('ceiling-no-git');
  const r = spawnSync('bun', [CHECKER, ...args], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, GIT_CEILING_DIRECTORIES: dirname(dir) },
  });
  return { status: r.status, stdout: r.stdout, stderr: r.stderr };
};

const checkArgs = (logDir: string, extra: readonly string[] = []): string[] => [
  '--check',
  '--set=everyday',
  `--log=${logDir}`,
  `--ceiling-file=${FIXTURE_CEILING}`,
  `--closed-list=${FIXTURE_CURRENT}`,
  ...extra,
];

const rowLine = (text: string, set: string, project: string, metric: string): string =>
  text.split('\n').find((l) => l.startsWith(`${set}\t${project}\t${metric}\t`)) ?? '';

const replaceRow = (
  text: string,
  set: string,
  project: string,
  metric: string,
  lowest: string,
  ceiling: string,
  reason: string,
): string =>
  text
    .split('\n')
    .map((l) => (l.startsWith(`${set}\t${project}\t${metric}\t`) ? [set, project, metric, lowest, ceiling, reason].join('\t') : l))
    .join('\n');

const checkFixture = (
  logDir: string,
  extra: Partial<Parameters<typeof checkCeiling>[0]> = {},
): ReturnType<typeof checkCeiling> =>
  checkCeiling({
    ceilingText: ceilingText(),
    set: 'everyday',
    logDir,
    closedListText: closedCurrent(),
    previousClosedListText: closedBefore(),
    previousLabel: 'fixture before',
    ...extra,
  });

describe.concurrent('the live ceiling table validates and covers both sets', () => {
  const live = (): string => readFileSync(join(ROOT, 'tests/ledger/ceiling.tsv'), 'utf8');

  it('the tracked ceiling.tsv parses clean, has 69 rows, and covers (all) and every project of fast and heavy in three metrics', () => {
    const parsed = parseCeiling(live());
    expect(parsed.errors).toEqual([]);
    expect(parsed.header).toEqual([...HEADER]);
    expect(parsed.rows).toHaveLength(69);
    expect(setProjects('everyday')).toEqual([...FAST_PROJECTS].sort());
    expect(setProjects('release')).toEqual([...new Set(HEAVY.map((e) => e.project))].sort());
    for (const set of SETS) {
      for (const project of [ALL, ...setProjects(set)]) {
        for (const metric of METRICS) {
          const row = parsed.rows.find((r) => r.set === set && r.project === project && r.metric === metric);
          expect(row, `${set} ${project} ${metric}`).toBeDefined();
          if (row !== undefined) {
            expect(row.lowest).toBeGreaterThanOrEqual(0);
            expect(row.ceiling).toBeGreaterThanOrEqual(row.lowest);
            expect(row.reason).toBe(row.ceiling === row.lowest ? '-' : row.reason);
            if (row.ceiling > row.lowest) expect(row.reason).not.toBe('-');
          }
        }
      }
    }
  });

  it('the sum of the project rows equals the (all) row for each set and metric, in lowest and in ceiling', () => {
    for (const text of [live(), ceilingText()]) {
      const parsed = parseCeiling(text);
      for (const set of SETS) {
        for (const metric of METRICS) {
          const all = parsed.rows.find((r) => r.set === set && r.project === ALL && r.metric === metric);
          const projects = parsed.rows.filter((r) => r.set === set && r.project !== ALL && r.metric === metric);
          expect(projects.reduce((n, r) => n + r.lowest, 0), `${set} ${metric} lowest`).toBe(all?.lowest);
          expect(projects.reduce((n, r) => n + r.ceiling, 0), `${set} ${metric} ceiling`).toBe(all?.ceiling);
        }
      }
    }
  });

  it('the fixture ceiling validates clean', () => {
    expect(ceilingErrors(ceilingText())).toEqual([]);
  });

  it('the ledger README two-bases paragraph figures equal the live table', () => {
    const readme = readFileSync(join(ROOT, 'tests/ledger/README.md'), 'utf8').replace(/\s+/g, ' ');
    const parsed = parseCeiling(live());
    const m =
      /At closing task five the ceiling was based again on the merged tree of closing task one at head 9b2de1ba from the fresh logged fast and heavy runs: (\d+) rows, (\d+) floor-locked \(lowest=ceiling=measured, reason `-`\), (\d+) headroom rows, everyday \(all\) product_calls (\d+)\/(\d+), storage_calls (\d+)\/(\d+), child_starts (\d+)\/(\d+), release \(all\) product_calls (\d+)\/(\d+), storage_calls (\d+)\/(\d+), child_starts (\d+)\/(\d+); headroom rows: ([^;]+); each project/.exec(
        readme,
      );
    expect(m, 'the README two-bases paragraph shape').not.toBeNull();
    const groups = m!.slice(1);
    const rowsCount = Number(groups[0]);
    const floorLocked = Number(groups[1]);
    const headroomCount = Number(groups[2]);
    expect(parsed.rows).toHaveLength(rowsCount);
    expect(parsed.rows.filter((r) => r.ceiling === r.lowest)).toHaveLength(floorLocked);
    expect(parsed.rows.filter((r) => r.ceiling > r.lowest)).toHaveLength(headroomCount);
    const cell = (set: string, project: string, metric: string): [number, number] => {
      const row = parsed.rows.find((r) => r.set === set && r.project === project && r.metric === metric);
      expect(row, `${set} ${project} ${metric}`).toBeDefined();
      return [row!.lowest, row!.ceiling];
    };
    const metrics = ['product_calls', 'storage_calls', 'child_starts'] as const;
    for (const set of ['everyday', 'release'] as const) {
      for (let i = 0; i < metrics.length; i += 1) {
        const [lowest, ceiling] = cell(set, ALL, metrics[i]!);
        expect([Number(groups[3 + (set === 'release' ? 6 : 0) + i * 2]), Number(groups[3 + (set === 'release' ? 6 : 0) + i * 2 + 1])], `README ${set} (all) ${metrics[i]}`).toEqual([
          lowest,
          ceiling,
        ]);
      }
    }
    const listed = new Map<string, [number, number]>();
    for (const item of groups[15]!.split(',').map((s) => s.trim())) {
      const hit = /^(everyday|release) (\(all\)|[a-z0-9-]+) (product_calls|storage_calls|child_starts) (\d+)\/(\d+)$/.exec(item);
      expect(hit, item).not.toBeNull();
      listed.set(`${hit![1]}\u0000${hit![2]}\u0000${hit![3]}`, [Number(hit![4]), Number(hit![5])]);
    }
    const headroom = parsed.rows.filter((r) => r.ceiling > r.lowest);
    expect(listed.size).toBe(headroom.length);
    for (const row of headroom) {
      expect(listed.get(`${row.set}\u0000${row.project}\u0000${row.metric}`), `${row.set} ${row.project} ${row.metric}`).toEqual([
        row.lowest,
        row.ceiling,
      ]);
    }
  });
});

describe.concurrent('plant 1: a case that adds starts reads red naming project, metric and the new closed-list case', () => {
  it('control at ceiling reads green and prints the ceiling line and wall time', () => {
    const log = fixtureLog('ceiling-control', 'worker-at-ceiling.jsonl');
    const control = checkFixture(log, { wallText: fixture('wall.txt') });
    expect(control.exitCode).toBe(0);
    expect(control.stderr).toBe('');
    expect(control.stdout).toBe(
      'ceiling: ok (everyday: 4 product calls, 2 storage calls, 3 child starts, 3 files; within 69 row ceilings)\n' +
        'time: 176.55 s (printed, gates nothing)\n',
    );
    expect(control.summary).toBe('ceiling: ok (everyday: 4 product calls, 2 storage calls, 3 child starts, 3 files; within 69 row ceilings)');
    expect(control.timeLine).toBe('time: 176.55 s (printed, gates nothing)');
    const noWall = checkFixture(log);
    expect(noWall.exitCode).toBe(0);
    expect(noWall.stdout).not.toContain('time:');
    expect(noWall.timeLine).toBeNull();
  });

  it('an added start reads red with one ABOVE ceiling line naming project and metric and the NEW closed-list case', () => {
    const log = fixtureLog('ceiling-added', 'worker-added-start.jsonl');
    const added = checkFixture(log);
    expect(added.exitCode).toBe(1);
    expect(added.stdout).toBe('');
    expect(added.above).toEqual([
      'ABOVE ceiling: everyday (all) product_calls 5 > 4',
      'ABOVE ceiling: everyday governance product_calls 3 > 2',
    ]);
    expect(added.newCases).toEqual([
      'NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case',
    ]);
    expect(added.stderr).toBe(
      'ABOVE ceiling: everyday (all) product_calls 5 > 4\n' +
        'ABOVE ceiling: everyday governance product_calls 3 > 2\n' +
        'closed-list snapshot: fixture before (3 rows)\n' +
        'NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case\n',
    );
  });

  it('a storage-only over-ceiling log reads red naming storage_calls and no product_calls', () => {
    const log = fixtureLog('ceiling-storage-over', 'worker-storage-over.jsonl');
    const over = checkFixture(log);
    expect(over.exitCode).toBe(1);
    expect(over.above).toEqual([
      'ABOVE ceiling: everyday (all) storage_calls 3 > 2',
      'ABOVE ceiling: everyday governance storage_calls 2 > 1',
    ]);
    expect(over.above.join('\n')).not.toContain('product_calls');
    expect(over.newCases).toEqual([
      'NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case',
    ]);
  });

  it('a child-only over-ceiling log reads red naming child_starts and no product_calls or storage_calls', () => {
    const log = fixtureLog('ceiling-child-over', 'worker-child-over.jsonl');
    const over = checkFixture(log);
    expect(over.exitCode).toBe(1);
    expect(over.stdout).toBe('');
    expect(over.above).toEqual([
      'ABOVE ceiling: everyday (all) child_starts 4 > 3',
      'ABOVE ceiling: everyday governance child_starts 2 > 1',
    ]);
    expect(over.above.join('\n')).not.toContain('product_calls');
    expect(over.above.join('\n')).not.toContain('storage_calls');
    expect(over.newCases).toEqual([
      'NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case',
    ]);
    expect(over.stderr).toBe(
      'ABOVE ceiling: everyday (all) child_starts 4 > 3\n' +
        'ABOVE ceiling: everyday governance child_starts 2 > 1\n' +
        'closed-list snapshot: fixture before (3 rows)\n' +
        'NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case\n',
    );
  });

  it('child starts count on every call line regardless of storage, and a bad children field is a malformed log', () => {
    const nullStorage = writeLog(
      'ceiling-children-null',
      '{"kind":"call","file":"tests/governance/one.test.ts","storage":null,"children":2}\n',
    );
    const run = countLoggedRun(nullStorage, 'everyday');
    expect(run.errors).toEqual([]);
    expect(run.calls).toBe(1);
    expect(run.totals.product_calls).toBe(1);
    expect(run.totals.storage_calls).toBe(0);
    expect(run.totals.null_storage).toBe(1);
    expect(run.totals.child_starts).toBe(2);
    expect(run.projects.governance?.child_starts).toBe(2);
    for (const [label, line] of [
      ['missing', '{"kind":"call","file":"tests/governance/one.test.ts","storage":[]}'],
      ['negative', '{"kind":"call","file":"tests/governance/one.test.ts","storage":[],"children":-1}'],
      ['fraction', '{"kind":"call","file":"tests/governance/one.test.ts","storage":[],"children":1.5}'],
      ['string', '{"kind":"call","file":"tests/governance/one.test.ts","storage":[],"children":"2"}'],
    ] as const) {
      const dir = writeLog(`ceiling-children-${label}`, `${line}\n`);
      const bad = countLoggedRun(dir, 'everyday');
      expect(bad.errors, label).toEqual([
        'worker-1.jsonl:1: malformed JSONL (call line children must be a non-negative integer)',
      ]);
      expect(bad.calls, label).toBe(0);
      const cli = runCli(checkArgs(dir, [`--previous-closed-list=${FIXTURE_BEFORE}`]));
      expect(cli.status, label).toBe(1);
      expect(cli.stderr, label).toContain('worker-1.jsonl:1: malformed JSONL (call line children must be a non-negative integer)');
    }
  });

  it('when only (all) is over, every project of the set is diffed for new closed-list cases', () => {
    const log = fixtureLog('ceiling-all-only', 'worker-at-ceiling.jsonl');
    const onlyAllOver = ceilingText().replace(rowLine(ceilingText(), 'everyday', ALL, 'product_calls'), 'everyday\t(all)\tproduct_calls\t3\t3\t-');
    expect(onlyAllOver).not.toBe(ceilingText());
    const result = checkFixture(log, { ceilingText: onlyAllOver });
    expect(result.exitCode).toBe(1);
    expect(result.above).toEqual(['ABOVE ceiling: everyday (all) product_calls 4 > 3']);
    expect(result.newCases).toEqual([
      'NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case',
    ]);
    const fallback = checkFixture(log, { ceilingText: onlyAllOver, previousClosedListText: undefined });
    expect(fallback.exitCode).toBe(1);
    expect(fallback.stderr).toContain('CLOSED-LIST snapshot unavailable');
    expect(fallback.newCases).toHaveLength(4);
    expect(fallback.newCases.join('\n')).toContain('NEW closed-list case: governance tests/governance/one.test.ts :: the governance old starting case');
    expect(fallback.newCases.join('\n')).toContain('NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case');
  });

  it('the command line reads the control green and the added and storage-over logs red', () => {
    const control = runCli(checkArgs(fixtureLog('ceiling-cli-control', 'worker-at-ceiling.jsonl', fixture('wall.txt')), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect([control.status, control.stderr]).toEqual([0, '']);
    expect(control.stdout).toContain('ceiling: ok (everyday: 4 product calls, 2 storage calls, 3 child starts, 3 files; within 69 row ceilings)');
    expect(control.stdout).toContain('time: 176.55 s (printed, gates nothing)');
    const added = runCli(checkArgs(fixtureLog('ceiling-cli-added', 'worker-added-start.jsonl'), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(added.status).toBe(1);
    expect(added.stdout).toBe('');
    expect(added.stderr).toContain('ABOVE ceiling: everyday governance product_calls 3 > 2');
    expect(added.stderr).toContain('NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case');
    const over = runCli(checkArgs(fixtureLog('ceiling-cli-storage', 'worker-storage-over.jsonl'), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(over.status).toBe(1);
    expect(over.stderr).toContain('ABOVE ceiling: everyday governance storage_calls 2 > 1');
  });
});

describe.concurrent('plant 2: a raise above lowest needs a reason; a ceiling below lowest is refused; --lower lowers and never raises', () => {
  it('a raise above lowest is refused without a sentence, for empty, dash and every placeholder', () => {
    for (const reason of ['', '-', 'TBD', 'todo', 'n/a', 'none', 'similar to another ceiling', 'as appropriate']) {
      const broken = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '2', '5', reason);
      expect(broken).not.toBe(ceilingText());
      const errors = ceilingErrors(broken);
      expect(
        errors.some((e) => e.startsWith('RAISE without reason: everyday governance product_calls 2 to 5 (line ')),
        `reason '${reason}'`,
      ).toBe(true);
    }
  });

  it('the same row with a sentence validates green', () => {
    const raised = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '2', '5', 'a new governance case starts the program until it is retired');
    expect(ceilingErrors(raised)).toEqual([]);
    const parsed = parseCeiling(raised);
    const row = parsed.rows.find((r) => r.set === 'everyday' && r.project === 'governance' && r.metric === 'product_calls');
    expect(row?.lowest).toBe(2);
    expect(row?.ceiling).toBe(5);
    expect(row?.reason).toBe('a new governance case starts the program until it is retired');
  });

  it('a ceiling below lowest is refused, and a floor-locked row must carry the dash reason', () => {
    const below = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '5', '2', 'a sentence cannot make a ceiling below its floor stand');
    expect(ceilingErrors(below).some((e) => e.startsWith('line ') && e.endsWith(': ceiling 2 is below lowest 5 (everyday governance product_calls)'))).toBe(true);
    const wrongDash = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '2', '2', 'a sentence on a row whose ceiling equals its floor');
    expect(ceilingErrors(wrongDash).some((e) => e.startsWith('line ') && e.endsWith(": reason must be '-' when ceiling equals lowest (everyday governance product_calls)"))).toBe(true);
  });

  it('the static schema refuses unknown set, project and metric, non-integers, duplicates, unsorted and missing rows', () => {
    expect(ceilingErrors('')).toContain('the ceiling file is empty (the header row is required)');
    expect(ceilingErrors('set\tproject\tmetric\tlow\thigh\treason\n').some((e) => e.startsWith('the header row must be exactly:'))).toBe(true);
    const unknownSet = ceilingText().replace('everyday\t(all)\tproduct_calls\t4\t4\t-', 'always\t(all)\tproduct_calls\t4\t4\t-');
    expect(ceilingErrors(unknownSet).some((e) => e.startsWith("UNKNOWN set 'always'"))).toBe(true);
    const unknownProject = ceilingText().replace('everyday\tdrivers\tproduct_calls\t0\t0\t-', 'everyday\tnot-a-project\tproduct_calls\t0\t0\t-');
    expect(ceilingErrors(unknownProject).some((e) => e.startsWith("UNKNOWN project 'not-a-project'"))).toBe(true);
    const unknownMetric = ceilingText().replace('everyday\tdrivers\tproduct_calls\t0\t0\t-', 'everyday\tdrivers\tclock_calls\t0\t0\t-');
    expect(ceilingErrors(unknownMetric).some((e) => e.startsWith("UNKNOWN metric 'clock_calls'"))).toBe(true);
    const nonInteger = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '2', 'many', '-');
    expect(ceilingErrors(nonInteger).some((e) => e.includes("ceiling 'many' is not a non-negative integer"))).toBe(true);
    const duplicate = ceilingText().replace(rowLine(ceilingText(), 'everyday', 'governance', 'product_calls'), rowLine(ceilingText(), 'everyday', 'governance', 'product_calls') + '\n' + rowLine(ceilingText(), 'everyday', 'governance', 'product_calls'));
    expect(ceilingErrors(duplicate).some((e) => e.startsWith('DUPLICATE row everyday governance product_calls (line '))).toBe(true);
    const lines = ceilingText().split('\n');
    const a = lines.findIndex((l) => l.startsWith('everyday\tbase\tproduct_calls\t'));
    const b = lines.findIndex((l) => l.startsWith('everyday\tbase\tstorage_calls\t'));
    const swapped = [...lines];
    [swapped[a], swapped[b]] = [swapped[b]!, swapped[a]!];
    expect(ceilingErrors(swapped.join('\n')).some((e) => e.startsWith('UNSORTED rows'))).toBe(true);
    const missing = ceilingText()
      .split('\n')
      .filter((l) => !l.startsWith('everyday\tgovernance\tproduct_calls\t'))
      .join('\n');
    expect(ceilingErrors(missing)).toContain('MISSING row: everyday governance product_calls');
    const missingChild = ceilingText()
      .split('\n')
      .filter((l) => !l.startsWith('everyday\tgovernance\tchild_starts\t'))
      .join('\n');
    expect(ceilingErrors(missingChild)).toContain('MISSING row: everyday governance child_starts');
  });

  it('--lower downward rewrites the raised row to lowest=ceiling=measured and clears its reason', () => {
    const raised = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '2', '5', 'a temporary raise until the new governance case retires');
    expect(ceilingErrors(raised)).toEqual([]);
    const run = countLoggedRun(fixtureLog('ceiling-lower-down', 'worker-at-ceiling.jsonl'), 'everyday');
    const lowered = lowerCeiling({ ceilingText: raised, set: 'everyday', run });
    expect(lowered.exitCode).toBe(0);
    expect(lowered.wrote).toBe(true);
    expect(lowered.changed).toEqual([
      { set: 'everyday', project: 'governance', metric: 'product_calls', fromLowest: 2, fromCeiling: 5, to: 2 },
    ]);
    expect(lowered.text).not.toBeNull();
    expect(parseCeiling(lowered.text ?? '').errors).toEqual([]);
    expect(rowLine(lowered.text ?? '', 'everyday', 'governance', 'product_calls')).toBe('everyday\tgovernance\tproduct_calls\t2\t2\t-');
    expect(lowered.text).toBe(ceilingText());
    expect(lowered.stdout).toContain('lowered: everyday governance product_calls 2/5 -> 2');
    expect(lowered.stdout).toContain("ceiling: lowered everyday: 1 rows set to lowest=ceiling=measured, reason '-'");
    const again = lowerCeiling({ ceilingText: lowered.text ?? '', set: 'everyday', run });
    expect(again.exitCode).toBe(0);
    expect(again.wrote).toBe(false);
    expect(again.text).toBeNull();
    expect(again.stdout).toContain('ceiling: no change');
  });

  it('--lower rewrites a raised child_starts row downward to measured and clears its reason', () => {
    const raised = replaceRow(ceilingText(), 'everyday', 'governance', 'child_starts', '1', '5', 'a child start varies in the governance case until the ceiling is lowered');
    expect(ceilingErrors(raised)).toEqual([]);
    const run = countLoggedRun(fixtureLog('ceiling-lower-child-down', 'worker-at-ceiling.jsonl'), 'everyday');
    const lowered = lowerCeiling({ ceilingText: raised, set: 'everyday', run });
    expect(lowered.exitCode).toBe(0);
    expect(lowered.wrote).toBe(true);
    expect(lowered.changed).toEqual([
      { set: 'everyday', project: 'governance', metric: 'child_starts', fromLowest: 1, fromCeiling: 5, to: 1 },
    ]);
    expect(lowered.text).not.toBeNull();
    expect(parseCeiling(lowered.text ?? '').errors).toEqual([]);
    expect(rowLine(lowered.text ?? '', 'everyday', 'governance', 'child_starts')).toBe('everyday\tgovernance\tchild_starts\t1\t1\t-');
    expect(lowered.text).toBe(ceilingText());
    expect(lowered.stdout).toContain('lowered: everyday governance child_starts 1/5 -> 1');
    expect(lowered.stdout).toContain("ceiling: lowered everyday: 1 rows set to lowest=ceiling=measured, reason '-'");
  });

  it('--lower refuses an upward measured count naming every row and writes nothing', () => {
    const run = countLoggedRun(fixtureLog('ceiling-lower-up', 'worker-added-start.jsonl'), 'everyday');
    const refused = lowerCeiling({ ceilingText: ceilingText(), set: 'everyday', run });
    expect(refused.exitCode).toBe(1);
    expect(refused.wrote).toBe(false);
    expect(refused.text).toBeNull();
    expect(refused.stderr).toContain('RAISE needed: everyday (all) product_calls 5 > 4');
    expect(refused.stderr).toContain('RAISE needed: everyday governance product_calls 3 > 2');
    expect(refused.stdout).toBe('');
  });

  it('the --lower command line rewrites a scratch copy atomically, no-ops on an equal count and refuses an upward count', () => {
    const scratch = sandbox('ceiling-lower-cli');
    const copy = join(scratch, 'ceiling.tsv');
    const raised = replaceRow(ceilingText(), 'everyday', 'governance', 'product_calls', '2', '5', 'a temporary raise until the new governance case retires');
    writeFileSync(copy, raised);
    const control = fixtureLog('ceiling-lower-cli-control', 'worker-at-ceiling.jsonl');
    const down = runCli(['--lower', '--set=everyday', `--log=${control}`, `--ceiling-file=${copy}`]);
    expect(down.status).toBe(0);
    expect(down.stderr).toBe('');
    expect(down.stdout).toContain('lowered: everyday governance product_calls 2/5 -> 2');
    expect(rowLine(readFileSync(copy, 'utf8'), 'everyday', 'governance', 'product_calls')).toBe('everyday\tgovernance\tproduct_calls\t2\t2\t-');
    expect(readFileSync(copy, 'utf8')).toBe(ceilingText());
    const equal = runCli(['--lower', '--set=everyday', `--log=${control}`, `--ceiling-file=${copy}`]);
    expect(equal.status).toBe(0);
    expect(equal.stdout).toContain('ceiling: no change');
    const copy2 = join(scratch, 'ceiling-up.tsv');
    writeFileSync(copy2, ceilingText());
    const added = fixtureLog('ceiling-lower-cli-added', 'worker-added-start.jsonl');
    const up = runCli(['--lower', '--set=everyday', `--log=${added}`, `--ceiling-file=${copy2}`]);
    expect(up.status).toBe(1);
    expect(up.stderr).toContain('RAISE needed: everyday governance product_calls 3 > 2');
    expect(readFileSync(copy2, 'utf8')).toBe(ceilingText());
  });
});

describe.concurrent('the command line exit codes and null checks', () => {
  it('refuses usage and unreadable files with exit 2', () => {
    const none = runCli([]);
    expect(none.status).toBe(2);
    expect(none.stderr).toContain('usage: bun tests/support/ceiling.ts');
    const both = runCli(['--check', '--lower', '--set=everyday', `--log=${fixtureLog('ceiling-both', 'worker-at-ceiling.jsonl')}`]);
    expect(both.status).toBe(2);
    expect(both.stderr).toContain('--check and --lower cannot be combined');
    const missingSet = runCli(['--check', `--log=${fixtureLog('ceiling-no-set', 'worker-at-ceiling.jsonl')}`]);
    expect(missingSet.status).toBe(2);
    expect(missingSet.stderr).toContain('--set=<everyday|release> is required');
    const unknownArg = runCli(['--check', '--bogus', '--set=everyday', `--log=${fixtureLog('ceiling-unknown-arg', 'worker-at-ceiling.jsonl')}`]);
    expect(unknownArg.status).toBe(2);
    expect(unknownArg.stderr).toContain("unknown argument '--bogus'");
    const unknownSet = runCli(['--check', '--set=other', `--log=${fixtureLog('ceiling-unknown-set', 'worker-at-ceiling.jsonl')}`, `--ceiling-file=${FIXTURE_CEILING}`, `--closed-list=${FIXTURE_CURRENT}`]);
    expect(unknownSet.status).toBe(2);
    expect(unknownSet.stderr).toContain("ceiling: unknown set 'other'");
    const noLog = runCli(['--check', '--set=everyday', `--ceiling-file=${FIXTURE_CEILING}`, `--closed-list=${FIXTURE_CURRENT}`]);
    expect(noLog.status).toBe(2);
    const missingCeiling = runCli(['--check', '--set=everyday', `--log=${fixtureLog('ceiling-missing-file-log', 'worker-at-ceiling.jsonl')}`, `--ceiling-file=${join(FIXTURE, 'no-such-ceiling.tsv')}`, `--closed-list=${FIXTURE_CURRENT}`]);
    expect(missingCeiling.status).toBe(2);
    expect(missingCeiling.stderr).toContain('cannot read ceiling file');
    const missingClosed = runCli(['--check', '--set=everyday', `--log=${fixtureLog('ceiling-missing-closed-log', 'worker-at-ceiling.jsonl')}`, `--ceiling-file=${FIXTURE_CEILING}`, `--closed-list=${join(FIXTURE, 'no-such-closed.tsv')}`]);
    expect(missingClosed.status).toBe(2);
    expect(missingClosed.stderr).toContain('cannot read closed-list file');
    const missingPrevious = runCli(checkArgs(fixtureLog('ceiling-missing-prev-log', 'worker-added-start.jsonl'), [`--previous-closed-list=${join(FIXTURE, 'no-such-before.tsv')}`]));
    expect(missingPrevious.status).toBe(2);
    expect(missingPrevious.stderr).toContain('cannot read previous closed-list');
  });

  it('a missing log folder and an empty log with no call lines exit 2', () => {
    const absent = join(sandbox('ceiling-absent-log'), 'absent');
    const missing = runCli(checkArgs(absent, [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(missing.status).toBe(2);
    expect(missing.stderr).toContain('cannot read log folder');
    const emptyDir = sandbox('ceiling-empty-dir');
    const noWorkers = runCli(checkArgs(emptyDir, [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(noWorkers.status).toBe(2);
    expect(noWorkers.stderr).toContain('holds no call lines');
    const headerOnly = writeLog('ceiling-header-only', '{"kind":"run","pid":1}\n');
    const noCalls = runCli(checkArgs(headerOnly, [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(noCalls.status).toBe(2);
    expect(noCalls.stderr).toContain('holds no call lines');
  });

  it('a malformed JSONL log, an unknown project file, and a missing ceiling row for the log project exit 1', () => {
    const malformed = writeLog('ceiling-malformed', '{"kind":"call","file":"tests/governance/one.test.ts","storage":[],"children":0}\n{not json}\n');
    const bad = runCli(checkArgs(malformed, [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(bad.status).toBe(1);
    expect(bad.stderr).toContain('malformed JSONL');
    const unknownFile = writeLog(
      'ceiling-unknown-file',
      '{"kind":"call","file":"src/unknown/x.ts","storage":[],"children":0}\n{"kind":"call","file":"tests/unknown/x.test.ts","storage":[],"children":0}\n',
    );
    const unknown = runCli(checkArgs(unknownFile, [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(unknown.status).toBe(1);
    expect(unknown.stderr).toContain("UNKNOWN project file 'src/unknown/x.ts'");
    expect(unknown.stderr).toContain("UNKNOWN project 'unknown' for file 'tests/unknown/x.test.ts'");
    const outsideSet = writeLog('ceiling-outside-set', fixture('worker-at-ceiling.jsonl'));
    const releaseCheck = runCli(['--check', '--set=release', `--log=${outsideSet}`, `--ceiling-file=${FIXTURE_CEILING}`, `--closed-list=${FIXTURE_CURRENT}`, `--previous-closed-list=${FIXTURE_BEFORE}`]);
    expect(releaseCheck.status).toBe(1);
    expect(releaseCheck.stderr).toContain("UNKNOWN project 'governance' for file 'tests/governance/one.test.ts' outside the release set");
    const scratch = sandbox('ceiling-missing-row');
    const missingRowFile = join(scratch, 'ceiling.tsv');
    writeFileSync(
      missingRowFile,
      ceilingText()
        .split('\n')
        .filter((l) => !l.startsWith('everyday\tgovernance\tproduct_calls\t'))
        .join('\n'),
    );
    const missingRow = runCli([
      '--check',
      '--set=everyday',
      `--log=${fixtureLog('ceiling-missing-row-log', 'worker-at-ceiling.jsonl')}`,
      `--ceiling-file=${missingRowFile}`,
      `--closed-list=${FIXTURE_CURRENT}`,
      `--previous-closed-list=${FIXTURE_BEFORE}`,
    ]);
    expect(missingRow.status).toBe(1);
    expect(missingRow.stderr).toContain('MISSING row: everyday governance product_calls');
    const missingChildFile = join(scratch, 'ceiling-no-child.tsv');
    writeFileSync(
      missingChildFile,
      ceilingText()
        .split('\n')
        .filter((l) => !l.startsWith('everyday\tgovernance\tchild_starts\t'))
        .join('\n'),
    );
    const missingChild = runCli([
      '--check',
      '--set=everyday',
      `--log=${fixtureLog('ceiling-missing-child-row-log', 'worker-at-ceiling.jsonl')}`,
      `--ceiling-file=${missingChildFile}`,
      `--closed-list=${FIXTURE_CURRENT}`,
      `--previous-closed-list=${FIXTURE_BEFORE}`,
    ]);
    expect(missingChild.status).toBe(1);
    expect(missingChild.stderr).toContain('MISSING row: everyday governance child_starts');
  });

  it('without git or a history snapshot the checker lists every current row of the over-ceiling project with its notice', () => {
    const added = fixtureLog('ceiling-no-git-added', 'worker-added-start.jsonl');
    const fallback = runCliNoGit(checkArgs(added));
    expect(fallback.status).toBe(1);
    expect(fallback.stdout).toBe('');
    expect(fallback.stderr).toContain('CLOSED-LIST snapshot unavailable');
    expect(fallback.stderr).toContain('NEW closed-list case: governance tests/governance/one.test.ts :: the governance old starting case');
    expect(fallback.stderr).toContain('NEW closed-list case: governance tests/governance/two.test.ts :: the planted new starting case');
    expect(fallback.stderr).not.toContain('packages tests/packages/one.test.ts');
  });

  it('a breach with a git snapshot over 1 MiB prints the snapshot line and only the new closed-list rows', () => {
    const dir = sandbox('ceiling-large-snapshot');
    mkdirSync(join(dir, 'tests/ledger'), { recursive: true });
    const header = 'project\tfile\tfull_title\tkind\treason\n';
    const oldGovernance = 'governance\ttests/governance/one.test.ts\tgovernance old case\tlogic\told reason\n';
    const newGovernance = 'governance\ttests/governance/z.test.ts\tgovernance new case\tlogic\tnew reason\n';
    const filler = Array.from(
      { length: 4000 },
      (_, i) => `laws\ttests/laws/x.test.ts\tfiller-${String(i).padStart(4, '0')}\tlogic\t${'x'.repeat(300)} reason ${i}\n`,
    ).join('');
    const snapshotText = header + oldGovernance + filler;
    expect(snapshotText.length).toBeGreaterThan(1024 * 1024);
    const closed = join(dir, 'tests/ledger/closed-list.tsv');
    writeFileSync(closed, snapshotText);
    writeFileSync(join(dir, 'tests/ledger/ceiling.tsv'), ceilingText());
    const git = (args: readonly string[]): void => {
      const r = spawnSync('git', args, {
        cwd: dir,
        encoding: 'utf8',
        env: {
          ...process.env,
          GIT_AUTHOR_NAME: 'ceiling',
          GIT_AUTHOR_EMAIL: 'ceiling@example.invalid',
          GIT_COMMITTER_NAME: 'ceiling',
          GIT_COMMITTER_EMAIL: 'ceiling@example.invalid',
        },
      });
      if (r.error || r.status !== 0) throw new Error(`git ${args.join(' ')} failed: ${r.error ?? r.stderr}`);
    };
    git(['init', '-q']);
    git(['add', 'tests/ledger/closed-list.tsv', 'tests/ledger/ceiling.tsv']);
    git(['commit', '-q', '-m', 'snapshot']);
    writeFileSync(closed, header + oldGovernance + newGovernance + filler);
    const log = writeLog('ceiling-large-snapshot-log', fixture('worker-added-start.jsonl'));
    const r = spawnSync(
      'bun',
      [CHECKER, '--check', '--set=everyday', `--log=${log}`, `--ceiling-file=${FIXTURE_CEILING}`, `--closed-list=${closed}`],
      { cwd: dir, encoding: 'utf8' },
    );
    expect(r.status).toBe(1);
    expect(r.stderr).toContain('closed-list snapshot: commit ');
    expect(r.stderr).not.toContain('CLOSED-LIST snapshot unavailable');
    expect(r.stderr).toContain('NEW closed-list case: governance tests/governance/z.test.ts :: governance new case');
    expect(r.stderr).not.toContain('governance old case');
    expect(r.stderr).not.toContain('filler-1');
  });

  it('wall.txt missing, zero or huge leaves exit unchanged and prints time when present', () => {
    const noWall = runCli(checkArgs(fixtureLog('ceiling-wall-none', 'worker-at-ceiling.jsonl'), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(noWall.status).toBe(0);
    expect(noWall.stdout).not.toContain('time:');
    const zero = runCli(checkArgs(fixtureLog('ceiling-wall-zero', 'worker-at-ceiling.jsonl', '0\n'), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(zero.status).toBe(0);
    expect(zero.stdout).toContain('time: 0 s (printed, gates nothing)');
    const hugeValue = '9999999999999999999999999999999999999999.123456789';
    const huge = runCli(checkArgs(fixtureLog('ceiling-wall-huge', 'worker-at-ceiling.jsonl', `${hugeValue}\n`), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(huge.status).toBe(0);
    expect(huge.stdout).toContain(`time: ${hugeValue} s (printed, gates nothing)`);
    const hugeRed = runCli(checkArgs(fixtureLog('ceiling-wall-huge-red', 'worker-added-start.jsonl', `${hugeValue}\n`), [`--previous-closed-list=${FIXTURE_BEFORE}`]));
    expect(hugeRed.status).toBe(1);
    expect(hugeRed.stdout).toBe('');
    expect(hugeRed.stderr).toContain('ABOVE ceiling: everyday governance product_calls 3 > 2');
    expect(hugeRed.stderr).not.toContain('time:');
  });
});
