import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { must, run, seedUnit, unit } from '../support/unit';

const NOFIELD = 'finding update: error: no field to update (give --summary or --ref) (ERR_INVALID_ARGUMENT)\n';
const show = async (sb: string, u: string, name: string, ...flags: string[]): Promise<string> => (await unit(sb, 'finding', 'show', u, name, ...flags)).stdout;

describe.concurrent('ctx unit finding', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'sem-unit', 'semantic interface test');
      await seedUnit(sb, 'arch-unit', 'finding lifecycle unit');
      await must(unit(sb, 'finding', 'add', 'arch-unit', 'ARCH_DECISION', '--summary=Architecture decision 1', '--ref=file#.contexture/config'));
      await seedUnit(sb, 'f-unit', 'shared ref fixes');
      await must(unit(sb, 'finding', 'add', 'f-unit', 'F_NOREF', '--summary=first summary'));
      await must(unit(sb, 'finding', 'add', 'f-unit', 'F_REF', '--summary=ref summary', '--ref=file#.contexture/laws'));
      await must(unit(sb, 'finding', 'add', 'f-unit', 'F_LAST', '--summary=last summary'));
    }, 'posix', 'finding');
  });

  it('E-11a [the-record-r12]: finding add, show, and list; a summary carrying quotes and a backslash reads back verbatim', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'finding', 'add', 'sem-unit', 'ARCH_DECISION', '--summary=Architecture decision 1', '--ref=file#.contexture/config')).code).toBe(0);
    expect(await show(sb, 'sem-unit', 'ARCH_DECISION')).toContain('SUMMARY ::');
    expect(await show(sb, 'sem-unit', 'ARCH_DECISION', '--json')).toContain('"name":"ARCH_DECISION"');
    expect((await unit(sb, 'finding', 'add', 'sem-unit', 'QUOTED_SUMMARY', '--summary=the index ends with "index complete: N entries" and a path like C:\\tmp', '--ref=file#.contexture/config')).code).toBe(0);
    const list = (await unit(sb, 'finding', 'list', 'sem-unit')).stdout;
    expect(list).toMatch(/^ {2}ARCH_DECISION: /m);
    expect(list).toMatch(/^ {2}QUOTED_SUMMARY: /m);
    expect(list).toContain('ends with "index complete: N entries"');
    expect(list.split('\n').filter((l) => /^ {2}[A-Za-z0-9_-]*: /.test(l))).toHaveLength(2);
  });

  it('E-11c [the-record-r9]: finding update persists; an update with no field refuses with the one fixed line and changes nothing', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'finding', 'update', 'arch-unit', 'ARCH_DECISION', '--summary=Updated architecture decision')).code).toBe(0);
    expect(await show(sb, 'arch-unit', 'ARCH_DECISION')).toContain('Updated architecture decision');
    const raw = await run(sb, ['unit', 'finding', 'update', 'arch-unit', 'ARCH_DECISION'], { input: '@finding ARCH_DECISION\n  SUMMARY ::\n    Raw finding update.\n' });
    expect([raw.code, raw.stdout + raw.stderr]).toEqual([1, NOFIELD]);
    const empty = await unit(sb, 'finding', 'update', 'arch-unit', 'ARCH_DECISION', '--summary=');
    expect([empty.code, empty.stdout + empty.stderr]).toEqual([1, NOFIELD]);
    expect(await show(sb, 'arch-unit', 'ARCH_DECISION')).toContain('Updated architecture decision');
    const help = await unit(sb, 'finding', 'update', '--help');
    expect(help.stdout + help.stderr).toContain('no field refuses');
  });

  it('E-11c: finding supersede lists the successor; finding drop removes the finding', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'finding', 'supersede', 'arch-unit', 'ARCH_DECISION', 'ARCH_V2', '--summary=Architecture decision version 2')).code).toBe(0);
    expect((await unit(sb, 'finding', 'list', 'arch-unit')).stdout).toContain('ARCH_V2');
    expect((await unit(sb, 'finding', 'drop', 'arch-unit', 'ARCH_DECISION')).code).toBe(0);
    expect((await unit(sb, 'finding', 'show', 'arch-unit', 'ARCH_DECISION')).code).toBe(1);
  });

});
