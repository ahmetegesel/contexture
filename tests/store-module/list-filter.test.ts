import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { declare, INV, MISSING, refused, snapshot, store } from './support';

const FIELDS = ['what: required block', 'status: optional line one-of OPEN|PICKED|DROPPED default OPEN', 'tags: optional line list', 'owner: optional line'];

let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-list', async (sb) => {
    await declare(sb, 'ideas', 'given', FIELDS);
    await store(sb, ['put', 'ideas/one', '--stdin=what', '--add-tags=x', '--add-ref=unit#u/task/t'], 'one\n');
    await store(sb, ['put', 'ideas/two', '--stdin=what', '--status=PICKED', '--add-tags=x', '--add-tags=y', '--owner=me'], 'two\n');
    await store(sb, ['put', 'ideas/three', '--stdin=what'], 'three\n');
  });
});

const plantRecord = (sb: string, key: string, body: string): void => {
  const path = join(sb, '.contexture/store', key);
  mkdirSync(join(path, '..'), { recursive: true });
  writeFileSync(path, body);
};

describe.concurrent('the store list: the exact field filter', () => {
  it('[store-r5] list prints one line per record in key order: the id, then its line fields, block fields left out', async () => {
    const r = await store(sandbox(), ['list', 'ideas']);
    const ts = '\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}\\.\\d{6}Z';
    const tail = (version: number): string => ` \\| _born: ${ts} \\| _changed: ${ts} \\| _change: not_said \\| _version: ${version}`;
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toMatch(new RegExp(`^one \\| status: OPEN \\| tags: x \\| ref: unit#u/task/t${tail(1)}\\nthree \\| status: OPEN${tail(1)}\\ntwo \\| status: PICKED \\| tags: x, y \\| owner: me${tail(1)}\\n$`));
  });
});
describe.concurrent('the store check: records against the current declaration', () => {
  it('[store-r6] check names each nonconforming record and field, one line each, rc 1', async () => {
    const sb = sandbox();
    plantRecord(sb, 'ideas/bad', 'status: "MAYBE"\ncolour: "red"\nref: "unit#u/task/t"\n');
    const r = await store(sb, ['check', 'ideas']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, "ideas/bad: what: required and absent\nideas/bad: status: 'MAYBE' is not one of OPEN|PICKED|DROPPED\nideas/bad: colour: not declared (a leftover field)\n", '']);
  });
});
