import { createHash } from 'node:crypto';
import { closeSync, cpSync, existsSync, openSync, readdirSync, readFileSync, readSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { driverPath } from '../support/driver';
import { FIXTURE_PLACE, lockPath, namespaceLock } from '../support/drawer';
import { exec, launch, type Launched, type Run } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { ROOT_USER } from '../support/plants';
import { alive, killGroupIfOurs } from '../support/procs';
import { fresh, seed } from '../support/snapshot';
import { FIXTURE_PACKAGE, stage, stageFormatOne } from '../support/stage';
import { type Action, batchPayload, store } from '../support/store';
import { put, treeState } from '../support/tree';
import { answer, b64 } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals');


// a native posix batch SIGKILLed through its commit: the next writer of the namespace rolls the
// dead writer's batch back from the undo log in its stage, so the namespace reads byte equal to
// before the batch (or to after it once its commit point passed), with no stage and no lock left

const NS = 'crash';
const N = 3000;
// The four kill cases read 184 to 218 s alone and 310 to 318 s under a concurrent suite, so the
// old 300 s bound turned load into a false timeout. The bound is 600 s and these cases are named
// heavy: they run one at a time, never in the fast set (fast-heavy-split).
const CASE_BOUND_MS = 600_000;
// A witness that never sees its file must still stop on its own. One batch call is bounded at
// 90 s by the harness, so a witness past that bound has nothing left to kill; the bound sits
// above it and far below the case bound, so a stuck witness cannot outlive its case by long.
const WITNESS_BOUND_MS = 120_000;
const key = (i: number): string => `f${String(i % 30).padStart(2, '0')}/k${i}`;
const sha = (v: string | Buffer): string => createHash('sha256').update(v).digest('hex');
const SEEDED: Action[] = Array.from({ length: N }, (_, i) => ({ action: 'put', key: key(i), value: `old ${i}\n` }));

// a conditioned batch: the first half updates keys whose fingerprint the seed holds, the second
// half creates absent keys. A kill through its commit must leave the namespace at before or at
// after, never in between, with every condition's effect all or nothing.
const COND_N = 300;
const COND_SEEDED: Action[] = SEEDED.slice(0, COND_N);
const COND_ACTIONS: Action[] = [
  ...COND_SEEDED.slice(0, 150).map((a, i): Action => ({ action: 'put', key: a.key, value: `cond ${i}\n` })),
  ...Array.from({ length: 150 }, (_, i): Action => ({ action: 'put', key: `c${Math.floor(i / 10)}/k${i}`, value: `created ${i}\n` })),
];
const COND_EXPECT: string[] = [...COND_SEEDED.slice(0, 150).map((_, i) => sha(`old ${i}\n`)), ...Array.from({ length: 150 }, () => 'absent')];

function condWire(actions: readonly Action[], expects: readonly string[]): string {
  return actions
    .map((a, i) =>
      a.action === 'put'
        ? `action=put\nkey=${a.key}\nif-match=${expects[i]}\nvalue_b64=${b64(a.value)}\n`
        : `action=delete\nkey=${a.key}\nif-match=${expects[i]}\n`,
    )
    .join('');
}

const CASES: Record<string, Action[]> = {
  'puts over existing keys': SEEDED.map((a, i) => ({ action: 'put', key: a.key, value: `new ${i}\n`.repeat(1 + (i % 3)) })),
  'puts into new folders': Array.from({ length: N }, (_, i) => ({ action: 'put', key: `n${Math.floor(i / 10)}/deep/k${i}`, value: `fresh ${i}\n` })),
  deletes: SEEDED.map((a) => ({ action: 'delete', key: a.key })),
  mixed: [
    ...Array.from({ length: 1000 }, (_, i): Action => ({ action: 'put', key: key(i), value: `over ${i}\n` })),
    ...Array.from({ length: 1000 }, (_, i): Action => ({ action: 'put', key: `m${Math.floor(i / 10)}/k${i}`, value: `made ${i}\n` })),
    ...Array.from({ length: 1000 }, (_, i): Action => ({ action: 'delete', key: key(1000 + i) })),
    { action: 'put', key: 'm0/twice', value: 'one\n' },
    { action: 'put', key: 'm0/twice', value: 'two\n' },
    { action: 'put', key: 'm0/brief', value: 'brief\n' },
    { action: 'delete', key: 'm0/brief' },
    { action: 'delete', key: key(2000) },
    { action: 'put', key: key(2000), value: 'back\n' },
  ],
};

// kill points: ms after the batch's records land in its log (its backups and its sync, before any
// act); right after action k took effect, k spread through the acts, where the driver's own test
// stop blocks after the effect until the test kills it; and a few ms after the last action took
// effect (past the commit point)
const AFTER_RECORDS = [0, 5];
const AT_ACTION = (n: number): number[] => [1, 2, 10, 50, 200, 500, 1000, 1500, 2000, 2500, n - 50, n - 5, n].filter((k) => k >= 1 && k <= n);
const AFTER_LAST = [1, 3, 8];

const tmp = (sb: string): string => join(sb, '.contexture/tmp');
const stages = (sb: string): string[] => readdirSync(tmp(sb)).filter((n) => n.startsWith('store-batch.'));
const lines = (p: string): number => (existsSync(p) ? readFileSync(p, 'utf8').split('\n').length - 1 : 0);
const marker = (sb: string): string | undefined =>
  stages(sb).flatMap((s) => ['log', 'done', 'gone'].filter((m) => existsSync(join(tmp(sb), s, m))))[0];
const state = (sb: string): string => treeState(join(sb, NS));
const without = (s: string, top: string): string => s.split('\n').filter((l) => !l.startsWith(`${top}/`)).join('\n');
// the log holds a record past its header: its first 4 KiB read, two newlines or more
function recorded(log: string): boolean {
  try {
    const fd = openSync(log, 'r');
    const b = Buffer.alloc(4096);
    const n = readSync(fd, b, 0, b.length, 0);
    closeSync(fd);
    return b.subarray(0, n).toString('latin1').split('\n').length > 2;
  } catch {
    return false;
  }
}

// polled once a millisecond: the kills that need a finer point go through a watcher process
async function until(check: () => boolean, ms = 60_000): Promise<boolean> {
  for (const t0 = Date.now(); Date.now() - t0 < ms; await wait(1)) if (check()) return true;
  return check();
}

interface Landing {
  at: string;
  code: number;
  mark: string | undefined;
  partial: boolean;
}

type Point = { records: number } | { action: number } | { last: number };

// a watcher process that kills the batch's process group once a file matching <dir>/<pattern>
// has stood and then gone, polling with the shell's own test so the kill never waits on the
// test's event loop; launched before the test awaits anything, so it sees the file appear. The
// launch is the harness's tracked one with its own bound: the file sweep stops it with the file,
// and a run that is killed leaves a witness that dies at its bound instead of busy looping.
const killWhenGone = (sb: string, dir: string, pattern: string, pgid: number | undefined, bound = WITNESS_BOUND_MS): Launched => {
  const watcher = launch('/bin/sh', ['-c', `v=; until [ -n "$v" ]; do for f in "$1"/$2; do [ -e "$f" ] && v=$f; done; done; while [ -e "$v" ]; do :; done; ${killGroupIfOurs('$3')}`, 'sh', dir, pattern, String(pgid)], { cwd: sb, group: true, timeout: bound });
  // a witness stopped by its bound or by the case is expected, not a failed assertion
  void watcher.result.catch(() => undefined);
  return watcher;
};

const stopWatcher = (watcher: Launched | undefined): void => {
  if (!watcher) return;
  try {
    watcher.signal('SIGKILL');
  } catch {
    // its bound already stopped it
  }
};

// action k took effect once its staged value left the stage (a put) or its key's file is gone
// (a delete): the folder and the name pattern a watcher polls
function effect(sb: string, actions: readonly Action[], k: number): [string, string] {
  const x = actions[k - 1];
  return x.action === 'put' ? [tmp(sb), `store-batch.*/val.${k}`] : [join(sb, NS, dirname(x.key)), `${basename(x.key)}.md`];
}

const recordedAny = (sb: string): boolean => stages(sb).some((s) => recorded(join(tmp(sb), s, 'log')) || existsSync(join(tmp(sb), s, 'done')));

// a put batch held at action k by CTX_BATCH_TEST_STOP: wait until a stage is present and
// recorded with its staged value for the action gone, then dwell 400 ms, past the measured
// natural completion (about 152 ms for the direct batch and 249 ms for the mover copy), and
// prove the process is still alive holding its result unsettled and exit code null before the
// kill, so a missing stop finishes and reads red here. The dwell alone catches a missing stop;
// the dead stage assertions after the kill pin the kill point at action k itself.
async function heldAtPut(sb: string, k: number, l: Launched, settled: () => boolean, stop: string): Promise<void> {
  const gone = (): boolean => {
    if (!recordedAny(sb)) return false;
    const st = stages(sb);
    return st.length > 0 && st.every((s) => !existsSync(join(tmp(sb), s, `val.${k}`)));
  };
  await until(() => settled() || gone());
  await wait(400);
  expect(alive(l.child.pid ?? 0), `the process still held at ${stop}`).toBe(true);
  expect(settled(), `the process still held at ${stop}`).toBe(false);
  expect(l.child.exitCode, `the process still held at ${stop}`).toBeNull();
}

// a put-only batch of `last` actions SIGKILLed at action k: the dead stage's put steps moved
// val.1 through val.k to their destinations and stopped there, so the stage still holds
// val.k+1 through val.last and lacks val.1 through val.k
function expectDeadActionPut(sb: string, k: number, last: number): void {
  const dead = stages(sb);
  expect(dead, 'the killed batch left its stage').toHaveLength(1);
  const vals = readdirSync(join(tmp(sb), dead[0]))
    .filter((n) => /^val\.\d+$/.test(n))
    .map((n) => Number(n.slice(4)))
    .sort((a, b) => a - b);
  expect(vals, `the dead stage holds val.${k + 1} through val.${last}`).toEqual(Array.from({ length: last - k }, (_, i) => k + 1 + i));
  for (let j = 1; j <= k; j++) expect(vals, `the dead stage lacks val.${j}`).not.toContain(j);
}

// one batch launched and SIGKILLed at its kill point; the namespace right after the kill is read
// back against the states before and after the batch
async function killAt(sb: string, actions: readonly Action[], at: Point, before: string, after: string, wire = batchPayload(actions)): Promise<Landing> {
  const stop = 'action' in at ? `action:${at.action}` : undefined;
  const { result, signal, child } = launch(driverPath(sb, 'posix'), ['store.batch', NS], { cwd: sb, input: wire, group: true, ...(stop ? { env: { CTX_BATCH_TEST_STOP: stop } } : {}) });
  let settled = false;
  void result.then(() => (settled = true));
  const kill = (): void => {
    try {
      signal('SIGKILL');
    } catch {
      // the batch already ended: it landed whole
    }
  };
  if ('action' in at) {
    const [dir, name] = effect(sb, actions, at.action);
    const gone = (): boolean => {
      if (!recordedAny(sb)) return false;
      const st = stages(sb);
      if (st.length === 0) return false;
      return name.includes('*') ? st.every((s) => !existsSync(join(tmp(sb), s, `val.${at.action}`))) : !existsSync(join(dir, name));
    };
    await until(() => settled || gone());
    // without the action stop the commit finishes quickly; dwell past that and prove the
    // driver is still holding at the action before the kill, so a missing stop reads red here
    await wait(150);
    expect(alive(child.pid ?? 0), `the driver still held at ${stop}`).toBe(true);
    expect(settled, `the driver still held at ${stop}`).toBe(false);
    expect(child.exitCode, `the driver still held at ${stop}`).toBeNull();
    kill();
  } else if ('records' in at) {
    await until(() => settled || recordedAny(sb));
    await wait(at.records);
    kill();
  } else if ('last' in at) {
    const [dir, name] = effect(sb, actions, actions.length);
    const gone = (): boolean => (name.includes('*') ? stages(sb).every((s) => !existsSync(join(tmp(sb), s, `val.${actions.length}`))) : !existsSync(join(dir, name)));
    await until(() => settled || (recordedAny(sb) && gone()));
    await wait(at.last);
    kill();
  }
  const r: Run = await result;
  const now = state(sb);
  const label = 'action' in at ? `right after action ${at.action}` : 'records' in at ? `${at.records} ms after the records` : `${at.last} ms after the last action`;
  return { at: label, code: r.code, mark: marker(sb), partial: now !== before && now !== after };
}

describe.skipIf(ROOT_USER)('a native batch SIGKILLed through its commit', { concurrent: true }, () => {
  let seeded: string;
  let condSeeded: string;
  let condAfter: string;
  const afters: Record<string, string> = {};
  beforeAll(async () => {
    seeded = await seed(async (sb) => {
      dataFile(sb, 'extensions', NS, 'root: crash\nsuffix: .md\nkey: <a>/<rest...>\n');
      answer(await store(sb, 'posix').batch(NS, SEEDED), 'store.batch');
    }, 'posix', 'batch-crash');
    for (const [name, actions] of Object.entries(CASES)) {
      const sb = fresh(seeded);
      answer(await store(sb, 'posix').batch(NS, actions), 'store.batch');
      afters[name] = state(sb);
    }
    condSeeded = await seed(async (sb) => {
      dataFile(sb, 'extensions', NS, 'root: crash\nsuffix: .md\nkey: <a>/<rest...>\n');
      answer(await store(sb, 'posix').batch(NS, COND_SEEDED), 'store.batch');
    }, 'posix', 'batch-crash-cond');
    const landed = fresh(condSeeded);
    answer(await store(landed, 'posix').batch(NS, condWire(COND_ACTIONS, COND_EXPECT)), 'store.batch');
    condAfter = state(landed);
  });

  for (const [name, actions] of Object.entries(CASES)) {
    it(`[the-engine-r18] ${name}: the next put leaves the namespace byte equal to before the batch, or to after it once its commit point passed, with no stage and no lock left`, { timeout: CASE_BOUND_MS }, async () => {
      const before = state(seeded);
      const after = afters[name];
      expect(after).not.toBe(before);
      const landings: Landing[] = [];
      const points: Point[] = [...AFTER_RECORDS.map((records) => ({ records })), ...AT_ACTION(actions.length).map((action) => ({ action })), ...AFTER_LAST.map((last) => ({ last }))];
      for (const at of points) {
        const sb = fresh(seeded);
        const l = await killAt(sb, actions, at, before, after);
        landings.push(l);
        expect([0, 137], `rc ${l.code} killed ${l.at}`).toContain(l.code);
        answer(await store(sb, 'posix').put(NS, 'z/next', 'next\n'), 'store.put');
        const want = l.mark === 'log' ? before : after;
        expect(without(state(sb), 'z'), `killed ${l.at} with the marker ${l.mark ?? 'gone'}`).toBe(want);
        expect(readFileSync(join(sb, NS, 'z/next.md'), 'utf8')).toBe('next\n');
        expect(stages(sb), `a stage is left, killed ${l.at}`).toEqual([]);
        expect(existsSync(lockPath(sb, namespaceLock(NS))), `a lock is left, killed ${l.at}`).toBe(false);
      }
      expect(landings.filter((l) => l.code === 137 && l.mark === 'log' && l.partial).length, `kills that left a partial batch: ${JSON.stringify(landings)}`).toBeGreaterThanOrEqual(3);
    });
  }

  it('[the-engine-r18] a live writer\'s stage is never touched: a batch stopped while it waits for the lock keeps its staged values through another writer\'s recovery, then lands whole', { timeout: 120_000 }, async () => {
    const sb = fresh(seeded);
    const before = state(seeded);
    const holder = launch(driverPath(sb, 'posix'), ['store.put', NS, 'z/hold'], { cwd: sb, input: null, group: true });
    expect(await until(() => existsSync(lockPath(sb, namespaceLock(NS))))).toBe(true);
    const actions = CASES['puts over existing keys'];
    const batch = launch(driverPath(sb, 'posix'), ['store.batch', NS], { cwd: sb, input: batchPayload(actions), group: true });
    const staged = () => stages(sb).some((s) => readdirSync(join(tmp(sb), s)).filter((f) => f.startsWith('val.')).length === actions.length);
    expect(await until(staged)).toBe(true);
    batch.signal('SIGSTOP');
    try {
      holder.child.stdin?.end('held\n');
      answer(await holder.result, 'store.put');
      answer(await store(sb, 'posix').put(NS, 'z/next', 'next\n'), 'store.put');
      expect(stages(sb)).toHaveLength(1);
      const [s] = stages(sb);
      expect(readdirSync(join(tmp(sb), s)).filter((f) => f.startsWith('val.'))).toHaveLength(actions.length);
      expect(lines(join(tmp(sb), s, 'log')), 'the live writer\'s log holds its header alone').toBe(1);
      expect(without(state(sb), 'z')).toBe(before);
    } finally {
      batch.signal('SIGCONT');
    }
    answer(await batch.result, 'store.batch');
    expect(without(state(sb), 'z')).toBe(afters['puts over existing keys']);
    expect(stages(sb)).toEqual([]);
  });

  it('[the-engine-r18] a conditioned batch SIGKILLed through its commit: the next put leaves the namespace byte equal to before, or to after once its conditions all landed, with no stage and no lock left', { timeout: CASE_BOUND_MS }, async () => {
    const before = state(condSeeded);
    expect(condAfter).not.toBe(before);
    const wire = condWire(COND_ACTIONS, COND_EXPECT);
    const landings: Landing[] = [];
    const points: Point[] = [...AFTER_RECORDS.map((records) => ({ records })), ...AT_ACTION(COND_ACTIONS.length).map((action) => ({ action })), ...AFTER_LAST.map((last) => ({ last }))];
    for (const at of points) {
      const sb = fresh(condSeeded);
      const l = await killAt(sb, COND_ACTIONS, at, before, condAfter, wire);
      landings.push(l);
      expect([0, 137], `rc ${l.code} killed ${l.at}`).toContain(l.code);
      answer(await store(sb, 'posix').put(NS, 'z/next', 'next\n'), 'store.put');
      const want = l.mark === 'log' ? before : condAfter;
      expect(without(state(sb), 'z'), `killed ${l.at} with the marker ${l.mark ?? 'gone'}`).toBe(want);
      expect(readFileSync(join(sb, NS, 'z/next.md'), 'utf8')).toBe('next\n');
      expect(stages(sb), `a stage is left, killed ${l.at}`).toEqual([]);
      expect(existsSync(lockPath(sb, namespaceLock(NS))), `a lock is left, killed ${l.at}`).toBe(false);
    }
    // the null check: the kills must have interrupted a partial conditioned batch, or a tree
    // without recovery would pass this case while proving nothing
    expect(landings.filter((l) => l.code === 137 && l.mark === 'log' && l.partial).length, `kills that left a partial conditioned batch: ${JSON.stringify(landings)}`).toBeGreaterThanOrEqual(3);
  });

  it('[the-engine-r18] a conflicting condition refuses a conditioned batch whole: a valid first action does not land, no stage and no lock stay', { timeout: 60_000 }, async () => {
    const sb = fresh(condSeeded);
    const before = state(sb);
    const actions: Action[] = [
      { action: 'put', key: COND_SEEDED[0].key, value: 'one\n' },
      { action: 'put', key: COND_SEEDED[1].key, value: 'two\n' },
    ];
    const stale = condWire(actions, [sha('old 0\n'), sha('not the stored value\n')]);
    const r = await store(sb, 'posix').batch(NS, stale);
    expect([r.code, r.stderr]).toEqual([1, "store.batch: error: action 2 (put 'f01/k1'): key 'f01/k1' changed since the read (ERR_CONFLICT)\n"]);
    expect(state(sb), 'the refused first action left no write').toBe(before);
    expect(stages(sb), 'the refusal left no partial stage').toEqual([]);
    expect(existsSync(lockPath(sb, namespaceLock(NS))), 'the refusal left no lock').toBe(false);
  });

  it('[the-engine-r18] an absent condition meeting a stored key refuses the conditioned batch whole: no write and no stage', { timeout: 60_000 }, async () => {
    const sb = fresh(condSeeded);
    const before = state(sb);
    const actions: Action[] = [
      { action: 'put', key: COND_SEEDED[0].key, value: 'one\n' },
      { action: 'put', key: COND_SEEDED[1].key, value: 'two\n' },
    ];
    const present = condWire(actions, ['absent', 'absent']);
    const r = await store(sb, 'posix').batch(NS, present);
    expect([r.code, r.stderr]).toEqual([1, "store.batch: error: action 1 (put 'f00/k0'): key 'f00/k0' already exists in namespace 'crash' (ERR_ENTITY_EXISTS)\n"]);
    expect(state(sb), 'the refused absent condition left no write').toBe(before);
    expect(stages(sb), 'the refusal left no partial stage').toEqual([]);
    expect(existsSync(lockPath(sb, namespaceLock(NS))), 'the refusal left no lock').toBe(false);
  });

  it('[the-engine-r18] the kill witness is bounded: a witness whose file never appears is stopped at its own bound, not left spinning', { timeout: 60_000 }, async () => {
    const sb = fresh(seeded);
    const watcher = killWhenGone(sb, join(sb, 'never'), '*.md', undefined, 500);
    const pid = watcher.child.pid;
    expect(pid, 'the witness has no pid').toBeTypeOf('number');
    await wait(250);
    expect(alive(pid ?? 0), 'the witness ended before its bound').toBe(true);
    await wait(3_000);
    expect(alive(pid ?? 0), 'the witness outlived its bound as an orphan').toBe(false);
    stopWatcher(watcher);
  });

  it('[the-engine-r-mov01] a store-move copy into posix SIGKILLed in the middle of a batch, then unwound and run again under the move\'s freeze, loses nothing', { timeout: CASE_BOUND_MS }, async () => {
    const sb = stageFormatOne('fixture', 'batch-crash-move');
    dataFile(sb, 'extensions', NS, 'root: crash\nsuffix: .md\nkey: <a>/<rest...>\n');
    for (let i = 0; i < 1000; i++) put(join(sb, FIXTURE_PLACE, NS, `${key(i)}.md`), `kept ${i}\n`);
    const source = treeState(join(sb, FIXTURE_PLACE, NS));
    const release = holdMove(sb, 'posix', 'live', 'fixture');
    const env = { CTX_ROOT: sb, ...moveToken() };
    const engine = join(sb, '.contexture/storage/scripts/store-move');
    try {
      // an early action of batch 1: the mover batches at most 200 puts and the resolver and
      // driver inherit the driver's stop variable, so action 20 holds the first batch while its
      // stage is present; the driver blocks there bounded at 120 s and the kill lands inside it;
      // the dead stage then holds val.21 through val.200 and lacks val.1 through val.20, pinning
      // the kill point at action 20 of that first batch
      const copy = launch(engine, ['copy', 'fixture', 'posix'], { cwd: sb, env: { ...env, CTX_BATCH_TEST_STOP: 'action:20' }, group: true, timeout: 120_000 });
      let settled = false;
      void copy.result.then(() => (settled = true));
      await heldAtPut(sb, 20, copy, () => settled, 'action:20');
      copy.signal('SIGKILL');
      const killed = await copy.result;
      expect(killed.code, `the copy was killed in its first batch [${killed.stdout}${killed.stderr}]`).toBe(137);
      expect(stages(sb), 'the killed batch left its stage').toHaveLength(1);
      expectDeadActionPut(sb, 20, 200);
      expect(existsSync(join(sb, NS)) && treeState(join(sb, NS)) !== '', 'the killed batch left some keys').toBe(true);
      const unwound = await exec(engine, ['unwind', 'posix'], { cwd: sb, env });
      expect([unwound.code, unwound.stderr]).toEqual([0, '']);
      expect(unwound.stdout.split('\n')[0]).toMatch(/^crash: \d+ keys unwound$/);
      expect(stages(sb), 'the unwind\'s listing settled the dead batch first').toEqual([]);
      expect(treeState(join(sb, NS)), 'the target holds no key after the unwind').toBe('');
      const again = await exec(engine, ['copy', 'fixture', 'posix'], { cwd: sb, env, timeout: 120_000 });
      expect([again.code, again.stderr]).toEqual([0, '']);
    } finally {
      release();
    }
    expect(treeState(join(sb, FIXTURE_PLACE, NS)), 'the source is untouched').toBe(source);
    expect(treeState(join(sb, NS)), 'the target holds the source byte for byte').toBe(source);
    expect(stages(sb)).toEqual([]);
    expect(existsSync(lockPath(sb, namespaceLock(NS)))).toBe(false);
  });

  it('[the-engine-r-mov01] a batch SIGKILLed in the middle of its commit, then a store-move copy out of posix under the move\'s freeze: the copy reads the namespace as it stood before the batch', { timeout: CASE_BOUND_MS }, async () => {
    const sb = stageFormatOne('posix', 'batch-crash-move-out');
    dataFile(sb, 'extensions', NS, 'root: crash\nsuffix: .md\nkey: <a>/<rest...>\n');
    answer(await store(sb, 'posix').batch(NS, SEEDED.slice(0, 300)), 'store.batch');
    cpSync(join(FIXTURE_PACKAGE, '.contexture/extensions/storage/drivers/fixture'), join(sb, '.contexture/extensions/storage/drivers/fixture'), { recursive: true });
    const before = state(sb);
    const actions = SEEDED.slice(0, 300).map((a, i): Action => ({ action: 'put', key: a.key, value: `late ${i}\n` }));
    // action 20 holds the batch while its stage is present; the driver blocks there bounded at
    // 120 s and the kill lands inside the commit with actions left in the stage; the dead stage
    // then holds val.21 through val.300 and lacks val.1 through val.20, pinning the kill point at
    // action 20 of the 300-action batch
    const batch = launch(driverPath(sb, 'posix'), ['store.batch', NS], { cwd: sb, input: batchPayload(actions), env: { CTX_BATCH_TEST_STOP: 'action:20' }, group: true });
    let settled = false;
    void batch.result.then(() => (settled = true));
    await heldAtPut(sb, 20, batch, () => settled, 'action:20');
    batch.signal('SIGKILL');
    const killed = await batch.result;
    expect(killed.code).toBe(137);
    expect(state(sb), 'the kill left the batch half done').not.toBe(before);
    expectDeadActionPut(sb, 20, 300);
    const release = holdMove(sb, 'fixture', 'live', 'posix');
    try {
      const copy = await exec(join(sb, '.contexture/storage/scripts/store-move'), ['copy', 'posix', 'fixture'], { cwd: sb, env: { CTX_ROOT: sb, ...moveToken() }, timeout: 240_000 });
      expect([copy.code, copy.stderr]).toEqual([0, '']);
      expect(copy.stdout.split('\n')[0]).toBe('crash: 300 keys copied, dumps equal');
    } finally {
      release();
    }
    expect(treeState(join(sb, FIXTURE_PLACE, NS)), 'the target holds the namespace as before the batch').toBe(before);
    expect(state(sb), 'the source reads as before the batch').toBe(before);
    expect(stages(sb)).toEqual([]);
  });
});
