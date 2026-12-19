import { beforeAll, describe, expect, it } from 'vitest';
import { pictureBefore, unitPicture, unitsPicture } from '../support/picture';
import { fresh, seed } from '../support/snapshot';
import { createLane, must, unit } from '../support/unit';

const D = '2026-09-27';
const E1 = `${D}-va-e1`;
const E2 = `${D}-va-e2`;
const USAGE = 'ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]';
const POINTER = /^ {2}pointer unit#va\/entry\/\d{4}-\d{2}-\d{2}-event-\d+(-1)*$/;

async function build(sb: string): Promise<void> {
  for (const [u, o] of [['va', 'the verb source'], ['vb', 'the verb target'], ['vc', 'the outside referrer'], ['vz', 'the closed referrer']]) await must(unit(sb, 'bootstrap', u!, o!));
  await must(unit(sb, 'task', 'add', 'va', 'ta1', '--objective=the moving task'));
  await must(unit(sb, 'task', 'add', 'va', 'ta2', '--objective=the task nobody names'));
  await must(unit(sb, 'finding', 'add', 'va', 'FA', '--summary=the moving finding'));
  await must(unit(sb, 'record', 'va', '--what=the first group entry', `--slug=${E1}`, '--group=gv', '--ref=unit#va/task/ta1'));
  await must(unit(sb, 'record', 'va', '--what=the second group entry', `--slug=${E2}`, '--group=gv'));
  await must(unit(sb, 'record', 'vc', '--what=free text naming unit#va/task/ta1', `--slug=${D}-vc-e1`, '--ref=unit#va/task/ta1'));
  await must(unit(sb, 'task', 'add', 'vc', 'tc1', '--objective=the outside task', '--refs=unit#va/finding/FA'));
  await must(createLane(sb, 'vc', 'lc', ['--task=unit#va/task/ta1']));
  await must(unit(sb, 'record', 'vz', '--what=the closed referrer', `--slug=${D}-vz-e1`, '--ref=unit#va/task/ta1'));
  await must(unit(sb, 'close', 'vz'));
}

const lines = (s: string): string[] => s.split('\n');
const VC_UNITS = [{ unit: 'vc', lanes: ['lc'] }];
const VA_VB_UNITS = [{ unit: 'va' }, { unit: 'vb' }];
const vcBefore = pictureBefore(VC_UNITS);
const vaVbBefore = pictureBefore(VA_VB_UNITS);

describe.concurrent('ctx unit transfer, the verb', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(build, 'posix', 'transfer-verb');
  });

  it('[the-record-r-xfer1] a real run prints the plan, the census, and the outside referrers; a selector given twice, or an entry named by --entry and by its --group, is selected once', async () => {
    const sb = fresh(sb0);
    const r = await unit(sb, 'transfer', 'va', 'vb', '--task=ta1', '--task=ta1', '--finding=FA', `--entry=${E1}`, '--group=gv');
    expect([r.code, r.stderr]).toEqual([0, '']);
    const out = lines(r.stdout);
    expect(out[5]).toMatch(POINTER);
    expect([...out.slice(0, 5), ...out.slice(6)]).toEqual([
      'transfer plan: from va to vb',
      '  task ta1 to unit#vb/task/ta1',
      '  finding FA to unit#vb/finding/FA',
      `  entry ${E1} copied to unit#vb/entry/${E1}`,
      `  entry ${E2} copied to unit#vb/entry/${E2}`,
      '  refs forwarded in place: 2',
      'transferred: 1 tasks, 1 findings, 2 entries from va to vb',
      'outside referrers, listed and never rewritten: 3',
      '  vc task tc1 unit#va/finding/FA',
      `  vc entry ${D}-vc-e1 unit#va/task/ta1`,
      '  vc lane_recipe lc unit#va/task/ta1',
      '',
    ]);
    expect((await unit(sb, 'task', 'show', 'vb', 'ta1')).code).toBe(0);
    expect((await unit(sb, 'task', 'show', 'va', 'ta1')).code).toBe(1);
    expect(lines((await unit(sb, 'entry', 'show', 'vb', E1)).stdout)).toContain('  REF: "unit#vb/task/ta1"');
  });

});
