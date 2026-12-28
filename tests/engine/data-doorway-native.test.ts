import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { lockPath, moveMarker } from '../support/drawer';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { addModule, installPkg, newPkg, uninstall, writeManifest } from '../support/packages';
import { stage, stageCopy } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';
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

// The declaration record the doorway checks against: one container in the caller's namespace,
// seeded on the shared logic's record path because the doorway has no declaration write of its own.
function declaration(ns: string, name: string, fields: readonly string[], remove: 'never' | 'free' | null = null): string {
  const lines = [
    `module: "${ns}"`,
    'parent: ""',
    `name: "${name}"`,
    `description: "a ${name} in ${ns}"`,
    'minting: "given"',
    ...fields.map((f) => `fields: ${JSON.stringify(f)}`),
    ...(remove ? [`remove: "${remove}"`] : []),
    '_born: "2026-12-25T09:00:00.000000Z"',
    '_changed: "2026-12-25T09:00:00.000000Z"',
    '_change: "not_said"',
    '_version: "1"',
  ];
  return `${lines.join('\n')}\n`;
}

async function recordPut(sb: string, ns: string, key: string, value: string | Buffer) {
  const r = await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['record.put', ns, key], {
    cwd: sb,
    input: value,
    env: { CTX_ROOT: sb },
  });
  expect(r.code, r.stderr).toBe(0);
  return r;
}

async function seedNoteDecl(sb: string, ns = 'notes', remove: 'never' | 'free' | null = null) {
  await recordPut(sb, ns, '_decl/note', declaration(ns, 'note', [
    'what: required block',
    'why: optional block',
    'status: optional line one-of OPEN|DONE default OPEN',
    'tags: optional line',
  ], remove));
}

function write(sb: string, wire: string, env: Record<string, string> = {}) {
  return data(sb, ['record-write'], { input: wire, env });
}

describe.concurrent('ctx _data: the private doorway', () => {
  it('answers before discovery, outside help and the laws, and refuses a caller ctx did not start', async () => {
    const sb = stageCopy('posix', 'data-surface');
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

  it('refuses a module that declares no data file, naming the file it lacks, and answers a declared module its root while the retired write and fields operations refuse', async () => {
    const sb = stage('posix', 'data-decl');
    writeModule(sb, 'modules', 'bare', { manifest: '# summary: a module with no drawer\n' });
    const r = await run(sb, ['_data', 'root'], { env: { CTX_MODULE: 'bare', CTX_MODULE_DIR: join(sb, '.contexture/modules/bare') } });
    expect([r.code, r.stderr]).toEqual([1, 'ctx _data: error: the module declares no data file: put one beside its manifest, declaring its key pattern, its root, and its fields\n']);
    notes(sb);
    expect(await data(sb, ['root'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","root":".contexture/notes"}\n' });
    for (const retired of [['put', 'n1'], ['delete', 'n1'], ['batch'], ['fields'], ['record-put', 'r1'], ['record-set', 'r1'], ['record-check', 'r1']]) {
      const old = await data(sb, retired);
      expect(old.code).toBe(1);
      expect(old.stderr).toContain('usage: ctx _data get <key>... [--fingerprint | --raw] | list [<prefix>] | scan | search <text> | root | record-get <key> [--json] | record-write');
    }
  });

  it('gets one key raw, one or several with --fingerprint, the value a JSON string or base64, an absent key\'s fingerprint the word absent', async () => {
    const sb = stage('posix', 'data-get');
    notes(sb);
    await recordPut(sb, 'notes', 'n1', 'first body\n');
    await recordPut(sb, 'notes', 'bin', Buffer.from([0xff, 0x00, 0x41]));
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

  it('lists, scans, and searches the drawer through the storage layer\'s one line answers, and record-write removes a declared record', async () => {
    const sb = stage('posix', 'data-reads');
    notes(sb);
    await seedNoteDecl(sb);
    await recordPut(sb, 'notes', 'n1', 'the first note\n');
    await recordPut(sb, 'notes', 'n2', 'a second note\n');
    const created = await write(sb, 'item=record\ncontainer=note\naddress=r1\nif-version=absent\nwhat ::\n  the record body\n');
    expect(created.code, created.stderr).toBe(0);
    expect(JSON.parse(created.stdout)).toMatchObject({ key: 'r1', state: 'created', version: 1, trace: '' });
    expect(await data(sb, ['list'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","keys":["n1","n2","r1"]}\n' });
    expect(await data(sb, ['list', 'n2'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","keys":["n2"]}\n' });
    const scanned = JSON.parse((await data(sb, ['scan'])).stdout);
    expect(scanned.namespace).toBe('notes');
    expect(scanned.items.map((item: { key: string }) => item.key)).toEqual(['n1', 'n2', 'r1']);
    expect(scanned.items[0].value_b64).toBe(Buffer.from('the first note\n').toString('base64'));
    expect(scanned.items[1].value_b64).toBe(Buffer.from('a second note\n').toString('base64'));
    const found = JSON.parse((await data(sb, ['search', 'second'])).stdout);
    expect(found).toMatchObject({ namespace: 'notes', total_matches: 1 });
    expect(found.results[0].key).toBe('n2');
    const removed = await write(sb, 'item=remove\ncontainer=note\naddress=r1\nif-version=1\nreason=the note was let go\n');
    expect(removed.code, removed.stderr).toBe(0);
    expect(JSON.parse(removed.stdout)).toMatchObject({ key: 'r1', state: 'removed', version: 1, trace: '_trace/r1/1' });
    expect(await data(sb, ['list'])).toMatchObject({ code: 0, stdout: '{"namespace":"notes","keys":["n1","n2"]}\n' });
    const gone = await data(sb, ['record-get', 'r1']);
    expect(gone.code, gone.stderr).toBe(0);
    expect(JSON.parse(gone.stdout)).toEqual({ namespace: 'notes', key: 'r1', state: 'removed', why: 'the note was let go', at: expect.any(String) });
  });

  it('applies every storage gate through the resolver: help mode, the move freeze, the key rule, and the driver resolution', async () => {
    const sb = stage('posix', 'data-gates');
    notes(sb);
    await seedNoteDecl(sb);
    const item = 'item=record\ncontainer=note\naddress=h1\nwhat ::\n  x\n';
    const help = await write(sb, item, { CTX_HELP: '1' });
    expect([help.code, help.stderr]).toEqual([1, 'driver-resolver: ERROR: record.batch refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n']);
    const marker = lockPath(sb, moveMarker());
    put(join(marker, 'pid'), `${process.pid}\n`);
    put(join(marker, 'target'), 'posix\n');
    put(join(marker, 'source'), 'fixture\n');
    const frozen = await write(sb, item);
    expect([frozen.code, frozen.stderr]).toEqual([2, 'store.batch: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n']);
    expect((await data(sb, ['list'])).code).toBe(0);
    expect(readdirSync(marker)).toEqual(expect.arrayContaining(['pid', 'target', 'source']));
    rmSync(marker, { recursive: true, force: true });
    expect((await data(sb, ['get', 'bad key'])).stderr).toContain('malformed key');
    expect((await data(sb, ['get', 'a/b'])).stderr).toContain('does not match the namespace pattern');
  });
});
describe.concurrent('ctx _data: the conditions', () => {
  it('checks and writes a version condition under one lock: of two writers reading one version, exactly one lands', async () => {
    const sb = stage('posix', 'data-cond-race');
    notes(sb);
    await seedNoteDecl(sb);
    for (let i = 0; i < 10; i++) {
      const key = `r${i}`;
      const made = await write(sb, `item=record\ncontainer=note\naddress=${key}\nif-version=absent\nwhat ::\n  old\n`);
      expect(made.code, made.stderr).toBe(0);
      const update = (body: string) => write(sb, `item=record\ncontainer=note\naddress=${key}\nif-version=1\nwhat ::\n  ${body}\n`);
      const [a, b] = await Promise.all([update('a'), update('b')]);
      expect([a.code, b.code].sort()).toEqual([0, 1]);
      expect((a.code === 1 ? a : b).stderr).toContain('(ERR_CONFLICT)');
    }
  });
});
describe.concurrent('ctx _data: the typed records', () => {
  it('creates and updates through record-write, reads through record-get, refuses stale versions and missing fields, and answers a removed address', async () => {
    const sb = stage('posix', 'data-records');
    notes(sb);
    await seedNoteDecl(sb);
    const created = await write(sb, 'item=record\ncontainer=note\naddress=r1\nif-version=absent\nwhat ::\n  the body\n');
    expect(created.code, created.stderr).toBe(0);
    expect(JSON.parse(created.stdout)).toMatchObject({ key: 'r1', state: 'created', version: 1, trace: '' });
    const stored = await data(sb, ['record-get', 'r1']);
    expect(stored.code, stored.stderr).toBe(0);
    expect(stored.stdout).toContain('what ::\n  the body\n');
    expect(stored.stdout).toContain('status: "OPEN"\n');
    expect(stored.stdout).toContain('_version: "1"\n');
    expect(JSON.parse((await data(sb, ['record-get', 'r1', '--json'])).stdout)).toMatchObject({
      namespace: 'notes',
      key: 'r1',
      record: { what: 'the body', status: 'OPEN' },
    });
    const updated = await write(sb, 'item=record\ncontainer=note\naddress=r1\nif-version=1\nwhat ::\n  the changed body\nstatus: "DONE"\n');
    expect(updated.code, updated.stderr).toBe(0);
    expect(JSON.parse(updated.stdout)).toMatchObject({ key: 'r1', state: 'updated', version: 2, trace: '_trace/r1/1' });
    expect(readFileSync(join(sb, '.contexture/notes/_trace/r1/1'), 'utf8')).toContain('\nchange: "not_said"\ncaller: "module:notes"\nfingerprint: ');
    const once = await data(sb, ['record-get', 'r1']);
    expect(once.stdout).toContain('what ::\n  the changed body\n');
    expect(once.stdout).toContain('status: "DONE"\n');
    expect(once.stdout).toContain('_version: "2"\n');
    const stale = await write(sb, 'item=record\ncontainer=note\naddress=r1\nif-version=1\nwhat ::\n  x\n');
    expect([stale.code, stale.stderr]).toEqual([1, "record.write: error: 'r1' stands at version 2, not 1 (ERR_CONFLICT)\n"]);
    const again = await write(sb, 'item=record\ncontainer=note\naddress=r1\nif-version=absent\nwhat ::\n  x\n');
    expect([again.code, again.stderr]).toEqual([1, "record.write: error: record 'r1' already exists at version 2 (ERR_ENTITY_EXISTS)\n"]);
    const missing = await write(sb, 'item=record\ncontainer=note\naddress=absent\nif-version=1\nwhat ::\n  x\n');
    expect([missing.code, missing.stderr]).toEqual([1, "record.write: error: record 'absent' not found (ERR_ENTITY_NOT_FOUND)\n"]);
    const badRef = await write(sb, 'item=record\ncontainer=note\naddress=r2\nwhat ::\n  x\nref: "nope"\n');
    expect([badRef.code, badRef.stderr]).toEqual([1, "record.write: error: malformed ref 'nope': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)\n"]);
    const missingRef = await write(sb, 'item=record\ncontainer=note\naddress=r2\nwhat ::\n  x\nref: "file#no-such-file"\n');
    expect([missingRef.code, missingRef.stderr]).toEqual([1, "record.write: error: ref 'file#no-such-file': target not found (ERR_ENTITY_NOT_FOUND)\n"]);
    const undeclared = await write(sb, 'item=record\ncontainer=note\naddress=r2\nwhat ::\n  x\nnope: "1"\n');
    expect(undeclared.code).toBe(1);
    expect(undeclared.stderr).toContain("field 'nope' is not declared");
    expect(undeclared.stderr).toContain('(ERR_SCHEMA_VIOLATION)');
    const required = await write(sb, 'item=record\ncontainer=note\naddress=r2\nif-version=absent\nwhy ::\n  no body\n');
    expect(required.code).toBe(1);
    expect(required.stderr).toContain("field 'what' is required");
    const unknownContainer = await write(sb, 'item=record\ncontainer=ghost\naddress=r2\nwhat ::\n  x\n');
    expect([unknownContainer.code, unknownContainer.stderr]).toEqual([1, "record.write: error: container 'ghost' is not declared (ERR_SCHEMA_VIOLATION)\n"]);
    const removed = await write(sb, 'item=remove\ncontainer=note\naddress=r1\nreason=the note was let go\n');
    expect(removed.code, removed.stderr).toBe(0);
    expect(readFileSync(join(sb, '.contexture/notes/_trace/r1/2'), 'utf8')).toContain('\nwhy: "the note was let go"\ncaller: "module:notes"\nfingerprint: ');
    expect(readFileSync(join(sb, '.contexture/notes/_trace/r1/removed'), 'utf8')).not.toContain('caller');
    const gone = await data(sb, ['record-get', 'r1']);
    expect(gone.code, gone.stderr).toBe(0);
    expect(JSON.parse(gone.stdout)).toMatchObject({ namespace: 'notes', key: 'r1', state: 'removed', why: 'the note was let go' });
    const reuse = await write(sb, 'item=record\ncontainer=note\naddress=r1\nwhat ::\n  x\n');
    expect(reuse.code).toBe(1);
    expect(reuse.stderr).toContain("'r1' was removed: the note was let go; a removed name is never reused");
    expect(reuse.stderr).toContain('(ERR_ENTITY_EXISTS)');
    await recordPut(sb, 'notes', '_decl/locked', declaration('notes', 'locked', ['what: required block'], 'never'));
    const locked = await write(sb, 'item=record\ncontainer=locked\naddress=l1\nif-version=absent\nwhat ::\n  the body\n');
    expect(locked.code, locked.stderr).toBe(0);
    const refusedRemove = await write(sb, 'item=remove\ncontainer=locked\naddress=l1\nreason=the note was let go\n');
    expect([refusedRemove.code, refusedRemove.stderr]).toEqual([1, "record.write: error: container 'locked' is never removed (ERR_INVALID_TRANSITION)\n"]);
  });

  it('writes a free name again at the version after its last one, gives the removal record way in the same write, and keeps the first life traces', async () => {
    const sb = stage('posix', 'data-free-name');
    notes(sb);
    await recordPut(sb, 'notes', '_decl/paper', declaration('notes', 'paper', ['what: required block'], 'free'));
    const body = (condition: string, why: string) =>
      `item=record\ncontainer=paper\naddress=p1\n${condition}what ::\n  ${why}\n`;
    const created = await write(sb, body('if-version=absent\n', 'first life'));
    expect([created.code, created.stderr]).toEqual([0, '']);
    expect(JSON.parse(created.stdout)).toMatchObject({ key: 'p1', state: 'created', version: 1, trace: '' });
    const updated = await write(sb, body('if-version=1\n', 'second life'));
    expect([updated.code, updated.stderr]).toEqual([0, '']);
    expect(JSON.parse(updated.stdout)).toMatchObject({ key: 'p1', state: 'updated', version: 2, trace: '_trace/p1/1' });
    const removed = await write(sb, 'item=remove\ncontainer=paper\naddress=p1\nreason=the first life ended\n');
    expect([removed.code, removed.stderr]).toEqual([0, '']);
    expect(JSON.parse(removed.stdout)).toMatchObject({ key: 'p1', state: 'removed', version: 2, trace: '_trace/p1/2' });
    expect(existsSync(join(sb, '.contexture/notes/_trace/p1/removed'))).toBe(true);
    const again = await write(sb, body('if-version=absent\n', 'third life'));
    expect([again.code, again.stderr]).toEqual([0, '']);
    expect(JSON.parse(again.stdout)).toMatchObject({ key: 'p1', state: 'created', version: 3, trace: '' });
    const stored = await data(sb, ['record-get', 'p1']);
    expect([stored.code, stored.stderr]).toEqual([0, '']);
    expect(stored.stdout).toContain('what ::\n  third life\n');
    expect(stored.stdout).toContain('_version: "3"\n');
    expect(existsSync(join(sb, '.contexture/notes/_trace/p1/removed'))).toBe(false);
    expect(readFileSync(join(sb, '.contexture/notes/_trace/p1/1'), 'utf8')).toContain('whole ::\n  what ::\n    first life\n');
    expect(readFileSync(join(sb, '.contexture/notes/_trace/p1/2'), 'utf8')).toContain('whole ::\n  what ::\n    second life\n');
    expect(readFileSync(join(sb, '.contexture/notes/_trace/p1/2'), 'utf8')).toContain('\ncaller: "module:notes"\nfingerprint: ');
  });

  it('stamps the caller with the installed module name, an installed alias included', async () => {
    const sb = stage('posix', 'data-caller-alias');
    const pkg = newPkg(sb, 'pkg-notes');
    const dir = join(pkg, '.contexture/extensions/modules/notes');
    put(join(dir, 'module'), '# summary: a notes fixture\n# version: 1.0.0\n# data-format: 1\n');
    put(join(dir, 'data'), DATA);
    writeManifest(pkg);
    const inst = await ctx(sb, 'extension', 'install', '--as=notes=ext-notes', pkg);
    expect(inst.code, inst.stderr).toBe(0);
    const installed = join(sb, '.contexture/extensions/modules/ext-notes');
    const aliasTag = { CTX_MODULE: 'ext-notes', CTX_MODULE_DIR: installed };
    const decl = declaration('ext-notes', 'note', ['what: required block', 'status: optional line one-of OPEN|DONE default OPEN']);
    const seeded = await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['record.put', 'ext-notes', '_decl/note'], {
      cwd: sb,
      input: decl,
      env: { CTX_ROOT: sb },
    });
    expect([seeded.code, seeded.stderr]).toEqual([0, '']);
    const created = await write(sb, 'item=record\ncontainer=note\naddress=a1\nif-version=absent\nwhat ::\n  the aliased body\n', aliasTag);
    expect([created.code, created.stderr]).toEqual([0, '']);
    expect(JSON.parse(created.stdout)).toMatchObject({ key: 'a1', state: 'created', version: 1, trace: '' });
    const updated = await write(sb, 'item=record\ncontainer=note\naddress=a1\nif-version=1\nwhat ::\n  the changed aliased body\n', aliasTag);
    expect([updated.code, updated.stderr]).toEqual([0, '']);
    const trace = readFileSync(join(sb, 'ext-notes/_trace/a1/1'), 'utf8');
    expect(trace).toContain('record: "ext-notes#a1"\n');
    expect(trace).toContain('\nchange: "not_said"\ncaller: "module:ext-notes"\nfingerprint: ');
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
      await recordPut(sb, 'memos', id, `note ${id}\n`);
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
});
