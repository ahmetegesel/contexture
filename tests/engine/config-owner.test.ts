import { chmodSync, closeSync, constants, existsSync, linkSync, mkdirSync, openSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { describe, expect, it } from 'vitest';
import { configLock, leaks, lockPath } from '../support/drawer';
import { exec, launch, type Run } from '../support/exec';
import { holdLock } from '../support/locks';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';

// The native configuration owner, through the public surfaces (ctx config, ctx search config,
// ctx store config) and the private engine entry's forms (engine config <form>), which the
// shell callers reach: the reader grammar, the locked writer, the schema grammar and the value
// check, schema discovery, the assembly, the owner verb, and the store config hook.

const STORAGE_CONFIG = join(ROOT, 'base/.contexture/storage/config');
const WAIT_S = 60;
// A held lock is refused after the contract's 600 polls of 0.1 s, which is 60 s of sleep but not
// 60 s of wall clock on a host that stretches a 100 ms sleep: here 600 sleeps took 94 s, so the
// wait spends about 97 s. These bounds leave room for that granularity, never for a hang: the
// lower bound still proves the wait happened, and the exec bound is one test's own clock.
const SLEEP_SLACK_S = 240;
const LOCK_TIMEOUT = { timeout: (WAIT_S + SLEEP_SLACK_S + 60) * 1000 };

const entry = (sb: string): string => join(sb, '.contexture/engine');

function cfg(sb: string, form: string, args: readonly string[] = [], { env, input, cwd }: { env?: Record<string, string>; input?: string; cwd?: string } = {}): Promise<Run> {
  return exec(entry(sb), ['config', form, ...args], { cwd: cwd ?? sb, env, input, timeout: (WAIT_S + SLEEP_SLACK_S) * 1000 });
}

// a form whose argument holds bytes an argv string cannot carry, built by printf in a shell
const cfgBytes = (sb: string, script: string): Promise<Run> => exec('sh', ['-c', script, 'sh', entry(sb), join(sb, '.contexture')], { cwd: sb });

function fakeDriver(sb: string, name: string): void {
  const card = `{"driver":"${name}","version":"4.0.0","contract":"4","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"exact match"}],"optional":["store"]}`;
  put(join(sb, '.contexture/extensions/storage/drivers', name, 'driver'), ['#!/bin/sh', 'case "${1:-}" in', `  capability) printf '%s\\n' '${card}'; exit 0 ;;`, '  *) exit 0 ;;', 'esac', ''].join('\n'), 0o755);
}

async function until(test: () => boolean, ms = 30_000): Promise<void> {
  const t0 = performance.now();
  while (!test()) {
    if (performance.now() - t0 > ms) throw new Error('the condition never held');
    await new Promise((r) => setTimeout(r, 20));
  }
}

describe.concurrent('the configuration owner: the core storage schema and the reader grammar', () => {
  it('parses base/.contexture/storage/config cleanly', async () => {
    const sb = stage('posix', 'cfg-storage-schema');
    const r = await cfg(sb, 'schema-parse', [STORAGE_CONFIG, 'storage']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe('driver\toptional\tstring\t\t\t\t1\tposix\tActive storage backend driver name.\n');
  });

  it('reads colon and equals separators, exact key matches, trimmed horizontal whitespace, quotes, comments, CRLF, and first non-empty wins', async () => {
    const sb = stage('posix', 'cfg-reader');
    const conf = join(sb, 'config');
    writeFileSync(
      conf,
      [
        '# leading comment',
        '  storage.driver.extra: wrong',
        'storage.driver: "" # empty quoted skipped',
        'storage.driver:   # empty unquoted skipped',
        '  storage.driver  =  "fixture"  # inline comment\r',
        'storage.driver: posix # later value loses',
        "hash.single: 'keep # hash' # trailing comment",
        'hash.double: "keep \\"quotes\\" and \\\\slash # hash" # note',
        'url.val = https://example.com:8443/path=1 # keeps colon and equals',
        'padded.val:   plain value   # comment',
        '',
      ].join('\n'),
    );
    const get = async (k: string) => (await cfg(sb, 'get-file', [conf, k])).stdout;
    expect(await get('storage.driver')).toBe('fixture\n');
    expect(await get('storage.driver.extra')).toBe('wrong\n');
    expect(await get('hash.single')).toBe('keep # hash\n');
    expect(await get('hash.double')).toBe('keep "quotes" and \\slash # hash\n');
    expect(await get('url.val')).toBe('https://example.com:8443/path=1\n');
    expect(await get('padded.val')).toBe('plain value\n');

    const miss = await cfg(sb, 'get-file', [conf, 'missing.key']);
    expect([miss.code, miss.stdout, miss.stderr]).toEqual([1, '', '']);
  });

  it('assembles every key by its first non-empty value in the grammar and warns undeclared keys in file order', async () => {
    const sb = stage('posix', 'cfg-list');
    put(join(sb, '.contexture/modules/lst/config'), 'single: optional string\ndouble: optional string\nurl: optional string\npadded: optional string\n');
    writeFileSync(
      join(sb, '.contexture/config'),
      ["lst.single: '' # empty", "lst.single: 'keep # hash' # trailing", 'zz.later: 1', 'lst.double = "keep \\"q\\" \\\\s # h"', 'lst.url = https://e.com:8443/p=1 # c\r', 'lst.padded:   plain value  ', 'aa.first: 2', ''].join('\n'),
    );
    const r = await run(sb, ['config', 'load', '--json']);
    expect(r.code).toBe(0);
    expect(JSON.parse(r.stdout).entries.map((e: { full_key: string; value: string }) => [e.full_key, e.value])).toEqual([
      ['search.timeout', '10'],
      ['storage.driver', 'posix'],
      ['lst.single', 'keep # hash'],
      ['lst.double', 'keep "q" \\s # h'],
      ['lst.url', 'https://e.com:8443/p=1'],
      ['lst.padded', 'plain value'],
    ]);
    expect(r.stderr).toBe("ctx config: warning: undeclared configuration key 'zz.later'\nctx config: warning: undeclared configuration key 'aa.first'\n");
  });

  it('refuses unreadable, NUL-containing, invalid UTF-8, or malformed quoted config files, and warns on malformed lines in the assembly', async ({ onTestFinished }) => {
    const sb = stage('posix', 'cfg-reader-refuse');
    const conf = join(sb, '.contexture/config');
    writeFileSync(conf, Buffer.from('storage.driver: posix\0\n'));
    const nul = await cfg(sb, 'get-file', [conf, 'storage.driver']);
    expect([nul.code, nul.stderr]).toEqual([2, 'config: error: the workspace configuration contains a NUL byte (ERR_STORAGE_READ)\n']);

    writeFileSync(conf, Buffer.concat([Buffer.from('storage.driver: '), Buffer.from([0xff, 0x0a])]));
    const badUtfGet = await cfg(sb, 'get-file', [conf, 'storage.driver']);
    expect([badUtfGet.code, badUtfGet.stderr]).toEqual([2, 'config: error: the workspace configuration is not valid UTF-8 (ERR_STORAGE_READ)\n']);
    const badUtfLoad = await run(sb, ['config', 'load']);
    expect([badUtfLoad.code, badUtfLoad.stdout, badUtfLoad.stderr]).toEqual([2, '', 'config: error: the workspace configuration is not valid UTF-8 (ERR_STORAGE_READ)\n']);

    writeFileSync(conf, 'storage.driver: "unclosed\n');
    const bad = await cfg(sb, 'get-file', [conf, 'storage.driver']);
    expect([bad.code, bad.stderr]).toEqual([2, "config: error: malformed quoted value for key 'storage.driver' at line 1 (ERR_INVALID_ARGUMENT)\n"]);

    if (!ROOT_USER) {
      writeFileSync(conf, 'storage.driver: posix\n');
      chmodPlant(conf, 0o200, 0o644, onTestFinished);
      const unreadable = await cfg(sb, 'get-file', [conf, 'storage.driver']);
      expect([unreadable.code, unreadable.stderr]).toEqual([2, 'config: error: cannot read the workspace configuration (ERR_STORAGE_READ)\n']);
      chmodSync(conf, 0o644);
    }

    writeFileSync(conf, 'badline\n: emptykey\nbad.q: "unclosed\nsearch.timeout: 7\n');
    const warned = await run(sb, ['config', 'load']);
    expect([warned.code, warned.stdout]).toEqual([0, 'search.timeout: 7\nstorage.driver: posix (default)\n']);
    expect(warned.stderr).toBe(
      [
        'config: warning: ignoring malformed line 1 in the workspace configuration',
        'config: warning: ignoring empty key at line 2 in the workspace configuration',
        "config: warning: ignoring malformed quoted value for 'bad.q' at line 3",
        '',
      ].join('\n'),
    );
  });

  it('reads the drawer CTX_DIR names, else CTX_ROOT\'s, else the nearest one walking up, the driver configured else posix', async () => {
    const sb = stage('posix', 'cfg-drawer');
    writeFileSync(join(sb, '.contexture/config'), 'a.b: here\nsession.storage.driver: legacy\n');
    mkdirSync(join(sb, 'sub/deep'), { recursive: true });
    // the harness makes a drawer in the working folder it runs a call from, so the walk starts from a subfolder entered first
    expect((await exec('sh', ['-c', 'cd sub/deep && "$1" config get a.b', 'sh', entry(sb)], { cwd: sb })).stdout).toBe('here\n');
    const other = stage('posix', 'cfg-drawer-other');
    writeFileSync(join(other, '.contexture/config'), 'a.b: there\n');
    expect((await cfg(other, 'get', ['a.b'], { env: { CTX_ROOT: sb } })).stdout).toBe('here\n');
    expect((await cfg(sb, 'get', ['a.b'], { env: { CTX_DIR: join(other, '.contexture'), CTX_ROOT: sb } })).stdout).toBe('there\n');
    expect((await cfg(sb, 'get', ['a.b', join(other, '.contexture')], { env: { CTX_ROOT: sb } })).stdout).toBe('there\n');
    expect((await cfg(sb, 'driver', [join(sb, '.contexture')])).stdout).toBe('legacy\n');
    expect((await cfg(other, 'driver', [join(other, '.contexture')])).stdout).toBe('posix\n');
    writeFileSync(join(other, '.contexture/storage.conf'), 'storage.driver: old\n');
    expect((await cfg(other, 'driver', [join(other, '.contexture')])).stdout).toBe('old\n');
  });
});

describe.concurrent('the configuration owner: the locked writer and preservation', () => {
  it('writes canonical lines, quotes special values to round-trip, deduplicates keys in place, and supports raw writes', async () => {
    const sb = stage('posix', 'cfg-writer');
    const ctxDir = join(sb, '.contexture');
    const conf = join(ctxDir, 'config');

    expect((await cfg(sb, 'set', ['storage.driver', 'posix', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('storage.driver: posix\n');

    for (const val of ['hello # hash', ' lead', 'tail ', 'say "hi"', "it's ok", 'a\\b']) {
      expect((await cfg(sb, 'set', ['mod.msg', val, ctxDir])).code).toBe(0);
      const got = await cfg(sb, 'get', ['mod.msg', ctxDir]);
      expect([got.code, got.stdout]).toEqual([0, `${val}\n`]);
    }
    expect(readFileSync(conf, 'utf8')).toBe('storage.driver: posix\nmod.msg: "a\\\\b"\n');

    expect((await cfg(sb, 'set-raw', ['package.pkg-a', './catalog/pkg-a --as=a=b', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toContain('package.pkg-a: ./catalog/pkg-a --as=a=b\n');

    writeFileSync(conf, '# top\nfoo.k = one\n# mid\nfoo.k: two\nother.k: keep\n');
    expect((await cfg(sb, 'set', ['foo.k', 'three', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('# top\nfoo.k: three\n# mid\nother.k: keep\n');
  });

  it('preserves unrelated lines, comments, blank lines, CRLF, no-trailing-newline, and 0-byte files byte for byte, and keeps unset a true no-op', async () => {
    const sb = stage('posix', 'cfg-preserve');
    const ctxDir = join(sb, '.contexture');
    const conf = join(ctxDir, 'config');

    expect((await cfg(sb, 'unset', ['storage.driver', ctxDir])).code).toBe(0);
    expect(existsSync(conf)).toBe(false);
    expect(existsSync(dirname(lockPath(sb, configLock())))).toBe(false);

    writeFileSync(conf, '');
    const t0 = new Date(1_700_000_000_000);
    utimesSync(conf, t0, t0);
    expect((await cfg(sb, 'unset', ['storage.driver', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('');
    expect(statSync(conf).mtimeMs).toBe(t0.getTime());

    writeFileSync(conf, 'alpha.x: 1\nbeta.y: 2');
    utimesSync(conf, t0, t0);
    expect((await cfg(sb, 'unset', ['missing.k', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('alpha.x: 1\nbeta.y: 2');
    expect(statSync(conf).mtimeMs).toBe(t0.getTime());

    expect((await cfg(sb, 'unset', ['alpha.x', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('beta.y: 2');

    writeFileSync(conf, '# header\r\n\r\nkeep.crlf: yes\r\nmod.key: old\n# footer\r\n');
    expect((await cfg(sb, 'set', ['mod.key', 'new', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('# header\r\n\r\nkeep.crlf: yes\r\nmod.key: new\n# footer\r\n');

    writeFileSync(conf, 'only.key: 1\n');
    expect((await cfg(sb, 'unset', ['only.key', ctxDir])).code).toBe(0);
    expect(existsSync(conf)).toBe(true);
    expect(readFileSync(conf, 'utf8')).toBe('');
  });

  it('refuses CR, LF, empty values, malformed keys, and invalid UTF-8 without modifying config', async () => {
    const sb = stage('posix', 'cfg-write-refuse');
    const ctxDir = join(sb, '.contexture');
    const conf = join(ctxDir, 'config');
    writeFileSync(conf, 'storage.driver: posix\n');

    for (const [form, args, line] of [
      ['set', ['storage.driver', 'bad\rval', ctxDir], "value for 'storage.driver' holds a carriage return"],
      ['set', ['storage.driver', 'bad\nval', ctxDir], "value for 'storage.driver' holds a newline"],
      ['set', ['storage.driver', '', ctxDir], "empty value for key 'storage.driver' (use unset to remove a key)"],
      ['set', ['bad:key', 'x', ctxDir], "malformed configuration key 'bad:key'"],
      ['set', ['bad=key', 'x', ctxDir], "malformed configuration key 'bad=key'"],
      ['set', ['bad key', 'x', ctxDir], "malformed configuration key 'bad key'"],
      ['set', ['bad#key', 'x', ctxDir], "malformed configuration key 'bad#key'"],
      ['set', ['#lead', 'x', ctxDir], "malformed configuration key '#lead'"],
      ['set', ['', 'x', ctxDir], 'configuration key cannot be empty'],
      ['unset', ['bad:key', ctxDir], "malformed configuration key 'bad:key'"],
    ] as const) {
      const r = await cfg(sb, form, args);
      expect([r.code, r.stderr], `${form} ${JSON.stringify(args)}`).toEqual([1, `config: error: ${line} (ERR_INVALID_ARGUMENT)\n`]);
    }

    const badUtf8 = await cfgBytes(sb, 'v=$(printf "\\377"); "$1" config set mod.k "$v" "$2"');
    expect([badUtf8.code, badUtf8.stderr]).toEqual([1, "config: error: value for 'mod.k' is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n"]);
    const badKey = await cfgBytes(sb, 'k=$(printf "a\\tb"); "$1" config set "$k" v "$2"');
    expect([badKey.code, badKey.stderr]).toEqual([1, "config: error: malformed configuration key 'a\tb' (ERR_INVALID_ARGUMENT)\n"]);
    expect(readFileSync(conf, 'utf8')).toBe('storage.driver: posix\n');

    const badConf = Buffer.concat([Buffer.from('storage.driver: '), Buffer.from([0xff, 0x0a])]);
    writeFileSync(conf, badConf);
    const badConfWrite = await cfg(sb, 'set', ['search.timeout', '15', ctxDir]);
    expect([badConfWrite.code, badConfWrite.stderr]).toEqual([2, 'config: error: the workspace configuration is not valid UTF-8 (ERR_STORAGE_READ)\n']);
    expect(readFileSync(conf).equals(badConf)).toBe(true);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
  });

  it('refuses a write over a configuration that is a folder rc 2, the folder untouched and no stage or lock left', async () => {
    const sb = stage('posix', 'cfg-write-folder');
    const ctxDir = join(sb, '.contexture');
    mkdirSync(join(ctxDir, 'config'));
    const writes = [cfg(sb, 'set', ['search.timeout', '15', ctxDir]), cfg(sb, 'set-raw', ['package.x', './x', ctxDir]), run(sb, ['search', 'config', 'set', 'timeout', '15'])];
    for (const r of await Promise.all(writes)) expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'config: error: cannot write the workspace configuration (ERR_STORAGE_WRITE)\n']);
    expect(readdirSync(join(ctxDir, 'config'))).toEqual([]);
    expect(readdirSync(ctxDir).filter((n) => n.startsWith('config.tmp.'))).toEqual([]);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
  });

  it('puts the saved bytes and mode back only while the configuration holds the expected bytes, rc 3 writing nothing when another writer changed it', async () => {
    const sb = stage('posix', 'cfg-restore');
    const ctxDir = join(sb, '.contexture');
    const conf = join(ctxDir, 'config');
    const saved = put(join(ctxDir, 'tmp/run/saved'), 'a: 1\n', 0o640);
    const expected = put(join(ctxDir, 'tmp/run/expect'), 'a: 2\n');
    writeFileSync(conf, 'a: 3\n');
    expect((await cfg(sb, 'restore', [saved, expected, ctxDir])).code).toBe(3);
    expect(readFileSync(conf, 'utf8')).toBe('a: 3\n');
    writeFileSync(conf, 'a: 2\n');
    const back = await cfg(sb, 'restore', [saved, expected, ctxDir]);
    expect([back.code, back.stderr]).toEqual([0, '']);
    expect(readFileSync(conf, 'utf8')).toBe('a: 1\n');
    expect(statSync(conf).mode & 0o777).toBe(0o640);
    writeFileSync(conf, 'a: 2\n');
    expect((await cfg(sb, 'restore', ['-', expected, ctxDir])).code).toBe(0);
    expect(existsSync(conf)).toBe(false);
    expect((await cfg(sb, 'restore', ['-', expected, ctxDir])).code).toBe(3);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
  });
});

describe.concurrent('the configuration owner: the lock, its waits, and its signals', () => {
  it.for([
    ['SIGINT', 130],
    ['SIGTERM', 143],
    ['SIGHUP', 129],
  ] as const)('a %s while the writer holds the lock and stages removes the lock and the stage, exit %d, the configuration untouched', async ([sig, code]) => {
    const sb = stage('posix', `cfg-sig-${sig}`);
    const ctxDir = join(sb, '.contexture');
    writeFileSync(join(ctxDir, 'config'), 'storage.driver: posix\n');
    const release = holdLock(sb, configLock(), 'live');
    const w = launch(entry(sb), ['config', 'set', 'search.timeout', '25', ctxDir], { cwd: sb });
    // the stage is the writer's config.tmp.<pid>; a FIFO there blocks its open once it holds the lock
    const stageFile = join(ctxDir, `config.tmp.${w.child.pid}`);
    expect(spawnSync('mkfifo', [stageFile]).status).toBe(0);
    release();
    await until(() => existsSync(join(lockPath(sb, configLock()), 'pid')) && readFileSync(join(lockPath(sb, configLock()), 'pid'), 'utf8') === `${w.child.pid}\n`);
    await new Promise((r) => setTimeout(r, 100));
    w.signal(sig);
    const r = await w.result;
    expect([r.code, r.stdout, r.stderr]).toEqual([code, '', '']);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
    expect(readdirSync(ctxDir).filter((n) => n.startsWith('config.tmp.'))).toEqual([]);
    expect(readFileSync(join(ctxDir, 'config'), 'utf8')).toBe('storage.driver: posix\n');
  });

  it('a signal whose cleanup removed the stage before the writer opened it leaves no stage, the writer never making it again', async () => {
    const sb = stage('posix', 'cfg-sig-stage-race');
    const ctxDir = join(sb, '.contexture');
    writeFileSync(join(ctxDir, 'config'), 'storage.driver: posix\n');
    const release = holdLock(sb, configLock(), 'live');
    const w = launch(entry(sb), ['config', 'set', 'search.timeout', '25', ctxDir], { cwd: sb });
    // a FIFO at the stage blocks the writer's open while it holds the lock; a hard link to it
    // outside the drawer opens its read end once the cleanup has removed the stage's name
    const stageFile = join(ctxDir, `config.tmp.${w.child.pid}`);
    const link = join(sb, 'stage-fifo');
    expect(spawnSync('mkfifo', [stageFile]).status).toBe(0);
    linkSync(stageFile, link);
    release();
    const lock = lockPath(sb, configLock());
    await until(() => existsSync(join(lock, 'pid')) && readFileSync(join(lock, 'pid'), 'utf8') === `${w.child.pid}\n`);
    // a lock folder of many files keeps the cleanup removing it long after the stage
    for (let i = 0; i < 30000; i++) writeFileSync(join(lock, `f${i}`), '');
    w.signal('SIGTERM');
    await until(() => !existsSync(stageFile));
    const fd = openSync(link, constants.O_RDONLY | constants.O_NONBLOCK);
    const r = await w.result;
    closeSync(fd);
    expect([r.code, r.stdout, r.stderr]).toEqual([143, '', '']);
    expect(readdirSync(ctxDir).filter((n) => n.startsWith('config.tmp.'))).toEqual([]);
    expect(existsSync(lock)).toBe(false);
    expect(readFileSync(join(ctxDir, 'config'), 'utf8')).toBe('storage.driver: posix\n');
  });

  it('a waiter stopped while a live holder holds the lock removes nothing, the holder keeping its lock', async () => {
    const sb = stage('posix', 'cfg-sig-waiter');
    const ctxDir = join(sb, '.contexture');
    const release = holdLock(sb, configLock(), 'live');
    const w = launch(entry(sb), ['config', 'set', 'search.timeout', '25', ctxDir], { cwd: sb });
    await new Promise((r) => setTimeout(r, 400));
    w.signal('SIGTERM');
    const r = await w.result;
    expect([r.code, r.stderr]).toEqual([143, '']);
    expect(readFileSync(join(lockPath(sb, configLock()), 'pid'), 'utf8')).toBe(`${process.pid}\n`);
    expect(existsSync(join(ctxDir, 'config'))).toBe(false);
    release();
  });

  it('serializes concurrent writers without losing keys', async () => {
    const sb = stage('posix', 'cfg-lock-concurrent');
    const ctxDir = join(sb, '.contexture');
    const keys = Array.from({ length: 8 }, (_, i) => `mod.k${i}`);
    const runs = await Promise.all(keys.map((k, i) => cfg(sb, 'set', [k, `v${i}`, ctxDir])));
    for (const r of runs) expect([r.code, r.stderr]).toEqual([0, '']);
    for (const [i, k] of keys.entries()) {
      const got = await cfg(sb, 'get', [k, ctxDir]);
      expect([got.code, got.stdout]).toEqual([0, `v${i}\n`]);
    }
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
  });

  it('a second writer waits while a live holder holds the lock and lands once it is released', async () => {
    const sb = stage('posix', 'cfg-lock-wait');
    const ctxDir = join(sb, '.contexture');
    const release = holdLock(sb, configLock(), 'live');
    let done = false;
    const writer = cfg(sb, 'set', ['storage.driver', 'posix', ctxDir]).finally(() => {
      done = true;
    });
    await new Promise((r) => setTimeout(r, 1500));
    expect(done).toBe(false);
    expect(existsSync(join(ctxDir, 'config'))).toBe(false);
    release();
    const w = await writer;
    expect([w.code, w.stderr]).toEqual([0, '']);
    expect(readFileSync(join(ctxDir, 'config'), 'utf8')).toBe('storage.driver: posix\n');
  });

  it(`a live holder refuses the writer rc 2 ERR_STORAGE_LOCKED after its ${WAIT_S} s wait, the holder's lock kept`, LOCK_TIMEOUT, async () => {
    const sb = stage('posix', 'cfg-lock-timeout');
    const ctxDir = join(sb, '.contexture');
    const release = holdLock(sb, configLock(), 'live');
    const t0 = performance.now();
    const r = await cfg(sb, 'set', ['storage.driver', 'posix', ctxDir]);
    const ms = performance.now() - t0;
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', `config.lock: error: the configuration lock is held (${WAIT_S} s timeout) (ERR_STORAGE_LOCKED)\n`]);
    expect(ms, `waited ${ms} ms`).toBeGreaterThanOrEqual(WAIT_S * 1000 * 0.95);
    expect(existsSync(lockPath(sb, configLock()))).toBe(true);
    release();
  });

  it('breaks a dead-pid lock at once and a pidless lock after its grace', async () => {
    const sb = stage('posix', 'cfg-lock-stale');
    const ctxDir = join(sb, '.contexture');
    holdLock(sb, configLock(), 'dead');
    const t0 = performance.now();
    const r1 = await cfg(sb, 'set', ['storage.driver', 'posix', ctxDir]);
    expect([r1.code, r1.stderr]).toEqual([0, '']);
    expect(performance.now() - t0).toBeLessThan(WAIT_S * 1000 / 2);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);

    holdLock(sb, configLock(), 'pidless');
    const r2 = await cfg(sb, 'set', ['search.timeout', '20', ctxDir]);
    expect([r2.code, r2.stderr]).toEqual([0, '']);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
    expect(readFileSync(join(ctxDir, 'config'), 'utf8')).toBe('storage.driver: posix\nsearch.timeout: 20\n');
  });

  it('refuses an unwritable lock folder with rc 2 ERR_STORAGE_WRITE', async () => {
    const sb = stage('posix', 'cfg-lock-unwritable');
    const ctxDir = join(sb, '.contexture');
    mkdirSync(join(ctxDir, 'tmp'), { recursive: true });
    writeFileSync(dirname(lockPath(sb, configLock())), 'not a directory\n');
    const r = await cfg(sb, 'set', ['storage.driver', 'posix', ctxDir]);
    expect([r.code, r.stderr]).toEqual([2, 'config.lock: error: cannot create the configuration lock folder (ERR_STORAGE_WRITE)\n']);
  });

  it.skipIf(ROOT_USER)('does not spin when a stale lock cannot be removed, refusing rc 2 ERR_STORAGE_LOCKED after the wait', LOCK_TIMEOUT, async ({ onTestFinished }) => {
    const sb = stage('posix', 'cfg-lock-rm-fail');
    const ctxDir = join(sb, '.contexture');
    holdLock(sb, configLock(), 'dead');
    chmodPlant(dirname(lockPath(sb, configLock())), 0o555, 0o755, onTestFinished);
    const t0 = performance.now();
    const r = await cfg(sb, 'set', ['storage.driver', 'posix', ctxDir]);
    expect(performance.now() - t0).toBeGreaterThanOrEqual(WAIT_S * 1000 * 0.95);
    expect([r.code, r.stderr]).toEqual([2, `config.lock: error: the configuration lock is held (${WAIT_S} s timeout) (ERR_STORAGE_LOCKED)\n`]);
  });
});

describe.concurrent('the configuration owner: the schema grammar and the value check', () => {
  it('[modules-r-cwijk] parses all four types, optional/required, modifiers, defaults (with comments, quotes, and tabs), and 2-space descriptions', async () => {
    const sb = stage('posix', 'cfg-schema-ok');
    const schema = join(sb, 'config');
    writeFileSync(
      schema,
      [
        '# module config',
        'mode: optional string one-of fast|balanced|thorough default balanced # comment',
        '  Selects execution mode.',
        'tab_mode: optional string one-of a|b\tdefault a',
        '  Tab before default.',
        'retries: optional integer min -1 max 10 default 3 # retry count',
        '  Retry budget.',
        'enabled: required boolean',
        '  Whether module is active.',
        'db_path: optional path default .data/local.db',
        '  Storage file location.',
        'note: optional string default "hello # world" # quoted default',
        '  Quoted default with hash.',
        '',
      ].join('\n'),
    );
    const r = await cfg(sb, 'schema-parse', [schema, 'testmod']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe(
      [
        'mode\toptional\tstring\tfast|balanced|thorough\t\t\t1\tbalanced\tSelects execution mode.',
        'tab_mode\toptional\tstring\ta|b\t\t\t1\ta\tTab before default.',
        'retries\toptional\tinteger\t\t-1\t10\t1\t3\tRetry budget.',
        'enabled\trequired\tboolean\t\t\t\t0\t\tWhether module is active.',
        'db_path\toptional\tpath\t\t\t\t1\t.data/local.db\tStorage file location.',
        'note\toptional\tstring\t\t\t\t1\thello # world\tQuoted default with hash.',
        '',
      ].join('\n'),
    );
  });

  it.each([
    ['namespace: mymod\n', 'namespace'],
    ['UpperKey: optional string\n', 'invalid key'],
    ['1digit: optional string\n', 'invalid key'],
    ['a.b: optional string\n', 'invalid key'],
    ['dup: optional string\ndup: optional integer\n', 'declared twice'],
    ['k: required string default abc\n', 'required key cannot declare a default'],
    ['k: optional string one-of a|b default c\n', 'invalid default'],
    ['k: optional string one-of a||b\n', 'empty value'],
    ['k: optional string one-of a\tb|c\n', 'control character'],
    ['k: optional string one-of a|b bogus\n', 'unexpected clause'],
    ['k: optional string default foo one-of bar|baz\n', 'final clause'],
    ['k: optional string default "foo" one-of bar|baz\n', 'malformed quoted default'],
    ['k: optional integer default 10 min 1\n', 'final clause'],
    ['k: optional string default # only comment\n', 'requires a value'],
    ['k: optional integer min 10 max 5\n', 'exceeds max'],
    ['k: optional integer min abc\n', 'integer'],
    ['k: optional integer min 007\n', 'integer'],
    ['k: optional integer max 05\n', 'integer'],
    ['k: optional integer default 05\n', 'invalid default'],
    ['k: optional integer min 5 default 2\n', 'invalid default'],
    ['k: optional integer max 5 default 9\n', 'invalid default'],
    ['k: optional boolean default yes\n', 'invalid default'],
    ['k: optional string min 1\n', 'unsupported clause'],
    ['k: optional integer one-of 1|2\n', 'unsupported clause'],
    ['  orphaned description\nk: optional string\n', 'orphaned description'],
    ['k: optional string\n\n  orphaned after blank\n', 'orphaned description'],
    [' badindent: optional string\n', 'unexpected indentation'],
    ['k: optional string\r\r\n', 'holds a carriage return'],
  ])('[modules-r-cwijk] refuses invalid schema (%s)', async (body, expected) => {
    const sb = sandbox('cfg-schema-bad');
    const schema = join(sb, 'config');
    writeFileSync(schema, body);
    const r = await exec(join(ROOT, 'base/.contexture/engine'), ['config', 'schema-parse', schema, 'bad'], { cwd: sb });
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toMatch(/^bad: error: .* \(ERR_INVALID_ARGUMENT\)\n$/);
    expect(r.stderr).toContain(expected);
  });

  it('refuses a schema file that cannot be read rc 2 or holds a NUL byte rc 1', async () => {
    const sb = sandbox('cfg-schema-file');
    const engine = join(ROOT, 'base/.contexture/engine');
    const none = await exec(engine, ['config', 'schema-parse', join(sb, 'none'), 'lbl'], { cwd: sb });
    expect([none.code, none.stderr]).toEqual([2, 'lbl: error: cannot read schema file (ERR_STORAGE_READ)\n']);
    writeFileSync(join(sb, 'nul'), Buffer.from('k: optional string\0\n'));
    const nul = await exec(engine, ['config', 'schema-parse', join(sb, 'nul')], { cwd: sb });
    expect([nul.code, nul.stderr]).toEqual([1, 'schema: error: schema file contains a NUL byte (ERR_INVALID_ARGUMENT)\n']);
  });

  it('validates runtime values against type and constraints including leading-zero rejection', async () => {
    const sb = sandbox('cfg-val-check');
    const schema = put(
      join(sb, 'config'),
      'ab: optional string one-of a|b\nr1: optional integer min 1 max 10\nr0: optional integer min 0 max 10\nrn: optional integer min -5 max 10\nrm: optional integer min -10 max 10\nbo: optional boolean\npa: optional path\n',
    );
    const check = async (k: string, v: string) => (await exec(join(ROOT, 'base/.contexture/engine'), ['config', 'setting-check', schema, k, v, 'lbl'], { cwd: sb })).code;
    expect(await check('ab', 'a')).toBe(0);
    expect(await check('ab', 'c')).toBe(1);
    expect(await check('r1', '1')).toBe(0);
    expect(await check('r0', '0')).toBe(0);
    expect(await check('rn', '-1')).toBe(0);
    expect(await check('r1', '05')).toBe(1);
    expect(await check('rm', '-05')).toBe(1);
    expect(await check('r1', '0')).toBe(1);
    expect(await check('r1', '11')).toBe(1);
    expect(await check('r1', 'ten')).toBe(1);
    expect(await check('bo', 'true')).toBe(0);
    expect(await check('bo', 'false')).toBe(0);
    expect(await check('bo', '1')).toBe(1);
    expect(await check('pa', 'data/file.db')).toBe(0);
    expect(await check('pa', '')).toBe(1);
    const why = await exec(join(ROOT, 'base/.contexture/engine'), ['config', 'setting-check', schema, 'r1', '11', 'package-install'], { cwd: sb });
    expect(why.stderr).toBe("package-install: error: key 'r1': 11 exceeds maximum 10 (ERR_SCHEMA_VIOLATION)\n");
    const cr = await exec(join(ROOT, 'base/.contexture/engine'), ['config', 'setting-check', schema, 'pa', 'a\rb', 'package-install'], { cwd: sb });
    expect([cr.code, cr.stderr]).toEqual([1, "package-install: error: the value of 'pa' holds a carriage return (ERR_INVALID_ARGUMENT)\n"]);
  });
});

describe.concurrent('the configuration owner: schema discovery, driver collisions, and --as aliases', () => {
  it('discovers core search, core storage, installed driver configs, workspace/extension/manifestless modules, and --as aliases while skipping reserved names and shadowing cleanly', async ({ onTestFinished }) => {
    const sb = stage('posix', 'cfg-discover');
    const ctxDir = join(sb, '.contexture');
    put(join(ctxDir, 'extensions/storage/drivers/fixture/config'), 'root: optional path\n  The fixture driver place.\n');
    put(join(ctxDir, 'storage/drivers/posix/config'), 'sync_mode: optional string one-of fast|safe default safe\n  Sync policy.\n');
    put(join(ctxDir, 'modules/lint-hook/config'), 'strict: optional boolean default true\n  Enforce strict checks.\n');
    put(join(ctxDir, 'modules/shadowed/config'), 'ws_only: optional string default yes\n');
    put(join(ctxDir, 'extensions/modules/shadowed/config'), 'ext_only: optional string default no\n');
    put(join(ctxDir, 'modules/search/config'), 'bad: optional string\n');
    put(join(ctxDir, 'modules/Upper/config'), 'bad: optional string\n');
    put(join(ctxDir, 'extensions/modules/store/config'), 'bad: optional string\n');
    put(join(ctxDir, 'extensions/modules/memo2/config'), 'retention: optional integer min 1 default 30\n  Days to retain.\n');
    put(join(ctxDir, 'extensions/.state/pkg-memo.files'), 'package pkg-memo\nmodule memo2 memo\n');

    const r = await run(sb, ['config', 'schema', '--json']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    const schemas = JSON.parse(r.stdout).schemas as { namespace: string; alias_of?: string; package?: string; keys: { full_key: string }[] }[];
    expect(schemas.flatMap((s) => s.keys.map((k) => k.full_key))).toEqual([
      'search.timeout',
      'storage.driver',
      'storage.sync_mode',
      'storage.root',
      'lint-hook.strict',
      'memo2.retention',
      'shadowed.ws_only',
    ]);
    const memo = schemas.find((s) => s.namespace === 'memo2');
    expect([memo?.alias_of, memo?.package]).toEqual(['memo', 'pkg-memo']);

    chmodPlant(join(ctxDir, 'extensions/.state'), 0o000, 0o755, onTestFinished);
    const blind = await run(sb, ['config', 'schema', 'memo2', '--json']);
    expect([blind.code, blind.stderr]).toEqual([0, '']);
    expect(JSON.parse(blind.stdout).schemas[0].alias_of).toBeUndefined();
  });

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
    // the record's package line names the package, its file name only when it has none
    put(join(ctxDir, 'extensions/.state/memo-record.files'), 'package pkg-memo\nmodule memo2 memo\n');
    put(join(ctxDir, 'extensions/modules/notes2/config'), 'keep: optional boolean default true\n');
    put(join(ctxDir, 'extensions/.state/pkg-notes.files'), 'module notes2 notes\n');

    const help = await run(ws, ['config', 'get', 'help.opt']);
    expect([help.code, help.stderr]).toEqual([1, "ctx config: error: unknown configuration namespace 'help' (ERR_ENTITY_NOT_FOUND)\n"]);
    expect((await run(ws, ['config', 'get', 'with.opt'])).stdout).toBe('ok\n');
    const memo = await run(ws, ['config', 'schema', 'memo2']);
    expect(memo.stdout).toBe('memo2 (alias of memo from package pkg-memo):\n  retention: optional integer default 30\n');
    expect((await run(ws, ['config', 'schema', 'notes2'])).stdout).toBe('notes2 (alias of notes from package pkg-notes):\n  keep: optional boolean default true\n');
  });
});

describe.concurrent('the configuration owner: assembly, the owner verb, and the store config hook', () => {
  it('assembles workspace config (load, get, schema), excludes package.*, and warns on undeclared and legacy keys', async () => {
    const sb = stage('posix', 'cfg-assembly');
    const ctxDir = join(sb, '.contexture');
    put(join(ctxDir, 'modules/demo/config'), 'flag: optional boolean default false\n  Demo flag.\nsecret: optional string\n  Optional secret.\n');
    writeFileSync(join(ctxDir, 'config'), ['package.my-pkg: ./plugins/my-pkg --as=x=y', 'search.timeout: 25', 'demo.flag: true', 'session.storage.driver: posix', 'uninstalled.opt: hello', ''].join('\n'));
    writeFileSync(join(ctxDir, 'storage.conf'), 'storage.driver: posix\n');

    const loaded = await run(sb, ['config', 'load']);
    expect([loaded.code, loaded.stdout]).toEqual([0, 'search.timeout: 25\nstorage.driver: posix (default)\ndemo.flag: true\n']);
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
    const pkg = await run(sb, ['config', 'get', 'package.my-pkg']);
    expect([pkg.code, pkg.stderr]).toEqual([1, "ctx config: error: package declarations are managed by 'ctx package list' (ERR_INVALID_ARGUMENT)\n"]);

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

  it('serves the owner verb over any namespace through the private entry: help, set, get, refusals, the required key, and zero drawer-path leaks', async () => {
    const sb = stage('posix', 'cfg-owner-verb');
    const ctxDir = join(sb, '.contexture');
    put(join(ctxDir, 'modules/sample/config'), 'count: optional integer min 1 max 5 default 2\n  Item count.\nreq: required string\n  Required setting.\n');
    const env = { CTX_DIR: ctxDir };
    const own = (...args: string[]) => cfg(sb, 'owner', ['sample', 'ctx sample config', '', ...args], { env });

    for (const args of [[], ['--help'], ['-h'], ['load', '--help'], ['get', '--help'], ['set', '--help'], ['unset', '--help'], ['schema', '--help']]) {
      const h = await own(...args);
      expect([h.code, h.stderr], args.join(' ')).toEqual([0, '']);
      expect(h.stdout.length).toBeGreaterThan(0);
      for (const line of h.stdout.split('\n')) expect(leaks(line)).toBe(false);
    }
    const helpWord = await own('help');
    expect([helpWord.code, helpWord.stdout, helpWord.stderr]).toEqual([1, '', "ctx sample config: error: unknown subcommand 'help' (ERR_INVALID_ARGUMENT)\n"]);
    expect((await own()).stdout).not.toMatch(/^ {2}help /m);

    expect((await own('set', 'count', '4')).code).toBe(0);
    expect((await own('get', 'count')).stdout).toBe('4\n');
    const high = await own('set', 'count', '9');
    expect([high.code, high.stderr]).toEqual([1, "ctx sample config: error: key 'count': 9 exceeds maximum 5 (ERR_SCHEMA_VIOLATION)\n"]);
    const dotted = await own('get', 'sample.count');
    expect([dotted.code, dotted.stderr]).toEqual([1, "ctx sample config: error: use local key name without namespace prefix: 'sample.count' (ERR_INVALID_ARGUMENT)\n"]);

    expect((await own('set', 'req', 'ok')).code).toBe(0);
    const reqUnset = await own('unset', 'req');
    expect([reqUnset.code, reqUnset.stderr]).toEqual([1, "ctx sample config: error: cannot unset required configuration key 'req' (ERR_SCHEMA_VIOLATION)\n"]);

    expect((await own('unset', 'count')).code).toBe(0);
    expect((await own('get', 'count')).stdout).toBe('2\n');
    expect(readFileSync(join(ctxDir, 'config'), 'utf8')).toBe('sample.req: ok\n');
  });

  it('[store-r-0s40c] refuses a hand switch of the driver on set and unset before any write while the installer\'s locked writer writes pass, and lands the unset of a driver that resolves nothing', async () => {
    const sb = stage('posix', 'cfg-storage-driver');
    const ctxDir = join(sb, '.contexture');
    const conf = join(ctxDir, 'config');
    const shape = (r: Run) => [r.code, r.stdout, r.stderr];
    const verb = (...args: string[]) => run(sb, ['store', 'config', ...args]);
    const refusal = 'ctx store config: error: storage.driver belongs to the driver package lifecycle: install a driver package (ctx package install <package>) or uninstall it (ctx package uninstall <package>) to change it (ERR_INVALID_ARGUMENT)\n';
    fakeDriver(sb, 'alt');

    for (const value of ['posix', 'alt', 'nosuch', '-bad']) expect(shape(await verb('set', 'driver', value)), value).toEqual([1, '', refusal]);
    expect(shape(await verb('unset', 'driver'))).toEqual([1, '', refusal]);
    expect(existsSync(conf)).toBe(false);

    expect((await cfg(sb, 'set', ['storage.driver', 'alt', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).toBe('storage.driver: alt\n');
    for (const args of [['set', 'driver', 'posix'], ['unset', 'driver']]) expect(shape(await verb(...args)), args.join(' ')).toEqual([1, '', refusal]);
    expect(readFileSync(conf, 'utf8')).toBe('storage.driver: alt\n');
    expect((await cfg(sb, 'unset', ['storage.driver', ctxDir])).code).toBe(0);
    expect(readFileSync(conf, 'utf8')).not.toContain('storage.driver');

    writeFileSync(join(ctxDir, 'storage.conf'), 'storage.driver: alt\n');
    expect(shape(await verb('set', 'driver', 'posix'))).toEqual([1, '', refusal]);
    rmSync(join(ctxDir, 'storage.conf'));

    for (const gone of ['gone', '../gone']) {
      writeFileSync(conf, `storage.driver: ${gone}\n`);
      expect(shape(await verb('unset', 'driver')), gone).toEqual([0, '', `notice: storage.driver named '${gone}', which resolves nothing, so it is unset and the record reads from posix again\n`]);
      expect(readFileSync(conf, 'utf8')).not.toContain('storage.driver');
    }
  });

  it('rejects empty --module=, avoids dotted-module false warnings, formats text schemas with quoted defaults, and covers the owner load --json, schema, and help', async () => {
    const sb = stage('posix', 'cfg-edge-cases');
    const ctxDir = join(sb, '.contexture');
    put(join(ctxDir, 'modules/foo/config'), 'opt: optional string default "hello # world"\n  Line 1.\n  Line 2.\n');
    put(join(ctxDir, 'modules/foo.bar/config'), 'opt: optional string default yes\n  Dotted module.\n');
    put(join(ctxDir, 'extensions/modules/memo2/config'), 'retention: optional integer min 0 default 7\n  Days.\n');
    put(join(ctxDir, 'extensions/.state/pkg-memo.files'), 'package pkg-memo\nmodule memo2 memo\n');
    writeFileSync(join(ctxDir, 'config'), 'foo.bar.opt: custom\n');

    const emptyMod = await run(sb, ['config', 'load', '--module=']);
    expect([emptyMod.code, emptyMod.stderr]).toEqual([1, 'ctx: config load: --module= names no namespace\n']);

    const dotted = await run(sb, ['config', 'load', '--module=foo']);
    expect([dotted.code, dotted.stdout, dotted.stderr]).toEqual([0, 'foo.opt: hello # world (default)\n', '']);

    const textSchema = await run(sb, ['config', 'schema']);
    expect([textSchema.code, textSchema.stderr]).toEqual([0, '']);
    expect(textSchema.stdout).toContain('  opt: optional string default "hello # world"\n    Line 1.\n    Line 2.\n');
    expect(textSchema.stdout).toContain('memo2 (alias of memo from package pkg-memo):\n');

    const env = { CTX_DIR: ctxDir, CTX_ROOT: sb };
    const own = (...args: string[]) => cfg(sb, 'owner', ['foo', 'ctx foo config', '', ...args], { env });
    const ownLoad = await own('load', '--json');
    expect([ownLoad.code, ownLoad.stderr]).toEqual([0, '']);
    expect(JSON.parse(ownLoad.stdout).entries).toHaveLength(1);
    const ownSchema = await own('schema');
    expect([ownSchema.code, ownSchema.stderr]).toEqual([0, '']);
    expect(ownSchema.stdout).toContain('foo:\n');
    const ownHelp = await own('set', '--help');
    expect([ownHelp.code, ownHelp.stderr]).toEqual([0, '']);
    expect(ownHelp.stdout).toBe('usage: ctx foo config set <key> <value>\nvalidate and write one configuration value for foo to the workspace configuration\n');
  });
});

describe.concurrent('the configuration owner: the human\'s answer', () => {
  const ask = (sb: string, env: Record<string, string> = {}) => cfg(sb, 'answer', ['lbl', 'the subject', 'keep', '--keep-data', 'delete', '--delete-data'], { env });

  it('relays the question with no terminal, never a default', async () => {
    const sb = stage('posix', 'cfg-answer-relay');
    const r = await ask(sb);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "lbl: the subject; this needs the human's answer, keep (--keep-data) or delete (--delete-data): relay the question and run it again with the flag the human chooses (the answer is the human's, never a default)\n"]);
    const v = await cfg(sb, 'answer-value', ['lbl', 'needs x', '--driver-config=x=<value>']);
    expect([v.code, v.stdout, v.stderr]).toEqual([1, '', "lbl: needs x; this needs the human's answer, a value given as --driver-config=x=<value>: relay the question and run it again with the value the human chooses (the answer is the human's, never a default)\n"]);
  });

  it('reads the seam as the terminal: blanks and carriage returns read away, an unknown answer asked again, the end of input refused', async () => {
    const sb = stage('posix', 'cfg-answer-seam');
    const tty = join(sb, '.contexture/tmp/tty');
    writeFileSync(tty, 'bogus\n k e e p \r\n');
    const r = await ask(sb, { CTX_PACKAGE_TTY: tty });
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'keep\n', "lbl: the subject; answer keep or delete: lbl: 'bogus' is no answer; answer keep or delete: "]);
    writeFileSync(tty, 'delete');
    const cut = await ask(sb, { CTX_PACKAGE_TTY: tty });
    expect([cut.code, cut.stdout, cut.stderr]).toEqual([1, '', 'lbl: the subject; answer keep or delete: \nlbl: no answer was read; answer keep or delete, or run it again with --keep-data or --delete-data as the human chooses\n']);
    const none = await ask(sb, { CTX_PACKAGE_TTY: join(sb, 'none') });
    expect([none.code, none.stderr]).toEqual([2, 'lbl: the answer cannot be read: CTX_PACKAGE_TTY names no readable file\n']);
    writeFileSync(tty, '\n\r \t v1 x \r\n');
    const v = await cfg(sb, 'answer-value', ['lbl', 'needs x', '--driver-config=x=<value>'], { env: { CTX_PACKAGE_TTY: tty } });
    expect([v.code, v.stdout, v.stderr]).toEqual([0, 'v1 x\n', 'lbl: needs x; answer a value: lbl: an empty answer is no answer; answer a value: ']);
  });
});

describe.concurrent('the configuration owner: the private engine entry and the reserved names', () => {
  it('an entry that is not executable refuses its one remaining shell caller as a missing one does, while ctx itself answers the configuration in process', async () => {
    const sb = stage('posix', 'cfg-entry-noexec');
    writeFileSync(join(sb, '.contexture/config'), 'search.timeout: 3\n');
    chmodSync(entry(sb), 0o644);
    const store = await run(sb, ['store', 'config', 'get', 'driver']);
    expect([store.code, store.stdout, store.stderr]).toEqual([2, '', 'store config: error: the internal config library is not installed (ERR_DRIVER_NOT_FOUND)\n']);
    const own = await run(sb, ['search', 'config', 'get', 'timeout']);
    expect([own.code, own.stdout, own.stderr]).toEqual([0, '3\n', '']);
    const load = await run(sb, ['config', 'get', 'search.timeout']);
    expect([load.code, load.stdout, load.stderr]).toEqual([0, '3\n', '']);
  });

  it('the entry answers its config piece and forms alone, refusing any other rc 1, and stays out of help', async () => {
    const sb = stage('posix', 'cfg-entry');
    const usage = 'engine: usage: engine <piece> [<argument>...] (the pieces: config)\n';
    const bare = await exec(entry(sb), [], { cwd: sb });
    expect([bare.code, bare.stderr]).toEqual([1, usage]);
    for (const piece of ['nope', 'package', 'run', 'hooks', 'search', 'module', 'reserved', 'builtin', 'help-hook', 'held']) {
      const r = await exec(entry(sb), [piece, 'x'], { cwd: sb });
      expect([r.code, r.stdout, r.stderr], piece).toEqual([1, '', usage]);
    }
    const form = await cfg(sb, 'nope');
    expect([form.code, form.stderr]).toEqual([1, 'engine: config: usage: engine config nope ...\n']);
    const arity = await cfg(sb, 'get-file', ['only-one']);
    expect(arity.code).toBe(1);
    const all = await run(sb, ['help', '--all']);
    expect(all.code).toBe(0);
    expect(all.stdout + all.stderr).not.toMatch(/\.contexture\/engine|engine config/);
  });

  it('a module named storage stays a module the engine lists while its config never becomes a configuration namespace, the storage core owning storage.*', async () => {
    const sb = stage('posix', 'cfg-reserved-storage');
    put(join(sb, '.contexture/modules/storage/module'), '# summary: a module named storage\n');
    put(join(sb, '.contexture/modules/storage/scripts/hi'), '#!/bin/sh\n# summary: say hi\necho hi\n', 0o755);
    put(join(sb, '.contexture/modules/storage/config'), 'mine: optional string default m\n');
    expect((await run(sb, ['storage', 'hi'])).stdout).toBe('hi\n');
    const schema = await run(sb, ['config', 'schema', 'storage']);
    expect(schema.stdout).toBe('storage:\n  driver: optional string default posix\n    Active storage backend driver name.\n');
    const mine = await run(sb, ['config', 'get', 'storage.mine']);
    expect([mine.code, mine.stderr]).toEqual([1, "ctx config: error: unknown configuration key 'storage.mine' (ERR_SCHEMA_VIOLATION)\n"]);
    const all = await run(sb, ['config', 'schema', '--json']);
    expect(JSON.parse(all.stdout).schemas.map((s: { namespace: string; keys: { key: string }[] }) => `${s.namespace}:${s.keys.map((k) => k.key).join(',')}`)).toEqual(['search:timeout', 'storage:driver']);
    expect((await run(sb, ['config', 'load'])).stdout).toBe('search.timeout: 10 (default)\nstorage.driver: posix (default)\n');
  });

  it('derives the reserved set from the binary table, not a planted unit script: a late or blank summary reserves nothing, the table\'s own verb does', async () => {
    const sb = stage('posix', 'cfg-reserved-verbs');
    const scripts = join(sb, '.contexture/modules/unit/scripts');
    put(join(scripts, 'helper'), '#!/bin/sh\necho x\n# summary: late summary\n');
    put(join(scripts, 'blankie'), '#!/bin/sh\n# summary: \n');
    put(join(scripts, 'dot.ted'), '#!/bin/sh\n# summary: a dotted verb\n');
    for (const m of ['helper', 'blankie', 'dot.ted']) put(join(sb, '.contexture/modules', m, 'config'), `opt: optional string default ${m}\n`);
    expect((await run(sb, ['config', 'get', 'helper.opt'])).stdout).toBe('helper\n');
    expect((await run(sb, ['config', 'get', 'blankie.opt'])).stdout).toBe('blankie\n');
    expect((await run(sb, ['config', 'get', 'dot.ted.opt'])).stdout).toBe('dot.ted\n');
    put(join(sb, '.contexture/modules/get/config'), 'opt: optional string default get\n');
    const reserved = await run(sb, ['config', 'get', 'get.opt']);
    expect([reserved.code, reserved.stderr]).toEqual([1, "ctx config: error: unknown configuration namespace 'get' (ERR_ENTITY_NOT_FOUND)\n"]);
    for (const m of ['helper', 'blankie']) put(join(sb, '.contexture/modules', m, 'module'), `# summary: the ${m} module\n`);
    put(join(sb, '.contexture/modules/dot.ted/module'), '# summary: the dotted module\n');
    put(join(sb, '.contexture/modules/get/module'), '# summary: the reserved module\n');
    const help = await run(sb, ['help']);
    expect(help.stdout).toMatch(/^ {2}helper +the helper module$/m);
    expect(help.stdout).toMatch(/^ {2}blankie +the blankie module$/m);
    expect(help.stdout).toMatch(/^ {2}dot\.ted +the dotted module$/m);
    expect(help.stderr).toContain('ctx: reserved name refused (shadow): get\n');
  });

  it('reads an install record alike in LF and CRLF for an aliased module', async () => {
    const sb = stage('posix', 'cfg-alias-crlf');
    put(join(sb, '.contexture/extensions/modules/memo3/config'), 'r: optional integer default 1\n');
    put(join(sb, '.contexture/extensions/.state/pkg-m3.files'), 'package pkg-m3\r\nmodule memo3 memo\r\n');
    const r = await run(sb, ['config', 'schema', 'memo3', '--json']);
    expect(JSON.parse(r.stdout).schemas[0]).toMatchObject({ namespace: 'memo3', alias_of: 'memo', package: 'pkg-m3' });
  });
});
