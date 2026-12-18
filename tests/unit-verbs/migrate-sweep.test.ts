import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, readlinkSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { FALLBACK_ROOT, LEFTOVERS_STAMP, RECORD_ROOT, leaks, namespaceLock } from '../support/drawer';
import { exec, launch } from '../support/exec';
import { takeLock } from '../support/locks';
import { ROOT_USER } from '../support/plants';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, must, run, seedUnit, unit, waitFor } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals', 'exits');


// ctx unit migrate --sweep over a sandbox record: two active units and a CLOSED one, every
// kind planted beside real documents, keys outside the document rules among them (lane
// scratch written as .md files), and leftovers at the top of both roots

const BACKUPS = '.contexture/backups';

function plant(sb: string, rel: string, bytes: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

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
      return `${p}=${readFileSync(full, 'utf8')}`;
    });
}

function plantLeftovers(sb: string): void {
  const r = (rel: string) => join(RECORD_ROOT, rel);
  plant(sb, r('sw-a/notes.txt'), '12345');
  plant(sb, r('sw-a/lanes/l1/scratch/run.md'), 'run\n');
  plant(sb, r('sw-a/lanes/l1/sb/deep/x.json'), '{}');
  symlinkSync('nowhere', join(sb, r('sw-a/link')));
  mkdirSync(join(sb, r('sw-a/empty')));
  plant(sb, r('sw-c/old.md'), 'old\n');
  plant(sb, r('sw-c/tmp/file'), 'abc');
  plant(sb, r('stray.txt'), 'top');
  mkdirSync(join(sb, FALLBACK_ROOT, '.lock'), { recursive: true });
  plant(sb, join(FALLBACK_ROOT, 'old-unit/x.txt'), 'xy');
}

const UNIT_LINES = [
  'unit sw-a: stray files 1 (5 bytes), folders outside the key shape 1 (2 bytes), empty folders 1 (0 bytes), symbolic links 1 (0 bytes), keys outside the document rules 1 (4 bytes); 1 folder emptied',
  'unit sw-b: nothing beyond the documents',
  'unit sw-c: folders outside the key shape 1 (3 bytes), keys outside the document rules 1 (4 bytes); 0 folders emptied',
  'outside the units: stray files 1 (3 bytes), folders outside the key shape 1 (2 bytes), lock or write remnants 1 (0 bytes); 0 folders emptied',
];
const CLEAN_LINES = ['unit sw-a: nothing beyond the documents', 'unit sw-b: nothing beyond the documents', 'unit sw-c: nothing beyond the documents', 'outside the units: nothing beyond the documents'];
const MOVED_ROOT = [
  'stray.txt=top', 'sw-a/', 'sw-a/empty/', 'sw-a/lanes/', 'sw-a/lanes/l1/', 'sw-a/lanes/l1/sb/', 'sw-a/lanes/l1/sb/deep/', 'sw-a/lanes/l1/sb/deep/x.json={}',
  'sw-a/lanes/l1/scratch/', 'sw-a/lanes/l1/scratch/run.md=run\n', 'sw-a/link -> nowhere', 'sw-a/notes.txt=12345', 'sw-c/', 'sw-c/old.md=old\n', 'sw-c/tmp/', 'sw-c/tmp/file=abc',
];
const MOVED_FALLBACK = ['.lock/', 'old-unit/', 'old-unit/x.txt=xy'];

// the leftovers nudge of ctx unit list reports the leftovers, so it changes with them by
// design: the views compare without it, and the nudges they printed land in the given list
const NUDGE = /^NUDGE: .*\n/gm;
const NUDGE_10 = "NUDGE: the record's storage holds 10 items (23 bytes) beyond its documents; the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)\n";
const dayMark = (sb: string): string => readFileSync(join(sb, LEFTOVERS_STAMP), 'utf8');

// every view a unit verb answers over the record, the reads the sweep must leave byte equal
async function views(sb: string, nudges: string[] = []): Promise<string[]> {
  const out: string[] = [];
  for (const args of [
    ['load', 'sw-a'], ['load', 'sw-c'], ['board', 'sw-a'], ['list', '--all'], ['list'], ['audit', 'sw-a'], ['audit', 'sw-c'],
    ['get', 'sw-a/task/t1'], ['get', 'sw-a/lane/l1/recipe'], ['get', 'sw-a/lane/l1/journal'], ['search', 'sweep', '--all'], ['search', 'objective', '--all', '--json'],
  ]) {
    const r = await unit(sb, ...args);
    expect(r.code, `${args.join(' ')}: ${r.stderr}`).toBe(0);
    nudges.push(...(r.stderr.match(NUDGE) ?? []));
    out.push(`${args.join(' ')}\n${r.stdout}${r.stderr.replace(NUDGE, '')}`);
  }
  return out;
}

describe.concurrent('ctx unit migrate --sweep', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await seedUnit(sb, 'sw-a', 'the sweep unit with a lane');
      await must(unit(sb, 'task', 'add', 'sw-a', 't1', '--objective=the sweep task'));
      await must(unit(sb, 'record', 'sw-a', '--what=a sweep entry'));
      await must(createLane(sb, 'sw-a', 'l1'));
      await must(lane(sb, 'record', 'sw-a', 'l1', '--what=a sweep lane event'));
      await seedUnit(sb, 'sw-b', 'the clean unit');
      await seedUnit(sb, 'sw-c', 'the closed unit');
      await must(unit(sb, 'close', 'sw-c'));
    }, 'posix', 'migrate-sweep');
  });












































































































  it('[the-record-r-swp02] the help names the sweep and its forms, and names no storage path', async () => {
    const r = await run(fresh(snap), ['unit', 'help', 'migrate']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('ctx unit migrate --sweep [--dry-run] [--delete] --all');
    expect(r.stdout.split('\n').filter(leaks)).toEqual([]);
  });
});

// the guards and surfaces over a second sandbox record: the state guard before any walk, a key
// segment that is no unit labelled apart, a unit held in both roots refused, a refusal midway
// naming what was swept before it, and a signal stopping the sweep

const STAMP = '([0-9]{8}-[0-9]{6}-[0-9]+)';

// a resolver that logs the function of every call it serves and, when asked, answers the
// sweep of one unit with a refusal carrying a count of items swept before it, doing nothing
function resolver(sb: string, refuseUnit = ''): { env: Record<string, string>; calls: () => string[] } {
  const log = join(sb, 'resolver-calls');
  const path = join(sb, 'logging-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'printf \'%s\\n\' "$1" >> "$CALL_LOG"',
    'if [ "$1" = storage.sweep ] && [ -n "$REFUSE_UNIT" ]; then',
    '  for a in "$@"; do',
    '    if [ "$a" = "--prefix=$REFUSE_UNIT/" ]; then printf \'storage.sweep: error: the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)\\n\' >&2; exit 2; fi',
    '  done',
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: 0o755 });
  writeFileSync(log, '');
  return {
    env: { CTX_STORE_RESOLVER: path, CALL_LOG: log, REFUSE_UNIT: refuseUnit, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver') },
    calls: () => {
      const seen = readFileSync(log, 'utf8').split('\n').filter(Boolean);
      writeFileSync(log, '');
      return seen;
    },
  };
}

// the processes still running a script of the sandbox
function survivors(sb: string): string[] {
  return spawnSync('ps', ['-A', '-o', 'pid=', '-o', 'command='], { encoding: 'utf8' }).stdout.split('\n').filter((l) => l.includes(sb));
}

describe.concurrent('ctx unit migrate --sweep: the guards', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await seedUnit(sb, 'g-a', 'the first unit');
      await must(unit(sb, 'record', 'g-a', '--what=an entry'));
      await seedUnit(sb, 'g-b', 'the second unit, with a lane');
      await must(createLane(sb, 'g-b', 'l1'));
      await seedUnit(sb, 'g-c', 'the third unit');
    }, 'posix', 'migrate-sweep-guards');
  });























































































  it.skipIf(ROOT_USER)('[the-record-r-swp02] a refusal midway first prints the line of every unit swept before it and one line with the run total swept before the stop and the backup stamp, then the refusal; the units swept before it stay swept', async ({ onTestFinished }) => {
    const sb = fresh(snap);
    plant(sb, join(RECORD_ROOT, 'g-a/notes.txt'), '12345');
    plant(sb, join(RECORD_ROOT, 'g-b/notes.txt'), 'bb');
    plant(sb, join(RECORD_ROOT, 'g-c/notes.txt'), 'c');
    chmodSync(join(sb, RECORD_ROOT, 'g-b'), 0o555);
    onTestFinished(() => chmodSync(join(sb, RECORD_ROOT, 'g-b'), 0o755));
    const r = await unit(sb, 'migrate', '--sweep', '--all');
    expect([r.code, r.stderr]).toEqual([2, "unit.sweep: error: unit 'g-b': the sweep could not move one of the stray files (0 items swept before it) (ERR_STORAGE_WRITE)\n"]);
    const stamp = new RegExp(`^unit g-a: stray files 1 \\(5 bytes\\); 0 folders emptied\\nstopped: swept 1 item before the stop, moved into the backup stamped ${STAMP}\\n$`).exec(r.stdout)?.[1];
    expect(stamp, r.stdout).toBeDefined();
    expect(tree(join(sb, BACKUPS, `sweep-${stamp}`, 'unit/root')).filter((p) => p.includes('=')), 'the stamp names the partial backup').toEqual(['g-a/notes.txt=12345']);
    expect(existsSync(join(sb, RECORD_ROOT, 'g-c/notes.txt')), 'the units after the stop untouched').toBe(true);
    const d = await unit(sb, 'migrate', '--sweep', '--delete', '--all');
    expect([d.code, d.stdout]).toEqual([2, 'unit g-a: nothing beyond the documents\nstopped: nothing swept before the stop\n']);
  });




















  it('[the-record-r-swp02] refuses rc 1 naming the cause, before any walk or write and in every form, when the installed unit declaration does not declare the state unsearched', async () => {
    const sb = fresh(snap);
    const data = join(sb, '.contexture/modules/unit/data');
    const declared = readFileSync(data, 'utf8');
    expect(declared).toMatch(/^unsearched: <unit>\/state$/m);
    writeFileSync(data, declared.replace(/^unsearched: .*\n/m, ''));
    plant(sb, join(RECORD_ROOT, 'g-a/notes.txt'), '12345');
    const before = tree(join(sb, RECORD_ROOT));
    const log = resolver(sb);
    const line = "unit.sweep: error: the installed unit declaration does not declare the state unsearched, so the sweep would take every unit's state for a key outside the document rules; it swept nothing (install the whole unit module first) (ERR_INVALID_ARGUMENT)\n";
    for (const args of [['--dry-run', '--all'], ['--all'], ['--delete', '--all'], ['--dry-run', 'g-a'], ['g-a']]) {
      const r = await run(sb, ['unit', 'migrate', '--sweep', ...args], { env: log.env });
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', line]);
      expect(log.calls(), `${args.join(' ')}: no storage layer call, so no walk`).toEqual([]);
    }
    expect(tree(join(sb, RECORD_ROOT)), 'every state and leftover in place').toEqual(before);
    expect(existsSync(join(sb, BACKUPS))).toBe(false);
    writeFileSync(data, declared);
    const ok = await run(sb, ['unit', 'migrate', '--sweep', '--dry-run', 'g-a'], { env: log.env });
    expect([ok.code, ok.stdout]).toEqual([0, 'unit g-a: stray files 1 (5 bytes); 0 folders emptied\ndry run: would move 1 item (5 bytes) and empty 0 folders; nothing written\n']);
    expect(log.calls(), 'the instrument sees the walk once the line is declared').toContain('storage.sweep');
  });

  it('[the-record-r-swp02] refuses rc 2 naming the unit module data script when a drawer has lost it, before the declaration read and any walk', async () => {
    const sb = fresh(snap, 'copy');
    rmSync(join(sb, '.contexture/modules/unit/scripts/data'));
    const log = resolver(sb);
    const r = await run(sb, ['unit', 'migrate', '--sweep', '--all'], { env: log.env });
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'migrate: error: the unit module data script is not installed (ERR_DRIVER_NOT_FOUND)\n']);
    expect(log.calls(), 'no declaration read and no walk').toEqual([]);
  });

  it('[the-record-r-swp02] the run total adds the items the refused call swept before it to the units before it, in the delete form too; a dry run refused midway names what the run would have swept', async () => {
    const sb = fresh(snap);
    plant(sb, join(RECORD_ROOT, 'g-a/notes.txt'), '12345');
    const log = resolver(sb, 'g-b');
    const refusal = "unit.sweep: error: unit 'g-b': the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)\n";
    const r = await run(sb, ['unit', 'migrate', '--sweep', '--all'], { env: log.env });
    expect([r.code, r.stderr]).toEqual([2, refusal]);
    expect(r.stdout).toMatch(new RegExp(`^unit g-a: stray files 1 \\(5 bytes\\); 0 folders emptied\\nstopped: swept 4 items before the stop, moved into the backup stamped ${STAMP}\\n$`));
    plant(sb, join(RECORD_ROOT, 'g-a/notes.txt'), '12345');
    const d = await run(sb, ['unit', 'migrate', '--sweep', '--delete', '--all'], { env: log.env });
    expect([d.code, d.stdout, d.stderr]).toEqual([2, 'unit g-a: stray files 1 (5 bytes); 0 folders emptied\nstopped: swept 4 items before the stop, deleted with no backup kept\n', refusal]);
    const nl = fresh(snap);
    plant(nl, join(RECORD_ROOT, 'g-a/notes.txt'), '12345');
    plant(nl, join(RECORD_ROOT, 'g-b/bad\nname'), 'x');
    const dry = await unit(nl, 'migrate', '--sweep', '--dry-run', '--all');
    expect([dry.code, dry.stdout, dry.stderr]).toEqual([2, 'unit g-a: stray files 1 (5 bytes); 0 folders emptied\ndry run: would stop after sweeping 1 item; nothing written\n', "unit.sweep: error: unit 'g-b': 1 entry whose name holds a newline lies in the sweep's reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first) (ERR_STORAGE_READ)\n"]);
    expect(existsSync(join(nl, BACKUPS))).toBe(false);
  });

  it('[the-record-r-swp02] a termination, an interrupt, or a hangup stops the sweep: the verb sends its children a termination, waits for them, names the stop with the backup stamp, and exits 143, 130, or 129; no child survives, the locks are free, and a second run sweeps the rest', { timeout: 480_000 }, async () => {
    // the ps filter's positive control: a live process naming the sandbox is seen, then gone
    const canary = launch('sh', ['-c', `sleep 30; : # ${snap}`], { cwd: snap, group: true });
    await new Promise((done) => setTimeout(done, 200));
    expect(survivors(snap).length, 'the filter sees a live process').toBeGreaterThan(0);
    canary.signal('SIGKILL');
    await canary.result;
    expect(await waitFor(() => survivors(snap).length === 0, 5_000), 'the filter sees the killed one gone').toBe(true);
    for (const [sig, rc] of [['SIGTERM', 143], ['SIGINT', 130], ['SIGHUP', 129]] as const) {
      const sb = fresh(snap);
      const total = 4500;
      for (let i = 0; i < total; i++) writeFileSync(join(sb, RECORD_ROOT, 'g-a', `k${i}.md`), '');
      const left = () => readdirSync(join(sb, RECORD_ROOT, 'g-a')).filter((n) => /^k[0-9]+\.md$/.test(n)).length;
      const workFolders = () => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('rec.')).sort();
      const workBefore = workFolders();
      // the work-folder filter's own plant: a rec. folder appears, then the filter is back
      mkdirSync(join(sb, '.contexture/tmp/rec.planted'));
      expect(workFolders()).toContain('rec.planted');
      rmSync(join(sb, '.contexture/tmp/rec.planted'), { recursive: true, force: true });
      expect(workFolders()).toEqual(workBefore);
      // the test takes the namespace lock once the first batch moved, so the sweep waits for it
      // before its next batch and the signal finds it running with work left however long the
      // test takes to send it
      const sweep = launch(CTX, ['unit', 'migrate', '--sweep', 'g-a'], { cwd: sb, input: null, timeout: 180_000 });
      expect(await waitFor(() => left() < total, 120_000, 20), `${sig}: the first batch moved`).toBe(true);
      const release = await takeLock(sb, namespaceLock('unit'));
      expect(left(), `${sig}: the sweep stands between two batches`).toBeGreaterThan(0);
      sweep.signal(sig);
      const r = await sweep.result;
      release();
      const stamp = new RegExp(`^migrate: stopped by a signal; what the sweep moved before the stop lies in the backup stamped ${STAMP}\\n$`).exec(r.stderr)?.[1];
      expect([r.code, r.stdout, stamp === undefined ? r.stderr : 'named'], sig).toEqual([rc, '', 'named']);
      const remaining = left();
      expect(remaining, `${sig}: the sweep stopped before its end`).toBeGreaterThan(0);
      expect(survivors(sb), `${sig}: no child of the sweep survives`).toEqual([]);
      expect(readdirSync(join(sb, BACKUPS, `sweep-${stamp}`, 'unit/root/g-a')).length, `${sig}: the stamp names what was moved`).toBe(total - remaining);
      expect(workFolders(), `${sig}: no work folder left`).toEqual(workBefore);
      const w = await unit(sb, 'record', 'g-a', '--what=after the stop');
      expect(w.code, `${sig}: the unit and namespace locks are free: ${w.stderr}`).toBe(0);
      const again = await exec(CTX, ['unit', 'migrate', '--sweep', 'g-a'], { cwd: sb, timeout: 180_000 });
      expect(again.code).toBe(0);
      expect(left(), `${sig}: a second run sweeps the rest`).toBe(0);
    }
  });




















});
