import { cpSync, existsSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { ctx } from '../support/ctx';
import { addModule, install, newPkg } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = (label: string) => stage('posix', `probe-policy-${label}`);
const MARK = 'probe-ran';

function catalogPkg(sb: string, name: string): string {
  const p = newPkg(sb, name);
  addModule(p, `m-${name}`);
  put(join(p, 'manifest'), `# summary: probe package ${name}\n# version: 1.0.0\n# kind: feature\n# probe: hooks/probe\n# part: module modules/m-${name}\n`);
  put(join(p, 'hooks/probe'), `#!/bin/sh\ntouch "$CTX_ROOT/${MARK}"\nprintf 'probe ran\\n'\nexit 0\n`, 0o755);
  cpSync(p, join(sb, 'extensions', name), { recursive: true });
  return join(sb, 'extensions', name);
}

const ran = (sb: string) => existsSync(join(sb, MARK));
const clear = (sb: string) => rmSync(join(sb, MARK), { force: true });

describe.concurrent('ctx extension catalog and info: the declared probe policy', () => {
  it('[the-engine-r22] no flag runs no declared probe, --probe runs it, and install still runs it', async () => {
    const sb = sandbox('default');
    const pkg = catalogPkg(sb, 'probe-pkg');

    // The read-only default: no extension code, no write, and the readiness says so.
    const before = treeState(sb);
    const cat = await ctx(sb, 'extension', 'catalog');
    expect([cat.code, cat.stderr]).toEqual([0, '']);
    expect(cat.stdout).toContain('probe-pkg (1.0.0, feature) [not installed] [probe: not run]');
    expect(ran(sb)).toBe(false);
    expect(treeState(sb)).toBe(before);

    const info = await ctx(sb, 'extension', 'info', 'probe-pkg');
    expect([info.code, info.stderr]).toEqual([0, '']);
    expect(info.stdout).toContain('probe: not run');
    expect(ran(sb)).toBe(false);
    expect(treeState(sb)).toBe(before);

    // The explicit opt-in: the declared probe runs, on the human's go at the act.
    const opt = await ctx(sb, 'extension', 'catalog', '--probe');
    expect([opt.code, opt.stderr]).toEqual([0, '']);
    expect(opt.stdout).toContain('[probe: ready]');
    expect(opt.stdout).toContain('probe: probe ran');
    expect(ran(sb)).toBe(true);
    clear(sb);

    const optInfo = await ctx(sb, 'extension', 'info', 'probe-pkg', '--probe');
    expect([optInfo.code, optInfo.stderr]).toEqual([0, '']);
    expect(optInfo.stdout).toContain('probe: ready\n  probe ran');
    expect(ran(sb)).toBe(true);
    clear(sb);

    // The explicit skip stays the default's answer.
    const skip = await ctx(sb, 'extension', 'catalog', '--no-probe');
    expect([skip.code, skip.stderr]).toEqual([0, '']);
    expect(skip.stdout).toContain('[probe: not run]');
    expect(ran(sb)).toBe(false);

    // One answer per call.
    const both = await ctx(sb, 'extension', 'catalog', '--probe', '--no-probe');
    expect(both.code).toBe(1);
    expect(both.stdout).toBe('');
    expect(both.stderr).toContain('--probe and --no-probe cannot be used together');

    const names = await ctx(sb, 'extension', 'catalog', '--names', '--probe');
    expect(names.code).toBe(1);
    expect(names.stdout).toBe('');
    expect(names.stderr).toContain('--names runs no probe; --probe cannot be used with it');

    // Install keeps the feature probe.
    const inst = await install(sb, pkg);
    expect(inst.code).toBe(0);
    expect(ran(sb)).toBe(true);
  });
});
