import { chmodSync, mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { placed } from '../support/drawer';
import { driverPath } from '../support/driver';
import { KEY_VALUE, type Profile, UNIT_SHAPED, blindSpots, calls, firstDifference, genSequence, replay, side } from '../support/fuzz';
import { ROOT_USER } from '../support/plants';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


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

  it.each([['the key-value profile', KEY_VALUE], ['the unit-shaped profile', UNIT_SHAPED]] as const)(
    '[the-engine-r19] reads SAME over %s, and the run is not blind', async (_, profile) => {
      const { plan, a, b, diff } = await differential(profile);
      expect(diff, diff >= 0 ? `${plan[diff].fn} ${plan[diff].args.join(' ')}: posix [${a[diff].code} ${a[diff].stdout}${a[diff].stderr}] fixture [${b[diff].code} ${b[diff].stdout}${b[diff].stderr}]` : '').toBe(-1);
      expect(blindSpots(plan, a)).toEqual([]);
      expect(blindSpots(plan, b)).toEqual([]);
    });

  it.skipIf(ROOT_USER)('[the-engine-r19] a run whose every put fails reads blind, so a SAME verdict alone never passes', async () => {
    const { plan, a, b } = await differential(KEY_VALUE, (posix, other) => {
      for (const root of [join(posix, placed('posix', 'fuzz-root')), join(other, placed('fixture', 'fuzz-root'))]) {
        mkdirSync(root, { recursive: true });
        chmodSync(root, 0o555);
      }
    });
    expect(blindSpots(plan, a)).toContain('a successful put');
    expect(blindSpots(plan, b)).toContain('a successful put');
  });

  it('[the-engine-r19] a planted extra byte on the fixture\'s store.list reads DIFF at the first list', async () => {
    const { plan, diff } = await differential(KEY_VALUE, (_, other) => {
      const drv = driverPath(other, 'fixture');
      renameSync(drv, `${drv}.real`);
      writeFileSync(drv, '#!/bin/sh\ncase "$1" in store.list) out=$("$0.real" "$@"); rc=$?; printf \'%sX\\n\' "$out"; exit $rc ;; esac\nexec "$0.real" "$@"\n', { mode: 0o755 });
    });
    expect(diff).toBeGreaterThanOrEqual(0);
    expect(plan[diff].fn).toBe('store.list');
    expect(diff).toBe(plan.findIndex((c) => c.fn === 'store.list'));
  });
});
