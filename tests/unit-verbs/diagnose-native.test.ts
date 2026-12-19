import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { must, seedUnit, unit } from '../support/unit';

describe.concurrent('ctx unit diagnose', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'x-one');
      await seedUnit(sb, 'x-two');
      await seedUnit(sb, 'x-closed');
      await must(unit(sb, 'close', 'x-closed'));
    }, 'posix', 'diagnose');
  });

  it('D: diagnose answers rc 0; --json carries the workspace root and the capability descriptor; --diagnose answers rc 0', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'diagnose')).code).toBe(0);
    const json = (await unit(sb, 'diagnose', '--json')).stdout;
    expect(json).toContain('"workspace_root"');
    expect(json).toContain('"descriptor":{"driver":"');
    expect((await unit(sb, '--diagnose')).code).toBe(0);
  });
});
