import { readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { ROOT } from '../support/root';
import { stage, stageCopy } from '../support/stage';
// the module tables the binary carries, recorded from v0.86.0; the store module's help rows move
// with its own version (1.2.0 added the owner line and check --declaration, refreshed here from
// the binary at that bump), the rhythm list row moved with the builtin authoring origin, the
// unit migrate help moved with the workspace migration (the root move and pointer rewrite are
// ctx migrate's steps now, refreshed here at that change), and the lane report help moved with
// its body rule (a report is never empty and holds its recipe's sections, refreshed here from
// the binary at that change, and again when the sections held came to every name lane create
// admits), the lane create help moved with its refusal of a --report value that is a name
// alone (refreshed here from the binary at that change), the unit help table gained the lane
// verb and its three subcommand rows (refreshed here from the binary at that change),
// while every other builtin row stays
// the v0.86.0 baseline; the top
// table's extension rows change with the installable-unit rename, pinned by
// packages/package-verb.test.ts (the five rows) and governance/surface-leaks.test.ts (every
// form), so the two top-level help cases are left out of this byte comparison
type Case = { args: string[]; rc: number; out: string; err: string };
const ALL: Case[] = JSON.parse(readFileSync(join(ROOT, 'tests/engine/fixtures/builtin-help-v0.86.0.json'), 'utf8'));
const CASES: Case[] = ALL.filter(
  (c: Case) => c.args.join(' ') !== 'help' && c.args.join(' ') !== 'help --all',
);

const BUILTINS = ['unit', 'lane', 'rhythm', 'store'];

async function replay(sb: string): Promise<string[]> {
  const bad: string[] = [];
  for (const c of CASES) {
    const r = await ctx(sb, ...c.args);
    if (r.code !== c.rc || r.stdout !== c.out) bad.push(`${c.args.join(' ')}: rc ${r.code}, want ${c.rc}`);
  }
  return bad;
}
describe('the builtin table the binary carries', () => {
  // the fixture's own floor: a deleted, truncated or emptied baseline would otherwise replay an
  // empty bad list and read green. 66 rows are recorded, the two top-level help rows are left
  // out of the byte comparison, and 60 rows name a required verb after "help".
  it('the recorded table holds its count and required-args floor', () => {
    expect(ALL.length).toBe(96);
    expect(CASES.length).toBe(94);
    expect(CASES.filter((c) => c.args.length >= 3).length).toBe(90);
    for (const m of BUILTINS) expect(CASES.filter((c) => c.args[0] === m).length, m).toBeGreaterThan(0);
  });

  it('answers every module table byte equal to the v0.86.0 baseline', async () => {
    const sb = stage('posix', 'builtin-baseline');
    expect(await replay(sb)).toEqual([]);
  });
  it('lists and helps a builtin from the binary with no scripts, lib, or manifest in the drawer', async () => {
    const sb = stageCopy('posix', 'builtin-noscripts');
    for (const m of BUILTINS) {
      rmSync(join(sb, '.contexture/modules', m, 'scripts'), { recursive: true, force: true });
      rmSync(join(sb, '.contexture/modules', m, 'lib'), { recursive: true, force: true });
      rmSync(join(sb, '.contexture/modules', m, 'module'), { force: true });
    }
    expect(await replay(sb)).toEqual([]);
  });
});
