import { existsSync } from 'node:fs';
import { join, relative } from 'node:path';
import { expect, describe, it } from 'vitest';
import { exec } from '../support/exec';
import { NATIVE_BINARY, PLACED } from '../support/native';
import { archiveName, assemble } from '../support/release';
import { sandbox } from '../support/sandbox';


describe.concurrent('the release archive beside the machine install', () => {
  it('places ctx.exe at every placed path in the Windows archive and no bare placed name', async () => {
    const out = sandbox('installer-archive-windows');
    assemble('x86_64-pc-windows-msvc', NATIVE_BINARY, out);
    const ext = sandbox('installer-archive-windows-extract');
    // The archive name and the extract folder both pass through tar as paths without a colon:
    // GNU tar reads a drive-prefixed argument as a remote host, so the archive is named relative
    // to its own folder. POSIX reads the same bytes.
    const r = await exec('tar', ['-xzf', archiveName('x86_64-pc-windows-msvc'), '-C', relative(out, ext)], { cwd: out });
    expect(r.code, r.stderr).toBe(0);
    for (const rel of PLACED) {
      expect(existsSync(join(ext, `${rel}.exe`)), rel).toBe(true);
      expect(existsSync(join(ext, rel)), rel).toBe(false);
    }
  });
});
