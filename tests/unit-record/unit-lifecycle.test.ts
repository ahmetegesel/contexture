import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { appendArtifact, DATE, mk, ok, plantUnit, readArtifact, reads, receiptJson } from '../support/record';
import { answer, answerLine, payload, refused, refusedLike } from '../support/wire';
import { at, UNIT } from './chain';

const U1STATE = '{"unit":"compliance-u1","status":"ACTIVE","current_anchor":"A1","objective":"Compliance test session","repos":["alpha","beta"],"ref_sessions":null,"extra_fields":[],"extra_lines":[]}';
const dated = payload().kv('date', DATE).toString();

describe.concurrent('the unit lifecycle through the unit data script', () => {
  it('TC01 [the-record-r1]: session.create answers the unit\'s state at A1 with no stored pointer', async () => {
    const sb = await at('empty');
    const create = payload().kv('objective', 'Compliance test session').kl('repos', 'alpha', 'beta').kv('attention', 'compliance fixture');
    expect(answerLine(await data(sb, 'session.create', [UNIT], create.toString()), 'session.create')).toBe(`{"unit":"compliance-u1","state":${U1STATE}}`);
  });

  it('TC02 [the-record-r11]: a repeated session.create refuses rc1 ERR_ENTITY_EXISTS; the state untouched', async () => {
    const sb = await at('U1');
    const again = payload().kv('objective', 'Duplicate session').kv('attention', 'again').toString();
    refused(await data(sb, 'session.create', [UNIT], again), 'session.create', 1, 'ERR_ENTITY_EXISTS', "unit 'compliance-u1' already exists");
    expect(answer(await data(sb, 'session.load', [UNIT]), 'session.load').state.objective).toBe('Compliance test session');
  });

  it('TC03: session.load and session.board answer the empty unit; its journal holds the A1 anchor alone', async () => {
    const sb = await at('U1');
    const load = await data(sb, 'session.load', [UNIT]);
    expect(Object.keys(answer(load, 'session.load'))).toEqual(['unit', 'state', 'backlog', 'knowledge', 'board', 'refs']);
    expect(answerLine(load, 'session.load')).toBe(
      `{"unit":"compliance-u1","state":${U1STATE},"backlog":{"preamble":"","tasks":[]},"knowledge":{"preamble":"","findings":[]},"board":{"unit":"compliance-u1","backlog_present":true,"live":[],"open_tasks":[],"open_threads":[]},"refs":[]}`,
    );
    expect(answerLine(await data(sb, 'session.board', [UNIT]), 'session.board')).toBe('{"unit":"compliance-u1","backlog_present":true,"live":[],"open_tasks":[],"open_threads":[],"rhythm":null}');
    expect(answerLine(await data(sb, 'search.query', [UNIT, '--mode=exact'], payload().kv('query', 'continues A0').toString()), 'search.query')).toBe(
      '{"unit":"compliance-u1","query":"continues A0","mode":"exact","total_matches":1,"results":[{"entity_type":"session","entity_id":"compliance-u1","section":"journal","snippet":"@anchor A1 (\\"continues A0\\", attention: compliance fixture)","score":0}]}',
    );
    expect(answerLine(await data(sb, 'entry.list', [UNIT]), 'entry.list')).toBe('{"unit":"compliance-u1","entries":[]}');
  });

  it('TC04 [the-record-r3, the-record-r21]: session.stamp answers A1 to A2 with its dated anchor; session.close marks the unit CLOSED', async () => {
    const sb = await at('U1');
    expect(answerLine(await data(sb, 'session.stamp', [UNIT], dated), 'session.stamp')).toBe(
      '{"unit":"compliance-u1","previous_anchor":"A1","current_anchor":"A2","receipt":{"kind":"anchor","seq":2,"anchor":"A2","date":"2026-09-27","continues":null,"attention":null,"head_text":null,"extra_lines":[],"next":null}}',
    );
    expect(answer(await data(sb, 'session.load', [UNIT]), 'session.load').state.current_anchor).toBe('A2');
    expect(answerLine(await data(sb, 'session.close', [UNIT]), 'session.close')).toBe(
      '{"unit":"compliance-u1","status":"CLOSED","open_tasks":[],"audit":{"unit":"compliance-u1","clean":true,"findings":[],"open_threads":[]}}',
    );
    expect(answer(await data(sb, 'session.load', [UNIT]), 'session.load').state.status).toBe('CLOSED');
  });

  it('TC66 [the-record-r21]: session.close and session.reopen refuse the move they cannot make', async () => {
    const sb = await at('empty');
    answer(await mk(sb, 'tc66-u'), 'session.create');
    expect(answer(await data(sb, 'session.close', ['tc66-u']), 'session.close').status).toBe('CLOSED');
    refused(await data(sb, 'session.close', ['tc66-u']), 'session.close', 1, 'ERR_INVALID_TRANSITION', "unit 'tc66-u' is CLOSED; session.close moves only from ACTIVE");
    expect(answerLine(await data(sb, 'session.reopen', ['tc66-u']), 'session.reopen')).toBe('{"unit":"tc66-u","status":"ACTIVE"}');
    refused(await data(sb, 'session.reopen', ['tc66-u']), 'session.reopen', 1, 'ERR_INVALID_TRANSITION', "unit 'tc66-u' is ACTIVE; session.reopen moves only from CLOSED");
    expect(answer(await data(sb, 'session.load', ['tc66-u']), 'session.load').state.status).toBe('ACTIVE');
  });

  it('TC73 [the-record-r3]: session.stamp answers the canonical anchor, refuses a missing or malformed date, and the journal holds its line', async () => {
    const sb = await at('empty');
    answer(await mk(sb, 'tc73-s'), 'session.create');
    refused(await data(sb, 'session.stamp', ['tc73-s']), 'session.stamp', 1, 'ERR_INVALID_ARGUMENT', 'missing payload key date');
    refused(await data(sb, 'session.stamp', ['tc73-s'], payload().kv('date', '27-09-2026').toString()), 'session.stamp', 1, 'ERR_INVALID_ARGUMENT', 'date takes YYYY-MM-DD');
    expect(answerLine(await data(sb, 'session.stamp', ['tc73-s'], dated), 'session.stamp')).toBe(
      '{"unit":"tc73-s","previous_anchor":"A1","current_anchor":"A2","receipt":{"kind":"anchor","seq":2,"anchor":"A2","date":"2026-09-27","continues":null,"attention":null,"head_text":null,"extra_lines":[],"next":null}}',
    );
    expect(answerLine(await data(sb, 'search.query', ['tc73-s', '--mode=exact'], payload().kv('query', '@anchor A2').toString()), 'search.query')).toBe(
      '{"unit":"tc73-s","query":"@anchor A2","mode":"exact","total_matches":1,"results":[{"entity_type":"session","entity_id":"tc73-s","section":"journal","snippet":"@anchor A2 2026-09-27","score":0}]}',
    );
    expect(answer(await data(sb, 'session.load', ['tc73-s']), 'session.load').state.current_anchor).toBe('A2');
  });

  it('TC87 [the-record-r1, the-record-r-objv1]: session.objective rewords the state and writes its receipt in the same atomic write, the slug <date>-objective suffixed -1 while held; an unchanged objective and a CLOSED unit refuse, nothing written', async () => {
    const sb = await at('empty');
    const u = 'tc87-u';
    const reword = (objective: string) => data(sb, 'session.objective', [u], payload().kv('objective', objective).kv('date', DATE).toString());
    answer(await mk(sb, u), 'session.create');
    const before = await reads(sb, u);
    refused(await reword(`compliance unit ${u}`), 'session.objective', 1, 'ERR_INVALID_ARGUMENT', 'the objective is unchanged');
    expect(await reads(sb, u)).toBe(before);
    const receipt = receiptJson('2026-09-27-objective', 2, `objective reworded from \\"compliance unit ${u}\\" to \\"a \\"quoted\\" rewording\\"`);
    expect(answerLine(await reword('a "quoted" rewording'), 'session.objective')).toBe(`{"unit":"tc87-u","previous_objective":"compliance unit tc87-u","objective":"a \\"quoted\\" rewording","receipt":${receipt}}`);
    expect((await ok(sb, 'session.load', [u])).state.objective).toBe('a "quoted" rewording');
    const { entry } = await ok(sb, 'entry.get', [u, '2026-09-27-objective']);
    const { closed, closed_by, close_reason, ...stored } = entry;
    expect([closed, closed_by, close_reason]).toEqual([false, null, null]);
    expect(JSON.stringify(stored)).toBe(receipt);
    expect((await ok(sb, 'session.objective', [u], payload().kv('objective', 'a second rewording').kv('date', DATE))).receipt.slug).toBe('2026-09-27-objective-1');
    expect((await ok(sb, 'session.close', [u])).status).toBe('CLOSED');
    const closedBefore = await reads(sb, u);
    refused(await reword('a rewording after the close'), 'session.objective', 1, 'ERR_UNIT_CLOSED', "unit 'tc87-u' is CLOSED; a closed unit takes no writes");
    expect(await reads(sb, u)).toBe(closedBefore);
    plantUnit(sb, 'tc73-u');
    refusedLike(await data(sb, 'session.objective', ['tc73-u'], payload().kv('objective', 'never lands').kv('date', DATE).toString()), 'session.objective', 2, 'ERR_STORAGE_CORRUPT');
    expect((await ok(sb, 'session.load', ['tc73-u'])).state.objective).toBe('The malformed anchor fixture');
  });

  it('TC88 [the-record-r-objv1]: a rewording closes the earlier live objective receipts in one CLOSES line, oldest first, so the chain walks back from the latest and the audit stays clean', async () => {
    const sb = await at('empty');
    const u = 'tc88-u';
    const reword = (unit: string, objective: string) => data(sb, 'session.objective', [unit], payload().kv('objective', objective).kv('date', DATE).toString());
    const closedBy = async (unit: string, slug: string) => (await ok(sb, 'entry.closure', [unit, slug])).closers.map((c: { by: string }) => c.by);
    answer(await mk(sb, u), 'session.create');
    expect(answer(await reword(u, 'the first rewording'), 'session.objective').receipt.closers).toEqual([]);
    const second = answer(await reword(u, 'the second rewording'), 'session.objective').receipt;
    expect(second.slug).toBe('2026-09-27-objective-1');
    expect(second.closers).toEqual([{ kind: 'CLOSES', targets: ['2026-09-27-objective'], verdict: 'superseded', reason: 'reworded again', extra_text: null }]);
    const third = answer(await reword(u, 'the third rewording'), 'session.objective').receipt;
    expect(third.slug).toBe('2026-09-27-objective-1-1');
    expect(third.closers).toEqual([{ kind: 'CLOSES', targets: ['2026-09-27-objective-1'], verdict: 'superseded', reason: 'reworded again', extra_text: null }]);
    const journal = readArtifact(sb, u, 'journal').toString();
    expect(journal).toContain('  CLOSES: 2026-09-27-objective (superseded: reworded again)\n');
    expect(journal).toContain('  CLOSES: 2026-09-27-objective-1 (superseded: reworded again)\n');
    expect((await ok(sb, 'session.load', [u])).state.objective).toBe('the third rewording');
    expect(await closedBy(u, '2026-09-27-objective')).toEqual(['2026-09-27-objective-1']);
    expect(await closedBy(u, '2026-09-27-objective-1')).toEqual(['2026-09-27-objective-1-1']);
    expect(await closedBy(u, '2026-09-27-objective-1-1')).toEqual([]);
    const { entry: latest } = await ok(sb, 'entry.get', [u, '2026-09-27-objective-1-1']);
    expect([latest.closed, latest.closed_by]).toEqual([false, null]);
    const audit = await ok(sb, 'session.audit', [u]);
    expect([audit.clean, audit.findings]).toEqual([true, []]);

    const lu = 'tc88-legacy';
    answer(await mk(sb, lu, 'legacy three'), 'session.create');
    appendArtifact(sb, lu, 'journal', [
      '',
      '@entry 2026-09-26-objective',
      '  ANCHOR: A1',
      '  WHAT: "objective reworded from "legacy zero" to "legacy one""',
      '  THREAD: none',
      '',
      '@entry 2026-09-26-objective-1',
      '  ANCHOR: A1',
      '  WHAT: "objective reworded from "legacy one" to "legacy two""',
      '  THREAD: none',
      '',
      '@entry 2026-09-26-objective-1-1',
      '  ANCHOR: A1',
      '  WHAT: "objective reworded from "legacy two" to "legacy three""',
      '  THREAD: none',
      '',
    ].join('\n'));
    const legacy = answer(await reword(lu, 'legacy four'), 'session.objective').receipt;
    expect(legacy.closers).toEqual([{ kind: 'CLOSES', targets: ['2026-09-26-objective', '2026-09-26-objective-1', '2026-09-26-objective-1-1'], verdict: 'superseded', reason: 'reworded again', extra_text: null }]);
    expect(readArtifact(sb, lu, 'journal').toString()).toContain('  CLOSES: 2026-09-26-objective 2026-09-26-objective-1 2026-09-26-objective-1-1 (superseded: reworded again)\n');
    expect((await ok(sb, 'session.load', [lu])).state.objective).toBe('legacy four');
    const legacyAudit = await ok(sb, 'session.audit', [lu]);
    expect([legacyAudit.clean, legacyAudit.findings]).toEqual([true, []]);
  });
});
