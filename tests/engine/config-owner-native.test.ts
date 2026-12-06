import { chmodSync, closeSync, constants, existsSync, linkSync, mkdirSync, openSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { configLock, leaks, lockPath } from '../support/drawer';
import { launch } from '../support/exec';
import { holdLock } from '../support/locks';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';
// The configuration owner through the public surfaces (ctx config, ctx search config, ctx store
// config, ctx extension): the reader grammar, the locked writer, the lock's waits and signals, the
// schema discovery, the assembly, and the reserved names. The private engine entry retired with
// native-builtins (TEST_SPLIT): the forms only its callers reached (schema-parse, setting-check,
// get-file, the raw and restore writes, the human's answer) retired to the crate tests
// (base/crates/engine/src/config/schema.rs, writer.rs) and to the projects that drive their
// public callers (tests/engine/config.test.ts, tests/store-module/config.test.ts,
// tests/packages/uninstall-data.test.ts, tests/packages/driver-lifecycle.test.ts).

const WAIT_S = 60;
// A held lock is refused after the contract's 600 polls of 0.1 s, which is 60 s of sleep but not
// 60 s of wall clock on a host that stretches a 100 ms sleep: here 600 sleeps took 94 s, so the
// wait spends about 97 s. These bounds leave room for that granularity, never for a hang: the
// lower bound still proves the wait happened, and the exec bound is one test's own clock.
const SLEEP_SLACK_S = 240;
const LOCK_TIMEOUT = { timeout: (WAIT_S + SLEEP_SLACK_S + 60) * 1000 };

const conf = (sb: string): string => join(sb, '.contexture/config');
const ctxBin = (_sb: string): string => CTX;
// the official catalog's default address is pinned to the build tag, read from the crate version
const VERSION = /^version = "(.*)"$/m.exec(readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8'))![1]!;
const OFFICIAL = `ahmetegesel/contexture/extensions@v${VERSION}`;

// The writer through the public search owner verb: search.timeout is the one shipped setting a
// write may change without the driver extension lifecycle.
const write = (sb: string, form: 'set' | 'unset', key = 'timeout', value = '25', timeout?: number) => run(sb, ['search', 'config', form, key, ...(form === 'set' ? [value] : [])], { timeout });

async function until(test: () => boolean, ms = 30_000): Promise<void> {
  const t0 = performance.now();
  while (!test()) {
    if (performance.now() - t0 > ms) throw new Error('the condition never held');
    await new Promise((r) => setTimeout(r, 20));
  }
}
describe.concurrent('the configuration owner: the reader grammar', () => {
  it('reads colon and equals separators, exact key matches, trimmed horizontal whitespace, quotes, comments, CRLF, and first non-empty wins', async () => {
    const sb = stage('posix', 'cfg-reader');
    put(join(sb, '.contexture/modules/lst/config'), 'single: optional string\ndouble: optional string\nurl: optional string\npadded: optional string\n');
    writeFileSync(
      conf(sb),
      [
        '# leading comment',
        'lst.single: "" # empty quoted skipped',
        'lst.single:   # empty unquoted skipped',
        'lst.single  =  "fixture"  # inline comment\r',
        'lst.single: posix # later value loses',
        "lst.double: 'keep # hash' # trailing comment",
        'lst.url: "keep \\"quotes\\" and \\\\slash # hash" # note',
        'lst.padded = https://example.com:8443/path=1 # keeps colon and equals',
        'lst.padded:   plain value   # comment',
        'storage.driver  =  posix  # core key',
        '',
      ].join('\n'),
    );
    const get = async (k: string) => (await run(sb, ['config', 'get', k])).stdout;
    expect(await get('lst.single')).toBe('fixture\n');
    expect(await get('lst.double')).toBe('keep # hash\n');
    expect(await get('lst.url')).toBe('keep "quotes" and \\slash # hash\n');
    expect(await get('lst.padded')).toBe('https://example.com:8443/path=1\n');
    expect(await get('storage.driver')).toBe('posix\n');

    const miss = await run(sb, ['config', 'get', 'lst.missing']);
    expect([miss.code, miss.stdout]).toEqual([1, '']);
    expect(miss.stderr).toContain('ERR_SCHEMA_VIOLATION');
  });
  it('assembles every key by its first non-empty value in the grammar and warns undeclared keys in file order', async () => {
    const sb = stage('posix', 'cfg-list');
    put(join(sb, '.contexture/modules/lst/config'), 'single: optional string\ndouble: optional string\nurl: optional string\npadded: optional string\n');
    writeFileSync(
      conf(sb),
      ["lst.single: '' # empty", "lst.single: 'keep # hash' # trailing", 'zz.later: 1', 'lst.double = "keep \\"q\\" \\\\s # h"', 'lst.url = https://e.com:8443/p=1 # c\r', 'lst.padded:   plain value  ', 'aa.first: 2', ''].join('\n'),
    );
    const r = await run(sb, ['config', 'load', '--json']);
    expect(r.code).toBe(0);
    expect(JSON.parse(r.stdout).entries.map((e: { full_key: string; value: string }) => [e.full_key, e.value])).toEqual([
      ['search.timeout', '10'],
      ['storage.driver', 'posix'],
      ['catalog.official', OFFICIAL],
      ['lst.single', 'keep # hash'],
      ['lst.double', 'keep "q" \\s # h'],
      ['lst.url', 'https://e.com:8443/p=1'],
      ['lst.padded', 'plain value'],
    ]);
    expect(r.stderr).toBe("ctx config: warning: undeclared configuration key 'zz.later'\nctx config: warning: undeclared configuration key 'aa.first'\n");
  });
});
describe.concurrent('the configuration owner: the locked writer and preservation', () => {
  it('writes one canonical line, preserves unrelated lines, comments, blank lines, CRLF, and no trailing newline byte for byte', async () => {
    const sb = stage('posix', 'cfg-writer');
    writeFileSync(conf(sb), '# top\nstorage.driver: posix\n# mid\n');
    expect((await write(sb, 'set')).code).toBe(0);
    expect(readFileSync(conf(sb), 'utf8')).toBe('# top\nstorage.driver: posix\n# mid\nsearch.timeout: 25\n');

    writeFileSync(conf(sb), '# header\r\n\r\nkeep.crlf: yes\r\nsearch.timeout: 3\n# footer\r\n');
    expect((await write(sb, 'set')).code).toBe(0);
    expect(readFileSync(conf(sb), 'utf8')).toBe('# header\r\n\r\nkeep.crlf: yes\r\nsearch.timeout: 25\n# footer\r\n');

    writeFileSync(conf(sb), 'only.key: 1\n');
    expect((await write(sb, 'unset', 'timeout')).code).toBe(0);
    expect(readFileSync(conf(sb), 'utf8')).toBe('only.key: 1\n');
  });

  it('keeps unset a true no-op on a missing key and a zero-byte file', async () => {
    const sb = stage('posix', 'cfg-preserve');
    writeFileSync(conf(sb), '');
    expect((await write(sb, 'unset')).code).toBe(0);
    expect(existsSync(conf(sb))).toBe(true);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);

    writeFileSync(conf(sb), '');
    const t0 = new Date(1_700_000_000_000);
    utimesSync(conf(sb), t0, t0);
    expect((await write(sb, 'unset')).code).toBe(0);
    expect(readFileSync(conf(sb), 'utf8')).toBe('');
    expect(statSync(conf(sb)).mtimeMs).toBe(t0.getTime());

    writeFileSync(conf(sb), 'alpha.x: 1\nbeta.y: 2');
    utimesSync(conf(sb), t0, t0);
    expect((await write(sb, 'unset', 'timeout')).code).toBe(0);
    expect(readFileSync(conf(sb), 'utf8')).toBe('alpha.x: 1\nbeta.y: 2');
    expect(statSync(conf(sb)).mtimeMs).toBe(t0.getTime());
  });

  it('refuses empty, carriage-return, and newline values and malformed keys without modifying config', async () => {
    const sb = stage('posix', 'cfg-write-refuse');
    writeFileSync(conf(sb), 'storage.driver: posix\n');
    for (const [key, value] of [
      ['timeout', ''],
      ['timeout', 'bad\rval'],
      ['timeout', 'bad\nval'],
      ['bad:key', 'x'],
      ['bad key', 'x'],
    ] as const) {
      rmSync(conf(sb), { force: true });
      writeFileSync(conf(sb), 'storage.driver: posix\n');
      const r = await write(sb, 'set', key, value);
      expect(r.code, `${key}=${JSON.stringify(value)}`).toBe(1);
      expect(r.stderr).toContain('config: error:');
      expect(readFileSync(conf(sb), 'utf8')).toBe('storage.driver: posix\n');
    }
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
  });

  it('reads a configuration that is a folder as no drawer, the folder untouched and no stage or lock left', async () => {
    const sb = stage('posix', 'cfg-write-folder');
    rmSync(conf(sb), { force: true });
    mkdirSync(conf(sb));
    const r = await write(sb, 'set');
    expect(r.code).toBe(1);
    expect(r.stdout).toBe('');
    expect(r.stderr).toContain(`no drawer found from ${sb}`);
    expect(r.stderr).toContain('ctx init');
    expect(readdirSync(conf(sb))).toEqual([]);
    expect(readdirSync(join(sb, '.contexture')).filter((n) => n.startsWith('config.tmp.'))).toEqual([]);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
  });
});
describe.concurrent('the configuration owner: the lock, its waits, and its signals', () => {
  it('a second writer waits while a live holder holds the lock and lands once it is released', async () => {
    const sb = stage('posix', 'cfg-lock-wait');
    writeFileSync(conf(sb), '');
    const release = holdLock(sb, configLock(), 'live');
    let done = false;
    const writer = write(sb, 'set').finally(() => {
      done = true;
    });
    await new Promise((r) => setTimeout(r, 1500));
    expect(done).toBe(false);
    expect(existsSync(conf(sb))).toBe(true);
    release();
    const w = await writer;
    expect([w.code, w.stderr]).toEqual([0, '']);
    expect(readFileSync(conf(sb), 'utf8')).toBe('search.timeout: 25\n');
  });
  it(`a live holder refuses the writer rc 2 ERR_STORAGE_LOCKED after its ${WAIT_S} s wait, the holder's lock kept`, LOCK_TIMEOUT, async () => {
    const sb = stage('posix', 'cfg-lock-timeout');
    const release = holdLock(sb, configLock(), 'live');
    const t0 = performance.now();
    const r = await write(sb, 'set', 'timeout', '25', LOCK_TIMEOUT.timeout);
    const ms = performance.now() - t0;
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', `config.lock: error: the configuration lock is held (${WAIT_S} s timeout) (ERR_STORAGE_LOCKED)\n`]);
    expect(ms, `waited ${ms} ms`).toBeGreaterThanOrEqual(WAIT_S * 1000 * 0.95);
    expect(existsSync(lockPath(sb, configLock()))).toBe(true);
    release();
  });
  it('breaks a dead-pid lock at once and a pidless lock after its grace', async () => {
    const sb = stage('posix', 'cfg-lock-stale');
    writeFileSync(conf(sb), '');
    holdLock(sb, configLock(), 'dead');
    const t0 = performance.now();
    const r1 = await write(sb, 'set');
    expect([r1.code, r1.stderr]).toEqual([0, '']);
    expect(performance.now() - t0).toBeLessThan(WAIT_S * 1000 / 2);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);

    holdLock(sb, configLock(), 'pidless');
    const r2 = await write(sb, 'set', 'timeout', '20');
    expect([r2.code, r2.stderr]).toEqual([0, '']);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
    expect(readFileSync(conf(sb), 'utf8')).toBe('search.timeout: 20\n');
  });
  it('refuses an unwritable lock folder with rc 2 ERR_STORAGE_WRITE', async () => {
    const sb = stage('posix', 'cfg-lock-unwritable');
    mkdirSync(join(sb, '.contexture', 'tmp'), { recursive: true });
    writeFileSync(dirname(lockPath(sb, configLock())), 'not a directory\n');
    const r = await write(sb, 'set');
    expect([r.code, r.stderr]).toEqual([2, 'config.lock: error: cannot create the configuration lock folder (ERR_STORAGE_WRITE)\n']);
  });
});
describe.concurrent('the configuration owner: schema discovery, driver collisions, and --as aliases', () => {
  it('refuses a driver schema key colliding with core storage.driver or another driver, and reads no driver config outside the two places the resolver finds a driver', async () => {
    const sb = stage('posix', 'cfg-driver-collision');
    put(join(sb, '.contexture/extensions/storage/drivers/bad/config'), 'driver: optional string\n');
    const r = await run(sb, ['config', 'schema', 'storage']);
    expect([r.code, r.stderr]).toEqual([1, "ctx config: error: driver 'bad' config key 'storage.driver' collides with an existing storage key (ERR_INVALID_ARGUMENT)\n"]);

    const sb2 = stage('posix', 'cfg-driver-dup');
    put(join(sb2, '.contexture/extensions/storage/drivers/drv1/config'), 'shared: optional string\n');
    put(join(sb2, '.contexture/extensions/storage/drivers/drv2/config'), 'shared: optional string\n');
    const dup = await run(sb2, ['config', 'schema', 'storage']);
    expect([dup.code, dup.stderr]).toEqual([1, "ctx config: error: driver 'drv2' config key 'storage.shared' collides with an existing storage key (ERR_INVALID_ARGUMENT)\n"]);

    const sb3 = stage('posix', 'cfg-driver-retired');
    const ctx3 = join(sb3, '.contexture');
    put(join(ctx3, 'storage/drivers/alt/config'), 'core_opt: optional string default one\n');
    put(join(ctx3, 'drivers/wsd/config'), 'ws_opt: optional string default two\n');
    put(join(ctx3, 'extensions/storage/drivers/alt/config'), 'ext_opt: optional string default three\n');
    put(join(ctx3, 'extensions/storage/drivers/posix/config'), 'ext_posix_opt: optional string default four\n');
    const shd = await run(sb3, ['config', 'schema', 'storage']);
    expect([shd.code, shd.stderr]).toEqual([0, '']);
    expect(shd.stdout).toBe('storage:\n  driver: optional string default posix\n    Active storage backend driver name.\n  ext_opt: optional string default three\n');
  });
  it('treats help as reserved, reads a workspace whose path holds spaces, and reads --as aliases from an install record', async () => {
    const ws = join(sandbox('cfg-spaces'), 'ws with spaces');
    mkdirSync(ws);
    const base = stage('posix', 'cfg-spaces-base');
    spawnSync('cp', ['-R', join(base, '.contexture'), join(ws, '.contexture')]);
    const ctxDir = join(ws, '.contexture');
    put(join(ctxDir, 'modules/help/config'), 'opt: optional string default h\n');
    put(join(ctxDir, 'modules/with/config'), 'opt: optional string default ok\n');
    put(join(ctxDir, 'extensions/modules/memo2/config'), 'retention: optional integer default 30\n');
    // the record's extension line names the extension, its file name only when it has none
    put(join(ctxDir, 'extensions/.state/memo-record.files'), 'package pkg-memo\nmodule memo2 memo\n');
    put(join(ctxDir, 'extensions/modules/notes2/config'), 'keep: optional boolean default true\n');
    put(join(ctxDir, 'extensions/.state/pkg-notes.files'), 'module notes2 notes\n');

    const help = await run(ws, ['config', 'get', 'help.opt']);
    expect([help.code, help.stderr]).toEqual([1, "ctx config: error: unknown configuration namespace 'help' (ERR_ENTITY_NOT_FOUND)\n"]);
    expect((await run(ws, ['config', 'get', 'with.opt'])).stdout).toBe('ok\n');
    const memo = await run(ws, ['config', 'schema', 'memo2']);
    expect(memo.stdout).toBe('memo2 (alias of memo from extension pkg-memo):\n  retention: optional integer default 30\n');
    expect((await run(ws, ['config', 'schema', 'notes2'])).stdout).toBe('notes2 (alias of notes from extension pkg-notes):\n  keep: optional boolean default true\n');
  });
});
describe.concurrent('the configuration owner: the assembly and the reserved names', () => {
  it('assembles workspace config (load, get, schema), excludes extension.*, and warns on undeclared and legacy keys', async () => {
    const sb = stage('posix', 'cfg-assembly');
    const ctxDir = join(sb, '.contexture');
    put(join(ctxDir, 'modules/demo/config'), 'flag: optional boolean default false\n  Demo flag.\nsecret: optional string\n  Optional secret.\n');
    writeFileSync(join(ctxDir, 'config'), ['extension.my-pkg: ./extensions/my-pkg --as=x=y', 'search.timeout: 25', 'demo.flag: true', 'session.storage.driver: posix', 'uninstalled.opt: hello', ''].join('\n'));
    writeFileSync(join(ctxDir, 'storage.conf'), 'storage.driver: posix\n');

    const loaded = await run(sb, ['config', 'load']);
    expect([loaded.code, loaded.stdout]).toEqual([0, `search.timeout: 25\nstorage.driver: posix (default)\ncatalog.official: ${OFFICIAL} (default)\ndemo.flag: true\n`]);
    expect(loaded.stderr).toBe(
      [
        'ctx config: warning: legacy storage configuration is deprecated; move settings into the workspace configuration',
        "ctx config: warning: legacy key 'session.storage.driver' is deprecated; use 'storage.driver'",
        "ctx config: warning: undeclared configuration key 'uninstalled.opt'",
        '',
      ].join('\n'),
    );

    const json = await run(sb, ['config', 'load', '--module=search', '--json']);
    expect(json.code).toBe(0);
    expect(JSON.parse(json.stdout)).toEqual({ entries: [{ namespace: 'search', key: 'timeout', full_key: 'search.timeout', value: '25', type: 'integer', source: 'config' }] });

    expect((await run(sb, ['config', 'get', 'search.timeout'])).stdout).toBe('25\n');
    expect((await run(sb, ['config', 'get', 'storage.driver'])).stdout).toBe('posix\n');
    const unset = await run(sb, ['config', 'get', 'demo.secret']);
    expect([unset.code, unset.stderr]).toEqual([1, "ctx config: error: configuration key 'demo.secret' is not set (ERR_ENTITY_NOT_FOUND)\n"]);
    const pkg = await run(sb, ['config', 'get', 'extension.my-pkg']);
    expect([pkg.code, pkg.stderr]).toEqual([1, "ctx config: error: extension declarations are managed by 'ctx extension list' (ERR_INVALID_ARGUMENT)\n"]);

    const schemaJson = await run(sb, ['config', 'schema', 'demo', '--json']);
    expect([schemaJson.code, schemaJson.stderr]).toEqual([0, '']);
    expect(JSON.parse(schemaJson.stdout)).toEqual({
      schemas: [
        {
          namespace: 'demo',
          keys: [
            { key: 'flag', full_key: 'demo.flag', presence: 'optional', type: 'boolean', default: 'false', description: 'Demo flag.' },
            { key: 'secret', full_key: 'demo.secret', presence: 'optional', type: 'string', description: 'Optional secret.' },
          ],
        },
      ],
    });
  });
  it('reads an install record alike in LF and CRLF for an aliased module', async () => {
    const sb = stage('posix', 'cfg-alias-crlf');
    put(join(sb, '.contexture/extensions/modules/memo3/config'), 'r: optional integer default 1\n');
    put(join(sb, '.contexture/extensions/.state/pkg-m3.files'), 'package pkg-m3\r\nmodule memo3 memo\r\n');
    const r = await run(sb, ['config', 'schema', 'memo3', '--json']);
    expect(JSON.parse(r.stdout).schemas[0]).toMatchObject({ namespace: 'memo3', alias_of: 'memo', extension: 'pkg-m3' });
  });
});
describe.concurrent('the configuration owner: help surfaces and leaks', () => {
  it('ctx search config and ctx store config teach only their own forms, with zero drawer-path leaks', async () => {
    const sb = stage('posix', 'cfg-help');
    for (const args of [
      ['search', 'config'],
      ['search', 'config', '--help'],
      ['search', 'config', 'set', '--help'],
      ['store', 'config'],
      ['store', 'config', 'schema', '--help'],
    ]) {
      const r = await run(sb, args);
      expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
      for (const line of r.stdout.split('\n')) expect(leaks(line)).toBe(false);
    }
  });
});
