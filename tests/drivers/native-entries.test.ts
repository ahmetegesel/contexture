import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { dataFile } from '../support/data-file';
import { lockPath, moveMarker } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { batchPayload } from '../support/store';
import { answer } from '../support/wire';

// The native storage piece's entries as their callers run them: no sh or awk starts on the
// storage path, and declarations and configuration read LF and CRLF alike while what the
// native code writes is LF.

const SCRIPTS = '.contexture/storage/scripts';
const POSIX_PART = join(ROOT, 'base/.contexture/storage/drivers/posix');
const RUN_MS = 180_000;
const CRLF = (lf: string): string => lf.replace(/\n/g, '\r\n');

const tool = (sb: string, name: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}): Promise<Run> =>
  exec(join(sb, SCRIPTS, name), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env }, timeout: RUN_MS });

// a PATH whose sh, bash, and awk fail, each logging its name, ahead of the real PATH
function failingShells(): { env: Record<string, string>; ran: () => string[] } {
  const dir = sandbox('no-shell');
  const bin = join(dir, 'bin');
  mkdirSync(bin);
  const log = join(dir, 'ran');
  for (const name of ['sh', 'bash', 'awk']) writeFileSync(join(bin, name), `#!/bin/sh\nprintf '%s\\n' '${name}' >> '${log}'\nexit 97\n`, { mode: 0o755 });
  return { env: { PATH: `${bin}:${process.env.PATH ?? ''}` }, ran: () => (existsSync(log) ? readFileSync(log, 'utf8').split('\n').filter(Boolean) : []) };
}

// a second native driver: the posix binary installed as a driver package of another name (it
// writes the same posix layout, so a move between the two holds keys on one side only)
function nativePackage(sb: string, name: string): void {
  cpSync(POSIX_PART, join(sb, '.contexture/extensions/storage/drivers', name), { recursive: true });
}

// a driver part copied under its own name into a sandbox, as the behavior test takes one
function part(name: string): string {
  const dir = join(sandbox(`part-${name}`), name);
  cpSync(POSIX_PART, dir, { recursive: true });
  return dir;
}

const ok = (r: Run, what: string): void => expect([r.code, r.stderr], what).toEqual([0, '']);

describe('the storage path starts no sh or awk', { concurrent: true }, () => {
  it('store-data, the resolver over the posix driver, store-clear, store-move, and driver-behavior with a native candidate answer under a PATH whose sh, bash, and awk fail, and none of the three runs', { timeout: 600_000 }, async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'no-shell');

    const data = await tool(sb, 'store-data', ['unit'], '', env);
    ok(data, 'store-data');
    expect(data.stdout.split('\n')[0]).toBe('unit');

    const rsv = (args: readonly string[], input: string | Buffer = '') => tool(sb, 'driver-resolver', args, input, env);
    const resolved = await rsv(['resolve']);
    expect([resolved.code, resolved.stdout]).toEqual([0, `${join(sb, '.contexture/storage/drivers/posix/driver')}\n`]);
    ok(await rsv(['check']), 'check');
    expect((await rsv(['capability'])).stdout).toContain('"driver":"posix"');
    expect(answer(await rsv(['store.batch', 'store'], batchPayload([{ action: 'put', key: 'containers/c1', value: 'one\n' }, { action: 'put', key: 'containers/c2', value: 'two\n' }])), 'store.batch')).toEqual({ namespace: 'store', actions: 2 });
    ok(await rsv(['store.put', 'store', 'containers/c3'], 'three\n'), 'store.put');
    const got = await rsv(['store.get', 'store', 'containers/c3']);
    expect([got.code, got.stdout]).toEqual([0, 'three\n']);
    expect(answer(await rsv(['store.list', 'store']), 'store.list').keys).toEqual(['containers/c1', 'containers/c2', 'containers/c3']);
    ok(await rsv(['store.scan', 'store']), 'store.scan');
    ok(await rsv(['store.search', 'store', 'exact', '5'], 'query=two\n'), 'store.search');
    ok(await rsv(['store.delete', 'store', 'containers/c3']), 'store.delete');
    ok(await rsv(['storage.health', 'store']), 'storage.health');
    ok(await rsv(['storage.leftovers', 'store']), 'storage.leftovers');

    const count = await tool(sb, 'store-clear', ['count', 'store'], '', env);
    expect([count.code, count.stdout, count.stderr]).toEqual([0, '2\n', '']);

    // the move over a seeded store: the preflight reads both sides through the two native
    // drivers and refuses, since the second one already holds the same files
    nativePackage(sb, 'nat');
    const seeded = holdMove(sb, 'nat', 'live', 'posix');
    const pre = await tool(sb, 'store-move', ['preflight', 'posix', 'nat'], '', { ...moveToken(), ...env });
    seeded();
    expect([pre.code, pre.stderr]).toEqual([1, 'store-move preflight: error: the target already holds keys and a move never merges, counted below (ERR_ENTITY_EXISTS)\n  store: 2 keys\n']);

    // the move's whole run over an empty store, posix to the native package and back retired
    const empty = stage('posix', 'no-shell-move');
    nativePackage(empty, 'nat');
    const move = async (args: readonly string[], target: string, source: string) => {
      const release = holdMove(empty, target, 'live', source);
      try {
        return await tool(empty, 'store-move', args, '', { ...moveToken(), ...env });
      } finally {
        release();
      }
    };
    ok(await move(['preflight', 'posix', 'nat'], 'nat', 'posix'), 'preflight');
    ok(await move(['copy', 'posix', 'nat'], 'nat', 'posix'), 'copy');
    writeFileSync(join(empty, '.contexture/config'), 'storage.driver: nat\n');
    ok(await move(['check', 'posix'], 'nat', 'posix'), 'check');
    ok(await move(['retire', 'posix', 'backup'], 'nat', 'posix'), 'retire');

    const behavior = await tool(sb, 'driver-behavior', [part('native-copy')], '', env);
    expect([behavior.code, behavior.stdout, behavior.stderr]).toEqual([0, 'driver behavior: same: native-copy answers the 100 steps as posix does\n', '']);

    expect(ran()).toEqual([]);
  });

  it('every other form of the entries (the resolver\'s other commands and driver forms, the posix driver by its path, store-data\'s listings, store-clear\'s deletes, store-move\'s unwind) answers under the same PATH, and none of the three runs', { timeout: 600_000 }, async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'no-shell-forms');
    const rsv = (args: readonly string[], input: string | Buffer = '') => tool(sb, 'driver-resolver', args, input, env);
    const puts = ['c1', 'c2', 'c3', 'c4'].map((c) => ({ action: 'put' as const, key: `containers/${c}`, value: `${c}\n` }));
    ok(await rsv(['store.batch', 'store'], batchPayload(puts)), 'the seed');
    for (const args of [['modes'], ['require', 'store'], ['has', 'store'], ['verify'], ['posix'], ['help'], ['exec', 'store.list', 'store'], ['--driver=posix', 'store.list', 'store'], ['-d', 'posix', 'store.get', 'store', 'containers/c1'], ['store.promote', 'store', 'containers/'], ['storage.sweep', 'store', '--dry-run', '--stamp=s1']]) {
      ok(await rsv(args), args.join(' '));
    }
    ok(await rsv(['move-freeze', String(process.pid), 'posix']), 'move-freeze');
    const state = await rsv(['move-state']);
    expect([state.code, state.stdout, state.stderr]).toEqual([0, 'held posix\n', '']);
    ok(await rsv(['move-release', String(process.pid)]), 'move-release');

    const driver = join(sb, '.contexture/storage/drivers/posix/driver');
    for (const args of [['capability'], ['store.list', 'store'], ['store.get', 'store', 'containers/c1', 'containers/c2']]) {
      const r = await exec(driver, args, { cwd: sb, env: { CTX_ROOT: sb, ...env }, timeout: RUN_MS });
      ok(r, `the driver's ${args.join(' ')}`);
    }

    ok(await tool(sb, 'store-data', ['--list'], '', env), 'store-data --list');
    ok(await tool(sb, 'store-data', ['--retained'], '', env), 'store-data --retained');
    ok(await tool(sb, 'store-data', ['store', '--with-fallback', '--with-fields', '--with-unsearched'], '', env), 'store-data with every family');

    const keys = join(sandbox('no-shell-keys'), 'keys');
    writeFileSync(keys, 'containers/c1\ncontainers/c2\n');
    ok(await tool(sb, 'store-clear', ['keys', 'store', keys], '', env), 'store-clear keys');
    ok(await tool(sb, 'store-clear', ['namespace', 'store'], '', env), 'store-clear namespace');
    expect(answer(await rsv(['store.list', 'store']), 'store.list').keys).toEqual([]);

    const empty = stage('posix', 'no-shell-unwind');
    nativePackage(empty, 'nat');
    const move = async (args: readonly string[]) => {
      const release = holdMove(empty, 'nat', 'live', 'posix');
      try {
        return await tool(empty, 'store-move', args, '', { ...moveToken(), ...env });
      } finally {
        release();
      }
    };
    ok(await move(['copy', 'posix', 'nat']), 'copy');
    ok(await move(['unwind', 'nat']), 'unwind');

    expect(ran()).toEqual([]);
  });

  it('the instrument: a shell driver run through the same resolver under the same PATH meets the failing awk, which logs that it ran', async () => {
    const { env, ran } = failingShells();
    const sb = stage('fixture', 'no-shell-fixture');
    await tool(sb, 'driver-resolver', ['store.batch', 'store'], batchPayload([{ action: 'put', key: 'containers/c1', value: 'one\n' }]), env);
    expect(ran()).toContain('awk');
  });
});

describe('declarations and configuration read LF and CRLF alike, and the native code writes LF', { concurrent: true }, () => {
  const NOTES = '# notes\nkey: <a>/<b>\nsuffix: .md\nroot: .contexture/notes\ndocument: <a>/<b> body body -\nfield: title: required line\n';

  it('a data file of CRLF lines answers as its LF form, and a put through it lands at the key\'s LF path', async () => {
    const sb = stage('posix', 'crlf-data');
    const file = dataFile(sb, 'modules', 'notes', NOTES);
    const lf = await tool(sb, 'store-data', ['notes']);
    writeFileSync(file, CRLF(NOTES));
    expect(readFileSync(file, 'utf8')).toContain('\r\n');
    const crlf = await tool(sb, 'store-data', ['notes']);
    ok(lf, 'store-data over LF');
    expect(crlf).toEqual(lf);
    ok(await tool(sb, 'driver-resolver', ['store.put', 'notes', 'a/b'], 'x\n'), 'store.put');
    expect(readdirSync(join(sb, '.contexture/notes/a'))).toEqual(['b.md']);
    expect(answer(await tool(sb, 'driver-resolver', ['store.list', 'notes']), 'store.list').keys).toEqual(['a/b']);
  });

  it.each([
    ['a plain install', 'notes', 'notes'],
    ['an install under an alias', 'journal', 'notes'],
  ])('an install record of CRLF lines reads its module line as its LF form (%s), so the declared root applies as the LF record has it', async (_name, installed, original) => {
    const sb = stage('posix', 'crlf-record');
    dataFile(sb, 'extensions', installed, NOTES);
    const record = join(sb, '.contexture/extensions/.state/pkg-notes.files');
    const lines = `package pkg-notes\nversion 1.0.0\nkind feature\nmodule ${installed} ${original}\n`;
    mkdirSync(join(sb, '.contexture/extensions/.state'), { recursive: true });
    writeFileSync(record, lines);
    const lf = await tool(sb, 'store-data', [installed]);
    ok(lf, 'store-data over an LF record');
    writeFileSync(record, CRLF(lines));
    expect(await tool(sb, 'store-data', [installed])).toEqual(lf);
    expect(lf.stdout).toContain(installed === original ? '.contexture/notes' : 'journal');
  });

  it('a kept declaration whose origin holds CRLF lines lists its package and module as its LF form', async () => {
    const sb = stage('posix', 'crlf-origin');
    const kept = join(sb, '.contexture/extensions/.state/retained/journal');
    mkdirSync(kept, { recursive: true });
    writeFileSync(join(kept, 'data'), NOTES);
    const origin = 'package pkg-notes\nversion 1.0.0\nmodule journal notes\n';
    writeFileSync(join(kept, 'origin'), origin);
    const lf = await tool(sb, 'store-data', ['--retained']);
    ok(lf, 'store-data --retained over an LF origin');
    expect(lf.stdout).toBe('journal\tpkg-notes\tnotes\n');
    const lfOne = await tool(sb, 'store-data', ['journal']);
    ok(lfOne, 'store-data journal over an LF origin');
    writeFileSync(join(kept, 'origin'), CRLF(origin));
    expect(await tool(sb, 'store-data', ['--retained'])).toEqual(lf);
    expect(await tool(sb, 'store-data', ['journal'])).toEqual(lfOne);
  });

  it('the storage configuration schema of CRLF lines answers as its LF form', async () => {
    const sb = stage('posix', 'crlf-schema');
    const schema = join(sb, '.contexture/storage/config');
    const read = async () => [await ctx(sb, 'config', 'schema', 'storage'), await ctx(sb, 'config', 'get', 'storage.driver'), await ctx(sb, 'store', 'config', 'get', 'driver')];
    const lf = await read();
    writeFileSync(schema, CRLF(readFileSync(schema, 'utf8')));
    expect(readFileSync(schema, 'utf8')).toContain('\r\n');
    const crlf = await read();
    for (const r of lf) ok(r, 'the LF schema');
    expect(lf[1]!.stdout).toBe('posix\n');
    expect(crlf).toEqual(lf);
  });

  it.each([
    ['config', 'storage.driver: fixture\n'],
    ['config', '# the store\nsession.storage.driver: fixture\n'],
    ['storage.conf', 'storage.driver: fixture\n'],
  ])('a workspace configuration (%s) of CRLF lines names the driver its LF form names: %j', async (name, lf) => {
    const sb = stage('fixture', 'crlf-config');
    const conf = join(sb, '.contexture', name);
    if (name !== 'config') renameSync(join(sb, '.contexture/config'), join(sb, '.contexture/config.off'));
    const resolve = async () => [await tool(sb, 'driver-resolver', ['resolve']), await tool(sb, 'driver-resolver', ['store.list', 'store'])];
    writeFileSync(conf, lf);
    const asLf = await resolve();
    writeFileSync(conf, CRLF(lf));
    const asCrlf = await resolve();
    expect(asLf[0]!.stdout).toBe(`${join(sb, '.contexture/extensions/storage/drivers/fixture/driver')}\n`);
    for (const r of asLf) ok(r, 'the LF configuration');
    expect(asCrlf).toEqual(asLf);
  });

  it('a stored value keeps its carriage returns as opaque bytes', async () => {
    const sb = stage('posix', 'crlf-value');
    const value = Buffer.from('a\r\nb\r\n\r');
    ok(await tool(sb, 'driver-resolver', ['store.put', 'store', 'containers/c1'], value), 'store.put');
    const got = await tool(sb, 'driver-resolver', ['store.get', 'store', 'containers/c1']);
    expect([got.code, got.bytes.equals(value)]).toEqual([0, true]);
  });

  it('the freeze marker, the driver verdicts, and the behavior test\'s scratch declarations and configuration are written LF', { timeout: RUN_MS }, async () => {
    const sb = stage('fixture', 'lf-writes');
    const take = await tool(sb, 'driver-resolver', ['move-freeze', String(process.pid), 'posix']);
    ok(take, 'move-freeze');
    const marker = lockPath(sb, moveMarker());
    const markerText = ['target', 'source', 'pid'].map((f) => readFileSync(join(marker, f), 'utf8'));
    ok(await tool(sb, 'driver-resolver', ['move-release', String(process.pid)]), 'move-release');
    ok(await tool(sb, 'driver-resolver', ['store.list', 'store']), 'a dispatch through the fixture driver, its verdict cached');
    const verdicts = join(sb, '.contexture/tmp/driver-verdicts');
    const verdictText = readdirSync(verdicts).map((f) => readFileSync(join(verdicts, f), 'utf8'));

    // a candidate that copies its scratch workspace's declarations and configuration aside on
    // its first call, then runs as the posix copy it is
    const seen = join(sandbox('lf-seen'), 'seen');
    const candidate = part('lfcopy');
    mkdirSync(join(candidate, 'real'));
    renameSync(join(candidate, 'driver'), join(candidate, 'real', 'driver'));
    writeFileSync(join(candidate, 'driver'), `#!/bin/sh\n[ -e '${seen}' ] || cat .contexture/config .contexture/modules/flat/data .contexture/modules/deep/data > '${seen}'\nexec "$(dirname "$0")/real/driver" "$@"\n`, { mode: 0o755 });
    const run = await tool(sb, 'driver-behavior', [candidate]);
    expect([run.code, run.stdout]).toEqual([0, 'driver behavior: same: lfcopy answers the 100 steps as posix does\n']);
    const scratchText = readFileSync(seen, 'utf8');

    expect(scratchText).toContain('storage.driver: lfcopy\n');
    expect(verdictText.length).toBeGreaterThan(0);
    for (const t of [...markerText, ...verdictText, scratchText]) {
      expect(t.endsWith('\n'), JSON.stringify(t)).toBe(true);
      expect(t.includes('\r'), JSON.stringify(t)).toBe(false);
    }
  });
});

