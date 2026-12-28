import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { RECORD_ROOT } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { holdMove } from '../support/locks';
import { ROOT } from '../support/root';
import { stage, stageFormatOne } from '../support/stage';
import { put } from '../support/tree';

const REFUSAL = 'ctx: this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)\n';

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}, input = ''): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, input });

const unitEnv = (sb: string, extra: Record<string, string> = {}): Record<string, string> => ({
  CTX_MODULE: 'unit',
  CTX_MODULE_DIR: join(sb, '.contexture/modules/unit'),
  ...extra,
});

const version = (): string => readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8').match(/^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m)?.[1] ?? '';

describe('the format 1 admission gate', () => {
  it('admits migrate, extension install/update/list, catalog add/update/list, the version, a bare module word, and every help form', async () => {
    const sb = stageFormatOne('posix', 'format-gate-admit');
    const versionRun = await run(sb, ['--version']);
    expect([versionRun.code, versionRun.stdout, versionRun.stderr]).toEqual([0, `ctx ${version()}\n`, '']);

    const migrated = await run(sb, ['migrate', '--dry-run']);
    expect(migrated.code, migrated.stderr).toBe(0);
    expect(migrated.stderr).not.toContain('record format 1');

    const listed = await run(sb, ['extension', 'list']);
    expect(listed.code, listed.stderr).toBe(0);
    const installed = await run(sb, ['extension', 'install']);
    expect(installed.stderr).not.toContain('record format 1');
    const updated = await run(sb, ['extension', 'update', 'missing-extension']);
    expect(updated.stderr).not.toContain('record format 1');
    const catalogList = await run(sb, ['extension', 'catalog', 'list']);
    expect(catalogList.code, catalogList.stderr).toBe(0);
    expect(catalogList.stdout).toContain('official');
    const catalogAdd = await run(sb, ['extension', 'catalog', 'add', 'probe', 'owner/repo@v1']);
    expect(catalogAdd.code, catalogAdd.stderr).toBe(0);
    const catalogAdded = await run(sb, ['extension', 'catalog', 'list']);
    expect(catalogAdded.stdout).toContain('probe');
    const catalogUpdate = await run(sb, ['extension', 'catalog', 'update', 'missing-catalog']);
    expect(catalogUpdate.stderr).not.toContain('record format 1');

    for (const args of [
      [],
      ['--help'],
      ['-h'],
      ['help'],
      ['help', '--all'],
      ['unit'],
      ['lane'],
      ['rhythm'],
      ['store'],
      ['unit', 'help'],
      ['unit', '--help'],
      ['unit', '-h'],
      ['unit', 'help', 'load'],
      ['unit', 'help', '--usage'],
      ['unit', 'load', '--help'],
      ['unit', 'scope', 'begin', '--help'],
      ['extension', 'help'],
      ['extension', '--help'],
      ['extension', 'list', '--help'],
    ]) {
      const r = await run(sb, args);
      expect(r.code, `${args.join(' ')}: ${r.stderr}`).toBe(0);
      expect(r.stdout.length, args.join(' ')).toBeGreaterThan(0);
      expect(r.stderr, args.join(' ')).toBe('');
    }
  });

  it('refuses every command outside the admitted set with the pinned line before dispatch', async () => {
    const sb = stageFormatOne('posix', 'format-gate-refuse');
    for (const args of [
      ['unit', 'list'],
      ['unit', 'begin', 'u', '--objective=x'],
      ['rhythm', 'list'],
      ['store', 'list', 'containers'],
      ['ideas', 'list'],
      ['detail', 'scope', 'u', 't'],
      ['ast-doc-graph', 'query', 'stats'],
      ['lane', 'show', 'u', 'l'],
      ['search', 'needle'],
      ['config', 'get', 'record.format'],
      ['compose', '--check'],
      ['run', 'sh', '-c', 'printf hi'],
      ['extension', 'uninstall', 'x'],
      ['extension', 'info', 'x'],
      ['extension', 'search'],
      ['extension', 'catalog'],
      ['extension', 'catalog', 'remove', 'official'],
      ['extension', 'guide'],
      ['extension', 'new', 'x'],
      ['extension', 'check', '.'],
      ['_hooks', 'load-pre'],
      ['_module', 'x', 'summary'],
      ['_reserved', 'record'],
      ['_builtin', 'unit'],
      ['_owner', 'u', 'get', 'x'],
      ['_package', 'x', 'kind'],
      ['_store', 'get', 'x'],
      ['frobnicate'],
    ]) {
      const r = await run(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', REFUSAL]);
    }
  });

  it('refuses every docs verb at format 1 with the gate line before dispatch', async () => {
    const sb = stageFormatOne('posix', 'format-gate-docs');
    for (const args of [
      ['docs', 'query', '--index'],
      ['docs', 'audit'],
      ['docs', 'read', 'workspace', 'demo'],
      ['docs', 'get', 'workspace/demo/header'],
      ['docs', 'write', 'workspace', 'demo'],
      ['docs', 'nudge', 'u'],
    ]) {
      const r = await run(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', REFUSAL]);
    }
  });

  it('admits the private _data root under the install hook and the upgrade reads only with the freeze held', async () => {
    const sb = stageFormatOne('posix', 'format-gate-data');
    put(join(sb, RECORD_ROOT, 'probe.md'), 'probe body\n');

    const install = await run(sb, ['_data', 'root'], unitEnv(sb, { CTX_HOOK_POINT: 'install' }));
    expect(install.code, install.stderr).toBe(0);
    expect(install.stdout).toContain('"namespace":"unit"');
    const installRead = await run(sb, ['_data', 'get', 'probe'], unitEnv(sb, { CTX_HOOK_POINT: 'install' }));
    expect([installRead.code, installRead.stdout, installRead.stderr]).toEqual([1, '', REFUSAL]);

    for (const args of [['_data', 'root'], ['_data', 'get', 'probe'], ['_data', 'list'], ['_data', 'scan'], ['_data', 'search', 'probe']]) {
      const forged = await run(sb, args, unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect([forged.code, forged.stdout, forged.stderr], args.join(' ')).toEqual([1, '', REFUSAL]);
    }

    const dead = holdMove(sb, 'posix', 'dead', 'posix');
    for (const args of [['_data', 'root'], ['_data', 'get', 'probe'], ['_data', 'list'], ['_data', 'scan'], ['_data', 'search', 'probe']]) {
      const stale = await run(sb, args, unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect([stale.code, stale.stdout, stale.stderr], args.join(' ')).toEqual([1, '', REFUSAL]);
    }
    dead();

    const release = holdMove(sb, 'posix', 'live', 'posix');
    try {
      const root = await run(sb, ['_data', 'root'], unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect(root.code, root.stderr).toBe(0);
      expect(root.stdout).toContain('"namespace":"unit"');
      const got = await run(sb, ['_data', 'get', 'probe'], unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect([got.code, got.stdout, got.stderr]).toEqual([0, 'probe body\n', '']);
      const listed = await run(sb, ['_data', 'list'], unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect(listed.code, listed.stderr).toBe(0);
      expect(listed.stdout).toContain('"probe"');
      const scanned = await run(sb, ['_data', 'scan'], unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect(scanned.code, scanned.stderr).toBe(0);
      expect(scanned.stdout).toContain('probe');
      const searched = await run(sb, ['_data', 'search', 'probe'], unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }));
      expect(searched.stderr, 'search reached the data program instead of the gate').not.toContain('record format 1');

      for (const args of [
        ['_data', 'record-write'],
        ['_data', 'record-get', 'probe'],
        ['_data', 'put', 'probe'],
        ['_data', '--help'],
      ]) {
        const r = await run(sb, args, unitEnv(sb, { CTX_HOOK_POINT: 'upgrade' }), '');
        expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', REFUSAL]);
      }
    } finally {
      release();
    }
  });

  it('leaves format 2 ungated', async () => {
    const sb = stage('posix', 'format-gate-two');
    const config = await run(sb, ['config', 'get', 'record.format']);
    expect([config.code, config.stdout, config.stderr]).toEqual([0, '2\n', '']);
    expect((await run(sb, ['unit', 'list'])).code).toBe(0);
    expect((await run(sb, ['rhythm', 'list'])).code).toBe(0);
    expect((await run(sb, ['_data', 'root'], unitEnv(sb))).code).toBe(0);
  });
});
