import { type ChildProcess, spawn } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, launch, type Run } from '../support/exec';
import { addFile, extPath, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { ROOT_USER } from '../support/plants';
import { killIfOurs } from '../support/procs';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals', 'exits');


// a feature install stopped by HUP, INT, or TERM after its record lands, and a feature uninstall
// stopped after its removal: each exits 129, 130, or 143 with one line naming the state and the
// way forward, the install's extension line unwritten and the uninstall's still in the workspace

const PKG = 'pkg-signal';
const NS = 'memos';
const ctx = (sb: string, args: readonly string[], input = ''): Promise<Run> => exec(CTX, args, { cwd: sb, input, timeout: 600_000 });
const state = (sb: string): string => extPath(sb, '.state');
const stages = (sb: string): string[] => (existsSync(state(sb)) ? readdirSync(state(sb)).filter((n) => n.startsWith('.stage.')) : []);
const scratch = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('pkg-install.') || n.startsWith('pkg-uninstall.'));

const CRC = new Uint32Array(256);
for (let i = 0; i < 256; i++) {
  let c = i << 24;
  for (let k = 0; k < 8; k++) c = c & 0x80000000 ? (c << 1) ^ 0x04c11db7 : c << 1;
  CRC[i] = c >>> 0;
}
function cksum(buf: Buffer): string {
  let c = 0;
  for (const b of buf) c = ((c << 8) ^ CRC[((c >>> 24) ^ b) & 0xff]) >>> 0;
  let n = buf.length;
  while (n !== 0) {
    c = ((c << 8) ^ CRC[((c >>> 24) ^ (n & 0xff)) & 0xff]) >>> 0;
    n = Math.floor(n / 256);
  }
  return `${(~c) >>> 0}:${buf.length}`;
}
const perm = (mode: number): string => {
  const bit = (m: number, c: string): string => (mode & m ? c : '-');
  return `${bit(0o400, 'r')}${bit(0o200, 'w')}${bit(0o100, 'x')}${bit(0o040, 'r')}${bit(0o020, 'w')}${bit(0o010, 'x')}${bit(0o004, 'r')}${bit(0o002, 'w')}${bit(0o001, 'x')}`;
};

function recordConsistent(sb: string): void {
  const lines = (existsSync(recordPath(sb, PKG)) ? recordText(sb, PKG) : '').split('\n').filter((l) => l.startsWith('file '));
  expect(lines.length).toBeGreaterThan(0);
  for (const l of lines) {
    const [, mode, crc, path] = l.split(' ');
    const p = join(sb, path);
    expect(existsSync(p), `recorded ${path} is absent`).toBe(true);
    expect(`${perm(statSync(p).mode & 0o777)} ${cksum(readFileSync(p))}`, `recorded ${path} changed`).toBe(`${mode} ${crc}`);
  }
}

function pkg(sb: string): string {
  const p = newPkg(sb, PKG);
  const dir = join(p, '.contexture/extensions/modules', NS);
  put(join(dir, 'module'), `# summary: the ${NS} module of ${PKG}\n# version: 1.0.0\n# command: put scripts/put\n# hook: install sh {module}/install\n# description:\n# A memo fixture module.\n`);
  put(join(dir, 'data'), 'key: <a>/<b>\n');
  put(join(dir, 'scripts/put'), '#!/bin/sh\nm=${0%/scripts/*}\nns=${m##*/}\n{ printf "action=put\\nkey=%s\\nvalue_b64=" "$1"; base64 | tr -d "\\n"; printf "\\n"; } | (cd "${CTX_ROOT:?}" && ./.contexture/storage/scripts/driver-resolver store.batch "$ns") >/dev/null || exit $?\n', 0o755);
  // the module install hook opens a window after the record lands and the stage is gone
  put(join(dir, 'install'), '#!/bin/sh\necho ran > "$CTX_ROOT/hook-ran"\nsleep 1\n', 0o755);
  writeManifest(p, '1.0.0', ['sh']);
  return p;
}

async function waitFor(check: () => boolean, ms = 60_000): Promise<boolean> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (check()) return true;
    await new Promise((r) => setTimeout(r, 1));
  }
  return check();
}

// the engine's pid sent the signal once the condition stands, from a watcher process so the
// test's event loop never delays the signal
const whenGone = (p: string, pid: number, sig: string): ChildProcess =>
  spawn('/bin/sh', ['-c', `while [ -e "$1" ]; do :; done; ${killIfOurs('$3', '$2')}`, 'sh', p, String(pid), sig], { stdio: 'ignore' });

describe.skipIf(process.platform === 'win32' || ROOT_USER)('a feature extension run stopped by a signal names the state and the way forward', { concurrent: false }, () => {
  for (const [sig, code] of [
    ['HUP', 129],
    ['INT', 130],
    ['TERM', 143],
  ] as const) {
    it(`[the-engine-r-pk2sg] an install stopped by ${sig} after its record lands exits ${code} with the extension installed and undeclared, its remaining hooks and compose unrun, and the install again finishes`, { timeout: 300_000 }, async () => {
      const sb = stage('posix', `installer-signal-${sig}`);
      const root = pkg(sb);
      const launched = launch(CTX, ['extension', 'install', root], { cwd: sb });
      expect(await waitFor(() => existsSync(join(sb, 'hook-ran')))).toBe(true);
      launched.signal(`SIG${sig}`);
      const r = await launched.result;
      expect(r.code).toBe(code);
      expect(r.stderr).toContain(`extension-install: stopped by a signal after the record landed: '${PKG}' is installed and its extension line is not written`);
      expect(r.stderr).toContain(`run ctx extension install ${PKG} again to finish`);
      expect(existsSync(recordPath(sb, PKG)), 'the record stands').toBe(true);
      recordConsistent(sb);
      const conf = existsSync(join(sb, '.contexture/config')) ? readFileSync(join(sb, '.contexture/config'), 'utf8') : '';
      expect(conf).not.toMatch(new RegExp(`^extension\\.${PKG}:`, 'm'));
      expect(stages(sb), 'the stage is gone').toEqual([]);
      expect(scratch(sb), 'the scratch is gone').toEqual([]);
      const again = await ctx(sb, ['extension', 'install', root]);
      expect(again.code, again.stderr).toBe(0);
      expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toMatch(new RegExp(`^extension\\.${PKG}:`, 'm'));
      recordConsistent(sb);
    });
  }

  for (const [sig, code] of [
    ['HUP', 129],
    ['INT', 130],
    ['TERM', 143],
  ] as const) {
    it(`[the-engine-r-pk2sg] an uninstall stopped by ${sig} after its removal exits ${code} with the extension removed and still declared, its data delete and compose unrun, and the next run settles it`, { timeout: 300_000 }, async () => {
      const sb = stage('posix', `installer-signal-out-${sig}`);
      const root = pkg(sb);
      expect((await ctx(sb, ['extension', 'install', root])).code).toBe(0);
      for (let i = 0; i < 300; i++) put(join(sb, NS, 'a', `k${i}`), 'x\n');
      rmSync(join(sb, 'hook-ran'));
      const launched = launch(CTX, ['extension', 'uninstall', PKG, '--delete-data'], { cwd: sb });
      const watcher = whenGone(recordPath(sb, PKG), launched.child.pid ?? 0, sig);
      const r = await launched.result;
      watcher.kill('SIGKILL');
      expect([129, 130, 143]).toContain(r.code);
      expect(r.code).toBe(code);
      expect(r.stderr).toContain(`extension-uninstall: stopped by a signal after the extension was removed: its files and record are gone, and its extension line stays in the workspace configuration`);
      expect(r.stderr).toContain(`run ctx extension install ${PKG} again to make the declaration true, or remove that line to finish the uninstall`);
      expect(existsSync(recordPath(sb, PKG)), 'the record is gone').toBe(false);
      expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toMatch(new RegExp(`^extension\\.${PKG}:`, 'm'));
      expect(stages(sb).length, 'the stage waits for the next run').toBe(1);
      const next = await ctx(sb, ['extension', 'uninstall', PKG, '--delete-data']);
      expect([0, 1]).toContain(next.code);
      expect(stages(sb), 'the next run settles the stage').toEqual([]);
      expect(scratch(sb), 'the scratch is gone').toEqual([]);
      expect(treeState(join(sb, NS)), 'the data deletes finished').toBe('');
    });
  }
});
