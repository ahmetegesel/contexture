import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { expect } from 'vitest';
import { dataLock, lockPath, moveMarker, namespaceLock, placed } from '../support/drawer';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { addModule, installPkg, newPkg, uninstall, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run, unit, waitFor } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes');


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

describe.concurrent('ctx _data: the private doorway', () => {
  it('answers before discovery, outside help and the laws, and refuses a caller ctx did not start', async () => {
    const sb = stage('posix', 'data-surface');
    notes(sb);
    expect((await run(sb, ['compose'])).code).toBe(0);
    expect((await run(sb, ['help', '--all'])).stdout).not.toContain('_data');
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).not.toContain('_data');
    const none = await run(sb, ['_data', 'root'], { env: {} });
    expect([none.code, none.stderr]).toEqual([1, 'ctx _data: error: no caller module: ctx _data serves a module\'s own programs, and ctx names the module it starts one for in CTX_MODULE\n']);
    const noDir = await run(sb, ['_data', 'root'], { env: { CTX_MODULE: 'notes' } });
    expect([noDir.code, noDir.stderr]).toEqual([1, 'ctx _data: error: module \'notes\' has no folder: ctx names the folder it starts a module\'s program in CTX_MODULE_DIR\n']);
    const elsewhere = await run(sb, ['_data', 'root'], { env: { CTX_MODULE: 'notes', CTX_MODULE_DIR: join(sb, '.contexture/modules/other') } });
    expect([elsewhere.code, elsewhere.stderr]).toEqual([1, 'ctx _data: error: the folder CTX_MODULE_DIR names is not module \'notes\': ctx names the module\'s own folder\n']);
  });

  it('refuses a module that declares no data file, naming the file it lacks, and answers a declared module its root and field lines', async () => {
    const sb = stage('posix', 'data-decl');
    writeModule(sb, 'modules', 'bare', { manifest: '# summary: a module with no drawer\n' });
    const r = await run(sb, ['_data', 'root'], { env: { CTX_MODULE: 'bare', CTX_MODULE_DIR: join(sb, '.contexture/modules/bare') } });
    expect([r.code, r.stderr]).toEqual([1, 'ctx _data: error: the module declares no data file: put one beside its manifest, declaring its key pattern, its root, and its fields\n']);
    notes(sb);
    expect(await data(sb, ['root'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","root":".contexture/notes"}\n' });
    expect(await data(sb, ['fields'])).toMatchObject({
      code: 0,
      stdout: '{"namespace":"notes","fields":["what: required block","why: optional block","status: optional line one-of OPEN|DONE default OPEN","tags: optional line"]}\n',
    });
  });

  it('gets one key raw, one or several with --fingerprint, the value a JSON string or base64, an absent key\'s fingerprint the word absent', async () => {
    const sb = stage('posix', 'data-get');
    notes(sb);
    expect((await data(sb, ['put', 'n1'], { input: 'first body\n' })).code).toBe(0);
    expect((await data(sb, ['put', 'bin'], { input: Buffer.from([0xff, 0x00, 0x41]) })).code).toBe(0);
    const raw = await data(sb, ['get', 'n1']);
    expect([raw.code, raw.stdout]).toEqual([0, 'first body\n']);
    const headed = await data(sb, ['get', 'n1', '--raw']);
    expect([headed.code, headed.stdout]).toEqual([0, `fingerprint: ${sha('first body\n')}\nfirst body\n`]);
    const one = await data(sb, ['get', 'n1', '--fingerprint']);
    expect([one.code, one.stdout]).toEqual([0, `{"key":"n1","fingerprint":"${sha('first body\n')}","value":"first body\\n"}\n`]);
    const many = await data(sb, ['get', 'n1', 'gone', 'bin', '--fingerprint']);
    expect(many.code).toBe(0);
    expect(many.stdout.split('\n').filter(Boolean)).toEqual([
      `{"key":"n1","fingerprint":"${sha('first body\n')}","value":"first body\\n"}`,
      '{"key":"gone","fingerprint":"absent"}',
      '{"key":"bin","fingerprint":"' + sha(Buffer.from([0xff, 0x00, 0x41])) + '","value_b64":"/wBB"}',
    ]);
    const both = await data(sb, ['get', 'n1', '--raw', '--fingerprint']);
    expect(both.code).toBe(1);
    expect(both.stderr).toContain('get: choose --fingerprint or --raw, not both');
  });

  it('lists, scans, and searches the drawer through the storage layer\'s one line answers, and deletes a key', async () => {
    const sb = stage('posix', 'data-reads');
    notes(sb);
    await data(sb, ['put', 'n1'], { input: 'the first note\n' });
    await data(sb, ['put', 'n2'], { input: 'a second note\n' });
    expect(await data(sb, ['list'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","keys":["n1","n2"]}\n' });
    expect(await data(sb, ['list', 'n2'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","keys":["n2"]}\n' });
    expect(JSON.parse((await data(sb, ['scan'])).stdout)).toMatchObject({
      namespace: 'notes',
      items: [{ key: 'n1', value_b64: Buffer.from('the first note\n').toString('base64') }, { key: 'n2', value_b64: Buffer.from('a second note\n').toString('base64') }],
    });
    const found = JSON.parse((await data(sb, ['search', 'second'])).stdout);
    expect(found).toMatchObject({ namespace: 'notes', total_matches: 1 });
    expect(found.results[0].key).toBe('n2');
    expect(await data(sb, ['delete', 'n1'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","key":"n1"}\n' });
    expect((await data(sb, ['get', 'n1'])).code).toBe(1);
  });

  it('applies every storage gate through the resolver: help mode, the move freeze, the key rule, and the driver resolution', async () => {
    const sb = stage('posix', 'data-gates');
    notes(sb);
    const help = await data(sb, ['put', 'h1'], { input: 'x\n', env: { CTX_HELP: '1' } });
    expect([help.code, help.stderr]).toEqual([1, 'driver-resolver: ERROR: store.put refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n']);
    const marker = lockPath(sb, moveMarker());
    put(join(marker, 'pid'), `${process.pid}\n`);
    put(join(marker, 'target'), 'posix\n');
    put(join(marker, 'source'), 'fixture\n');
    const frozen = await data(sb, ['put', 'f1'], { input: 'x\n' });
    expect([frozen.code, frozen.stderr]).toEqual([2, 'store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n']);
    expect((await data(sb, ['list'])).code).toBe(0);
    expect(readdirSync(marker)).toEqual(expect.arrayContaining(['pid', 'target', 'source']));
    rmSync(marker, { recursive: true, force: true });
    expect((await data(sb, ['put', 'bad key'], { input: 'x\n' })).stderr).toBe("store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n");
    expect((await data(sb, ['put', 'a/b'], { input: 'x\n' })).stderr).toBe("store.put: error: key 'a/b' does not match the namespace pattern '<id>' (ERR_INVALID_ARGUMENT)\n");
  });
});

describe.concurrent('ctx _data: the conditions', () => {
  it('checks the fingerprint a write was read at and refuses ERR_CONFLICT rc 1 when another run changed the key', async () => {
    const sb = stage('posix', 'data-cond');
    notes(sb);
    expect((await data(sb, ['put', 'c1'], { input: 'one\n' })).code).toBe(0);
    const ok = await data(sb, ['put', 'c1', `--if-match=${sha('one\n')}`], { input: 'two\n' });
    expect([ok.code, ok.stdout]).toEqual([0, '{"namespace":"notes","key":"c1"}\n']);
    const stale = await data(sb, ['put', 'c1', `--if-match=${sha('one\n')}`], { input: 'three\n' });
    expect([stale.code, stale.stderr]).toEqual([1, "store.cond: error: key 'c1' changed since the read (ERR_CONFLICT)\n"]);
    expect((await data(sb, ['get', 'c1'])).stdout).toBe('two\n');
    const gone = await data(sb, ['delete', 'c1', `--if-match=${sha('one\n')}`]);
    expect([gone.code, gone.stderr]).toEqual([1, "store.cond: error: key 'c1' changed since the read (ERR_CONFLICT)\n"]);
    expect((await data(sb, ['delete', 'c1', `--if-match=${sha('two\n')}`])).code).toBe(0);
  });

  it('refuses ERR_ENTITY_EXISTS for --if-match=absent on a stored key and creates the key when it is absent', async () => {
    const sb = stage('posix', 'data-absent');
    notes(sb);
    expect((await data(sb, ['put', 'a1', '--if-match=absent'], { input: 'one\n' })).code).toBe(0);
    const twin = await data(sb, ['put', 'a1', '--if-match=absent'], { input: 'two\n' });
    expect([twin.code, twin.stderr]).toEqual([1, "store.cond: error: key 'a1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"]);
    expect((await data(sb, ['get', 'a1'])).stdout).toBe('one\n');
  });

  it('refuses a conditioned batch whole when any key changed, and lands it when every condition holds', async () => {
    const sb = stage('posix', 'data-batch');
    notes(sb);
    await data(sb, ['put', 'b1'], { input: 'one\n' });
    await data(sb, ['put', 'b2'], { input: 'two\n' });
    const wire = (four: string, five: string) =>
      `action=put\nkey=b1\nif-match=${four}\nvalue_b64=${Buffer.from('four\n').toString('base64')}\naction=delete\nkey=b2\nif-match=${five}\n`;
    const stale = await data(sb, ['batch'], { input: wire(sha('old\n'), sha('two\n')) });
    expect([stale.code, stale.stderr]).toEqual([1, "store.batch: error: action 1 (put 'b1'): key 'b1' changed since the read (ERR_CONFLICT)\n"]);
    expect((await data(sb, ['get', 'b1'])).stdout).toBe('one\n');
    expect((await data(sb, ['get', 'b2'])).stdout).toBe('two\n');
    const ok = await data(sb, ['batch'], { input: wire(sha('one\n'), sha('two\n')) });
    expect([ok.code, ok.stdout]).toEqual([0, '{"namespace":"notes","actions":2}\n']);
    expect((await data(sb, ['get', 'b1'])).stdout).toBe('four\n');
    expect((await data(sb, ['get', 'b2'])).code).toBe(1);
    const create = await data(sb, ['batch'], { input: 'action=put\nkey=b1\nif-match=absent\nvalue_b64=ZQo=\n' });
    expect([create.code, create.stderr]).toEqual([1, "store.batch: error: action 1 (put 'b1'): key 'b1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"]);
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

  it('checks and writes a condition under one lock: of two writers reading one fingerprint, exactly one lands', async () => {
    const sb = stage('posix', 'data-cond-race');
    notes(sb);
    for (let i = 0; i < 10; i++) {
      const key = `r${i}`;
      expect((await data(sb, ['put', key], { input: 'old\n' })).code).toBe(0);
      const fp = sha('old\n');
      const [a, b] = await Promise.all([
        data(sb, ['put', key, `--if-match=${fp}`], { input: 'a\n' }),
        data(sb, ['put', key, `--if-match=${fp}`], { input: 'b\n' }),
      ]);
      expect([a.code, b.code].sort()).toEqual([0, 1]);
      expect((a.code === 1 ? a : b).stderr).toContain('(ERR_CONFLICT)');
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
});

describe.concurrent('ctx _data: the typed records', () => {
  it('creates with record-put only, updates with record-set only, validates with record-check, and carries the ref list', async () => {
    const sb = stage('posix', 'data-records');
    notes(sb);
    const checked = await data(sb, ['record-check', 'r1', '--stdin=what', '--add-ref=unit#portable-runtime/task/hidden-data-command'], { input: 'the body\n' });
    expect(checked.code).toBe(0);
    expect(JSON.parse(checked.stdout)).toMatchObject({
      namespace: 'notes',
      key: 'r1',
      state: 'create',
      record: 'what ::\n  the body\nstatus: "OPEN"\nref: "unit#portable-runtime/task/hidden-data-command"\n',
    });
    const made = await data(sb, ['record-put', 'r1', '--stdin=what', '--add-ref=unit#portable-runtime/task/hidden-data-command'], { input: 'the body\n' });
    expect(made.code).toBe(0);
    expect(JSON.parse(made.stdout).fingerprint).toBe(sha('what ::\n  the body\nstatus: "OPEN"\nref: "unit#portable-runtime/task/hidden-data-command"\n'));
    const again = await data(sb, ['record-put', 'r1', '--stdin=what'], { input: 'x\n' });
    expect([again.code, again.stderr]).toEqual([1, "store.cond: error: key 'r1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"]);
    expect((await data(sb, ['record-get', 'r1'])).stdout).toBe('what ::\n  the body\nstatus: "OPEN"\nref: "unit#portable-runtime/task/hidden-data-command"\n');
    expect(JSON.parse((await data(sb, ['record-get', 'r1', '--json'])).stdout)).toMatchObject({
      namespace: 'notes',
      key: 'r1',
      record: { what: 'the body', status: 'OPEN', ref: ['unit#portable-runtime/task/hidden-data-command'] },
    });
    const set = await data(sb, ['record-set', 'r1', '--status=DONE', '--add-ref=unit#portable-runtime/lane/hidden-data/report']);
    expect(set.code).toBe(0);
    const updated = await data(sb, ['record-get', 'r1']);
    expect(JSON.parse(set.stdout).fingerprint).toBe(sha(updated.stdout));
    expect(updated.stdout).toContain('status: "DONE"');
    expect(updated.stdout).toContain('ref: "unit#portable-runtime/lane/hidden-data/report"');
    const stale = await data(sb, ['record-set', 'r1', `--if-match=${'0'.repeat(64)}`, '--status=OPEN']);
    expect([stale.code, stale.stderr]).toEqual([1, "store.cond: error: key 'r1' changed since the read (ERR_CONFLICT)\n"]);
    const missing = await data(sb, ['record-set', 'absent', '--status=DONE']);
    expect([missing.code, missing.stderr]).toEqual([1, "store.get: error: key 'absent' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n"]);
    const badRef = await data(sb, ['record-set', 'r1', '--add-ref=nope']);
    expect([badRef.code, badRef.stderr]).toEqual([1, 'ctx _data: error: record-set: malformed ref \'nope\': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes\n']);
    const undeclared = await data(sb, ['record-set', 'r1', '--nope=1']);
    expect([undeclared.code, undeclared.stderr]).toEqual([1, "ctx _data: error: field 'nope' is not declared (ERR_SCHEMA_VIOLATION)\n"]);
    const required = await data(sb, ['record-check', 'r2']);
    expect([required.code, required.stderr]).toEqual([1, "ctx _data: error: field 'what' is required and absent (ERR_SCHEMA_VIOLATION)\n"]);
  });
});

describe.concurrent('ctx _data: the coverage the drawer inherits', () => {
  it('lets a feature extension\'s uninstall count the drawer\'s keys, and deletes them on the delete answer', async () => {
    const sb = stage('posix', 'data-uninstall');
    const pkg = newPkg(sb, 'pkg-notes');
    addModule(pkg, 'memos', true);
    put(join(pkg, '.contexture/extensions/modules/memos/data'), 'root: .contexture/memos\nkey: <id>\n');
    writeManifest(pkg);
    expect((await installPkg(sb, pkg)).code).toBe(0);
    const dir = join(sb, '.contexture/extensions/modules/memos');
    for (const id of ['k1', 'k2']) {
      const r = await run(sb, ['_data', 'put', id], { input: `note ${id}\n`, env: { CTX_MODULE: 'memos', CTX_MODULE_DIR: dir } });
      expect(r.code, r.stderr).toBe(0);
    }
    const asked = await uninstall(sb, 'pkg-notes');
    expect([asked.code, asked.stderr.split('\n')[0]]).toEqual([1, "extension-uninstall: uninstalling 'pkg-notes' leaves its data: memos (2 keys); this needs the human's answer, keep (--keep-data) or delete (--delete-data): relay the question and run it again with the flag the human chooses (the answer is the human's, never a default)"]);
    expect((await run(sb, ['_data', 'list'], { env: { CTX_MODULE: 'memos', CTX_MODULE_DIR: dir } })).stdout).toBe('{"namespace":"memos","keys":["k1","k2"]}\n');
    const kept = await uninstall(sb, 'pkg-notes', '--keep-data');
    expect([kept.code, kept.stdout.includes('kept the data of memos (2 keys); install pkg-notes again to use it')]).toEqual([0, true]);
    expect(existsSync(join(sb, '.contexture/extensions/.state/retained/memos/data'))).toBe(true);
    const listed = await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['store.list', 'memos'], { cwd: sb, env: { CTX_ROOT: sb } });
    expect([listed.code, listed.stdout]).toEqual([0, '{"namespace":"memos","keys":["k1","k2"]}\n']);
    const deleted = await uninstall(sb, 'pkg-notes', '--delete-data');
    expect([deleted.code, deleted.stdout.includes("deleted the kept data of 'pkg-notes', which is not installed")]).toEqual([0, true]);
    expect(existsSync(join(sb, '.contexture/extensions/.state/retained/memos/data'))).toBe(false);
  });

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
