import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Run } from '@support/exec';
import { unit } from '@support/unit';
import { CONVENTIONS_LINE, docs, MODULE, placeDist, putDocs, stageSeed } from '../support/corpus';
import { plantUnitDeclarations } from '../../../../tests/unit-verbs/records-inputs';

// one format 2 record workspace per case group: the docs corpus and module are installed, the
// record format is 2, and the unit namespace holds its declaration records so the record commands
// run instead of the old document path
async function recordSeed(label: string, build: (sb: string) => Promise<void> = async () => undefined): Promise<string> {
  return stageSeed('posix', label, async (sb) => {
    writeFileSync(join(sb, '.contexture/config'), 'record.format: 2\n');
    plantUnitDeclarations(sb);
    await putDocs(sb, 'posix', probeDocs());
    await build(sb);
  });
}

// four docs whose only match comes from one scope field: objective, refs, description, details
function probeDocs(): Record<string, string> {
  const doc = (slug: string, keyword: string) =>
    `@doc capability ${slug}\n  repo: px\n  description: "${slug} description"\n  keywords: [${keyword}]\n\n@responsibilities\n  - "Owns ${slug}"\n`;
  return {
    'px/objdoc': doc('objdoc', 'alphagoad'),
    'px/refdoc': doc('refdoc', 'betarefs'),
    'px/descdoc': doc('descdoc', 'gammadesc'),
    'px/detdoc': doc('detdoc', 'deltadetail'),
  };
}

async function okUnit(sb: string, ...args: string[]): Promise<string> {
  const r = await unit(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
}

const lastPage = async (sb: string, slug: string): Promise<{ earlier: Run[]; last: Run }> => {
  const earlier: Run[] = [];
  for (let page = 1; page <= 30; page++) {
    const r = await unit(sb, 'load', slug, String(page));
    if (r.code !== 0) throw new Error(`load page ${page}: ${r.stderr}`);
    if (r.stdout.includes('load complete:')) return { earlier, last: r };
    earlier.push(r);
  }
  throw new Error('the load did not reach its last page');
};

describe('the docs nudge on a format 2 record workspace', { concurrent: false }, () => {
  let ws: string;
  const fields = [
    ['objunit', 'objscope', 'px/objdoc', 'alphagoad'],
    ['refunit', 'refscope', 'px/refdoc', 'betarefs'],
    ['descunit', 'descscope', 'px/descdoc', 'gammadesc'],
    ['detailunit', 'detailscope', 'px/detdoc', 'deltadetail'],
  ] as const;

  beforeAll(async () => {
    placeDist();
    ws = await recordSeed('record-nudge-fields', async (sb) => {
      for (const [slug] of fields) await okUnit(sb, 'begin', slug, `--objective=Unit ${slug}`);
      // objective field
      await okUnit(sb, 'scope', 'begin', 'objunit', 'objscope', '--objective=alphagoad');
      // refs field: a valid reference to a waiting scope whose slug carries the keyword
      await okUnit(sb, 'scope', 'begin', 'refunit', 'betarefs', '--objective=qqq zzz', '--later', '--part-of=none');
      await okUnit(sb, 'scope', 'begin', 'refunit', 'refscope', '--objective=qqq zzz', '--ref=unit#refunit/scope/betarefs');
      // description field
      await okUnit(sb, 'scope', 'begin', 'descunit', 'descscope', '--objective=qqq zzz');
      await okUnit(sb, 'scope', 'update', 'descunit', 'descscope', '--part=description', '--set=gammadesc', '--changed=the description case');
      // details field
      await okUnit(sb, 'scope', 'begin', 'detailunit', 'detailscope', '--objective=qqq zzz');
      await okUnit(sb, 'scope', 'update', 'detailunit', 'detailscope', '--part=details', '--set=deltadetail', '--changed=the details case');
      // a unit with no scope in hand
      await okUnit(sb, 'begin', 'idleunit', '--objective=Idle unit');
      await okUnit(sb, 'scope', 'begin', 'idleunit', 'idlescope', '--objective=qqq zzz', '--later', '--part-of=none');
    });
  });

  it('the kept JSON reads answer the record data through task list --status=progress --json and get --json', async () => {
    for (const [slug, scope, , token] of fields) {
      const list = await unit(ws, 'task', 'list', slug, '--status=progress', '--json');
      expect([list.code, list.stderr]).toEqual([0, '']);
      const listed = JSON.parse(list.stdout) as { unit: string; scopes: { slug: string; objective: string; status: string; refs: string[]; description: string; details: string }[] };
      expect(listed.unit).toBe(slug);
      expect(listed.scopes.map((s) => s.slug)).toEqual([scope]);
      const item = listed.scopes[0];
      expect(item?.status).toBe('in_hand');
      expect(item?.objective).toBe(token === 'alphagoad' ? 'alphagoad' : 'qqq zzz');
      expect(item?.refs).toEqual(token === 'betarefs' ? ['unit#refunit/scope/betarefs'] : []);
      expect(item?.description).toBe(token === 'gammadesc' ? 'gammadesc' : '');
      expect(item?.details).toBe(token === 'deltadetail' ? 'deltadetail' : '');
      const got = await unit(ws, 'get', `${slug}/task/${scope}`, '--json');
      expect([got.code, got.stderr]).toEqual([0, '']);
      const value = JSON.parse(got.stdout) as { address: string; name: string; objective: string; status: string; description?: string; details?: string; ref?: string[] };
      expect(value.address).toBe(`unit#${slug}/scope/${scope}`);
      expect(value.name).toBe(scope);
      expect(value.objective).toBe(token === 'alphagoad' ? 'alphagoad' : 'qqq zzz');
      expect(value.ref ?? []).toEqual(token === 'betarefs' ? ['unit#refunit/scope/betarefs'] : []);
      expect(value.description ?? '').toBe(token === 'gammadesc' ? 'gammadesc' : '');
      expect(value.details ?? '').toBe(token === 'deltadetail' ? 'deltadetail' : '');
    }
  });

  it('the nudge finds every scope field as JSON data and matches the doc owning each keyword', async () => {
    for (const [slug, scope, doc] of fields) {
      const r = await docs(ws, ['nudge', slug]);
      expect([r.code, r.stderr]).toEqual([0, '']);
      expect(r.stdout).toContain(CONVENTIONS_LINE);
      expect(r.stdout).toContain(`[CONTEXT NUDGE: Scope '${scope}']`);
      expect(r.stdout).toContain(`Matched Docs: ${doc}\n`);
      for (const [, , other] of fields) {
        if (other !== doc) expect(r.stdout).not.toContain(`Matched Docs: ${other}`);
      }
    }
  });

  it('the nudge prints nothing when no scope is in hand', async () => {
    const r = await docs(ws, ['nudge', 'idleunit']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
  });

  it('scope-in-hand fires the nudge on begin in hand and turn-to, not on a waiting begin, and load-end fires it on the last page', async () => {
    const hook = await recordSeed('record-nudge-hooks');
    await okUnit(hook, 'begin', 'hookunit', '--objective=Hook unit');
    const waiting = await unit(hook, 'scope', 'begin', 'hookunit', 'late', '--objective=qqq zzz', '--later', '--part-of=none');
    expect([waiting.code, waiting.stderr]).toEqual([0, '']);
    expect(waiting.stdout).not.toContain('[CONTEXT NUDGE');
    const begun = await unit(hook, 'scope', 'begin', 'hookunit', 'inhand', '--objective=qqq zzz');
    expect([begun.code, begun.stderr]).toEqual([0, '']);
    expect(begun.stdout).toContain("[CONTEXT NUDGE: Scope 'inhand']");
    expect(begun.stdout).not.toContain("[CONTEXT NUDGE: Scope 'late']");
    const turned = await unit(hook, 'scope', 'turn-to', 'hookunit', 'late');
    expect([turned.code, turned.stderr]).toEqual([0, '']);
    expect(turned.stdout).toContain("[CONTEXT NUDGE: Scope 'late']");
    expect(turned.stdout).not.toContain("[CONTEXT NUDGE: Scope 'inhand']");
    const { earlier, last } = await lastPage(hook, 'hookunit');
    for (const r of earlier) expect(r.stdout).not.toContain('[CONTEXT NUDGE');
    expect(last.stdout).toContain("[CONTEXT NUDGE: Scope 'inhand']");
    expect(last.stdout).toContain("[CONTEXT NUDGE: Scope 'late']");
    // no task-landing binding: the docs module binds scope-in-hand and load-end alone among the
    // unit points (plus install, uninstall, upgrade), and a note add fires no nudge
    const manifest = readFileSync(join(MODULE, 'module'), 'utf8');
    expect(manifest).toContain('# hook: scope-in-hand ');
    expect(manifest).toContain('# hook: load-end ');
    expect(manifest).not.toContain('task-landing');
    const note = await unit(hook, 'note', 'add', 'hookunit', '--what=no nudge on a note');
    expect([note.code, note.stderr]).toEqual([0, '']);
    expect(note.stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('load-end prints no nudge when no scope is in hand', async () => {
    const idle = await recordSeed('record-nudge-idle');
    await okUnit(idle, 'begin', 'idleunit', '--objective=Idle unit');
    await okUnit(idle, 'scope', 'begin', 'idleunit', 'idlescope', '--objective=qqq zzz', '--later', '--part-of=none');
    const { earlier, last } = await lastPage(idle, 'idleunit');
    for (const r of [...earlier, last]) expect(r.stdout).not.toContain('[CONTEXT NUDGE');
  });
});
