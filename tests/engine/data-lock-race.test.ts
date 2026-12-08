import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { configLock, lockPath, namespaceLock } from '../support/drawer';
import { exec, launch } from '../support/exec';
import { exitedPid, holdLock } from '../support/locks';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';
import { CTX } from '../support/ctx';

// The two locks the doorway's conditional writes build on, at the counts the record measured the
// window with: the configuration writer, the read-modify-write the shell writer lost 47 of 1000
// keys to, and the storage namespace lock every posix write takes. Each round starts under a
// dead holder's lock, so every waiter reads the same dead pid at once, the alignment the window
// needs, and every writer of a round writes its own key: a takeover that removed a lock another
// writer just took loses a key, and a clean run keeps every one.

const WORKERS = 40;
const ROUNDS = 25;
const COUNT = WORKERS * ROUNDS;

// cfg: a module declaring its own schema, so every worker writes a distinct configuration key
// through the public owner verb, each write a whole file rewrite under the configuration lock
function cfg(sb: string): string[] {
  const dir = join(sb, '.contexture/modules/cfg');
  put(join(dir, 'module'), '# summary: a module with settings of its own\n# config: owner\n');
  const keys = Array.from({ length: WORKERS }, (_, i) => `k${String(i).padStart(2, '0')}`);
  put(join(dir, 'config'), `${keys.map((k) => `${k}: optional string`).join('\n')}\n`);
  return keys;
}

// write: one distinct key per worker, the round number in the value, so a lost update shows as a
// missing or stale line
const write = (sb: string, key: string, value: string) => exec(CTX, ['cfg', 'config', 'set', key, value], { cwd: sb, timeout: 300_000 });

function values(sb: string): Map<string, string> {
  const text = readFileSync(join(sb, '.contexture/config'), 'utf8');
  const seen = new Map<string, string>();
  for (const line of text.split('\n')) {
    const m = /^cfg\.(k\d\d): (\S+)$/.exec(line);
    if (m) seen.set(m[1], m[2]);
  }
  return seen;
}

describe('the configuration lock: no writer loses another writer\'s update', () => {
  it(`keeps every one of ${COUNT} racing writes over ${ROUNDS} rounds that each start under a dead holder's lock`, async () => {
    const sb = stage('posix', 'data-config-race');
    const keys = cfg(sb);
    for (let round = 0; round < ROUNDS; round++) {
      const stale = holdLock(sb, configLock(), 'dead');
      const runs = await Promise.all(keys.map((k) => write(sb, k, `v${round}`)));
      stale();
      for (const [i, r] of runs.entries()) expect([keys[i], r.code, r.stderr], keys[i]).toEqual([keys[i], 0, '']);
      const seen = values(sb);
      for (const k of keys) expect([k, seen.get(k)], `round ${round}`).toEqual([k, `v${round}`]);
    }
    expect(values(sb).size).toBe(WORKERS);
  }, 600_000);
});

describe('the storage namespace lock: no posix write loses its key', () => {
  it(`keeps every one of ${COUNT} racing puts over ${ROUNDS} rounds that each start under a dead holder's lock`, async () => {
    const sb = stage('posix', 'data-store-race');
    put(join(sb, '.contexture/modules/docs/module'), '# summary: a module with a drawer\n# data-format: 1\n');
    put(join(sb, '.contexture/modules/docs/data'), 'root: .contexture/docs\nsuffix: .md\nkey: <repo>/<slug>\n');
    const ids = Array.from({ length: WORKERS }, (_, i) => `r${String(i).padStart(2, '0')}`);
    const walls: number[] = [];
    for (let round = 0; round < ROUNDS; round++) {
      const planted = exitedPid();
      const stale = holdLock(sb, namespaceLock('docs'), 'dead', planted);
      const started = Date.now();
      const kids = ids.map((id) => launch('./.contexture/storage/scripts/driver-resolver', ['store.put', 'docs', `workspace/${id}`], { cwd: sb, input: `r${round} ${id}\n`, env: { CTX_ROOT: sb }, timeout: 300_000 }));
      const pids = kids.map((k) => k.child.pid);
      const runs = await Promise.all(kids.map((k) => k.result));
      const wall = Date.now() - started;
      const lockPid = existsSync(join(lockPath(sb, namespaceLock('docs')), 'pid')) ? readFileSync(join(lockPath(sb, namespaceLock('docs')), 'pid'), 'utf8').trim() : '';
      const alias = pids.includes(planted);
      const failed = runs.map((r, i) => [ids[i], r] as const).filter(([, r]) => r.code !== 0);
      if (alias || failed.length > 0) {
        console.error(`data-lock-race round ${round}: wall ${wall} ms, planted ${planted}, alias ${alias}, lock pid ${lockPid || 'none'}, pids ${pids.join(',')}, failed ${failed.map(([id, r]) => `${id}: rc ${r.code} ${JSON.stringify(r.stderr.trim())}`).join('; ') || 'none'}`);
      }
      walls.push(wall);
      stale();
      for (const [i, r] of runs.entries()) expect([ids[i], r.code, r.stderr], `${ids[i]} round ${round} wall ${wall} planted ${planted} alias ${alias} lock ${lockPid || 'none'}`).toEqual([ids[i], 0, '']);
      const listed = await exec('./.contexture/storage/scripts/driver-resolver', ['store.list', 'docs'], {
        cwd: sb,
        env: { CTX_ROOT: sb },
        timeout: 300_000,
      });
      expect(JSON.parse(listed.stdout).keys).toEqual(ids.map((id) => `workspace/${id}`));
    }
    console.log(`data-lock-race round walls: ${walls.join(', ')}`);
    expect((await run(sb, ['store', 'check', '--leftovers'])).code).toBe(0);
  }, 600_000);
});
