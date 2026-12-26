import { mkdirSync, readdirSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { FALLBACK_ROOT, RECORD_ROOT, plantLegacyUnitData } from '../support/drawer';
import { driverPath } from '../support/driver';
import { exec, launch } from '../support/exec';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { stage } from '../support/stage';
import { listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes', 'signals');


const KINDS = ['stray_files', 'nonkey_folders', 'empty_folders', 'links', 'special_files', 'unreadable_folders', 'remnants', 'shadowed_keys', 'outside_keys', 'refused_keys', 'newline_names'] as const;
type Kind = (typeof KINDS)[number];
type Root = { state: string; entries?: number; keys?: number; documents?: number; kinds?: Record<Kind, { count: number; bytes: number }> };

function plant(sb: string, rel: string, bytes: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

function kinds(found: Partial<Record<Kind, [number, number]>> = {}): Record<Kind, { count: number; bytes: number }> {
  return Object.fromEntries(KINDS.map((k) => [k, { count: found[k]?.[0] ?? 0, bytes: found[k]?.[1] ?? 0 }])) as Record<Kind, { count: number; bytes: number }>;
}

async function leftovers(sb: string, namespace: string): Promise<{ driver: string; namespace: string; root: Root; fallback: Root }> {
  const r = await store(sb, 'posix').op('storage.leftovers', [namespace]);
  expect(r.stdout, 'the answer names no folder').not.toMatch(/\//);
  return answer(r, 'storage.leftovers');
}

// contract 6: the driver lists raw stored keys, and the resolver front door filters list,
// scan and search through the pure key rule and the module pattern, so a killed put's temp name
// never reaches a caller's listing
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}) =>
  exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });

// three real keys under the record root, written through the store, so the keys are the
// store's own and never counted beyond them
async function keyed(label: string): Promise<string> {
  const sb = stage('posix', label);
  plantLegacyUnitData(sb);
  const s = store(sb, 'posix');
  for (const key of ['u1/state', 'u1/journal', 'u1/lanes/l1/report']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
  return sb;
}

describe('the leftovers probe on posix', { concurrent: true }, () => {

  it('[the-engine-r-lf7vr] names each planted kind with its count and bytes beside the real keys, which are never counted beyond them', async () => {
    const sb = await keyed('leftovers-kinds');
    const r = (rel: string) => join(RECORD_ROOT, rel);
    plant(sb, r('u1/notes.txt'), '12345');
    plant(sb, r('top.md'), 'top\n');
    plant(sb, r('u1/bad name.md'), 'bl');
    plant(sb, r('u1/sand/deep/a.sh'), 'xx');
    plant(sb, r('u1/sand/b.md'), 'a key the pattern admits, so its folder is a key folder');
    mkdirSync(join(sb, r('gone/a/b')), { recursive: true });
    mkdirSync(join(sb, r('u1/empty')));
    symlinkSync('nowhere', join(sb, r('u1/dangling')));
    execFileSync('mkfifo', [join(sb, r('u1/fifo'))]);
    plant(sb, r('u1/.lock/pid'), '123');
    plant(sb, r('u1/journal.md.Ab12Cd'), 'abc');
    const a = await leftovers(sb, 'unit');
    // the unit data key line key: <unit...> admits one-segment keys, so top.md is a key outside
    // the declared documents rather than a stray file; notes.txt stays the one stray file
    expect(a.root).toEqual({
      state: 'walked',
      entries: 22,
      keys: 5,
      documents: 3,
      kinds: kinds({ stray_files: [1, 5], nonkey_folders: [1, 2], empty_folders: [2, 0], links: [1, 0], special_files: [1, 0], remnants: [2, 6], outside_keys: [2, 59], refused_keys: [1, 2] }),
    });
    expect(a.fallback).toEqual({ state: 'absent' });
  });




  it('[the-engine-r-lf7vr] a name holding a newline is never parsed: it counts as its own kind with the bytes at or below it, and a folder named to forge a listing line for a document forges nothing', async () => {
    const sb = await keyed('leftovers-newline');
    plant(sb, join(RECORD_ROOT, 'q\nd\t.', 'u1/state.md'), 'xyz');
    plant(sb, join(RECORD_ROOT, 'u1/a\nb'), 'ab');
    plant(sb, join(RECORD_ROOT, 'u1/notes.txt'), 'stray');
    expect((await leftovers(sb, 'unit')).root).toEqual({ state: 'walked', entries: 9, keys: 3, documents: 3, kinds: kinds({ stray_files: [1, 5], newline_names: [2, 5] }) });
  });

  it.skipIf(ROOT_USER)('[the-engine-r-lf7vr] a folder the walk cannot read counts as unreadable, and a root it cannot read answers unreadable', async ({ onTestFinished }) => {
    const sb = await keyed('leftovers-unreadable');
    plant(sb, join(RECORD_ROOT, 'u1/locked/f.md'), 'hidden key');
    chmodPlant(join(sb, RECORD_ROOT, 'u1/locked'), 0o000, 0o755, onTestFinished);
    expect((await leftovers(sb, 'unit')).root.kinds).toEqual(kinds({ unreadable_folders: [1, 0] }));
    const other = await keyed('leftovers-unreadable-root');
    chmodPlant(join(other, RECORD_ROOT), 0o311, 0o755, onTestFinished);
    expect((await leftovers(other, 'unit')).root).toEqual({ state: 'unreadable' });
  });

  it.skipIf(ROOT_USER)('[the-engine-r-lf7vr] a folder holding an unreadable folder is opened: the unreadable folder counts as itself and each entry beside it apart, never rolled into one folder', async ({ onTestFinished }) => {
    const sb = await keyed('leftovers-unreadable-inside');
    plant(sb, join(RECORD_ROOT, 'u1/holder/inner/g.txt'), 'deep');
    plant(sb, join(RECORD_ROOT, 'u1/holder/x.txt'), 'beside');
    chmodPlant(join(sb, RECORD_ROOT, 'u1/holder/inner'), 0o000, 0o755, onTestFinished);
    expect((await leftovers(sb, 'unit')).root.kinds).toEqual(kinds({ stray_files: [1, 6], unreadable_folders: [1, 0] }));
  });




  it('[the-engine-r-lf7vr, the-engine-r-kvr01] a put killed mid write in an empty suffix namespace leaves a remnant, never a key the store lists', async () => {
    const sb = stage('posix', 'leftovers-killed-put');
    dataFile(sb, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
    answer(await store(sb, 'posix').put('probe', 'c/a', 'one\n'), 'store.put');
    const put = launch(driverPath(sb, 'posix'), ['store.put', 'probe', 'c/b'], { cwd: sb, input: null, group: true });
    put.child.stdin?.write('partial');
    const dir = join(sb, 'probe-root/c');
    const temps = () => readdirSync(dir).filter((n) => n !== 'a');
    for (let i = 0; i < 200 && temps().length === 0; i++) await new Promise((done) => setTimeout(done, 25));
    expect(temps()).toEqual([expect.stringMatching(/^\.b[A-Za-z0-9]{6}$/)]);
    put.signal('SIGKILL');
    await put.result;
    expect(temps().length, 'the killed put left its temp').toBe(1);
    expect((await rsv(sb, ['store.list', 'probe'])).stdout).toBe(listAnswer('probe', ['c/a']));
    const root = (await leftovers(sb, 'probe')).root;
    expect([root.entries, root.keys, root.documents, root.kinds?.remnants.count]).toEqual([3, 1, 1, 1]);
    expect({ ...root.kinds, remnants: kinds().remnants }).toEqual(kinds());
  });

});
