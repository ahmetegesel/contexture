import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { RECORD_ROOT, lockPath, unitLock } from '../support/drawer';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { posixOnly } from '../support/posix';
import { stage } from '../support/stage';
import { must, run, unit } from '../support/unit';
import { plantUnitDeclarations } from './records-inputs';

const { describe, it } = posixOnly('modes');

function lockDirs(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (!entry.isDirectory()) return [];
    return entry.name.endsWith('.lock') ? [path] : lockDirs(path);
  });
}

describe('ctx unit records under an unreadable record file', () => {
  it.skipIf(ROOT_USER)('[the-engine-r21] load, note add, and scope begin refuse rc 2 within the bound with the storage line and leave no lock or stage', async ({ onTestFinished }) => {
    const sb = stage('posix', 'records-unreadable');
    plantUnitDeclarations(sb);
    await must(unit(sb, 'begin', 'u', '--objective=the unreadable unit'));
    chmodPlant(join(sb, RECORD_ROOT, 'u.md'), 0o000, 0o644, onTestFinished);
    const cases: readonly [string[], string][] = [
      [['unit', 'load', 'u'], "load: error: cannot read key 'u' in namespace 'unit' (ERR_STORAGE_READ)\n"],
      [['unit', 'note', 'add', 'u', '--what=x'], "note.add: error: cannot read key 'u' in namespace 'unit' (ERR_STORAGE_READ)\n"],
      [['unit', 'scope', 'begin', 'u', 's', '--objective=o'], "scope.begin: error: cannot read key 'u' in namespace 'unit' (ERR_STORAGE_READ)\n"],
    ];
    for (const [argv, line] of cases) {
      const label = argv.join(' ');
      const r = await run(sb, argv, { timeout: 10_000 });
      expect({ argv: label, code: r.code, stdout: r.stdout, stderr: r.stderr }).toEqual({ argv: label, code: 2, stdout: '', stderr: line });
      expect(existsSync(lockPath(sb, unitLock('u'))), `${label} leaves no unit lock`).toBe(false);
      expect(lockDirs(lockPath(sb, '')), `${label} leaves no lock folder`).toEqual([]);
      const tmp = readdirSync(join(sb, '.contexture/tmp'));
      expect(tmp.filter((name) => name.startsWith('store-batch.'))).toEqual([]);
      const drawer = readdirSync(join(sb, '.contexture'));
      expect(drawer.filter((name) => name.startsWith('config.tmp.'))).toEqual([]);
    }
  });
});
