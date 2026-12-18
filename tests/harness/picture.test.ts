import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { pictureBefore, unitPicture, unitsPicture } from '../support/picture';
import { fresh, seed } from '../support/snapshot';
import { stageFixture } from '../support/stage';
import { put } from '../support/tree';
import { createLane, lane, must, seedUnit, unit, unitChecksum } from '../support/unit';

const UNIT = 'p-unit';
const OTHER = 'r-unit';
const LANE = 'p-lane';

const blind = (picture: string, ignored: string): string =>
  picture
    .split('\n')
    .filter((line) => !line.includes(`/${ignored} `))
    .join('\n');

type Write = (sb: string) => Promise<void>;

const PIECES: readonly [string, string, Write][] = [
  ['state', 'state.md', async (sb) => {
    await must(unit(sb, 'refs', UNIT, OTHER));
  }],
  ['task', 'backlog.md', async (sb) => {
    await must(unit(sb, 'task', 'add', UNIT, 'p-task', '--objective=a task'));
  }],
  ['entry', 'journal.md', async (sb) => {
    await must(unit(sb, 'record', UNIT, '--what=an entry'));
  }],
  ['finding', 'knowledge.md', async (sb) => {
    await must(unit(sb, 'finding', 'add', UNIT, 'F_PICTURE', '--summary=a finding'));
  }],
  ['lane recipe', 'recipe.md', async (sb) => {
    await must(createLane(sb, UNIT, LANE, ['--goal=a replaced goal', '--replace']));
  }],
  ['lane journal', 'journal.md', async (sb) => {
    await must(lane(sb, 'record', UNIT, LANE, '--what=a lane entry'));
  }],
  ['lane report', 'report.md', async (sb) => {
    await must(lane(sb, 'report', UNIT, LANE, '--body=VERDICT :: done\nFINDINGS :: the findings'));
  }],
];

describe.concurrent('the cheap picture helper on file-backed storage', () => {
  let sb0 = '';

  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, UNIT, 'the picture unit');
      await seedUnit(sb, OTHER, 'the reference unit');
      await must(createLane(sb, UNIT, LANE));
    }, 'posix', 'picture');
  });

  it.for(PIECES)(
    'the picture sees a real write of %s and reads equal after a command that writes nothing; a helper that ignores that piece reads red',
    async ([, ignored, write]) => {
      const sb = fresh(sb0);
      const was = await unitPicture(sb, UNIT, [LANE]);
      const refused = await unit(sb, 'task', 'complete', UNIT, 'no-such-task', '--evidence=probe');
      expect(refused.code).toBe(1);
      expect(await unitPicture(sb, UNIT, [LANE])).toBe(was);
      await write(sb);
      const after = await unitPicture(sb, UNIT, [LANE]);
      expect(after).not.toBe(was);
      expect(blind(after, ignored)).toBe(blind(was, ignored));
    },
  );

  it('the picture sees a file added or removed under either declared root and leaves scratch out; a helper that ignores the file reads red', async () => {
    const loose = join(RECORD_ROOT, UNIT, 'loose.txt');

    const added = fresh(sb0);
    const wasAdded = await unitPicture(added, UNIT, [LANE]);
    const refused = await unit(added, 'task', 'complete', UNIT, 'no-such-task', '--evidence=probe');
    expect(refused.code).toBe(1);
    expect(await unitPicture(added, UNIT, [LANE])).toBe(wasAdded);
    put(join(added, loose), 'a loose file');
    const afterAdded = await unitPicture(added, UNIT, [LANE]);
    expect(afterAdded).not.toBe(wasAdded);
    expect(blind(afterAdded, 'loose.txt')).toBe(blind(wasAdded, 'loose.txt'));

    const removed = fresh(sb0);
    put(join(removed, loose), 'a loose file');
    const wasRemoved = await unitPicture(removed, UNIT, [LANE]);
    rmSync(join(removed, loose));
    const afterRemoved = await unitPicture(removed, UNIT, [LANE]);
    expect(afterRemoved).not.toBe(wasRemoved);
    expect(blind(afterRemoved, 'loose.txt')).toBe(blind(wasRemoved, 'loose.txt'));

    const fallback = fresh(sb0);
    mkdirSync(join(fallback, FALLBACK_ROOT, UNIT), { recursive: true });
    const wasFallback = await unitPicture(fallback, UNIT, [LANE]);
    put(join(fallback, FALLBACK_ROOT, UNIT, 'fallback.txt'), 'a fallback file');
    const afterFallback = await unitPicture(fallback, UNIT, [LANE]);
    expect(afterFallback).not.toBe(wasFallback);
    expect(blind(afterFallback, 'fallback.txt')).toBe(blind(wasFallback, 'fallback.txt'));

    mkdirSync(join(fallback, '.contexture', 'tmp'), { recursive: true });
    writeFileSync(join(fallback, '.contexture', 'tmp', 'scratch.txt'), 'scratch');
    expect(await unitPicture(fallback, UNIT, [LANE])).toBe(afterFallback);
  });

  it('pictureBefore takes the picture of a starting state once and every untouched copy reads equal to it', async () => {
    const targets = [{ unit: UNIT, lanes: [LANE] }, { unit: OTHER }];
    const before = pictureBefore(targets);
    const first = before(sb0);
    expect(before(sb0)).toBe(first);
    const was = await first;
    const copy = fresh(sb0);
    expect(await unitsPicture(copy, targets)).toBe(was);
    await must(unit(copy, 'task', 'add', OTHER, 'other-task', '--objective=a task'));
    expect(await unitsPicture(copy, targets)).not.toBe(was);
  });

  it('on storage that is not file-backed the picture asks the product as unitChecksum does', async () => {
    const sb = stageFixture('picture-fallback');
    await must(unit(sb, 'bootstrap', UNIT, 'the picture unit'));
    const was = await unitPicture(sb, UNIT);
    expect(was).toBe(await unitChecksum(sb, UNIT));
    await must(unit(sb, 'task', 'add', UNIT, 'fallback-task', '--objective=a task'));
    expect(await unitPicture(sb, UNIT)).not.toBe(was);
    expect(await unitPicture(sb, UNIT)).toBe(await unitChecksum(sb, UNIT));
  });

  it('on fallback storage named by the legacy session.storage.driver key the picture asks the product', async () => {
    const sb = stageFixture('picture-legacy-session');
    writeFileSync(join(sb, '.contexture', 'config'), 'record.format: 1\nsession.storage.driver: fixture\n');
    await must(unit(sb, 'bootstrap', UNIT, 'the picture unit'));
    const was = await unitPicture(sb, UNIT);
    expect(was).toBe(await unitChecksum(sb, UNIT));
    await must(unit(sb, 'task', 'add', UNIT, 'legacy-task', '--objective=a task'));
    expect(await unitPicture(sb, UNIT)).toBe(await unitChecksum(sb, UNIT));
    expect(await unitPicture(sb, UNIT)).not.toBe(was);
  });

  it('on fallback storage named in storage.conf the picture asks the product', async () => {
    const sb = stageFixture('picture-legacy-conf');
    writeFileSync(join(sb, '.contexture', 'config'), 'record.format: 1\n');
    writeFileSync(join(sb, '.contexture', 'storage.conf'), 'storage.driver: fixture\n');
    await must(unit(sb, 'bootstrap', UNIT, 'the picture unit'));
    const was = await unitPicture(sb, UNIT);
    expect(was).toBe(await unitChecksum(sb, UNIT));
    await must(unit(sb, 'task', 'add', UNIT, 'conf-task', '--objective=a task'));
    expect(await unitPicture(sb, UNIT)).toBe(await unitChecksum(sb, UNIT));
    expect(await unitPicture(sb, UNIT)).not.toBe(was);
  });

  it('on fallback storage named by a quoted and commented storage.driver the picture asks the product', async () => {
    const sb = stageFixture('picture-quoted-driver');
    writeFileSync(join(sb, '.contexture', 'config'), '# storage.driver: posix\nrecord.format: 1\nstorage.driver: "fixture" # the fixture driver\n');
    await must(unit(sb, 'bootstrap', UNIT, 'the picture unit'));
    const was = await unitPicture(sb, UNIT);
    expect(was).toBe(await unitChecksum(sb, UNIT));
    await must(unit(sb, 'task', 'add', UNIT, 'quoted-task', '--objective=a task'));
    expect(await unitPicture(sb, UNIT)).toBe(await unitChecksum(sb, UNIT));
    expect(await unitPicture(sb, UNIT)).not.toBe(was);
  });

  it('on fallback storage unitsPicture joins two units and forwards their lanes as unitChecksum does', async () => {
    const sb = stageFixture('picture-units-fallback');
    const otherLane = 'r-lane';
    await must(unit(sb, 'bootstrap', UNIT, 'the picture unit'));
    await must(unit(sb, 'bootstrap', OTHER, 'the other picture unit'));
    await must(createLane(sb, UNIT, LANE));
    await must(createLane(sb, OTHER, otherLane));
    const targets = [{ unit: UNIT, lanes: [LANE] }, { unit: OTHER, lanes: [otherLane] }];
    const expected = async (): Promise<string> => `${await unitChecksum(sb, UNIT, [LANE])}\n${await unitChecksum(sb, OTHER, [otherLane])}`;
    const was = await unitsPicture(sb, targets);
    expect(was).toBe(await expected());
    await must(unit(sb, 'task', 'add', OTHER, 'other-task', '--objective=a task'));
    const after = await unitsPicture(sb, targets);
    expect(after).not.toBe(was);
    expect(after).toBe(await expected());
  });
});
