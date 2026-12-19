import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { pictureBefore, unitPicture } from '../support/picture';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, must, seedUnit, unit } from '../support/unit';

const D = '2026-09-27';
const lanes = ['in-lane'];
const UNITS = [{ unit: 'in-unit', lanes }];
const picture = (sb: string) => unitPicture(sb, 'in-unit', lanes);
const freshBefore = pictureBefore(UNITS);

describe.concurrent('the byte rules on every write path through the verbs', () => {
  let sb0: string;
  // the picture of an untouched copy, taken once: every copy is a byte copy of the seed, so a
  // refusing case compares its own copy's picture after the refusal against this one
  let untouched: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'in-unit', 'input bytes unit');
      await must(unit(sb, 'task', 'add', 'in-unit', 'in-task', '--objective=a task'));
      await must(unit(sb, 'finding', 'add', 'in-unit', 'IN_ONE', '--summary=One'));
      await must(unit(sb, 'record', 'in-unit', '--what=a closer target', `--slug=${D}-in-target`));
      await must(createLane(sb, 'in-unit', 'in-lane'));
    }, 'posix', 'input-bytes');
    untouched = await freshBefore(sb0);
  });

  it('the picture taken once is the picture of every untouched copy, and a write that lands changes it', async () => {
    const sb = fresh(sb0);
    expect(await picture(sb)).toBe(untouched);
    await must(lane(sb, 'record', 'in-unit', 'in-lane', '--what=a write that lands'));
    expect(await picture(sb)).not.toBe(untouched);
  });

  it('lane show answers in process with no data script in the drawer', async () => {
    const sb = fresh(sb0, 'copy');
    for (const name of ['data', 'data.exe']) rmSync(join(sb, '.contexture/modules/unit/scripts', name), { force: true });
    const r = await lane(sb, 'show', 'in-unit', 'in-lane', 'recipe');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('@recipe in-lane\n');
  });
});
