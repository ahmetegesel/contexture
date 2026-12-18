import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { DATE, mk, ok, plantUnit, reads, rec } from '../support/record';
import { payload, refused, refusedLike } from '../support/wire';
import { at, BETA, SUNIT, TUNIT, UNIT } from './chain';

const dated = (key: string, value: string) => payload().kv(key, value).kv('date', DATE).toString();

describe.concurrent('the refusals through the unit data script', () => {
  it('TC75 [the-record-r9, the-engine-r21]: refusals print one fixed stderr line and nothing on stdout', async () => {
    const sb = await at('T37');
    refused(await data(sb, 'task.get', [TUNIT, 'no-such-task']), 'task.get', 1, 'ERR_ENTITY_NOT_FOUND', "task 'no-such-task' not found in unit 'compliance-tasks'");
    refused(await mk(sb, TUNIT), 'session.create', 1, 'ERR_ENTITY_EXISTS', "unit 'compliance-tasks' already exists");
    refused(await rec(sb, UNIT, 1790000750, 'into a closed unit'), 'entry.record', 1, 'ERR_UNIT_CLOSED', "unit 'compliance-u1' is CLOSED; a closed unit takes no writes");
  });

});
