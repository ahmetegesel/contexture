import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { sandbox as tmp } from '../support/sandbox';
import { run } from '../support/unit';
import { declare, snapshot, store, storeState } from './support';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes');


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

// a resolver wrapping the sandbox's own, answering the listing of items/ with the given shell step
const listing = (sb: string, step: string): Record<string, string> => {
  const wrapper = join(tmp('listing-resolver'), 'resolver');
  writeFileSync(wrapper, `#!/bin/sh\ncase " $* " in *' store.list '*items/*) ${step} ;; esac\nexec '${join(sb, '.contexture/storage/scripts/driver-resolver')}' "$@"\n`, { mode: 0o755 });
  return { CTX_STORE_RESOLVER: wrapper };
};

describe.concurrent('the store relays the storage layer refusals under its own name', () => {
  it('[store-r3, store-r4] a put whose id check listing refuses ends with that refusal and never writes over the stored record', async () => {
    const sb = sandbox();
    const before = storeState(sb);
    const r = await run(sb, ['store', 'put', 'items/held', '--what=overwritten'], { env: listing(sb, `printf 'store.list: error: planted listing failure (ERR_STORAGE_READ)\\n' >&2; exit 2`) });
    expect(storeState(sb), `rc ${r.code} [${r.stdout}] [${r.stderr}]`).toBe(before);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'store put: error: planted listing failure (ERR_STORAGE_READ)\n']);
  });

  it('[store-r4, store-r8] a container drop whose key listing arrives cut refuses rc 2 ERR_STORAGE_READ and never drops part of the container', async () => {
    const sb = sandbox();
    const before = storeState(sb);
    const r = await run(sb, ['store', 'delete', 'containers/items'], { env: listing(sb, `printf '{"namespace":"store","keys":["items/held",'; exit 0`) });
    expect(storeState(sb), `rc ${r.code} [${r.stdout}] [${r.stderr}]`).toBe(before);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'store delete: error: cannot read the key listing whole (ERR_STORAGE_READ)\n']);
  });

  it('[store-r4, store-r6] a batched get answer that arrives cut refuses rc 2 under the verb, never a short listing', async () => {
    const sb = sandbox();
    const before = storeState(sb);
    const wrapper = join(tmp('get-resolver'), 'resolver');
    writeFileSync(wrapper, `#!/bin/sh\ncase " $* " in *' store.get '*items/held*) printf '%s' 'not a get answer'; exit 0 ;; esac\nexec '${join(sb, '.contexture/storage/scripts/driver-resolver')}' "$@"\n`, { mode: 0o755 });
    const r = await run(sb, ['store', 'list', 'items'], { env: { CTX_STORE_RESOLVER: wrapper } });
    expect(storeState(sb)).toBe(before);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'store list: error: the get answer is malformed (ERR_STORAGE_READ)\n']);
  });

  it('[store-r4, store-r8] a put whose stdin cannot be read refuses rc 2 ERR_STORAGE_READ, writing nothing, where the same put with a body lands', async () => {
    // a closed stdin is no read error for this binary: the start's placeholder makes it an empty
    // EOF by design, so the read failure is pinned over a descriptor that refuses reads (a folder)
    const sb = sandbox();
    const before = storeState(sb);
    const unreadable = await exec('sh', ['-c', 'exec "$@" 0<.', 'sh', CTX, 'store', 'put', 'items/newstdin', '--what=held', '--stdin=note'], { cwd: sb });
    expect(storeState(sb)).toBe(before);
    expect([unreadable.code, unreadable.stdout, unreadable.stderr]).toEqual([2, '', 'store put: error: cannot read the block on stdin (ERR_STORAGE_READ)\n']);
    expect((await store(sb, ['put', 'items/newstdin', '--what=held', '--stdin=note'], 'a body\n')).code).toBe(0);
    expect((await store(sb, ['get', 'items/newstdin'])).stdout).toBe('what: "held"\nnote ::\n  a body\n');
  });

  it('[store-r3, store-r8] the same writes land with nothing planted', async () => {
    const sb = sandbox();
    expect((await store(sb, ['set', 'items/kept', '--stdin=note', '--add-ref=file#./AGENTS.md'], 'a block\n')).code).toBe(0);
    expect((await store(sb, ['get', 'items/kept'])).stdout).toContain('note ::\n  a block\nref: "file#./README.md"\nref: "file#./AGENTS.md"\n');
    expect((await store(sb, ['delete', 'items/held'])).code).toBe(0);
    expect((await store(sb, ['put', 'items/held', '--what=again'])).code).toBe(1);
    expect((await store(sb, ['delete', 'containers/items'])).code).toBe(0);
    expect((await store(sb, ['get', 'containers/items'])).stdout).toMatch(/retired: "held"\nretired: "kept"\nstate: "dropped"\n$/);
  });
});

describe.concurrent('the store reads answer whole with nothing planted', () => {
  let reads: () => string;
  beforeAll(async () => {
    reads = await snapshot('store-clean-reads', async (sb) => {
      await declare(sb, 'items', 'given', ['what: required line', 'note: optional block', 'level: optional line default low']);
      await store(sb, ['put', 'items/held', '--what=held', '--stdin=note'], 'a note long enough to fill more than one od line\n');
      await store(sb, ['put', 'items/kept', '--what=kept', '--add-ref=file#./README.md']);
      await declare(sb, 'loose', 'given', ['what: optional line']);
      await store(sb, ['put', 'loose/a', '--what=a']);
      await store(sb, ['put', 'loose/b', '--what=b']);
      await store(sb, ['set', 'containers/loose', '--add-fields=need: required line']);
    });
  });

  it('[store-r4, store-r6] the reads answer whole', async () => {
    const sb = reads();
    expect(await store(sb, ['get', 'items/kept'])).toMatchObject({ code: 0, stdout: 'what: "kept"\nlevel: "low"\nref: "file#./README.md"\n', stderr: '' });
    const list = await store(sb, ['list', 'items']);
    expect([list.code, list.stderr]).toEqual([0, '']);
    expect(list.stdout.split('\n').filter(Boolean).map((l) => l.split(' | ')[0])).toEqual(['held', 'kept']);
    expect((await store(sb, ['search', 'held'])).stdout).toContain('items/held');
    expect(await store(sb, ['check', 'items'])).toMatchObject({ code: 0, stdout: '', stderr: '' });
    expect(await store(sb, ['check', 'loose'])).toMatchObject({ code: 1, stdout: 'loose/a: need: required and absent\nloose/b: need: required and absent\n', stderr: '' });
    expect(await store(sb, ['check', '--leftovers'])).toMatchObject({ code: 0, stdout: '', stderr: '' });
  });
});
