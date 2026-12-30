import { cpSync, existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { basename, join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { rhythmRecord, run } from '../support/unit';
import { fileKey } from '../support/keys';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { kids, walk } from './walk';

const FLOOR = 5;
// the x64 Windows row starved ctx unit record past the suite's 180 s child bound (run 48057757247,
// the docs-authoring stamp on a file this lane never touched, green on aarch64 in the same run):
// the two core-verb calls get a named 300 s budget there and the case a 360 s bound, while every
// other host keeps the 90 s POSIX bound
const WIN = process.platform === 'win32';
const VERB_TIMEOUT = WIN ? 300_000 : undefined;
const TEST_TIMEOUT = WIN ? 360_000 : undefined;
const DOCS_WORK = 'extensions/docs-discipline/docs/work.md';
const AUTHORING = 'authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose';
const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";
const HINT = (name: string): string => `stamp: pass --rhythm="${name} <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)`;

// the shipped rhythm payload: the files extensions ship for the installer to write as records
// and for migration to convert; no live rhythm is read from a file after the record step
function shipped(root: string): string[] {
  const roots = [join(root, 'base/.contexture/extensions/rhythms'), ...kids(join(root, 'extensions')).map((p) => join(p, '.contexture/extensions/rhythms'))];
  const files = roots.flatMap((dir) => walk(dir)).filter((f) => f.endsWith('.md'));
  return existsSync(join(root, DOCS_WORK)) ? [...files, join(root, DOCS_WORK)] : files;
}

const lines = (out: string): string[] => out.replace(/\n$/, '').split('\n').filter(Boolean);
const DEBUG = readFileSync(join(ROOT, 'extensions/starter-rhythms/.contexture/extensions/rhythms/debug.md'), 'utf8');

describe.concurrent('the rhythm grammar census over every shipped rhythm, by the one rule ctx rhythm write runs', () => {
  const files = shipped(ROOT);

  it('[modules-r-6l2ti] the scan walks the base and every plugin rhythm root by directory, the docs work copy beside them, above its floor', () => {
    expect(files.length).toBeGreaterThanOrEqual(FLOOR);
    expect(files.map((f) => fileKey(relative(ROOT, f)))).toContain(DOCS_WORK);
  });

  it('[modules-r-6l2ti] a scan with a walk root renamed away falls under the floor and reads red', () => {
    const copy = sandbox('rhythm-grammar-empty');
    for (const file of files) {
      const rel = fileKey(relative(ROOT, file));
      mkdirSync(join(copy, rel, '..'), { recursive: true });
      cpSync(file, join(copy, rel));
    }
    expect(shipped(copy).length).toBe(files.length);
    renameSync(join(copy, 'extensions'), join(copy, 'extensions.away'));
    expect(shipped(copy).length).toBeLessThan(FLOOR);
  });

  it.each(shipped(ROOT).map((f) => [fileKey(relative(ROOT, f)), f]))('[modules-r-6l2ti] %s writes as a workspace rhythm record, lists by its file name, and shows with the generated stamp hint line', async (_rel, file) => {
    const name = basename(file, '.md');
    const body = readFileSync(file, 'utf8');
    const sb = stage('posix', 'rhythm-grammar-record');
    const wrote = await run(sb, ['rhythm', 'write', name], { input: body });
    expect([wrote.code, wrote.stderr]).toEqual([0, '']);
    const r = await ctx(sb, 'rhythm', 'list');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(lines(r.stdout)).toContainEqual(expect.stringMatching(new RegExp(`^${name} \\| workspace \\| use when: `)));
    expect(lines(r.stdout)).toContainEqual(AUTHORING);
    const shown = await run(sb, ['rhythm', 'show', name]);
    expect([shown.code, shown.stderr]).toEqual([0, '']);
    expect(shown.stdout).toBe(`${body}${body.endsWith('\n') ? '' : '\n'}${HINT(name)}\n`);
  });

  it.each([
    ['a missing use when line', DEBUG.replace(/^ {2}use when:.*\n/m, ''), 'the text is no rhythm, no use when line; write @rhythm debug at column 0 with use when, activation, and numbered steps (stdin)'],
    ['an activation outside propose and auto', DEBUG.replace('activation: propose', 'activation: banana'), 'the text is no rhythm, the activation reads not as propose or auto: banana; write @rhythm debug at column 0 with use when, activation, and numbered steps (stdin)'],
    ['an @rhythm name that is not the file name', DEBUG.replace('@rhythm debug', '@rhythm other'), 'the header names other, not debug; write one rhythm under its own name (stdin)'],
    ['a step numbering gap', DEBUG.replace(/^ {2}2\. TRACE:.*\n/m, ''), 'the text is no rhythm, line 5: step 3 is out of order; write @rhythm debug at column 0 with use when, activation, and numbered steps (stdin)'],
    ['a gate outside the stamp grammar', DEBUG.replace('2. TRACE:', '2. TRACE & TRACK:'), 'the text is no rhythm, line 5: the gate TRACE & TRACK is not an upper case gate name; write @rhythm debug at column 0 with use when, activation, and numbered steps (stdin)'],
  ])('[modules-r-6l2ti] a planted %s is refused by rhythm write and lands no record', async (_label, body, defect) => {
    expect(body).not.toBe(DEBUG);
    const sb = stage('posix', 'rhythm-grammar-plant');
    const r = await run(sb, ['rhythm', 'write', 'debug'], { input: body });
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', `refused: rhythm write: ${defect}\n`]);
    const list = await ctx(sb, 'rhythm', 'list');
    expect(list.code).toBe(0);
    expect(list.stdout).not.toMatch(/^debug /m);
  });

  it('[modules-r-6l2ti] an empty sandbox lists the compiled builtin authoring alone and shows it in show layout with the generated hint line', async () => {
    const sb = stage('posix', 'rhythm-grammar-builtin');
    const r = await ctx(sb, 'rhythm', 'list');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(lines(r.stdout)).toEqual([AUTHORING, SELECT]);
    const shown = await run(sb, ['rhythm', 'show', 'authoring']);
    expect([shown.code, shown.stderr]).toEqual([0, '']);
    expect(shown.stdout.startsWith('@rhythm authoring\n')).toBe(true);
    expect(shown.stdout.endsWith(`\n${HINT('authoring')}\n`)).toBe(true);
  });

  it('[modules-r-6l2ti] extension and workspace records shadow in order, workspace show includes the hint line, and remove marks the workspace copy out of use', async () => {
    const sb = stage('posix', 'rhythm-grammar-shadow');
    const dir = join(sb, '.contexture/rhythms/suite');
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, 'probe.md'), rhythmRecord('probe', 'the extension probe rhythm', [['EXT', 'the extension gate']]));
    const ext = await ctx(sb, 'rhythm', 'list');
    expect([ext.code, ext.stderr]).toEqual([0, '']);
    expect(lines(ext.stdout)).toContain('probe | extension | use when: the extension probe rhythm | activation: propose');
    const workspace = ['@rhythm probe', '  use when: the workspace probe rhythm', '  activation: auto', '  1. GO: go', ''].join('\n');
    const wrote = await run(sb, ['rhythm', 'write', 'probe'], { input: workspace });
    expect([wrote.code, wrote.stderr]).toEqual([0, '']);
    const shadowed = await ctx(sb, 'rhythm', 'list');
    expect([shadowed.code, shadowed.stderr]).toEqual([0, '']);
    expect(lines(shadowed.stdout)).toContain('probe | workspace, shadows the extension copy | use when: the workspace probe rhythm | activation: auto');
    const removed = await run(sb, ['rhythm', 'remove', 'probe']);
    expect([removed.code, removed.stderr]).toEqual([0, '']);
    const back = await ctx(sb, 'rhythm', 'list');
    expect([back.code, back.stderr]).toEqual([0, '']);
    expect(lines(back.stdout)).toContain('probe | extension | use when: the extension probe rhythm | activation: propose');
  });

  const SHIPPED_FOUR = [
    ['starter-rhythms work', 'extensions/starter-rhythms/.contexture/extensions/rhythms/work.md'],
    ['starter-rhythms debug', 'extensions/starter-rhythms/.contexture/extensions/rhythms/debug.md'],
    ['docs-discipline docs-drift', 'extensions/docs-discipline/.contexture/extensions/rhythms/docs-drift.md'],
    ['docs-discipline docs-authoring', 'extensions/docs-discipline/.contexture/extensions/rhythms/docs-authoring.md'],
  ] as const;

  it.each(SHIPPED_FOUR)('[modules-r-6l2ti] the shipped rhythm %s ends at SETTLE with an artifact outcome the contract closes', (_label, rel) => {
    const body = readFileSync(join(ROOT, rel), 'utf8');
    const steps = body.split('\n').filter((l) => /^ {2}\d+\. /.test(l));
    expect(steps.length).toBeGreaterThan(0);
    const last = steps[steps.length - 1]!;
    expect(last).toMatch(/^ {2}\d+\. SETTLE: .+/);
    expect(last).toContain('ctx unit check');
  });

  it('[modules-r-6l2ti, the-record-r-ep8la] docs-authoring step 10 reads TRACE+ACCUMULATE and a stamp of it records rc 0', async () => {
    const authoring = readFileSync(join(ROOT, 'extensions/docs-discipline/.contexture/extensions/rhythms/docs-authoring.md'), 'utf8');
    expect(authoring.split('\n').filter((l) => l.startsWith('  10. '))).toEqual([expect.stringMatching(/^ {2}10\. TRACE\+ACCUMULATE: /)]);
    const sb = stage('posix', 'rhythm-grammar-stamp');
    const wrote = await run(sb, ['rhythm', 'write', 'docs-authoring'], { input: authoring });
    expect([wrote.code, wrote.stderr]).toEqual([0, '']);
    expect((await run(sb, ['unit', 'bootstrap', 'da-unit', 'the docs authoring stamp'], { timeout: VERB_TIMEOUT })).code).toBe(0);
    const r = await run(sb, ['unit', 'record', 'da-unit', '--what=probe', '--rhythm=docs-authoring 10 TRACE+ACCUMULATE'], { timeout: VERB_TIMEOUT });
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('rhythm: docs-authoring at 10 TRACE+ACCUMULATE; next gate: 11 SETTLE: findings the authoring taught are settled or replaced (ctx unit finding settle, ctx unit finding replace), notes no longer in front are let go (ctx unit note let-go), and ctx docs gate and ctx unit check <unit> read clean');
  }, TEST_TIMEOUT);
});
