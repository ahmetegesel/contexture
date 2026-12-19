import { chmodSync, closeSync, constants, existsSync, linkSync, openSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { expect } from 'vitest';
import { CTX } from '../support/ctx';
import { configLock, lockPath } from '../support/drawer';
import { launch } from '../support/exec';
import { holdLock, holdMove } from '../support/locks';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes', 'signals', 'exits');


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
describe.concurrent('the configuration owner: the lock, its waits, and its signals', () => {
  it.for([
    ['SIGINT', 130],
    ['SIGTERM', 143],
    ['SIGHUP', 129],
  ] as const)('a %s while the writer holds the lock and stages removes the lock and the stage, exit %d, the configuration untouched', async ([sig, code]) => {
    const sb = stage('posix', `cfg-sig-${sig}`);
    writeFileSync(conf(sb), 'storage.driver: posix\n');
    const release = holdLock(sb, configLock(), 'live');
    const w = launch(ctxBin(sb), ['search', 'config', 'set', 'timeout', '25'], { cwd: sb });
    // the stage is the writer's config.tmp.<pid>; a FIFO there blocks its open once it holds the lock
    const stageFile = join(sb, '.contexture', `config.tmp.${w.child.pid}`);
    expect(spawnSync('mkfifo', [stageFile]).status).toBe(0);
    release();
    await until(() => existsSync(join(lockPath(sb, configLock()), 'pid')) && readFileSync(join(lockPath(sb, configLock()), 'pid'), 'utf8') === `${w.child.pid}\n`);
    await new Promise((r) => setTimeout(r, 100));
    w.signal(sig);
    const r = await w.result;
    expect([r.code, r.stdout, r.stderr]).toEqual([code, '', '']);
    expect(existsSync(lockPath(sb, configLock()))).toBe(false);
    expect(readdirSync(join(sb, '.contexture')).filter((n) => n.startsWith('config.tmp.'))).toEqual([]);
    expect(readFileSync(conf(sb), 'utf8')).toBe('storage.driver: posix\n');
  });
  it('a signal whose cleanup removed the stage before the writer opened it leaves no stage, the writer never making it again', async () => {
    const sb = stage('posix', 'cfg-sig-stage-race');
    writeFileSync(conf(sb), 'storage.driver: posix\n');
    const release = holdLock(sb, configLock(), 'live');
    const w = launch(ctxBin(sb), ['search', 'config', 'set', 'timeout', '25'], { cwd: sb });
    // a FIFO at the stage blocks the writer's open while it holds the lock; a hard link to it
    // outside the drawer opens its read end once the cleanup has removed the stage's name
    const stageFile = join(sb, '.contexture', `config.tmp.${w.child.pid}`);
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
    expect(readdirSync(join(sb, '.contexture')).filter((n) => n.startsWith('config.tmp.'))).toEqual([]);
    expect(existsSync(lock)).toBe(false);
    expect(readFileSync(conf(sb), 'utf8')).toBe('storage.driver: posix\n');
  });
  it('a waiter stopped while a live holder holds the lock removes nothing, the holder keeping its lock', async () => {
    const sb = stage('posix', 'cfg-sig-waiter');
    writeFileSync(conf(sb), '');
    const release = holdLock(sb, configLock(), 'live');
    const w = launch(ctxBin(sb), ['search', 'config', 'set', 'timeout', '25'], { cwd: sb });
    await new Promise((r) => setTimeout(r, 400));
    w.signal('SIGTERM');
    const r = await w.result;
    expect([r.code, r.stderr]).toEqual([143, '']);
    expect(readFileSync(join(lockPath(sb, configLock()), 'pid'), 'utf8')).toBe(`${process.pid}\n`);
    expect(existsSync(conf(sb))).toBe(true);
    release();
  });
  it.skipIf(ROOT_USER)('does not spin when a stale lock cannot be removed, refusing rc 2 ERR_STORAGE_LOCKED after the wait', LOCK_TIMEOUT, async ({ onTestFinished }) => {
    const sb = stage('posix', 'cfg-lock-rm-fail');
    holdLock(sb, configLock(), 'dead');
    chmodPlant(dirname(lockPath(sb, configLock())), 0o555, 0o755, onTestFinished);
    const t0 = performance.now();
    const r = await write(sb, 'set', 'timeout', '25', LOCK_TIMEOUT.timeout);
    expect(performance.now() - t0).toBeGreaterThanOrEqual(WAIT_S * 1000 * 0.95);
    expect([r.code, r.stderr]).toEqual([2, `config.lock: error: the configuration lock is held (${WAIT_S} s timeout) (ERR_STORAGE_LOCKED)\n`]);
  });
});
