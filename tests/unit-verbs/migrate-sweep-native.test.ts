import { cpSync, existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, readlinkSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { FALLBACK_ROOT, LEFTOVERS_STAMP, RECORD_ROOT, leaks } from '../support/drawer';
import { fileKey } from '../support/keys';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { createLane, lane, must, plantLegacyUnitData, run, seedUnit, unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord } from './records-inputs';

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
    .map(fileKey)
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
      plantLegacyUnitData(sb);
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

  it('[the-record-r-swp02] the dry run writes nothing and prints exactly what the run does; the run moves the planted content of every unit, the CLOSED one included, and of the top of both roots into the stamped backup, leaves every view byte equal, and a second run moves nothing', async () => {
    const sb = fresh(snap);
    plantLeftovers(sb);
    const roots = () => [tree(join(sb, RECORD_ROOT)), tree(join(sb, FALLBACK_ROOT))];
    const before = roots();
    const nudged: string[] = [];
    const seen = await views(sb, nudged);
    expect(nudged, 'the first listing of the day nudges once, with the counts the dry run closes on').toEqual([NUDGE_10]);
    const measured = dayMark(sb);
    const dry = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toBe([...UNIT_LINES, 'dry run: would move 10 items (23 bytes) and empty 1 folder; nothing written', ''].join('\n'));
    expect(roots(), 'the dry run writes nothing').toEqual(before);
    expect(existsSync(join(sb, BACKUPS))).toBe(false);
    expect(dayMark(sb), 'a dry run leaves the day\'s measure as it was').toBe(measured);
    const swept = await unit(sb, 'migrate', '--sweep', '--all');
    expect([swept.code, swept.stderr]).toEqual([0, '']);
    const lines = swept.stdout.split('\n');
    expect(lines.slice(0, 4)).toEqual(UNIT_LINES);
    const stamp = /^swept: moved 10 items \(23 bytes\) into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+) and emptied 1 folder$/.exec(lines[4] ?? '')?.[1];
    expect(stamp, lines[4]).toBeDefined();
    expect(lines.slice(5)).toEqual(['']);
    expect(swept.stdout.split('\n').filter(leaks)).toEqual([]);
    const backup = join(sb, BACKUPS, `sweep-${stamp}`, 'unit');
    expect(tree(join(backup, 'root'))).toEqual(MOVED_ROOT);
    expect(tree(join(backup, 'fallback'))).toEqual(MOVED_FALLBACK);
    expect(existsSync(join(sb, FALLBACK_ROOT)), 'the emptied deprecated root is dropped').toBe(false);
    expect(existsSync(join(sb, LEFTOVERS_STAMP)), 'the sweep run lets the next listing measure again').toBe(false);
    const after: string[] = [];
    expect(await views(sb, after)).toEqual(seen);
    expect(after, 'the listing after the sweep measures nothing beyond the documents').toEqual([]);
    expect(dayMark(sb)).toMatch(/^\d{4}-\d{2}-\d{2} 0 0\n$/);
    const again = await unit(sb, 'migrate', '--sweep', '--all');
    expect([again.code, again.stdout, again.stderr]).toEqual([0, [...CLEAN_LINES, 'swept: nothing beyond the documents; nothing moved', ''].join('\n'), '']);
    const probe = await unit(sb, 'diagnose', '--leftovers');
    expect(probe.stdout).toMatch(/^ {4}root: \d+ documents in \d+ entries, nothing beyond them\n {4}fallback root: absent \(not made yet\)\n$/m);
  });

});

describe.concurrent('ctx unit migrate --sweep --dry-run on record format 2', () => {
  it('[the-record-r2-sweep-record] names keys beyond declared records and skips reserved areas, writing nothing', async () => {
    const sb = stage('posix', 'record-sweep-dry');
    plantUnitDeclarations(sb);
    await must(unit(sb, 'begin', 'alpha', '--objective=First unit'));
    await must(unit(sb, 'scope', 'begin', 'alpha', 's1', '--objective=Scope one'));
    await must(unit(sb, 'begin', 'beta', '--objective=Second unit'));
    plantUnitRecord(sb, 'alpha/notes', 'stray');
    const before = readFileSync(join(sb, RECORD_ROOT, 'alpha.md'), 'utf8');
    const dry = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toBe(
      [
        'unit alpha: records of no declared container 1 (5 bytes); 0 folders emptied',
        'unit beta: nothing beyond the records',
        'outside the units: nothing beyond the records',
        'dry run: would move 1 item (5 bytes) and empty 0 folders; nothing written',
        '',
      ].join('\n'),
    );
    expect(dry.stdout).not.toContain('_decl');
    expect(dry.stdout).not.toContain('_trace');
    expect(existsSync(join(sb, BACKUPS))).toBe(false);
    expect(readFileSync(join(sb, RECORD_ROOT, 'alpha.md'), 'utf8')).toBe(before);
    expect(readFileSync(join(sb, RECORD_ROOT, 'alpha/notes.md'), 'utf8')).toBe('stray');
    const named = await unit(sb, 'migrate', '--sweep', '--dry-run', 'alpha');
    expect([named.code, named.stderr]).toEqual([0, '']);
    expect(named.stdout).toBe(
      [
        'unit alpha: records of no declared container 1 (5 bytes); 0 folders emptied',
        'dry run: would move 1 item (5 bytes) and empty 0 folders; nothing written',
        '',
      ].join('\n'),
    );
    const clean = await unit(sb, 'migrate', '--sweep', '--dry-run', 'beta');
    expect([clean.code, clean.stderr]).toEqual([0, '']);
    expect(clean.stdout).toBe(
      'unit beta: nothing beyond the records\ndry run: nothing beyond the records; nothing to sweep\n',
    );
    const only = await unit(sb, 'migrate', '--sweep', 'alpha');
    expect([only.code, only.stderr]).toEqual([0, '']);
    expect(only.stdout).toMatch(/^unit alpha: records of no declared container 1 \(5 bytes\); 0 folders emptied\nswept: moved 1 item \(5 bytes\) into the backup stamped [0-9]{8}-[0-9]{6}-[0-9]+ and emptied 0 folders\n$/);
  });
});

describe.concurrent('ctx unit migrate --sweep on record format 2', () => {
  const plantRecordKinds = (sb: string): void => {
    plant(sb, join(RECORD_ROOT, 'alpha/junk.txt'), 'hello');
    plant(sb, join(RECORD_ROOT, 'alpha/oldscratch/a'), 'hi');
    mkdirSync(join(sb, RECORD_ROOT, 'alpha/empty'));
    plant(sb, join(RECORD_ROOT, 'alpha/other/x.md'), '{}');
    plant(sb, join(RECORD_ROOT, 'stray.txt'), 'top');
  };
  const RECORD_LINES = [
    'unit alpha: stray files 1 (5 bytes), folders outside the key shape 1 (2 bytes), empty folders 1 (0 bytes), records of no declared container 1 (2 bytes); 1 folder emptied',
    'unit beta: nothing beyond the records',
    'outside the units: stray files 1 (3 bytes); 0 folders emptied',
  ];

  it('[the-record-r2-sweep-record] the run moves every planted kind into the stamped backup and never a declared record, declaration, or trace, diagnose counts nothing beyond the records after, every record still answers, and --delete removes the same kinds with no backup', async () => {
    const sb = stage('posix', 'record-sweep-write');
    plantUnitDeclarations(sb);
    await must(unit(sb, 'begin', 'alpha', '--objective=First unit'));
    await must(unit(sb, 'scope', 'begin', 'alpha', 's1', '--objective=Scope one'));
    await must(unit(sb, 'begin', 'beta', '--objective=Second unit'));
    plantRecordKinds(sb);
    const root = join(sb, RECORD_ROOT);
    plant(sb, join(RECORD_ROOT, '_trace/alpha/scope/s1/1'), 'old');
    const declarations = readFileSync(join(root, '_decl/unit.md'), 'utf8');
    const unitRecord = readFileSync(join(root, 'alpha.md'), 'utf8');
    const scopeRecord = readFileSync(join(root, 'alpha/scope/s1.md'), 'utf8');
    const probe = await unit(sb, 'diagnose', '--leftovers');
    expect(probe.code).toBe(0);
    expect(probe.stdout).toContain('stray files 2 (8 bytes), folders outside the key shape 1 (2 bytes), empty folders 1 (0 bytes)');
    const before = tree(root);
    const dry = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toBe([...RECORD_LINES, 'dry run: would move 5 items (12 bytes) and empty 1 folder; nothing written', ''].join('\n'));
    expect(tree(root), 'the dry run writes nothing').toEqual(before);
    expect(existsSync(join(sb, BACKUPS))).toBe(false);
    const sweep = await unit(sb, 'migrate', '--sweep', '--all');
    expect([sweep.code, sweep.stderr]).toEqual([0, '']);
    const lines = sweep.stdout.split('\n');
    expect(lines.slice(0, 3)).toEqual(RECORD_LINES);
    const stamp = /^swept: moved 5 items \(12 bytes\) into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+) and emptied 1 folder$/.exec(lines[3] ?? '')?.[1];
    expect(stamp, lines[3]).toBeDefined();
    expect(lines.slice(4)).toEqual(['']);
    expect(tree(join(sb, BACKUPS, `sweep-${stamp}`, 'unit/root'))).toEqual([
      'alpha/', 'alpha/empty/', 'alpha/junk.txt=hello', 'alpha/oldscratch/', 'alpha/oldscratch/a=hi',
      'alpha/other/', 'alpha/other/x.md={}', 'stray.txt=top',
    ]);
    expect(readFileSync(join(root, '_decl/unit.md'), 'utf8'), 'the declaration untouched').toBe(declarations);
    expect(readFileSync(join(root, 'alpha.md'), 'utf8'), 'the unit record untouched').toBe(unitRecord);
    expect(readFileSync(join(root, 'alpha/scope/s1.md'), 'utf8'), 'the scope record untouched').toBe(scopeRecord);
    expect(readFileSync(join(root, '_trace/alpha/scope/s1/1'), 'utf8'), 'the trace untouched').toBe('old');
    const after = await unit(sb, 'diagnose', '--leftovers');
    expect([after.code, after.stderr]).toEqual([0, '']);
    expect(after.stdout).toMatch(/root: \d+ documents in \d+ entries, nothing beyond them/);
    const listed = await unit(sb, 'list');
    expect([listed.code, listed.stdout]).toEqual([0, 'alpha\n  status: active\n  next: the unit > s1\n  objective: First unit\n\nbeta\n  status: active\n  next: no open scope\n  objective: Second unit\nclosed: 0\n']);
    expect((await unit(sb, 'get', 'alpha/scope/s1')).code).toBe(0);
    const again = await unit(sb, 'migrate', '--sweep', '--all');
    expect([again.code, again.stdout, again.stderr]).toEqual([0,
      ['unit alpha: nothing beyond the records', 'unit beta: nothing beyond the records', 'outside the units: nothing beyond the records', 'swept: nothing beyond the records; nothing moved', ''].join('\n'), '']);
    const del = stage('posix', 'record-sweep-delete');
    plantUnitDeclarations(del);
    await must(unit(del, 'begin', 'alpha', '--objective=First unit'));
    await must(unit(del, 'scope', 'begin', 'alpha', 's1', '--objective=Scope one'));
    await must(unit(del, 'begin', 'beta', '--objective=Second unit'));
    plant(del, join(RECORD_ROOT, 'alpha/junk.txt'), 'hello');
    plant(del, join(RECORD_ROOT, 'alpha/other/x.md'), '{}');
    const dryDel = await unit(del, 'migrate', '--sweep', '--delete', '--dry-run', '--all');
    expect([dryDel.code, dryDel.stdout]).toEqual([0,
      ['unit alpha: stray files 1 (5 bytes), records of no declared container 1 (2 bytes); 1 folder emptied', 'unit beta: nothing beyond the records', 'outside the units: nothing beyond the records', 'dry run: would delete 2 items (7 bytes) and empty 1 folder; nothing written', ''].join('\n')]);
    const gone = await unit(del, 'migrate', '--sweep', '--delete', '--all');
    expect([gone.code, gone.stdout, gone.stderr]).toEqual([0,
      ['unit alpha: stray files 1 (5 bytes), records of no declared container 1 (2 bytes); 1 folder emptied', 'unit beta: nothing beyond the records', 'outside the units: nothing beyond the records', 'swept: deleted 2 items (7 bytes) with no backup kept and emptied 1 folder', ''].join('\n'), '']);
    expect(existsSync(join(del, BACKUPS)), 'delete keeps no backup').toBe(false);
    const clean = await unit(del, 'diagnose', '--leftovers');
    expect(clean.stdout).toMatch(/root: \d+ documents in \d+ entries, nothing beyond them/);
    expect((await unit(del, 'get', 'alpha/scope/s1')).code).toBe(0);
  });
});

// the guards and surfaces over a second sandbox record: the state guard before any walk, a key
// segment that is no unit labelled apart, a unit held in both roots refused, a refusal midway
// naming what was swept before it, and a signal stopping the sweep

const STAMP = '([0-9]{8}-[0-9]{6}-[0-9]+)';

beforeAll(async () => {
  await seed(async (sb) => {
    await seedUnit(sb, 'g-a', 'the first unit');
    await must(unit(sb, 'record', 'g-a', '--what=an entry'));
    await seedUnit(sb, 'g-b', 'the second unit, with a lane');
    await must(createLane(sb, 'g-b', 'l1'));
    await seedUnit(sb, 'g-c', 'the third unit');
  }, 'posix', 'migrate-sweep-guards');
});
