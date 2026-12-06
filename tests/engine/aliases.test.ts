import { chmodSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { memoPkg } from '../support/alias-search';
import { stage } from '../support/stage';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');
const ctx = (sb: string, args: string[]): Promise<Run> => exec(CTX, args, { cwd: sb });
describe('an aliased module in the help and the search fan-out', () => {
  it('[the-engine-r4, the-engine-r22] ctx help and the module table name an alias with its origin and package, the first token still the installed name, and stay silent when the record area cannot be read', async () => {
    const sb = stage('posix', 'alias-help');
    expect((await ctx(sb, ['extension', 'install', memoPkg(sb, 'pkg-a')])).code).toBe(0);
    expect((await ctx(sb, ['extension', 'install', '--as=memo=memo2', memoPkg(sb, 'pkg-b')])).code).toBe(0);
    const help = await ctx(sb, ['help']);
    expect([help.code, help.stderr]).toEqual([0, '']);
    expect(help.stdout).toMatch(/^ {2}memo2 +the memo search fixture of pkg-b \(alias of memo from extension pkg-b\)$/m);
    expect(help.stdout).toMatch(/^ {2}memo +the memo search fixture of pkg-a$/m);
    const table = await ctx(sb, ['memo2', 'help']);
    expect(table.stdout.split('\n')[0]).toBe('ctx memo2: the memo search fixture of pkg-b (alias of memo from extension pkg-b)');
    const state = join(sb, '.contexture/extensions/.state');
    chmodSync(state, 0o000);
    try {
      const blind = await ctx(sb, ['help']);
      expect([blind.code, blind.stderr]).toEqual([0, '']);
      expect(blind.stdout).toMatch(/^ {2}memo2 +the memo search fixture of pkg-b$/m);
    } finally {
      chmodSync(state, 0o755);
    }
  });
});
