import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { data } from '../support/data';
import { appendArtifact, DATE, mk, ok, rec } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { pictureBefore, unitsPicture } from '../support/picture';
import { answer, payload, type Payload } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const S = 'xa';
const T = 'xb';
const E1 = `${DATE}-event-1790000101`;
const E2 = `${DATE}-event-1790000102`;
const E3 = `${DATE}-event-1790000103`;
const E5 = `${DATE}-event-1790000105`;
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

describe.concurrent('ctx unit transfer through the data function unit.transfer', () => {
  let sb0: string;

  beforeAll(async () => {
    sb0 = await seed(build, 'posix', 'transfer');
  });

  it('the both() picture changes when a unit takes a write, so the equal-after assertions discriminate', async () => {
    const sb = fresh(sb0);
    const was = await both(sb);
    await ok(sb, 'task.add', [S, 't-both'], payload().kv('objective', 'the both control'));
    expect(await both(sb)).not.toBe(was);
  });

  it('[the-record-r-xfer1] the move is one store batch over both units: a batch the resolver refuses leaves both units byte equal', async () => {
    const sb = fresh(sb0);
    const was = await freshBefore(sb0);
    const resolver = join(sb, '.contexture/storage/scripts/driver-resolver');
    const shim = join(sb, '.contexture/tmp/shim-resolver');
    writeFileSync(shim, `#!/bin/sh\n[ "$1" = store.batch ] && { printf 'driver-resolver: ERROR: planted batch refusal (ERR_STORAGE_WRITE)\\n' >&2; exit 2; }\nexec "${resolver}" "$@"\n`, { mode: 0o755 });
    const r = await data(sb, 'unit.transfer', [S, T], move(MAIN), { CTX_STORE_RESOLVER: shim });
    expect([r.code, r.stdout], r.stderr).toEqual([2, '']);
    expect(r.stderr).toMatch(/^unit\.transfer: error: [^\n]+ \(ERR_STORAGE_WRITE\)\n$/);
    expect(await both(sb)).toBe(was);
  });
});
