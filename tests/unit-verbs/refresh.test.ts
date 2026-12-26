import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { unit } from '../support/unit';
import { plantUnitDeclarations } from './records-inputs';

describe('ctx unit refresh: the retired verb answers rc 0 with one line naming load', () => {
  it('H [the-engine-r13]: refresh prints its one line and runs no hook', async () => {
    const sb = stage('posix', 'refresh-retired');
    plantUnitDeclarations(sb);
    const begun = await unit(sb, 'begin', 'refresh-unit', '--objective=refresh semantics unit');
    expect([begun.code, begun.stderr]).toEqual([0, '']);
    const r = await unit(sb, 'refresh', 'refresh-unit');
    expect([r.code, r.stderr, r.stdout]).toEqual([
      0,
      '',
      "ctx unit refresh is gone: no refresh sweep; a conclusion's answer is the last look and the plan is tidied before a context ends; carry on (ctx unit load refresh-unit)\n",
    ]);
  });
});
