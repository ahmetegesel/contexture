import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { must, unit } from '../support/unit';
import { plantUnitDeclarations } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `list-rec-${label}`);
  plantUnitDeclarations(sb);
  return sb;
};

const loadNext = (stdout: string): string =>
  stdout.split('\n').find((l) => l.startsWith('next: ')) ?? '';

describe.concurrent('ctx unit list, diagnose, and search on record drawers', () => {
  it('[the-record-r1] list, --all, --repo, diagnose, and default search see a fresh format 2 workspace with next moves matching the load', async () => {
    const sb = fresh('fresh');
    await must(unit(sb, 'begin', 'alpha', '--objective=First unit'));
    await must(unit(sb, 'scope', 'begin', 'alpha', 's1', '--objective=Do the first thing'));
    await must(unit(sb, 'begin', 'beta', '--objective=Second unit'));
    await must(unit(sb, 'scope', 'begin', 'beta', 't1', '--objective=Wait for later', '--later', '--part-of=none'));
    await must(unit(sb, 'update', 'alpha', '--part=repos', '--set=repo-a', '--changed=test fixture'));
    await must(unit(sb, 'update', 'beta', '--part=repos', '--set=repo-b', '--changed=test fixture'));

    const active = await unit(sb, 'list');
    expect([active.code, active.stderr]).toEqual([0, '']);
    expect(active.stdout).toBe(
      'alpha\n  status: active\n  next: the unit > s1\n  objective: First unit\n\nbeta\n  status: active\n  next: nothing > t1\n  objective: Second unit\nclosed: 0\n',
    );

    const all = await unit(sb, 'list', '--all');
    expect([all.code, all.stderr]).toEqual([0, '']);
    expect(all.stdout).toBe('alpha [active] the unit > s1\nbeta [active] nothing > t1\n');

    const repo = await unit(sb, 'list', '--repo=repo-a');
    expect([repo.code, repo.stderr]).toEqual([0, '']);
    expect(repo.stdout).toBe('alpha\n  status: active\n  next: the unit > s1\n  objective: First unit\nclosed: 0\n');

    const repoAll = await unit(sb, 'list', '--all', '--repo=repo-b');
    expect([repoAll.code, repoAll.stderr]).toEqual([0, '']);
    expect(repoAll.stdout).toBe('beta [active] nothing > t1\n');

    const diag = await unit(sb, 'diagnose');
    expect(diag.code).toBe(0);
    expect(diag.stdout).toContain('  active units:    2\n');
    const diagJson = await unit(sb, 'diagnose', '--json');
    expect(diagJson.code).toBe(0);
    expect(JSON.parse(diagJson.stdout).storage.active_units).toBe(2);

    const first = await unit(sb, 'search', 'first');
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(first.stdout).toContain('search alpha for \'first\':');
    expect(first.stdout).toContain('unit#alpha/scope/s1');
    const later = await unit(sb, 'search', 'later');
    expect([later.code, later.stderr]).toEqual([0, '']);
    expect(later.stdout).toContain('search beta for \'later\':');
    expect(later.stdout).toContain('unit#beta/scope/t1');

    for (const [name, want] of [
      ['alpha', 'the unit > s1'],
      ['beta', 'nothing > t1'],
    ] as const) {
      const load = await unit(sb, 'load', name);
      expect([load.code, load.stderr], name).toEqual([0, '']);
      expect(loadNext(load.stdout), name).toBe(`next: ${want}`);
    }

    const help = await unit(sb, 'help', 'list');
    expect(help.code).toBe(0);
    expect(help.stdout).not.toContain('current anchor');
    expect(help.stdout).toContain('its slug, then its status, the derived next line, and the objective line of its record');
    expect(help.stdout).toContain('<slug> [<status>] <next move>');
    expect(help.stdout).toContain('else the first waiting scope');
    const flag = await unit(sb, 'list', '--help');
    expect([flag.code, flag.stdout]).toEqual([0, help.stdout]);
  });

  it('[the-record-r1] list and load print the same derived next for a unit with no scopes', async () => {
    const sb = fresh('none');
    await must(unit(sb, 'begin', 'empty', '--objective=No scopes yet'));
    const list = await unit(sb, 'list');
    expect([list.code, list.stderr]).toEqual([0, '']);
    expect(list.stdout).toContain('  next: no open scope\n');
    const load = await unit(sb, 'load', 'empty');
    expect([load.code, load.stderr]).toEqual([0, '']);
    expect(loadNext(load.stdout)).toBe('next: no open scope');
  });
});
