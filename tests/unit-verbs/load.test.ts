import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { must, plantArtifact, seedUnit, unit } from '../support/unit';

async function loadPages(sb: string, ...form: string[]): Promise<string[]> {
  const pages: string[] = [];
  for (let page = 1; ; page++) {
    const r = await must(unit(sb, 'load', ...form, String(page)));
    pages.push(r.stdout);
    const total = Number(/^\[load [^|]* \| [^|]* \| page \d+\/(\d+) \| /m.exec(r.stdout)?.[1]);
    if (!total) throw new Error(`no page marker on page ${page}`);
    if (page >= total) return pages;
  }
}

async function loadAll(sb: string, ...form: string[]): Promise<string> {
  return (await loadPages(sb, ...form)).join('');
}

// a page's body: the lines between its header and its keep-reading or load-complete trailer
function pageBody(out: string): string {
  const lines = out.split('\n');
  const head = lines.findIndex((l) => l.startsWith('[load '));
  if (head < 0) throw new Error('no page header');
  const tail = lines.findIndex((l, i) => i > head && (l.startsWith('keep reading: ctx unit load ') || /^(?:ref )?load complete: pages \d+\/\d+$/.test(l)));
  if (tail < 0) throw new Error('no page trailer');
  return lines
    .slice(head + 1, tail)
    .map((l) => `${l}\n`)
    .join('');
}

interface MappedSection {
  name: string;
  first: number;
  last: number;
  from: number;
  to: number;
}

// the map's section rows: name, line range, and the page or pages the section lies on
function mapSections(out: string): MappedSection[] {
  const rows: MappedSection[] = [];
  for (const line of out.split('\n')) {
    const m = /^  (.+): lines (\d+)-(\d+) \| (?:page (\d+)|pages (\d+)-(\d+))$/.exec(line);
    if (!m) continue;
    rows.push({
      name: m[1] ?? '',
      first: Number(m[2]),
      last: Number(m[3]),
      from: Number(m[4] ?? m[5]),
      to: Number(m[4] ?? m[6]),
    });
  }
  return rows;
}

// the paged output of the fixed golden record, recorded from the binary
const PAGED_GOLDEN = [
  "LOAD COMPLETE: pages 1/1; stamp the new period: ctx unit stamp golden-unit\nunit-load golden-unit: 21 lines, 1 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 1\n  knowledge: lines 14-16 | page 1\n  journal: lines 17-21 | page 1\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | state | page 1/1 | from state]\nstatus: ACTIVE\ncurrent_anchor: A1\nobjective: \"golden objective\"\nrepos: []\n@task first-task\n  STATUS: TODO\n  OBJECTIVE: \"first objective\"\n  DESCRIPTION ::\n    first body\n  ACCEPTANCE CRITERIA ::\n    first criterion\n  IMPLEMENTATION DETAILS ::\n    first detail\n@finding FIRST_FINDING\n  SUMMARY ::\n    a first finding\nboard golden-unit: 0 live entries, 1 open task\n\nOPEN TASKS\n  first-task\nthe entries say what happened; these say what remains\nload complete: pages 1/1\n",
];

const GOLDEN: Readonly<Record<string, string>> = {
  state: 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "golden objective"\nrepos: []\n',
  backlog: '@task first-task\n  STATUS: TODO\n  OBJECTIVE: "first objective"\n  DESCRIPTION ::\n    first body\n  ACCEPTANCE CRITERIA ::\n    first criterion\n  IMPLEMENTATION DETAILS ::\n    first detail\n',
  knowledge: '@finding FIRST_FINDING\n  SUMMARY ::\n    a first finding\n',
  journal: '@anchor A1 ("continues A0", attention: fixture attention)\n',
};

// one line DONE tasks beside a legacy multi-line objective, a head-text task, and an open task
const FINISHED_BACKLOG = [
  '@task shipped-one',
  '  STATUS: DONE',
  '  OBJECTIVE: "the shipped task objective"',
  '  DESCRIPTION ::',
  '    a body the load drops',
  '  ACCEPTANCE CRITERIA ::',
  '    a criterion the load drops',
  '',
  '@task shipped-two',
  '  STATUS: DONE',
  '  OBJECTIVE: "the second shipped objective"',
  '',
  '@task legacy-multiline',
  '  STATUS: DONE',
  '  OBJECTIVE ::',
  '    a legacy objective first line',
  '    a legacy objective second line',
  '  DESCRIPTION ::',
  '    the legacy body',
  '',
  '@task legacy-head a head note',
  '  STATUS: DONE',
  '  OBJECTIVE: "the head text objective"',
  '',
  '@task statusless-task',
  '  OBJECTIVE: "the statusless objective"',
  '  DESCRIPTION ::',
  '    the statusless body',
  '',
  '@task open-task',
  '  STATUS: IN_PROGRESS',
  '  OBJECTIVE: "the open task objective"',
  '  DESCRIPTION ::',
  '    the open body',
  '  ACCEPTANCE CRITERIA ::',
  '    the open criterion',
  '',
].join('\n');

const SHIPPED_ONE = '@task shipped-one\n  STATUS: DONE\n  OBJECTIVE: "the shipped task objective"\n  DESCRIPTION ::\n    a body the load drops\n  ACCEPTANCE CRITERIA ::\n    a criterion the load drops\n';

describe.concurrent('ctx unit load: paging, the refs form, and the warnings', () => {
  let finished: string;
  beforeAll(async () => {
    finished = await seed(async (sb) => {
      await seedUnit(sb, 'done-unit', 'finished task line unit');
      plantArtifact(sb, 'done-unit', 'backlog', FINISHED_BACKLOG);
    }, 'posix', 'load-finished');
  });

  it('W6b: the recorded page agrees with the fixture text independently, not only with itself', () => {
    const out = PAGED_GOLDEN[0]!;
    const sections = mapSections(out);
    expect(sections.map((s) => s.name)).toEqual(['state', 'backlog', 'knowledge', 'journal']);
    // the first three sections are the artifact texts' own line counts, so a truncated or
    // shifted oracle reads red against the fixture rather than replaying its own mistake
    let first = 1;
    for (const name of ['state', 'backlog', 'knowledge'] as const) {
      const lines = GOLDEN[name]!.split('\n').length - 1;
      const section = sections.find((s) => s.name === name)!;
      expect([section.first, section.last], name).toEqual([first, first + lines - 1]);
      first += lines;
    }
    expect(sections.reduce((n, s) => n + s.last - s.first + 1, 0)).toBe(21);
    expect(out).toContain('21 lines');
    const body = pageBody(out);
    // the three artifact sections print their source texts in order; the journal section is the
    // derived board and the open-task list, with the bare anchor dropped, so it checks its place
    // and the board line instead of a source text it never carries
    const at = ['state', 'backlog', 'knowledge'].map((name) => body.indexOf(GOLDEN[name]!));
    for (const [i, found] of at.entries()) expect(found, `section ${i}`).toBeGreaterThanOrEqual(0);
    expect(at).toEqual([...at].sort((a, b) => a - b));
    const journal = sections.find((s) => s.name === 'journal')!;
    expect(journal.first).toBe(first);
    expect(body).toContain('board golden-unit: 0 live entries, 1 open task');
  });

  it('T3: an open task loads whole with its criteria, and task show and get still print the whole task', async () => {
    const sb = fresh(finished);
    const out = await loadAll(sb, 'done-unit');
    expect(out).toContain('@task open-task\n  STATUS: IN_PROGRESS\n  OBJECTIVE: "the open task objective"\n  DESCRIPTION ::\n    the open body\n  ACCEPTANCE CRITERIA ::\n    the open criterion\n  read a finished task whole:');
    expect((await must(unit(sb, 'task', 'show', 'done-unit', 'shipped-one'))).stdout).toBe(SHIPPED_ONE);
    // get keeps the canonical span, whose separator stays blank because another task follows
    expect((await must(unit(sb, 'get', 'done-unit/task/shipped-one'))).stdout).toBe(`${SHIPPED_ONE}\n`);
  });

  it('T4: a DONE task with a multi-line objective or head text keeps the compact block', async () => {
    const sb = fresh(finished);
    const out = await loadAll(sb, 'done-unit');
    expect(out).toContain('@task legacy-multiline\n  STATUS: DONE\n  DESCRIPTION ::\n    the legacy body\n');
    expect(out).toContain('@task legacy-head a head note\n  STATUS: DONE\n  OBJECTIVE: "the head text objective"\n');
    expect(out).not.toContain('[DONE] legacy-multiline');
    expect(out).not.toContain('[DONE] legacy-head');
    expect((await must(unit(sb, 'task', 'show', 'done-unit', 'legacy-multiline'))).stdout).toContain('  OBJECTIVE ::\n    a legacy objective first line\n    a legacy objective second line\n  DESCRIPTION ::\n    the legacy body\n');
  });
});

describe.concurrent('ctx unit load: pages fill their budget', () => {
  let goldenOne: string;
  beforeAll(async () => {
    goldenOne = await seed(async (sb) => {
      for (const [artifact, text] of Object.entries(GOLDEN)) plantArtifact(sb, 'golden-unit', artifact, text);
    }, 'posix', 'load-golden-one');
  });

  it('F1: a unit that fits one page loads in one call and reads complete; one page past the end refuses', async () => {
    const sb = fresh(goldenOne);
    const first = await unit(sb, 'load', 'golden-unit', '1');
    expect(first.code).toBe(0);
    expect(first.stdout).toMatch(/^LOAD COMPLETE: pages 1\/1; stamp the new period: ctx unit stamp golden-unit$/m);
    expect(first.stdout).toContain('unit-load golden-unit: 21 lines, 1 pages');
    for (const row of [
      '  state: lines 1-4 | page 1',
      '  backlog: lines 5-13 | page 1',
      '  knowledge: lines 14-16 | page 1',
      '  journal: lines 17-21 | page 1',
    ]) {
      expect(first.stdout).toContain(row);
    }
    expect(first.stdout).toContain('[load golden-unit | state | page 1/1 | from state]');
    expect(first.stdout).toContain('load complete: pages 1/1');
    const past = await unit(sb, 'load', 'golden-unit', '2');
    expect(past.code).toBe(1);
    expect(past.stderr).toContain('page out of range: 2 (1-1)');
  });
});
