import { chmodSync, mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, expect } from 'vitest';
import { placed } from '../support/drawer';
import { driverPath } from '../support/driver';
import { KEY_VALUE, type Profile, UNIT_SHAPED, blindSpots, calls, firstDifference, genSequence, replay, side } from '../support/fuzz';
import { ROOT_USER } from '../support/plants';


const SEED = 20261102;
const STEPS = 16;

async function differential(profile: Profile, plant: (posix: string, other: string) => Promise<void> | void = () => undefined) {
  const plan = calls(genSequence(SEED, STEPS), profile);
  const [posix, other] = [side('posix', profile), side('fixture', profile)];
  await plant(posix, other);
  const [a, b] = await Promise.all([replay(posix, 'posix', plan), replay(other, 'fixture', plan)]);
  return { plan, a, b, diff: firstDifference(a, b) };
}

describe('the differential store fuzzer, posix against the fixture driver', { concurrent: true }, () => {
  it('[the-engine-r19] generates the seeded Lehmer sequence deterministically, every product under 2^53', () => {
    const seq = genSequence(SEED, STEPS);
    expect(seq).toEqual(genSequence(SEED, STEPS));
    expect(seq.slice(0, 2)).toEqual(['put|a/k1|p1', 'put|a/k2|p6']);
    expect(seq.length).toBe(STEPS);
    expect(2147483646 * 48271).toBeLessThan(2 ** 53);
    expect(genSequence(SEED + 1, STEPS)).not.toEqual(seq);
  });



});
