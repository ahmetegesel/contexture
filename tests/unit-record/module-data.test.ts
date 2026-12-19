import { describe, expect, it } from 'vitest';
import { ok } from '../support/record';
import { fresh, seedSteps } from '../support/snapshot';
import { payload } from '../support/wire';

const unitPayload = (u: string) => payload().kv('objective', `unit ${u} needle`).kv('attention', 't').kl('repos');
const task = (objective: string, ...refs: string[]) => payload().kv('objective', objective).kl('refs', ...refs).toString();

const seeded = seedSteps('module-data', [
  { name: 'empty', build: async () => undefined },
  {
    name: 'UD1',
    build: async (sb) => {
      expect((await ok(sb, 'session.create', ['u1'], unitPayload('u1'))).state.status).toBe('ACTIVE');
      expect((await ok(sb, 'session.create', ['u2'], unitPayload('u2'))).unit).toBe('u2');
      expect((await ok(sb, 'task.add', ['u1', 't1'], task('a needle in the first task'))).task.slug).toBe('t1');
    },
  },
]);

const at = async () => fresh(await seeded('UD1'));

describe.concurrent('the unit module\'s own data cases', () => {
  it('UD-3 [the-record-r18]: the data level takes every full address shape as written; the target check is the verbs\', through each owner\'s get, before the call', async () => {
    const sb = await at();
    const refs = ['unit#u1/task/t1', 'unit#u1/task/missing', 'unit#u1/lane/l1/report/claim', 'file#docs/the-engine.md#the-unit-module', 'store#ideas/x', 'docs#workspace/the-record/header'];
    expect((await ok(sb, 'task.add', ['u1', 't-ok'], task('full address refs', ...refs))).task.refs).toEqual(refs);
  });
});
