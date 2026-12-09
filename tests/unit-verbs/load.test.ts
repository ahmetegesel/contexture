import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { artifactPath } from '../support/record';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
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

// a page's body lines, the newlines removed
function pageLines(out: string): string[] {
  return pageBody(out).split('\n').slice(0, -1);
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

const LAST_LINE_BACKLOG = '@task last-line\n  STATUS: DONE\n  OBJECTIVE: "the last line objective"\n';

const ANCHOR_BACKLOG = '@task anchor-line\n  STATUS: DONE\n  OBJECTIVE: "the anchor line objective"\n\n@anchor A2 2026-09-27\n';

const SHIPPED_ONE = '@task shipped-one\n  STATUS: DONE\n  OBJECTIVE: "the shipped task objective"\n  DESCRIPTION ::\n    a body the load drops\n  ACCEPTANCE CRITERIA ::\n    a criterion the load drops\n';

describe.concurrent('ctx unit load: paging, the refs form, and the warnings', () => {
  let refs: string;
  let golden: string;
  let finished: string;
  let edges: string;
  beforeAll(async () => {
    refs = await seed(async (sb) => {
      await seedUnit(sb, 'ref-src', 'reference source unit');
      await seedUnit(sb, 'ref-unit', 'reference reader unit');
      plantArtifact(sb, 'ref-src', 'backlog', '@task ref-done\n  STATUS: DONE\n  OBJECTIVE: "a reference done"\n');
    }, 'posix', 'load-refs');
    golden = await seed(async (sb) => {
      for (const [artifact, text] of Object.entries(GOLDEN)) plantArtifact(sb, 'golden-unit', artifact, text);
    }, 'posix', 'load-golden');
    finished = await seed(async (sb) => {
      await seedUnit(sb, 'done-unit', 'finished task line unit');
      plantArtifact(sb, 'done-unit', 'backlog', FINISHED_BACKLOG);
    }, 'posix', 'load-finished');
    edges = await seed(async (sb) => {
      await seedUnit(sb, 'last-unit', 'line last unit');
      plantArtifact(sb, 'last-unit', 'backlog', LAST_LINE_BACKLOG);
      await seedUnit(sb, 'anchor-unit', 'anchor next unit');
      plantArtifact(sb, 'anchor-unit', 'backlog', ANCHOR_BACKLOG);
    }, 'posix', 'load-edges');
  });

  it('R-b [the-record-r14]: load refuses a missing unit naming the state and the unit, path-free, and a page out of range', async () => {
    const sb = fresh(refs);
    const missing = await unit(sb, 'load', 'nosuch');
    expect(missing.code).toBe(1);
    expect(missing.stderr).toMatch(/^ERROR: missing state: unit nosuch$/m);
    expect(missing.stderr).not.toContain('sessions');
    const range = await unit(sb, 'load', 'ref-unit', '99');
    expect(range.code).toBe(1);
    expect(range.stderr).toContain('page out of range');
  });

  it('P: a second argument that is neither a page nor a ref slug names the page form, while a ref slug still points at the refs form', async () => {
    const sb = fresh(refs);
    const neg = await unit(sb, 'load', 'ref-unit', '-1');
    expect([neg.code, neg.stdout]).toEqual([1, '']);
    expect(neg.stderr).toBe("unit load: '-1' is not a page; the page is a positive whole number: ctx unit load <unit> [<page>]\n");
    const hint = await unit(sb, 'load', 'ref-unit', 'ref-src');
    expect(hint.code).toBe(1);
    expect(hint.stderr).toContain('to read a reference unit: ctx unit load refs <ref-slug>');
  });

  it('P: load pages a large journal to completion, hands off to stamp on the last page, and refuses one page past the end', async () => {
    const sb = stage('posix', 'load-paging');
    await seedUnit(sb, 'page-unit', 'paging unit');
    // each WHAT stays under the Windows command-line limit (30,000 characters was ENAMETOOLONG)
    // while three entries together pass the page's 40,960 byte budget, so the journal still pages
    for (const [word, slug] of [['first', 'page-one'], ['second', 'page-two'], ['third', 'page-three']]) {
      const what = Array.from({ length: 1000 }, (_, i) => `${word}-page-word-${i} `).join('');
      expect((await unit(sb, 'record', 'page-unit', `--what=${what}`, `--slug=2026-09-27-${slug}`)).code).toBe(0);
    }
    const first = await unit(sb, 'load', 'page-unit', '1');
    expect(first.code).toBe(0);
    const pages = Number(/^LOAD INCOMPLETE \(page 1 of (\d+)\)/m.exec(first.stdout)?.[1] ?? 0);
    expect(pages).toBeGreaterThanOrEqual(2);
    const last = await unit(sb, 'load', 'page-unit', String(pages));
    expect(last.code).toBe(0);
    expect(last.stdout).toMatch(new RegExp(`^LOAD COMPLETE: pages ${pages}/${pages}; stamp the new period: ctx unit stamp page-unit$`, 'm'));
    expect(last.stdout.split('\n').find((l) => l.startsWith('  journal:'))).toMatch(new RegExp(`pages \\d+-${pages}$`));
    expect((await unit(sb, 'load', 'page-unit', String(pages + 1))).code).toBe(1);
  });

  it('F [the-record-r1]: the main load renders a reference unit read-only with a path-free WRITE SCOPE; clearing the refs drops it', async () => {
    const sb = fresh(refs);
    expect((await unit(sb, 'refs', 'ref-unit', 'ref-src')).code).toBe(0);
    const out = await loadAll(sb, 'ref-unit');
    expect(out).toContain('REF UNIT: ref-src (READ-ONLY)');
    expect(out).toMatch(/WRITE SCOPE: unit ref-unit \+ repos: .*ref units READ-ONLY/);
    expect(out).not.toContain(`WRITE SCOPE: ${RECORD_ROOT}`);
    expect(out).toContain('# --- ref knowledge ---');
    expect(out).not.toContain('# --- ref knowledge.md ---');
    expect((await unit(sb, 'refs', 'ref-unit')).code).toBe(0);
    expect(await loadAll(sb, 'ref-unit')).not.toContain('REF UNIT:');
  });

  it('F: the refs form reads complete and read-only; a missing unit refuses rc 1', async () => {
    const sb = fresh(refs);
    const out = await loadAll(sb, 'refs', 'ref-src');
    expect(out).toContain('REF LOAD COMPLETE');
    expect(out).toContain('READ-ONLY');
    expect((await unit(sb, 'load', 'refs', 'nosuch')).code).toBe(1);
  });

  it('RF3 [the-record-r14]: a reference unit the store lacks warns naming the artifact and the unit, never a path (posix plant)', async () => {
    const sb = fresh(refs);
    const state = readFileSync(artifactPath(sb, 'ref-unit', 'state'), 'utf8').split('\n').filter((l) => l && !l.startsWith('ref_sessions:'));
    plantArtifact(sb, 'ref-unit', 'state', [...state, 'ref_sessions: [f-ghost]', ''].join('\n'));
    const r = await unit(sb, 'load', 'ref-unit');
    expect(r.code).toBe(0);
    expect(r.stderr).toMatch(/^WARNING: missing knowledge: unit f-ghost$/m);
    expect(r.stderr).toMatch(/^WARNING: missing journal: unit f-ghost$/m);
    expect(r.stderr).not.toContain('sessions/');
    expect(r.stderr).not.toContain('.md');
  });

  it('W7 [the-record-r-4gj4k]: a unit holding an old-form pointer warns once, naming ctx migrate as the rewrite', async () => {
    const sb = stage('posix', 'load-old-pointer');
    await seedUnit(sb, 'old-ref-unit', 'old pointer unit');
    plantArtifact(
      sb,
      'old-ref-unit',
      'backlog',
      '@task old-ref-task\n  STATUS: TODO\n  OBJECTIVE: "the old ref task"\n  REFS: [journal#x]\n',
    );
    const r = await unit(sb, 'load', 'old-ref-unit');
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('WARNING: unit old-ref-unit holds 1 refs in an old form; ctx migrate rewrites them\n');
  });

  it('W6 [the-record-r-agqjp]: the paged form keeps its recorded bytes', async () => {
    const sb = fresh(golden);
    expect(await loadPages(sb, 'golden-unit')).toEqual(PAGED_GOLDEN);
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

  it('T1: a DONE task with no head text and a one-line objective loads as its one line, and the canonical separator follows it', async () => {
    const sb = fresh(finished);
    const out = await loadAll(sb, 'done-unit');
    expect(out).toContain('  [DONE] shipped-one: the shipped task objective\n\n  [DONE] shipped-two: the second shipped objective\n\n@task legacy-multiline\n');
    expect(out).not.toContain('a body the load drops');
    expect(out).not.toContain('a criterion the load drops');
  });

  it('T2: the footer prints once after the tasks and directly after the last task, and never when no task rendered a line', async () => {
    const sb = fresh(finished);
    const out = await loadAll(sb, 'done-unit');
    expect(out).toContain('    the open criterion\n  read a finished task whole: ctx unit task show done-unit <slug>\n');
    expect(out.match(/  read a finished task whole: ctx unit task show done-unit <slug>/g)).toHaveLength(1);
    expect(await loadAll(fresh(golden), 'golden-unit')).not.toContain('read a finished task whole');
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

  it('T5 [the-record-r-agqjp]: the joined pages carry the finished-task line and footer', async () => {
    const sb = fresh(finished);
    const joined = (await loadPages(sb, 'done-unit')).map(pageBody).join('');
    expect(joined).toContain('  [DONE] shipped-one: the shipped task objective');
    expect(joined).toContain('  read a finished task whole: ctx unit task show done-unit <slug>');
  });

  it('T6: the refs form and the ref units carry no finished-task line or footer', async () => {
    const sb = fresh(refs);
    const refsOut = await loadAll(sb, 'refs', 'ref-src');
    expect(refsOut).toContain('REF LOAD COMPLETE');
    expect((await unit(sb, 'refs', 'ref-unit', 'ref-src')).code).toBe(0);
    const mainOut = await loadAll(sb, 'ref-unit');
    expect(mainOut).toContain('REF UNIT: ref-src');
    for (const out of [refsOut, mainOut]) {
      expect(out).not.toContain('[DONE]');
      expect(out).not.toContain('ref-done');
      expect(out).not.toContain('read a finished task whole');
    }
  });

  it('T7: a line task last in the backlog puts the footer on the next line, with no blank', async () => {
    const sb = fresh(edges);
    const out = await loadAll(sb, 'last-unit');
    expect(out).toContain('\n  [DONE] last-line: the last line objective\n  read a finished task whole: ctx unit task show last-unit <slug>\n');
    expect(out).not.toContain('the last line objective\n\n  read');
    expect(out.match(/read a finished task whole/g)).toHaveLength(1);
  });

  it('T8: a line task followed by an @anchor head gets the canonical opaque separator, a blank line, because a backlog @anchor is not Kind::Anchor', async () => {
    const sb = fresh(edges);
    const out = await loadAll(sb, 'anchor-unit');
    expect(out).toContain('\n  [DONE] anchor-line: the anchor line objective\n\n@anchor A2 2026-09-27\n  read a finished task whole: ctx unit task show anchor-unit <slug>\n');
    expect(out).not.toContain('the anchor line objective\n\n\n@anchor');
    expect(out.match(/read a finished task whole/g)).toHaveLength(1);
  });

  it('T9: a statusless task stays a whole block, never a line', async () => {
    const sb = fresh(finished);
    const out = await loadAll(sb, 'done-unit');
    expect(out).toContain('@task statusless-task\n  STATUS: TODO\n  OBJECTIVE: "the statusless objective"\n  DESCRIPTION ::\n    the statusless body\n');
    expect(out).not.toContain('[DONE] statusless-task');
  });
});

// the load's page bodies joined in page order
async function loadBody(sb: string, ...form: string[]): Promise<string> {
  return (await loadPages(sb, ...form)).map(pageBody).join('');
}

const CONFIG = (sb: string): string => join(sb, '.contexture/config');

async function completeTasks(sb: string, unitSlug: string, tasks: readonly string[]): Promise<void> {
  for (const name of tasks) {
    await must(unit(sb, 'task', 'add', unitSlug, `task-${name}`, `--objective=the ${name} objective`));
  }
  for (const name of tasks) {
    await must(unit(sb, 'task', 'complete', unitSlug, `task-${name}`, `--evidence=evidence ${name}`));
  }
}

const FIVE = ['one', 'two', 'three', 'four', 'five'];

describe.concurrent('ctx unit load: the completion receipts', () => {
  let receipts: string;
  let repeated: string;
  let closed: string;
  let refReceipts: string;
  let anchorEdges: string;
  let longEvidence: string;
  beforeAll(async () => {
    receipts = await seed(async (sb) => {
      await seedUnit(sb, 'receipt-unit', 'receipt rule unit');
      await completeTasks(sb, 'receipt-unit', FIVE);
    }, 'posix', 'load-receipts');
    repeated = await seed(async (sb) => {
      await seedUnit(sb, 'repeat-unit', 'repeat rule unit');
      await completeTasks(sb, 'repeat-unit', ['alpha', 'beta']);
      await must(unit(sb, 'task', 'add', 'repeat-unit', 'repeat', '--objective=the repeated objective'));
      for (const evidence of ['the first evidence', 'the second evidence', 'the third evidence']) {
        if (evidence !== 'the first evidence') await must(unit(sb, 'task', 'reopen', 'repeat-unit', 'repeat'));
        await must(unit(sb, 'task', 'complete', 'repeat-unit', 'repeat', `--evidence=${evidence}`));
      }
    }, 'posix', 'load-receipts-repeat');
    closed = await seed(async (sb) => {
      await seedUnit(sb, 'closed-unit', 'closed receipt unit');
      await completeTasks(sb, 'closed-unit', FIVE);
      const list = await must(unit(sb, 'entry', 'list', 'closed-unit'));
      const slug = /\] (\S+-task-one-completed):/.exec(list.stdout)?.[1] ?? '';
      expect(slug).not.toBe('');
      expect((await unit(sb, 'record', 'closed-unit', '--what=the first receipt is closed', `--closes=${slug} (discarded: the later evidence stands)`)).code).toBe(0);
    }, 'posix', 'load-receipts-closed');
    refReceipts = await seed(async (sb) => {
      await seedUnit(sb, 'ref-receipt-src', 'reference receipt source');
      await completeTasks(sb, 'ref-receipt-src', ['one', 'two', 'three', 'four']);
      await seedUnit(sb, 'ref-receipt-unit', 'reference receipt reader');
      expect((await unit(sb, 'refs', 'ref-receipt-unit', 'ref-receipt-src')).code).toBe(0);
    }, 'posix', 'load-receipts-refs');
    anchorEdges = await seed(async (sb) => {
      await seedUnit(sb, 'anchor-edge-unit', 'receipt anchor edges');
      plantArtifact(
        sb,
        'anchor-edge-unit',
        'journal',
        [
          '@anchor A1 2026-09-27',
          '',
          '@entry 2026-09-27-legacy-receipt',
          '  WHAT: "backlog/legacy-task: DONE (the legacy evidence)"',
          '  THREAD: none',
          '',
          '@anchor A2 2026-09-27',
          '',
          '@entry 2026-09-27-before-completed',
          '  ANCHOR: A1',
          '  WHAT: "backlog/before-task: DONE (the before evidence)"',
          '  THREAD: none',
          '',
          '@entry 2026-09-27-mid-one-completed',
          '  ANCHOR: A1',
          '  WHAT: "backlog/mid-one-task: DONE (the mid one evidence)"',
          '  THREAD: none',
          '',
          '@entry 2026-09-27-mid-two-completed',
          '  ANCHOR: A1',
          '  WHAT: "backlog/mid-two-task: DONE (the mid two evidence)"',
          '  THREAD: none',
          '',
          '@entry 2026-09-27-newest-completed',
          '  ANCHOR: A1',
          '  WHAT: "backlog/newest-task: DONE (the newest evidence)"',
          '  THREAD: none',
          '',
        ].join('\n'),
      );
    }, 'posix', 'load-receipts-anchor-edges');
    longEvidence = await seed(async (sb) => {
      await seedUnit(sb, 'long-unit', 'long evidence receipt unit');
      for (const name of FIVE) {
        await must(unit(sb, 'task', 'add', 'long-unit', `task-${name}`, `--objective=the ${name} objective`));
      }
      for (const name of FIVE) {
        const evidence =
          name === 'one'
            ? 'review at 3: DONE (a) and more (b: c), the tail stays long 0123456789 0123456789 0123456789'
            : `evidence ${name}`;
        await must(unit(sb, 'task', 'complete', 'long-unit', `task-${name}`, `--evidence=${evidence}`));
      }
    }, 'posix', 'load-receipts-long-evidence');
  });

  it('R1 [the-record-r8]: five live completion receipts load with the newest three whole and the older two as one line with the footer', async () => {
    const sb = fresh(receipts);
    const body = await loadBody(sb, 'receipt-unit');
    expect(body.match(/^@entry /gm)).toHaveLength(3);
    expect(body).toContain('WHAT: "backlog/task-three: DONE (evidence three)"');
    expect(body).toContain('WHAT: "backlog/task-four: DONE (evidence four)"');
    expect(body).toContain('WHAT: "backlog/task-five: DONE (evidence five)"');
    expect(body.match(/^  \[A1\] \S+-task-one-completed: backlog\/task-one: DONE$/gm)).toHaveLength(1);
    expect(body.match(/^  \[A1\] \S+-task-two-completed: backlog\/task-two: DONE$/gm)).toHaveLength(1);
    expect(body).toContain(': backlog/task-two: DONE\n\n@entry ');
    expect(body).not.toContain('WHAT: "backlog/task-one: DONE (evidence one)"');
    expect(body).not.toContain('WHAT: "backlog/task-two: DONE (evidence two)"');
    expect(body).toContain('WHAT: "backlog/task-five: DONE (evidence five)"\n  THREAD: none\n  read an older completion receipt whole:');
    expect(body.match(/  read an older completion receipt whole: ctx unit entry show receipt-unit <slug>/g)).toHaveLength(1);
  });

  it('R2 [the-record-r8]: a reopened and recompleted task groups by the WHAT, its older receipts compact and the third whole under its exact generated slug', async () => {
    const sb = fresh(repeated);
    const body = await loadBody(sb, 'repeat-unit');
    const first = /^  \[A1\] (\S+): backlog\/repeat: DONE$/m.exec(body)?.[1] ?? '';
    expect(first).not.toBe('');
    const date = first.replace(/-repeat-completed$/, '');
    expect(first).toBe(`${date}-repeat-completed`);
    expect(body).toContain(`  [A1] ${date}-repeat-completed: backlog/repeat: DONE\n`);
    expect(body).toContain(`  [A1] ${date}-repeat-completed-1: backlog/repeat: DONE\n`);
    expect(body).toContain(`@entry ${date}-repeat-completed-1-1\n  ANCHOR: A1\n  WHAT: "backlog/repeat: DONE (the third evidence)"\n  THREAD: none\n`);
    expect(body).toContain(`@entry ${date}-task-alpha-completed\n`);
    expect(body).toContain(`@entry ${date}-task-beta-completed\n`);
    expect(body).not.toContain('WHAT: "backlog/repeat: DONE (the first evidence)"');
    expect(body).not.toContain('WHAT: "backlog/repeat: DONE (the second evidence)"');
    expect(body).not.toContain(`@entry ${date}-repeat-completed\n`);
    expect(body).not.toContain(`@entry ${date}-repeat-completed-1\n`);
    expect(body.match(/^@entry /gm)).toHaveLength(3);
    expect(body.match(/^  \[A1\] /gm)).toHaveLength(2);
    expect(body.match(/  read an older completion receipt whole: ctx unit entry show repeat-unit <slug>/g)).toHaveLength(1);
  });

  it('R3 [the-record-r8]: the count is the constant three, whatever the configuration holds', async () => {
    const sb = fresh(receipts);
    for (const line of ['unit.receipts: 1', 'unit.receipts: 0', 'unit.receipts: nope']) {
      writeFileSync(CONFIG(sb), `record.format: 1\n${line}\n`);
      const r = await unit(sb, 'load', 'receipt-unit');
      expect([line, r.code]).toEqual([line, 0]);
      const body = await loadBody(sb, 'receipt-unit');
      expect([line, body.match(/^@entry /gm)?.length]).toEqual([line, 3]);
      expect([line, body.match(/^  \[A1\] \S+: backlog\/task-/gm)?.length]).toEqual([line, 2]);
    }
  });

  it('R4 [the-record-r8]: a closed receipt is not live, never loads, and is not counted', async () => {
    const sb = fresh(closed);
    const body = await loadBody(sb, 'closed-unit');
    expect(body).not.toContain('backlog/task-one: DONE');
    expect(body).toContain('WHAT: "backlog/task-three: DONE (evidence three)"');
    expect(body).toContain('WHAT: "backlog/task-four: DONE (evidence four)"');
    expect(body).toContain('WHAT: "backlog/task-five: DONE (evidence five)"');
    expect(body).not.toContain('WHAT: "backlog/task-two: DONE (evidence two)"');
    expect(body.match(/^@entry \S+-task-one-completed$/m)).toBeNull();
    expect(body.match(/^@entry /gm)).toHaveLength(4);
    expect(body.match(/^  \[A1\] \S+-task-two-completed: backlog\/task-two: DONE$/gm)).toHaveLength(1);
    expect(body.match(/^  \[A1\] /gm)).toHaveLength(1);
    expect(body).toMatch(/^  CLOSES: \S+-task-one-completed \(discarded: the later evidence stands\)$/m);
    expect(body.match(/  read an older completion receipt whole: ctx unit entry show closed-unit <slug>/g)).toHaveLength(1);
    expect(body).toContain('the first receipt is closed');
  });

  it('R5 [the-record-r-agqjp]: the joined pages carry the receipt line and footer', async () => {
    const sb = fresh(receipts);
    const joined = await loadBody(sb, 'receipt-unit');
    expect(joined).toContain('  read an older completion receipt whole: ctx unit entry show receipt-unit <slug>');
    expect(joined.match(/^  \[A1\] \S+: backlog\//gm)).toHaveLength(2);
  });

  it('R6 [the-record-r8]: the refs form and the ref units apply the rule while the direct board keeps every entry whole', async () => {
    const sb = fresh(refReceipts);
    const refsOut = await loadBody(sb, 'refs', 'ref-receipt-src');
    expect(refsOut.match(/^  \[A1\] \S+: backlog\/task-/gm)).toHaveLength(1);
    expect(refsOut.match(/^@entry /gm)).toHaveLength(3);
    expect(refsOut).toContain('read an older completion receipt whole: ctx unit entry show ref-receipt-src <slug>');
    const mainOut = await loadBody(sb, 'ref-receipt-unit');
    expect(mainOut).toContain('REF UNIT: ref-receipt-src');
    expect(mainOut.match(/^  \[A1\] \S+: backlog\/task-/gm)).toHaveLength(1);
    expect(mainOut).toContain('read an older completion receipt whole: ctx unit entry show ref-receipt-src <slug>');
    const boardOut = (await must(unit(sb, 'board', 'ref-receipt-src'))).stdout;
    expect(boardOut.match(/^@entry /gm)).toHaveLength(4);
    expect(boardOut).not.toMatch(/^  \[A1\] \S+: backlog\//m);
    expect(boardOut).not.toContain('read an older completion receipt whole');
  });

  it('R7 [the-record-r8]: a legacy receipt with no ANCHOR reads [] and a receipt before an @anchor keeps the span one-newline separator', async () => {
    const sb = fresh(anchorEdges);
    const body = await loadBody(sb, 'anchor-edge-unit');
    expect(body).toContain(
      '  [] 2026-09-27-legacy-receipt: backlog/legacy-task: DONE\n  [A1] 2026-09-27-before-completed: backlog/before-task: DONE\n\n@entry 2026-09-27-mid-one-completed\n  ANCHOR: A1\n  WHAT: "backlog/mid-one-task: DONE (the mid one evidence)"\n  THREAD: none\n',
    );
    expect(body).toContain('@entry 2026-09-27-newest-completed\n  ANCHOR: A1\n  WHAT: "backlog/newest-task: DONE (the newest evidence)"\n  THREAD: none\n');
    expect(body).not.toContain('ANCHOR: A2');
    expect(body).not.toContain('@anchor A2 2026-09-27');
    expect(body.match(/read an older completion receipt whole: ctx unit entry show anchor-edge-unit <slug>/g)).toHaveLength(1);
  });

  it('R8 [the-record-r8]: a long evidence holding parentheses, colons, and DONE inside it is cut at the first colon-space-DONE after the task slug, never by a length', async () => {
    const sb = fresh(longEvidence);
    const body = await loadBody(sb, 'long-unit');
    const list = await must(unit(sb, 'entry', 'list', 'long-unit'));
    const slug = /\] (\S+-task-one-completed):/.exec(list.stdout)?.[1] ?? '';
    expect(slug).not.toBe('');
    const line = `  [A1] ${slug}: backlog/task-one: DONE`;
    expect(body).toContain(`${line}\n`);
    expect(body.match(/^  \[A1\] /gm)).toHaveLength(2);
    expect(body).not.toContain('review at 3');
    expect(body).not.toContain('0123456789');
  });
});

// the finding names a load body renders, one per @finding head
function loadedFindings(body: string): string[] {
  return [...body.matchAll(/^@finding (\S+)/gm)].map((m) => m[1] ?? '').sort();
}

// the finding names a finding list answer renders, one per "  NAME: summary" line
function listedFindings(out: string): string[] {
  return out
    .split('\n')
    .filter((l) => l.startsWith('  ') && !l.startsWith('    '))
    .map((l) => /^  (\S+): /.exec(l)?.[1] ?? '')
    .filter(Boolean)
    .sort();
}

const SUPERSEDED_FOOTER = '  read a superseded finding whole: ctx unit finding show ';

// an opaque knowledge block: a head the grammar does not know and its free lines
const OPAQUE_KNOWLEDGE = [
  '@finding ACTIVE_FINDING',
  '  SUMMARY ::',
  '    an active decision',
  '',
  '@note an opaque knowledge item',
  '  free text the grammar does not know as a finding',
  '',
].join('\n');

const OPAQUE_SUPERSEDED_KNOWLEDGE = [
  '@finding OLD_FINDING',
  '  SUMMARY ::',
  '    the old decision',
  '',
  '@finding NEW_FINDING',
  '  SUPERSEDES: OLD_FINDING (superseded)',
  '  SUMMARY ::',
  '    the new decision',
  '',
  '@note an opaque knowledge item',
  '  free text the grammar does not know as a finding',
  '',
].join('\n');

describe.concurrent('ctx unit load: the superseded findings', () => {
  let superseded: string;
  let chain: string;
  let refSuperseded: string;
  let plain: string;
  let opaque: string;
  let opaqueSuperseded: string;
  let opaqueRefs: string;
  beforeAll(async () => {
    plain = await seed(async (sb) => {
      await seedUnit(sb, 'plain-unit', 'plain findings unit');
      await must(unit(sb, 'finding', 'add', 'plain-unit', 'PLAIN_FINDING', '--summary=a plain decision'));
    }, 'posix', 'load-plain-findings');
    superseded = await seed(async (sb) => {
      await seedUnit(sb, 'superseded-unit', 'superseded findings unit');
      await must(unit(sb, 'finding', 'add', 'superseded-unit', 'OLD_FINDING', '--summary=the old decision'));
      await must(unit(sb, 'finding', 'supersede', 'superseded-unit', 'OLD_FINDING', 'NEW_FINDING', '--summary=the new decision'));
      await must(unit(sb, 'finding', 'add', 'superseded-unit', 'LIVE_FINDING', '--summary=a live decision'));
    }, 'posix', 'load-superseded');
    chain = await seed(async (sb) => {
      await seedUnit(sb, 'chain-unit', 'supersession chain unit');
      await must(unit(sb, 'finding', 'add', 'chain-unit', 'CHAIN_FIRST', '--summary=the first chain decision'));
      await must(unit(sb, 'finding', 'supersede', 'chain-unit', 'CHAIN_FIRST', 'CHAIN_SECOND', '--summary=the second chain decision'));
      await must(unit(sb, 'finding', 'supersede', 'chain-unit', 'CHAIN_SECOND', 'CHAIN_THIRD', '--summary=the third chain decision'));
    }, 'posix', 'load-supersession-chain');
    refSuperseded = await seed(async (sb) => {
      await seedUnit(sb, 'ref-super-src', 'superseded reference source');
      await must(unit(sb, 'finding', 'add', 'ref-super-src', 'REF_OLD', '--summary=the old reference decision'));
      await must(unit(sb, 'finding', 'supersede', 'ref-super-src', 'REF_OLD', 'REF_NEW', '--summary=the new reference decision'));
      await must(unit(sb, 'finding', 'add', 'ref-super-src', 'REF_LIVE', '--summary=the live reference decision'));
      await seedUnit(sb, 'ref-super-reader', 'superseded reference reader');
      await must(unit(sb, 'finding', 'add', 'ref-super-reader', 'READER_LIVE', '--summary=the reader decision'));
      expect((await unit(sb, 'refs', 'ref-super-reader', 'ref-super-src')).code).toBe(0);
    }, 'posix', 'load-supersession-refs');
    opaque = await seed(async (sb) => {
      await seedUnit(sb, 'opaque-unit', 'opaque knowledge unit');
      plantArtifact(sb, 'opaque-unit', 'knowledge', OPAQUE_KNOWLEDGE);
    }, 'posix', 'load-opaque-knowledge');
    opaqueSuperseded = await seed(async (sb) => {
      await seedUnit(sb, 'opaque-superseded-unit', 'opaque superseded knowledge unit');
      plantArtifact(sb, 'opaque-superseded-unit', 'knowledge', OPAQUE_SUPERSEDED_KNOWLEDGE);
    }, 'posix', 'load-opaque-superseded');
    opaqueRefs = await seed(async (sb) => {
      await seedUnit(sb, 'opaque-ref-src', 'opaque superseded reference source');
      plantArtifact(sb, 'opaque-ref-src', 'knowledge', OPAQUE_SUPERSEDED_KNOWLEDGE);
      await seedUnit(sb, 'opaque-ref-plain', 'opaque plain reference source');
      plantArtifact(sb, 'opaque-ref-plain', 'knowledge', OPAQUE_KNOWLEDGE);
      await seedUnit(sb, 'opaque-ref-reader', 'opaque reference reader');
      await must(unit(sb, 'finding', 'add', 'opaque-ref-reader', 'READER_ACTIVE', '--summary=the reader decision'));
      expect((await unit(sb, 'refs', 'opaque-ref-reader', 'opaque-ref-src', 'opaque-ref-plain')).code).toBe(0);
    }, 'posix', 'load-opaque-refs');
  });

  it('S1 [the-record-r14]: a superseded finding leaves the load while its successor stays with its SUPERSEDES line and one footer names finding show', async () => {
    const body = await loadBody(fresh(superseded), 'superseded-unit');
    expect(body).toContain('@finding NEW_FINDING\n  SUPERSEDES: OLD_FINDING (superseded)\n  SUMMARY ::\n    the new decision\n');
    expect(body).toContain('@finding LIVE_FINDING\n  SUMMARY ::\n    a live decision\n');
    expect(body).not.toContain('@finding OLD_FINDING');
    expect(body).not.toContain('the old decision');
    expect(body.match(/read a superseded finding whole/g)).toHaveLength(1);
    expect(body).toContain(`${SUPERSEDED_FOOTER}superseded-unit <NAME>`);
  });

  it('S2 [the-record-r14]: a chain of two supersessions leaves only the last finding and still prints one footer', async () => {
    const body = await loadBody(fresh(chain), 'chain-unit');
    expect(loadedFindings(body)).toEqual(['CHAIN_THIRD']);
    expect(body).toContain('@finding CHAIN_THIRD\n  SUPERSEDES: CHAIN_SECOND (superseded)\n  SUMMARY ::\n    the third chain decision\n');
    expect(body).not.toContain('@finding CHAIN_FIRST');
    expect(body).not.toContain('@finding CHAIN_SECOND');
    expect(body).not.toContain('the first chain decision');
    expect(body).not.toContain('the second chain decision');
    expect(body.match(/read a superseded finding whole/g)).toHaveLength(1);
  });

  it('S3 [the-record-r14]: the load and finding list --active-only name the same set on every fixture', async () => {
    const cases = [
      { name: 'superseded-unit', snapshot: superseded, form: ['superseded-unit'], units: ['superseded-unit'] },
      { name: 'chain-unit', snapshot: chain, form: ['chain-unit'], units: ['chain-unit'] },
      { name: 'ref-super-reader', snapshot: refSuperseded, form: ['ref-super-reader'], units: ['ref-super-reader', 'ref-super-src'] },
      { name: 'refs form', snapshot: refSuperseded, form: ['refs', 'ref-super-src'], units: ['ref-super-src'] },
    ];
    for (const c of cases) {
      const sb = fresh(c.snapshot);
      const body = await loadBody(sb, ...c.form);
      const active: string[] = [];
      for (const u of c.units) {
        const list = await must(unit(sb, 'finding', 'list', u, '--active-only'));
        active.push(...listedFindings(list.stdout));
      }
      expect([c.name, loadedFindings(body)]).toEqual([c.name, [...new Set(active)].sort()]);
    }
  });

  it('S4 [the-record-r14]: no footer prints when nothing was left out', async () => {
    const body = await loadBody(fresh(plain), 'plain-unit');
    expect(body).toContain('@finding PLAIN_FINDING');
    expect(body).not.toContain('read a superseded finding whole');
  });

  it('S5 [the-record-r14]: the refs form and a mounted reference unit leave the superseded finding out and print the footer with the ref unit', async () => {
    const sb = fresh(refSuperseded);
    const refsOut = await loadBody(sb, 'refs', 'ref-super-src');
    expect(loadedFindings(refsOut)).toEqual(['REF_LIVE', 'REF_NEW']);
    expect(refsOut).not.toContain('@finding REF_OLD');
    expect(refsOut).not.toContain('the old reference decision');
    expect(refsOut).toContain(`${SUPERSEDED_FOOTER}ref-super-src <NAME>`);
    expect(refsOut.match(/read a superseded finding whole/g)).toHaveLength(1);
    const mainOut = await loadBody(sb, 'ref-super-reader');
    expect(mainOut).toContain('@finding READER_LIVE');
    expect(loadedFindings(mainOut)).toEqual(['READER_LIVE', 'REF_LIVE', 'REF_NEW']);
    expect(mainOut).not.toContain('@finding REF_OLD');
    expect(mainOut).toContain(`${SUPERSEDED_FOOTER}ref-super-src <NAME>`);
    expect(mainOut.match(/read a superseded finding whole/g)).toHaveLength(1);
    expect(mainOut).toContain('# --- ref knowledge ---');
  });

  it('S6 [the-record-r14]: finding show, finding list without the flag, and get print the superseded finding whole, unchanged', async () => {
    const sb = fresh(superseded);
    const show = await must(unit(sb, 'finding', 'show', 'superseded-unit', 'OLD_FINDING'));
    expect(show.stdout).toContain('@finding OLD_FINDING');
    expect(show.stdout).toContain('    the old decision');
    const list = await must(unit(sb, 'finding', 'list', 'superseded-unit'));
    expect(listedFindings(list.stdout)).toEqual(['LIVE_FINDING', 'NEW_FINDING', 'OLD_FINDING']);
    expect(list.stdout).toContain('  OLD_FINDING: the old decision\n');
    const got = await must(unit(sb, 'get', 'superseded-unit/finding/OLD_FINDING'));
    expect(got.stdout).toContain('@finding OLD_FINDING');
    expect(got.stdout).toContain('    the old decision');
  });

  it('S7 [the-record-r14]: an opaque knowledge item renders with the finding and prints no superseded footer', async () => {
    const body = await loadBody(fresh(opaque), 'opaque-unit');
    expect(body).toContain('@finding ACTIVE_FINDING\n  SUMMARY ::\n    an active decision\n');
    expect(body).toContain('@note an opaque knowledge item\n  free text the grammar does not know as a finding\n');
    expect(body).not.toContain('read a superseded finding whole');
  });

  it('S8 [the-record-r14]: an opaque knowledge item renders beside a superseded finding, whose block stays out under one footer', async () => {
    const body = await loadBody(fresh(opaqueSuperseded), 'opaque-superseded-unit');
    expect(body).toContain('@finding NEW_FINDING\n  SUPERSEDES: OLD_FINDING (superseded)\n  SUMMARY ::\n    the new decision\n');
    expect(body).toContain('@note an opaque knowledge item\n  free text the grammar does not know as a finding\n');
    expect(body).not.toContain('@finding OLD_FINDING');
    expect(body).not.toContain('    the old decision');
    expect(body.match(/read a superseded finding whole/g)).toHaveLength(1);
    expect(body).toContain(`${SUPERSEDED_FOOTER}opaque-superseded-unit <NAME>`);
  });

  it('S9 [the-record-r14]: a mounted reference unit and the refs form render opaque knowledge and print the footer only for a left-out finding', async () => {
    const sb = fresh(opaqueRefs);
    const mainOut = await loadBody(sb, 'opaque-ref-reader');
    expect(mainOut).toContain('@finding READER_ACTIVE');
    expect(mainOut.match(/@note an opaque knowledge item/g)).toHaveLength(2);
    expect(mainOut).not.toContain('@finding OLD_FINDING');
    expect(mainOut.match(/read a superseded finding whole/g)).toHaveLength(1);
    expect(mainOut).toContain(`${SUPERSEDED_FOOTER}opaque-ref-src <NAME>`);
    const plainOut = await loadBody(sb, 'refs', 'opaque-ref-plain');
    expect(plainOut).toContain('@finding ACTIVE_FINDING');
    expect(plainOut).toContain('@note an opaque knowledge item\n  free text the grammar does not know as a finding\n');
    expect(plainOut).not.toContain('read a superseded finding whole');
    const srcOut = await loadBody(sb, 'refs', 'opaque-ref-src');
    expect(srcOut).toContain('@note an opaque knowledge item\n  free text the grammar does not know as a finding\n');
    expect(srcOut).not.toContain('@finding OLD_FINDING');
    expect(srcOut.match(/read a superseded finding whole/g)).toHaveLength(1);
    expect(srcOut).toContain(`${SUPERSEDED_FOOTER}opaque-ref-src <NAME>`);
  });
});

// a backlog whose blocks are large enough that the budget, not a section edge, ends the page
function budgetBacklog(rows: number, pad: string): string {
  return ['task-one', 'task-two', 'task-three']
    .map((name) =>
      [
        `@task ${name}`,
        '  STATUS: TODO',
        `  OBJECTIVE: "the ${name} objective"`,
        '  DESCRIPTION ::',
        ...Array.from({ length: rows }, (_, i) => `    ${name} row ${i} ${pad}`),
        '',
      ].join('\n'),
    )
    .join('');
}

const BIG_BACKLOG = budgetBacklog(220, 'x'.repeat(80));
const LINE_BACKLOG = budgetBacklog(300, '');
const HUGE_BACKLOG = [
  '@task huge-task',
  '  STATUS: TODO',
  '  OBJECTIVE: "the huge objective"',
  '  DESCRIPTION ::',
  ...Array.from({ length: 600 }, (_, i) => `    huge row ${i} ${'y'.repeat(60)}`),
  '',
  '@task small-task',
  '  STATUS: TODO',
  '  OBJECTIVE: "the small objective"',
  '',
].join('\n');

describe.concurrent('ctx unit load: pages fill their budget', () => {
  let goldenOne: string;
  let big: string;
  let lineBig: string;
  let huge: string;
  let refFill: string;
  beforeAll(async () => {
    goldenOne = await seed(async (sb) => {
      for (const [artifact, text] of Object.entries(GOLDEN)) plantArtifact(sb, 'golden-unit', artifact, text);
    }, 'posix', 'load-golden-one');
    big = await seed(async (sb) => {
      await seedUnit(sb, 'big-unit', 'big backlog unit');
      plantArtifact(sb, 'big-unit', 'backlog', BIG_BACKLOG);
      await must(unit(sb, 'finding', 'add', 'big-unit', 'BIG_FINDING', '--summary=a big finding'));
    }, 'posix', 'load-big-backlog');
    lineBig = await seed(async (sb) => {
      await seedUnit(sb, 'line-unit', 'line target unit');
      plantArtifact(sb, 'line-unit', 'backlog', LINE_BACKLOG);
      await must(unit(sb, 'finding', 'add', 'line-unit', 'LINE_FINDING', '--summary=a line finding'));
    }, 'posix', 'load-line-backlog');
    huge = await seed(async (sb) => {
      await seedUnit(sb, 'huge-unit', 'huge block unit');
      plantArtifact(sb, 'huge-unit', 'backlog', HUGE_BACKLOG);
    }, 'posix', 'load-huge-block');
    refFill = await seed(async (sb) => {
      for (const name of ['ref-fill-a', 'ref-fill-b']) {
        await seedUnit(sb, name, `${name} objective`);
        plantArtifact(sb, name, 'backlog', `@task ${name}-task\n  STATUS: TODO\n  OBJECTIVE: "the ${name} task"\n`);
        await must(unit(sb, 'finding', 'add', name, `${name.toUpperCase().replaceAll('-', '_')}_FINDING`, `--summary=the ${name} finding`));
      }
      expect((await unit(sb, 'refs', 'ref-fill-b', 'ref-fill-a')).code).toBe(0);
    }, 'posix', 'load-refs-fill');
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

  it('F2: a backlog alone past the byte budget breaks between its blocks, the map names each section and its pages, and every page starts on a block', async () => {
    const sb = fresh(big);
    const pages = await loadPages(sb, 'big-unit');
    expect(pages.length).toBeGreaterThanOrEqual(3);
    const rows = mapSections(pages[0] ?? '');
    expect(rows.map((r) => r.name)).toEqual(['state', 'backlog', 'knowledge', 'journal']);
    const joined = pages.map(pageBody).join('');
    const lines = joined.split('\n').slice(0, -1);
    let next = 1;
    for (const row of rows) {
      expect([row.name, row.first]).toEqual([row.name, next]);
      expect(row.last).toBeGreaterThanOrEqual(row.first);
      next = row.last + 1;
    }
    expect(next).toBe(lines.length + 1);
    for (const row of rows) {
      expect([row.name, pageLines(pages[row.from - 1] ?? '').includes(lines[row.first - 1] ?? '')]).toEqual([row.name, true]);
      expect([row.name, pageLines(pages[row.to - 1] ?? '').includes(lines[row.last - 1] ?? '')]).toEqual([row.name, true]);
    }
    const backlog = rows.find((r) => r.name === 'backlog');
    expect(backlog?.from).toBe(1);
    expect(backlog?.to).toBeGreaterThan(1);
    expect(pages[1]).toContain('[load big-unit | backlog | page 2/');
    expect(pageLines(pages[1] ?? '')[0]).toBe('@task task-two');
    for (const page of pages) expect(pageLines(page)[0]?.startsWith(' ')).toBe(false);
  });

  it('F3: the line target breaks a backlog that fits the bytes, and its pages also start on blocks', async () => {
    const sb = fresh(lineBig);
    const pages = await loadPages(sb, 'line-unit');
    expect(pages.length).toBeGreaterThanOrEqual(3);
    const rows = mapSections(pages[0] ?? '');
    const backlog = rows.find((r) => r.name === 'backlog');
    expect(backlog?.from).toBe(1);
    expect(backlog?.to).toBeGreaterThan(1);
    expect(pageLines(pages[1] ?? '')[0]).toBe('@task task-two');
    expect(pages[1]).toContain('[load line-unit | backlog | page 2/');
    for (const page of pages) expect(pageLines(page)[0]?.startsWith(' ')).toBe(false);
  });

  it('F4: a single block past both budgets renders whole on its own page, never split', async () => {
    const sb = fresh(huge);
    const pages = await loadPages(sb, 'huge-unit');
    expect(pages.length).toBe(3);
    expect(pageLines(pages[0] ?? '')).toEqual(['status: ACTIVE', 'current_anchor: A1', 'objective: "huge block unit"', 'repos: []']);
    const whole = pageLines(pages[1] ?? '');
    expect(whole[0]).toBe('@task huge-task');
    expect(whole).toHaveLength(605);
    expect(whole[603]).toBe('    huge row 599 yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy');
    expect(whole[604]).toBe('');
    expect(pageLines(pages[2] ?? '')[0]).toBe('@task small-task');
    expect(pages[2]).toContain('[load huge-unit | backlog | page 3/3 | from backlog]');
  });

  it('F5: the reference units\' sections fill the same way, one page for two small units', async () => {
    const sb = fresh(refFill);
    const pages = await loadPages(sb, 'refs', 'ref-fill-a', 'ref-fill-b');
    expect(pages).toHaveLength(1);
    expect(pages[0]).toContain('REF LOAD COMPLETE: pages 1/1');
    const rows = mapSections(pages[0] ?? '');
    expect(rows.map((r) => r.name)).toEqual(['ref ref-fill-a', 'ref ref-fill-b']);
    for (const row of rows) expect([row.name, row.from, row.to]).toEqual([row.name, 1, 1]);
    expect(pages[0]).toContain('[load refs | ref ref-fill-a | page 1/1 | from ref ref-fill-a]');
  });
});
