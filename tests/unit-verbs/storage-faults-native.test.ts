import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { unitLock } from '../support/drawer';
import { holdLock, holdMove, sleepShim } from '../support/locks';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, must, run, seedUnit, unit, unitChecksum } from '../support/unit';
import { refused } from '../support/wire';


const scratch = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((f) => f !== 'locks').sort();
const added = (sb: string, before: readonly string[]): string[] => scratch(sb).filter((f) => !before.includes(f));
const RESIDUE = /^(backlog|knowledge|state|journal|payload|rec)\./;
const CEILING_MS = 60_000;
// A held lock is refused after about 60 s: the record's wait is a 60 s wall clock, and a host
// that stretches a 100 ms sleep reaches it later, so the bound leaves room for the wait, never
// for a hang.
const LOCK_WAIT_MS = 300_000;

describe.concurrent('the unit verbs under storage faults: a read-only store, an interrupt, a killed writer, a held lock', () => {
  let sb0: string;
  // the picture of an untouched copy, taken once: every copy is a byte copy of the seed, so a
  // refusing case compares its own copy's picture after the refusal against this one
  let untouched: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'w-unit', 'storage failure unit');
      await must(unit(sb, 'task', 'add', 'w-unit', 'w-a', '--objective=Task A'));
      await must(unit(sb, 'task', 'add', 'w-unit', 'w-b', '--objective=Task B'));
      await must(unit(sb, 'finding', 'add', 'w-unit', 'W_ONE', '--summary=One'));
      await must(createLane(sb, 'w-unit', 'w-lane'));
    }, 'posix', 'faults');
    untouched = await unitChecksum(fresh(sb0), 'w-unit', ['w-lane']);
  });

  it('the picture taken once is the picture of every untouched copy, and a write that lands changes it', async () => {
    const sb = fresh(sb0);
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).toBe(untouched);
    await must(lane(sb, 'record', 'w-unit', 'w-lane', '--what=a write that lands'));
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).not.toBe(untouched);
  });





















































  it('KR-b [the-engine-r18]: a live holder still refuses the next writer rc 2 ERR_STORAGE_LOCKED (the wait under the sleep shim)', async () => {
    const sb = fresh(sb0);
    holdLock(sb, unitLock('w-unit'), 'live');
    const r = await run(sb, ['unit', 'task', 'complete', 'w-unit', 'w-a', '--evidence=never lands'], { env: sleepShim(), timeout: LOCK_WAIT_MS });
    expect(r.code).toBe(2);
    expect(r.stdout + r.stderr).toContain('ERR_STORAGE_LOCKED');
  });

  it('[the-engine-r-mvf01, the-engine-r21]: while storage is being moved, a unit write and a lane write refuse rc 2 under their own labels with the freeze\'s message and code, every view unchanged', async () => {
    const sb = fresh(sb0);
    holdMove(sb, 'fixture', 'live');
    const moving = 'storage is being moved to another driver; retry after the move ends';
    refused(await unit(sb, 'task', 'add', 'w-unit', 'w-c', '--objective=Task C'), 'task.add', 2, 'ERR_STORAGE_LOCKED', moving);
    refused(await unit(sb, 'record', 'w-unit', '--what=never lands'), 'entry.record', 2, 'ERR_STORAGE_LOCKED', moving);
    refused(await lane(sb, 'record', 'w-unit', 'w-lane', '--what=never lands'), 'lane.record', 2, 'ERR_STORAGE_LOCKED', moving);
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).toBe(untouched);
  });















































































  // The six encoder cases (an od that fails, truncates, or overflows while the shell staged a
  // value as base64) retire with the shell's encoder: the native batch carries the value bytes,
  // so there is no od and no store-b64 to fault. The behavior they proved, a payload the storage
  // layer cannot take lands nothing and names the function, is the case above and the batch
  // rows below, each read red under a resolver that refuses.
});
