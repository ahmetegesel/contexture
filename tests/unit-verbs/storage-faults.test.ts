import { chmodSync, existsSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { launch } from '../support/exec';
import { RECORD_ROOT, lockPath, unitLock } from '../support/drawer';
import { holdLock } from '../support/locks';
import { pictureBefore, unitPicture } from '../support/picture';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, must, run, seedUnit, unit, waitFor } from '../support/unit';
import { refused } from '../support/wire';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals', 'exits');


const scratch = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((f) => f !== 'locks').sort();
const added = (sb: string, before: readonly string[]): string[] => scratch(sb).filter((f) => !before.includes(f));
const RESIDUE = /^(backlog|knowledge|state|journal|payload|rec)\./;
const CEILING_MS = 60_000;
// A held lock is refused after about 60 s: the record's wait is a 60 s wall clock, and a host
// that stretches a 100 ms sleep reaches it later, so the bound leaves room for the wait, never
// for a hang.
const LOCK_WAIT_MS = 300_000;

function groupGone(pid: number): boolean {
  try {
    process.kill(-pid, 0);
    return false;
  } catch {
    return true;
  }
}

describe.concurrent('the unit verbs under storage faults: a read-only store, an interrupt, a killed writer, a held lock', () => {
  let sb0: string;
  // the picture of an untouched copy, taken once: every copy is a byte copy of the seed, so a
  // refusing case compares its own copy's picture after the refusal against this one
  let untouched: string;
  const UNITS = [{ unit: 'w-unit', lanes: ['w-lane'] }];
  const freshBefore = pictureBefore(UNITS);
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'w-unit', 'storage failure unit');
      await must(unit(sb, 'task', 'add', 'w-unit', 'w-a', '--objective=Task A'));
      await must(unit(sb, 'task', 'add', 'w-unit', 'w-b', '--objective=Task B'));
      await must(unit(sb, 'finding', 'add', 'w-unit', 'W_ONE', '--summary=One'));
      await must(createLane(sb, 'w-unit', 'w-lane'));
    }, 'posix', 'faults');
    untouched = await freshBefore(sb0);
  });








  it.skipIf(ROOT_USER)('W-a [the-record-r9, the-record-r12, the-engine-r18]: every typed write on a read-only store exits 2, changes nothing, leaves no temp, and releases the lock', async () => {
    const sb = fresh(sb0);
    const unitDir = join(sb, RECORD_ROOT, 'w-unit');
    const laneDir = join(unitDir, 'lanes/w-lane');
    const files = [unitDir, laneDir].flatMap((d) => readdirSync(d).filter((f) => f.endsWith('.md')).map((f) => join(d, f)));
    const residue = scratch(sb).filter((f) => RESIDUE.test(f)).length;
    const modes = [...[unitDir, laneDir], ...files].map((p) => [p, statSync(p).mode & 0o777] as const);
    for (const f of files) chmodSync(f, 0o444);
    for (const d of [unitDir, laneDir]) chmodSync(d, 0o555);
    try {
      expect((await unit(sb, 'task', 'add', 'w-unit', 'w-c', '--objective=Task C')).code).toBe(2);
      expect((await unit(sb, 'task', 'start', 'w-unit', 'w-a')).code).toBe(2);
      expect((await unit(sb, 'task', 'complete', 'w-unit', 'w-b', '--evidence=never lands')).code).toBe(2);
      expect((await unit(sb, 'finding', 'add', 'w-unit', 'W_TWO', '--summary=Two')).code).toBe(2);
      expect((await lane(sb, 'record', 'w-unit', 'w-lane', '--what=never lands')).code).toBe(2);
    } finally {
      for (const [p, mode] of modes) chmodSync(p, mode);
    }
    expect(await unitPicture(sb, 'w-unit', ['w-lane'])).toBe(untouched);
    expect(scratch(sb).filter((f) => RESIDUE.test(f)).length).toBe(residue);
    expect((await unit(sb, 'task', 'start', 'w-unit', 'w-a')).code).toBe(0);
  });

  it('K [the-engine-r18]: a TERM on a natively answered verb waiting on a held unit lock exits 143 and leaves no scratch once the drawer settles', async () => {
    const sb = fresh(sb0);
    const release = holdLock(sb, unitLock('w-unit'), 'live');
    const before = scratch(sb);
    const method = launch(CTX, ['unit', 'task', 'start', 'w-unit', 'w-a'], { cwd: sb, group: true });
    await new Promise((done) => setTimeout(done, 1500));
    method.signal('SIGTERM');
    const r = await method.result;
    release();
    expect(r.code).toBe(143);
    expect(await waitFor(() => added(sb, before).length === 0, CEILING_MS)).toBe(true);
    expect((await unit(sb, 'task', 'show', 'w-unit', 'w-a')).stdout).toContain('STATUS: TODO');
  });

  it('K2 [the-engine-r18]: a TERM on a task verb holding the turn exits 143, removes the lock it held, and lands nothing', async () => {
    const sb = fresh(sb0);
    const lock = lockPath(sb, unitLock('w-unit'));
    const before = scratch(sb);
    // the stop holds the verb inside its batch after its first action, so the verb stands with its
    // turn and its stage taken
    const writer = launch(CTX, ['unit', 'task', 'start', 'w-unit', 'w-a'], { cwd: sb, group: true, env: { CTX_BATCH_TEST_STOP: 'action:1' } });
    expect(await waitFor(() => existsSync(join(lock, 'pid')) && /^\d+$/.test(readFileSync(join(lock, 'pid'), 'utf8').trim()), CEILING_MS)).toBe(true);
    expect(await waitFor(() => readdirSync(join(sb, '.contexture/tmp')).some((f) => f.startsWith('store-batch.')), CEILING_MS)).toBe(true);
    writer.signal('SIGTERM');
    const r = await writer.result;
    expect(r.code).toBe(143);
    expect(r.signal).toBeNull();
    expect(await waitFor(() => !existsSync(lock), CEILING_MS)).toBe(true);
    expect(added(sb, before)).toEqual([]);
    expect((await unit(sb, 'task', 'show', 'w-unit', 'w-a')).stdout).toContain('STATUS: TODO');
  });

  it('the scratch filter sees a planted file and reads it as added', async () => {
    const sb = fresh(sb0);
    const before = scratch(sb);
    writeFileSync(join(sb, '.contexture/tmp/planted-scratch'), 'x\n');
    expect(scratch(sb)).toContain('planted-scratch');
    expect(added(sb, before)).toEqual(['planted-scratch']);
  });

  it('KR-a [the-engine-r18]: a SIGKILLed holder leaves its pid in the lock; the next writer removes the stale lock and lands', async () => {
    const sb = fresh(sb0);
    const lock = lockPath(sb, unitLock('w-unit'));
    const holder = launch('sh', ['-c', 'mkdir -p "$(dirname "$1")" && mkdir "$1" && printf "%s\\n" "$$" > "$1/pid" && sleep 30', 'kr-holder', lock], { cwd: sb, group: true });
    expect(await waitFor(() => existsSync(join(lock, 'pid')) && readFileSync(join(lock, 'pid'), 'utf8').trim() !== '', CEILING_MS)).toBe(true);
    expect(readFileSync(join(lock, 'pid'), 'utf8').trim()).toBe(String(holder.child.pid));
    // the positive control: the group is seen alive before the kill, so the after-stop absence
    // below discriminates
    expect(groupGone(holder.child.pid!), 'the live group reads alive').toBe(false);
    holder.signal('SIGKILL');
    expect(await waitFor(() => groupGone(holder.child.pid!), CEILING_MS)).toBe(true);
    await holder.result;
    expect(() => process.kill(holder.child.pid!, 0)).toThrow();
    expect((await unit(sb, 'task', 'start', 'w-unit', 'w-a')).code).toBe(0);
    expect(existsSync(lock)).toBe(false);
    expect((await unit(sb, 'task', 'show', 'w-unit', 'w-a')).stdout).toContain('IN_PROGRESS');
  });



















  it('KR-c [the-engine-r6, the-engine-r20]: a natively answered writer killed while waiting leaves no scratch root, and the next dispatch lands', async () => {
    const sb = fresh(sb0);
    const release = holdLock(sb, unitLock('w-unit'), 'live');
    const before = scratch(sb);
    const writer = launch(CTX, ['unit', 'task', 'start', 'w-unit', 'w-a'], { cwd: sb, group: true });
    await new Promise((done) => setTimeout(done, 1500));
    writer.signal('SIGKILL');
    await writer.result;
    expect(await waitFor(() => groupGone(writer.child.pid!), CEILING_MS)).toBe(true);
    release();
    expect(added(sb, before).filter((f) => f.startsWith('verb.'))).toEqual([]);
    expect((await unit(sb, 'task', 'start', 'w-unit', 'w-a')).code).toBe(0);
    expect(added(sb, before)).toEqual([]);
  });

  it.skipIf(ROOT_USER)('[the-record-r9, the-engine-r21] a write whose workspace tmp can hold no scratch refuses rc 2 and changes nothing', async () => {
    const sb = fresh(sb0);
    const tmp = join(sb, '.contexture/tmp');
    const before = scratch(sb);
    const tmpMode = statSync(tmp).mode & 0o777;
    chmodSync(tmp, 0o555);
    let r;
    try {
      r = await unit(sb, 'task', 'start', 'w-unit', 'w-a');
    } finally {
      chmodSync(tmp, tmpMode);
    }
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toMatch(/cannot create a scratch folder/);
    expect(await unitPicture(sb, 'w-unit', ['w-lane'])).toBe(untouched);
    expect(added(sb, before)).toEqual([]);
  });


























  it.skipIf(ROOT_USER)('[the-record-r9, the-engine-r21] a unit whose state is gone refuses at once on the failed group read with its storage line rather than unit not found, and a lane read\'s unreadable artifact with its own storage line', async ({ onTestFinished }) => {
    const sb = fresh(sb0);
    const dir = join(sb, RECORD_ROOT, 'w-unit');
    rmSync(join(dir, 'state.md'));
    chmodPlant(join(dir, 'backlog.md'), 0o000, 0o644, onTestFinished);
    refused(await unit(sb, 'task', 'show', 'w-unit', 'w-a'), 'task.get', 2, 'ERR_STORAGE_READ', "cannot read key 'w-unit/backlog' in namespace 'unit'");
    chmodPlant(join(dir, 'lanes/w-lane/recipe.md'), 0o000, 0o644, onTestFinished);
    refused(await lane(sb, 'show', 'w-unit', 'w-lane', 'recipe'), 'lane.get', 2, 'ERR_STORAGE_READ', "cannot read key 'w-unit/lanes/w-lane/recipe' in namespace 'unit'");
  });

  it.skipIf(ROOT_USER)('[the-record-r13, the-engine-r21] ctx unit search --unit keeps the refusals of the reads it narrowed: a CLOSED unit\'s unreadable backlog refuses with the search.query line, and a unit whose state is gone refuses unit not found before an unreadable part', async ({ onTestFinished }) => {
    const sb = fresh(sb0);
    const dir = join(sb, RECORD_ROOT, 'w-unit');
    await must(unit(sb, 'close', 'w-unit'));
    chmodPlant(join(dir, 'backlog.md'), 0o000, 0o644, onTestFinished);
    refused(await unit(sb, 'search', 'Task', '--unit=w-unit'), 'search.query', 2, 'ERR_STORAGE_READ', "cannot read key 'w-unit/backlog' in namespace 'unit'");
    rmSync(join(dir, 'state.md'));
    refused(await unit(sb, 'search', 'Task', '--unit=w-unit'), 'search.query', 1, 'ERR_ENTITY_NOT_FOUND', "unit 'w-unit' not found");
  });

});

const READ_ROWS: readonly [string, string[], string][] = [
  ['state', ['unit', 'list'], 'session.active'],
  ['state', ['unit', 'load', 'r-unit'], 'session.load'],
  ['state', ['unit', 'board', 'r-unit'], 'session.board'],
  ['state', ['unit', 'search', 'probe', '--unit=r-unit'], 'session.active'],
  ['journal', ['unit', 'load', 'r-unit'], 'session.load'],
  ['journal', ['unit', 'board', 'r-unit'], 'session.board'],
];

const LOCKED = "the storage layer's namespace 'unit' is locked (60 s timeout)";

describe.concurrent('a record function whose store call refuses: its own one line, carrying the store\'s message and code', () => {
  let snap: string;
  // the picture of an untouched copy, taken once, as above
  let untouched: string;
  const UNITS = [{ unit: 'r-unit' }];
  const freshBefore = pictureBefore(UNITS);
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await seedUnit(sb, 'r-unit', 'store refusal unit');
      await must(unit(sb, 'record', 'r-unit', '--what=a seeded entry'));
    }, 'posix', 'store-refusal');
    untouched = await freshBefore(snap);
  });

  it('the picture taken once is the picture of every untouched copy, and a write that lands changes it', async () => {
    const sb = fresh(snap);
    expect(await unitPicture(sb, 'r-unit')).toBe(untouched);
    await must(unit(sb, 'record', 'r-unit', '--what=a write that lands'));
    expect(await unitPicture(sb, 'r-unit')).not.toBe(untouched);
  });

  for (const [artifact, argv, fn] of READ_ROWS) {
    it.skipIf(ROOT_USER)(`[the-engine-r21] an unreadable ${artifact} through ctx ${argv.join(' ')} refuses rc 2 with the ${fn} line alone, the store's message and code, never the store's own line`, async ({ onTestFinished }) => {
      const sb = fresh(snap);
      chmodPlant(join(sb, RECORD_ROOT, 'r-unit', `${artifact}.md`), 0o000, 0o644, onTestFinished);
      refused(await run(sb, argv), fn, 2, 'ERR_STORAGE_READ', `cannot read key 'r-unit/${artifact}' in namespace 'unit'`);
    });
  }
});
