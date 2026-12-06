import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';

// the module tables the binary carries, recorded from v0.86.0; the store module's help rows move
// with its own version (1.2.0 added the owner line and check --declaration, refreshed here from
// the binary at that bump), the rhythm list row moved with the builtin authoring origin, and the
// unit migrate help moved with the workspace migration (the root move and pointer rewrite are
// ctx migrate's steps now, refreshed here at that change), while every other builtin row stays
// the v0.86.0 baseline; the top
// table's extension rows change with the installable-unit rename, pinned by
// packages/package-verb.test.ts (the five rows) and governance/surface-leaks.test.ts (every
// form), so the two top-level help cases are left out of this byte comparison
type Case = { args: string[]; rc: number; out: string; err: string };
const CASES: Case[] = JSON.parse(readFileSync(join(ROOT, 'tests/engine/fixtures/builtin-help-v0.86.0.json'), 'utf8')).filter(
  (c: Case) => c.args.join(' ') !== 'help' && c.args.join(' ') !== 'help --all',
);

const BUILTINS = ['unit', 'lane', 'rhythm', 'store'];

async function replay(sb: string, skip: ReadonlySet<string> = new Set()): Promise<string[]> {
  const bad: string[] = [];
  for (const c of CASES) {
    if (skip.has(c.args.join(' '))) continue;
    const r = await ctx(sb, ...c.args);
    if (r.code !== c.rc || r.stdout !== c.out) bad.push(`${c.args.join(' ')}: rc ${r.code}, want ${c.rc}`);
  }
  return bad;
}

describe('the builtin table the binary carries', () => {
  it('answers every module table byte equal to the v0.86.0 baseline', async () => {
    const sb = stage('posix', 'builtin-baseline');
    expect(await replay(sb)).toEqual([]);
  });

  it('lists and helps a builtin from the binary with no scripts, lib, or manifest in the drawer', async () => {
    const sb = stage('posix', 'builtin-noscripts');
    for (const m of BUILTINS) {
      rmSync(join(sb, '.contexture/modules', m, 'scripts'), { recursive: true, force: true });
      rmSync(join(sb, '.contexture/modules', m, 'lib'), { recursive: true, force: true });
      rmSync(join(sb, '.contexture/modules', m, 'module'), { force: true });
    }
    // the unit config row is declared by the module manifest, so its removal drops the row and
    // the engine-owned verb becomes unknown, while every other table stays as carried
    expect(await replay(sb, new Set(['unit help']))).toEqual([]);
    const baseline = CASES.find((c) => c.args.join(' ') === 'unit help');
    expect(baseline).toBeDefined();
    const without = (baseline?.out ?? '').split('\n').filter((l) => !l.startsWith('  config ')).join('\n');
    expect((await ctx(sb, 'unit', 'help')).stdout).toBe(without);
    const cfg = await ctx(sb, 'unit', 'config');
    expect([cfg.code, cfg.stdout]).toEqual([1, '']);
    expect(cfg.stderr).toContain('unknown verb: config');
  });

  it('derives the reserved set from the table, so a planted manifest command stays free', async () => {
    const sb = stage('posix', 'builtin-reserved');
    writeFileSync(join(sb, '.contexture/modules/unit/module'), '# summary: a planted manifest\n# command: planted scripts/planted\n');
    writeFileSync(join(sb, '.contexture/modules/unit/scripts/planted'), '#!/bin/sh\nprintf planted\n', { mode: 0o755 });
    expect((await ctx(sb, '_reserved', 'planted')).code).toBe(1);
    expect((await ctx(sb, '_reserved', 'get')).code).toBe(0);
    expect((await ctx(sb, 'unit', 'help')).stdout).not.toContain('planted');
  });
});
