import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import { launch } from '../support/exec';
import { artifactPath } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, laneFlags, must, plantRhythms, run, seedUnit, unit } from '../support/unit';
import { SHAPES } from './inputs';
import { CTX } from '../support/ctx';

const D = '2026-09-27';
const FIDELITY = '# fidelity\n\nA1 :: printf \'@task x\\n  STATUS: TODO\\n\' | ctx x\ncols\tsplit by a tab\n"a", "b" quote-comma\nends in a backslash \\\nlast line\nVERDICT :: the fidelity body\nFINDINGS :: the fidelity findings\n';
const written = (u: string, l: string, body: string): string => `lane report written: ${l} in ${u} (${Buffer.byteLength(body)} bytes)\n`;
const report = (sb: string, u: string, l: string, input: string) => run(sb, ['lane', 'report', u, l], { input });
const recipeOf = async (sb: string, l: string): Promise<string> => (await must(lane(sb, 'show', 'sem-unit', l, 'recipe'))).stdout;

const fed = { input: '# a recipe on stdin\nMISSION\n  GOAL: "never read"\n' };

const files = (sb: string, u: string, l: string): string[] => ['recipe', 'journal', 'report'].map((a) => {
  try {
    return readFileSync(artifactPath(sb, u, `lane/${l}/${a}`), 'latin1');
  } catch {
    return `absent ${a}`;
  }
});

const REFUSALS = [
  ['with a malformed ref', ['sem-unit', 'r-lane', ...laneFlags(['--ref=bare word'])], `lane create: error: malformed ref 'bare word': ${SHAPES}\n`],
  ['with a retired ref', ['sem-unit', 'r-lane', ...laneFlags(['--ref=lanes/x-lane/report'])], "lane create: error: malformed ref 'lanes/x-lane/report': a reference is a full address <owner>#<path>; write unit#sem-unit/lane/x-lane/report (ERR_INVALID_ARGUMENT)\n"],
  ['with an empty ref', ['sem-unit', 'r-lane', ...laneFlags(['--ref='])], `lane create: error: malformed ref '': ${SHAPES}\n`],
  ['with an empty ref in the spaced form', ['sem-unit', 'r-lane', ...laneFlags(['--ref', ''])], `lane create: error: malformed ref '': ${SHAPES}\n`],
] as const;

describe.concurrent('ctx lane: create, record, report, show', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      plantRhythms(sb);
      await seedUnit(sb, 'sem-unit', 'semantic interface test');
      await must(createLane(sb, 'sem-unit', 'sub-lane', ['--goal=lane test subagent']));
      await seedUnit(sb, 'x-unit', 'defect regression unit');
      await must(createLane(sb, 'x-unit', 'x-lane'));
      await must(lane(sb, 'record', 'x-unit', 'x-lane', '--what=First lane event', `--slug=${D}-x-l1`));
      for (const e of ['x-e1', 'x-d1', 'x-d2']) await must(unit(sb, 'record', 'x-unit', `--what=the ${e} entry`, `--slug=${D}-${e}`));
      await must(unit(sb, 'task', 'add', 'x-unit', 'probe-task', '--objective=the probe task'));
    }, 'posix', 'lane');
  });

  it('E-14 [the-record-r11, the-record-r15]: lane create composes the recipe from its brief flags; an existing lane refuses rc 1 ERR_ENTITY_EXISTS with its recipe unchanged', async () => {
    const sb = fresh(sb0);
    expect((await createLane(sb, 'sem-unit', 'new-lane')).code).toBe(0);
    const before = await recipeOf(sb, 'sub-lane');
    expect(before).toContain('\nGOAL ::\n  lane test subagent\n');
    const again = await createLane(sb, 'sem-unit', 'sub-lane', ['--goal=again']);
    expect(again.code).toBe(1);
    expect(again.stderr).toContain('ERR_ENTITY_EXISTS');
    expect(await recipeOf(sb, 'sub-lane')).toBe(before);
  });

  it('[the-record-r15] every short and long lane form a user can type answers: record -w -s -t -r, report -b, show --json and each artifact prefix', async () => {
    const sb = fresh(sb0);
    const rec = await run(sb, ['lane', 'record', 'sem-unit', 'sub-lane', '-w', 'a short flag entry', '-s', `${D}-short-1`, '-t', 'the report', '-r', 'file#.contexture/config', '--json']);
    expect([rec.code, rec.stderr]).toEqual([0, '']);
    expect(JSON.parse(rec.stdout).entry.slug).toBe(`${D}-short-1`);
    const rep = await run(sb, ['lane', 'report', 'sem-unit', 'sub-lane', '-b', 'VERDICT :: done by -b\nFINDINGS :: the short flag findings']);
    expect([rep.code, rep.stderr]).toEqual([0, '']);
    expect(rep.stdout).toBe(`lane report written: sub-lane in sem-unit (${Buffer.byteLength('VERDICT :: done by -b\nFINDINGS :: the short flag findings\n')} bytes)\n`);
    for (const artifact of ['report', 'recipe', 'journal']) {
      const one = await run(sb, ['lane', 'show', 'sem-unit', 'sub-lane', artifact, '--json']);
      expect([one.code, one.stderr], artifact).toEqual([0, '']);
      JSON.parse(one.stdout);
    }
    expect((await run(sb, ['lane', 'show', 'sem-unit', 'sub-lane', '--json'])).code).toBe(0);
    expect((await run(sb, ['lane', 'show', 'sem-unit', 'sub-lane', 'bogus'])).code).toBe(1);
  });

  it.for(REFUSALS)('[the-record-r9, the-record-r-xbt3g]: lane create %s refuses rc 1 with its one stderr line, nothing written', async ([, argv, line]) => {
    const sb = fresh(sb0);
    const r = await run(sb, ['lane', 'create', ...argv], fed);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
    const shown = await lane(sb, 'show', 'sem-unit', 'r-lane', 'recipe');
    expect(shown.code).toBe(1);
    expect(shown.stderr).toContain('ERR_ENTITY_NOT_FOUND');
  });

  it.for(REFUSALS)('[the-record-r-xbt3g]: lane create --replace over an existing lane %s reruns the create check and refuses with its one stderr line, the recipe, journal, and report byte equal', async ([, argv, line]) => {
    const sb = fresh(sb0);
    const before = files(sb, 'sem-unit', 'sub-lane');
    const [u, , ...flags] = argv;
    const target = argv[1] === 'r-lane' ? 'sub-lane' : argv[1];
    const r = await run(sb, ['lane', 'create', u, target, '--replace', ...flags], fed);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
    expect(files(sb, 'sem-unit', 'sub-lane')).toEqual(before);
  });

  it('[the-record-r15, the-record-r17]: lane create never reads stdin: a full flag set returns rc 0 under a stdin held open, and beside a recipe on stdin it stores the composed recipe', async () => {
    const sb = fresh(sb0);
    const held = launch(CTX, ['lane', 'create', 'sem-unit', 'held-lane', ...laneFlags()], { cwd: sb, input: null });
    const done = await Promise.race([held.result, new Promise<null>((r) => setTimeout(() => r(null), 60_000))]);
    held.child.stdin?.end();
    expect(done?.code).toBe(0);
    await must(run(sb, ['lane', 'create', 'sem-unit', 'beside-lane', ...laneFlags()], { input: '# a stdin recipe\nMISSION\n  GOAL: "never stored"\n' }));
    const recipe = await recipeOf(sb, 'beside-lane');
    expect(recipe.startsWith('@recipe beside-lane\n')).toBe(true);
    expect(recipe).not.toContain('a stdin recipe');
  });

  it('E-14 [the-record-r15]: lane record lands in the lane journal and never in the unit journal', async () => {
    const sb = fresh(sb0);
    expect((await lane(sb, 'record', 'sem-unit', 'sub-lane', '--what=lane event 1')).code).toBe(0);
    expect((await lane(sb, 'show', 'sem-unit', 'sub-lane', 'journal')).stdout).toContain('lane event 1');
    expect((await unit(sb, 'entry', 'list', 'sem-unit')).stdout).not.toContain('lane event 1');
  });

  it('E-14 [the-record-r16, the-record-r17]: a --body report reads back; a stdin report reads back byte for byte through report and show, the write printing one line with its size', async () => {
    const sb = fresh(sb0);
    expect((await lane(sb, 'report', 'sem-unit', 'sub-lane', '--body=VERDICT :: lane report summary\nFINDINGS :: the body report')).code).toBe(0);
    expect((await lane(sb, 'show', 'sem-unit', 'sub-lane', 'report')).stdout).toContain('lane report summary');
    const write = await report(sb, 'sem-unit', 'sub-lane', FIDELITY);
    expect(write.code).toBe(0);
    expect(write.stdout + write.stderr).toBe(written('sem-unit', 'sub-lane', FIDELITY));
    expect((await report(sb, 'sem-unit', 'sub-lane', '')).bytes.toString()).toBe(FIDELITY);
    expect((await lane(sb, 'show', 'sem-unit', 'sub-lane', 'report')).bytes.toString()).toBe(FIDELITY);
    expect(readFileSync(artifactPath(sb, 'sem-unit', 'lane/sub-lane/report'), 'utf8')).toBe(FIDELITY);
  });

  it('[the-record-r17] lane show exits under a stdin held open, while lane report without --body waits on it', async () => {
    const sb = fresh(sb0);
    const heldBody = 'VERDICT :: held stdin report\nFINDINGS :: the held report\n';
    await must(lane(sb, 'report', 'sem-unit', 'sub-lane', `--body=${heldBody.slice(0, -1)}`));
    const shown = launch(CTX, ['lane', 'show', 'sem-unit', 'sub-lane', 'report'], { cwd: sb, input: null });
    const done = await Promise.race([shown.result, new Promise<null>((r) => setTimeout(() => r(null), 60_000))]);
    expect(done?.stdout).toBe(heldBody);
    const waiting = launch(CTX, ['lane', 'report', 'sem-unit', 'sub-lane'], { cwd: sb, input: null });
    const early = await Promise.race([waiting.result, new Promise<null>((r) => setTimeout(() => r(null), 3_000))]);
    expect(early).toBeNull();
    waiting.child.stdin?.end();
    expect((await waiting.result).stdout).toBe(heldBody);
  });
});
