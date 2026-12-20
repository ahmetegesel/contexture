import { appendFileSync, readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { pictureBefore, unitsPicture } from '../support/picture';
import { artifactPath } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { must, seedUnit, unit } from '../support/unit';

const anchor = async (sb: string, u: string): Promise<string | undefined> => (await unit(sb, 'load', u)).stdout.split('\n').find((l) => l.startsWith('current_anchor: '));

describe.concurrent('the unit lifecycle verbs: bootstrap, stamp, close, reopen, refs', () => {
  it('R-a [the-record-r11]: bootstrap refuses no argument, an existing slug, and a malformed slug rc 1', async () => {
    const sb = stage('posix', 'life-boot');
    expect((await unit(sb, 'bootstrap')).code).toBe(1);
    expect((await unit(sb, 'bootstrap', 'u1', 'refusal unit')).code).toBe(0);
    expect((await unit(sb, 'bootstrap', 'u1', 'again')).code).toBe(1);
    expect((await unit(sb, 'bootstrap', 'bad slug', 'x')).code).toBe(1);
  });

  it('R-h: refs refuses the unit itself and a missing unit rc 1', async () => {
    const sb = stage('posix', 'life-refs');
    await seedUnit(sb, 'u1');
    expect((await unit(sb, 'refs', 'u1', 'u1')).code).toBe(1);
    expect((await unit(sb, 'refs', 'u1', 'nosuch')).code).toBe(1);
  });

  it('[the-record-r21] close warns on an open task on stderr and still closes rc 0, printing CLOSED', async () => {
    const sb = stage('posix', 'life-close-warn');
    await seedUnit(sb, 'cw-unit');
    await must(unit(sb, 'task', 'add', 'cw-unit', 'cw-open', '--objective=Left open at close'));
    const r = await unit(sb, 'close', 'cw-unit');
    expect(r.code).toBe(0);
    expect(r.stderr).toMatch(/^WARNING: open tasks: cw-open$/m);
    expect(r.stdout).toMatch(/^CLOSED: cw-unit$/m);
    expect((await unit(sb, 'load', 'cw-unit', '1')).stdout).toMatch(/^status: CLOSED/m);
  });

  it('S1-b [the-record-r21]: reopen refuses an ACTIVE or missing unit; close then reopen flips the status back and lists the unit again', async () => {
    const sb = stage('posix', 'life-reopen');
    await seedUnit(sb, 'rw-unit');
    expect((await unit(sb, 'reopen', 'rw-unit')).code).toBe(1);
    expect((await unit(sb, 'reopen', 'nosuch')).code).toBe(1);
    expect((await unit(sb, 'close', 'rw-unit')).code).toBe(0);
    expect((await unit(sb, 'list')).stdout).not.toMatch(/^rw-unit$/m);
    const r = await unit(sb, 'reopen', 'rw-unit');
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('REOPENED: rw-unit');
    expect((await unit(sb, 'load', 'rw-unit', '1')).stdout).toMatch(/^status: ACTIVE/m);
    expect((await unit(sb, 'list')).stdout).toMatch(/^rw-unit$/m);
  });

  it('E3-f [the-record-r3]: stamp takes the unit alone; a receipt text refuses and leaves the anchor; the anchor carries its number and date only', async () => {
    const sb = stage('posix', 'life-stamp');
    await seedUnit(sb, 'e3-unit', 'input checks unit');
    const before = await anchor(sb, 'e3-unit');
    const refusal = await unit(sb, 'stamp', 'e3-unit', 'a receipt text');
    expect(refusal.code).toBe(1);
    expect(refusal.stderr).toContain('ctx unit stamp <unit>');
    expect(refusal.stderr).toMatch(/\(ERR_INVALID_ARGUMENT\)$/m);
    expect(await anchor(sb, 'e3-unit')).toBe(before);
    const stamped = await unit(sb, 'stamp', 'e3-unit');
    expect(stamped.code).toBe(0);
    expect(stamped.stdout + stamped.stderr).toBe('transition: A1 -> A2\n');
    expect((await unit(sb, 'search', '@anchor A2', '--unit=e3-unit', '--json')).stdout).toMatch(/"snippet":"@anchor A2 \d{4}-\d{2}-\d{2}"/);
    expect((await unit(sb, 'search', 'attention', '--unit=e3-unit', '--type=session')).stdout).not.toContain('@anchor A2');
    const journal = artifactPath(sb, 'e3-unit', 'journal');
    expect(readFileSync(journal, 'utf8').split('\n').filter((l) => /^@anchor A2 \d{4}-\d{2}-\d{2}$/.test(l))).toHaveLength(1);
    appendFileSync(journal, '@anchor A3 ("continues A2", attention: a legacy receipt kept)\n');
    expect((await unit(sb, 'search', 'a legacy receipt kept', '--unit=e3-unit', '--json')).stdout).toContain('"snippet":"@anchor A3 (\\"continues A2\\", attention: a legacy receipt kept)"');
  });

});

describe.concurrent('the objective verb', () => {
  let sb0: string;
  const UNITS = [{ unit: 'ob-unit' }];
  const picture = (sb: string): Promise<string> => unitsPicture(sb, UNITS);
  const freshBefore = pictureBefore(UNITS);
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'ob-unit', 'the first wording');
    }, 'posix', 'objective');
  });

  it('OB-a [the-record-r1, the-record-r-objv1]: objective rewords an ACTIVE unit, prints the new wording, and lands its receipt of the old and new wording with no thread', async () => {
    const sb = fresh(sb0);
    const before = await freshBefore(sb0);
    const r = await unit(sb, 'objective', 'ob-unit', 'the second wording');
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'objective: "the second wording"\n', '']);
    // the picture instrument's own control: the reword changes it, so the refusals' equal-after
    // assertions below are not the same answer on every input
    expect(await picture(sb)).not.toBe(before);
    expect((await unit(sb, 'load', 'ob-unit', '1')).stdout.split('\n')).toContain('objective: "the second wording"');
    const board = (await unit(sb, 'board', 'ob-unit')).stdout;
    expect(board).toMatch(/^@entry \d{4}-\d{2}-\d{2}-objective\n {2}ANCHOR: A1\n {2}WHAT: "objective reworded from "the first wording" to "the second wording""\n {2}THREAD: none$/m);
    expect((await unit(sb, 'audit', 'ob-unit')).code).toBe(0);
  });
});
