import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { createLane, must, run, seedUnit, unit } from '../support/unit';

describe.concurrent('ctx unit list --all --repo and refs-to', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await must(unit(sb, 'bootstrap', 'n-unit', 'new verbs unit', 'n-repo, n-other'));
      await seedUnit(sb, 'n-ref', 'new verbs referrer');
      await must(unit(sb, 'refs', 'n-ref', 'n-unit'));
    }, 'posix', 'units');
  });

  it('N-b: refs-to lists the ref_sessions referrer; an unreferenced unit refuses naming it', async () => {
    const sb = fresh(sb0);
    const r = await unit(sb, 'refs-to', 'n-unit');
    expect(r.code).toBe(0);
    expect(r.stdout + r.stderr).toBe('refs-to n-unit: 1 referrer\n\n  n-ref session n-ref ref_sessions\n');
    const none = await unit(sb, 'refs-to', 'n-ref');
    expect(none.code).toBe(1);
    expect(none.stderr).toMatch(/^ERROR: no unit references n-ref$/m);
  });
});

const D = '2026-11-14';
const ROWS = [
  `  rt-b task t1 unit#rt-a/entry/${D}-a1`,
  `  rt-b entry ${D}-b1 unit#rt-a/entry/${D}-a1`,
  `  rt-b entry ${D}-b1 unit#rt-a/task/ta`,
  '  rt-b finding F1 unit#rt-a/lane/la/recipe',
  `  rt-b lane_entry lb/${D}-lb1 unit#rt-a/entry/${D}-a1`,
  '  rt-b lane_recipe lb unit#rt-a/task/ta',
  '  rt-b lane_recipe lb unit#rt-a/lane/la/recipe/GOAL',
];

describe.concurrent('ctx unit refs-to over REF values', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'rt-a', 'the referenced unit');
      await must(unit(sb, 'record', 'rt-a', '--what=the target entry', `--slug=${D}-a1`));
      await must(unit(sb, 'task', 'add', 'rt-a', 'ta', '--objective=the target task'));
      await must(createLane(sb, 'rt-a', 'la'));
      await seedUnit(sb, 'rt-b', 'the referring unit');
      await must(unit(sb, 'task', 'add', 'rt-b', 't1', '--objective=refs a', `--refs=unit#rt-a/entry/${D}-a1`));
      await must(unit(sb, 'record', 'rt-b', '--what=refs a', `--slug=${D}-b1`, `--ref=unit#rt-a/entry/${D}-a1`, '--ref=unit#rt-a/task/ta', '--ref=file#.contexture/config'));
      await must(unit(sb, 'finding', 'add', 'rt-b', 'F1', '--summary=refs a', '--ref=unit#rt-a/lane/la/recipe'));
      await must(createLane(sb, 'rt-b', 'lb', ['--ref=unit#rt-a/task/ta', '--ref=unit#rt-a/lane/la/recipe/GOAL', '--ref=file#.contexture/config#dispatch']));
      await must(run(sb, ['lane', 'record', 'rt-b', 'lb', '--what=refs a', `--slug=${D}-lb1`, `--ref=unit#rt-a/entry/${D}-a1`]));
      await seedUnit(sb, 'rt-c', 'the closed referrer');
      await must(unit(sb, 'record', 'rt-c', '--what=refs a', `--slug=${D}-c1`, `--ref=unit#rt-a/entry/${D}-a1`));
      await must(unit(sb, 'close', 'rt-c'));
    }, 'posix', 'refs-to');
  });

  it.for([
    ['journal#x', 'unit#<unit>/entry/x'],
    ['knowledge#X', 'unit#<unit>/finding/X'],
    ['lane#la/report#VERDICT', 'unit#<unit>/lane/la/report/VERDICT'],
    ['IDEAS.md#y', 'store#ideas/y'],
  ] as const)('[the-record-r14] a retired short target %s refuses rc 1 naming its full address, as every write does', async ([target, full]) => {
    const r = await unit(fresh(sb0), 'refs-to', target);
    expect([r.code, r.stdout, r.stderr]).toEqual([
      1,
      '',
      `refs-to: error: malformed ref '${target}': a reference is a full address <owner>#<path>; write ${full} (ERR_INVALID_ARGUMENT)\n`,
    ]);
  });

  it('[the-record-r14] an owner whose shape breaks after a lowercase first letter refuses as malformed, never as no referrer', async () => {
    for (const target of ['fooBAR#x', 'aB#x', 'a@b#x', 'a:b#x']) {
      const r = await unit(fresh(sb0), 'refs-to', target);
      expect([target, r.code, r.stdout, r.stderr]).toEqual([
        target,
        1,
        '',
        `refs-to: error: malformed ref '${target}': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)\n`,
      ]);
      const json = await unit(fresh(sb0), 'refs-to', target, '--json');
      expect([target, json.code], target).toEqual([target, 1]);
    }
  });
});
