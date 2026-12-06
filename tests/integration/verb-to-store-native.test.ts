import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { data } from '../support/data';
import { RECORD_ROOT } from '../support/drawer';
import { driverOp } from '../support/driver';
import type { Run } from '../support/exec';
import { DATE } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { createLane, lane, must, run, unit } from '../support/unit';


const U = 'vs';

type Read = () => Promise<Run>;

const stored = (sb: string, key: string): Promise<Run> => driverOp(sb, 'posix', 'store.get', ['unit', key]);

async function landsEveryLayer(sb: string, key: string, needle: string, write: Read, verb: Read, script: Read): Promise<void> {
  const layers: [string, Read][] = [['the verb', verb], ['the data script', script], ['the driver', () => stored(sb, key)]];
  const shows = async (layer: string, read: Read, when: string, want: boolean): Promise<void> => {
    const r = await read();
    expect(r.code === 0 && r.stdout.includes(needle), `${layer} ${when} the write [rc ${r.code}: ${r.stderr}]`).toBe(want);
  };
  for (const [layer, read] of layers) await shows(layer, read, 'before', false);
  await must(write());
  for (const [layer, read] of layers) await shows(layer, read, 'after', true);
  expect(readFileSync(join(sb, RECORD_ROOT, `${key}.md`)).equals((await stored(sb, key)).bytes), `the posix file ${key}.md is the stored value`).toBe(true);
}

let seeded: string;
beforeAll(async () => {
  seeded = await seed(async (sb) => {
    await must(unit(sb, 'bootstrap', U, 'the chain objective'));
  }, 'posix', 'chain');
});

describe.concurrent('a unit verb reaches the store through the data script, the library, the resolver, and the driver (C5, knowledge#LOGIC_ONCE_DRIVERS_BY_CONTRACT)', () => {
  it('[the-engine-r16, the-record-r10] state: a bootstrap lands in the verb, the data script, the driver, and the posix file', async () => {
    const sb = stage('posix', 'chain-state');
    await landsEveryLayer(sb, `${U}/state`, 'the chain objective',
      () => unit(sb, 'bootstrap', U, 'the chain objective'),
      () => unit(sb, 'list'),
      () => data(sb, 'session.load', [U]));
  });

  it('[the-engine-r16, the-record-r10] backlog: a task add lands every way', async () => {
    const sb = fresh(seeded);
    await landsEveryLayer(sb, `${U}/backlog`, 'the chain task',
      () => unit(sb, 'task', 'add', U, 'vt1', '--objective=the chain task'),
      () => unit(sb, 'task', 'show', U, 'vt1'),
      () => data(sb, 'task.get', [U, 'vt1']));
  });

  it('[the-engine-r16, the-record-r10] journal: a record lands every way', async () => {
    const sb = fresh(seeded);
    const slug = `${DATE}-chain-entry`;
    await landsEveryLayer(sb, `${U}/journal`, 'the chain entry',
      () => unit(sb, 'record', U, `--slug=${slug}`, '--what=the chain entry'),
      () => unit(sb, 'entry', 'show', U, slug),
      () => data(sb, 'entry.get', [U, slug]));
  });

  it('[the-engine-r16, the-record-r10] knowledge: a finding add lands every way', async () => {
    const sb = fresh(seeded);
    await landsEveryLayer(sb, `${U}/knowledge`, 'the chain finding',
      () => unit(sb, 'finding', 'add', U, 'CHAIN_FINDING', '--summary=the chain finding'),
      () => unit(sb, 'finding', 'show', U, 'CHAIN_FINDING'),
      () => data(sb, 'finding.get', [U, 'CHAIN_FINDING']));
  });














});


























