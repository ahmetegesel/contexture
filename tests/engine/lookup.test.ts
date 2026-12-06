import { mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, inject } from 'vitest';
import { CTX } from '../support/ctx';
import { exec, type Run } from '../support/exec';
import { CTX_FILE, NATIVE_BINARY } from '../support/native';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> => exec(CTX, args, { cwd: sb, env });
const ceiling = (): string => inject('sandboxRoot');
const noDrawerAt = (cwd: string, ceil: string): string => `ctx: no drawer found from ${cwd} up to ${ceil}; run ctx init to set up a workspace (ERR_ENTITY_NOT_FOUND)\n`;
const noDrawer = (cwd: string): string => noDrawerAt(cwd, ceiling());

// A format 0 drawer is the last in-drawer line: the staged payload's headers are the current
// release's, so the fixture pins both the loader and the core law source to v0.89.1, the version
// the format 0 step accepts. Built from the current payload without the pin, ctx migrate would
// correctly refuse the drawer as newer than the v0.89 line.
function pinShellHeaders(sb: string): void {
  for (const rel of ['AGENTS.md', '.contexture/laws/core.md']) {
    const at = join(sb, rel);
    writeFileSync(at, readFileSync(at, 'utf8').replace(/^# contexture v\d+\.\d+\.\d+/, '# contexture v0.89.1'));
  }
}
describe('the format gate', () => {
  it('serves a format 0 drawer to ctx migrate alone, its format 0 step planned', async () => {
    const sb = stage('posix', 'lookup-format-zero');
    put(join(sb, '.contexture/ctx'), '#!/bin/sh\n', 0o755);
    pinShellHeaders(sb);
    const help = await run(sb, ['help']);
    expect(help.code).toBe(1);
    expect(help.stderr).toContain('shell-era drawer (record format 0)');
    expect(help.stderr).toContain('ctx migrate');
    const plan = await run(sb, ['migrate', '--dry-run']);
    expect([plan.code, plan.stderr]).toEqual([0, '']);
    expect(plan.stdout).toContain('step format-0: accept the last in-drawer release (v0.89.1)');
    const version = await run(sb, ['--version']);
    expect(version.code).toBe(0);
  });
});
