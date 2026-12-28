import { type ChildProcess, spawn, spawnSync } from 'node:child_process';
import { chmodSync, existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, launch, type Run } from '../support/exec';
import { addModule, extPath, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { ROOT_USER } from '../support/plants';
import { killGroupIfOurs } from '../support/procs';
import { fresh, seedSteps } from '../support/snapshot';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals');


// the extension overlay's note edges: a torn note is settled instead of left, a dead note is settled
// by a bare install of the declared packages, and a wide package at its own kill instants lands
// the same world it lands when it runs whole

const PKG = 'pkg-settle';
const NS = 'memos';
const ctx = (sb: string, args: readonly string[], input = ''): Promise<Run> => exec(CTX, args, { cwd: sb, input, timeout: 600_000 });
const install = (sb: string): Promise<Run> => ctx(sb, ['extension', 'install', join(sb, 'catalog', PKG)]);
const ext = (sb: string): string => extPath(sb);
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
const fileState = (p: string): string => `${perm(statSync(p).mode & 0o777)} ${cksum(readFileSync(p))}`;
const recordFiles = (sb: string): { mode: string; crc: string; path: string }[] =>
  (existsSync(recordPath(sb, PKG)) ? recordText(sb, PKG) : '')
    .split('\n')
    .filter((l) => l.startsWith('file '))
    .map((l) => {
      const [, mode, crc, path] = l.split(' ');
      return { mode, crc, path };
    });

function recordConsistent(sb: string): void {
  const files = recordFiles(sb);
  for (const f of files) {
    const p = join(sb, f.path);
    expect(existsSync(p), `recorded ${f.path} is absent`).toBe(true);
    expect(fileState(p), `recorded ${f.path} changed`).toBe(`${f.mode} ${f.crc}`);
  }
  const recorded = new Set(files.map((f) => f.path));
  const walk = (d: string): void => {
    for (const n of readdirSync(d)) {
      const p = join(d, n);
      const rel = p.slice(sb.length + 1);
      if (rel.startsWith('.contexture/extensions/.state')) continue;
      if (statSync(p).isDirectory()) {
        walk(p);
        continue;
      }
      expect(recorded.has(rel), `${rel} is not recorded`).toBe(true);
    }
  };
  if (existsSync(ext(sb))) walk(ext(sb));
}

function build(sb: string, version = '1.0.0'): string {
  const p = newPkg(sb, PKG);
  const dir = join(p, '.contexture/extensions/modules', NS);
  put(join(dir, 'module'), `# summary: the ${NS} settle module\n# version: ${version}\n# command: put scripts/put\n# description:\n# A settle fixture module.\n`);
  put(join(dir, 'data'), 'key: <a>/<b>\n');
  put(join(dir, 'scripts/put'), '#!/bin/sh\nm=${0%/scripts/*}\nns=${m##*/}\n{ printf "action=put\\nkey=%s\\nvalue_b64=" "$1"; base64 | tr -d "\\n"; printf "\\n"; } | (cd "${CTX_ROOT:?}" && ./.contexture/storage/scripts/driver-resolver store.batch "$ns") >/dev/null || exit $?\n', 0o755);
  writeManifest(p, version);
  return p;
}

function deadPid(): number {
  const r = spawnSync(process.execPath, ['-e', 'process.exit(0)']);
  return r.pid ?? 99999999;
}

async function installed(sb: string): Promise<void> {
  expect((await install(sb)).code).toBe(0);
}

describe.skipIf(process.platform === 'win32' || ROOT_USER)('the extension overlay note and its edges', { concurrent: false }, () => {
  it('[the-engine-r-pk1cr] a torn note body is settled, not left behind', async () => {
    const sb = stage('posix', 'settle-torn-body');
    build(sb);
    await installed(sb);
    const dead = deadPid();
    const body = [
      `package-stage 1 install ${dead} - ${PKG} ${sb}`,
      `rec prior ${cksum(readFileSync(recordPath(sb, PKG)))}`,
      'rec new 1:1',
      'stash drop no',
      `file put rw-r--r-- ${cksum(Buffer.from('x\n'))} - .contexture/extensions/modules/${NS}/ghost`,
    ].join('\n');
    put(join(state(sb), `.stage.${dead}`, 'plan'), body);
    const again = await install(sb);
    expect(again.code, again.stderr).toBe(0);
    expect(stages(sb), 'the torn note stage is left').toEqual([]);
    recordConsistent(sb);
  });

  it('[the-engine-r-pk1cr] a torn note header is settled, not left behind', async () => {
    const sb = stage('posix', 'settle-torn-head');
    build(sb);
    await installed(sb);
    const dead = deadPid();
    put(join(state(sb), `.stage.${dead}`, 'plan'), 'package-stage 1 install');
    const again = await install(sb);
    expect(again.code, again.stderr).toBe(0);
    expect(stages(sb), 'the torn header stage is left').toEqual([]);
    recordConsistent(sb);
  });

  it('[the-engine-r-pk1cr] a bare install settles a declared extension dead note before its preflight', async () => {
    const sb = stage('posix', 'settle-bare');
    build(sb);
    const pb = newPkg(sb, 'pkg-b');
    put(join(pb, '.contexture/extensions/rhythms/rb.md'), '@rhythm rb\n  use when: never\n  activation: propose\n  1. STEP: b\n');
    writeManifest(pb, '1.0.0');
    const config = join(sb, '.contexture/config');
    const lines = existsSync(config) ? readFileSync(config, 'utf8').replace(/\n+$/, '') : '';
    put(config, `${lines}${lines ? '\n' : ''}extension.${PKG}: ./catalog/${PKG}\nextension.pkg-b: ./catalog/pkg-b\n`);
    const dead = deadPid();
    put(join(state(sb), `.stage.${dead}`, 'plan'), [`package-stage 1 install ${dead} - ${PKG} ${sb}`, 'rec prior -', 'rec new 9:9', 'stash drop no'].join('\n') + '\n');
    const r = await ctx(sb, ['extension', 'install']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain(`settled the dead run of '${PKG}'`);
    expect(existsSync(recordPath(sb, PKG))).toBe(true);
    expect(existsSync(recordPath(sb, 'pkg-b'))).toBe(true);
    expect(stages(sb)).toEqual([]);
    expect(scratch(sb)).toEqual([]);
  });

  it('[the-engine-r-pk1cr] an uninstall killed after its record with the data file changed is finished by the settle', { timeout: 300_000 }, async () => {
    const sb = stage('posix', 'settle-changed-data');
    build(sb);
    await installed(sb);
    const data = extPath(sb, `modules/${NS}/data`);
    chmodSync(data, 0o600);
    for (let i = 0; i < 300; i++) put(join(sb, NS, 'a', `k${i}`), 'x\n');
    const launched = launch(CTX, ['extension', 'uninstall', PKG, '--delete-data'], { cwd: sb });
    const pid = launched.child.pid ?? 0;
    const rec = recordPath(sb, PKG);
    const w: ChildProcess = spawn('/bin/sh', ['-c', `while [ -e "$1" ]; do :; done; ${killGroupIfOurs('$2')}`, 'sh', rec, String(pid)], { stdio: 'ignore' });
    const r = await launched.result;
    w.kill('SIGKILL');
    expect([0, 137]).toContain(r.code);
    expect(existsSync(rec), 'the record went before the kill').toBe(false);
    const next = await ctx(sb, ['extension', 'uninstall', PKG, '--delete-data']);
    expect([0, 1], next.stderr).toContain(next.code);
    expect(stages(sb), 'the settle left the stage').toEqual([]);
    expect(existsSync(data), 'the changed data file is left unrecorded').toBe(false);
    expect(treeState(join(sb, NS)), 'the keys are left').toBe('');
  });

  it('[the-engine-r-pk1cr] a stage named with the run own pid is swept, not refused as its own', async () => {
    const sb = stage('posix', 'settle-self-stage');
    build(sb);
    const root = join(sb, 'catalog', PKG);
    const script = `mkdir -p .contexture/extensions/.state/.stage.$$/files && exec '${CTX}' extension install '${root}'`;
    const r = await exec('/bin/sh', ['-c', script], { cwd: sb, timeout: 600_000 });
    expect(r.code, r.stderr).toBe(0);
    expect(stages(sb), 'the stage named with the run own pid still stands').toEqual([]);
    recordConsistent(sb);
  });

  it('[the-engine-r-pk1cr] a changed recorded file is preserved across an uninstall and its settle', { timeout: 300_000 }, async () => {
    const sb = stage('posix', 'settle-changed-file');
    build(sb);
    await installed(sb);
    const script = join(ext(sb), `modules/${NS}/scripts/put`);
    put(script, `${readFileSync(script, 'utf8')}# edited after install\n`, 0o755);
    const launched = launch(CTX, ['extension', 'uninstall', PKG, '--delete-data'], { cwd: sb });
    const pid = launched.child.pid ?? 0;
    const gone = spawn('/bin/sh', ['-c', `while [ -e "$1" ]; do :; done; ${killGroupIfOurs('$2')}`, 'sh', join(ext(sb), `modules/${NS}/module`), String(pid)], { stdio: 'ignore' });
    const r = await launched.result;
    gone.kill('SIGKILL');
    expect([0, 137]).toContain(r.code);
    const next = await ctx(sb, ['extension', 'uninstall', PKG, '--delete-data']);
    expect([0, 1], next.stderr).toContain(next.code);
    expect(stages(sb), 'the settle left a stage').toEqual([]);
    expect(existsSync(recordPath(sb, PKG)), 'the record is gone').toBe(false);
    expect(existsSync(script), 'the changed file is preserved').toBe(true);
    expect(readFileSync(script, 'utf8'), 'the changed bytes stand').toContain('# edited after install');
    expect(existsSync(join(ext(sb), `modules/${NS}/module`)), 'the unchanged file is gone').toBe(false);
  });

  it('[the-engine-r-pk1cr] a wide upgrade with unicode, a mode, a stale file, and a dropped hook lands the whole run at its instants', { timeout: 600_000 }, async () => {
    const id = 'settle-wide';
    const FILES = Array.from({ length: 12 }, (_, i) => `rhythms/r${String(i).padStart(2, '0')}.md`);
    const steps = seedSteps(id, [
      {
        name: 'before',
        build: async (sb) => {
          const p = build(sb);
          for (let i = 0; i < 12; i++) {
            const stem = `r${String(i).padStart(2, '0')}`;
            put(join(p, '.contexture/extensions', FILES[i]), `@rhythm ${stem}\n  use when: never\n  activation: propose\n  1. STEP: one\n`);
          }
          put(join(p, '.contexture/extensions/rhythms/ru-uni.md'), '@rhythm ru-uni\n  use when: never ü\n  activation: propose\n  1. STEP: one\n');
          put(join(p, '.contexture/extensions/rhythms/stale.md'), '@rhythm stale\n  use when: never\n  activation: propose\n  1. STEP: stale\n');
          put(join(p, 'hooks/uninstall'), '#!/bin/sh\nexit 0\n', 0o755);
          writeManifest(p, '1.0.0');
          expect((await install(sb)).code).toBe(0);
        },
      },
      {
        name: 'up',
        from: 'before',
        build: async (sb) => {
          const p = build(sb, '2.0.0');
          for (let i = 0; i < 12; i++) {
            const stem = `r${String(i).padStart(2, '0')}`;
            put(join(p, '.contexture/extensions', FILES[i]), `@rhythm ${stem}\n  use when: never\n  activation: propose\n  1. STEP: two\n`);
          }
          put(join(p, '.contexture/extensions/rhythms/ru-uni.md'), '@rhythm ru-uni\n  use when: never ü\n  activation: propose\n  1. STEP: two\n');
          put(join(p, '.contexture/extensions/rhythms/r99.md'), '@rhythm r99\n  use when: never\n  activation: propose\n  1. STEP: two\n');
          rmSync(join(p, 'hooks'), { recursive: true, force: true });
          writeManifest(p, '2.0.0');
        },
      },
    ]);
    const up = await steps('up');
    const afterSb = fresh(up);
    expect((await install(afterSb)).code).toBe(0);
    const world = (sb: string): string =>
      `${recordText(sb, PKG)}\n${treeState(ext(sb))
        .split('\n')
        .filter((l) => !l.startsWith('.state'))
        .join('\n')}`;
    const after = world(afterSb);
    const points: { label: string; wait: (dir: string, sb: string, pid: number) => ChildProcess }[] = [
      { label: 'plan +1', wait: (dir, _sb, pid) => spawn('/bin/sh', ['-c', `until [ -e "$1/plan" ]; do :; done; sleep 0.001; ${killGroupIfOurs('$2')}`, 'sh', dir, String(pid)], { stdio: 'ignore' }) },
      { label: 'r00 appeared', wait: (_dir, sb, pid) => spawn('/bin/sh', ['-c', `until [ -e "$1" ]; do :; done; ${killGroupIfOurs('$2')}`, 'sh', join(ext(sb), 'rhythms/r00.md'), String(pid)], { stdio: 'ignore' }) },
      { label: 'unicode appeared', wait: (_dir, sb, pid) => spawn('/bin/sh', ['-c', `until [ -e "$1" ]; do :; done; ${killGroupIfOurs('$2')}`, 'sh', join(ext(sb), 'rhythms/ru-uni.md'), String(pid)], { stdio: 'ignore' }) },
      { label: 'put appeared', wait: (_dir, sb, pid) => spawn('/bin/sh', ['-c', `until [ -e "$1" ]; do :; done; ${killGroupIfOurs('$2')}`, 'sh', join(ext(sb), `modules/${NS}/scripts/put`), String(pid)], { stdio: 'ignore' }) },
      { label: 'stale gone', wait: (_dir, sb, pid) => spawn('/bin/sh', ['-c', `while [ -e "$1" ]; do :; done; ${killGroupIfOurs('$2')}`, 'sh', join(ext(sb), 'rhythms/stale.md'), String(pid)], { stdio: 'ignore' }) },
      { label: 'record v2', wait: (_dir, sb, pid) => spawn('/bin/sh', ['-c', `until grep -q "version 2.0.0" "$1" 2>/dev/null; do :; done; ${killGroupIfOurs('$2')}`, 'sh', recordPath(sb, PKG), String(pid)], { stdio: 'ignore' }) },
      { label: 'done +1', wait: (dir, _sb, pid) => spawn('/bin/sh', ['-c', `until [ -e "$1/done" ]; do :; done; sleep 0.001; ${killGroupIfOurs('$2')}`, 'sh', dir, String(pid)], { stdio: 'ignore' }) },
      { label: 'stage gone', wait: (dir, _sb, pid) => spawn('/bin/sh', ['-c', `while [ -e "$1" ]; do :; done; sleep 0.001; ${killGroupIfOurs('$2')}`, 'sh', dir, String(pid)], { stdio: 'ignore' }) },
    ];
    for (const point of points) {
      const sb = fresh(up);
      const launched = launch(CTX, ['extension', 'install', join(sb, 'catalog', PKG)], { cwd: sb });
      const dir = join(state(sb), `.stage.${launched.child.pid}`);
      const w = point.wait(dir, sb, launched.child.pid ?? 0);
      const r = await launched.result;
      w.kill('SIGKILL');
      expect([0, 137], `${point.label}: rc ${r.code}`).toContain(r.code);
      const next = await install(sb);
      expect(next.code, `${point.label}: ${next.stderr}`).toBe(0);
      expect(stages(sb), `${point.label}: a stage is left`).toEqual([]);
      expect(scratch(sb), `${point.label}: a scratch is left`).toEqual([]);
      expect(world(sb), `${point.label}: the world differs`).toBe(after);
      recordConsistent(sb);
      expect(fileState(join(ext(sb), `modules/${NS}/scripts/put`)), 'the mode rode').toMatch(/^rwx/);
    }
  });

  it('[the-engine-r-pk1cr, CONTAINER_PART] a dead uninstall note carrying a container drop is settled forward, its records removed and its declaration retired', { timeout: 300_000 }, async () => {
    const sb = stage('posix', 'settle-dropcons');
    const p = newPkg(sb, PKG);
    addModule(p, NS, true);
    put(join(p, 'containers/notes'), 'description: "the notes container"\nminting: "generated"\nfields: "title: required line"\n');
    writeManifest(p, '1.0.0', [], [], [['notes', 'containers/notes']]);
    expect((await install(sb)).code).toBe(0);
    const one = await ctx(sb, ['store', 'put', 'notes', '--title=one']);
    const two = await ctx(sb, ['store', 'put', 'notes', '--title=two']);
    expect([one.code, two.code]).toEqual([0, 0]);
    const prior = cksum(readFileSync(recordPath(sb, PKG)));
    rmSync(recordPath(sb, PKG));
    const dead = deadPid();
    const note = [
      `package-stage 1 uninstall ${dead} - ${PKG} ${sb}`,
      `rec prior ${prior}`,
      'rec new -',
      'stash drop no',
      'dropcons notes',
    ].join('\n') + '\n';
    put(join(state(sb), `.stage.${dead}`, 'done'), note);
    const next = await ctx(sb, ['extension', 'uninstall', PKG, '--delete-data']);
    expect([0, 1], next.stderr).toContain(next.code);
    expect(next.stderr).toContain(`settled the dead run of '${PKG}'`);
    expect(next.stderr).toContain('the record was gone, so the removal was finished');
    expect(stages(sb)).toEqual([]);
    const decl = (await ctx(sb, ['store', 'get', 'containers/notes'])).stdout;
    expect(decl).toContain('state: "dropped"');
    expect(decl).toMatch(/retired: "[^"]+"/);
    const goneOne = await ctx(sb, ['store', 'get', `notes/${one.stdout.trim()}`]);
    expect(goneOne.code).toBe(0);
    expect(goneOne.stdout).toBe(`store#notes/${one.stdout.trim()}: removed\n  why: retired before the migration\n  at: \n`);
    const goneTwo = await ctx(sb, ['store', 'get', `notes/${two.stdout.trim()}`]);
    expect(goneTwo.code).toBe(0);
    expect(goneTwo.stdout).toBe(`store#notes/${two.stdout.trim()}: removed\n  why: retired before the migration\n  at: \n`);
  });
});
