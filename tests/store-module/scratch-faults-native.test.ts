import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { sandbox as tmp } from '../support/sandbox';
import { run } from '../support/unit';
import { declare, snapshot, store, storeState } from './support';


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
