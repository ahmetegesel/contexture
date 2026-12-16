import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { RECORD_LEAK, RECORD_ROOT } from '../support/drawer';
import { launch } from '../support/exec';
import { artifactPath } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { createLane, execBytes, LANE_BRIEF, lane, laneFlags, must, plantArtifact, plantRhythms, rhythm, run, seedUnit, unit } from '../support/unit';
import { latin1, SHAPES } from './inputs';
import { CTX } from '../support/ctx';

const D = '2026-09-27';
const argvCase = caseSkip(CASE_SKIP_REASONS.argv);
const FIDELITY = '# fidelity\n\nA1 :: printf \'@task x\\n  STATUS: TODO\\n\' | ctx x\ncols\tsplit by a tab\n"a", "b" quote-comma\nends in a backslash \\\nlast line\nVERDICT :: the fidelity body\nFINDINGS :: the fidelity findings\n';
const written = (u: string, l: string, body: string): string => `lane report written: ${l} in ${u} (${Buffer.byteLength(body)} bytes)\n`;
const report = (sb: string, u: string, l: string, input: string) => run(sb, ['lane', 'report', u, l], { input });
const recipeOf = async (sb: string, l: string): Promise<string> => (await must(lane(sb, 'show', 'sem-unit', l, 'recipe'))).stdout;

const S_TMP = 'never use /tmp or any path outside the workspace';
const S_PROMPT = 'a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach';
const S_BACKGROUND = 'never leave a background process running when you finish; a command that hangs is stopped, never abandoned';
const bounded = (text: string): boolean => text.includes(S_TMP) && text.includes(S_PROMPT);
const LEAK = new RegExp(`${RECORD_LEAK.source}|AGENTS\\.generated\\.md|ctx docs`);
const PURPOSE = {
  goal: '--goal (the deliverable or decision the lane feeds, and where it stops)',
  branch: '--branch (the checkout or worktree and its branch, at a commit)',
  writes: '--writes (read only, or the roots it edits and how it commits)',
  scope: '--scope (a step or question with its exit condition)',
  report: '--report (a section the report owes: its name and what it carries)',
};
const missing = (...flags: (keyof typeof PURPOSE)[]): string => `lane create: error: missing ${flags.map((f) => PURPOSE[f]).join(', ')}; the brief comes only as flags, stdin is never read: ctx lane help create (ERR_INVALID_ARGUMENT)\n`;
const refusal = (message: string): string => `lane create: error: ${message} (ERR_INVALID_ARGUMENT)\n`;
const fed = { input: '# a recipe on stdin\nMISSION\n  GOAL: "never read"\n' };

const prompt = (u: string, l: string): string[] => [
  `You are a dispatched subagent working lane ${l} of unit ${u}. Your full brief is the lane recipe: read it first and follow it exactly: ctx lane show ${u} ${l} recipe`,
  `Hard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/${l}/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every shell command runs through ctx run; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the recipe's write scope adds.`,
  'Return a short summary only; the report carries the substance.',
];
const replaced = (u: string, l: string): string => [`lane replaced: ${l} in ${u}`, '', "dispatch prompt (the subagent's launch message; never stored):", ...prompt(u, l), ''].join('\n');
const started = (l: string): string => `lane.create: error: lane '${l}' is started; lane.create replace moves only from an unstarted lane; a started lane takes a new lane (ERR_INVALID_TRANSITION)\n`;
const files = (sb: string, u: string, l: string): string[] => ['recipe', 'journal', 'report'].map((a) => {
  try {
    return readFileSync(artifactPath(sb, u, `lane/${l}/${a}`), 'latin1');
  } catch {
    return `absent ${a}`;
  }
});

const FULL = [
  '--goal=map the probe callers for the probe task; stop at the report',
  '--branch', 'the sandbox checkout on its current branch, at its seed',
  '--writes=read only',
  '--scope=list every probe caller; done when each names its file and symbol',
  '--scope', 'mark the callers the task touches',
  '--report=CALLERS :: each caller with its file and symbol',
  '--report=OPEN :: anything the lane could not settle',
  `--ref=unit#x-unit/entry/${D}-x-e1`,
  '--ref=unit#x-unit/lane/x-lane/recipe',
  '--ref', 'unit#x-unit/lane/x-lane/journal',
  '--task=unit#x-unit/task/probe-task',
  `--decision=unit#x-unit/entry/${D}-x-d1`,
  `--decision=unit#x-unit/entry/${D}-x-d2`,
  '--rhythm=probe 1 OPEN',
  '--fact=the probe module is base',
  '--fact=no install of any kind',
  '--substrate=the sandbox holds the shipped base alone',
];
const FULL_RECIPE = [
  '@recipe full-lane',
  '  UNIT: sem-unit',
  '  LANE: full-lane',
  '  BRANCH: the sandbox checkout on its current branch, at its seed',
  '  RHYTHM: probe 1 OPEN',
  '  TASKS: unit#x-unit/task/probe-task',
  `  DECISIONS: unit#x-unit/entry/${D}-x-d1, unit#x-unit/entry/${D}-x-d2`,
  '',
  'GOAL ::',
  '  map the probe callers for the probe task; stop at the report',
  '',
  'REFS ::',
  `  unit#x-unit/entry/${D}-x-e1`,
  '  unit#x-unit/lane/x-lane/recipe',
  '  unit#x-unit/lane/x-lane/journal',
  '',
  'SCOPE ::',
  '  1. list every probe caller; done when each names its file and symbol',
  '  2. mark the callers the task touches',
  '',
  'FACTS ::',
  '  the probe module is base',
  '  no install of any kind',
  '',
  'SUBSTRATE ::',
  '  the sandbox holds the shipped base alone',
  '',
  'BOUNDARY (hard rules) ::',
  '  1. never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/full-lane/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach',
  '  2. every shell command runs through the runner: ctx run <cmd>, or piped through it; never leave a background process running when you finish; a command that hangs is stopped, never abandoned',
  '  3. the record only through ctx: your record writes are your lane journal (ctx lane record sem-unit full-lane) and your report (ctx lane report sem-unit full-lane), plus only what the write scope adds',
  '  4. write scope: read only',
  '  5. a decision within this recipe is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it',
  '',
  'BOOT (read only, before any work) ::',
  "  the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); ctx unit load sem-unit until a page reads complete; this recipe (ctx lane show sem-unit full-lane recipe); every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address), since the load carries only the live journal and the open tasks whole. Your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside the WHAT; an unresolved REF is a brief defect: stop and report it.",
  '',
  'JOURNAL ::',
  '  ctx lane record sem-unit full-lane at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each WHAT carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread.',
  '',
  'REPORT (ctx lane report sem-unit full-lane, the body on stdin; self-sufficient: the dispatcher reads only the report) ::',
  '  @report full-lane',
  '  VERDICT :: done, partial, or drifted, with one line why',
  '  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#sem-unit/lane/full-lane/report/<NAME> resolves it (ctx unit get sem-unit/lane/full-lane/report/<NAME>)',
  '  CALLERS :: each caller with its file and symbol',
  '  OPEN :: anything the lane could not settle',
  '  The report and the journal land no matter the outcome; return a short summary only.',
  '',
].join('\n');
const REFUSALS = [
  ['with no flag and a recipe on stdin', ['sem-unit', 'r-lane'], missing('goal', 'branch', 'writes', 'scope', 'report')],
  ['missing two flags', ['sem-unit', 'r-lane', '--goal=g', '--branch=b', '--writes=w'], missing('scope', 'report')],
  ['with an empty value', ['sem-unit', 'r-lane', ...laneFlags(['--goal='])], missing('goal')],
  ['given a single flag twice', ['sem-unit', 'r-lane', ...laneFlags(), '--writes=again'], refusal('--writes given twice; it takes one value')],
  ['ending in a flag with no value', ['sem-unit', 'r-lane', ...laneFlags(), '--fact'], refusal('--fact needs a value')],
  ['with an unknown flag', ['sem-unit', 'r-lane', ...laneFlags(), '--bogus=1'], refusal("unknown option '--bogus=1'")],
  ['with an extra argument', ['sem-unit', 'r-lane', 'extra', ...laneFlags()], refusal("unexpected argument 'extra'")],
  ['with a malformed unit', ['bad.unit', 'r-lane', ...laneFlags()], refusal("malformed unit 'bad.unit'")],
  ['with a malformed lane', ['sem-unit', 'bad.lane', ...laneFlags()], refusal("malformed lane 'bad.lane'")],
  ['with a malformed ref', ['sem-unit', 'r-lane', ...laneFlags(['--ref=bare word'])], `lane create: error: malformed ref 'bare word': ${SHAPES}\n`],
  ['with a retired ref', ['sem-unit', 'r-lane', ...laneFlags(['--ref=lanes/x-lane/report'])], "lane create: error: malformed ref 'lanes/x-lane/report': a reference is a full address <owner>#<path>; write unit#sem-unit/lane/x-lane/report (ERR_INVALID_ARGUMENT)\n"],
  ['with an empty ref', ['sem-unit', 'r-lane', ...laneFlags(['--ref='])], `lane create: error: malformed ref '': ${SHAPES}\n`],
  ['with an empty ref in the spaced form', ['sem-unit', 'r-lane', ...laneFlags(['--ref', ''])], `lane create: error: malformed ref '': ${SHAPES}\n`],
  ['with a malformed task', ['sem-unit', 'r-lane', ...laneFlags(['--task=probe-task'])], refusal("malformed task 'probe-task': a task is unit#<unit>/task/<slug>")],
  ['with an empty task', ['sem-unit', 'r-lane', ...laneFlags(['--task='])], refusal("malformed task '': a task is unit#<unit>/task/<slug>")],
  ['with a malformed decision', ['sem-unit', 'r-lane', ...laneFlags(['--decision=unit#x-unit/entry/bad slug'])], refusal("malformed decision 'unit#x-unit/entry/bad slug': a decision is unit#<unit>/entry/<slug>")],
  ['with an empty decision', ['sem-unit', 'r-lane', ...laneFlags(['--decision='])], refusal("malformed decision '': a decision is unit#<unit>/entry/<slug>")],
  ['with a malformed rhythm', ['sem-unit', 'r-lane', ...laneFlags(['--rhythm=probe one OPEN'])], 'ERROR: RHYTHM step malformed: one\n'],
  ['with a rhythm gate its step does not read, as ctx unit record refuses it', ['sem-unit', 'r-lane', ...laneFlags(['--rhythm=probe 1 WRONG'])], 'ERROR: RHYTHM step 1 of probe reads OPEN, not WRONG\n'],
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

  it('[the-record-r15, the-record-r18]: a full flag set stores the composed recipe, both flag forms alike, the planted rhythm on its RHYTHM line', async () => {
    const sb = fresh(sb0);
    await must(run(sb, ['lane', 'create', 'sem-unit', 'full-lane', ...FULL]));
    expect(await recipeOf(sb, 'full-lane')).toBe(FULL_RECIPE);
  });

  it('[the-record-r15]: a minimal flag set prints the blocks in order, every optional line and block absent', async () => {
    const sb = fresh(sb0);
    await must(createLane(sb, 'sem-unit', 'min-lane'));
    const recipe = await recipeOf(sb, 'min-lane');
    expect(recipe.split('\n').filter((l) => /^\S/.test(l))).toEqual(['@recipe min-lane', 'GOAL ::', 'SCOPE ::', 'BOUNDARY (hard rules) ::', 'BOOT (read only, before any work) ::', 'JOURNAL ::', 'REPORT (ctx lane report sem-unit min-lane, the body on stdin; self-sufficient: the dispatcher reads only the report) ::']);
    expect(recipe.split('\n').slice(0, 5)).toEqual(['@recipe min-lane', '  UNIT: sem-unit', '  LANE: min-lane', `  BRANCH: ${LANE_BRIEF.branch}`, '']);
    expect(recipe).toContain(`\nSCOPE ::\n  1. ${LANE_BRIEF.scope}\n\nBOUNDARY`);
    expect(recipe).toContain(`  4. write scope: ${LANE_BRIEF.writes}\n`);
    expect(recipe.split('\n').filter((l) => l.includes('every REF it names'))).toEqual([expect.stringContaining('every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address)')]);
    expect(recipe).toContain(`  VERDICT :: done, partial, or drifted, with one line why\n  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#sem-unit/lane/min-lane/report/<NAME> resolves it (ctx unit get sem-unit/lane/min-lane/report/<NAME>)\n  ${LANE_BRIEF.report}\n  The report and the journal land`);
  });

  it('[the-record-r15, the-record-r-lane1]: a report written to the REPORT block, its VERDICT :: head and the --report sections dedented to column 0 with their text inline or indented below, resolves every section by its name', async () => {
    const sb = fresh(sb0);
    await must(createLane(sb, 'sem-unit', 'tpl-lane', ['--report=CALLERS :: each caller with its file and symbol']));
    const recipe = await recipeOf(sb, 'tpl-lane');
    const heads = recipe.split('\n').filter((l) => /^ {2}[A-Z]+ :: /.test(l)).map((l) => l.slice(2, l.indexOf(' :: ')));
    expect(heads).toEqual(['VERDICT', 'CALLERS']);
    await must(report(sb, 'sem-unit', 'tpl-lane', ['@report tpl-lane', 'VERDICT :: done, every caller mapped', 'CALLERS :: c1 in a.ts#f', '  c2 in b.ts#g', ''].join('\n')));
    expect(await unit(sb, 'get', 'sem-unit/lane/tpl-lane/report/VERDICT').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'VERDICT :: done, every caller mapped\n', '']);
    expect(await unit(sb, 'get', 'sem-unit/lane/tpl-lane/report/CALLERS').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'CALLERS :: c1 in a.ts#f\n  c2 in b.ts#g\n', '']);
  });

  it('[the-record-r15]: the recipe carries the boundary sentence, null checked, and the background process rule in its runner item, and for flags naming none no storage location, a planted --fact read by the same assertion', async () => {
    const sb = fresh(sb0);
    const created = await must(createLane(sb, 'sem-unit', 'clean-lane', ['--ref=unit#x-unit/lane/x-lane/recipe', '--fact=a plain fact']));
    const recipe = await recipeOf(sb, 'clean-lane');
    expect(bounded(recipe)).toBe(true);
    expect(bounded(recipe.split('\n').filter((l) => !l.includes(S_TMP)).join('\n'))).toBe(false);
    expect(recipe.split('\n').filter((l) => l.includes(S_BACKGROUND))).toEqual([`  2. every shell command runs through the runner: ctx run <cmd>, or piped through it; ${S_BACKGROUND}`]);
    expect(recipe).not.toMatch(LEAK);
    expect(created.stdout).not.toMatch(LEAK);
    await must(createLane(sb, 'sem-unit', 'leak-lane', [`--fact=the record sits in ${RECORD_ROOT}/x`]));
    expect(await recipeOf(sb, 'leak-lane')).toMatch(LEAK);
  });

  argvCase.it('[the-record-r15]: a value holding %s, a backslash, and a double quote reads back verbatim', async () => {
    const sb = fresh(sb0);
    const odd = 'a %s format, a \\ backslash, a "double quote", and a \\n kept literal';
    await must(createLane(sb, 'sem-unit', 'odd-lane', [`--goal=${odd}`, `--fact=${odd}`, `--report=SECTION :: ${odd}`]));
    const recipe = await recipeOf(sb, 'odd-lane');
    expect(recipe).toContain(`\nGOAL ::\n  ${odd}\n`);
    expect(recipe).toContain(`\nFACTS ::\n  ${odd}\n`);
    expect(recipe).toContain(`report/<NAME>)\n  SECTION :: ${odd}\n`);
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

  it('[the-record-r15] the long lane forms take = only, as the shell took them: a spaced --what or --body refuses as an unknown option, nothing written', async () => {
    const sb = fresh(sb0);
    const rec = await run(sb, ['lane', 'record', 'sem-unit', 'sub-lane', '--what', 'a spaced what']);
    expect([rec.code, rec.stdout, rec.stderr]).toEqual([1, '', "lane record: error: unknown option '--what' (ERR_INVALID_ARGUMENT)\n"]);
    const rep = await run(sb, ['lane', 'report', 'sem-unit', 'sub-lane', '--body', 'VERDICT :: x']);
    expect([rep.code, rep.stdout, rep.stderr]).toEqual([1, '', "lane report: error: unknown option '--body' (ERR_INVALID_ARGUMENT)\n"]);
    expect((await lane(sb, 'show', 'sem-unit', 'sub-lane', 'journal')).stdout).toBe('\n');
  });

  it('[the-record-r12] lane record names the flag in its newline refusal as the shell did, --what, --thread, and --slug', async () => {
    const sb = fresh(sb0);
    for (const [flags, line] of [
      [['--what=one\ntwo'], 'ERROR: embedded newline in --what (one line)\n'],
      [['--what=ok', '--thread=a\nb'], 'ERROR: embedded newline in --thread (one line)\n'],
      [['--what=ok', '--slug=a\nb'], 'ERROR: embedded newline in --slug (one line)\n'],
    ] as const) {
      const r = await run(sb, ['lane', 'record', 'sem-unit', 'sub-lane', ...flags]);
      expect([r.code, r.stdout, r.stderr], flags[0]).toEqual([1, '', line]);
    }
  });

  it('[native-builtins criterion 3] a --report section name its address could not carry refuses rc 1 naming the fix, nothing written; the same value under an addressable name passes', async () => {
    const sb = fresh(sb0);
    for (const name of ['CALLERS AND MORE', '-LEADING', 'DOTTED.NAME', '']) {
      const r = await createLane(sb, 'sem-unit', 'section-lane', [`--report=${name} :: what it carries`]);
      expect(r.code).toBe(1);
      expect(r.stdout).toBe('');
      expect(r.stderr).toContain(`report section '${name}' is not an addressable name`);
      expect(r.stderr).toContain('a letter or digit, then letters, digits, underscore, dash');
      expect(r.stderr).toContain(':: <what it carries>');
      expect(r.stderr).toMatch(/\(ERR_INVALID_ARGUMENT\)\n$/);
      const shown = await lane(sb, 'show', 'sem-unit', 'section-lane', 'recipe');
      expect(shown.stderr).toContain('ERR_ENTITY_NOT_FOUND');
    }
    const ok = await createLane(sb, 'sem-unit', 'section-lane', ['--report=CALLERS_2 :: what it carries']);
    expect(ok.code).toBe(0);
    expect(await recipeOf(sb, 'section-lane')).toContain('  CALLERS_2 :: what it carries\n');
  });

  it('[the-record-r-lane1] a --report value that is one name alone, with no " ::", refuses rc 1 naming the fix, nothing written; the same name with " ::" at its end passes', async () => {
    const sb = fresh(sb0);
    for (const name of ['FINDINGS', 'findings', 'the-rest']) {
      const r = await createLane(sb, 'sem-unit', 'bare-lane', [`--report=${name}`]);
      expect([r.code, r.stdout, r.stderr], name).toEqual([1, '', refusal(`report section '${name}' is a name alone: a --report value is the section's name, ' :: ', and what it carries; write '${name} :: <what it carries>'`)]);
      expect((await lane(sb, 'show', 'sem-unit', 'bare-lane', 'recipe')).stderr).toContain('ERR_ENTITY_NOT_FOUND');
    }
    const ok = await createLane(sb, 'sem-unit', 'bare-lane', ['--report=FINDINGS ::']);
    expect([ok.code, ok.stderr]).toEqual([0, '']);
    expect(await recipeOf(sb, 'bare-lane')).toContain('  FINDINGS ::\n');
  });

  it('[native-builtins criterion 3] a --report separator not followed by a space or the end refuses as unaddressable, where the section line could not resolve', async () => {
    const sb = fresh(sb0);
    for (const line of ['A ::B', 'A :::', 'A ::B ::C']) {
      const r = await createLane(sb, 'sem-unit', 'glued-lane', [`--report=${line}`]);
      expect(r.code, line).toBe(1);
      expect(r.stdout).toBe('');
      expect(r.stderr).toContain('is not an addressable name');
      expect((await lane(sb, 'show', 'sem-unit', 'glued-lane', 'recipe')).stderr).toContain('ERR_ENTITY_NOT_FOUND');
    }
    const ok = await createLane(sb, 'sem-unit', 'glued-ok', ['--report=A :: B']);
    expect(ok.code).toBe(0);
    await run(sb, ['lane', 'report', 'sem-unit', 'glued-ok'], { input: 'VERDICT :: done\nA :: B\n' });
    expect((await unit(sb, 'get', 'sem-unit/lane/glued-ok/report/A')).stdout).toBe('A :: B\n');
  });

  it('[the-record-r15]: a create prints the lane line and the dispatch prompt alone, rc 0 with an empty stderr, the prompt carrying the background process rule; the stored recipe holds no prompt line', async () => {
    const sb = fresh(sb0);
    const r = await createLane(sb, 'sem-unit', 'p-lane');
    const lines = prompt('sem-unit', 'p-lane');
    expect([r.code, r.stdout, r.stderr]).toEqual([0, ['lane created: p-lane in sem-unit', '', "dispatch prompt (the subagent's launch message; never stored):", ...lines, ''].join('\n'), '']);
    expect(bounded(lines.join('\n'))).toBe(true);
    expect(r.stdout.split('\n').filter((l) => l.includes(S_BACKGROUND))).toEqual([lines[1]]);
    const recipe = await recipeOf(sb, 'p-lane');
    for (const line of [...lines, 'dispatch prompt']) expect(recipe).not.toContain(line);
  });

  it.for(REFUSALS)('[the-record-r9, the-record-r-xbt3g]: lane create %s refuses rc 1 with its one stderr line, nothing written', async ([, argv, line]) => {
    const sb = fresh(sb0);
    const r = await run(sb, ['lane', 'create', ...argv], fed);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
    const shown = await lane(sb, 'show', 'sem-unit', 'r-lane', 'recipe');
    expect(shown.code).toBe(1);
    expect(shown.stderr).toContain('ERR_ENTITY_NOT_FOUND');
  });

  it('[the-record-r15, the-record-r11]: lane create --replace rewrites an unstarted lane\'s recipe whole from its flags in either position, the journal and a report kept byte for byte, printing the replaced line and the dispatch prompt exactly as create does; without --replace the existing lane still refuses ERR_ENTITY_EXISTS', async () => {
    const sb = fresh(sb0);
    await must(createLane(sb, 'sem-unit', 'full-lane'));
    await must(report(sb, 'sem-unit', 'full-lane', FIDELITY));
    const plain = await createLane(sb, 'sem-unit', 'full-lane', ['--goal=a twin brief']);
    expect([plain.code, plain.stdout, plain.stderr]).toEqual([1, '', "lane.create: error: lane 'full-lane' already exists in unit 'sem-unit' (ERR_ENTITY_EXISTS)\n"]);
    const [, journal, kept] = files(sb, 'sem-unit', 'full-lane');
    expect(kept).toBe(FIDELITY);
    const shown = await lane(sb, 'show', 'sem-unit', 'full-lane', 'journal');
    const r = await run(sb, ['lane', 'create', 'sem-unit', 'full-lane', ...FULL, '--replace']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, replaced('sem-unit', 'full-lane'), '']);
    expect(await recipeOf(sb, 'full-lane')).toBe(FULL_RECIPE);
    expect(files(sb, 'sem-unit', 'full-lane')).toEqual([FULL_RECIPE, journal, FIDELITY]);
    expect(await lane(sb, 'show', 'sem-unit', 'full-lane', 'journal')).toEqual(shown);
    await must(run(sb, ['lane', 'create', 'sem-unit', 'full-lane', '--replace', ...laneFlags(['--goal=the second brief'])]));
    expect(await recipeOf(sb, 'full-lane')).toContain('\nGOAL ::\n  the second brief\n');
    expect(files(sb, 'sem-unit', 'full-lane').slice(1)).toEqual([journal, FIDELITY]);
  });

  it.for([
    ...REFUSALS,
    ['with a carriage return in a value', ['sem-unit', 'r-lane', ...laneFlags(['--goal=a carriage\rreturn'])], refusal('--goal holds a carriage return; the dialect is LF')],
    ['with a newline in a value', ['sem-unit', 'r-lane', ...laneFlags(['--scope=first line\nsecond line'])], refusal('--scope holds a newline; each value is one line')],
    ['with a ref no owner holds', ['sem-unit', 'r-lane', ...laneFlags([`--ref=unit#x-unit/entry/${D}-nope`])], `lane create: error: ref 'unit#x-unit/entry/${D}-nope': target not found (ERR_ENTITY_NOT_FOUND)\n`],
    ['with a task no backlog holds', ['sem-unit', 'r-lane', ...laneFlags(['--task=unit#x-unit/task/no-task'])], "lane create: error: ref 'unit#x-unit/task/no-task': target not found (ERR_ENTITY_NOT_FOUND)\n"],
    ['with a decision no journal holds', ['sem-unit', 'r-lane', ...laneFlags([`--decision=unit#x-unit/entry/${D}-no-d`])], `lane create: error: ref 'unit#x-unit/entry/${D}-no-d': target not found (ERR_ENTITY_NOT_FOUND)\n`],
    ['given --replace twice', ['sem-unit', 'r-lane', ...laneFlags(), '--replace'], refusal('--replace given twice')],
    ['with --replace given a value', ['sem-unit', 'r-lane', ...laneFlags(), '--replace=x'], refusal("unknown option '--replace=x'")],
  ] as const)('[the-record-r-xbt3g]: lane create --replace over an existing lane %s reruns the create check and refuses with its one stderr line, the recipe, journal, and report byte equal', async ([, argv, line]) => {
    const sb = fresh(sb0);
    const before = files(sb, 'sem-unit', 'sub-lane');
    const [u, , ...flags] = argv;
    const target = argv[1] === 'r-lane' ? 'sub-lane' : argv[1];
    const r = await run(sb, ['lane', 'create', u, target, '--replace', ...flags], fed);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
    expect(files(sb, 'sem-unit', 'sub-lane')).toEqual(before);
  });

  argvCase.it('[the-record-r-xbt3g]: lane create --replace refuses a value that is not UTF-8 naming its flag, the recipe byte equal', async () => {
    const sb = fresh(sb0);
    const before = files(sb, 'sem-unit', 'sub-lane');
    const r = await execBytes(sb, [CTX, 'lane', 'create', 'sem-unit', 'sub-lane', '--replace', Buffer.concat([Buffer.from('--goal='), latin1('bad \xff byte')]), ...laneFlags(['--goal=']).slice(0, -1)]);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', refusal('goal is not valid UTF-8')]);
    expect(files(sb, 'sem-unit', 'sub-lane')).toEqual(before);
  });

  it.for([
    ['after a lane record entry', 'x-unit', 'x-lane', ''],
    ['over a planted journal preamble', 'sem-unit', 'pre-lane', 'a legacy prose preamble, no entry\n'],
    ['over a journal holding an anchor alone', 'sem-unit', 'anc-lane', '@anchor A1\n'],
  ] as const)('[the-record-r15]: lane create --replace %s refuses rc 1 ERR_INVALID_TRANSITION, a started lane taking a new lane, every artifact byte equal', async ([, u, l, journal]) => {
    const sb = fresh(sb0);
    if (journal) {
      await must(createLane(sb, u, l));
      plantArtifact(sb, u, `lane/${l}/journal`, journal);
    }
    const before = files(sb, u, l);
    const r = await createLane(sb, u, l, ['--goal=a changed brief', '--replace']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', started(l)]);
    expect(files(sb, u, l)).toEqual(before);
  });

  it('[the-record-r15]: lane create --replace on a lane that does not exist refuses rc 1 ERR_ENTITY_NOT_FOUND and creates nothing', async () => {
    const sb = fresh(sb0);
    const r = await createLane(sb, 'sem-unit', 'no-lane', ['--replace']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "lane.create: error: lane 'no-lane' not found in unit 'sem-unit' (ERR_ENTITY_NOT_FOUND)\n"]);
    expect(files(sb, 'sem-unit', 'no-lane')).toEqual(['absent recipe', 'absent journal', 'absent report']);
  });

  it('[the-record-r11, the-record-r15]: lane create --replace in a CLOSED unit refuses rc 1 ERR_UNIT_CLOSED, the recipe byte equal', async () => {
    const sb = fresh(sb0);
    await seedUnit(sb, 'cl-unit', 'the closed lane unit');
    await must(createLane(sb, 'cl-unit', 'cl-lane'));
    await must(unit(sb, 'close', 'cl-unit'));
    const before = files(sb, 'cl-unit', 'cl-lane');
    const r = await createLane(sb, 'cl-unit', 'cl-lane', ['--goal=a changed brief', '--replace']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "lane.create: error: unit 'cl-unit' is CLOSED; a closed unit takes no writes (ERR_UNIT_CLOSED)\n"]);
    expect(files(sb, 'cl-unit', 'cl-lane')).toEqual(before);
  });

  it('[the-record-r-xbt3g, the-record-r-ep8la]: lane create refuses a rhythm whose @rhythm line names another with the exact line ctx unit record prints, nothing written', async () => {
    const sb = fresh(sb0);
    writeFileSync(join(sb, '.contexture/rhythms/b.md'), rhythm('beta', 'the misnamed rhythm', [['X', 'the x gate']]));
    const line = "ERROR: RHYTHM b declares @rhythm beta; a rhythm's file name and its @rhythm line must agree\n";
    const r = await run(sb, ['lane', 'create', 'sem-unit', 'b-lane', ...laneFlags(['--rhythm=b 1 X'])]);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
    expect((await lane(sb, 'show', 'sem-unit', 'b-lane', 'recipe')).code).toBe(1);
    const recorded = await unit(sb, 'record', 'sem-unit', '--what=the same stamp', '--rhythm=b 1 X');
    expect([recorded.code, recorded.stderr]).toEqual([1, line]);
  });

  it.for([
    ['a carriage return', '--goal=a carriage\rreturn', refusal('--goal holds a carriage return; the dialect is LF')],
    ['a newline', '--scope=first line\nsecond line', refusal('--scope holds a newline; each value is one line')],
  ] as const)('UP-c [the-record-r12, the-record-r-xbt3g]: a lane create flag value holding %s refuses rc 1 naming the flag, nothing written', async ([, flag, line]) => {
    const sb = fresh(sb0);
    const r = await run(sb, ['lane', 'create', 'sem-unit', 'up-cr', ...laneFlags([flag])]);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
    expect((await lane(sb, 'show', 'sem-unit', 'up-cr', 'recipe')).code).toBe(1);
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

  it('[the-engine-r4, the-engine-r7]: ctx lane help create and a sole ctx lane create --help or -h print the same table rc 0; a help flag after the unit or the lane reaches the verb and refuses, nothing written', async () => {
    const sb = fresh(sb0);
    const table = await lane(sb, 'help', 'create');
    expect(table.code).toBe(0);
    for (const args of [['--help'], ['-h']]) {
      const r = await lane(sb, 'create', ...args);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, table.stdout, '']);
    }
    for (const args of [['help'], ['sem-unit', '--help'], ['sem-unit', '-h'], ['sem-unit', 'h-lane', '--help'], ['sem-unit', 'h-lane', '-h'], ['sem-unit', 'h-lane', 'help']]) {
      const r = await lane(sb, 'create', ...args);
      expect([r.code, r.stdout], args.join(' ')).toEqual([1, '']);
      expect(r.stderr).not.toBe('');
    }
    expect(table.stdout).toMatch(/^ctx lane create: create a subagent lane from its brief parameters$/m);
    expect(table.stdout).toMatch(/^ {2}ctx lane create <unit> <lane-slug> --goal="\.\.\." --branch="\.\.\." --writes="\.\.\." --scope="\.\.\."\.\.\. --report="\.\.\."\.\.\. \[--ref=/m);
    for (const flag of ['goal', 'branch', 'writes', 'scope', 'report']) expect(table.stdout).toMatch(new RegExp(`^ {2}--${flag}="\\.\\.\\." +required`, 'm'));
    for (const flag of ['ref', 'task', 'decision', 'rhythm', 'fact', 'substrate']) expect(table.stdout).toMatch(new RegExp(`^ {2}--${flag}=`, 'm'));
    expect(table.stdout).toMatch(/^ {2}ctx lane create <unit> <lane-slug> .* \[--substrate="\.\.\."\] \[--replace\]$/m);
    expect(table.stdout).toMatch(/^ {2}--replace +rewrite an unstarted lane's recipe whole from the flags.*\(ERR_INVALID_TRANSITION\).*\(ERR_ENTITY_NOT_FOUND\).*given twice refuses/m);
    expect(table.stdout).toContain('an existing lane refuses rc 1 (ERR_ENTITY_EXISTS) with its recipe unchanged unless --replace is given for an unstarted lane');
    expect(table.stdout).toContain('stdin is never read');
    expect(table.stdout).toContain(' --report="CALLERS :: each caller with its file and symbol"');
    for (const line of prompt('<unit>', '<lane>')) expect(table.stdout).toContain(line);
    expect(table.stdout).toContain(S_BACKGROUND);
    expect(table.stdout).not.toMatch(LEAK);
    expect(table.stdout).not.toMatch(/rhythms\/|< \S/);
    expect((await lane(sb, 'show', 'sem-unit', 'h-lane', 'recipe')).code).toBe(1);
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

  it('X-d [the-record-r11, the-record-r16]: a repeated lane entry slug refuses ERR_ENTITY_EXISTS; the journal reads back as stored with headers and THREAD lines', async () => {
    const sb = fresh(sb0);
    const again = await lane(sb, 'record', 'x-unit', 'x-lane', '--what=Repeated lane slug', `--slug=${D}-x-l1`);
    expect(again.code).toBe(1);
    expect(again.stderr).toContain('ERR_ENTITY_EXISTS');
    await must(lane(sb, 'record', 'x-unit', 'x-lane', '--what=Second lane event', `--slug=${D}-x-l2`, '--thread=the dispatcher'));
    const journal = (await lane(sb, 'show', 'x-unit', 'x-lane', 'journal')).stdout;
    expect(journal).toMatch(new RegExp(`^@entry ${D}-x-l2$`, 'm'));
    expect(journal).toMatch(/^ {2}THREAD: the dispatcher$/m);
    expect(journal.split('\n').filter((l) => l === `@entry ${D}-x-l1`)).toHaveLength(1);
  });

  it.for(['', 'true', 'false'])('X-d E5-T [the-record-r7]: lane record --thread="%s" refuses naming the THREAD shape and nothing lands', async (thread) => {
    const sb = fresh(sb0);
    const r = await lane(sb, 'record', 'x-unit', 'x-lane', '--what=E5-T bad thread', `--thread=${thread}`);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`THREAD malformed: [${thread}]`);
    expect((await lane(sb, 'show', 'x-unit', 'x-lane', 'journal')).stdout).not.toContain('E5-T bad thread');
  });

  it('X-d F6 [the-record-r16, the-record-r17]: a --body report reads back through the empty stdin read; the stdin write echo carries no JSON tail', async () => {
    const sb = fresh(sb0);
    const body = 'VERDICT :: report by the body flag\nFINDINGS :: the body read\n';
    await must(lane(sb, 'report', 'x-unit', 'x-lane', `--body=${body.slice(0, -1)}`));
    const read = await report(sb, 'x-unit', 'x-lane', '');
    expect(read.stdout + read.stderr).toBe(body);
    const echo = await report(sb, 'x-unit', 'x-lane', '# x report\n\nVERDICT :: the stdin report\nFINDINGS :: the stdin findings\n\n@claim x1\n  VERDICT: "from stdin"\n');
    expect(echo.stdout + echo.stderr).not.toContain('"}');
  });

  it('X-p [the-engine-r9]: a 2 MB lane report lands through the verb and reads back byte for byte', async () => {
    const sb = fresh(sb0);
    const big = `VERDICT :: done, the big report\nFINDINGS :: the big report findings\n${Array.from({ length: 26000 }, (_, i) => `line ${String(i + 1).padStart(6, '0')} of the big report, eighty bytes wide, padded to width ....\n`).join('')}`;
    expect((await report(sb, 'x-unit', 'x-lane', big)).code).toBe(0);
    expect((await report(sb, 'x-unit', 'x-lane', '')).bytes.equals(Buffer.from(big))).toBe(true);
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

  it('[the-record-r16] an empty --body refuses rc 1 with the empty report line, nothing written, the stored report untouched', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'body-unit', 'the lane report body cases'));
      await must(createLane(s, 'body-unit', 'body-lane'));
    }, 'posix', 'lane-report-a');
    const stored = 'VERDICT :: done, the first body\nFINDINGS :: the stored findings\n';
    await must(report(sb, 'body-unit', 'body-lane', stored));
    const before = readFileSync(artifactPath(sb, 'body-unit', 'lane/body-lane/report'), 'utf8');
    const wrote = await run(sb, ['lane', 'report', 'body-unit', 'body-lane', '--body=']);
    expect([wrote.code, wrote.stdout, wrote.stderr]).toEqual([1, '', 'lane report: error: the report of lane body-lane is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n']);
    expect(readFileSync(artifactPath(sb, 'body-unit', 'lane/body-lane/report'), 'utf8')).toBe(before);
    expect((await lane(sb, 'show', 'body-unit', 'body-lane', 'report')).stdout).toBe(stored);
    // a stdin of no bytes at all keeps today's read fallback, listed as kept for the human
    expect((await report(sb, 'body-unit', 'body-lane', '')).stdout).toBe(stored);
    const echoBody = 'VERDICT :: echo\nFINDINGS :: f\n';
    const echo = await run(sb, ['lane', 'report', 'body-unit', 'body-lane', '--json'], { input: echoBody });
    expect(echo.stdout).toBe(`{"unit":"body-unit","lane":"body-lane","bytes":${Buffer.byteLength(echoBody)}}\n`);
  });

  it('[the-record-r16] a stdin body of only newlines refuses rc 1 with the empty report line, nothing written', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'body-unit', 'the lane report body cases'));
      await must(createLane(s, 'body-unit', 'body-lane'));
    }, 'posix', 'lane-report-b');
    const stored = 'VERDICT :: done, the first body\nFINDINGS :: the stored findings\n';
    await must(report(sb, 'body-unit', 'body-lane', stored));
    const wrote = await report(sb, 'body-unit', 'body-lane', '\n\n');
    expect([wrote.code, wrote.stdout, wrote.stderr]).toEqual([1, '', 'lane report: error: the report of lane body-lane is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n']);
    expect((await lane(sb, 'show', 'body-unit', 'body-lane', 'report')).stdout).toBe(stored);
  });

  it('[the-record-r16] a body that misses one section and empties another refuses with both lists in the recipe order, and each one-list form, nothing written', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'rule-unit', 'the lane report rule cases'));
      await must(createLane(s, 'rule-unit', 'rule-lane', ['--report=FINDINGS :: each answer with its grounding', '--report=OPEN :: anything the lane could not settle']));
    }, 'posix', 'lane-report-rule');
    const stored = 'VERDICT :: done\nFINDINGS :: the stored findings\nOPEN :: nothing\n';
    await must(report(sb, 'rule-unit', 'rule-lane', stored));
    const before = readFileSync(artifactPath(sb, 'rule-unit', 'lane/rule-lane/report'), 'utf8');
    const both = await report(sb, 'rule-unit', 'rule-lane', 'VERDICT :: done\nFINDINGS ::\n');
    expect([both.code, both.stdout, both.stderr]).toEqual([1, '', 'lane report: error: the report of lane rule-lane lacks the sections OPEN and leaves FINDINGS empty, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n']);
    const missing = await report(sb, 'rule-unit', 'rule-lane', 'VERDICT :: done\n');
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([1, '', 'lane report: error: the report of lane rule-lane lacks the sections FINDINGS, OPEN, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n']);
    const empty = await report(sb, 'rule-unit', 'rule-lane', 'VERDICT :: done\nFINDINGS :: f\nOPEN ::\n');
    expect([empty.code, empty.stdout, empty.stderr]).toEqual([1, '', 'lane report: error: the report of lane rule-lane leaves the sections OPEN empty, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n']);
    expect(readFileSync(artifactPath(sb, 'rule-unit', 'lane/rule-lane/report'), 'utf8')).toBe(before);
    expect((await lane(sb, 'show', 'rule-unit', 'rule-lane', 'report')).stdout).toBe(stored);
  });

  it('[the-record-r16] a family section is met by one numbered scene with content, and an unmet family refuses naming it as missing, never empty', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'fam-unit', 'the lane report family cases'));
      await must(createLane(s, 'fam-unit', 'fam-lane', ['--report=SCENARIO_N :: one scene with its outcome']));
    }, 'posix', 'lane-report-family');
    const line = 'lane report: error: the report of lane fam-lane lacks the sections SCENARIO_N, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n';
    for (const body of ['VERDICT :: done\nFINDINGS :: f\n', 'VERDICT :: done\nFINDINGS :: f\nSCENARIO_1 ::\n']) {
      const refused = await report(sb, 'fam-unit', 'fam-lane', body);
      expect([refused.code, refused.stdout, refused.stderr], body).toEqual([1, '', line]);
    }
    const met = 'VERDICT :: done\nFINDINGS :: f\nSCENARIO_1 :: the first scene passed\n';
    expect((await report(sb, 'fam-unit', 'fam-lane', met)).code).toBe(0);
    expect((await lane(sb, 'show', 'fam-unit', 'fam-lane', 'report')).stdout).toBe(met);
  });

  it('[the-record-r16, the-record-r-lane1] every section name lane create admits is held: a dashed and a lowercase name each refused when missing or empty, a capital name as before, and a compliant body with them written and read by name', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'names-unit', 'the lane report name cases'));
      await must(createLane(s, 'names-unit', 'names-lane', ['--report=the-change :: what changed', '--report=lower :: the rest', '--report=CAPS :: the capital one']));
    }, 'posix', 'lane-report-names');
    const stored = 'VERDICT :: done\nthe-change :: the stored change\nlower :: the stored rest\nCAPS :: c\n';
    await must(report(sb, 'names-unit', 'names-lane', stored));
    const tail = 'as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n';
    for (const [body, line] of [
      ['VERDICT :: done\nlower ::\nCAPS :: c\n', `lane report: error: the report of lane names-lane lacks the sections the-change and leaves lower empty, ${tail}`],
      ['VERDICT :: done\nthe-change ::\nCAPS :: c\n', `lane report: error: the report of lane names-lane lacks the sections lower and leaves the-change empty, ${tail}`],
      ['VERDICT :: done\nthe-change :: x\nlower :: y\n', `lane report: error: the report of lane names-lane lacks the sections CAPS, ${tail}`],
    ] as const) {
      const refused = await report(sb, 'names-unit', 'names-lane', body);
      expect([refused.code, refused.stdout, refused.stderr], body).toEqual([1, '', line]);
    }
    expect((await lane(sb, 'show', 'names-unit', 'names-lane', 'report')).stdout).toBe(stored);
    const met = 'VERDICT :: done\nthe-change ::\n  the core\nlower :: the rest\nCAPS :: c\n';
    const wrote = await report(sb, 'names-unit', 'names-lane', met);
    expect([wrote.code, wrote.stdout, wrote.stderr]).toEqual([0, written('names-unit', 'names-lane', met), '']);
    expect((await lane(sb, 'show', 'names-unit', 'names-lane', 'report')).stdout).toBe(met);
    expect(await unit(sb, 'get', 'names-unit/lane/names-lane/report/the-change').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'the-change ::\n  the core\n', '']);
    expect(await unit(sb, 'get', 'names-unit/lane/names-lane/report/lower').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'lower :: the rest\n', '']);
  });

  it('[the-record-r16, the-record-r-lane1] a head is read as the section\'s address reads it: glued or tabbed colons open no section, and a name given twice is judged by its last head, nothing written; a passing report resolves each section by name', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'heads-unit', 'the lane report head cases'));
      await must(createLane(s, 'heads-unit', 'heads-lane', ['--report=lower :: the rest']));
    }, 'posix', 'lane-report-heads');
    const stored = 'VERDICT :: done\nlower :: the stored rest\n';
    await must(report(sb, 'heads-unit', 'heads-lane', stored));
    const tail = 'as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n';
    for (const [body, line] of [
      ['VERDICT ::done\nlower ::the rest\n', `lane report: error: the report of lane heads-lane lacks the sections VERDICT, lower, ${tail}`],
      ['VERDICT :: done\nlower ::\tthe rest\n', `lane report: error: the report of lane heads-lane lacks the sections lower, ${tail}`],
      ['VERDICT :: done\nlower :: the rest\nlower ::\n', `lane report: error: the report of lane heads-lane leaves the sections lower empty, ${tail}`],
    ] as const) {
      const refused = await report(sb, 'heads-unit', 'heads-lane', body);
      expect([refused.code, refused.stdout, refused.stderr], body).toEqual([1, '', line]);
    }
    expect((await lane(sb, 'show', 'heads-unit', 'heads-lane', 'report')).stdout).toBe(stored);
    const met = 'VERDICT :: done\nlower ::\nlower :: \t\n  the rest\n';
    const wrote = await report(sb, 'heads-unit', 'heads-lane', met);
    expect([wrote.code, wrote.stdout, wrote.stderr]).toEqual([0, written('heads-unit', 'heads-lane', met), '']);
    expect(await unit(sb, 'get', 'heads-unit/lane/heads-lane/report/lower').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'lower :: \t\n  the rest\n', '']);
    expect(await unit(sb, 'get', 'heads-unit/lane/heads-lane/report/VERDICT').then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'VERDICT :: done\n', '']);
  });

  it('[the-record-r16] lane help report states the family form and the head rule a report is held to', async () => {
    const sb = fresh(sb0);
    const help = await lane(sb, 'help', 'report');
    expect([help.code, help.stderr]).toEqual([0, '']);
    expect(help.stdout).toContain('a name ending in _N naming a family met by one or more sections named by the stem and digits (SCENARIO_1 for SCENARIO_N; a name ending in _n or -N is a plain name)');
    expect(help.stdout).toContain('with the two colons ending the line or followed by a blank, as the section\'s address reads it');
    expect(help.stdout).toContain('a name given twice is judged by its last head, the one its address reads');
  });

  it('[the-record-r16] a recipe naming no section gets the empty check alone: prose lands, an empty body refuses', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'plain-unit', 'the lane report plain cases'));
      await must(createLane(s, 'plain-unit', 'plain-lane'));
      plantArtifact(s, 'plain-unit', 'lane/plain-lane/recipe', '# a recipe with no report block\nMISSION\n  GOAL: "no sections here"\n');
    }, 'posix', 'lane-report-plain');
    const prose = 'plain prose, with no section head at all\n';
    const wrote = await report(sb, 'plain-unit', 'plain-lane', prose);
    expect([wrote.code, wrote.stdout, wrote.stderr]).toEqual([0, written('plain-unit', 'plain-lane', prose), '']);
    expect((await lane(sb, 'show', 'plain-unit', 'plain-lane', 'report')).stdout).toBe(prose);
    const refused = await report(sb, 'plain-unit', 'plain-lane', '\n\n');
    expect([refused.code, refused.stdout, refused.stderr]).toEqual([1, '', 'lane report: error: the report of lane plain-lane is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n']);
    expect((await lane(sb, 'show', 'plain-unit', 'plain-lane', 'report')).stdout).toBe(prose);
  });

  it('[the-record-r16] a compliant report lands byte for byte and reads back; a stopped lane\'s report with a section saying what was not reached and why is content', async () => {
    const sb = await seed(async (s) => {
      await must(unit(s, 'bootstrap', 'body-unit', 'the lane report body cases'));
      await must(createLane(s, 'body-unit', 'body-lane'));
    }, 'posix', 'lane-report-compliant');
    const stopped = '@report stopped\nVERDICT :: partial, stopped after the first scope item\nFINDINGS :: the first item answered with its grounding\nNOT_REACHED :: the second scope item: the host was loaded, so the run stopped\n';
    const wrote = await report(sb, 'body-unit', 'body-lane', stopped);
    expect([wrote.code, wrote.stdout, wrote.stderr]).toEqual([0, written('body-unit', 'body-lane', stopped), '']);
    expect(readFileSync(artifactPath(sb, 'body-unit', 'lane/body-lane/report'), 'utf8')).toBe(stopped);
    expect((await lane(sb, 'show', 'body-unit', 'body-lane', 'report')).stdout).toBe(stopped);
    expect((await report(sb, 'body-unit', 'body-lane', '')).stdout).toBe(stopped);
  });
});
