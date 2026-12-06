import { createHash } from 'node:crypto';
import { readFileSync, rmSync } from 'node:fs';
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
  const tail = lines.findIndex((l, i) => i > head && (l.startsWith('keep reading: ctx unit load ') || /^load complete: pages \d+\/\d+$/.test(l)));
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

describe.concurrent('ctx unit load: paging, the refs form, and the warnings', () => {
  let refs: string;
  let golden: string;
  beforeAll(async () => {
    refs = await seed(async (sb) => {
      await seedUnit(sb, 'ref-src', 'reference source unit');
      await seedUnit(sb, 'ref-unit', 'reference reader unit');
    }, 'posix', 'load-refs');
    golden = await seed(async (sb) => {
      for (const [artifact, text] of Object.entries(GOLDEN)) plantArtifact(sb, 'golden-unit', artifact, text);
    }, 'posix', 'load-whole');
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
});
