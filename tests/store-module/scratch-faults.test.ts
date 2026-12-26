import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { sandbox as tmp } from '../support/sandbox';
import { run } from '../support/unit';
import { declare, snapshot, store, storeState } from './support';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh');


// The shell verb's scratch writes retired with the native store (TEST_SPLIT); what stays is
// the storage layer's own refusal relayed under the verb's name and the clean writes.
let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-storage-faults', async (sb) => {
    await declare(sb, 'items', 'given', ['what: required line', 'note: optional block']);
    await store(sb, ['put', 'items/held', '--what=held', '--stdin=note'], 'a note long enough to fill more than one od line\n');
    await store(sb, ['put', 'items/kept', '--what=kept', '--add-ref=file#./README.md']);
  });
});
describe.concurrent('the store relays the storage layer refusals under its own name', () => {
  it('[store-r4, store-r8] a put whose stdin cannot be read refuses rc 2 ERR_STORAGE_READ, writing nothing, where the same put with a body lands', async () => {
    // a closed stdin is no read error for this binary: the start's placeholder makes it an empty
    // EOF by design, so the read failure is pinned over a descriptor that refuses reads (a folder)
    const sb = sandbox();
    const before = storeState(sb);
    const unreadable = await exec('sh', ['-c', 'exec "$@" 0<.', 'sh', CTX, 'store', 'put', 'items/newstdin', '--what=held', '--stdin=note'], { cwd: sb });
    expect(storeState(sb)).toBe(before);
    expect([unreadable.code, unreadable.stdout, unreadable.stderr]).toEqual([2, '', 'store put: error: cannot read the block on stdin (ERR_STORAGE_READ)\n']);
    expect((await store(sb, ['put', 'items/newstdin', '--what=held', '--stdin=note'], 'a body\n')).code).toBe(0);
    expect((await store(sb, ['get', 'items/newstdin'])).stdout).toMatch(/^what: "held"\nnote ::\n  a body\n_born: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_changed: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_change: "not_said"\n_version: "1"\n$/);
  });
});
