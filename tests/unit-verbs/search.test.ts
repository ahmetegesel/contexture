import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { createLane, must, run, seedUnit, unit } from '../support/unit';

const search = (sb: string, ...args: string[]) => unit(sb, 'search', ...args);

describe.concurrent('ctx unit search on posix', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'x-unit', 'defect regression unit');
      for (const [slug, objective] of [['x-todo', 'Open task'], ['x-prog', 'Running task'], ['x-shared', 'zzshared term in a task']]) await must(unit(sb, 'task', 'add', 'x-unit', slug!, `--objective=${objective}`));
      await must(unit(sb, 'finding', 'add', 'x-unit', 'X_SHARED', '--summary=zzshared term in a finding'));
      await must(unit(sb, 'finding', 'add', 'x-unit', 'ARCH_DECISION', '--summary=Architecture decision 1'));
      await must(unit(sb, 'finding', 'supersede', 'x-unit', 'ARCH_DECISION', 'ARCH_V2', '--summary=Architecture decision version 2'));
      await must(createLane(sb, 'x-unit', 'x-lane'));
      await must(run(sb, ['lane', 'record', 'x-unit', 'x-lane', '--what=a zzshared lane event', '--slug=2026-11-14-x-l1']));
      await must(run(sb, ['lane', 'report', 'x-unit', 'x-lane'], { input: '@report x-lane\nVERDICT :: zzshared done\nFINDINGS :: the lane findings\n' }));
      await seedUnit(sb, 'y-unit', 'payload fidelity unit');
      await must(unit(sb, 'task', 'add', 'y-unit', 'y-keep', '--objective=Kept task'));
      await must(unit(sb, 'task', 'add', 'y-unit', 'y-shared', '--objective=zzshared term in the second unit'));
      await seedUnit(sb, 'z-closed', 'the closed unit');
      await must(unit(sb, 'task', 'add', 'z-closed', 'z-shared', '--objective=zzshared term in a closed unit'));
      await must(unit(sb, 'close', 'z-closed'));
    }, 'posix', 'search');
  });

  it('E-12 [the-record-r13]: search finds a finding across the active units, the query first', async () => {
    expect((await search(fresh(sb0), 'Architecture decision')).stdout).toContain('unit#x-unit/finding/ARCH_V2');
  });
});
