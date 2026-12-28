import { beforeAll, describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { execBytes } from '../support/unit';
import { BAD_REFS, GOOD_REFS, latin1 } from '../unit-verbs/inputs';
import { declare, EXISTS, INV, MISSING, refused, snapshot, store, storeState, SV } from './support';

const FIELDS = ['what: required line', 'status: optional line one-of OPEN|DONE default OPEN', 'note: optional block', 'tags: optional line list'];
const argvCase = caseSkip(CASE_SKIP_REASONS.argv);

let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-refusals', async (sb) => {
    await declare(sb, 'items', 'given', FIELDS);
    await store(sb, ['put', 'items/held', '--what=held']);
    await store(sb, ['put', 'items/gone', '--what=gone']);
    await store(sb, ['delete', 'items/gone', '--why=gone']);
  });
});
describe.concurrent('the store write refusals: rc 1, one line, nothing written', () => {
  it('[store-r4] every refusal leaves the library lock free for the next writer', async () => {
    const sb = sandbox();
    refused(await store(sb, ['put', 'items/held', '--what=w']), 'put', EXISTS, "record 'items/held' already exists");
    const r = await store(sb, ['put', 'items/next', '--what=w']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'next\n', '']);
  });
});
