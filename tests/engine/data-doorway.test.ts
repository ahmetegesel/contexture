import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { expect } from 'vitest';
import { dataLock, lockPath, namespaceLock, placed } from '../support/drawer';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { addModule, installPkg, newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run, unit, waitFor } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals');


// ctx _data, the private doorway a module's own programs reach their drawer through: answered
// before discovery and named in no help or law, the caller known by CTX_MODULE and its folder by
// CTX_MODULE_DIR, the namespace its own data file's, and every operation at the storage core's
// resolver, so every gate, the uninstall answer, and the storage move cover the drawer. Each
// condition case pairs its green with the refusal that reads red, and the last case proves a hook
// fired by another module's verb writes its own drawer with its own tag.

const DATA = ['# the notes module\'s own drawer', 'root: .contexture/notes', 'key: <id>', 'field: what: required block', 'field: why: optional block', 'field: status: optional line one-of OPEN|DONE default OPEN', 'field: tags: optional line', ''].join('\n');

// notes: a workspace module declaring its drawer and one verb, the caller every case speaks as
function notes(sb: string, name = 'notes'): string {
  const md = writeModule(sb, 'modules', name, { manifest: '# summary: a module with a drawer of its own\n# data-format: 1', files: { data: DATA } });
  return md;
}

const tag = (sb: string, ns = 'notes'): Record<string, string> => ({ CTX_MODULE: ns, CTX_MODULE_DIR: join(sb, `.contexture/modules/${ns}`) });

function data(sb: string, args: readonly string[], { input = '', env = {}, timeout }: { input?: string | Buffer; env?: Record<string, string>; timeout?: number } = {}) {
  return run(sb, ['_data', ...args], { input, env: { ...tag(sb), ...env }, timeout });
}

const sha = (v: string | Buffer): string => createHash('sha256').update(v).digest('hex');
describe.concurrent('ctx _data: the conditions', () => {
  it.skipIf(process.platform === 'win32')('refuses the condition, writing nothing, when a stored key cannot be read, under both drivers (POSIX only: a Windows read-only attribute denies no read)', async () => {
    for (const driver of ['posix', 'fixture'] as const) {
      const sb = stage(driver, `data-cond-read-${driver}`);
      notes(sb);
      expect((await data(sb, ['put', 'race'], { input: 'old\n' })).code).toBe(0);
      const stored = join(sb, placed(driver, '.contexture/notes'), 'race');
      chmodSync(stored, 0o000);
      const cond = await data(sb, ['put', 'race', '--if-match=absent'], { input: 'new\n' });
      expect([cond.code, cond.stderr]).toEqual([2, "store.cond: error: cannot read key 'race' in namespace 'notes' (ERR_STORAGE_READ)\n"]);
      const batch = await data(sb, ['batch'], { input: 'action=put\nkey=race\nif-match=absent\nvalue_b64=bmV3Cg==\n' });
      expect([batch.code, batch.stderr]).toEqual([2, "store.batch: error: action 1 (put 'race'): cannot read key 'race' in namespace 'notes' (ERR_STORAGE_READ)\n"]);
      chmodSync(stored, 0o600);
      expect(readFileSync(stored, 'utf8')).toBe('old\n');
    }
  });
  it('excludes a plain writer at a barrier under an external driver: store.cond holds the namespace lock across its read and its write', { timeout: 120_000 }, async () => {
    const sb = stage('fixture', 'data-cond-race-fixture');
    notes(sb);
    expect((await data(sb, ['put', 'race'], { input: 'old\n' })).code).toBe(0);
    // the driver holds its conditional read until go: the interleaving is set, never timed
    const hold = join(sb, 'cond-hold');
    mkdirSync(hold);
    const cond = data(sb, ['put', 'race', `--if-match=${sha('old\n')}`], { input: 'cond\n', env: { FIXTURE_COND_HOLD: hold }, timeout: 60_000 });
    expect(await waitFor(() => existsSync(join(hold, 'ready')), 20_000)).toBe(true);
    const started = join(hold, 'plain.started');
    const done = join(hold, 'plain.done');
    const resolver = join(sb, '.contexture/storage/scripts/driver-resolver');
    const plain = exec('sh', ['-c', `printf started > '${started}'; '${resolver}' store.put notes race; printf %s $? > '${done}'`], { cwd: sb, input: 'plain\n', env: { CTX_ROOT: sb }, timeout: 60_000 });
    expect(await waitFor(() => existsSync(started), 20_000)).toBe(true);
    // a plain put of the same driver waits for the namespace lock the condition holds, so it
    // cannot land between the conditional read and write; the key still reads the value it read
    expect(await waitFor(() => existsSync(done), 2_000)).toBe(false);
    expect((await data(sb, ['get', 'race'])).stdout).toBe('old\n');
    writeFileSync(join(hold, 'go'), 'go\n');
    expect((await cond).code).toBe(0);
    const landed = await plain;
    expect([landed.code, readFileSync(done, 'utf8')]).toEqual([0, '0']);
    expect((await data(sb, ['get', 'race'])).stdout).toBe('plain\n');
  });
  it('checks the same conditions under an external driver in the driver\'s own store.cond, one call under its namespace lock, and answers root empty', async () => {
    const sb = stage('fixture', 'data-fixture');
    notes(sb);
    expect(await data(sb, ['root'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","root":""}\n' });
    expect((await data(sb, ['put', 'e1'], { input: 'ext one\n' })).code).toBe(0);
    const twin = await data(sb, ['put', 'e1', '--if-match=absent'], { input: 'ext two\n' });
    expect([twin.code, twin.stderr]).toEqual([1, "store.cond: error: key 'e1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"]);
    expect((await data(sb, ['put', 'e1', `--if-match=${sha('ext one\n')}`], { input: 'ext two\n' })).code).toBe(0);
    const stale = await data(sb, ['put', 'e1', `--if-match=${sha('ext one\n')}`], { input: 'ext three\n' });
    expect([stale.code, stale.stderr]).toEqual([1, "store.cond: error: key 'e1' changed since the read (ERR_CONFLICT)\n"]);
    expect((await data(sb, ['get', 'e1'])).stdout).toBe('ext two\n');
    const batch = await data(sb, ['batch'], { input: `action=put\nkey=b1\nif-match=absent\nvalue_b64=YQo=\n` });
    expect(batch.code).toBe(0);
    const batchStale = await data(sb, ['batch'], { input: `action=put\nkey=b1\nif-match=${sha('q\n')}\nvalue_b64=YQo=\n` });
    expect([batchStale.code, batchStale.stderr]).toEqual([1, "store.batch: error: action 1 (put 'b1'): key 'b1' changed since the read (ERR_CONFLICT)\n"]);
    // the core takes no lock of its own: the condition is the driver's, under its namespace lock
    expect(existsSync(dirname(lockPath(sb, dataLock('notes'))))).toBe(false);
    expect(existsSync(lockPath(sb, namespaceLock('notes')))).toBe(false);
  });
  it('refuses a batch condition line naming no fingerprint, a second one, or one outside an action, under both drivers', async () => {
    for (const driver of ['posix', 'fixture'] as const) {
      const sb = stage(driver, `data-wire-${driver}`);
      notes(sb);
      const fp = sha('a\n');
      const empty = await data(sb, ['batch'], { input: 'action=put\nkey=k\nif-match=\nvalue_b64=YQo=\n' });
      expect([empty.code, empty.stderr]).toEqual([1, "store.batch: error: action 1 (put 'k'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n"]);
      const duplicate = await data(sb, ['batch'], { input: `action=put\nkey=k\nif-match=${fp}\nif-match=${fp}\nvalue_b64=YQo=\n` });
      expect([duplicate.code, duplicate.stderr]).toEqual([1, "store.batch: error: action 1 (put 'k'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)\n"]);
      const outside = await data(sb, ['batch'], { input: `if-match=${fp}\naction=put\nkey=k\nvalue_b64=YQo=\n` });
      expect([outside.code, outside.stderr]).toEqual([1, "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)\n"]);
      expect((await data(sb, ['get', 'k'])).code).toBe(1);
    }
  });
});
describe.concurrent('ctx _data: the coverage the drawer inherits', () => {
  it('proves a non shell extension: a Node load-end hook fired by ctx unit load writes its own drawer with its own tag', async () => {
    const sb = stage('posix', 'data-hook');
    const pkg = newPkg(sb, 'pkg-noded');
    addModule(pkg, 'noded', true);
    const dir = join(pkg, '.contexture/extensions/modules/noded');
    put(join(dir, 'module'), '# summary: a node extension with a drawer\n# hook: load-end node {module}/hooks/end.mjs\n# data-format: 1\n');
    put(join(dir, 'data'), 'root: .contexture/noded\nkey: <id>\n');
    put(
      join(dir, 'hooks', 'end.mjs'),
      [
        '#!/usr/bin/env node',
        "import { spawnSync } from 'node:child_process';",
        "import { writeFileSync } from 'node:fs';",
        "const bin = process.env.CTX_BIN;",
        "const note = `hook body from ${process.env.CTX_MODULE}\\n`;",
        "const r = spawnSync(bin, ['_data', 'put', 'hook-note'], { input: note, encoding: 'utf8' });",
        "writeFileSync('hook.json', JSON.stringify({ module: process.env.CTX_MODULE, dir: process.env.CTX_MODULE_DIR, code: r.status, stderr: r.stderr, stdout: r.stdout }));",
        '',
      ].join('\n'),
      0o755,
    );
    writeManifest(pkg, '1.0.0', ['node']);
    const installed = await installPkg(sb, pkg, '1.0.0', ['node']);
    expect(installed.code, installed.stderr).toBe(0);
    expect((await unit(sb, 'bootstrap', 'demo', 'a unit to load')).code).toBe(0);
    const first = await unit(sb, 'load', 'demo');
    const last = 1 + Number(/\((\d+) pages? remain\)/.exec(first.stdout)?.[1] ?? 0);
    const load = await unit(sb, 'load', 'demo', String(last));
    expect([load.code, load.stdout.includes('LOAD COMPLETE')]).toEqual([0, true]);
    const noted = JSON.parse(readFileSync(join(sb, 'hook.json'), 'utf8'));
    expect(noted).toMatchObject({ module: 'noded', dir: join(resolve(sb), '.contexture/extensions/modules/noded'), code: 0 });
    expect(noted.stdout).toBe('{"namespace":"noded","key":"hook-note"}\n');
    const back = await run(sb, ['_data', 'get', 'hook-note'], { env: { CTX_MODULE: 'noded', CTX_MODULE_DIR: join(sb, '.contexture/extensions/modules/noded') } });
    expect([back.code, back.stdout]).toEqual([0, 'hook body from noded\n']);
  });
});
