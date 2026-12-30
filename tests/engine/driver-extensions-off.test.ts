import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { expect } from 'vitest';
import { CTX } from '../support/ctx';
import { lockPath, moveMarker } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { newPkg } from '../support/packages';
import { posixOnly } from '../support/posix';
import { stage, stageFormatOne } from '../support/stage';
import { put, treeState } from '../support/tree';

const { describe, it } = posixOnly('modes', 'signals');

const SLOW = { timeout: 1_200_000 };
const run = (sb: string, args: readonly string[]): Promise<Run> =>
  exec(CTX, args, { cwd: sb, timeout: 600_000 });
const tree = (sb: string): string =>
  treeState(sb)
    .split('\n')
    .filter((l) => !l.startsWith('.contexture/tmp'))
    .join('\n');

const INSTALL_OFF =
  'extension-install: driver extensions are off until the storage move is reworked; nothing installed (ERR_INVALID_TRANSITION)\n';
const MIGRATE_OFF = (ext: string, driver: string): string =>
  `ctx migrate: error: the record is kept in the driver extension '${ext}' (driver '${driver}'); move it back to the file driver with the ctx that installed it (ctx extension uninstall ${ext}), before the update (ERR_INVALID_TRANSITION)\n`;
const UNINSTALL_OFF =
  'extension-uninstall: driver extensions are off until the storage move is reworked; no record move back at format 2, nothing removed, no freeze taken (ERR_INVALID_TRANSITION)\n';

function scratchDriver(sb: string): string {
  const p = newPkg(sb, 'scratch-driver');
  put(join(p, '.contexture/extensions/storage/drivers/scratch/driver'), '#!/bin/sh\nexit 0\n', 0o755);
  put(
    join(p, 'manifest'),
    '# summary: a scratch driver\n# version: 1.0.0\n# kind: driver\n# driver: scratch\n# format: 1\n# part: driver storage/drivers/scratch\n',
  );
  return p;
}

// configureDriverExtension stages an installed driver extension record and its configured
// storage.driver on a staged workspace, the state a refused install can no longer create
function configureDriverExtension(sb: string, ext = 'twin-pkg', driver = 'twin'): void {
  const config = join(sb, '.contexture/config');
  writeFileSync(config, `${readFileSync(config, 'utf8')}storage.driver: ${driver}\n`);
  put(
    join(sb, `.contexture/extensions/.state/${ext}.files`),
    `package ${ext}\nversion 1.0.0\nkind driver\ndriver ${driver}\nformat 1\n`,
  );
}

describe('driver extensions are off until the storage move is reworked', () => {
  it('a driver extension install refuses up front at record format 1 before any file lands', SLOW, async () => {
    const sb = stageFormatOne('posix', 'driver-off-install-1');
    const p = scratchDriver(sb);
    const before = tree(sb);
    const r = await run(sb, ['extension', 'install', `./catalog/${basename(p)}`]);
    expect([r.code, r.stderr]).toEqual([1, INSTALL_OFF]);
    expect(r.stdout).toContain('extension install: preview of scratch-driver');
    expect(tree(sb)).toBe(before);
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
    const config = readFileSync(join(sb, '.contexture/config'), 'utf8');
    expect(config).not.toContain('extension.scratch-driver');
    expect(config).not.toContain('storage.driver');
    expect(readdirSync(join(sb, '.contexture')).filter((n) => n.startsWith('extensions'))).toEqual([]);
  });

  it('a driver extension install refuses up front at record format 2 before any file lands', SLOW, async () => {
    const sb = stage('posix', 'driver-off-install-2');
    const p = scratchDriver(sb);
    const before = tree(sb);
    const r = await run(sb, ['extension', 'install', `./catalog/${basename(p)}`]);
    expect([r.code, r.stderr]).toEqual([1, INSTALL_OFF]);
    expect(r.stdout).toContain('extension install: preview of scratch-driver');
    expect(tree(sb)).toBe(before);
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
    const config = readFileSync(join(sb, '.contexture/config'), 'utf8');
    expect(config).not.toContain('extension.scratch-driver');
    expect(config).not.toContain('storage.driver');
    expect(readdirSync(join(sb, '.contexture')).filter((n) => n.startsWith('extensions'))).toEqual([]);
  });

  it("a non-driver extension's uninstall refuses --driver-config rc 1 naming its install, writing nothing", SLOW, async () => {
    const sb = stage('posix', 'driver-off-uninstall-config');
    const before = tree(sb);
    const r = await run(sb, ['extension', 'uninstall', 'twin-pkg', '--driver-config=limit=2']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "ctx: extension uninstall: --driver-config sets a driver extension's setting at its install; an uninstall takes none\n"]);
    expect(tree(sb)).toBe(before);
  });

  it("ctx migrate and its dry run refuse at record format 1 when the configured driver is a driver extension's", SLOW, async () => {
    const sb = stageFormatOne('posix', 'driver-off-migrate-1');
    configureDriverExtension(sb);
    const before = tree(sb);
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', MIGRATE_OFF('twin-pkg', 'twin')]);
    }
    expect(tree(sb)).toBe(before);
    expect(existsSync(lockPath(sb, moveMarker()))).toBe(false);
    expect(existsSync(join(sb, '.contexture/backups'))).toBe(false);
  });

  it("ctx migrate and its dry run refuse at record format 2 when the configured driver is a driver extension's", SLOW, async () => {
    const sb = stage('posix', 'driver-off-migrate-2');
    configureDriverExtension(sb);
    const before = tree(sb);
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', MIGRATE_OFF('twin-pkg', 'twin')]);
    }
    expect(tree(sb)).toBe(before);
    expect(existsSync(lockPath(sb, moveMarker()))).toBe(false);
    expect(existsSync(join(sb, '.contexture/backups'))).toBe(false);
  });

  it("a configured driver extension's uninstall at record format 2 refuses before the freeze with no marker and no run folder", SLOW, async () => {
    const sb = stage('fixture', 'driver-off-uninstall');
    put(
      join(sb, '.contexture/extensions/.state/storage-fixture.files'),
      'package storage-fixture\nversion 1.0.0\nkind driver\ndriver fixture\nformat 1\n',
    );
    const before = tree(sb);
    const r = await run(sb, ['extension', 'uninstall', 'storage-fixture', '--backup-old']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', UNINSTALL_OFF]);
    expect(r.stderr).not.toContain('freeze stays');
    expect(tree(sb)).toBe(before);
    expect(existsSync(lockPath(sb, moveMarker()))).toBe(false);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('driver-run.'))).toEqual([]);
    expect(existsSync(join(sb, '.contexture/extensions/.state/storage-fixture.files'))).toBe(true);
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('storage.driver: fixture');
  });
});
