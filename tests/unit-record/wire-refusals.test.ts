import { describe, it } from 'vitest';
import { data } from '../support/data';
import { mk, ok } from '../support/record';
import { stage } from '../support/stage';
import { payload, refused } from '../support/wire';

const U = 'wr';

// The record data wire's argument grammar moved to the record crate's tests/wire.rs. This one
// case stays outside because it proves the placed data program still carries the argv through
// to the engine's refusal at the process boundary.
describe('the record data wire keeps the shell\'s extra-argument refusal at the process boundary', () => {
  it('task.get refuses an argument it does not take through the placed program', async () => {
    const sb = stage('posix', 'wire-extra');
    await mk(sb, U);
    await ok(sb, 'task.add', [U, 't1'], payload().kv('objective', 'one'));
    refused(await data(sb, 'task.get', [U, 't1', 'extra']), 'task.get', 1, 'ERR_INVALID_ARGUMENT', "unexpected argument 'extra'");
  });
});
