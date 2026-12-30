import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { catalogCopy, extPath, install } from '../support/packages';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { stage } from '../support/stage';
import { unit } from '../support/unit';
import { plantUnitDeclarations } from '../unit-verbs/records-inputs';

const extCase = caseSkip(CASE_SKIP_REASONS.extensions);
const git = (sb: string, ...args: string[]) =>
  exec('git', ['-c', 'user.name=ctx', '-c', 'user.email=ctx@example.invalid', ...args], { cwd: sb });

describe('the git close hook at a unit\'s close', () => {
  extCase.it('lists a standing worktree as a voice, prints nothing of a unit with none, and removes nothing', async () => {
    const sb = stage('posix', 'close-worktree-hook');
    plantUnitDeclarations(sb);
    writeFileSync(join(sb, '.gitignore'), '.contexture/tmp/\n');
    expect((await git(sb, 'init', '-q', '-b', 'main')).code).toBe(0);
    expect((await git(sb, 'add', '-A')).code).toBe(0);
    expect((await git(sb, 'commit', '-q', '-m', 'init')).code).toBe(0);

    expect((await install(sb, catalogCopy(sb, 'git'))).code).toBe(0);

    expect((await unit(sb, 'begin', 'zz-unit', '--objective=Worktree hook fixture')).code).toBe(0);
    expect((await git(sb, 'worktree', 'add', '.worktrees/zz-unit', '-b', 'unit/zz-unit')).code).toBe(0);

    const closed = await unit(sb, 'close', 'zz-unit', '--outcome=Done');
    expect([closed.code, closed.stderr]).toEqual([0, '']);
    expect(closed.stdout).toContain('closed unit zz-unit');
    expect(closed.stdout).toContain('.worktrees/zz-unit');
    expect(closed.stdout).toContain('branch refs/heads/unit/zz-unit');
    expect(existsSync(join(sb, '.worktrees/zz-unit'))).toBe(true);
    expect((await git(sb, 'worktree', 'list', '--porcelain')).stdout).toContain('.worktrees/zz-unit');
    const manifest = readFileSync(extPath(sb, 'modules/git/module'), 'utf8');
    expect(manifest).toContain('# hook: close git worktree list --porcelain\n');
    expect(manifest).not.toContain('# hook: close block ');

    expect((await unit(sb, 'begin', 'zz-none', '--objective=No worktree fixture')).code).toBe(0);
    const none = await unit(sb, 'close', 'zz-none', '--outcome=Done');
    expect([none.code, none.stderr]).toEqual([0, '']);
    expect(none.stdout).not.toContain('.worktrees/zz-none');
  });
});
