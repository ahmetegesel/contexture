import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { must, unit } from '../support/unit';

describe.concurrent('ctx unit list: the forms, the repo filter, the refusals, and the retired verbs', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await must(unit(sb, 'bootstrap', 'l-a', 'the active unit touching r', 'r, l-other'));
      await must(unit(sb, 'task', 'add', 'l-a', 'l-a-task', '--objective=the l-a task'));
      await must(unit(sb, 'bootstrap', 'l-b', 'the active unit elsewhere', 'l-other'));
      await must(unit(sb, 'bootstrap', 'l-c', 'the closed unit touching r', 'r'));
      await must(unit(sb, 'close', 'l-c'));
    }, 'posix', 'list-forms');
  });

  const ACTIVE_ALL = 'l-a\n  current_anchor: A1\n  next: l-a-task (TODO)\n  objective: "the active unit touching r"\n\nl-b\n  current_anchor: A1\n  next: none (empty backlog)\n  objective: "the active unit elsewhere"\nclosed: 1\n';

  it('[the-record-r-lst33, the-record-r1] no flag and --active print every ACTIVE unit in the derived view, a blank line between, then the closed count, byte equal', async () => {
    const sb = fresh(snap);
    for (const args of [[], ['--active']]) {
      expect(await unit(sb, 'list', ...args).then((r) => [r.code, r.stdout, r.stderr]), args.join(' ')).toEqual([0, ACTIVE_ALL, '']);
    }
  });
});
