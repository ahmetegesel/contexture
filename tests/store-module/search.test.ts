import { beforeAll, describe, expect, it } from 'vitest';
import { run } from '../support/unit';
import { declare, INV, refused, snapshot, store } from './support';

let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-search', async (sb) => {
    await store(sb, ['put', 'containers/ideas', '--description=ideas about the needle', '--minting=given', '--add-fields=what: required block', '--add-fields=status: optional line']);
    await declare(sb, 'memos', 'generated', ['body: optional line']);
    await declare(sb, 'gone', 'given', ['body: optional line']);
    await store(sb, ['put', 'ideas/a-needle', '--stdin=what'], 'first line\na Needle in a block\nanother needle line\n');
    await store(sb, ['put', 'ideas/b-plain', '--stdin=what', '--status=needle status'], 'nothing here\n');
    await store(sb, ['put', 'ideas/c-none', '--stdin=what'], 'no match\n');
    await store(sb, ['put', 'gone/x', '--body=needle in a dropped container']);
    await store(sb, ['delete', 'containers/gone', '--why=gone']);
  });
});

describe.concurrent('the store search: the shared search shape', () => {
  it('[store-r9] answers {query, mode, total, rows}, one row per matching record of every live container, declarations never', async () => {
    const sb = sandbox();
    const m = (await store(sb, ['put', 'memos', '--body=a needle memo'])).stdout.trim();
    const r = await store(sb, ['search', 'needle', '--json']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(JSON.parse(r.stdout)).toEqual({
      query: 'needle',
      mode: 'exact',
      total: 3,
      rows: [
        { module: 'store', container: 'ideas', type: 'ideas', id: 'a-needle', address: 'store#ideas/a-needle', snippet: 'a Needle in a block', read: 'ctx store get ideas/a-needle' },
        { module: 'store', container: 'ideas', type: 'ideas', id: 'b-plain', address: 'store#ideas/b-plain', snippet: 'status: "needle status"', read: 'ctx store get ideas/b-plain' },
        { module: 'store', container: 'memos', type: 'memos', id: m, address: `store#memos/${m}`, snippet: 'body: "a needle memo"', read: `ctx store get memos/${m}` },
      ],
    });
  });
});
