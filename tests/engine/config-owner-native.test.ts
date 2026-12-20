import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { configLock, leaks, lockPath } from '../support/drawer';
import { fileKey } from '../support/keys';
import { holdLock } from '../support/locks';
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
// A dead holder's lock is broken at once, far inside half the contract's 60 s bound.
const DEAD_TAKEOVER_CEILING_MS = (WAIT_S * 1000) / 2;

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
  it('breaks a dead-pid lock at once and a pidless lock after its grace', async () => {
    const sb = stage('posix', 'cfg-lock-stale');
    writeFileSync(conf(sb), '');
    holdLock(sb, configLock(), 'dead');
    const t0 = performance.now();
    const r1 = await write(sb, 'set');
    expect([r1.code, r1.stderr]).toEqual([0, '']);
    expect(performance.now() - t0).toBeLessThan(DEAD_TAKEOVER_CEILING_MS);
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
