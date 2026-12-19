import { describe, expect, it } from 'vitest';
import { data } from '../support/data';
import { answer, refused } from '../support/wire';
import { at, TUNIT } from './chain';

describe.concurrent('the fresh store through the unit data script', () => {
  it('TC25 [the-engine-r17, the-engine-r18]: an unknown function refuses rc2 ERR_CAPABILITY_UNSUPPORTED, unit.export and unit.import among them', async () => {
    const sb = await at('empty');
    refused(await data(sb, 'non_existent_subsystem.method'), 'non_existent_subsystem.method', 2, 'ERR_CAPABILITY_UNSUPPORTED', "unknown function 'non_existent_subsystem.method'");
    refused(await data(sb, 'unit.export', [TUNIT]), 'unit.export', 2, 'ERR_CAPABILITY_UNSUPPORTED', "unknown function 'unit.export'");
    const dump = '{"kind":"unit","format":"contexture-dump","version":1,"unit":"tc25-u","extras":0}\n';
    refused(await data(sb, 'unit.import', ['tc25-u'], dump), 'unit.import', 2, 'ERR_CAPABILITY_UNSUPPORTED', "unknown function 'unit.import'");
    const list = answer(await data(sb, 'session.list'), 'session.list');
    expect(list.units.map((u: { unit: string }) => u.unit)).not.toContain('tc25-u');
  });
});
