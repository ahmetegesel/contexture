import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, beforeAll, expect } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { driverOp } from '../support/driver';
import { exec } from '../support/exec';
import { shimPath } from '../support/plants';
import { stage } from '../support/stage';
import { batchPayload, listAnswer } from '../support/store';
import { answer } from '../support/wire';

const resolver = (sb: string) => join(sb, '.contexture/storage/scripts/driver-resolver');
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}) =>
  exec(resolver(sb), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });

// the unit namespace as the posix driver stores it under the record root: units of 30 keys
// each, the four unit artifacts and nine lanes, eight of three artifacts and the ninth of two
function plantUnits(sb: string, units: number): void {
  for (let u = 1; u <= units; u++) {
    const unit = join(sb, RECORD_ROOT, `u${String(u).padStart(4, '0')}`);
    mkdirSync(unit, { recursive: true });
    for (const a of ['state', 'backlog', 'knowledge', 'journal']) writeFileSync(join(unit, `${a}.md`), 'v\n');
    for (let l = 1; l <= 9; l++) {
      const lane = join(unit, 'lanes', `l${l}`);
      mkdirSync(lane, { recursive: true });
      for (const a of ['recipe', 'journal', 'report'].slice(0, l < 9 ? 3 : 2)) writeFileSync(join(lane, `${a}.md`), 'v\n');
    }
  }
}

describe('the posix batch reads the folders its keys touch, never the namespace', () => {
  const KEYS = 33_510;
  let shims: string;
  let large: string;
  const listed = (stdout: string): string[] => JSON.parse(stdout).keys;
  beforeAll(async () => {
    shims = shimPath();
    large = stage('posix', 'walk-large');
    plantUnits(large, KEYS / 30);
    expect(listed((await rsv(large, ['store.list', 'unit'])).stdout)).toHaveLength(KEYS);
  }, 180_000);

  // every external command of one call by name
  async function calls(sb: string, args: readonly string[], input = ''): Promise<string[]> {
    const log = join(sb, 'calls.log');
    writeFileSync(log, '');
    const r = await rsv(sb, args, input, { PATH: shims, SHIM_LOG: log });
    expect(r.code, r.stderr).toBe(0);
    return readFileSync(log, 'utf8').split('\n').filter(Boolean);
  }
  const put = (key: string) => batchPayload([{ action: 'put', key, value: 'v\n' }]);

  // the fastest of three runs of one direct driver call, in ms, the child's own time, the launch
  // log's tree walks and line write left out
  async function fastest(sb: string, fn: string, args: readonly string[], input = ''): Promise<number> {
    const times: number[] = [];
    for (let i = 0; i < 3; i++) {
      const r = await driverOp(sb, 'posix', fn, args, input);
      expect(r.code).toBe(0);
      times.push(r.durationMs);
    }
    return Math.min(...times);
  }

  it('[the-engine-r-kvr01] a one action unit batch into 33510 keys starts no process, as into a namespace of 0 keys, and takes a fraction of a whole namespace listing\'s time', { timeout: 120_000 }, async () => {
    const zero = stage('posix', 'walk-zero');
    answer(await rsv(zero, ['store.put', 'unit', 'seed/state'], 'v\n'), 'store.put');
    answer(await rsv(zero, ['store.delete', 'unit', 'seed/state']), 'store.delete');
    expect(listed((await rsv(zero, ['store.list', 'unit'])).stdout)).toEqual([]);
    expect(existsSync(join(zero, RECORD_ROOT)), 'the emptied namespace keeps its root').toBe(true);
    const none = await calls(zero, ['store.batch', 'unit'], put('zbench/state'));
    const full = await calls(large, ['store.batch', 'unit'], put('zbench/state'));
    expect([none, full], 'the native resolver and driver start no process').toEqual([[], []]);
    const batch = await fastest(large, 'store.batch', ['unit'], put('zbench/state'));
    const list = await fastest(large, 'store.list', ['unit']);
    expect(batch, `a batch ${batch.toFixed(1)} ms, a whole listing ${list.toFixed(1)} ms`).toBeLessThan(list / 4);
  });

  it('[the-engine-r-kvr01] a single native put into 33510 keys reads its key\'s folders alone, a fraction of a whole namespace listing\'s time', { timeout: 120_000 }, async () => {
    const single = await fastest(large, 'store.put', ['unit', 'zbench/state'], 'v\n');
    const list = await fastest(large, 'store.list', ['unit']);
    expect(single, `a put ${single.toFixed(1)} ms, a whole listing ${list.toFixed(1)} ms`).toBeLessThan(list / 4);
  });

  it('[the-engine-r-kvr01] a one action write into a stored unit\'s lane starts no process at 30 keys or at 33510', { timeout: 120_000 }, async () => {
    const small = stage('posix', 'walk-small');
    plantUnits(small, 1);
    const one = await calls(small, ['store.batch', 'unit'], put('u0001/lanes/l9/report'));
    const full = await calls(large, ['store.batch', 'unit'], put('u0001/lanes/l9/report'));
    expect([one, full], 'the native resolver and driver start no process').toEqual([[], []]);
  });
});

