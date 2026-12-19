import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { createLane, must, seedUnit, unit } from '../support/unit';

const U = 'cv-unit';
const D = '2026-11-14';
const LEGEND = `legend: ~/ stands for unit#${U}/ (ctx unit get prints the full address)`;

describe.concurrent('the compressed load and board views', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, U, 'the compressed views unit');
      await must(unit(sb, 'record', U, '--what=the target', `--slug=${D}-a1`));
      await must(unit(sb, 'task', 'add', U, 't1', '--objective=a task naming the target', `--refs=unit#${U}/entry/${D}-a1, file#.contexture/config`));
      await must(unit(sb, 'record', U, `--what=names unit#${U}/entry/${D}-a1 in its text`, `--slug=${D}-a2`, `--ref=unit#${U}/task/t1`, '--thread=the human'));
      await must(createLane(sb, U, 'l1'));
      await seedUnit(sb, 'cv-other', 'another unit');
      await must(unit(sb, 'record', 'cv-other', '--what=a foreign ref', `--slug=${D}-o1`, `--ref=unit#${U}/entry/${D}-a1`));
    }, 'posix', 'compressed-views');
  });

  it('[the-record-r20] the board prints the viewed unit\'s prefix as ~/ with its legend one line after the head; another unit\'s address stays full', async () => {
    const sb = fresh(sb0);
    const b = (await must(unit(sb, 'board', U))).stdout.split('\n');
    expect(b[1]).toBe(LEGEND);
    expect(b).toContain(`  WHAT: "names ~/entry/${D}-a1 in its text"`);
    expect(b).toContain('  REF: "~/task/t1"');
    expect(b.filter((l) => l !== LEGEND).join('\n')).not.toContain(`unit#${U}/`);
    const other = (await must(unit(sb, 'board', 'cv-other'))).stdout;
    expect(other).toContain(`  REF: "unit#${U}/entry/${D}-a1"`);
    expect(other).toContain('legend: ~/ stands for unit#cv-other/');
  });
});
