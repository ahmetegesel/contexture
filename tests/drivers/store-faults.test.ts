import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import { beforeAll, expect } from 'vitest';
import { driverPath } from '../support/driver';
import { exec, launch } from '../support/exec';
import { lockPath, namespaceLock, placed } from '../support/drawer';
import { readOnlyLockShim } from '../support/locks';
import { ROOT_USER, chmodPlant, mktempPlant, pathPlant } from '../support/plants';
import { sandbox } from '../support/sandbox';
import { fresh } from '../support/snapshot';
import { DRIVERS, type Driver } from '../support/stage';
import { batchPayload, docsStore, plantScript, store } from '../support/store';
import { answer, refused, refusedLike } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals', 'exits');


function walk(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? [join(dir, e.name), ...walk(join(dir, e.name))] : [join(dir, e.name)]));
}

async function until(check: () => boolean, ms = 60_000): Promise<boolean> {
  for (const t0 = Date.now(); Date.now() - t0 < ms; await wait(20)) if (check()) return true;
  return check();
}

const batchStages = (sb: string) => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('store-batch.'));
const scratch = (sb: string) => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n !== 'locks').sort();

async function seeded(snapshot: string, driver: Driver, keys: Record<string, string>): Promise<string> {
  const sb = fresh(snapshot);
  const s = store(sb, driver);
  for (const [key, value] of Object.entries(keys)) answer(await s.put('docs', key, value), 'store.put');
  return sb;
}

async function bytesOf(sb: string, driver: Driver, keys: string[]): Promise<string[]> {
  return Promise.all(keys.map(async (k) => (await store(sb, driver).get('docs', k)).stdout));
}

const OLD = { 'workspace/x': 'old x\n', 'workspace/y': 'old y\n' };
const NEW = [{ action: 'put', key: 'workspace/x', value: 'new x\n' }, { action: 'put', key: 'workspace/y', value: 'new y\n' }] as const;

// a driver call under umask 0222: every folder the call makes is read only for its owner (the
// native lock folder, so its holder pid cannot be written, and the batch's stage, so a value
// cannot be staged), the way the shell fixture's mkdir and mktemp plants fail those writes
const underUmask = (sb: string, driver: Driver, args: readonly string[], input: string) =>
  exec('/bin/sh', ['-c', 'umask 0222; exec "$0" "$@"', driverPath(sb, driver), ...args], { cwd: sb, input });

const scratchPlant = (entry: string): Record<string, string> =>
  mktempPlant(`case "$p" in\n  */store-batch.*) /bin/mkdir "$p/${entry}" ;;\n  */store-keys.*) chmod 400 "$p" ;;\nesac`);

describe.skipIf(ROOT_USER)('posix write faults', { concurrent: true }, () => {
  let empty: string;
  beforeAll(async () => {
    empty = await docsStore('posix', false);
  });

  it('[the-engine-r18, the-engine-r19] a put that cannot create its temp refuses rc 2 and leaves the old value whole', async ({ onTestFinished }) => {
    const sb = await seeded(empty, 'posix', { 'workspace/atomic': 'atomic-old\n' });
    chmodPlant(join(sb, 'docs/workspace'), 0o500, 0o700, onTestFinished);
    refused(await store(sb, 'posix').put('docs', 'workspace/atomic', 'atomic-new\n'), 'store.put', 2, 'ERR_STORAGE_WRITE', "the storage write of key 'workspace/atomic' failed");
    expect((await store(sb, 'posix').get('docs', 'workspace/atomic')).stdout).toBe('atomic-old\n');
  });

  it('[the-engine-r19] a landed put leaves no temp under the store root', async () => {
    const sb = await seeded(empty, 'posix', { 'workspace/a': 'a\n', 'workspace/b': 'b\n' });
    answer(await store(sb, 'posix').put('docs', 'workspace/a', 'a2\n'), 'store.put');
    expect(walk(join(sb, 'docs')).map((p) => p.slice(sb.length))).toEqual(['/docs/workspace', '/docs/workspace/a.md', '/docs/workspace/b.md']);
  });

  it('[the-engine-r18, the-engine-r19, the-engine-r21] a second action failing its write rolls the first back, names action 2, and removes the folder action 1 made', async ({ onTestFinished }) => {
    const sb = fresh(empty);
    mkdirSync(join(sb, 'docs/ro'), { recursive: true });
    chmodPlant(join(sb, 'docs/ro'), 0o500, 0o700, onTestFinished);
    const s = store(sb, 'posix');
    refused(await s.batch('docs', [{ action: 'put', key: 'a/new', value: 'one\n' }, { action: 'put', key: 'ro/x', value: 'ro\n' }]),
      'store.batch', 2, 'ERR_STORAGE_WRITE', "action 2 (put 'ro/x'): the storage write of key 'ro/x' failed");
    refused(await s.get('docs', 'a/new'), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'a/new' not found in namespace 'docs'");
    expect(existsSync(join(sb, 'docs/a'))).toBe(false);
  });

  it('[the-engine-r18, the-engine-r19] a rename failing between the batch renames rolls the first back and leaves no stage', async () => {
    const sb = await seeded(empty, 'posix', { 'workspace/x': 'old x\n' });
    mkdirSync(join(sb, 'docs/workspace/y.md/held'), { recursive: true });
    const r = await store(sb, 'posix').batch('docs', NEW);
    refused(r, 'store.batch', 2, 'ERR_STORAGE_WRITE', "action 2 (put 'workspace/y'): the storage write of key 'workspace/y' failed");
    expect(await bytesOf(sb, 'posix', ['workspace/x'])).toEqual(['old x\n']);
    expect(batchStages(sb)).toEqual([]);
  });

  it('[the-engine-r18] a TERM at any point of a batch leaves both keys whole, no stage, and the lock released', { timeout: 180_000 }, async () => {
    const sb = await seeded(empty, 'posix', OLD);
    const big = [{ action: 'put', key: 'workspace/x', value: 'x'.repeat(4 << 20) }, { action: 'put', key: 'workspace/y', value: 'y'.repeat(4 << 20) }] as const;
    const input = batchPayload(big);
    const codes: number[] = [];
    for (const delay of [0, 2, 5, 10, 20, 40, 80, 160, 320]) {
      const { result, signal } = launch(driverPath(sb, 'posix'), ['store.batch', 'docs'], { cwd: sb, input, group: true });
      await wait(delay);
      try {
        signal('SIGTERM');
      } catch {
        // the batch already ended: its answer is checked as any other
      }
      const r = await result;
      codes.push(r.code);
      expect([0, 143], `rc ${r.code} [${r.stderr}]`).toContain(r.code);
      const after = await bytesOf(sb, 'posix', Object.keys(OLD));
      expect([Object.values(OLD), big.map((a) => a.value)], `after a TERM ${delay} ms in`).toContainEqual(after);
      expect(batchStages(sb)).toEqual([]);
      expect(existsSync(lockPath(sb, namespaceLock('docs')))).toBe(false);
    }
    expect(codes, 'some TERM landed while the batch ran').toContain(143);
  });

  it('[the-engine-r18] a TERM while a batch stages thousands of values leaves no stage, no lock, and the stored keys whole', { timeout: 180_000 }, async () => {
    const sb = await seeded(empty, 'posix', OLD);
    const many = Array.from({ length: 3000 }, (_, i) => ({ action: 'put' as const, key: `many/k${i}`, value: `v${i}\n` }));
    const input = batchPayload([...NEW, ...many]);
    const codes: number[] = [];
    for (const delay of [5, 10, 20, 30, 40, 60, 80, 120]) {
      const { result, signal } = launch(driverPath(sb, 'posix'), ['store.batch', 'docs'], { cwd: sb, input, group: true });
      await wait(delay);
      try {
        signal('SIGTERM');
      } catch {
        // the batch already ended: its answer is checked as any other
      }
      const r = await result;
      codes.push(r.code);
      expect([0, 143], `rc ${r.code} [${r.stderr}]`).toContain(r.code);
      expect(batchStages(sb), `after a TERM ${delay} ms in`).toEqual([]);
      expect(existsSync(lockPath(sb, namespaceLock('docs'))), `after a TERM ${delay} ms in`).toBe(false);
      if (r.code === 143) expect(await bytesOf(sb, 'posix', Object.keys(OLD))).toEqual(Object.values(OLD));
    }
    expect(codes, 'some TERM landed while the batch ran').toContain(143);
  });
});

for (const driver of DRIVERS) {
  describe.skipIf(ROOT_USER)(`a read-only store on ${driver}`, () => {
    it('[the-engine-r18, the-engine-r21] refuses put, delete, and batch rc 2 with one line each and keeps its bytes; writable again, it serves', async ({ onTestFinished }) => {
      const sb = await seeded(await docsStore(driver, false), driver, OLD);
      const s = store(sb, driver);
      const ro = ['docs/workspace/x.md', 'docs/workspace/y.md', 'docs/workspace'].map((p) => join(sb, placed(driver, p)));
      for (const p of ro) chmodPlant(p, p.endsWith('workspace') ? 0o555 : 0o444, p.endsWith('workspace') ? 0o755 : 0o644, onTestFinished);
      for (const [fn, r] of [
        ['store.put', await s.put('docs', 'workspace/x', 'never lands\n')],
        ['store.delete', await s.del('docs', 'workspace/y')],
        ['store.batch', await s.batch('docs', NEW)],
      ] as const) {
        expect(r.code, `${fn} rc [${r.stderr}]`).toBe(2);
        expect(r.stdout).toBe('');
        expect(r.stderr).toMatch(new RegExp(`^${fn.replace('.', '\\.')}: error: [^\\n]+ \\(ERR_STORAGE_[A-Z]+\\)\\n$`));
      }
      expect(await bytesOf(sb, driver, Object.keys(OLD))).toEqual(Object.values(OLD));
      for (const p of ro) chmodSync(p, p.endsWith('workspace') ? 0o755 : 0o644);
      for (const side of ['-wal', '-shm']) if (existsSync(`${ro[0]}${side}`)) chmodSync(`${ro[0]}${side}`, 0o644);
      answer(await s.put('docs', 'workspace/x', 'lands\n'), 'store.put');
      expect((await s.get('docs', 'workspace/x')).stdout).toBe('lands\n');
    });
  });
}

// the native posix driver reads the declaration in process: no reader process to interrupt and
// no scratch of it, so these cases hold the shell fixture alone
for (const driver of DRIVERS.filter((d) => d === 'fixture')) {
  describe(`an interrupt while the ${driver} driver reads the namespace declaration`, { concurrent: true }, () => {
    let empty: string;
    beforeAll(async () => {
      empty = await docsStore(driver, false);
    });

    it.each([
      ['store.put', 'SIGHUP'],
      ['store.put', 'SIGINT'],
      ['store.put', 'SIGTERM'],
      ['store.get', 'SIGTERM'],
    ] as const)('[the-engine-r28] %s under a group %s leaves no store-data scratch', async (fn, sig) => {
      const sb = fresh(empty);
      const mark = join(sandbox('store-data-mark'), 'mark');
      plantScript(sb, 'store-data', `: > "${mark}"\nexec sleep 30`, driver);
      const before = scratch(sb);
      const { result, signal } = launch(driverPath(sb, driver), [fn, 'docs', 'workspace/x'], { cwd: sb, input: fn === 'store.put' ? 'never lands\n' : '', group: true });
      expect(await until(() => existsSync(mark))).toBe(true);
      expect(scratch(sb).filter((n) => !before.includes(n))).toEqual([expect.stringMatching(/^store-data\./)]);
      signal(sig);
      expect((await result).code).not.toBe(0);
      expect(scratch(sb)).toEqual(before);
    });
  });
}

const realBin = (name: string): string => spawnSync('sh', ['-c', `command -v ${name}`], { encoding: 'utf8' }).stdout.trim();

const readBlock = (cmd: string, temps: readonly string[], mark: string): Record<string, string> =>
  pathPlant(cmd, `for t in ${temps.map((t) => `.contexture/tmp/${t}.*`).join(' ')}; do\n  [ -e "$t" ] && { : > "${mark}"; exec sleep 30; }\ndone\nexec "${realBin(cmd)}" "$@"`);

// the native posix driver's reads make no temp and run no find, so these cases hold the shell
// fixture alone
const READS = [
  ['fixture', 'store.list', 'SIGHUP', [], 'find', ['store-keys']],
  ['fixture', 'store.list', 'SIGINT', [], 'find', ['store-keys']],
  ['fixture', 'store.list', 'SIGTERM', [], 'find', ['store-keys']],
  ['fixture', 'store.scan', 'SIGTERM', [], 'find', ['store-scan', 'store-scan-out']],
  ['fixture', 'store.search', 'SIGTERM', ['exact', '20'], 'find', ['store-search', 'store-search-err']],
] as const;

for (const driver of DRIVERS.filter((d) => d === 'fixture')) {
  describe(`an interrupt while the ${driver} driver reads the store`, { concurrent: true }, () => {
    let keyed: string;
    beforeAll(async () => {
      keyed = await docsStore(driver, true);
    });

    it.each(READS.filter((r) => r[0] === driver).map((r) => r.slice(1) as unknown as [string, NodeJS.Signals, readonly string[], string, readonly string[]]))(
      '[the-engine-r28] %s under a group %s leaves none of its read temps', async (fn, sig, args, cmd, temps) => {
        const sb = fresh(keyed);
        const mark = join(sandbox('read-mark'), 'mark');
        const before = scratch(sb);
        const { result, signal } = launch(driverPath(sb, driver), [fn, 'docs', ...args], { cwd: sb, input: fn === 'store.search' ? 'query=a\n' : '', group: true, env: readBlock(cmd, temps, mark) });
        expect(await until(() => existsSync(mark))).toBe(true);
        expect(scratch(sb).filter((n) => !before.includes(n)).map((n) => n.replace(/\.[^.]+$/, '')).sort()).toEqual([...temps].sort());
        signal(sig);
        expect((await result).code).not.toBe(0);
        expect(scratch(sb)).toEqual(before);
      });
  });
}

for (const driver of DRIVERS) {
  describe.skipIf(ROOT_USER)(`a write into a folder the ${driver} driver just made fails with its one refusal line`, { concurrent: true }, () => {
    let empty: string;
    beforeAll(async () => {
      empty = await docsStore(driver, false);
    });

    it('[the-engine-r18, the-engine-r21] a put whose lock holder pid cannot be written refuses with nothing else on stderr and leaves no lock', async () => {
      const sb = await seeded(empty, driver, OLD);
      const r = driver === 'fixture'
        ? await store(sb, driver, readOnlyLockShim()).put('docs', 'workspace/x', 'never lands\n')
        : await underUmask(sb, driver, ['store.put', 'docs', 'workspace/x'], 'never lands\n');
      refused(r, 'store.put', 2, 'ERR_STORAGE_WRITE', 'cannot write the storage layer\'s lock holder pid');
      expect(existsSync(lockPath(sb, namespaceLock('docs')))).toBe(false);
      expect(await bytesOf(sb, driver, Object.keys(OLD))).toEqual(Object.values(OLD));
    });

    it('[the-engine-r21] a batch whose value cannot be staged refuses rc 2 ERR_STORAGE_WRITE naming its action, with nothing else on stderr', async () => {
      const sb = await seeded(empty, driver, OLD);
      const r = driver === 'fixture' ? await store(sb, driver, scratchPlant('val.1')).batch('docs', NEW) : await underUmask(sb, driver, ['store.batch', 'docs'], batchPayload(NEW));
      refused(r, 'store.batch', 2, 'ERR_STORAGE_WRITE', "action 1 (put 'workspace/x'): cannot stage the value");
      expect(await bytesOf(sb, driver, Object.keys(OLD))).toEqual(Object.values(OLD));
    });

    it('[the-engine-r18, the-engine-r21] a batch value both malformed and unstageable refuses as the input it is, rc 1 ERR_INVALID_ARGUMENT', async () => {
      const sb = await seeded(empty, driver, OLD);
      const bad = 'action=put\nkey=workspace/x\nvalue_b64=***\n';
      const r = driver === 'fixture' ? await store(sb, driver, scratchPlant('val.1')).batch('docs', bad) : await underUmask(sb, driver, ['store.batch', 'docs'], bad);
      refused(r, 'store.batch', 1, 'ERR_INVALID_ARGUMENT', "action 1 (put 'workspace/x'): malformed base64 value");
      expect(await bytesOf(sb, driver, Object.keys(OLD))).toEqual(Object.values(OLD));
    });
  });
}

const BASE64 = ['/usr/bin/base64', '/bin/base64'].find((p) => existsSync(p));

const manifestPlant = (): Record<string, string> => {
  if (!BASE64) throw new Error('no base64 binary for the manifest plant');
  return pathPlant('base64', `for m in .contexture/tmp/store-batch.*/man; do\n  [ -f "$m" ] && [ "$(wc -l < "$m")" -eq 1 ] && chmod 400 "$m"\ndone\nexec "${BASE64}" "$@"`);
};

// the native posix driver keeps its batch manifest in process, so no append can fail there
for (const driver of DRIVERS.filter((d) => d === 'fixture')) {
  describe.skipIf(ROOT_USER)(`a batch on ${driver} whose manifest append fails after its first action`, { concurrent: true }, () => {
    let empty: string;
    beforeAll(async () => {
      empty = await docsStore(driver, false);
    });

    it('[the-engine-r18, the-engine-r21] lands whole or refuses rc 2 with its one line and nothing written', async () => {
      const sb = await seeded(empty, driver, OLD);
      const r = await store(sb, driver, manifestPlant()).batch('docs', NEW);
      const after = await bytesOf(sb, driver, Object.keys(OLD));
      expect([Object.values(OLD), NEW.map((a) => a.value)], `rc ${r.code} [${r.stdout}] [${r.stderr}]`).toContainEqual(after);
      if (r.code === 0) {
        answer(r, 'store.batch');
        expect(after).toEqual(NEW.map((a) => a.value));
      } else {
        refusedLike(r, 'store.batch', 2, 'ERR_STORAGE_WRITE', "action 2 (put 'workspace/y'): ");
        expect(after).toEqual(Object.values(OLD));
      }
    });
  });
}
