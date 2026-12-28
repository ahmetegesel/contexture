import { execFileSync } from 'node:child_process';
import { chmodSync, existsSync, linkSync, lstatSync, mkdirSync, readFileSync, readdirSync, readlinkSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { it, describe, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { driverPath } from '../support/driver';
import { FALLBACK_ROOT, RECORD_ROOT, namespaceLock, plantLegacyUnitData } from '../support/drawer';
import { exec, launch } from '../support/exec';
import { fileKey } from '../support/keys';
import { holdLock, takeLock } from '../support/locks';
import { ROOT_USER } from '../support/plants';
import { stage } from '../support/stage';
import { store } from '../support/store';
import { answer, refused } from '../support/wire';


const KINDS = ['stray_files', 'nonkey_folders', 'empty_folders', 'links', 'special_files', 'unreadable_folders', 'remnants', 'shadowed_keys', 'outside_keys', 'refused_keys', 'newline_names'] as const;
type Kind = (typeof KINDS)[number];
type Swept = { state: string; kinds?: Record<Kind, { count: number; bytes: number }>; emptied?: number; left?: number };
type Answer = { driver: string; namespace: string; mode: string; dry_run: boolean; stamp: string | null; root: Swept; fallback: Swept };

const BACKUPS = '.contexture/backups';
const DOCUMENTS = ['u1/state.md', 'u1/journal.md', 'u1/lanes/l1/report.md'];
// Windows has no fifo entry and its symlink needs a privilege the CI user has; the sweep's own
// cases still plant every kind the host can carry, and the expected trees follow
const WINDOWS = process.platform === 'win32';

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
    .map(fileKey)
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
  if (!WINDOWS) {
    symlinkSync('nowhere', join(sb, r('u1/dangling')));
    execFileSync('mkfifo', [join(sb, r('u1/fifo'))]);
  }
  plant(sb, r('u1/.lock/pid'), '123');
  plant(sb, r('u1/journal.md.Ab12Cd'), 'abc');
  plant(sb, join(FALLBACK_ROOT, 'u1/state.md'), 'shadow\n');
  plant(sb, join(FALLBACK_ROOT, 'fb-old/x/y.txt'), 'old\n');
  mkdirSync(join(sb, FALLBACK_ROOT, '.lock'));
  return sb;
}

// the dangling link and the fifo are planted on POSIX alone, so the expected kinds follow the host;
// key: <unit...> admits one-segment keys, so top.md is a key outside the declared documents
// rather than a stray file, while notes.txt remains the one stray file
const ROOT_KINDS = kinds({ stray_files: [1, 5], nonkey_folders: [2, 6], empty_folders: [2, 0], links: WINDOWS ? [0, 0] : [1, 0], special_files: WINDOWS ? [0, 0] : [1, 0], remnants: [2, 6], outside_keys: [3, 17], refused_keys: [1, 2] });
const FALLBACK_KINDS = kinds({ nonkey_folders: [1, 4], remnants: [1, 0], shadowed_keys: [1, 7] });
const MOVED_ROOT = [
  'gone/', 'gone/a/', 'gone/a/b/', 'top.md=top\n', 'u1/', 'u1/.lock/', 'u1/.lock/pid=123', 'u1/bad name.md=bl',
  ...(WINDOWS ? [] : ['u1/dangling -> nowhere']),
  'u1/empty/',
  ...(WINDOWS ? [] : ['u1/fifo (fifo)']),
  'u1/journal.md.Ab12Cd=abc', 'u1/lanes/', 'u1/lanes/l1/', 'u1/lanes/l1/scratch/', 'u1/lanes/l1/scratch/run.log=four', 'u1/notes.txt=12345', 'u1/sand/', 'u1/sand/b.md=outside\n',
  'u1/sand/deep/', 'u1/sand/deep/a.sh=xx', 'u2/', 'u2/only.md=only\n',
];
const MOVED_FALLBACK = ['.lock/', 'fb-old/', 'fb-old/x/', 'fb-old/x/y.txt=old\n', 'u1/', 'u1/state.md=shadow\n'];
const LEFT_ROOT = ['u1/', 'u1/journal.md=u1/journal\n', 'u1/lanes/', 'u1/lanes/l1/', 'u1/lanes/l1/report.md=u1/lanes/l1/report\n', 'u1/state.md=u1/state\n'];

describe('the sweep on posix', { concurrent: true }, () => {
  it('[the-engine-r-swp01] the dry run writes nothing and answers exactly what the run does; the run moves exactly the planted content into the stamped backup with its root label and layout, removes the folders it empties and the emptied fallback root, and leaves every document byte equal', async () => {
    const sb = await planted('sweep-move');
    const roots = () => [tree(join(sb, RECORD_ROOT)), tree(join(sb, FALLBACK_ROOT))];
    const before = roots();
    const docs = DOCUMENTS.map((d) => readFileSync(join(sb, RECORD_ROOT, d), 'utf8'));
    const dry = await sweep(sb, 'unit', '--dry-run');
    expect(roots(), 'the dry run writes nothing').toEqual(before);
    expect(existsSync(join(sb, BACKUPS)), 'the dry run makes no backup').toBe(false);
    expect(dry).toEqual({ driver: 'posix', namespace: 'unit', mode: 'move', dry_run: true, stamp: null, root: { state: 'walked', kinds: ROOT_KINDS, emptied: 2, left: 0 }, fallback: { state: 'walked', kinds: FALLBACK_KINDS, emptied: 1, left: 0 } });
    const run = await sweep(sb, 'unit');
    expect(counts(run)).toEqual(counts(dry));
    expect([run.mode, run.dry_run]).toEqual(['move', false]);
    expect(run.stamp).toMatch(/^[0-9]{8}-[0-9]{6}-[0-9]+$/);
    const backup = join(sb, BACKUPS, `sweep-${run.stamp}`, 'unit');
    expect(tree(join(backup, 'root'))).toEqual(MOVED_ROOT);
    expect(tree(join(backup, 'fallback'))).toEqual(MOVED_FALLBACK);
    expect(tree(join(sb, RECORD_ROOT))).toEqual(LEFT_ROOT);
    expect(existsSync(join(sb, FALLBACK_ROOT)), 'the emptied fallback root is dropped').toBe(false);
    expect(DOCUMENTS.map((d) => readFileSync(join(sb, RECORD_ROOT, d), 'utf8'))).toEqual(docs);
    const again = await sweep(sb, 'unit');
    expect(again).toEqual({ driver: 'posix', namespace: 'unit', mode: 'move', dry_run: false, stamp: null, root: { state: 'walked', kinds: kinds(), emptied: 0, left: 0 }, fallback: { state: 'absent' } });
    const probe = answer(await store(sb, 'posix').op('storage.leftovers', ['unit']), 'storage.leftovers');
    expect(probe.root).toEqual({ state: 'walked', entries: 6, keys: 3, documents: 3, kinds: kinds() });
  });

  it('[the-engine-r-swp01] --delete removes the same content outright, keeps no backup, and leaves every document byte equal', async () => {
    const sb = await planted('sweep-delete');
    const dry = await sweep(sb, 'unit', '--delete', '--dry-run');
    expect([dry.mode, dry.dry_run, dry.stamp]).toEqual(['delete', true, null]);
    const run = await sweep(sb, 'unit', '--delete');
    expect(counts(run)).toEqual(counts(dry));
    expect(counts(run)).toEqual({ root: { state: 'walked', kinds: ROOT_KINDS, emptied: 2, left: 0 }, fallback: { state: 'walked', kinds: FALLBACK_KINDS, emptied: 1, left: 0 } });
    expect([run.mode, run.stamp]).toEqual(['delete', null]);
    expect(existsSync(join(sb, BACKUPS)), 'a delete keeps no backup').toBe(false);
    expect(tree(join(sb, RECORD_ROOT))).toEqual(LEFT_ROOT);
    expect(existsSync(join(sb, FALLBACK_ROOT))).toBe(false);
  });


  it('[the-engine-r-swp01] --loose sweeps the entries at the top of each root that hold no key, never a key folder', async () => {
    const sb = await planted('sweep-loose');
    const run = await sweep(sb, 'unit', '--loose');
    // top.md is a one-segment key outside the documents under key: <unit...>, so --loose sweeps it as an outside key
    expect(counts(run)).toEqual({ root: { state: 'walked', kinds: kinds({ outside_keys: [1, 4], empty_folders: [1, 0] }), emptied: 0, left: 0 }, fallback: { state: 'walked', kinds: kinds({ nonkey_folders: [1, 4], remnants: [1, 0] }), emptied: 0, left: 0 } });
    const left = tree(join(sb, RECORD_ROOT));
    expect(left.filter((p) => !/^u[12]\//.test(p))).toEqual([]);
    expect(left.filter((p) => /^u[12]\/$/.test(p))).toEqual(['u1/', 'u2/']);
    expect(left).toContain('u2/only.md=only\n');
    expect(tree(join(sb, FALLBACK_ROOT))).toEqual(['u1/', 'u1/state.md=shadow\n']);
  });

  it('[the-engine-r-swp01] a namespace declaring no document rule keeps every key, sweeping only what lies beyond them, and has no fallback root to walk', async () => {
    const sb = stage('posix', 'sweep-store');
    plantLegacyUnitData(sb);
    dataFile(sb, 'modules', 'probe', 'root: probe-root\nkey: <c>/<id>\n');
    answer(await store(sb, 'posix').put('probe', 'c/a', 'one\n'), 'store.put');
    mkdirSync(join(sb, 'probe-root/dropped'));
    plant(sb, 'probe-root/stray', 'five!');
    const run = await sweep(sb, 'probe', '--delete');
    expect(counts(run)).toEqual({ root: { state: 'walked', kinds: kinds({ stray_files: [1, 5], empty_folders: [1, 0] }), emptied: 0, left: 0 }, fallback: { state: 'none' } });
    expect(tree(join(sb, 'probe-root'))).toEqual(['c/', 'c/a=one\n']);
  });

  it('[the-engine-r-swp01] a dry run takes no lock, so it answers while a writer holds the namespace lock', async () => {
    const sb = await planted('sweep-dry-lock');
    const release = holdLock(sb, namespaceLock('unit'), 'live');
    try {
      expect((await sweep(sb, 'unit', '--dry-run')).root.kinds).toEqual(ROOT_KINDS);
    } finally {
      release();
    }
  });

  it('[the-engine-r-swp01] a backup place already taken stops the run rc 2 naming the kind and the items swept before it, never a path', async () => {
    const sb = stage('posix', 'sweep-collide');
    plantLegacyUnitData(sb);
    answer(await store(sb, 'posix').put('unit', 'u1/state', 's\n'), 'store.put');
    plant(sb, join(RECORD_ROOT, 'u1/notes.txt'), 'one');
    expect((await sweep(sb, 'unit', '--stamp=fixed')).root.kinds).toEqual(kinds({ stray_files: [1, 3] }));
    plant(sb, join(RECORD_ROOT, 'u1/notes.txt'), 'two');
    refused(await store(sb, 'posix').op('storage.sweep', ['unit', '--stamp=fixed']), 'storage.sweep', 2, 'ERR_STORAGE_WRITE', "the sweep's backup already holds the place of one of the stray files (0 items swept before it)");
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/notes.txt'), 'utf8')).toBe('two');
  });





  it('[the-engine-r-swp01] before each batch acts the guard re-walks its items: a document written into a planned folder after the plan stops the run rc 2, the document left in place and the items swept before it kept in the backup', { timeout: 180_000 }, async () => {
    // the sweep releases the lock and waits 0.2 s before its second batch; the test takes the
    // lock in that gap, writes the document, and releases it, so the second batch's guard meets
    // it; a gap the test misses (both folders moved) runs the case again
    for (let attempt = 1; ; attempt++) {
      const sb = stage('posix', `sweep-guard-${attempt}`);
    plantLegacyUnitData(sb);
      const s = store(sb, 'posix');
      for (const key of ['u1/state', 'u1/lanes/l1/report']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
      heavyFolder(sb, join(RECORD_ROOT, 'u1/lanes/la'));
      heavyFolder(sb, join(RECORD_ROOT, 'u1/lanes/lb'));
      const lanes = join(sb, RECORD_ROOT, 'u1/lanes');
      const run = launch(driverPath(sb, 'posix'), ['storage.sweep', 'unit', '--stamp=guard'], { cwd: sb });
      await until('the first batch moved one planned folder', () => !existsSync(join(lanes, 'la')) || !existsSync(join(lanes, 'lb')));
      const release = await takeLock(sb, namespaceLock('unit'));
      const other = existsSync(join(lanes, 'la')) ? 'la' : 'lb';
      if (!existsSync(join(lanes, other))) {
        release();
        await run.result;
        expect(attempt, 'the test met the gap between the batches').toBeLessThan(5);
        continue;
      }
      plant(sb, join(RECORD_ROOT, `u1/lanes/${other}/journal.md`), 'a journal written after the plan\n');
      release();
      const r = await run.result;
      refused(r, 'storage.sweep', 2, 'ERR_STORAGE_WRITE', 'one of the items the sweep planned is or holds a document, so it stopped (1 items swept before it)');
      expect(readFileSync(join(lanes, other, 'journal.md'), 'utf8')).toBe('a journal written after the plan\n');
      expect(existsSync(join(lanes, other, 'scratch'))).toBe(true);
      const moved = other === 'la' ? 'lb' : 'la';
      expect(existsSync(join(sb, BACKUPS, 'sweep-guard/unit/root/u1/lanes', moved, 'scratch'))).toBe(true);
      return;
    }
  });

  it('[the-engine-r-swp01] the acts run in bounded batches that release the namespace lock between them: a writer waiting during a sweep lands before the sweep ends', { timeout: 180_000 }, async () => {
    const sb = stage('posix', 'sweep-batches');
    plantLegacyUnitData(sb);
    const s = store(sb, 'posix');
    for (const key of ['u1/state', 'u1/lanes/l1/report', 'u2/state']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
    // twenty batches: one poll of twenty milliseconds never outruns them all, whatever the load
    const heavy = Array.from({ length: 20 }, (_v, i) => `h${i + 1}`);
    for (const h of heavy) heavyFolder(sb, join(RECORD_ROOT, `u1/lanes/${h}`));
    const left = () => heavy.filter((h) => existsSync(join(sb, RECORD_ROOT, 'u1/lanes', h))).length;
    let ended = false;
    const run = launch(driverPath(sb, 'posix'), ['storage.sweep', 'unit', '--prefix=u1/'], { cwd: sb });
    const settled = run.result.then((r) => { ended = true; return r; });
    await until('the first batch moved its item', () => left() < heavy.length || ended);
    const w = await s.put('unit', 'u2/journal', 'written during the sweep\n');
    const endedBeforeWriter = ended;
    expect(w.code, w.stderr).toBe(0);
    expect(endedBeforeWriter, 'the writer landed while the sweep still had batches to run').toBe(false);
    const done = answer(await settled, 'storage.sweep');
    expect(done.root).toEqual({ state: 'walked', kinds: kinds({ nonkey_folders: [heavy.length, heavy.length * 2001] }), emptied: 0, left: 0 });
    expect(left()).toBe(0);
    expect(readFileSync(join(sb, RECORD_ROOT, 'u2/journal.md'), 'utf8')).toBe('written during the sweep\n');
  });

  it('[the-engine-r-swp01] a key folder holding no document below it moves as one item: its folder lands in the backup by one rename, its entries still counted by kind and its key folders as emptied', async () => {
    const sb = stage('posix', 'sweep-whole');
    plantLegacyUnitData(sb);
    const s = store(sb, 'posix');
    for (const key of ['u1/state', 'u1/lanes/l1/report']) answer(await s.put('unit', key, `${key}\n`), 'store.put');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l2/scratch/a.md'), 'aa');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l2/scratch/b.md'), 'bbb');
    plant(sb, join(RECORD_ROOT, 'u1/lanes/l2/notes.txt'), 'n');
    const ino = statSync(join(sb, RECORD_ROOT, 'u1/lanes/l2')).ino;
    const dry = await sweep(sb, 'unit', '--dry-run');
    const run = await sweep(sb, 'unit', '--stamp=whole');
    const moved = join(sb, BACKUPS, 'sweep-whole/unit/root/u1/lanes/l2');
    expect(statSync(moved).ino, 'the folder itself moved, never made anew').toBe(ino);
    expect(counts(run)).toEqual(counts(dry));
    expect(run.root).toEqual({ state: 'walked', kinds: kinds({ stray_files: [1, 1], outside_keys: [2, 5] }), emptied: 2, left: 0 });
    expect(tree(moved)).toEqual(['notes.txt=n', 'scratch/', 'scratch/a.md=aa', 'scratch/b.md=bbb']);
    expect(tree(join(sb, RECORD_ROOT))).toEqual(['u1/', 'u1/lanes/', 'u1/lanes/l1/', 'u1/lanes/l1/report.md=u1/lanes/l1/report\n', 'u1/state.md=u1/state\n']);
  });


  it('[the-engine-r-swp01] a root that holds another namespace\'s root, or its fallback root, refuses rc 1 naming both, the dry run too, and nothing moves', async () => {
    for (const where of [RECORD_ROOT, FALLBACK_ROOT]) {
      const sb = stage('posix', 'sweep-nested');
    plantLegacyUnitData(sb);
      answer(await store(sb, 'posix').put('unit', 'u1/state', 's\n'), 'store.put');
      dataFile(sb, 'modules', 'inner', `root: ${where}/inner\nkey: <c>/<id>\n`);
      answer(await store(sb, 'posix').put('inner', 'c/a', 'one\n'), 'store.put');
      for (const flags of [['--dry-run'], [], ['--delete']]) {
        refused(await store(sb, 'posix').op('storage.sweep', ['unit', ...flags]), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "a root of namespace 'unit' holds the storage of namespace 'inner', so it cannot be swept");
      }
      expect(readFileSync(join(sb, where, 'inner/c/a'), 'utf8')).toBe('one\n');
      expect(existsSync(join(sb, BACKUPS))).toBe(false);
    }
  });

  it('[the-engine-r-swp01] refuses a missing namespace, an unknown argument, a repeated flag, a malformed stamp or prefix, two scopes, an undeclared namespace, and a root holding the drawer\'s backups folder, writing nothing', async () => {
    const sb = stage('posix', 'sweep-refusals');
    plantLegacyUnitData(sb);
    const op = (args: string[]) => store(sb, 'posix').op('storage.sweep', args);
    refused(await op([]), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', 'storage.sweep takes the namespace');
    refused(await op(['unit', '--all']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "unknown argument '--all'");
    refused(await op(['unit', '--delete', '--delete']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "the flag '--delete' is given twice");
    refused(await op(['unit', '--stamp=a/b']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "malformed stamp 'a/b' (letters, digits, underscore, and dash, not starting with a dash)");
    refused(await op(['unit', '--prefix=u1']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "malformed key prefix 'u1' (whole key segments ending in a slash)");
    refused(await op(['unit', '--prefix=../']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "malformed key prefix '../' (whole key segments ending in a slash)");
    refused(await op(['unit', '--prefix=u1/', '--loose']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', '--prefix and --loose name two scopes; give one or neither');
    refused(await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['storage.sweep', 'nope'], { cwd: sb, env: { CTX_ROOT: sb } }), 'storage.sweep', 1, 'ERR_ENTITY_NOT_FOUND', "namespace 'nope' is declared by no module data file");
    dataFile(sb, 'modules', 'drawer', 'root: .contexture\nkey: <a>/<b>\n');
    refused(await op(['drawer', '--dry-run']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "a root of namespace 'drawer' holds the drawer's backups or scratch folder, so it cannot be swept");
    dataFile(sb, 'modules', 'inbackup', 'root: .contexture/backups/old\nkey: <a>/<b>\n');
    refused(await op(['inbackup']), 'storage.sweep', 1, 'ERR_INVALID_ARGUMENT', "a root of namespace 'inbackup' lies in the drawer's backups folder, so it cannot be swept");
    expect(existsSync(join(sb, BACKUPS))).toBe(false);
  });
});
