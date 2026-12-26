import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { leaks } from '../support/drawer';
import { ROOT } from '../support/root';
import { count, DOCS_MOD } from '../support/laws';

const DOCS_LAWS = join(DOCS_MOD, 'laws');
const LANE_LAWS = join(ROOT, 'base/.contexture/modules/lane/laws');
const UNIT_LAWS = join(ROOT, 'base/.contexture/modules/unit/laws');

function lawSlugs(text: string): string[] {
  const out: string[] = [];
  let on = false;
  for (const line of text.split('\n')) {
    if (line.startsWith('@')) {
      on = line === '@laws' || line === '@append @laws';
      continue;
    }
    const m = /^ {2}([A-Za-z0-9][A-Za-z0-9_-]*):/.exec(line);
    if (on && m) out.push(m[1]!);
  }
  return out;
}

describe.concurrent('the module law fragments', () => {
  it('[modules-r12, plugins-r2] keeps the eleven docs laws and the layout, boot, and close clauses in the docs module, the conventions read as the workspace\'s own rules when it keeps one, the new laws path free', () => {
    expect(existsSync(DOCS_LAWS)).toBe(true);
    const text = readFileSync(DOCS_LAWS, 'utf8');
    expect(lawSlugs(text)).toEqual(['docs-first', 'docs-are-code', 'git-dependency', 'corpus-untracked', 'corpus-reconcile', 'gap', 'harness-free', 'docs-audience-separation', 'greppable-evidence', 'fixed-pitfalls', 'section-refs']);
    expect(count(text, /^@append @/)).toBe(4);
    expect(text).toMatch(/^@append @layout$/m);
    expect(text).toContain("the workspace's own rules when it keeps one, read through ctx docs query workspace conventions");
    expect(text).toContain("the general-level docs (the workspace's own conventions when it keeps one, the repo's overview");
    expect(text).toContain("then the general-level docs: the workspace's own conventions when it keeps one and the entering repo's");
    expect(text).not.toContain('(workspace conventions, the repo');
    expect(text).not.toContain('the workspace conventions and the entering');
    expect(text).not.toContain('extensions/modules/docs/README.md');
    expect(text).toMatch(/^@append @boot$/m);
    expect(text).toContain('ctx docs query --index');
    expect(text).toMatch(/^@append @close$/m);
    expect(text).toContain('ctx docs gate');
    expect(text).toContain('a guide edit reconciles the corpus docs that claim it in the same change');
    for (const slug of ['greppable-evidence', 'fixed-pitfalls', 'section-refs']) {
      const law = text.split('\n').filter((l) => l.startsWith(`  ${slug}: `));
      expect(law).toHaveLength(1);
      expect(leaks(law[0]!), `${slug} names no record storage path`).toBe(false);
      expect(law[0]).not.toMatch(/ - |—|–|\.contexture\/|docs\/workspace/);
    }
  });

  it('[modules-r12] keeps the lane subagent clauses in the lane module', () => {
    const text = readFileSync(LANE_LAWS, 'utf8');
    expect(text).toMatch(/^@append @subagents$/m);
    for (const clause of ['branch/worktree', 'landing', 'boundary-warning', 'drift']) expect(text).toMatch(new RegExp(`^ {2}${clause}: `, 'm'));
    expect(text).not.toMatch(/^@append @git$/m);
  });

  it('[modules-r12, the-record-r-nudge] keeps the sweep consent law in the unit module: its one @laws slug binding every sweep that writes, both forms with or without --delete, to the human\'s word in the session, naming the dry run as the one form run without it, and on the leftovers nudge the dry run shown and the move or the delete asked, naming no storage path and no dash as punctuation', () => {
    const text = readFileSync(UNIT_LAWS, 'utf8');
    expect(lawSlugs(text)).toEqual(['sweep-consent']);
    const law = text.split('\n').filter((l) => l.startsWith('  sweep-consent: '));
    expect(law).toHaveLength(1);
    for (const part of [
      'the agent never runs a sweep that writes (ctx unit migrate --sweep or ctx store check --leftovers --sweep, with or without --delete) without the human\'s word in the session',
      'the dry run (--dry-run), which writes nothing, is the one form it runs without that word',
      'on the leftovers nudge of ctx unit list it tells the human what was found, runs the dry run (ctx unit migrate --sweep --dry-run --all), shows it, and asks whether to move the leftovers into a backup or delete them',
      'the nudge, a plan, or a word from an earlier session is never that word',
    ]) expect(law[0]).toContain(part);
    expect(leaks(law[0]!), 'the law names no record storage path').toBe(false);
    expect(law[0]).not.toMatch(/ - |—|–|\.contexture\//);
  });

  it('[the-record-r-lst33] names the unit listing among the unit laws\' named looks by a form the verb runs, ctx unit list --repo=<repo>', () => {
    const queries = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  queries: named looks: '));
    expect(queries).toHaveLength(1);
    expect(queries[0]).toContain('named looks: ctx unit list --repo=<repo>');
    expect(queries[0]).toContain('ctx unit refers');
    expect(queries[0]).toContain('ctx unit check');
    expect(queries[0]).not.toMatch(/ctx unit list --repo(?!=<repo>)/);
    expect(queries[0]).not.toMatch(/ctx unit (entry|refs-to|stamp|refresh|audit|bootstrap|task)\b/);
  });

  it('[the-record-r-9rk9q, the-record-r-xfer1] states the record liveness rule of the new model: no record is edited in place, nothing in a unit is removed, and each leaving act names its why', () => {
    const liveness = readFileSync(UNIT_LAWS, 'utf8').split('\n').filter((l) => l.startsWith('  liveness :: '));
    expect(liveness).toHaveLength(1);
    for (const part of [
      'entries and records are never edited in place',
      'a change is a new version with one trace holding the whole record as it stood',
      'nothing in a unit is removed',
      'a note or a wait leaves the front by its own act',
      'a finding stops standing by replace or withdraw with its why',
      'a scope leaves the open work by conclude or drop with its why',
      'every one of them still answers at its address',
    ]) expect(liveness[0]).toContain(part);
    expect(liveness[0]).not.toMatch(/ - |—|–|\.contexture\//);
  });
});
