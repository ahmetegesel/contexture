import { existsSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { lockPath, unitLock } from '../support/drawer';
import type { Run } from '../support/exec';
import { holdLock, sleepShim } from '../support/locks';
import { appendArtifact, artifactPath, DATE, mk, ok, readArtifact, rec } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { pictureBefore, unitsPicture } from '../support/picture';
import { plantArtifact } from '../support/unit';
import { answer, payload, refused, type Payload } from '../support/wire';

const S = 'xa';
const T = 'xb';
const E1 = `${DATE}-event-1790000101`;
const E2 = `${DATE}-event-1790000102`;
const E3 = `${DATE}-event-1790000103`;
const E4 = `${DATE}-event-1790000104`;
const E5 = `${DATE}-event-1790000105`;
const PTR = `${DATE}-event-1790000200`;
const RECIPE = ['@recipe l1 for unit#xa/task/t1', '  UNIT: xa', '  TASKS: unit#xa/task/t1, unit#xa/task/t10', '', 'REFS ::', '  unit#xa/task/t1 the first task', '  unit#xa/finding/F1', '', '# heading unit#xa/task/t1 stays', ''].join('\n');
const PLANTED_TASK = '\n@task t4\n  STATUS: BLOCKED\n  OBJECTIVE: "a legacy status task"\n';
const PLANTED_ENTRY = [
  '',
  `@entry ${E5} head words`,
  '  extra line text',
  '  NOTE: unit#xa/task/t1 stays in NOTE',
  '  ANCHOR: A1',
  '  STATUS: LEGACY',
  '  WHAT: "hand planted about unit#xa/task/t1"',
  '  GROUP: g3',
  '  THREAD: none',
  '  REF: "unit#xa/task/t1"',
  `  CLOSES: ${E3} unit#xa/task/t1 (done: closed twice)`,
  '',
].join('\n');

const move = (p: Payload = payload(), epoch = '1790000200'): string => p.kv('date', DATE).kv('epoch', epoch).toString();
const transfer = (sb: string, args: readonly string[], p: string): Promise<Run> => data(sb, 'unit.transfer', args, p);
const text = (sb: string, unit: string, artifact: string): string => readArtifact(sb, unit, artifact).toString('utf8');
const BOTH_UNITS = [{ unit: S, lanes: ['l1'] }, { unit: T }];
const both = (sb: string): Promise<string> => unitsPicture(sb, BOTH_UNITS);
const freshBefore = pictureBefore(BOTH_UNITS);

async function build(sb: string): Promise<void> {
  answer(await mk(sb, S, 'source objective naming unit#xa/task/t1 and unit#xa/task/t10'), 'session.create');
  answer(await mk(sb, T, 'the target unit'), 'session.create');
  await ok(sb, 'session.stamp', [T], payload().kv('date', DATE));
  await ok(sb, 'task.add', [S, 't1'], payload().kv('objective', 'the first task').kl('refs', `unit#xa/entry/${E1}`).kv('desc', 'about unit#xa/task/t2 and unit#xa/task/t10'));
  await ok(sb, 'task.add', [S, 't2'], payload().kv('objective', 'the second task'));
  await ok(sb, 'task.start', [S, 't2']);
  await ok(sb, 'task.add', [S, 't3'], payload().kv('objective', 'the third task').kv('desc', 'after unit#xa/task/t2.'));
  await ok(sb, 'task.complete', [S, 't3'], payload().kv('evidence', 'verified').kv('date', DATE));
  await ok(sb, 'task.add', [S, 't10'], payload().kv('objective', 'the longer slug task'));
  appendArtifact(sb, S, 'backlog', PLANTED_TASK);
  await ok(sb, 'finding.add', [S, 'F1'], payload().kv('summary', 'decided over unit#xa/task/t1.').kl('refs', 'unit#xa/task/t1'));
  await ok(sb, 'finding.add', [S, 'F_OLD'], payload().kv('summary', 'the old finding'));
  await ok(sb, 'finding.supersede', [S, 'F_OLD', 'F_NEW'], payload().kv('summary', 'the new finding'));
  answer(await rec(sb, S, 1790000101, 'first about unit#xa/task/t1, not unit#xa/task/t10', { with: payload().kv('group', 'g1').kl('refs', 'unit#xa/task/t1', 'unit#xa/finding/F1') }), 'entry.record');
  answer(await rec(sb, S, 1790000102, 'awaits the human', { thread: 'the human answer', with: payload().kv('group', 'g1') }), 'entry.record');
  answer(await rec(sb, S, 1790000103, 'a closed one', { with: payload().kv('group', 'g2') }), 'entry.record');
  answer(await rec(sb, S, 1790000104, 'closes the closed one', { with: payload().kv('group', 'g2').kl('refs', `unit#xa/entry/${E1}`).kv('closers.count', '1').kcl(1, 'CLOSES', 'done', 'closed', E3) }), 'entry.record');
  appendArtifact(sb, S, 'journal', PLANTED_ENTRY);
  answer(await data(sb, 'lane.create', [S, 'l1'], RECIPE), 'lane.create');
  answer(await data(sb, 'lane.record', [S, 'l1'], payload().kv('what', 'lane saw unit#xa/task/t1').kl('refs', 'unit#xa/task/t1').kv('date', DATE).kv('epoch', '1790000110').toString()), 'lane.record');
  answer(await data(sb, 'lane.write_report', [S, 'l1'], '@report l1\nVERDICT :: done\nNOTES ::\n  see unit#xa/task/t1\n'), 'lane.write_report');
}

const MAIN = payload().kl('tasks', 't1', 't2', 't4', 't1').kl('findings', 'F1').kl('entries', E5, E1).kl('groups', 'g1');

const COPY_E1 = [`@entry ${E1}`, '  ANCHOR: A2', '  WHAT: "first about unit#xb/task/t1, not unit#xa/task/t10"', '  GROUP: g1', '  THREAD: none', '  REF: "unit#xb/task/t1"', '  REF: "unit#xb/finding/F1"', `  REF: "unit#xa/entry/${E1}"`, ''].join('\n');
const COPY_E2 = [`@entry ${E2}`, '  ANCHOR: A2', '  WHAT: "awaits the human"', '  GROUP: g1', '  THREAD: the human answer', `  REF: "unit#xa/entry/${E2}"`, ''].join('\n');
const COPY_E5 = [`@entry ${E5} head words`, '  extra line text', '  NOTE: unit#xa/task/t1 stays in NOTE', '  ANCHOR: A2', '  STATUS: LEGACY', '  WHAT: "hand planted about unit#xb/task/t1"', '  GROUP: g3', '  THREAD: none', '  REF: "unit#xb/task/t1"', `  REF: "unit#xa/entry/${E5}"`, ''].join('\n');
const POINTER = [
  `@entry ${PTR}`,
  '  ANCHOR: A1',
  `  WHAT: "moved to unit xb: tasks t1, t2, t4; findings F1; entries ${E1}, ${E2}, ${E5}"`,
  '  THREAD: none',
  `  REF: "unit#xb/entry/${E1}"`,
  `  REF: "unit#xb/entry/${E2}"`,
  `  REF: "unit#xb/entry/${E5}"`,
  '  REF: "unit#xb/task/t1"',
  '  REF: "unit#xb/task/t2"',
  '  REF: "unit#xb/task/t4"',
  '  REF: "unit#xb/finding/F1"',
  `  CLOSES: ${E1} ${E2} ${E5} (superseded: moved to unit xb)`,
  '',
].join('\n');

describe.concurrent('ctx unit transfer through the data function unit.transfer', () => {
  it('the both() picture changes when a unit takes a write, so the equal-after assertions discriminate', async () => {
    const sb = fresh(sb0);
    const was = await both(sb);
    await ok(sb, 'task.add', [S, 't-both'], payload().kv('objective', 'the both control'));
    expect(await both(sb)).not.toBe(was);
  });

  let sb0: string;
  let moved: string;
  let reply: any;
  const before: Record<string, string> = {};

  beforeAll(async () => {
    sb0 = await seed(build, 'posix', 'transfer');
    for (const a of ['state', 'backlog', 'knowledge', 'journal', 'lane/l1/recipe', 'lane/l1/journal', 'lane/l1/report']) before[`${S}/${a}`] = text(sb0, S, a);
    before[`${T}/journal`] = text(sb0, T, 'journal');
    moved = fresh(sb0);
    reply = answer(await transfer(moved, [S, T], move(MAIN)), 'unit.transfer');
  });

  it('[the-record-r-xfer1] the fixture audits clean in both units before the move', async () => {
    expect((await ok(sb0, 'session.audit', [S])).clean).toBe(true);
    expect((await ok(sb0, 'session.audit', [T])).clean).toBe(true);
  });

  it('[the-record-r-xfer1] --dry-run takes no lock, writes nothing, and answers the same plan', async () => {
    const sb = fresh(sb0);
    const was = await freshBefore(sb0);
    const release = holdLock(sb, unitLock(S), 'live');
    const r = answer(await transfer(sb, ['--dry-run', S, T], move(MAIN)), 'unit.transfer');
    release();
    expect(r).toEqual({ ...reply, dry_run: true });
    expect(await both(sb)).toBe(was);
  });

  it('[the-record-r-xfer1] a unit lock held past the wait refuses rc 2 naming it, the lock already taken freed, nothing written', async () => {
    const sb = fresh(sb0);
    const was = await freshBefore(sb0);
    const release = holdLock(sb, unitLock(T), 'live');
    // the shim shortens the shell wait on POSIX; the native wait on a Windows host sleeps in
    // process, and the shim's true binary is a POSIX path, so the case passes no env there
    const env = process.platform === 'win32' ? {} : sleepShim();
    const r = await data(sb, 'unit.transfer', [S, T], move(payload().kl('tasks', 't10')), env);
    const firstLeft = existsSync(lockPath(sb, unitLock(S)));
    release();
    refused(r, 'unit.transfer', 2, 'ERR_STORAGE_LOCKED', "the unit lock of 'xb' is held (60 s timeout)");
    expect(firstLeft).toBe(false);
    expect(await both(sb)).toBe(was);
  });

  it('[the-record-r-xfer1] two crossing moves at once, a to b and b to a, both land rc 0 with no lock timeout', async () => {
    const sb = fresh(sb0);
    await ok(sb, 'task.add', [T, 'tb'], payload().kv('objective', 'the target side task'));
    const started = Date.now();
    const [ab, ba] = await Promise.all([transfer(sb, [S, T], move(payload().kl('tasks', 't10'))), transfer(sb, [T, S], move(payload().kl('tasks', 'tb'), '1790000201'))]);
    expect([ab.code, ab.stderr, ba.code, ba.stderr]).toEqual([0, '', 0, '']);
    // the two calls cannot deadlock: both take the unit locks in bytewise order, and a wrong
    // order would refuse ERR_STORAGE_LOCKED after the product's own 60 s wait, so the rc 0s are
    // the proof and this ceiling only catches a hang, above the product's wait under host load
    expect(Date.now() - started).toBeLessThan(120_000);
    expect((await ok(sb, 'task.get', [T, 't10'])).task.status).toBe('TODO');
    expect((await ok(sb, 'task.get', [S, 'tb'])).task.status).toBe('TODO');
  });

});
