import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { driverPath } from '../support/driver';
import { exec } from '../support/exec';
import { FALLBACK_ROOT, RECORD_ROOT, namespaceLock } from '../support/drawer';
import { holdLock } from '../support/locks';
import { ROOT_USER, chmodPlant, shimPath } from '../support/plants';
import { sandbox } from '../support/sandbox';
import { SEARCH_DATA } from '../support/search-fixture';
import { fresh } from '../support/snapshot';
import { stage } from '../support/stage';
import { DOCS_KEYS, docsStore, listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function plant(sb: string, rel: string, bytes: string | Buffer): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

async function healthOf(sb: string, namespace: string): Promise<{ driver: string; health: string; detail: string; store: string }> {
  const a = answer(await store(sb, 'posix').op('storage.health', [namespace]), 'storage.health');
  expect(a.detail, 'a health detail names no folder').not.toContain('/');
  return a;
}

describe('the posix store on disk', { concurrent: true }, () => {
  let empty: string;
  beforeAll(async () => {
    empty = await docsStore('posix', false);
  });

  it('[modules-r10] admits only the files the docs pattern names: one segment, three segments, a wrong suffix, and a blank are never keys', async () => {
    const sb = fresh(empty);
    for (const [key, value] of DOCS_KEYS) plant(sb, `docs/${key}.md`, value);
    for (const rel of ['docs/top.md', 'docs/workspace/deep/x.md', 'docs/workspace/notes.txt', 'docs/workspace/bad name.md']) plant(sb, rel, 'x\n');
    expect((await store(sb, 'posix').list('docs')).stdout).toBe(listAnswer('docs', DOCS_KEYS.map(([k]) => k)));
  });

  it('[modules-r10] maps a key to <root>/<key><suffix>, a payload with no trailing newline included', async () => {
    const sb = fresh(empty);
    answer(await store(sb, 'posix').put('docs', 'workspace/nonl', 'no trailing newline'), 'store.put');
    expect(readFileSync(join(sb, 'docs/workspace/nonl.md'), 'utf8')).toBe('no trailing newline');
  });

  it('[modules-r10] maps the minimum declaration to <namespace>/<key> with an empty suffix', async () => {
    const sb = fresh(empty);
    dataFile(sb, 'modules', 'minimal', 'key: <a>/<b>\n');
    answer(await store(sb, 'posix').put('minimal', 'a/b', 'x\n'), 'store.put');
    expect(readFileSync(join(sb, 'minimal/a/b'), 'utf8')).toBe('x\n');
  });

  it('[modules-r10] maps the unit keys under the declared record root and never lists a stray file there', async () => {
    const sb = fresh(empty);
    const s = store(sb, 'posix');
    answer(await s.put('unit', 'storage/state', 'x\n'), 'store.put');
    answer(await s.put('unit', 'storage/lanes/foo/report', 'unit-lane\n'), 'store.put');
    expect(existsSync(join(sb, RECORD_ROOT, 'storage/state.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'storage/lanes/foo/report.md'))).toBe(true);
    plant(sb, join(RECORD_ROOT, 'stray.md'), 'stray\n');
    expect((await s.list('unit')).stdout).toBe(listAnswer('unit', ['storage/lanes/foo/report', 'storage/state']));
  });

  it('[the-engine-r8] refuses a ranked mode by its registry, exact alone, even on a namespace declaring a search schema', async () => {
    const sb = fresh(empty);
    dataFile(sb, 'modules', 'searchdoc', SEARCH_DATA.searchdoc);
    const s = store(sb, 'posix');
    refused(await s.search('searchdoc', 'hybrid', '20', 'query=needle\n'), 'store.search', 1, 'ERR_CAPABILITY_UNSUPPORTED', "mode 'hybrid' is not registered; registered modes: exact");
  });

  it('[the-engine-r19, modules-r10] scans planted files bytewise, admitting only the pattern\'s keys, a binary value in base64', async () => {
    const sb = fresh(empty);
    dataFile(sb, 'modules', 'scanprobe', 'root: scan-root\nsuffix: .txt\nkey: <a>/<b>\n');
    const values: [string, Buffer][] = [['x/B', Buffer.from('B\n')], ['x/a', Buffer.from('a\n')], ['x/aa', Buffer.from('aa\n')], ['x/bin', Buffer.from([0x61, 0, 0x62, 0xff])]];
    for (const [key, value] of values) plant(sb, `scan-root/${key}.txt`, value);
    plant(sb, 'scan-root/x/y/z.txt', 'three segments\n');
    plant(sb, 'scan-root/top.txt', 'one segment\n');
    expect((await store(sb, 'posix').scan('scanprobe')).stdout).toBe(
      `${JSON.stringify({ namespace: 'scanprobe', items: values.map(([key, v]) => ({ key, value_b64: v.toString('base64') })) })}\n`);
  });

  it.skipIf(ROOT_USER)('[the-engine-r21] refuses a scan meeting an unreadable file, naming its key, with no partial answer', async ({ onTestFinished }) => {
    const sb = fresh(empty);
    dataFile(sb, 'modules', 'scanprobe', 'root: scan-root\nsuffix: .txt\nkey: <a>/<b>\n');
    plant(sb, 'scan-root/x/a.txt', 'a\n');
    plant(sb, 'scan-root/x/ro.txt', 'unreadable\n');
    chmodPlant(join(sb, 'scan-root/x/ro.txt'), 0o000, 0o600, onTestFinished);
    refused(await store(sb, 'posix').scan('scanprobe'), 'store.scan', 2, 'ERR_STORAGE_READ', "cannot read key 'x/ro' in namespace 'scanprobe'");
  });

  it.skipIf(ROOT_USER)('[the-engine-r21] refuses a get of an unreadable key file with its one refusal line, naming no folder', async ({ onTestFinished }) => {
    const sb = fresh(empty);
    plant(sb, 'docs/workspace/ro.md', 'unreadable\n');
    chmodPlant(join(sb, 'docs/workspace/ro.md'), 0o000, 0o600, onTestFinished);
    const r = await store(sb, 'posix').get('docs', 'workspace/ro');
    expect(r.stderr).not.toContain('docs/workspace');
    refused(r, 'store.get', 2, 'ERR_STORAGE_READ', "cannot read key 'workspace/ro' in namespace 'docs'");
  });

  it('[the-engine-r24] reports its health over the declared root: degraded before it is made, ok and absent while it holds no key or only residue, ok and present once written, locked whatever the presence', async () => {
    const sb = stage('posix');
    const health = () => healthOf(sb, 'unit');
    expect(await health()).toEqual({ driver: 'posix', health: 'degraded', detail: 'the storage layer is not made yet for the namespace (the first write makes it)', store: 'absent' });
    mkdirSync(join(sb, RECORD_ROOT));
    const empty = { driver: 'posix', health: 'ok', detail: 'the storage layer is writable and holds no key of the namespace yet', store: 'absent' };
    expect(await health()).toEqual(empty);
    plant(sb, join(RECORD_ROOT, 'stray.md'), 'one segment, never a key\n');
    plant(sb, join(RECORD_ROOT, 'u/.tmp.plant'), 'a killed writer residue\n');
    expect(await health()).toEqual(empty);
    const release = holdLock(sb, namespaceLock('unit'), 'live');
    expect(await health()).toEqual({ driver: 'posix', health: 'locked', detail: "the storage layer's namespace 'unit' is locked by a writer", store: 'absent' });
    release();
    answer(await store(sb, 'posix').put('unit', 'u/state', 'x\n'), 'store.put');
    expect(await health()).toEqual({ driver: 'posix', health: 'ok', detail: 'the storage layer is writable and unlocked for the namespace', store: 'present' });
    holdLock(sb, namespaceLock('unit'), 'live');
    expect(await health()).toEqual({ driver: 'posix', health: 'locked', detail: "the storage layer's namespace 'unit' is locked by a writer", store: 'present' });
  });

  it.skipIf(ROOT_USER)('[the-engine-r24] reports an unwritable root as error with its true presence, ahead of a held lock', async ({ onTestFinished }) => {
    const sb = stage('posix');
    const root = join(sb, RECORD_ROOT);
    mkdirSync(root);
    chmodPlant(root, 0o555, 0o755, onTestFinished);
    expect(await healthOf(sb, 'unit')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not writable for the namespace', store: 'absent' });
    chmodSync(root, 0o755);
    answer(await store(sb, 'posix').put('unit', 'u/state', 'x\n'), 'store.put');
    chmodSync(root, 0o555);
    holdLock(sb, namespaceLock('unit'), 'live');
    expect(await healthOf(sb, 'unit')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not writable for the namespace', store: 'present' });
  });

  it.skipIf(ROOT_USER)('[the-engine-r24] reports an unreadable root as error with the store absent', async ({ onTestFinished }) => {
    const sb = stage('posix');
    answer(await store(sb, 'posix').put('unit', 'u/state', 'x\n'), 'store.put');
    chmodPlant(join(sb, RECORD_ROOT), 0o311, 0o755, onTestFinished);
    expect(await healthOf(sb, 'unit')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not readable for the namespace', store: 'absent' });
  });

  it('[the-engine-r24] follows a declared root other than the namespace, and reads no other namespace\'s root', async () => {
    const sb = stage('posix');
    dataFile(sb, 'modules', 'deeproot', 'root: nested/deep-root\nsuffix: .txt\nkey: <a>/<b>\n');
    const health = () => healthOf(sb, 'deeproot');
    expect((await health()).health).toBe('degraded');
    mkdirSync(join(sb, 'deeproot'));
    plant(sb, 'deeproot/a/b.txt', 'the default root, never the declared one\n');
    expect((await health()).health).toBe('degraded');
    mkdirSync(join(sb, 'nested/deep-root'), { recursive: true });
    expect(await health()).toMatchObject({ health: 'ok', store: 'absent' });
    answer(await store(sb, 'posix').put('deeproot', 'a/b', 'x\n'), 'store.put');
    expect(existsSync(join(sb, 'nested/deep-root/a/b.txt'))).toBe(true);
    expect(await health()).toMatchObject({ health: 'ok', store: 'present' });
    expect((await healthOf(sb, 'unit')).health).toBe('degraded');
  });

  it.skipIf(ROOT_USER)('a writer with USER unset and the drawer\'s scratch folder unwritable lands its put through the per-user lock folder', async ({ onTestFinished }) => {
    const sb = stage('posix');
    dataFile(sb, 'modules', 'minimal', 'key: <a>/<b>\n');
    const temp = sandbox('no-user-temp');
    chmodPlant(join(sb, '.contexture/tmp'), 0o555, 0o755, onTestFinished);
    const r = await exec('env', ['-u', 'USER', driverPath(sb, 'posix'), 'store.put', 'minimal', 'a/b'], { cwd: sb, input: 'x\n', env: { TMPDIR: temp } });
    expect(r.stderr).toBe('');
    expect(r.stdout).toBe('{"namespace":"minimal","key":"a/b"}\n');
    expect(readFileSync(join(sb, 'minimal/a/b'), 'utf8')).toBe('x\n');
  });
});

describe('the posix scan reads a namespace in one pass', { concurrent: true }, () => {
  const CAP = 16 * 1024 * 1024;
  const scanAnswer = (ns: string, items: readonly (readonly [string, Buffer])[]) =>
    `${JSON.stringify({ namespace: ns, items: [...items].sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, v]) => ({ key, value_b64: v.toString('base64') })) })}\n`;
  const notice = "store.scan: notice: namespace 'unit' was read from its deprecated fallback root\n";
  const pattern = (n: number) => Buffer.from(Array.from({ length: n }, (_, i) => (i * 7919 + (i >> 8)) % 256));
  let empty: string;
  beforeAll(async () => {
    empty = await docsStore('posix', false);
  });

  it('[the-engine-r19, the-engine-r-b3r6t] answers byte for byte what its key by key read answers: every byte value, empty, NUL, invalid UTF-8, a 16 MiB value, the key caps, a deep key, the fallback root\'s shadowing', { timeout: 300_000 }, async () => {
    const sb = fresh(empty);
    const seg200 = `a${'b'.repeat(199)}`;
    const k512 = `u4/${'c'.repeat(200)}/${'d'.repeat(200)}/${'e'.repeat(107)}`;
    const deep = `u5/${Array.from({ length: 100 }, (_, i) => `s${i + 1}`).join('/')}`;
    expect([seg200.length, k512.length]).toEqual([200, 512]);
    const items: [string, Buffer][] = [
      ['u1/state', Buffer.from(Array.from({ length: 256 }, (_, i) => i))],
      ['u1/backlog', Buffer.alloc(0)],
      ['u1/knowledge', Buffer.from([0, 0, 0])],
      ['u1/journal', Buffer.from([0x61, 0, 0x62, 0, 0x0a, 0])],
      ['u1/lanes/l1/report', Buffer.from([0xff, 0xfe, 0xc3, 0x28, 0xa0, 0xa1, 0x20, 0xe2, 0x82, 0x0a])],
      ['u1/lanes/l2/big', pattern(CAP)],
      ...[1, 2, 3, 4, 5, 6, 15, 16, 17, 31, 32, 33, 47, 48, 49, 50].map((n): [string, Buffer] => [`u2/p/n${n}`, pattern(n)]),
      [`u3/${seg200}`, Buffer.from('a segment at the cap\n')],
      [k512, Buffer.from('a key at the cap\n')],
      [deep, Buffer.from('a deep key\n')],
    ];
    for (const [key, v] of items) plant(sb, `${RECORD_ROOT}/${key}.md`, v);
    for (const rel of [`u4/${'c'.repeat(200)}/${'d'.repeat(200)}/${'f'.repeat(108)}`, `u3/${'g'.repeat(201)}`, 'Bad Key/state', 'u6/.hidden']) plant(sb, `${RECORD_ROOT}/${rel}.md`, 'refused\n');
    plant(sb, `${RECORD_ROOT}/u7/state.txt`, 'another suffix\n');
    const fallback: [string, Buffer][] = [['f1/state', Buffer.from('only in the fallback\n')], ['zz/state', Buffer.from('the last key\n')]];
    for (const [key, v] of fallback) plant(sb, `${FALLBACK_ROOT}/${key}.md`, v);
    plant(sb, `${FALLBACK_ROOT}/u1/state.md`, 'shadowed by the root\n');
    plant(sb, `${FALLBACK_ROOT}/f2/state.md`, 'the root holds a folder of this name\n');
    mkdirSync(join(sb, RECORD_ROOT, 'f2/state.md'), { recursive: true });
    plant(sb, `${FALLBACK_ROOT}/f3/state.md`, 'the root holds a link of this name\n');
    plant(sb, 'linked/f3.md', 'the link\'s target\n');
    mkdirSync(join(sb, RECORD_ROOT, 'f3'));
    symlinkSync(join(sb, 'linked/f3.md'), join(sb, RECORD_ROOT, 'f3/state.md'));
    const expected = scanAnswer('unit', [...items, ...fallback, ['f3/state', Buffer.from('the link\'s target\n')]]);
    const one = await store(sb, 'posix').scan('unit');
    expect([one.code, one.stderr]).toEqual([0, notice]);
    expect(one.stdout === expected, 'the scan answers the reference').toBe(true);
  });

  it('[the-engine-r19] the native scan starts no process, over 3 keys, 40, or thousands', { timeout: 180_000 }, async () => {
    const shims = shimPath();
    const keyed = (n: number, wide: number) => {
      const sb = fresh(empty);
      const keys = Array.from({ length: n }, (_, i) => `workspace/k${String(i).padStart(4, '0')}${'x'.repeat(wide)}`);
      for (const k of keys) plant(sb, `docs/${k}.md`, `value of ${k}\n`);
      return { sb, keys };
    };
    const calls = async ({ sb, keys }: { sb: string; keys: string[] }) => {
      const log = join(sb, 'calls.log');
      writeFileSync(log, '');
      const r = await store(sb, 'posix', { PATH: shims, SHIM_LOG: log }).scan('docs');
      expect(answer(r, 'store.scan').items.map((i: { key: string }) => i.key)).toEqual(keys);
      return readFileSync(log, 'utf8').split('\n').filter(Boolean).sort();
    };
    expect(await Promise.all([calls(keyed(3, 60)), calls(keyed(40, 60)), calls(keyed(2000, 60))])).toEqual([[], [], []]);
  });

  it('[the-engine-r19] scans a value of 2 MiB and one byte in time linear in its size, its base64 the core encoder\'s', async () => {
    const sb = fresh(empty);
    const value = pattern(2 * 1024 * 1024 + 1);
    plant(sb, 'docs/workspace/big.md', value);
    const t0 = Date.now();
    const r = await store(sb, 'posix').scan('docs');
    const took = Date.now() - t0;
    expect(r.stdout === scanAnswer('docs', [['workspace/big', value]])).toBe(true);
    expect(took, `the scan took ${took} ms`).toBeLessThan(30_000);
  });

  it('[the-engine-r21] answers every value whole while writes keep replacing the values it reads', { timeout: 120_000 }, async () => {
    const sb = fresh(empty);
    const short = 'short\n';
    const long = 'a much longer value than the other one\n';
    plant(sb, 'docs/workspace/a.md', short);
    plant(sb, 'docs/workspace/b.md', long);
    const dir = join(sb, 'docs/workspace');
    let go = true;
    const swaps = (async () => {
      let n = 0;
      while (go) {
        renameSync(join(dir, 'a.md'), join(dir, 't'));
        renameSync(join(dir, 'b.md'), join(dir, 'a.md'));
        renameSync(join(dir, 't'), join(dir, 'b.md'));
        n++;
        await new Promise((done) => setImmediate(done));
      }
      return n;
    })();
    // a scan answers rc 0 with whole values, or, when a value it listed is gone again at its
    // second reading, refuses rc 2 naming it; never a value cut short or two values mixed
    const seen = new Set<string>();
    let answered = 0;
    for (let i = 0; i < 40; i++) {
      const r = await store(sb, 'posix').scan('docs');
      if (r.code === 2) {
        expect(r.stderr).toMatch(/^store\.scan: error: cannot read key 'workspace\/[ab]' in namespace 'docs' \(ERR_STORAGE_READ\)\n$/);
        expect(r.stdout).toBe('');
        continue;
      }
      answered++;
      for (const it of answer(r, 'store.scan').items as { key: string; value_b64: string }[]) seen.add(Buffer.from(it.value_b64, 'base64').toString());
    }
    go = false;
    expect(await swaps, 'the writes ran while the scans read').toBeGreaterThan(0);
    expect(answered, 'most scans answered').toBeGreaterThan(20);
    for (const v of seen) expect([short, long]).toContain(v);
  });

});
