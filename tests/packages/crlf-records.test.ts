import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, extPath, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// The installer and the uninstaller read an install record, an extension manifest, and a kept
// declaration's origin alike in LF and CRLF; what they write is LF.

const sandbox = () => stage('posix', 'pkg-crlf');
const CRLF = (lf: string): string => lf.replace(/\r?\n/g, '\r\n');
const toCrlf = (file: string): void => writeFileSync(file, CRLF(readFileSync(file, 'utf8')));
const ctx = (sb: string, args: readonly string[], input = ''): Promise<Run> => exec(CTX, args, { cwd: sb, input, timeout: 600_000 });
// a run's stderr: nothing, or the composer's note that the law layer changed
const quiet = (r: Run): void => expect([r.code, r.stderr.replace(/^compose: composed AGENTS\.generated\.md\n$/, '')]).toEqual([0, '']);
const ext = (sb: string): string => treeState(extPath(sb)).split('\n').filter((l) => !l.startsWith('.state')).join('\n');

function memosPkg(sb: string, name = 'pkg-memos'): string {
  const p = newPkg(sb, name);
  const dir = join(p, '.contexture/extensions/modules/memos');
  put(join(dir, 'module'), `# summary: the memos module of ${name}\n# version: 1.0.0\n# command: put scripts/put\n# description:\n# A memo fixture module.\n`);
  put(join(dir, 'data'), 'key: <a>/<b>\n');
  put(join(dir, 'scripts/put'), '#!/bin/sh\nm=${0%/scripts/*}\nns=${m##*/}\n{ printf "action=put\\nkey=%s\\nvalue_b64=" "$1"; base64 | tr -d "\\n"; printf "\\n"; } | (cd "${CTX_ROOT:?}" && ./.contexture/storage/scripts/driver-resolver store.batch "$ns") >/dev/null || exit $?\nprintf "%s\\n" "$ns"\n', 0o755);
  writeManifest(p);
  return p;
}

describe.concurrent('CRLF install records, manifests, and kept origins read as their LF twins', () => {
  it('[the-engine-r22] a reinstall over an install record of CRLF lines is an update that keeps the recorded alias, and writes the record LF', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-crlf');
    addModule(p, 'alpha');
    addModule(p, 'beta');
    writeManifest(p);
    expect((await ctx(sb, ['extension', 'install', p, '--as=beta=gamma'])).code).toBe(0);
    const lf = recordText(sb, 'pkg-crlf');
    const files = ext(sb);
    toCrlf(recordPath(sb, 'pkg-crlf'));
    const r = await ctx(sb, ['extension', 'install', p]);
    quiet(r);
    expect(r.stdout).toMatch(/\(\d+ files: 0 added, \d+ updated; 0 stale removed, 0 preserved\)\n$/);
    expect(recordText(sb, 'pkg-crlf')).toBe(lf);
    expect(ext(sb)).toBe(files);
  });

  it('[the-engine-r22] an uninstall over an install record of CRLF lines removes every recorded file, none read as already absent', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-crlf');
    addModule(p, 'alpha');
    writeManifest(p);
    expect((await ctx(sb, ['extension', 'install', p])).code).toBe(0);
    const n = recordText(sb, 'pkg-crlf').split('\n').filter((l) => l.startsWith('file ')).length;
    toCrlf(recordPath(sb, 'pkg-crlf'));
    const r = await ctx(sb, ['extension', 'uninstall', 'pkg-crlf']);
    quiet(r);
    expect(r.stdout).toBe(`extension-uninstall: removed pkg-crlf from .contexture/extensions (${n} removed, 0 preserved, 0 already absent)\n`);
    expect(existsSync(extPath(sb, 'modules/alpha'))).toBe(false);
  });

  it('[modules-r16] an extension manifest of CRLF lines installs as its LF twin: the same files, record, and lines', async () => {
    const lfBox = sandbox();
    const crlfBox = sandbox();
    const run = async (sb: string, crlf: boolean): Promise<[Run, string, string]> => {
      const p = newPkg(sb, 'pkg-mf');
      addModule(p, 'alpha');
      writeManifest(p);
      if (crlf) toCrlf(join(p, 'manifest'));
      const r = await ctx(sb, ['extension', 'install', p]);
      return [r, recordText(sb, 'pkg-mf'), ext(sb)];
    };
    const [lf, crlf] = await Promise.all([run(lfBox, false), run(crlfBox, true)]);
    expect(lf[0].code).toBe(0);
    expect([crlf[0].code, crlf[0].stdout, crlf[0].stderr]).toEqual([lf[0].code, lf[0].stdout, lf[0].stderr]);
    expect(crlf[1]).toBe(lf[1]);
    expect(crlf[2]).toBe(lf[2]);
  });

  it('[modules-r15] a kept declaration whose origin holds CRLF lines returns with its package, and the record it lands is LF', async () => {
    const sb = sandbox();
    const p = memosPkg(sb);
    expect((await ctx(sb, ['extension', 'install', p])).code).toBe(0);
    expect((await ctx(sb, ['memos', 'put', 'a/b'], 'one\n')).code).toBe(0);
    expect((await ctx(sb, ['extension', 'uninstall', 'pkg-memos', '--keep-data'])).code).toBe(0);
    toCrlf(extPath(sb, '.state/retained/memos/origin'));
    const r = await ctx(sb, ['extension', 'install', p]);
    quiet(r);
    expect(r.stdout).toContain('extension-install: took back the kept data of memos\n');
    expect(recordText(sb, 'pkg-memos')).not.toContain('\r');
    expect(existsSync(extPath(sb, '.state/retained/memos'))).toBe(false);
  });

  it('[modules-r15] the kept data of an extension no longer installed, its origin holding CRLF lines, is deleted by the extension\'s name', async () => {
    const sb = sandbox();
    const p = memosPkg(sb);
    expect((await ctx(sb, ['extension', 'install', p])).code).toBe(0);
    expect((await ctx(sb, ['memos', 'put', 'a/b'], 'one\n')).code).toBe(0);
    expect((await ctx(sb, ['extension', 'uninstall', 'pkg-memos', '--keep-data'])).code).toBe(0);
    toCrlf(extPath(sb, '.state/retained/memos/origin'));
    const r = await ctx(sb, ['extension', 'uninstall', 'pkg-memos', '--delete-data']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, "extension-uninstall: deleted 1 key of memos\nextension-uninstall: deleted the kept data of 'pkg-memos', which is not installed\n", '']);
    expect(existsSync(extPath(sb, '.state/retained/memos'))).toBe(false);
  });
});
