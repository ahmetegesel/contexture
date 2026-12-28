import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { CTX_TEST_CHILD_LOG, CTX_TEST_STORAGE_LOG, readChildren, readLines } from '../support/exec';
import { posixOnly } from '../support/posix';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { fresh, seed } from '../support/snapshot';
import { treeState } from '../support/tree';
import { must, run, seedUnit, unit } from '../support/unit';

const { describe, it } = posixOnly('sh', 'modes');

const SHIM_SOURCE = join(ROOT, 'tests', 'support', 'storage-shim.sh');
const DATA_SHIM_SOURCE = join(ROOT, 'tests', 'support', 'storage-data-shim.sh');
const SHIM_INTERPRETER = '/bin/sh';
const UNIT = 'proof-unit';
const TASK = 'probe-task';
const WRITE_TASK = 'written-task';
const SENTINEL = 'sentinel.counter';
const seeded = async (sb: string): Promise<void> => {
  await seedUnit(sb, UNIT);
  await must(unit(sb, 'task', 'add', UNIT, TASK, '--objective=the probe task'));
};

const outsideRecords = (sb: string): string[] =>
  treeState(sb)
    .split('\n')
    .filter((line) => line !== '' && !line.startsWith(`${RECORD_ROOT}/`))
    .sort();

const readCallLines = (logDir: string): Array<Record<string, unknown>> => {
  const file = join(logDir, `worker-${process.pid}.jsonl`);
  if (!existsSync(file)) return [];
  return readFileSync(file, 'utf8')
    .split('\n')
    .filter((line) => line !== '')
    .map((line) => JSON.parse(line) as Record<string, unknown>)
    .filter((line) => line.kind === 'call');
};

describe('storage counter', () => {
  it('the counter reads what the shim reads on a read and a write, and the env unset run creates no counter, shim or child file', async () => {
    expect(readFileSync(SHIM_SOURCE, 'utf8').split('\n')[0]).toBe(`#!${SHIM_INTERPRETER}`);
    const snap = await seed(seeded, 'posix', 'storage-counter');
    const on = fresh(snap);
    const off = fresh(snap);
    const scratch = sandbox('storage-counter-files');
    const shim = join(scratch, 'driver-resolver');
    const dataShim = join(scratch, 'store-data');
    copyFileSync(SHIM_SOURCE, shim);
    copyFileSync(DATA_SHIM_SOURCE, dataShim);
    chmodSync(shim, 0o755);
    chmodSync(dataShim, 0o755);
    const shimOn = join(scratch, 'shim-on.log');
    const counterOn = join(scratch, 'counter-on.log');
    const childOn = join(scratch, 'child-on.log');
    const envOn = {
      CTX_STORE_RESOLVER: shim,
      STORAGE_SHIM_LOG: shimOn,
      [CTX_TEST_STORAGE_LOG]: counterOn,
      [CTX_TEST_CHILD_LOG]: childOn,
    };
    const offFiles = [join(scratch, 'counter-off.log'), join(scratch, 'shim-off.log'), join(scratch, 'child-off.log')];

    const readOn = await run(on, ['unit', 'get', `${UNIT}/task/${TASK}`], { env: envOn });
    const writeOn = await run(on, ['unit', 'task', 'add', UNIT, WRITE_TASK, '--objective=the counter write'], { env: envOn });
    const readOff = await run(off, ['unit', 'get', `${UNIT}/task/${TASK}`]);
    const writeOff = await run(off, ['unit', 'task', 'add', UNIT, WRITE_TASK, '--objective=the counter write']);

    expect(readOn.code, readOn.stderr).toBe(0);
    expect(writeOn.code, writeOn.stderr).toBe(0);
    expect(readOn.code).toBe(readOff.code);
    expect(readOn.bytes.equals(readOff.bytes)).toBe(true);
    expect(Buffer.from(readOn.stderr).equals(Buffer.from(readOff.stderr))).toBe(true);
    expect(writeOn.code).toBe(writeOff.code);
    expect(writeOn.bytes.equals(writeOff.bytes)).toBe(true);
    expect(Buffer.from(writeOn.stderr).equals(Buffer.from(writeOff.stderr))).toBe(true);

    const counterLines = readLines(counterOn);
    const shimLines = readLines(shimOn);
    expect(counterLines.length).toBeGreaterThan(0);
    expect(counterLines).toEqual(shimLines);
    const batchLines = counterLines.filter((line) => /^store\.batch \d+$/.test(line));
    expect(batchLines.length).toBeGreaterThan(0);
    expect(batchLines.some((line) => /^store\.batch [1-9]\d*$/.test(line))).toBe(true);

    const children = readChildren(childOn);
    expect(children).toBeGreaterThan(0);
    expect(children).toBeGreaterThanOrEqual(counterLines.length);

    for (const file of offFiles) expect(existsSync(file), file).toBe(false);
    expect(outsideRecords(off)).toEqual(outsideRecords(on));
  });

  it('ctx --version makes no storage call and starts no child', async () => {
    const snap = await seed(seeded, 'posix', 'storage-counter-control');
    const sb = fresh(snap);
    const scratch = sandbox('storage-counter-control-files');
    const env = {
      [CTX_TEST_STORAGE_LOG]: join(scratch, 'counter.log'),
      [CTX_TEST_CHILD_LOG]: join(scratch, 'child.log'),
    };
    const version = await run(sb, ['--version'], { env });
    expect(version.code, version.stderr).toBe(0);
    expect(readLines(env[CTX_TEST_STORAGE_LOG])).toEqual([]);
    expect(readChildren(env[CTX_TEST_CHILD_LOG])).toBe(0);
  });

  it('a logged call line carries the counter storage, the shim storage, and the child starts', async () => {
    const snap = await seed(seeded, 'posix', 'storage-counter-log');
    const sb = fresh(snap);
    const shared = (process.env.CTX_TEST_CALL_LOG ?? '') !== '';
    const owned = shared ? null : sandbox('storage-counter-log-files');
    if (owned !== null) process.env.CTX_TEST_CALL_LOG = owned;
    const logDir = (owned ?? process.env.CTX_TEST_CALL_LOG) as string;
    try {
      const before = readCallLines(logDir).length;
      let counterFile: string | null = null;
      let shimFile: string | null = null;
      let childFile: string | null = null;
      if (owned !== null) {
        const ordinal = before + 1;
        counterFile = join(logDir, 'storage-counter', `call-${process.pid}-${ordinal}.log`);
        shimFile = join(logDir, 'storage', `call-${process.pid}-${ordinal}.log`);
        childFile = join(logDir, 'children', `call-${process.pid}-${ordinal}.log`);
        mkdirSync(dirname(counterFile), { recursive: true });
        writeFileSync(counterFile, `${SENTINEL}\n`);
      }
      const got = await run(sb, ['unit', 'get', `${UNIT}/task/${TASK}`]);
      expect(got.code, got.stderr).toBe(0);
      const calls = readCallLines(logDir);
      expect(calls.length).toBeGreaterThanOrEqual(before + 1);
      const line = calls[calls.length - 1]!;
      expect(Array.isArray(line.storage)).toBe(true);
      expect(Array.isArray(line.storage_shim)).toBe(true);
      const storage = line.storage as string[];
      const storageShim = line.storage_shim as string[];
      expect(storageShim.length).toBeGreaterThan(0);
      expect(storage.length).toBeGreaterThanOrEqual(storageShim.length);
      expect(typeof line.children).toBe('number');
      expect(line.children as number).toBeGreaterThanOrEqual(storageShim.length);
      if (owned !== null) {
        expect(counterFile).not.toBeNull();
        expect(shimFile).not.toBeNull();
        expect(childFile).not.toBeNull();
        expect(readLines(counterFile as string)).toEqual(storage);
        expect(readLines(shimFile as string)).toEqual(storageShim);
        expect(readChildren(childFile as string)).toBe(line.children);
        expect(storage[0]).toBe(SENTINEL);
        expect(storage.slice(1)).toEqual(storageShim);
      } else {
        expect(storage).toEqual(storageShim);
      }
      const beforeVersion = readCallLines(logDir).length;
      const version = await run(sb, ['--version']);
      expect(version.code, version.stderr).toBe(0);
      const after = readCallLines(logDir);
      expect(after.length).toBeGreaterThanOrEqual(beforeVersion + 1);
      const control = after[after.length - 1]!;
      expect(control.storage).toEqual([]);
      expect(control.children).toBe(0);
    } finally {
      if (owned !== null) delete process.env.CTX_TEST_CALL_LOG;
    }
  });
});
