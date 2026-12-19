import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { holdMove } from '../support/locks';
import { declare, EXISTS, INV, MISSING, refused, snapshot, store, storeState, SV } from './support';

const today = (): string => spawnSync('date', ['+%Y-%m-%d'], { encoding: 'utf8' }).stdout.trim();
const FIELDS = [
  'what: required block',
  'status: optional line one-of OPEN|PICKED|DROPPED default OPEN',
  'dumped: optional line default today',
  'tags: optional line list',
  'owner: optional line',
];

let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-records', async (sb) => {
    await declare(sb, 'ideas', 'given', FIELDS);
    await declare(sb, 'memos', 'generated', ['body: optional line']);
  });
});

describe.concurrent('the store records: put, set, delete, get', () => {
  it('[store-r2] put fills the absent defaults at write, prints the id, and get prints the record canonical', async () => {
    const sb = sandbox();
    const put = await store(sb, ['put', 'ideas/rust-driver', '--stdin=what', '--add-tags=a', '--add-tags=b', '--add-ref=unit#u/task/t'], 'an idea\n\nwith a blank line\n');
    expect([put.code, put.stdout, put.stderr]).toEqual([0, 'rust-driver\n', '']);
    const get = await store(sb, ['get', 'ideas/rust-driver']);
    expect([get.code, get.stderr]).toEqual([0, '']);
    expect(get.stdout).toBe(['what ::', '  an idea', '  ', '  with a blank line', 'status: "OPEN"', `dumped: "${today()}"`, 'tags: "a"', 'tags: "b"', 'ref: "unit#u/task/t"', ''].join('\n'));
  });
  it('[store-r2] set changes the named fields only, keeps the rest, and never fills a default at update', async () => {
    const sb = sandbox();
    await store(sb, ['put', 'ideas/one', '--stdin=what', '--add-tags=a', '--add-ref=unit#u/task/t'], 'one\n');
    const set = await store(sb, ['set', 'ideas/one', '--status=PICKED', '--remove-tags=a', '--add-ref=store#ideas/two', '--owner=me']);
    expect([set.code, set.stdout, set.stderr]).toEqual([0, 'one\n', '']);
    expect((await store(sb, ['get', 'ideas/one'])).stdout).toBe(['what ::', '  one', 'status: "PICKED"', `dumped: "${today()}"`, 'owner: "me"', 'ref: "unit#u/task/t"', 'ref: "store#ideas/two"', ''].join('\n'));
    await store(sb, ['set', 'ideas/one', '--unset=status', '--remove-ref=unit#u/task/t']);
    expect((await store(sb, ['get', 'ideas/one'])).stdout).toBe(['what ::', '  one', 'status: "OPEN"', `dumped: "${today()}"`, 'owner: "me"', 'ref: "store#ideas/two"', ''].join('\n'));
  });

  it('[store-r2] delete removes the record, retires its id in the declaration, and prints the id', async () => {
    const sb = sandbox();
    await store(sb, ['put', 'ideas/gone', '--stdin=what'], 'x\n');
    const del = await store(sb, ['delete', 'ideas/gone']);
    expect([del.code, del.stdout, del.stderr]).toEqual([0, 'gone\n', '']);
    refused(await store(sb, ['get', 'ideas/gone']), 'get', MISSING, "record 'ideas/gone' is retired (a deleted id is never handed out again)");
    expect((await store(sb, ['get', 'containers/ideas'])).stdout).toContain('retired: "gone"\n');
    expect(storeState(sb)).not.toContain('ideas/gone=');
  });
  it('[store-r4, the-engine-r-mvf01] while storage is being moved, put and set refuse rc 2 under their own names with the freeze\'s message and code, and every view reads unchanged', async () => {
    const sb = sandbox();
    await store(sb, ['put', 'ideas/one', '--stdin=what'], 'one\n');
    const before = [storeState(sb), (await store(sb, ['get', 'ideas/one'])).stdout, (await store(sb, ['list', 'ideas'])).stdout];
    holdMove(sb, 'fixture', 'live');
    for (const [verb, args] of [['put', ['put', 'ideas/two', '--stdin=what']], ['set', ['set', 'ideas/one', '--status=PICKED']]] as const) {
      const r = await store(sb, args, 'two\n');
      expect([r.code, r.stdout, r.stderr], verb).toEqual([2, '', `store ${verb}: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n`]);
    }
    expect([storeState(sb), (await store(sb, ['get', 'ideas/one'])).stdout, (await store(sb, ['list', 'ideas'])).stdout]).toEqual(before);
  });
});
