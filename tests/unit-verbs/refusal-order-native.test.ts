import { appendFileSync, mkdirSync, renameSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { fresh, seed } from '../support/snapshot';
import { createLane, must, run, unit } from '../support/unit';

const D = '2026-09-27';

const ROWS: readonly [string[], string | RegExp][] = [
  [['unit', 'load', 'lg', '9'], /^ERROR: page out of range: 9 \(1-\d+\)\n$/],
  [['unit', 'load', 'refs', 'lg', '9'], /^ERROR: page out of range: 9 \(1-\d+\)\n$/],
  [['unit', 'load', 'refs', 'nosuch'], 'ERROR: no such unit: nosuch\n'],
  [['unit', 'task', 'show', 'lg', 'nosuch'], "task.get: error: task 'nosuch' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'task', 'start', 'lg', 'lg-done'], "task.start: error: task 'lg-done' is DONE; task.start moves only from TODO (ERR_INVALID_TRANSITION)\n"],
  [['unit', 'task', 'list', 'lg', '--status=bogus'], "task list: error: unknown status 'bogus' (todo, progress, done, all) (ERR_INVALID_ARGUMENT)\n"],
  [['unit', 'finding', 'show', 'lg', 'NOSUCH'], "finding.get: error: finding 'NOSUCH' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'entry', 'show', 'lg', `${D}-nosuch`], `entry.get: error: entry '${D}-nosuch' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n`],
  [['unit', 'entry', 'closure', 'lg', `${D}-nosuch`], `entry.closure: error: entry '${D}-nosuch' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n`],
  [['unit', 'get', 'lg/task/nosuch'], "get: error: 'lg/task/nosuch' not found (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'get', 'lg/lane/ll/report/NOPE'], "get: error: 'lg/lane/ll/report/NOPE' not found (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'get', 'lg/lane/ll/report/NOPE', '--json'], "get: error: 'lg/lane/ll/report/NOPE' not found (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'get', 'lg/lane/le/report'], "get: error: 'lg/lane/le/report' not found (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'get', 'lg/lane/nosuch/recipe'], "get: error: 'lg/lane/nosuch/recipe' not found (ERR_ENTITY_NOT_FOUND)\n"],
  [['unit', 'refs-to', 'lg'], 'ERROR: no unit references lg\n'],
  [['unit', 'refs', 'lg', 'nosuch'], 'ERROR: no such unit: nosuch\n'],
  [['unit', 'list', '--repo=nosuch'], 'ERROR: no unit touches repo: nosuch (known: r1)\n'],
  [['unit', 'list', '--all', '--repo=nosuch'], 'ERROR: no unit touches repo: nosuch (known: r1)\n'],
  [['unit', 'search', 'zzz', '--unit=lg', '--mode=nosuch'], "search.query: error: mode 'nosuch' is not supported; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n"],
  [['unit', 'reopen', 'lg'], "session.reopen: error: unit 'lg' is ACTIVE; session.reopen moves only from CLOSED (ERR_INVALID_TRANSITION)\n"],
  [['unit', 'objective', 'lg', 'the legacy unit'], 'session.objective: error: the objective is unchanged (ERR_INVALID_ARGUMENT)\n'],
  [['unit', 'record', 'lg', '--what=x', `--closes=${D}-nosuch (done: x)`], `entry.record: error: entry '${D}-nosuch' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n`],
  [['lane', 'show', 'lg', 'nosuch-lane', 'report'], "lane.get: error: lane 'nosuch-lane' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n"],
  [['lane', 'record', 'lg', 'nosuch-lane', '--what=x'], "lane.record: error: lane 'nosuch-lane' not found in unit 'lg' (ERR_ENTITY_NOT_FOUND)\n"],
];

describe.concurrent('the refusal order over a unit in the deprecated root: a refusing run prints its refusal alone, a rc 0 run its one warning after the answer', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await must(unit(sb, 'bootstrap', 'lg', 'the legacy unit', 'r1'));
      await must(unit(sb, 'task', 'add', 'lg', 'lg-done', '--objective=a done task'));
      await must(unit(sb, 'task', 'complete', 'lg', 'lg-done', '--evidence=done'));
      await must(unit(sb, 'finding', 'add', 'lg', 'F_ONE', '--summary=one'));
      await must(unit(sb, 'record', 'lg', '--what=an entry', `--slug=${D}-lg-e1`));
      await must(createLane(sb, 'lg', 'll'));
      await must(run(sb, ['lane', 'report', 'lg', 'll'], { input: '@report ll\nVERDICT :: done\nFINDINGS ::\n  F1\n' }));
      await must(createLane(sb, 'lg', 'le'));
      mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
      renameSync(join(sb, RECORD_ROOT, 'lg'), join(sb, FALLBACK_ROOT, 'lg'));
    }, 'posix', 'refusal-order');
  });

  it.for(ROWS.map(([argv, line]) => [argv.join(' '), argv, line] as const))('[the-record-r-4gj4k] ctx %s refuses rc 1 with its refusal line alone, no warning', async ([, argv, line]) => {
    const r = await run(fresh(snap), argv);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).not.toContain('WARNING');
    if (typeof line === 'string') expect(r.stderr).toBe(line);
    else expect(r.stderr).toMatch(line);
  });

  it('[the-record-r-4gj4k] ctx unit refresh over the same unit, its audit failing on a planted entry without THREAD, ends rc 1 with no warning', async () => {
    const sb = fresh(snap);
    appendFileSync(join(sb, FALLBACK_ROOT, 'lg', 'journal.md'), `\n@entry 2026-10-01-lg-bad\n  ANCHOR: A1\n  WHAT: "an entry with no thread"\n`);
    const r = await run(sb, ['unit', 'refresh', 'lg']);
    expect([r.code, r.stderr]).toEqual([1, '']);
    expect(r.stdout).toContain('2026-10-01-lg-bad');
  });

  it('[the-record-r-4gj4k] the unit data program reads the same deprecated-root warning the verb relays, byte for byte', async () => {
    const sb = fresh(snap);
    const engine = await unit(sb, 'load', 'lg');
    const program = await data(sb, 'session.load', ['lg']);
    expect([engine.code, program.code]).toEqual([0, 0]);
    expect(program.stderr).toBe(engine.stderr);
    expect(program.stderr).toContain('ctx migrate moves the rest');
    expect(program.stderr).not.toContain('ctx unit migrate');
  });
});
