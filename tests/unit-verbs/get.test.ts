import { beforeAll, describe, expect, it } from 'vitest';
import { unitLock } from '../support/drawer';
import { holdLock } from '../support/locks';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { createLane, must, run, seedUnit, unit } from '../support/unit';
import { plantUnitDeclarations } from './records-inputs';

const D = '2026-11-14';
const REPORT = ['@report g-lane', 'VERDICT :: done', '', 'COMMITS ::', '  one commit', '', 'OPEN ::', '  none', '', 'FINDINGS ::', '  F1 the get finding', ''].join('\n');

describe.concurrent('ctx unit get', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'g-unit', 'the get unit');
      await must(unit(sb, 'record', 'g-unit', '--what=the entry get prints', `--slug=${D}-g-e1`));
      await must(unit(sb, 'task', 'add', 'g-unit', 'g-task', '--objective=the task get prints', `--refs=unit#g-unit/entry/${D}-g-e1, file#.contexture/config`));
      await must(unit(sb, 'finding', 'add', 'g-unit', 'G_FINDING', '--summary=the finding get prints', `--ref=unit#g-unit/entry/${D}-g-e1`));
      await must(createLane(sb, 'g-unit', 'g-lane'));
      await must(run(sb, ['lane', 'record', 'g-unit', 'g-lane', '--what=the lane event get prints', `--slug=${D}-g-l1`]));
      await must(run(sb, ['lane', 'report', 'g-unit', 'g-lane'], { input: REPORT }));
      await must(createLane(sb, 'g-unit', 'e-lane'));
    }, 'posix', 'get');
  });

  it.for([
    ['g-unit/task/g-task', '@task g-task\n'],
  ] as const)('[the-record-r-l81i1] get %s prints the one entity in its canonical lines, rc 0, empty stderr', async ([path, head]) => {
    const r = await unit(fresh(sb0), 'get', path);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.startsWith(head)).toBe(true);
  });

  it('[the-record-r-l81i1] get takes no lock: it answers while a live writer holds the unit lock', async () => {
    const sb = fresh(sb0);
    const release = holdLock(sb, unitLock('g-unit'), 'live');
    try {
      const r = await unit(sb, 'get', 'g-unit/task/g-task');
      expect([r.code, r.stderr]).toEqual([0, '']);
      expect(r.stdout).toContain('@task g-task');
    } finally {
      release();
    }
  });

  it('[the-record-r-l81i1] old colon lane journal addresses and old recipe sections answer their renamed record or own brief key and refuse unknown sections', async () => {
    const sb = stage('posix', 'old-colon');
    plantUnitDeclarations(sb);
    await must(unit(sb, 'begin', 'g-unit', '--objective=the get unit'));
    await must(unit(sb, 'scope', 'begin', 'g-unit', 's1', '--objective=the scope'));
    await must(createLane(sb, 'g-unit', 'g-lane'));
    await must(unit(sb, 'lane', 'record', 'g-unit', 'g-lane', '--what=the old colon entry', '--slug=2026-09-10T00-31-30-03-00'));
    const old = 'g-unit/lane/g-lane/journal/2026-09-10T00:31:30+03:00';
    const renamed = 'unit#g-unit/lane/g-lane/journal/2026-09-10T00-31-30-03-00';
    const r = await unit(sb, 'get', old);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.startsWith(`${renamed}: the old colon entry\n`)).toBe(true);
    const h = await unit(sb, 'history', `unit#${old}`);
    expect([h.code, h.stderr]).toEqual([0, '']);
    expect(h.stdout).toBe(`history of ${renamed}\n`);
    const section = await unit(sb, 'get', 'g-unit/lane/g-lane/recipe/GOAL');
    expect([section.code, section.stderr]).toEqual([0, '']);
    expect(section.stdout).toBe(
      'unit#g-unit/lane/g-lane/brief: the test lane goal; it stops at its report\n' +
        '  goal: the test lane goal; it stops at its report\n',
    );
    const whole = await unit(sb, 'get', 'g-unit/lane/g-lane/recipe');
    expect([whole.code, whole.stderr]).toEqual([0, '']);
    expect(whole.stdout).toContain(
      '  goal: the test lane goal; it stops at its report\n' +
        '  branch: the sandbox checkout on its current branch\n',
    );
    for (const path of [
      'g-unit/lane/g-lane/recipe/VERDICT',
      'g-unit/lane/g-lane/recipe/NO_SUCH_SECTION',
      'g-unit/lane/g-lane/recipe/BOOT',
    ]) {
      const no = await unit(sb, 'get', path);
      expect([no.code, no.stdout, no.stderr]).toEqual([
        1,
        '',
        `refused: get: ${path} names nothing; check the address\n`,
      ]);
    }
  });
});
