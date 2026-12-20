import { mkdirSync, readdirSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { it, describe, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { driverPath } from '../support/driver';
import { exec, launch } from '../support/exec';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { stage } from '../support/stage';
import { listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';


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

// contract 5: argument and declaration validation sit at the resolver front door (Q3), and the
// driver itself lists raw stored keys; the door filters list, scan and search keys through the
// pure key rule and the module pattern
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}) =>
  exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });

// three real keys under the record root, written through the store, so the keys are the
// store's own and never counted beyond them
async function keyed(label: string): Promise<string> {
  const sb = stage('posix', label);
  const s = store(sb, 'posix');
  for (const key of ['u1/state', 'u1/journal', 'u1/lanes/l1/report']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
  return sb;
}

describe('the leftovers probe on posix', { concurrent: true }, () => {
  it('[the-engine-r-lf7vr] a root holding only its keys answers every kind at zero, its keys and entries counted, and a fallback root not made reads absent', async () => {
    const sb = await keyed('leftovers-clean');
    expect(await leftovers(sb, 'unit')).toEqual({
      driver: 'posix',
      namespace: 'unit',
      root: { state: 'walked', entries: 6, keys: 3, documents: 3, kinds: kinds() },
      fallback: { state: 'absent' },
    });
  });


  it('[the-engine-r-lf7vr] splits the keys into documents and keys outside the document rules: the state (an unsearched document) and the lane artifacts are documents, lane scratch and a stray note under a unit folder are keys outside them', async () => {
    const sb = await keyed('leftovers-split');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l1/scratch/notes.md'), 'four');
    plant(sb, join(RECORD_ROOT, 'u1/notes.md'), 'ab');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l1/extra.md'), 'xyz');
    expect((await leftovers(sb, 'unit')).root).toEqual({ state: 'walked', entries: 10, keys: 6, documents: 3, kinds: kinds({ outside_keys: [3, 9] }) });
  });

  it('[the-engine-r-lf7vr] a namespace declaring no document rule and no unsearched line counts every key a document', async () => {
    const sb = stage('posix', 'leftovers-nodocs');
    dataFile(sb, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
    const s = store(sb, 'posix');
    for (const key of ['c/a', 'c/b', 'd/x']) answer(await s.put('probe', key, 'v\n'), 'store.put');
    expect((await leftovers(sb, 'probe')).root).toEqual({ state: 'walked', entries: 5, keys: 3, documents: 3, kinds: kinds() });
  });

  it('[the-engine-r-lf7vr] a folder holding no key counts once with everything below it rolled in, a lock folder as a remnant', async () => {
    const sb = await keyed('leftovers-folders');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l1/scratch/sb/run.log'), 'four');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l1/scratch/sb/deep/x.json'), '{}');
    mkdirSync(join(sb, RECORD_ROOT, 'u1/lanes/l1/scratch/empty'));
    plant(sb, join(RECORD_ROOT, 'u1/old.lock/pid'), '42');
    const a = await leftovers(sb, 'unit');
    expect(a.root.kinds).toEqual(kinds({ nonkey_folders: [1, 6], remnants: [1, 2] }));
    expect(a.root.keys).toBe(3);
  });




  it('[the-engine-r-lf7vr] walks the fallback root apart: its leftovers, and a key the root shadows counted as shadowed, never as a key', async () => {
    const sb = await keyed('leftovers-fallback');
    plant(sb, join(FALLBACK_ROOT, 'u1/state.md'), 'shadow\n');
    plant(sb, join(FALLBACK_ROOT, 'u2/state.md'), 'moved yet\n');
    plant(sb, join(FALLBACK_ROOT, 'old/x/y.txt'), 'old\n');
    mkdirSync(join(sb, FALLBACK_ROOT, '.lock'));
    const a = await leftovers(sb, 'unit');
    expect(a.root.kinds).toEqual(kinds());
    expect(a.fallback).toEqual({ state: 'walked', entries: 8, keys: 1, documents: 1, kinds: kinds({ nonkey_folders: [1, 4], remnants: [1, 0], shadowed_keys: [1, 7] }) });
  });

  it('[the-engine-r-lf7vr] a namespace with no fallback reads none, a root not made reads absent, a linked root reads link, and the store namespace takes its own pattern', async () => {
    const sb = stage('posix', 'leftovers-store');
    dataFile(sb, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
    expect(await leftovers(sb, 'probe')).toEqual({ driver: 'posix', namespace: 'probe', root: { state: 'absent' }, fallback: { state: 'none' } });
    answer(await store(sb, 'posix').put('probe', 'c/a', 'one\n'), 'store.put');
    mkdirSync(join(sb, 'probe-root/dropped'));
    plant(sb, 'probe-root/c/x/deep', 'three segments');
    plant(sb, 'probe-root/top', 'one');
    expect((await leftovers(sb, 'probe')).root).toEqual({ state: 'walked', entries: 6, keys: 1, documents: 1, kinds: kinds({ stray_files: [1, 3], nonkey_folders: [1, 14], empty_folders: [1, 0] }) });
    const linked = stage('posix', 'leftovers-link');
    dataFile(linked, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
    mkdirSync(join(linked, 'elsewhere'));
    symlinkSync('elsewhere', join(linked, 'probe-root'));
    expect((await leftovers(linked, 'probe')).root).toEqual({ state: 'link' });
  });

  it('[the-engine-r-lf7vr, the-engine-r-kvr01] a refused key counts apart, also in a folder holding no key; a dot name stays a stray; the put temp (a dot, the key file name, the mktemp tail) and the older <key file>.XXXXXX temp are remnants', async () => {
    const sb = await keyed('leftovers-refused');
    const r = (rel: string) => join(RECORD_ROOT, rel);
    plant(sb, r('u1/.journal.mdAb12Cd'), 'abc');
    plant(sb, r('u1/journal.md.Xy34Zw'), 'ab');
    plant(sb, r('u1/Bad+Name.md'), 'bad');
    plant(sb, r('_old/state.md'), 'old!');
    plant(sb, r('_old/lanes/l1/report.md'), 'gone!');
    plant(sb, r('u1/.hidden.md'), 'h');
    plant(sb, r('.cache/x.md'), 'c');
    const a = await leftovers(sb, 'unit');
    expect(a.root.kinds).toEqual(kinds({ stray_files: [1, 1], nonkey_folders: [1, 1], remnants: [2, 5], refused_keys: [3, 12] }));
    expect([a.root.keys, a.root.documents]).toEqual([3, 3]);
    expect((await rsv(sb, ['store.list', 'unit'])).stdout).toBe(listAnswer('unit', ['u1/journal', 'u1/lanes/l1/report', 'u1/state']));
  });


  it('[the-engine-r-lf7vr] refuses a missing, extra, or undeclared namespace with its one line, and writes nothing', async () => {
    const sb = stage('posix', 'leftovers-refusals');
    refused(await rsv(sb, ['storage.leftovers']), 'storage.leftovers', 1, 'ERR_INVALID_ARGUMENT', 'storage.leftovers takes the namespace');
    refused(await rsv(sb, ['storage.leftovers', 'unit', 'x']), 'storage.leftovers', 1, 'ERR_INVALID_ARGUMENT', "unexpected argument 'x'");
    refused(await rsv(sb, ['storage.leftovers', 'nope']), 'storage.leftovers', 1, 'ERR_ENTITY_NOT_FOUND', "namespace 'nope' is declared by no module data file");
  });
});
