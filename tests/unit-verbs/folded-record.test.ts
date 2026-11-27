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

  it('[the-record-r14, the-record-r4] entry show and get read a folded receipt closed by the consolidated entry with its folded reason, and the fold receipts as written', async () => {
    const sb = fresh(snap);
    for (const slug of FOLDED) {
      const shown = JSON.parse((await must(unit(sb, 'entry', 'show', 'fold-read', slug, '--json'))).stdout).entry;
      expect([shown.closed, shown.closed_by, shown.close_reason], slug).toEqual([true, BATCH, 'folded: consolidated']);
    }
    const batch = JSON.parse((await must(unit(sb, 'entry', 'show', 'fold-read', BATCH, '--json'))).stdout).entry;
    expect(batch.closed).toBe(false);
    expect(batch.closers.map((c: { targets: string[]; verdict: string; reason: string }) => [c.targets, c.verdict, c.reason])).toEqual([
      [[`${D}-fr-01`, `${D}-fr-03`], 'folded', 'consolidated'],
      [[`${D}-fr-04`], 'folded', 'consolidated'],
    ]);
    expect(batch.refs).toHaveLength(4);
    const start = (await must(unit(sb, 'get', `fold-read/entry/${START}`))).stdout;
    expect(start).toMatch(new RegExp(`^@entry ${START}\\n {2}ANCHOR: A1\\n {2}WHAT: "FOLD START v4 fold-read scope=4 chunks=1 lanes=1 `));
    expect((await must(unit(sb, 'entry', 'show', 'fold-read', FINISH))).stdout).toContain(`  WHAT: "FOLD FINISH v4 ${START} batches=1 covered=3 carried=1 open threads :: coverage zero; audit clean"`);
    const unfinished = JSON.parse((await must(unit(sb, 'entry', 'show', 'fold-open', OPEN, '--json'))).stdout).entry;
    expect([unfinished.closed, unfinished.thread, unfinished.group]).toEqual([false, 'none', 'fold']);
  });

  it('[the-record-r4] entry list names every entry, folded or live, and closure names each closer with its verdict', async () => {
    const sb = fresh(snap);
    const listed = (await must(unit(sb, 'entry', 'list', 'fold-read'))).stdout.split('\n').filter(Boolean).map((l) => l.trim().split(' ')[1]?.replace(/:$/, ''));
    expect(listed).toEqual([`${D}-fr-01`, `${D}-fr-02`, `${D}-fr-03`, `${D}-fr-04`, START, BATCH, FINISH, `${D}-fr-05`]);
    expect((await must(unit(sb, 'entry', 'closure', 'fold-read', `${D}-fr-04`))).stdout).toBe(
      `closure fold-read ${D}-fr-04: closed (folded)\n\ncloser ${BATCH} (A1)\n  CLOSES: ${D}-fr-04 (folded: consolidated)\n`,
    );
    expect((await must(unit(sb, 'entry', 'closure', 'fold-read', START))).stdout).toBe(
      `closure fold-read ${START}: closed (done)\n\ncloser ${FINISH} (A1)\n  CLOSES: ${START} (done: the v4 consolidation fold complete)\n`,
    );
    expect((await must(unit(sb, 'entry', 'closure', 'fold-read', `${D}-fr-02`))).stdout).toMatch(/: open\n/);
  });

  it('[the-record-r-ftait] the audit reads both units clean, the carried open thread in its tail', async () => {
    const sb = fresh(snap);
    expect(await unit(sb, 'audit', 'fold-read').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, `OPEN THREADS (awaiting resolution):\n  line 11: ${D}-fr-02 (the human's answer)\n`, '']);
    expect(await unit(sb, 'audit', 'fold-open').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'open threads: none\n', '']);
  });

  it('[the-record-r5, the-record-r21] an unfinished fold start closes dropped through ctx unit record, a new closer still takes folded, and the unit closes', async () => {
    const sb = fresh(snap);
    await must(unit(sb, 'record', 'fold-open', '--what=The unfinished fold start closes: the fold verb retired', `--closes=${OPEN} (dropped: the fold verb retired)`));
    expect(heads((await must(unit(sb, 'board', 'fold-open'))).stdout)).not.toContain(OPEN);
    expect((await must(unit(sb, 'entry', 'closure', 'fold-open', OPEN))).stdout).toMatch(new RegExp(`^closure fold-open ${OPEN}: closed \\(dropped\\)$`, 'm'));
    expect((await unit(sb, 'audit', 'fold-open')).code).toBe(0);
    await must(unit(sb, 'record', 'fold-read', '--what=The note after the fold, folded by hand', `--closes=${D}-fr-05 (folded: the verdict still reads)`));
    expect((await must(unit(sb, 'entry', 'closure', 'fold-read', `${D}-fr-05`))).stdout).toMatch(new RegExp(`^closure fold-read ${D}-fr-05: closed \\(folded\\)$`, 'm'));
    expect((await unit(sb, 'audit', 'fold-read')).code).toBe(0);
    expect((await must(unit(sb, 'close', 'fold-read'))).stdout).toContain('CLOSED: fold-read');
    expect((await must(unit(sb, 'list', '--all'))).stdout).toMatch(/^fold-read \[CLOSED\] A2$/m);
  });
});
