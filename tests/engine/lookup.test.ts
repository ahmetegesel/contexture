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

describe('the shared drawer lookup', () => {
  it('finds the nearest configuration-holding drawer from a subfolder', async () => {
    const sb = stage('posix', 'lookup-sub');
    mkdirSync(join(sb, 'a/b/c'), { recursive: true });
    const r = await run(join(sb, 'a/b/c'), ['config', 'get', 'record.format']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '1\n', '']);
  });

  it('walks past a .contexture folder holding no configuration', async () => {
    const sb = stage('posix', 'lookup-no-config');
    mkdirSync(join(sb, 'a/.contexture'), { recursive: true });
    mkdirSync(join(sb, 'a/b'), { recursive: true });
    const r = await run(join(sb, 'a/b'), ['config', 'get', 'record.format']);
    expect([r.code, r.stdout]).toEqual([0, '1\n']);
  });

  it('tests the ceiling folder then stops, so a drawer above it is invisible and one at it is found', async () => {
    const sb = stage('posix', 'lookup-ceiling');
    mkdirSync(join(sb, 'at/deep'), { recursive: true });
    const above = await run(join(sb, 'at/deep'), ['config', 'get', 'record.format'], { CTX_CEILING_DIRECTORIES: join(sb, 'at') });
    expect([above.code, above.stderr]).toEqual([1, noDrawerAt(join(sb, 'at/deep'), join(sb, 'at'))]);
    put(join(sb, 'at/.contexture/config'), 'record.format: 1\n');
    const at = await run(join(sb, 'at/deep'), ['config', 'get', 'record.format'], { CTX_CEILING_DIRECTORIES: join(sb, 'at') });
    expect([at.code, at.stdout]).toEqual([0, '1\n']);
  });

  it('ignores an inherited CTX_ROOT for the lookup', async () => {
    const walked = stage('posix', 'lookup-walked');
    const other = stage('posix', 'lookup-other');
    writeFileSync(join(other, '.contexture/config'), 'record.format: 1\nsearch.timeout: 99\n');
    const r = await run(walked, ['config', 'get', 'search.timeout'], { CTX_ROOT: other });
    expect([r.code, r.stdout]).toEqual([0, '10\n']);
  });

  it('accepts a CTX_DIR equal to the walked drawer and names both when it differs', async () => {
    const walked = stage('posix', 'lookup-dir');
    const other = stage('posix', 'lookup-dir-other');
    const ok = await run(walked, ['config', 'get', 'record.format'], { CTX_DIR: join(walked, '.contexture') });
    expect([ok.code, ok.stdout]).toEqual([0, '1\n']);
    const bad = await run(walked, ['config', 'get', 'record.format'], { CTX_DIR: join(other, '.contexture') });
    expect(bad.code).toBe(1);
    expect(bad.stderr).toContain('CTX_DIR names');
    expect(bad.stderr).toContain(join(walked, '.contexture'));
    expect(bad.stderr).toContain(join(other, '.contexture'));
    expect(bad.stderr).toContain('ERR_INVALID_ARGUMENT');
  });
});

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

  it('reads record.format 0 as format 0 without an engine entry', async () => {
    const sb = stage('posix', 'lookup-format-zero-config');
    writeFileSync(join(sb, '.contexture/config'), 'record.format: 0\n');
    const r = await run(sb, ['unit', 'list']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('ctx migrate');
  });

  it('refuses a format newer than this ctx reads, naming it and the ctx that wrote it', async () => {
    const sb = stage('posix', 'lookup-format-newer');
    writeFileSync(join(sb, '.contexture/config'), 'record.format: 2\nrecord.written-by: 0.99.0\n');
    const r = await run(sb, ['help']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("record.format is 2, written by ctx 0.99.0");
    expect(r.stderr).toContain('update ctx');
    expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
  });
});

describe('the no drawer matrix', () => {
  it('answers --version, bare ctx, help, help --all, and run; refuses the rest with one line naming the cwd, the ceiling, and ctx init', async () => {
    const sb = sandbox('lookup-none');
    const version = await run(sb, ['--version']);
    expect([version.code, version.stdout.startsWith('ctx ')]).toEqual([0, true]);
    for (const args of [[], ['help'], ['help', '--all']]) {
      const r = await run(sb, args);
      expect([r.code, r.stdout.includes('modules:\n  (none discovered)\n')], args.join(' ')).toEqual([0, true]);
    }
    const wrapped = await run(sb, ['run', 'sh', '-c', 'printf "hi\\n"']);
    expect([wrapped.code, wrapped.stdout]).toEqual([0, 'hi\n']);
    for (const args of [
      ['run', 'config', 'load'],
      ['unit', 'list'],
      ['config', 'load'],
      ['search', 'needle'],
      ['compose'],
      ['extension', 'list'],
      ['_hooks', 'load-pre'],
      ['_data', 'get', 'x'],
      ['_store', 'get', 'x'],
    ]) {
      const r = await run(sb, args);
      expect([r.code, r.stderr], args.join(' ')).toEqual([1, noDrawer(sb)]);
    }
  });

  it('answers the private readers whose input is an argument', async () => {
    const sb = sandbox('lookup-readers');
    const manifest = put(join(sb, 'mod/module'), '# summary: a probe\n# command: hi echo\n');
    const mod = await run(sb, ['_module', manifest, 'commands']);
    expect([mod.code, mod.stdout]).toEqual([0, 'hi echo\n']);
    put(join(sb, 'pkg/.contexture/extensions/modules/m/module'), '# summary: the probe module\n# command: hi echo\n');
    const pkg = put(join(sb, 'pkg/manifest'), '# summary: a probe\n# version: 1.0.0\n# kind: feature\n# part: module modules/m\n');
    const pack = await run(sb, ['_package', pkg, 'kind']);
    expect([pack.code, pack.stdout]).toEqual([0, 'feature\n']);
    const builtin = await run(sb, ['_builtin', 'unit']);
    expect(builtin.code).toBe(0);
    const reserved = await run(sb, ['_reserved', 'not-a-reserved-name']);
    expect(reserved.stderr).not.toContain('no drawer');
  });
});

describe('a ctx found by name through a symlinked PATH entry', () => {
  it('derives the walked drawer from the logical cwd, never the binary physical parent', async () => {
    const sb = stage('posix', 'lookup-path');
    const bin = sandbox('lookup-path-bin');
    symlinkSync(NATIVE_BINARY, join(bin, CTX_FILE));
    mkdirSync(join(sb, 'sub/deep'), { recursive: true });
    const r = await exec('ctx', ['config', 'get', 'record.format'], { cwd: join(sb, 'sub/deep'), env: { PATH: bin } });
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '1\n', '']);
  });
});
