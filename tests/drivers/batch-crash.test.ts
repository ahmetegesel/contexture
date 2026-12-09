import { type ChildProcess, spawn } from 'node:child_process';
import { closeSync, cpSync, existsSync, openSync, readdirSync, readFileSync, readSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { driverPath } from '../support/driver';
import { FIXTURE_PLACE, lockPath, namespaceLock } from '../support/drawer';
import { exec, launch, type Run } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { ROOT_USER } from '../support/plants';
import { killGroupIfOurs } from '../support/procs';
import { fresh, seed } from '../support/snapshot';
import { FIXTURE_PACKAGE, stage } from '../support/stage';
import { type Action, batchPayload, store } from '../support/store';
import { put, treeState } from '../support/tree';
import { answer } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals');


// a native posix batch SIGKILLed through its commit: the next writer of the namespace rolls the
// dead writer's batch back from the undo log in its stage, so the namespace reads byte equal to
// before the batch (or to after it once its commit point passed), with no stage and no lock left

const NS = 'crash';
const N = 3000;
const key = (i: number): string => `f${String(i % 30).padStart(2, '0')}/k${i}`;
const SEEDED: Action[] = Array.from({ length: N }, (_, i) => ({ action: 'put', key: key(i), value: `old ${i}\n` }));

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
// act); right after action k took effect, k spread through the acts, seen by a watcher process
// polling the action's file so the test's own event loop never delays the kill; and a few ms
// after the last action took effect (past the commit point)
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
// test's event loop; spawned before the test awaits anything, so it sees the file appear
const killWhenGone = (dir: string, pattern: string, pgid: number | undefined): ChildProcess =>
  spawn('/bin/sh', ['-c', `v=; until [ -n "$v" ]; do for f in "$1"/$2; do [ -e "$f" ] && v=$f; done; done; while [ -e "$v" ]; do :; done; ${killGroupIfOurs('$3')}`, 'sh', dir, pattern, String(pgid)], { stdio: 'ignore' });

// action k took effect once its staged value left the stage (a put) or its key's file is gone
// (a delete): the folder and the name pattern a watcher polls
function effect(sb: string, actions: readonly Action[], k: number): [string, string] {
  const x = actions[k - 1];
  return x.action === 'put' ? [tmp(sb), `store-batch.*/val.${k}`] : [join(sb, NS, dirname(x.key)), `${basename(x.key)}.md`];
}

const recordedAny = (sb: string): boolean => stages(sb).some((s) => recorded(join(tmp(sb), s, 'log')) || existsSync(join(tmp(sb), s, 'done')));

// one batch launched and SIGKILLed at its kill point; the namespace right after the kill is read
// back against the states before and after the batch
async function killAt(sb: string, actions: readonly Action[], at: Point, before: string, after: string): Promise<Landing> {
  const { child, result, signal } = launch(driverPath(sb, 'posix'), ['store.batch', NS], { cwd: sb, input: batchPayload(actions), group: true });
  const watcher = 'action' in at ? killWhenGone(...effect(sb, actions, at.action), child.pid) : undefined;
  let settled = false;
  void result.then(() => (settled = true));
  try {
    if ('records' in at) {
      await until(() => settled || recordedAny(sb));
      await wait(at.records);
      signal('SIGKILL');
    } else if ('last' in at) {
      const [dir, name] = effect(sb, actions, actions.length);
      const gone = (): boolean => (name.includes('*') ? stages(sb).every((s) => !existsSync(join(tmp(sb), s, `val.${actions.length}`))) : !existsSync(join(dir, name)));
      await until(() => settled || (recordedAny(sb) && gone()));
      await wait(at.last);
      signal('SIGKILL');
    }
  } catch {
    // the batch already ended: it landed whole
  }
  const r: Run = await result;
  watcher?.kill('SIGKILL');
  const now = state(sb);
  const label = 'action' in at ? `right after action ${at.action}` : 'records' in at ? `${at.records} ms after the records` : `${at.last} ms after the last action`;
  return { at: label, code: r.code, mark: marker(sb), partial: now !== before && now !== after };
}

describe.skipIf(ROOT_USER)('a native batch SIGKILLed through its commit', { concurrent: true }, () => {
  let seeded: string;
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
  });

  for (const [name, actions] of Object.entries(CASES)) {
    it(`[the-engine-r18] ${name}: the next put leaves the namespace byte equal to before the batch, or to after it once its commit point passed, with no stage and no lock left`, { timeout: 300_000 }, async () => {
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

  it('[the-engine-r-mov01] a store-move copy into posix SIGKILLed in the middle of a batch, then unwound and run again under the move\'s freeze, loses nothing', { timeout: 300_000 }, async () => {
    const sb = stage('fixture', 'batch-crash-move');
    dataFile(sb, 'extensions', NS, 'root: crash\nsuffix: .md\nkey: <a>/<rest...>\n');
    for (let i = 0; i < 1000; i++) put(join(sb, FIXTURE_PLACE, NS, `${key(i)}.md`), `kept ${i}\n`);
    const source = treeState(join(sb, FIXTURE_PLACE, NS));
    const release = holdMove(sb, 'posix', 'live', 'fixture');
    const env = { CTX_ROOT: sb, ...moveToken() };
    const engine = join(sb, '.contexture/storage/scripts/store-move');
    try {
      const copy = launch(engine, ['copy', 'fixture', 'posix'], { cwd: sb, env, group: true, timeout: 120_000 });
      const watcher = killWhenGone(tmp(sb), 'store-batch.*/val.100', copy.child.pid);
      const killed = await copy.result;
      watcher.kill('SIGKILL');
      expect(killed.code, `the copy was killed in its first batch [${killed.stdout}${killed.stderr}]`).toBe(137);
      expect(stages(sb), 'the killed batch left its stage').toHaveLength(1);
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

  it('[the-engine-r-mov01] a batch SIGKILLed in the middle of its commit, then a store-move copy out of posix under the move\'s freeze: the copy reads the namespace as it stood before the batch', { timeout: 300_000 }, async () => {
    const sb = stage('posix', 'batch-crash-move-out');
    dataFile(sb, 'extensions', NS, 'root: crash\nsuffix: .md\nkey: <a>/<rest...>\n');
    answer(await store(sb, 'posix').batch(NS, SEEDED.slice(0, 300)), 'store.batch');
    cpSync(join(FIXTURE_PACKAGE, '.contexture/extensions/storage/drivers/fixture'), join(sb, '.contexture/extensions/storage/drivers/fixture'), { recursive: true });
    const before = state(sb);
    const actions = SEEDED.slice(0, 300).map((a, i): Action => ({ action: 'put', key: a.key, value: `late ${i}\n` }));
    const batch = launch(driverPath(sb, 'posix'), ['store.batch', NS], { cwd: sb, input: batchPayload(actions), group: true });
    const watcher = killWhenGone(tmp(sb), 'store-batch.*/val.150', batch.child.pid);
    const killed = await batch.result;
    watcher.kill('SIGKILL');
    expect(killed.code).toBe(137);
    expect(state(sb), 'the kill left the batch half done').not.toBe(before);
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
