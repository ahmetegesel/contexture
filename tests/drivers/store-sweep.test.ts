import { execFileSync } from 'node:child_process';
import { chmodSync, existsSync, linkSync, lstatSync, mkdirSync, readFileSync, readdirSync, readlinkSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { driverPath } from '../support/driver';
import { FALLBACK_ROOT, RECORD_ROOT, namespaceLock, plantLegacyUnitData } from '../support/drawer';
import { launch } from '../support/exec';
import { holdLock, takeLock } from '../support/locks';
import { ROOT_USER } from '../support/plants';
import { stage } from '../support/stage';
import { store } from '../support/store';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const KINDS = ['stray_files', 'nonkey_folders', 'empty_folders', 'links', 'special_files', 'unreadable_folders', 'remnants', 'shadowed_keys', 'outside_keys', 'refused_keys', 'newline_names'] as const;
type Kind = (typeof KINDS)[number];
type Swept = { state: string; kinds?: Record<Kind, { count: number; bytes: number }>; emptied?: number; left?: number };
type Answer = { driver: string; namespace: string; mode: string; dry_run: boolean; stamp: string | null; root: Swept; fallback: Swept };

const BACKUPS = '.contexture/backups';
const DOCUMENTS = ['u1/state.md', 'u1/journal.md', 'u1/lanes/l1/report.md'];

function plant(sb: string, rel: string, bytes: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

function kinds(found: Partial<Record<Kind, [number, number]>> = {}): Record<Kind, { count: number; bytes: number }> {
  return Object.fromEntries(KINDS.map((k) => [k, { count: found[k]?.[0] ?? 0, bytes: found[k]?.[1] ?? 0 }])) as Record<Kind, { count: number; bytes: number }>;
}

// every entry under a folder, its type and its content: a file's bytes, a link's target, a
// folder, a fifo; the form two trees compare by
function tree(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { recursive: true })
    .map(String)
    .sort()
    .map((p) => {
      const full = join(dir, p);
      const st = lstatSync(full);
      if (st.isSymbolicLink()) return `${p} -> ${readlinkSync(full)}`;
      if (st.isDirectory()) return `${p}/`;
      if (st.isFIFO()) return `${p} (fifo)`;
      return `${p}=${readFileSync(full, 'utf8')}`;
    });
}

async function sweep(sb: string, namespace: string, ...flags: string[]): Promise<Answer> {
  const r = await store(sb, 'posix').op('storage.sweep', [namespace, ...flags]);
  expect(r.stdout, 'the answer names no folder').not.toMatch(/\//);
  return answer(r, 'storage.sweep');
}

const counts = (a: Answer) => ({ root: a.root, fallback: a.fallback });

// a nonkey folder holding n stray files below a scratch folder of its own: one sweep item whose
// walk entries (n + 2) put it past half a batch's 4000, so two such folders never share a batch
function heavyFolder(sb: string, rel: string, n = 2001): void {
  const dir = join(sb, rel, 'scratch');
  mkdirSync(dir, { recursive: true });
  for (let i = 0; i < n; i++) writeFileSync(join(dir, `f${i}.txt`), 'x');
}

async function until(what: string, cond: () => boolean, ms = 60_000): Promise<void> {
  const end = Date.now() + ms;
  while (!cond()) {
    if (Date.now() > end) throw new Error(`timed out waiting: ${what}`);
    await new Promise((r) => setTimeout(r, 20));
  }
}

// three documents written through the store, every leftover kind planted beside them, keys
// outside the document rules among them, and a fallback root holding a shadowed key and its
// own leftovers
async function planted(label: string): Promise<string> {
  const sb = stage('posix', label);
  plantLegacyUnitData(sb);
  const s = store(sb, 'posix');
  for (const key of ['u1/state', 'u1/journal', 'u1/lanes/l1/report']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
  const r = (rel: string) => join(RECORD_ROOT, rel);
  plant(sb, r('u1/notes.txt'), '12345');
  plant(sb, r('top.md'), 'top\n');
  plant(sb, r('u1/bad name.md'), 'bl');
  plant(sb, r('u1/sand/b.md'), 'outside\n');
  plant(sb, r('u1/sand/deep/a.sh'), 'xx');
  plant(sb, r('u1/lanes/l1/scratch/run.log'), 'four');
  plant(sb, r('u2/only.md'), 'only\n');
  mkdirSync(join(sb, r('gone/a/b')), { recursive: true });
  mkdirSync(join(sb, r('u1/empty')));
  symlinkSync('nowhere', join(sb, r('u1/dangling')));
  execFileSync('mkfifo', [join(sb, r('u1/fifo'))]);
  plant(sb, r('u1/.lock/pid'), '123');
  plant(sb, r('u1/journal.md.Ab12Cd'), 'abc');
  plant(sb, join(FALLBACK_ROOT, 'u1/state.md'), 'shadow\n');
  plant(sb, join(FALLBACK_ROOT, 'fb-old/x/y.txt'), 'old\n');
  mkdirSync(join(sb, FALLBACK_ROOT, '.lock'));
  return sb;
}

const ROOT_KINDS = kinds({ stray_files: [2, 9], nonkey_folders: [2, 6], empty_folders: [2, 0], links: [1, 0], special_files: [1, 0], remnants: [2, 6], outside_keys: [2, 13], refused_keys: [1, 2] });
const FALLBACK_KINDS = kinds({ nonkey_folders: [1, 4], remnants: [1, 0], shadowed_keys: [1, 7] });
const MOVED_ROOT = [
  'gone/', 'gone/a/', 'gone/a/b/', 'top.md=top\n', 'u1/', 'u1/.lock/', 'u1/.lock/pid=123', 'u1/bad name.md=bl', 'u1/dangling -> nowhere', 'u1/empty/', 'u1/fifo (fifo)',
  'u1/journal.md.Ab12Cd=abc', 'u1/lanes/', 'u1/lanes/l1/', 'u1/lanes/l1/scratch/', 'u1/lanes/l1/scratch/run.log=four', 'u1/notes.txt=12345', 'u1/sand/', 'u1/sand/b.md=outside\n',
  'u1/sand/deep/', 'u1/sand/deep/a.sh=xx', 'u2/', 'u2/only.md=only\n',
];
const MOVED_FALLBACK = ['.lock/', 'fb-old/', 'fb-old/x/', 'fb-old/x/y.txt=old\n', 'u1/', 'u1/state.md=shadow\n'];
const LEFT_ROOT = ['u1/', 'u1/journal.md=u1/journal\n', 'u1/lanes/', 'u1/lanes/l1/', 'u1/lanes/l1/report.md=u1/lanes/l1/report\n', 'u1/state.md=u1/state\n'];

describe('the sweep on posix', { concurrent: true }, () => {


  it('[the-engine-r-swp01] --prefix sweeps one key folder in both roots and nothing beside it, the prefix folder going too once it holds no document', async () => {
    const sb = await planted('sweep-prefix');
    const run = await sweep(sb, 'unit', '--prefix=u2/');
    expect(counts(run)).toEqual({ root: { state: 'walked', kinds: kinds({ outside_keys: [1, 5] }), emptied: 1, left: 0 }, fallback: { state: 'walked', kinds: kinds(), emptied: 0, left: 0 } });
    expect(existsSync(join(sb, RECORD_ROOT, 'u2'))).toBe(false);
    const u1 = await sweep(sb, 'unit', '--prefix=u1/');
    expect(u1.root.kinds).toEqual(kinds({ stray_files: [1, 5], nonkey_folders: [2, 6], empty_folders: [1, 0], links: [1, 0], special_files: [1, 0], remnants: [2, 6], outside_keys: [1, 8], refused_keys: [1, 2] }));
    expect(u1.fallback).toEqual({ state: 'walked', kinds: kinds({ shadowed_keys: [1, 7] }), emptied: 1, left: 0 });
    expect(tree(join(sb, RECORD_ROOT))).toEqual(['gone/', 'gone/a/', 'gone/a/b/', 'top.md=top\n', ...LEFT_ROOT]);
    expect(tree(join(sb, FALLBACK_ROOT))).toEqual(['.lock/', 'fb-old/', 'fb-old/x/', 'fb-old/x/y.txt=old\n']);
  });





  it.skipIf(ROOT_USER)('[the-engine-r-swp01] a folder the walk cannot read or enter is never moved or removed, in either form, nor any folder above it: the sweep leaves it, counts it as left, grants itself no rights, sweeps what lies beside it, and every document behind it survives', async ({ onTestFinished }) => {
    const back = (p: string) => onTestFinished(() => { if (existsSync(p)) chmodSync(p, 0o755); });
    for (const mode of ['move', 'delete']) {
      const sb = stage('posix', `sweep-unreadable-${mode}`);
      const s = store(sb, 'posix');
      for (const key of ['u1/state', 'u1/lanes/l1/report', 'u2/state']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
      plant(sb, join(RECORD_ROOT, 'u1/holder/inner/g.txt'), 'deep');
      plant(sb, join(RECORD_ROOT, 'u1/holder/x.txt'), 'beside');
      const shut = [join(sb, RECORD_ROOT, 'u2'), join(sb, RECORD_ROOT, 'u1/lanes/l1'), join(sb, RECORD_ROOT, 'u1/holder/inner')];
      for (const p of shut) { chmodSync(p, 0o000); back(p); }
      const flags = mode === 'delete' ? ['--delete'] : [];
      const dry = await sweep(sb, 'unit', '--dry-run', ...flags);
      const run = await sweep(sb, 'unit', ...flags);
      expect(counts(run), mode).toEqual(counts(dry));
      expect(run.root, mode).toEqual({ state: 'walked', kinds: kinds({ stray_files: [1, 6] }), emptied: 0, left: 3 });
      expect(shut.map((p) => statSync(p).mode & 0o777), `${mode}: no rights granted`).toEqual([0, 0, 0]);
      for (const p of shut) chmodSync(p, 0o755);
      expect(tree(join(sb, RECORD_ROOT)), mode).toEqual([
        'u1/', 'u1/holder/', 'u1/holder/inner/', 'u1/holder/inner/g.txt=deep', 'u1/lanes/', 'u1/lanes/l1/', 'u1/lanes/l1/report.md=u1/lanes/l1/report\n', 'u1/state.md=u1/state\n',
        'u2/', 'u2/state.md=u2/state\n',
      ]);
    }
  });

  it.skipIf(ROOT_USER)('[the-engine-r-swp01] a delete never changes the rights of what it leaves: a document hard linked inside an unreadable folder keeps its mode', async ({ onTestFinished }) => {
    const sb = stage('posix', 'sweep-hardlink');
    answer(await store(sb, 'posix').put('unit', 'u1/state', 's\n'), 'store.put');
    const doc = join(sb, RECORD_ROOT, 'u1/state.md');
    const locked = join(sb, RECORD_ROOT, 'u1/junk/locked');
    mkdirSync(locked, { recursive: true });
    linkSync(doc, join(locked, 'twin.md'));
    chmodSync(doc, 0o444);
    chmodSync(locked, 0o000);
    onTestFinished(() => { chmodSync(locked, 0o755); chmodSync(doc, 0o644); });
    const run = await sweep(sb, 'unit', '--delete');
    expect(run.root).toEqual({ state: 'walked', kinds: kinds(), emptied: 0, left: 1 });
    expect(statSync(doc).mode & 0o777, 'the document keeps its read only mode').toBe(0o444);
    expect(statSync(locked).mode & 0o777).toBe(0);
    expect(readFileSync(doc, 'utf8')).toBe('s\n');
  });

  it('[the-engine-r-swp01] a name holding a newline is never parsed: a folder named to forge a listing line for a document leaves the document in place, and the dry run and the run refuse rc 2 naming the count, in both forms, moving nothing', async () => {
    const sb = stage('posix', 'sweep-newline');
    const s = store(sb, 'posix');
    for (const key of ['u1/state', 'u1/journal']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
    plant(sb, join(RECORD_ROOT, 'q\nd\t.', 'u1/state.md'), 'x');
    plant(sb, join(RECORD_ROOT, 'u1/a\nb'), 'ab');
    plant(sb, join(RECORD_ROOT, 'u1/notes.txt'), 'stray');
    const before = tree(join(sb, RECORD_ROOT));
    const line = '2 entries whose names hold a newline lie in the sweep\'s reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first)';
    for (const flags of [['--dry-run'], [], ['--delete', '--dry-run'], ['--delete'], ['--prefix=u1/']]) {
      const r = await s.op('storage.sweep', ['unit', ...flags]);
      if (flags[0] === '--prefix=u1/') refused(r, 'storage.sweep', 2, 'ERR_STORAGE_READ', line.replace(/^2 entries whose names hold a newline lie/, '1 entry whose name holds a newline lies'));
      else refused(r, 'storage.sweep', 2, 'ERR_STORAGE_READ', line);
      expect(tree(join(sb, RECORD_ROOT)), flags.join(' ')).toEqual(before);
    }
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/state.md'), 'utf8')).toBe('u1/state\n');
    expect(existsSync(join(sb, BACKUPS))).toBe(false);
  });

  it('[the-engine-r-swp01] a symbolic link at a document\'s key path, which a read follows as the document, is never taken, nor a folder holding one: the dry run and the run refuse rc 2 and nothing moves', async () => {
    const line = (path: string): string => `an entry the sweep would take is, or holds, a symbolic link at a document's key path '${path}', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first)`;
    const linked = stage('posix', 'sweep-docpath-link');
    answer(await store(linked, 'posix').put('unit', 'u1/state', 's\n'), 'store.put');
    plant(linked, 'elsewhere/journal.md', 'the journal\n');
    symlinkSync(join(linked, 'elsewhere/journal.md'), join(linked, RECORD_ROOT, 'u1/journal.md'));
    plant(linked, join(RECORD_ROOT, 'u1/notes.txt'), 'stray');
    const held = stage('posix', 'sweep-docpath-held');
    answer(await store(held, 'posix').put('unit', 'u1/state', 's\n'), 'store.put');
    plant(held, 'elsewhere/state.md', 'the state\n');
    mkdirSync(join(held, RECORD_ROOT, 'u2'));
    symlinkSync(join(held, 'elsewhere/state.md'), join(held, RECORD_ROOT, 'u2/state.md'));
    for (const [sb, path] of [[linked, 'u1/journal.md'], [held, 'u2/state.md']] as const) {
      const before = tree(join(sb, RECORD_ROOT));
      for (const flags of [['--dry-run'], [], ['--delete']]) {
        refused(await store(sb, 'posix').op('storage.sweep', ['unit', ...flags]), 'storage.sweep', 2, 'ERR_STORAGE_WRITE', line(path));
        expect(tree(join(sb, RECORD_ROOT)), flags.join(' ')).toEqual(before);
      }
    }
    expect(readFileSync(join(linked, RECORD_ROOT, 'u1/journal.md'), 'utf8')).toBe('the journal\n');
    expect(readFileSync(join(held, RECORD_ROOT, 'u2/state.md'), 'utf8')).toBe('the state\n');
  });




  it('[the-engine-r-swp01] a name holding a tab, ending in one, or holding any other control character or a backslash is swept as itself in both forms', async () => {
    const names = ['tabend\t', 'mid\ttab', 'cr\r', 'back\\nslash', 'ctl\u0001x', 'esc\u001bname'];
    for (const mode of ['move', 'delete']) {
      const sb = stage('posix', `sweep-control-${mode}`);
      answer(await store(sb, 'posix').put('unit', 'u1/state', 's\n'), 'store.put');
      for (const n of names) plant(sb, join(RECORD_ROOT, 'u1', n), n.length.toString());
      const run = await sweep(sb, 'unit', '--stamp=ctl', ...(mode === 'delete' ? ['--delete'] : []));
      expect(run.root.kinds, mode).toEqual(kinds({ stray_files: [names.length, names.map((n) => n.length.toString().length).reduce((a, b) => a + b, 0)] }));
      expect(tree(join(sb, RECORD_ROOT)), mode).toEqual(['u1/', 'u1/state.md=s\n']);
      if (mode === 'move') expect(tree(join(sb, BACKUPS, 'sweep-ctl/unit/root/u1')).sort()).toEqual(names.map((n) => `${n}=${n.length}`).sort());
      expect((await sweep(sb, 'unit')).root.kinds, `${mode}: a second run finds nothing`).toEqual(kinds());
    }
  });


});
