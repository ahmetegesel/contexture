import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { answer, answerLine, payload } from '../support/wire';
import { at, UNIT } from './chain';

const U1STATE = '{"unit":"compliance-u1","status":"ACTIVE","current_anchor":"A1","objective":"Compliance test session","repos":["alpha","beta"],"ref_sessions":null,"extra_fields":[],"extra_lines":[]}';

describe.concurrent('the unit lifecycle through the unit data script', () => {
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
});
