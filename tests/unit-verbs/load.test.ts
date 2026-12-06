import { createHash } from 'node:crypto';
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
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

const WHOLE = /^unit-load ([^ ]+) whole: (\d+) lines, (\d+) bytes, sha256 ([0-9a-f]{64})\n/;

function wholePiece(out: string, slug: string): string {
  const m = WHOLE.exec(out);
  if (!m || m[1] !== slug) throw new Error(`no whole header for ${slug}`);
  const legend = `legend: ~/ stands for unit#${slug}/ (ctx unit get prints the full address)\n\n`;
  if (!out.slice(m[0].length).startsWith(legend)) throw new Error('no legend and blank line');
  return out.slice(m[0].length + legend.length);
}

// the paged output of the fixed golden record, recorded from the binary before the whole form
const PAGED_GOLDEN = [
  "LOAD INCOMPLETE (page 1 of 4): keep calling until a page reads complete; do not start work from a partial record\nunit-load golden-unit: 21 lines, 4 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 2\n  knowledge: lines 14-16 | page 3\n  journal: lines 17-21 | page 4\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | state | page 1/4 | from state]\nstatus: ACTIVE\ncurrent_anchor: A1\nobjective: \"golden objective\"\nrepos: []\nkeep reading: ctx unit load golden-unit 2 (3 pages remain)\n",
  "LOAD INCOMPLETE (page 2 of 4): keep calling until a page reads complete; do not start work from a partial record\nunit-load golden-unit: 21 lines, 4 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 2\n  knowledge: lines 14-16 | page 3\n  journal: lines 17-21 | page 4\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | backlog | page 2/4 | from backlog]\n@task first-task\n  STATUS: TODO\n  OBJECTIVE: \"first objective\"\n  DESCRIPTION ::\n    first body\n  ACCEPTANCE CRITERIA ::\n    first criterion\n  IMPLEMENTATION DETAILS ::\n    first detail\nkeep reading: ctx unit load golden-unit 3 (2 pages remain)\n",
  "LOAD INCOMPLETE (page 3 of 4): keep calling until a page reads complete; do not start work from a partial record\nunit-load golden-unit: 21 lines, 4 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 2\n  knowledge: lines 14-16 | page 3\n  journal: lines 17-21 | page 4\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | knowledge | page 3/4 | from knowledge]\n@finding FIRST_FINDING\n  SUMMARY ::\n    a first finding\nkeep reading: ctx unit load golden-unit 4 (1 pages remain)\n",
  "LOAD COMPLETE: pages 4/4; stamp the new period: ctx unit stamp golden-unit\nunit-load golden-unit: 21 lines, 4 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 2\n  knowledge: lines 14-16 | page 3\n  journal: lines 17-21 | page 4\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | journal | page 4/4 | from journal]\nboard golden-unit: 0 live entries, 1 open task\n\nOPEN TASKS\n  first-task\nthe entries say what happened; these say what remains\nload complete: pages 4/4\n",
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
    }, 'posix', 'load-whole');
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
    for (const [word, slug] of [['first', 'page-one'], ['second', 'page-two']]) {
      const what = Array.from({ length: 3000 }, (_, i) => `${word}-page-word-${i} `).join('');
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

  it('W1 [the-record-r-agqjp]: the whole form prints its header, the legend, one blank line, then the piece, and N, B, and H cover the piece alone', async () => {
    const sb = fresh(golden);
    const r = await unit(sb, 'load', 'golden-unit', '--whole');
    expect(r.code).toBe(0);
    const m = WHOLE.exec(r.stdout);
    expect(m).not.toBeNull();
    const n = Number(m![2]);
    const b = Number(m![3]);
    const h = m![4];
    const piece = wholePiece(r.stdout, 'golden-unit');
    expect(piece.endsWith('\n')).toBe(true);
    expect(piece.split('\n').length - 1).toBe(n);
    expect(Buffer.byteLength(piece)).toBe(b);
    expect(createHash('sha256').update(piece).digest('hex')).toBe(h);
    expect(h).toMatch(/^[0-9a-f]{64}$/);
  });

  it('W2 [the-record-r-agqjp]: the piece is every page body joined in page order, and two runs give the same bytes, size, and hash', async () => {
    const sb = fresh(golden);
    const joined = (await loadPages(sb, 'golden-unit')).map(pageBody).join('');
    const first = await unit(sb, 'load', 'golden-unit', '--whole');
    const second = await unit(sb, 'load', 'golden-unit', '--whole');
    expect([first.code, second.code]).toEqual([0, 0]);
    expect(wholePiece(first.stdout, 'golden-unit')).toBe(joined);
    expect(second.stdout).toBe(first.stdout);
    const m = WHOLE.exec(first.stdout)!;
    expect(Number(m[2])).toBe(joined.split('\n').length - 1);
    expect(Number(m[3])).toBe(Buffer.byteLength(joined));
  });

  it('W3 [the-record-r-agqjp]: the whole form includes the ref units read-only, as the pages compose them', async () => {
    const sb = fresh(refs);
    expect((await unit(sb, 'refs', 'ref-unit', 'ref-src')).code).toBe(0);
    const joined = (await loadPages(sb, 'ref-unit')).map(pageBody).join('');
    const r = await unit(sb, 'load', 'ref-unit', '--whole');
    expect(r.code).toBe(0);
    const piece = wholePiece(r.stdout, 'ref-unit');
    expect(piece).toBe(joined);
    expect(piece).toContain('# === REF UNIT: ref-src (READ-ONLY) ===');
    expect(piece).toContain('# --- ref knowledge ---');
    expect(piece).toContain('# --- ref live journal ---');
  });

  it('W4 [the-record-r14]: a missing artifact warns on stderr after the piece and prints its placeholder inside it', async () => {
    const sb = fresh(golden);
    for (const artifact of ['backlog', 'knowledge', 'journal']) rmSync(artifactPath(sb, 'golden-unit', artifact));
    const r = await unit(sb, 'load', 'golden-unit', '--whole');
    expect(r.code).toBe(0);
    expect(r.stderr).toMatch(/^WARNING: missing backlog: unit golden-unit$/m);
    expect(r.stderr).toMatch(/^WARNING: missing knowledge: unit golden-unit$/m);
    expect(r.stderr).toMatch(/^WARNING: missing journal: unit golden-unit$/m);
    const piece = wholePiece(r.stdout, 'golden-unit');
    expect(piece).toContain('(no backlog yet)');
    expect(piece).toContain('(no knowledge yet)');
    expect(piece).toContain('(no journal yet)');
    const m = WHOLE.exec(r.stdout)!;
    expect(Number(m[2])).toBe(piece.split('\n').length - 1);
    expect(Number(m[3])).toBe(Buffer.byteLength(piece));
    expect(createHash('sha256').update(piece).digest('hex')).toBe(m[4]);
  });

  it('W5 [the-record-r-agqjp]: every --whole misuse refuses rc 1 with empty stdout and its one stderr line', async () => {
    const sb = fresh(golden);
    const alone = 'unit load: error: --whole takes the unit alone: ctx unit load <unit> --whole (ERR_INVALID_ARGUMENT)\n';
    const cases: [string, string[], string][] = [
      ['a page', ['golden-unit', '--whole', '2'], alone],
      ['the refs form', ['refs', 'ref-src', '--whole'], alone],
      ['the refs form with no refs', ['refs', '--whole'], alone],
      ['an extra argument', ['golden-unit', '--whole', 'ref-src'], alone],
      ['--whole=1', ['golden-unit', '--whole=1'], "unit load: error: unknown option '--whole=1' (ERR_INVALID_ARGUMENT)\n"],
      ['an unknown flag', ['golden-unit', '--full'], "unit load: error: unknown option '--full' (ERR_INVALID_ARGUMENT)\n"],
      ['a leading --whole=1', ['--whole=1'], "unit load: error: unknown option '--whole=1' (ERR_INVALID_ARGUMENT)\n"],
      ['a leading unknown flag', ['--full', 'golden-unit'], "unit load: error: unknown option '--full' (ERR_INVALID_ARGUMENT)\n"],
      ['a missing unit', ['nosuch', '--whole'], 'ERROR: missing state: unit nosuch\n'],
    ];
    for (const [why, argv, err] of cases) {
      const r = await unit(sb, 'load', ...argv);
      expect([why, r.code, r.stdout, r.stderr]).toEqual([why, 1, '', err]);
    }
  });

  it('W6 [the-record-r-agqjp]: the paged form is byte for byte what it was before the whole form', async () => {
    const sb = fresh(golden);
    expect(await loadPages(sb, 'golden-unit')).toEqual(PAGED_GOLDEN);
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

  it('T5 [the-record-r-agqjp]: the whole body equals the pages and carries the finished-task line and footer', async () => {
    const sb = fresh(finished);
    const joined = (await loadPages(sb, 'done-unit')).map(pageBody).join('');
    const r = await unit(sb, 'load', 'done-unit', '--whole');
    expect(r.code).toBe(0);
    const piece = wholePiece(r.stdout, 'done-unit');
    expect(piece).toBe(joined);
    expect(piece).toContain('  [DONE] shipped-one: the shipped task objective');
    expect(piece).toContain('  read a finished task whole: ctx unit task show done-unit <slug>');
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

// the load's page bodies joined, the same bytes the whole form prints
async function loadBody(sb: string, ...form: string[]): Promise<string> {
  return (await loadPages(sb, ...form)).map(pageBody).join('');
}

const CONFIG = (sb: string): string => join(sb, '.contexture/config');

function setReceipts(sb: string, line: string | null): void {
  writeFileSync(CONFIG(sb), line === null ? 'record.format: 1\n' : `record.format: 1\n${line}\n`);
}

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
          '@entry 2026-09-27-newest-completed',
          '  ANCHOR: A1',
          '  WHAT: "backlog/newest-task: DONE (the newest evidence)"',
          '  THREAD: none',
          '',
        ].join('\n'),
      );
    }, 'posix', 'load-receipts-anchor-edges');
  });

  it('R1 [the-record-r8]: five live completion receipts load with the newest three whole and the older two as one line with the footer', async () => {
    const sb = fresh(receipts);
    const body = await loadBody(sb, 'receipt-unit');
    expect(body.match(/^@entry /gm)).toHaveLength(3);
    expect(body).toContain('WHAT: "backlog/task-three: DONE (evidence three)"');
    expect(body).toContain('WHAT: "backlog/task-four: DONE (evidence four)"');
    expect(body).toContain('WHAT: "backlog/task-five: DONE (evidence five)"');
    expect(body.match(/^  \[A1\] \S+-task-one-completed: backlog\/task-one: DONE \(evidence one\)$/gm)).toHaveLength(1);
    expect(body.match(/^  \[A1\] \S+-task-two-completed: backlog\/task-two: DONE \(evidence two\)$/gm)).toHaveLength(1);
    expect(body).toContain(': backlog/task-two: DONE (evidence two)\n\n@entry ');
    expect(body).not.toContain('WHAT: "backlog/task-one: DONE (evidence one)"');
    expect(body).not.toContain('WHAT: "backlog/task-two: DONE (evidence two)"');
    expect(body).toContain('WHAT: "backlog/task-five: DONE (evidence five)"\n  THREAD: none\n  read an older completion receipt whole:');
    expect(body.match(/  read an older completion receipt whole: ctx unit entry show receipt-unit <slug>/g)).toHaveLength(1);
  });

  it('R2 [the-record-r8]: a reopened and recompleted task groups by the WHAT, its older receipts compact and the third whole under its exact generated slug', async () => {
    const sb = fresh(repeated);
    const body = await loadBody(sb, 'repeat-unit');
    const first = /^  \[A1\] (\S+): backlog\/repeat: DONE \(the first evidence\)$/m.exec(body)?.[1] ?? '';
    expect(first).not.toBe('');
    const date = first.replace(/-repeat-completed$/, '');
    expect(first).toBe(`${date}-repeat-completed`);
    expect(body).toContain(`  [A1] ${date}-repeat-completed: backlog/repeat: DONE (the first evidence)\n`);
    expect(body).toContain(`  [A1] ${date}-repeat-completed-1: backlog/repeat: DONE (the second evidence)\n`);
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

  it('R3 [the-record-r8]: unit.receipts 1 keeps one whole, 0 keeps none, and an absent key returns to 3', async () => {
    const sb = fresh(receipts);
    setReceipts(sb, 'unit.receipts: 1');
    let body = await loadBody(sb, 'receipt-unit');
    expect(body.match(/^@entry /gm)).toHaveLength(1);
    expect(body).toContain('WHAT: "backlog/task-five: DONE (evidence five)"');
    expect(body.match(/^  \[A1\] \S+: backlog\/task-/gm)).toHaveLength(4);
    setReceipts(sb, 'unit.receipts: 0');
    body = await loadBody(sb, 'receipt-unit');
    expect(body).not.toMatch(/^@entry /m);
    expect(body.match(/^  \[A1\] \S+: backlog\/task-/gm)).toHaveLength(5);
    setReceipts(sb, 'unit.receipts:');
    body = await loadBody(sb, 'receipt-unit');
    expect(body.match(/^@entry /gm)).toHaveLength(3);
    expect(body.match(/^  \[A1\] \S+: backlog\/task-/gm)).toHaveLength(2);
    setReceipts(sb, null);
    body = await loadBody(sb, 'receipt-unit');
    expect(body.match(/^@entry /gm)).toHaveLength(3);
    expect(body.match(/^  \[A1\] \S+: backlog\/task-/gm)).toHaveLength(2);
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
    expect(body.match(/^  \[A1\] \S+-task-two-completed: backlog\/task-two: DONE \(evidence two\)$/gm)).toHaveLength(1);
    expect(body.match(/^  \[A1\] /gm)).toHaveLength(1);
    expect(body).toMatch(/^  CLOSES: \S+-task-one-completed \(discarded: the later evidence stands\)$/m);
    expect(body.match(/  read an older completion receipt whole: ctx unit entry show closed-unit <slug>/g)).toHaveLength(1);
    expect(body).toContain('the first receipt is closed');
  });

  it('R5 [the-record-r-agqjp]: the whole body equals the pages and carries the receipt line and footer', async () => {
    const sb = fresh(receipts);
    const joined = await loadBody(sb, 'receipt-unit');
    const r = await unit(sb, 'load', 'receipt-unit', '--whole');
    expect(r.code).toBe(0);
    const piece = wholePiece(r.stdout, 'receipt-unit');
    expect(piece).toBe(joined);
    expect(piece).toContain('  read an older completion receipt whole: ctx unit entry show receipt-unit <slug>');
    expect(piece.match(/^  \[A1\] \S+: backlog\//gm)).toHaveLength(2);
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
    setReceipts(sb, 'unit.receipts: 1');
    const body = await loadBody(sb, 'anchor-edge-unit');
    expect(body).toContain(
      '  [] 2026-09-27-legacy-receipt: backlog/legacy-task: DONE (the legacy evidence)\n  [A1] 2026-09-27-before-completed: backlog/before-task: DONE (the before evidence)\n\n@entry 2026-09-27-newest-completed\n  ANCHOR: A1\n  WHAT: "backlog/newest-task: DONE (the newest evidence)"\n  THREAD: none\n',
    );
    expect(body).not.toContain('ANCHOR: A2');
    expect(body).not.toContain('@anchor A2 2026-09-27');
    expect(body.match(/read an older completion receipt whole: ctx unit entry show anchor-edge-unit <slug>/g)).toHaveLength(1);
  });

  it('C1 [the-record-r8]: a plain bad unit.receipts refuses rc 1 with its line before the record is read', async () => {
    const sb = fresh(receipts);
    for (const [value, unitArg] of [['abc', 'nosuch'], ['-1', 'receipt-unit']] as const) {
      setReceipts(sb, `unit.receipts: ${value}`);
      const r = await unit(sb, 'load', unitArg);
      expect([value, r.code, r.stdout, r.stderr]).toEqual([value, 1, '', `unit load: error: unit.receipts takes a whole number: '${value}' (ERR_INVALID_ARGUMENT)\n`]);
    }
  });

  it('C2 [the-record-r8]: a malformed quoted value prints the reader line rc 2 with empty stdout', async () => {
    const sb = fresh(receipts);
    setReceipts(sb, 'unit.receipts: "open');
    const r = await unit(sb, 'load', 'receipt-unit');
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', "config: error: malformed quoted value for key 'unit.receipts' at line 2 (ERR_INVALID_ARGUMENT)\n"]);
  });

  it('C3 [the-record-r8]: an unreadable configuration planted as a NUL byte or invalid UTF-8 refuses rc 2 with the reader line', async () => {
    const sb = fresh(receipts);
    for (const bytes of [Buffer.from('record.format: 1\nunit.receipts: 2\0\n'), Buffer.from([...Buffer.from('record.format: 1\nunit.receipts: '), 0xff, 0x0a])]) {
      writeFileSync(CONFIG(sb), bytes);
      const r = await unit(sb, 'load', 'receipt-unit');
      expect([r.code, r.stdout]).toEqual([2, '']);
      expect(r.stderr).toMatch(/^ctx: cannot read the workspace configuration at .*; fix its permissions or contents \(ERR_STORAGE_READ\)\n$/);
    }
  });
});
