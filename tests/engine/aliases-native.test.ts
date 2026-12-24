import { appendFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { memoPkg } from '../support/alias-search';
import { stage } from '../support/stage';
import { CTX } from '../support/ctx';
const ctx = (sb: string, args: string[]): Promise<Run> => exec(CTX, args, { cwd: sb });
describe('an aliased module in the help and the search fan-out', () => {
  it('[the-engine-r-ha7uc] the search group of an aliased module carries the alias key, its text header names the origin, and --module takes the installed name or, when no module holds it, the one alias of an origin', async () => {
    const sb = stage('posix', 'alias-search');
    expect((await ctx(sb, ['extension', 'install', memoPkg(sb, 'pkg-a')])).code).toBe(0);
    expect((await ctx(sb, ['extension', 'install', '--as=memo=memo2', memoPkg(sb, 'pkg-b')])).code).toBe(0);
    // the aliased search fans out to every alias of the origin, so give it a wider bound like the other long fan-out cases
    appendFileSync(join(sb, '.contexture', 'config'), 'search.timeout: 120\n');
    const all = await ctx(sb, ['search', 'needle', '--json']);
    expect(all.code).toBe(0);
    const groups = JSON.parse(all.stdout).groups as { module: string; alias?: string; status: string; rows?: { module: string }[] }[];
    const memo = groups.find((g) => g.module === 'memo');
    const memo2 = groups.find((g) => g.module === 'memo2');
    expect(memo && 'alias' in memo).toBe(false);
    expect([memo2?.alias, memo2?.status, memo2?.rows?.[0]?.module]).toEqual(['memo', 'ok', 'memo2']);
    expect(Object.keys(memo2 ?? {}).slice(0, 3)).toEqual(['module', 'alias', 'status']);
    const text = await ctx(sb, ['search', 'needle', '--module=memo2']);
    expect(text.stdout.split('\n')[0]).toBe('memo2 (alias of memo): 1 of 1');
    const named = JSON.parse((await ctx(sb, ['search', 'needle', '--module=memo', '--json'])).stdout).groups.map((g: { module: string }) => g.module);
    expect(named).toEqual(['memo']);
    expect((await ctx(sb, ['extension', 'uninstall', 'pkg-a'])).code).toBe(0);
    const byOrigin = JSON.parse((await ctx(sb, ['search', 'needle', '--module=memo', '--json'])).stdout).groups.map((g: { module: string; alias?: string }) => `${g.module} ${g.alias}`);
    expect(byOrigin).toEqual(['memo2 memo']);
    expect((await ctx(sb, ['extension', 'install', '--as=memo=memo3', memoPkg(sb, 'pkg-c')])).code).toBe(0);
    const twice = await ctx(sb, ['search', 'needle', '--module=memo']);
    expect([twice.code, twice.stdout, twice.stderr]).toEqual([1, '', 'ctx search: module memo is installed under several aliases (memo2 memo3); name one\n']);
  });
});
