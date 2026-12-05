import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { FALLBACK_ROOT, FIXTURE_PLACE, RECORD_ROOT } from '../support/drawer';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import type { Run } from '../support/exec';
import { batchPayload, listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const LEGACY = 'root: new-root\nfallback_root: old-root\nsuffix: .md\nkey: <u>/<path...>\n';
const notice = (fn: string) => `${fn}: notice: namespace 'legacy' was read from its deprecated fallback root\n`;

function plant(sb: string, rel: string, text: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), text);
}

function twoRoots(sb: string): void {
  plant(sb, 'new-root/a/state.md', 'new a\n');
  plant(sb, 'old-root/a/state.md', 'old a\n');
  plant(sb, 'old-root/b/state.md', 'old b\n');
}

describe('the posix fallback root: reads after the root, writes to the root after moving the written folder there, and the promotion', { concurrent: true }, () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      dataFile(sb, 'modules', 'legacy', LEGACY);
    }, 'posix', 'fallback');
  });

  it('[the-engine-r-b3r6t] a get reads the root first, then the fallback, with one notice line only when the fallback served the key', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    const s = store(sb, 'posix');
    expect(await s.get('legacy', 'a/state')).toMatchObject({ code: 0, stdout: 'new a\n', stderr: '' });
    expect(await s.get('legacy', 'b/state')).toMatchObject({ code: 0, stdout: 'old b\n', stderr: notice('store.get') });
  });

  it('[the-engine-r-b3r6t] a list answers the union once per key in bytewise order, the notice only when a key came from the fallback alone', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    const s = store(sb, 'posix');
    expect(await s.list('legacy')).toMatchObject({ code: 0, stdout: listAnswer('legacy', ['a/state', 'b/state']), stderr: notice('store.list') });
    expect(await s.list('legacy', 'a/')).toMatchObject({ code: 0, stdout: listAnswer('legacy', ['a/state']), stderr: '' });
    expect(await s.list('legacy', 'b/')).toMatchObject({ code: 0, stdout: listAnswer('legacy', ['b/state']), stderr: notice('store.list') });
  });

  it('[the-engine-r-b3r6t] a list over a fallback alone, the root not made, still answers its keys', async () => {
    const sb = fresh(snap);
    plant(sb, 'old-root/b/state.md', 'old b\n');
    expect(await store(sb, 'posix').list('legacy')).toMatchObject({ code: 0, stdout: listAnswer('legacy', ['b/state']), stderr: notice('store.list') });
  });

  it('[the-engine-r-b3r6t] a scan and an exact search read each key where a get would, with one notice line', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    const s = store(sb, 'posix');
    const scan = await s.scan('legacy');
    expect([scan.code, scan.stderr]).toEqual([0, notice('store.scan')]);
    const items = JSON.parse(scan.stdout).items.map((i: { key: string; value_b64: string }) => [i.key, Buffer.from(i.value_b64, 'base64').toString()]);
    expect(items).toEqual([['a/state', 'new a\n'], ['b/state', 'old b\n']]);
    const search = await s.search('legacy', 'exact', '0', 'query=old\n');
    expect([search.code, search.stderr]).toEqual([0, notice('store.search')]);
    expect(JSON.parse(search.stdout).results.map((r: { entity_id: string }) => r.entity_id)).toEqual(['b/state']);
  });

  it('[the-engine-r-b3r6t] a refusal on a namespace with a fallback keeps its one line and prints no notice', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    refused(await store(sb, 'posix').get('legacy', 'b/missing'), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'b/missing' not found in namespace 'legacy'");
  });

  it('[the-engine-r-b3r6t] a put to a key whose top folder the fallback alone holds first moves that folder to the root, its other keys and residue with it, then writes the root', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    plant(sb, 'old-root/b/lanes/l/report.md', 'report\n');
    plant(sb, 'old-root/b/.tmp.residue', 'a killed writer residue\n');
    const s = store(sb, 'posix');
    answer(await s.put('legacy', 'b/journal', 'j\n'), 'store.put');
    expect([existsSync(join(sb, 'old-root/b')), existsSync(join(sb, 'old-root/a/state.md'))]).toEqual([false, true]);
    expect(['b/state.md', 'b/lanes/l/report.md', 'b/.tmp.residue', 'b/journal.md'].map((p) => readFileSync(join(sb, 'new-root', p), 'utf8'))).toEqual(['old b\n', 'report\n', 'a killed writer residue\n', 'j\n']);
    expect(await s.get('legacy', 'b/state')).toMatchObject({ code: 0, stdout: 'old b\n', stderr: '' });
  });

  it('[the-engine-r-b3r6t] a delete of a key the fallback alone holds moves its top folder to the root first and removes the key there, so no old value resurfaces', async () => {
    const sb = fresh(snap);
    plant(sb, 'old-root/b/state.md', 'old b\n');
    plant(sb, 'old-root/b/journal.md', 'old j\n');
    const s = store(sb, 'posix');
    answer(await s.del('legacy', 'b/state'), 'store.delete');
    expect([existsSync(join(sb, 'old-root/b')), existsSync(join(sb, 'new-root/b/state.md'))]).toEqual([false, false]);
    expect(readFileSync(join(sb, 'new-root/b/journal.md'), 'utf8')).toBe('old j\n');
    refused(await s.get('legacy', 'b/state'), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'b/state' not found in namespace 'legacy'");
  });

  it('[the-engine-r-b3r6t] a batch moves each written top folder the fallback alone holds to the root before it commits, its puts and deletes then acting on the root', async () => {
    const sb = fresh(snap);
    plant(sb, 'new-root/a/state.md', 'new a\n');
    plant(sb, 'old-root/b/state.md', 'old b\n');
    const s = store(sb, 'posix');
    answer(await s.batch('legacy', batchPayload([{ action: 'delete', key: 'a/state' }, { action: 'put', key: 'b/journal', value: 'j\n' }, { action: 'delete', key: 'b/state' }])), 'store.batch');
    expect(['new-root/a/state.md', 'old-root/b', 'new-root/b/state.md'].map((p) => existsSync(join(sb, p)))).toEqual([false, false, false]);
    expect(readFileSync(join(sb, 'new-root/b/journal.md'), 'utf8')).toBe('j\n');
  });

  it('[the-engine-r-b3r6t, the-engine-r-ov2vq] a put, a delete, or a batch whose move empties the fallback root removes that root, with nothing extra printed, and a delete of the moved folder\'s last key removes that folder too', async () => {
    // the delete removes b/state, the moved folder's one key, so it prunes the folder it emptied
    const writes: [string, (s: ReturnType<typeof store>) => Promise<Run>, boolean][] = [
      ['store.put', (s) => s.put('legacy', 'b/journal', 'j\n'), true],
      ['store.delete', (s) => s.del('legacy', 'b/state'), false],
      ['store.batch', (s) => s.batch('legacy', [{ action: 'put', key: 'b/journal', value: 'j\n' }]), true],
    ];
    for (const [fn, write, kept] of writes) {
      const sb = fresh(snap);
      plant(sb, 'old-root/b/state.md', 'old b\n');
      answer(await write(store(sb, 'posix')), fn);
      expect([existsSync(join(sb, 'old-root')), existsSync(join(sb, 'new-root/b'))], fn).toEqual([false, kept]);
    }
  });

  it('[the-engine-r-b3r6t] a move that leaves a folder or a file in the fallback root keeps that root', async () => {
    const folder = fresh(snap);
    plant(folder, 'old-root/b/state.md', 'old b\n');
    plant(folder, 'old-root/c/state.md', 'old c\n');
    answer(await store(folder, 'posix').put('legacy', 'b/journal', 'j\n'), 'store.put');
    expect(['old-root', 'old-root/b', 'old-root/c/state.md'].map((p) => existsSync(join(folder, p)))).toEqual([true, false, true]);
    const file = fresh(snap);
    plant(file, 'old-root/b/state.md', 'old b\n');
    plant(file, 'old-root/notes.txt', 'not a key\n');
    expect(answer(await store(file, 'posix').op('store.promote', ['legacy', 'b/']), 'store.promote')).toEqual({ namespace: 'legacy', prefix: 'b/', state: 'moved' });
    expect(readFileSync(join(file, 'old-root/notes.txt'), 'utf8')).toBe('not a key\n');
  });

  it('[the-engine-r-b3r6t] a put, a delete, or a batch that moves nothing leaves an empty fallback root in place, each answer clean', async () => {
    const writes: [string, (s: ReturnType<typeof store>) => Promise<Run>][] = [
      ['store.put', (s) => s.put('legacy', 'a/journal', 'j\n')],
      ['store.delete', (s) => s.del('legacy', 'a/state')],
      ['store.batch', (s) => s.batch('legacy', [{ action: 'put', key: 'a/journal', value: 'j\n' }])],
    ];
    for (const [fn, write] of writes) {
      const sb = fresh(snap);
      plant(sb, 'new-root/a/state.md', 'new a\n');
      mkdirSync(join(sb, 'old-root'));
      answer(await write(store(sb, 'posix')), fn);
      expect(existsSync(join(sb, 'old-root')), fn).toBe(true);
    }
  });

  it('[the-engine-r-b3r6t] store.promote removes the fallback root its move empties, and an empty fallback root when it answers none', async () => {
    const moved = fresh(snap);
    plant(moved, 'old-root/b/state.md', 'old b\n');
    expect(answer(await store(moved, 'posix').op('store.promote', ['legacy', 'b/']), 'store.promote')).toEqual({ namespace: 'legacy', prefix: 'b/', state: 'moved' });
    expect(existsSync(join(moved, 'old-root'))).toBe(false);
    const none = fresh(snap);
    plant(none, 'new-root/a/state.md', 'new a\n');
    mkdirSync(join(none, 'old-root'));
    expect(answer(await store(none, 'posix').op('store.promote', ['legacy', 'a/']), 'store.promote')).toEqual({ namespace: 'legacy', prefix: 'a/', state: 'none' });
    expect([existsSync(join(none, 'old-root')), existsSync(join(none, 'new-root/a/state.md'))]).toEqual([false, true]);
  });

  it('[the-engine-r-b3r6t] a put, a delete, or a batch on a key whose top folder both roots hold refuses rc 1 ERR_ENTITY_EXISTS naming the prefix, nothing written or moved', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    const s = store(sb, 'posix');
    const both = "key prefix 'a/' is held in both roots of namespace 'legacy'";
    refused(await s.put('legacy', 'a/journal', 'j\n'), 'store.put', 1, 'ERR_ENTITY_EXISTS', both);
    refused(await s.del('legacy', 'a/state'), 'store.delete', 1, 'ERR_ENTITY_EXISTS', both);
    refused(await s.batch('legacy', batchPayload([{ action: 'put', key: 'a/journal', value: 'j\n' }, { action: 'put', key: 'b/journal', value: 'j\n' }])), 'store.batch', 1, 'ERR_ENTITY_EXISTS', `action 1 (put 'a/journal'): ${both}`);
    expect(['new-root/a/journal.md', 'new-root/b', 'old-root/b/journal.md'].map((p) => existsSync(join(sb, p)))).toEqual([false, false, false]);
    expect(['new-root/a/state.md', 'old-root/a/state.md', 'old-root/b/state.md'].map((p) => readFileSync(join(sb, p), 'utf8'))).toEqual(['new a\n', 'old a\n', 'old b\n']);
  });

  it('[the-engine-r-b3r6t] store.promote moves a whole prefix from the fallback to the root in one rename, its residue with it, making the root', async () => {
    const sb = fresh(snap);
    plant(sb, 'old-root/b/state.md', 'old b\n');
    plant(sb, 'old-root/b/lanes/l/report.md', 'report\n');
    plant(sb, 'old-root/b/.tmp.residue', 'a killed writer residue\n');
    const s = store(sb, 'posix');
    expect(answer(await s.op('store.promote', ['legacy', 'b/']), 'store.promote')).toEqual({ namespace: 'legacy', prefix: 'b/', state: 'moved' });
    expect(['new-root/b/state.md', 'new-root/b/lanes/l/report.md', 'new-root/b/.tmp.residue'].map((p) => existsSync(join(sb, p)))).toEqual([true, true, true]);
    expect(existsSync(join(sb, 'old-root/b'))).toBe(false);
    expect(await s.get('legacy', 'b/state')).toMatchObject({ code: 0, stdout: 'old b\n', stderr: '' });
  });

  it('[the-engine-r-b3r6t] store.promote answers none when the fallback holds nothing for the prefix or the namespace declares no fallback', async () => {
    const sb = fresh(snap);
    plant(sb, 'new-root/a/state.md', 'new a\n');
    dataFile(sb, 'modules', 'plain', 'key: <u>/<path...>\nsuffix: .md\n');
    const s = store(sb, 'posix');
    expect(answer(await s.op('store.promote', ['legacy', 'a/']), 'store.promote')).toEqual({ namespace: 'legacy', prefix: 'a/', state: 'none' });
    expect(answer(await s.op('store.promote', ['plain', 'a/']), 'store.promote')).toEqual({ namespace: 'plain', prefix: 'a/', state: 'none' });
  });

  it('[the-engine-r-b3r6t] store.promote refuses rc 1 ERR_ENTITY_EXISTS when the root already holds the prefix, moving nothing', async () => {
    const sb = fresh(snap);
    twoRoots(sb);
    refused(await store(sb, 'posix').op('store.promote', ['legacy', 'a/']), 'store.promote', 1, 'ERR_ENTITY_EXISTS', "key prefix 'a/' is held in both roots of namespace 'legacy'");
    expect([readFileSync(join(sb, 'new-root/a/state.md'), 'utf8'), readFileSync(join(sb, 'old-root/a/state.md'), 'utf8')]).toEqual(['new a\n', 'old a\n']);
  });

  it.each([
    ['a prefix without its slash', ['legacy', 'b'], "malformed key prefix 'b' (whole key segments ending in a slash)"],
    ['a dot segment', ['legacy', '../b/'], "malformed key prefix '../b/' (whole key segments ending in a slash)"],
    ['a missing prefix', ['legacy'], 'store.promote takes the namespace and a key prefix ending in a slash'],
  ])('[the-engine-r-b3r6t] store.promote refuses %s rc 1', async (_, args, message) => {
    refused(await store(fresh(snap), 'posix').op('store.promote', args), 'store.promote', 1, 'ERR_INVALID_ARGUMENT', message);
  });

  it('[the-engine-r24] the health counts the fallback: a namespace held only in its fallback reads ok and present, neither root made reads degraded', async () => {
    const sb = fresh(snap);
    expect(answer(await store(sb, 'posix').op('storage.health', ['legacy']), 'storage.health')).toMatchObject({ health: 'degraded', store: 'absent' });
    plant(sb, 'old-root/b/state.md', 'old b\n');
    expect(answer(await store(sb, 'posix').op('storage.health', ['legacy']), 'storage.health')).toEqual({ driver: 'posix', health: 'ok', detail: 'the storage layer is writable and unlocked for the namespace', store: 'present' });
  });

  it.skipIf(ROOT_USER)('[the-engine-r24] an unwritable fallback root reads error with its presence, an unreadable one error with the store absent', async ({ onTestFinished }) => {
    const sb = fresh(snap);
    plant(sb, 'new-root/a/state.md', 'new a\n');
    plant(sb, 'old-root/b/state.md', 'old b\n');
    chmodPlant(join(sb, 'old-root'), 0o555, 0o755, onTestFinished);
    expect(answer(await store(sb, 'posix').op('storage.health', ['legacy']), 'storage.health')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not writable for the namespace', store: 'present' });
    chmodPlant(join(sb, 'old-root'), 0o311, 0o755, onTestFinished);
    expect(answer(await store(sb, 'posix').op('storage.health', ['legacy']), 'storage.health')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not readable for the namespace', store: 'absent' });
  });
});

describe('a store driver and the posix roots', () => {
  it('[the-engine-r-b3r6t] files planted under the record\'s root and its fallback root stay invisible to the fixture driver, which writes below its own place', async () => {
    const sb = stage('fixture', 'fallback-fixture');
    for (const root of [RECORD_ROOT, FALLBACK_ROOT]) plant(sb, `${root}/u/state.md`, `planted under ${root}\n`);
    const s = store(sb, 'fixture');
    expect(await s.list('unit')).toMatchObject({ code: 0, stdout: listAnswer('unit', []), stderr: '' });
    refused(await s.get('unit', 'u/state'), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'u/state' not found in namespace 'unit'");
    answer(await s.put('unit', 'v/state', 'stored\n'), 'store.put');
    expect(await s.list('unit')).toMatchObject({ code: 0, stdout: listAnswer('unit', ['v/state']), stderr: '' });
    expect(existsSync(join(sb, FIXTURE_PLACE, RECORD_ROOT, 'v'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'v'))).toBe(false);
  });
});
