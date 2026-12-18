import { beforeAll, describe, expect, it } from 'vitest';
import { plantUnit } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { must, unit } from '../support/unit';

// The planted record the retired consolidation fold left, static bytes written by the fold verb
// before it retired (tests/fixtures/compliance/units): fold-read holds a finished fold (its FOLD
// START v4, the consolidated entry closing three receipts folded and referring to the carried
// open thread, its FOLD FINISH v4 closing the start done) and a later note; fold-open holds one
// unfinished FOLD START v4, a live receipt nothing finishes now.
const D = '2026-09-27';
const START = '2026-11-28-event-1795823394';
const BATCH = '2026-11-28-event-1795823395';
const FINISH = '2026-11-28-event-1795823396';
const OPEN = '2026-11-28-event-1795823399';
const FOLDED = [`${D}-fr-01`, `${D}-fr-03`, `${D}-fr-04`];
const LIVE = [`${D}-fr-02`, BATCH, FINISH, `${D}-fr-05`];

const heads = (text: string): string[] => text.split('\n').filter((l) => l.startsWith('@entry ')).map((l) => l.slice(7));

async function loaded(sb: string, u: string): Promise<string> {
  let pages = '';
  for (let p = 1; p <= 20 && !/^LOAD COMPLETE/m.test(pages); p++) pages += (await must(unit(sb, 'load', u, String(p)))).stdout;
  expect(pages).toMatch(/^LOAD COMPLETE/m);
  return pages;
}

describe.concurrent('the record an old consolidation fold left reads, lists, audits, and closes as any record', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      plantUnit(sb, 'fold-read');
      plantUnit(sb, 'fold-open');
    }, 'posix', 'folded-record');
  });

  it('[the-record-r3, the-record-r-agqjp] load and board carry the consolidated entry, the finish receipt, the carried open thread, and the later note, never the folded receipts or the finished start', async () => {
    const sb = fresh(snap);
    const board = (await must(unit(sb, 'board', 'fold-read'))).stdout;
    expect(heads(board)).toEqual(LIVE);
    expect(board).toContain(`  CLOSES: ${D}-fr-01 ${D}-fr-03 (folded: consolidated)`);
    expect(board).toContain(`  CLOSES: ${START} (done: the v4 consolidation fold complete)`);
    expect(board).toMatch(new RegExp(`^OPEN THREADS \\(awaiting outside the unit\\)\\n {2}${D}-fr-02 \\(A1\\): the human's answer$`, 'm'));
    expect(heads(await loaded(sb, 'fold-read'))).toEqual(LIVE);
    const open = heads(await loaded(sb, 'fold-open'));
    expect(open).toEqual([`${D}-fo-01`, `${D}-fo-02`, OPEN]);
  });

  it('[the-record-r-ftait] the audit reads both units clean, the carried open thread in its tail', async () => {
    const sb = fresh(snap);
    expect(await unit(sb, 'audit', 'fold-read').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, `OPEN THREADS (awaiting resolution):\n  line 11: ${D}-fr-02 (the human's answer)\n`, '']);
    expect(await unit(sb, 'audit', 'fold-open').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'open threads: none\n', '']);
  });

});
