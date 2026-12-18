import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { DATE, mk, ok, plantUnit, reads, rec } from '../support/record';
import { payload, refused, refusedLike } from '../support/wire';
import { at, BETA, SUNIT, TUNIT, UNIT } from './chain';

const dated = (key: string, value: string) => payload().kv(key, value).kv('date', DATE).toString();

describe.concurrent('the refusals through the unit data script', () => {
  it('TC21 [the-record-r5, the-record-r9]: every refused write leaves the unit\'s read answers byte-identical', async () => {
    const sb = await at('T17');
    const before = await reads(sb, TUNIT);
    expect(before).toContain('"slug":"task-keeper"');
    const closers = payload().kv('closers.count', '2').kcl(1, 'CLOSES', 'done', 'valid', BETA).kcl(2, 'CLOSES', 'done', 'absent', '2026-01-01-absent');
    refused(await rec(sb, TUNIT, 1790000021, 'two closers, the second absent', { with: closers }), 'entry.record', 1, 'ERR_ENTITY_NOT_FOUND', "entry '2026-01-01-absent' not found in unit 'compliance-tasks'");
    refused(await data(sb, 'finding.supersede', [TUNIT, 'FINDING_BETA', 'FINDING_ALPHA'], payload().kv('summary', 'never lands').toString()), 'finding.supersede', 1, 'ERR_ENTITY_EXISTS', "finding 'FINDING_ALPHA' already exists in unit 'compliance-tasks'");
    refused(await data(sb, 'task.add', [TUNIT, 'task-keeper'], payload().kv('objective', 'never lands').toString()), 'task.add', 1, 'ERR_ENTITY_EXISTS', "task 'task-keeper' already exists in unit 'compliance-tasks'");
    expect(await reads(sb, TUNIT)).toBe(before);
  });

  it('TC32 [the-record-r11]: a repeated finding NAME and lane entry slug refuse rc1 ERR_ENTITY_EXISTS', async () => {
    const sb = await at('SS31');
    await ok(sb, 'finding.add', [SUNIT, 'STORE_F'], payload().kv('summary', 'First'));
    refused(await data(sb, 'finding.add', [SUNIT, 'STORE_F'], payload().kv('summary', 'Repeat').toString()), 'finding.add', 1, 'ERR_ENTITY_EXISTS', "finding 'STORE_F' already exists in unit 'compliance-store'");
    const entry = (what: string, epoch: string) => payload().kv('what', what).kv('thread', 'none').kv('slug', '2026-09-25-s-l1').kv('date', DATE).kv('epoch', epoch).toString();
    expect((await ok(sb, 'lane.record', [SUNIT, 's-lane'], entry('First', '1790000032'))).entry.slug).toBe('2026-09-25-s-l1');
    refused(await data(sb, 'lane.record', [SUNIT, 's-lane'], entry('Repeat', '1790000033')), 'lane.record', 1, 'ERR_ENTITY_EXISTS', "lane entry 's-lane/2026-09-25-s-l1' already exists in unit 'compliance-store'");
    expect((await ok(sb, 'finding.get', [SUNIT, 'STORE_F'])).finding.summary).toBe('First');
    const journal = await ok(sb, 'lane.get', [SUNIT, 's-lane', 'journal']);
    expect(journal.items.map((i: { what: string }) => i.what)).toEqual(['First']);
  });

  it('TC75 [the-record-r9, the-engine-r21]: refusals print one fixed stderr line and nothing on stdout', async () => {
    const sb = await at('T37');
    refused(await data(sb, 'task.get', [TUNIT, 'no-such-task']), 'task.get', 1, 'ERR_ENTITY_NOT_FOUND', "task 'no-such-task' not found in unit 'compliance-tasks'");
    refused(await mk(sb, TUNIT), 'session.create', 1, 'ERR_ENTITY_EXISTS', "unit 'compliance-tasks' already exists");
    refused(await rec(sb, UNIT, 1790000750, 'into a closed unit'), 'entry.record', 1, 'ERR_UNIT_CLOSED', "unit 'compliance-u1' is CLOSED; a closed unit takes no writes");
  });

  it('TC78 [the-engine-r18]: a malformed stored anchor refuses rc2 on session.stamp, entry.record, and the receipts, the unit unchanged (posix plant)', async () => {
    const sb = await at('empty');
    const u = 'tc73-u';
    plantUnit(sb, u);
    refusedLike(await data(sb, 'session.stamp', [u], payload().kv('date', DATE).toString()), 'session.stamp', 2, 'ERR_STORAGE_CORRUPT');
    expect((await ok(sb, 'session.load', [u])).state.current_anchor).toBe('Ax');
    await ok(sb, 'task.add', [u, 't73-a'], payload().kv('objective', 'anchor probe'));
    await ok(sb, 'task.add', [u, 't73-b'], payload().kv('objective', 'anchor probe two'));
    const before = await reads(sb, u);
    refusedLike(await rec(sb, u, 1790000730, 'never lands'), 'entry.record', 2, 'ERR_STORAGE_CORRUPT');
    refusedLike(await data(sb, 'task.complete', [u, 't73-a'], dated('evidence', 'never lands')), 'task.complete', 2, 'ERR_STORAGE_CORRUPT');
    refusedLike(await data(sb, 'task.drop', [u, 't73-b'], dated('reason', 'never lands')), 'task.drop', 2, 'ERR_STORAGE_CORRUPT');
    expect(await reads(sb, u)).toBe(before);
  });
});
