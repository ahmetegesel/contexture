import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { CTX } from '../support/ctx';
import { LEFTOVERS_STAMP, RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { ROOT_USER } from '../support/plants';
import { posixOnly } from '../support/posix';
import { ROOT } from '../support/root';
import { lane, laneFlags, run, unit } from '../support/unit';
import { plantUnitDeclarations } from '../unit-verbs/records-inputs';
import { stage } from '../support/stage';

const { describe, it } = posixOnly('modes');

const STORE_ROOT = '.contexture/store';
const NUDGE_TAIL =
  "the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)\n";

const nudge = (items: string, bytes: number): string =>
  `NUDGE: the record's storage holds ${items} (${bytes} bytes) beyond its records; ${NUDGE_TAIL}`;

function plant(sb: string, rel: string, bytes: string | Buffer): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

function drop(sb: string, rel: string): void {
  rmSync(join(sb, rel), { recursive: true, force: true });
}

const store = (sb: string, ...args: string[]) => run(sb, ['store', ...args]);

// one unit record with a scope record beneath it, so a unit folder holds a declared record and
// never reads as an emptied folder of its own
function plantUnit(sb: string, name: string): void {
  plant(sb, `${RECORD_ROOT}/${name}.md`, `status: "active"\nobjective: "${name}"\n`);
  plant(sb, `${RECORD_ROOT}/${name}/scope/s1.md`, `status: "waiting"\nobjective: "Scope ${name}"\n`);
}

async function expectNudge(sb: string, items: string, bytes: number): Promise<void> {
  drop(sb, LEFTOVERS_STAMP);
  const r = await unit(sb, 'list');
  expect([r.code, r.stderr]).toEqual([0, nudge(items, bytes)]);
}

async function expectDiagnose(sb: string, beyond: string): Promise<void> {
  const r = await unit(sb, 'diagnose', '--leftovers');
  expect([r.code, r.stderr]).toEqual([0, '']);
  const line = r.stdout
    .split('\n')
    .map((l) => l.trim())
    .find((l) => l.startsWith('root: ') && l.includes('; beyond them: '));
  expect(line, r.stdout).toBeDefined();
  expect(line).toContain(`; beyond them: ${beyond}`);
}

describe('round five leftovers', () => {
  it.skipIf(ROOT_USER)(
    'the leftovers measure agrees across list, diagnose, and the dry run, store strays list and sweep, and a link, duplicate, and staying folder count right',
    async () => {
      const sb = stage('posix', 'round-five-leftovers');
      plant(sb, `${RECORD_ROOT}/_decl/unit.md`, 'description: unit records\nkey: <unit...>\n');

      // each of the four leftover kinds alone, one kind under one unit, so the dry run names every
      // kind by its own unit while the nudge and diagnose count them all
      for (const name of ['alone-a', 'alone-b', 'alone-c', 'alone-d']) plantUnit(sb, name);
      plant(sb, `${RECORD_ROOT}/alone-a/notes.txt`, '12345');
      mkdirSync(join(sb, RECORD_ROOT, 'alone-b/locked'), { recursive: true });
      plant(sb, `${RECORD_ROOT}/alone-c/bad name.md`, '1234567');
      plant(sb, `${RECORD_ROOT}/alone-d/widget/w-one.md`, 'title: "no container"\n');

      const aloneKinds =
        'stray files 1 (5 bytes), empty folders 1 (0 bytes), keys the key rule refuses 1 (7 bytes), records of no declared container 1 (22 bytes)';
      await expectNudge(sb, '4 items', 34);
      await expectDiagnose(sb, aloneKinds);
      const aloneDry = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
      expect([aloneDry.code, aloneDry.stderr]).toEqual([0, '']);
      const aloneLines = aloneDry.stdout.split('\n');
      for (const line of [
        'unit alone-a: stray files 1 (5 bytes); 0 folders emptied',
        'unit alone-b: empty folders 1 (0 bytes); 0 folders emptied',
        'unit alone-c: keys the key rule refuses 1 (7 bytes); 0 folders emptied',
        'unit alone-d: records of no declared container 1 (22 bytes); 1 folder emptied',
      ])
        expect(aloneLines).toContain(line);
      expect(aloneDry.stdout).toContain(
        'outside the units: nothing beyond the records\ndry run: would move 4 items (34 bytes) and empty 1 folder; nothing written\n',
      );

      // the four kinds together under one unit: all three commands name the same four kinds and
      // the same count
      for (const name of ['alone-a', 'alone-b', 'alone-c', 'alone-d']) {
        drop(sb, `${RECORD_ROOT}/${name}.md`);
        drop(sb, `${RECORD_ROOT}/${name}`);
      }
      plantUnit(sb, 'garden');
      plant(sb, `${RECORD_ROOT}/garden/notes.txt`, '12345');
      mkdirSync(join(sb, RECORD_ROOT, 'garden/locked'), { recursive: true });
      plant(sb, `${RECORD_ROOT}/garden/bad name.md`, '1234567');
      plant(sb, `${RECORD_ROOT}/garden/widget/w-one.md`, 'title: "no container"\n');

      await expectNudge(sb, '4 items', 34);
      await expectDiagnose(sb, aloneKinds);
      const gardenKinds =
        'stray files 1 (5 bytes), empty folders 1 (0 bytes), keys the key rule refuses 1 (7 bytes), records of no declared container 1 (22 bytes)';
      const dry = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
      expect([dry.code, dry.stderr]).toEqual([0, '']);
      expect(dry.stdout).toBe(
        `unit garden: ${gardenKinds}; 1 folder emptied\n` +
          'outside the units: nothing beyond the records\n' +
          'dry run: would move 4 items (34 bytes) and empty 1 folder; nothing written\n',
      );

      // a unit named twice is counted once
      const twice = await unit(sb, 'migrate', '--sweep', '--dry-run', 'garden', 'garden');
      expect([twice.code, twice.stderr]).toEqual([0, '']);
      expect(twice.stdout).toBe(
        `unit garden: ${gardenKinds}; 1 folder emptied\n` +
          'dry run: would move 4 items (34 bytes) and empty 1 folder; nothing written\n',
      );

      // a folder that stays because a child cannot be read is not counted emptied
      drop(sb, `${RECORD_ROOT}/garden/notes.txt`);
      drop(sb, `${RECORD_ROOT}/garden/bad name.md`);
      drop(sb, `${RECORD_ROOT}/garden/locked`);
      mkdirSync(join(sb, RECORD_ROOT, 'garden/widget/shut'), { recursive: true });
      mkdirSync(join(sb, RECORD_ROOT, 'garden/locked'), { recursive: true });
      chmodSync(join(sb, RECORD_ROOT, 'garden/widget/shut'), 0o000);
      chmodSync(join(sb, RECORD_ROOT, 'garden/locked'), 0o000);
      let stays;
      try {
        stays = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
      } finally {
        chmodSync(join(sb, RECORD_ROOT, 'garden/widget/shut'), 0o755);
        chmodSync(join(sb, RECORD_ROOT, 'garden/locked'), 0o755);
      }
      expect([stays.code, stays.stderr]).toEqual([0, '']);
      expect(stays.stdout).toBe(
        'unit garden: records of no declared container 1 (22 bytes); 0 folders emptied, leaving 2 unreadable folders untouched (their rights need fixing)\n' +
          'outside the units: nothing beyond the records\n' +
          'dry run: would move 1 item (22 bytes) and empty 0 folders, leaving 2 unreadable folders untouched (their rights need fixing); nothing written\n',
      );
      drop(sb, `${RECORD_ROOT}/garden/widget`);

      // a link at a key path names the path and stops only its own unit under --all: the other
      // unit's line still prints
      plant(sb, `${RECORD_ROOT}/zulu.md`, 'status: "active"\nobjective: "Zulu"\n');
      plant(sb, `${RECORD_ROOT}/zulu/widget/w-zulu.md`, '12345');
      symlinkSync('../garden.md', join(sb, RECORD_ROOT, 'garden/linkfile.md'));
      const link = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
      expect(link.code).toBe(2);
      expect(link.stderr).toContain(
        "unit.sweep: error: unit 'garden': an entry the sweep would take is, or holds, a symbolic link at a document's key path 'garden/linkfile.md', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first) (ERR_STORAGE_WRITE)\n",
      );
      expect(link.stdout).toContain('unit zulu: records of no declared container 1 (5 bytes); 2 folders emptied\n');
      expect(link.stdout).not.toContain('unit garden:');
      expect(existsSync(join(sb, '.contexture/backups'))).toBe(false);
      drop(sb, `${RECORD_ROOT}/garden/linkfile.md`);
      drop(sb, `${RECORD_ROOT}/zulu.md`);
      drop(sb, `${RECORD_ROOT}/zulu`);

      // the store: good records answer beside a declared container's stray by key, the leftovers
      // check names the undeclared container's record and the stray and the sweep takes both,
      // never touching a declaration, a trace, or a removal record
      const legacyDeclaration = 'description: the items container\nminting: given\nfields: what: required line\n';
      const declarationRecord =
        'module: "store"\nparent: ""\nname: "items"\ndescription: "the items container"\nminting: "given"\nfields: "what: required line"\n_born: "2026-12-26T09:00:00.000000Z"\n_changed: "2026-12-26T09:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n';
      const recordA = 'what: "a"\n';
      const recordB = 'what: "b"\n';
      const stray = 'stray\n';
      const ghost = 'title: "no container"\n';
      const trace =
        'record: "store#items/a"\npart: "what"\nchanged: "changed"\nbefore: "a"\nafter: "b"\n_born: "2026-12-26T09:00:00.000000Z"\n_changed: "2026-12-26T09:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n';
      const removal = 'removed: "true"\nwhy: "kept"\nat: "2026-12-26T09:00:00.000000Z"\n';
      plant(sb, `${STORE_ROOT}/containers/items`, legacyDeclaration);
      plant(sb, `${STORE_ROOT}/_decl/items`, declarationRecord);
      plant(sb, `${STORE_ROOT}/items/a`, recordA);
      plant(sb, `${STORE_ROOT}/items/b`, recordB);
      plant(sb, `${STORE_ROOT}/items/stray.txt.bak`, stray);
      plant(sb, `${STORE_ROOT}/ghosts/g1`, ghost);
      plant(sb, `${STORE_ROOT}/_trace/items/a/1`, trace);
      plant(sb, `${STORE_ROOT}/_trace/items/a/removed`, removal);

      const listed = await store(sb, 'list', 'items');
      expect([listed.code, listed.stderr]).toEqual([0, '']);
      expect(listed.stdout).toBe(
        'a | what: a\nb | what: b\nitems/stray.txt.bak: not a record: the record is malformed at line 1\n',
      );
      const checked = await store(sb, 'check', 'items');
      expect([checked.code, checked.stderr]).toEqual([1, '']);
      expect(checked.stdout).toBe('items/stray.txt.bak: not a record: the record is malformed at line 1\n');

      const probe = await store(sb, 'check', '--leftovers');
      expect([probe.code, probe.stderr]).toEqual([1, '']);
      expect(probe.stdout).toBe(
        'root: records of no declared container: 1 (22 bytes)\nroot: stray files under a declared container: 1 (6 bytes)\n',
      );
      const swept = await store(sb, 'check', '--leftovers', '--sweep');
      expect([swept.code, swept.stderr]).toEqual([0, '']);
      const stamp = /^swept: moved 2 items \(28 bytes\) into the backup stamped (\d{8}-\d{6}-\d+) and emptied 0 folders$/m.exec(
        swept.stdout,
      )?.[1];
      expect(stamp, swept.stdout).toBeDefined();
      expect(swept.stdout).toBe(
        'root: records of no declared container: 1 (22 bytes)\nroot: stray files under a declared container: 1 (6 bytes)\n' +
          `swept: moved 2 items (28 bytes) into the backup stamped ${stamp} and emptied 0 folders\n`,
      );
      const backup = join(sb, `.contexture/backups/sweep-${stamp}/store/root`);
      expect(readFileSync(join(backup, 'ghosts/g1'), 'utf8')).toBe(ghost);
      expect(readFileSync(join(backup, 'items/stray.txt.bak'), 'utf8')).toBe(stray);
      expect(existsSync(join(sb, `${STORE_ROOT}/ghosts`))).toBe(false);
      for (const [rel, bytes] of [
        [`${STORE_ROOT}/containers/items`, legacyDeclaration],
        [`${STORE_ROOT}/_decl/items`, declarationRecord],
        [`${STORE_ROOT}/items/a`, recordA],
        [`${STORE_ROOT}/items/b`, recordB],
        [`${STORE_ROOT}/_trace/items/a/1`, trace],
        [`${STORE_ROOT}/_trace/items/a/removed`, removal],
      ] as const)
        expect(readFileSync(join(sb, rel), 'utf8'), rel).toBe(bytes);

      const again = await store(sb, 'check', '--leftovers', '--sweep');
      expect([again.code, again.stderr]).toEqual([0, '']);
      expect(again.stdout).toBe('swept: nothing beyond the records; nothing moved\n');
      const help = await store(sb, 'help', 'check');
      expect([help.code, help.stderr]).toEqual([0, '']);
      expect(help.stdout).toContain('beyond its records');
      expect(help.stdout).toContain('records of no declared container');
      expect(help.stdout).toContain('stray files under a declared container');
      expect(help.stdout).toContain('swept: nothing beyond the records; nothing moved');
      expect(help.stdout).not.toContain('beyond the documents');
    },
  );
});

describe('round five lanes', () => {
  it.skipIf(ROOT_USER)(
    'an unwritten lane report refuses, an empty journal says so, JSON carries the lane parts, and an open wait names its lane',
    async () => {
      const sb = stage('posix', 'round-five-lanes');
      plantUnitDeclarations(sb);
      const ok = async (r: Promise<Awaited<ReturnType<typeof run>>>): Promise<string> => {
        const done = await r;
        expect([done.code, done.stderr]).toEqual([0, '']);
        return done.stdout;
      };
      await ok(unit(sb, 'begin', 'garden', '--objective=Water the garden'));
      await ok(unit(sb, 'scope', 'begin', 'garden', 'wire', '--objective=Wire the sensor'));
      const flags = laneFlags(['--report=RESULT :: what it carries']);
      const delegated = await unit(sb, 'lane', 'delegate', 'garden', 'silent-lane', ...flags);
      expect([delegated.code, delegated.stderr]).toEqual([0, '']);
      expect(delegated.stdout).toContain('delegated lane silent-lane, part of wire');
      expect(delegated.stdout).toContain('a wait now stands: w1 on lane silent-lane, about wire');

      // a report never written refuses rc 1 with the named report miss at its address, by the old
      // path, in the machine form, through both lane views, and in history
      const miss =
        'refused: get: lane report unit#garden/lane/silent-lane/report is not written yet; write it (ctx unit lane report garden silent-lane)\n';
      for (const call of [
        () => unit(sb, 'get', 'unit#garden/lane/silent-lane/report'),
        () => unit(sb, 'get', 'unit#garden/lane/silent-lane/report', '--json'),
        () => unit(sb, 'get', 'garden/lane/silent-lane/report'),
        () => lane(sb, 'show', 'garden', 'silent-lane', 'report'),
        () => lane(sb, 'show', 'garden', 'silent-lane', 'report', '--json'),
        () => lane(sb, 'report', 'garden', 'silent-lane'),
        () => lane(sb, 'report', 'garden', 'silent-lane', '--json'),
      ]) {
        const r = await call();
        expect([r.code, r.stdout, r.stderr]).toEqual([1, '', miss]);
      }
      const history = await unit(sb, 'history', 'unit#garden/lane/silent-lane/report');
      expect([history.code, history.stdout, history.stderr]).toEqual([
        1,
        '',
        'refused: history: lane report unit#garden/lane/silent-lane/report is not written yet; write it (ctx unit lane report garden silent-lane)\n',
      ]);

      // a lane journal with no entries answers one line and JSON entries empty
      expect(await ok(lane(sb, 'show', 'garden', 'silent-lane', 'journal'))).toBe(
        'unit#garden/lane/silent-lane/journal: no journal entries yet\n',
      );
      expect(await ok(unit(sb, 'get', 'unit#garden/lane/silent-lane/journal', '--json'))).toBe(
        '{"address":"unit#garden/lane/silent-lane/journal","container":"journal","name":"silent-lane","entries":[]}\n',
      );

      // a report section and a journal entry: journal JSON carries its entries in stored field
      // order and report section JSON is the section alone
      const report = await run(sb, ['unit', 'lane', 'report', 'garden', 'silent-lane'], {
        input: 'RESULT :: 3.3 V supply\nLEFT_ON_DISK :: none\n',
      });
      expect([report.code, report.stderr]).toEqual([0, '']);
      expect(await ok(lane(sb, 'record', 'garden', 'silent-lane', '--what=Read page one', '--slug=first-read'))).toBe(
        'recorded lane silent-lane journal entry first-read\n' +
          '  journal address: unit#garden/lane/silent-lane/journal/first-read\n' +
          'next: carry on\n',
      );
      const journalRaw = await ok(unit(sb, 'get', 'unit#garden/lane/silent-lane/journal', '--json'));
      const journal = JSON.parse(journalRaw) as {
        address: string;
        container: string;
        name: string;
        entries: Record<string, string>[];
      };
      expect(Object.keys(journal)).toEqual(['address', 'container', 'name', 'entries']);
      expect([journal.address, journal.container, journal.name]).toEqual([
        'unit#garden/lane/silent-lane/journal',
        'journal',
        'silent-lane',
      ]);
      expect(journal.entries).toHaveLength(1);
      expect(Object.keys(journal.entries[0] ?? {})).toEqual([
        'address',
        'container',
        'name',
        'what',
        'date',
        '_born',
        '_changed',
        '_change',
        '_version',
      ]);
      expect(journal.entries[0]).toMatchObject({
        address: 'unit#garden/lane/silent-lane/journal/first-read',
        container: 'journal',
        name: 'first-read',
        what: 'Read page one',
        _change: 'not_said',
        _version: '1',
      });
      expect(journal.entries[0]?.date).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      expect(await ok(unit(sb, 'get', 'unit#garden/lane/silent-lane/report/RESULT', '--json'))).toBe(
        '{"address":"unit#garden/lane/silent-lane/report/RESULT","container":"lane","name":"RESULT","text":"3.3 V supply"}\n',
      );

      // a wait on the lane names it in the unit load and in the lane's own load, under OPEN WAITS
      // after HANDED FROM
      const wait = await ok(
        unit(sb, 'wait', 'on', 'garden', '--on=lane', '--for=Never reports', '--about=wire', '--child=silent-lane'),
      );
      expect(wait).toContain('waiting w2 on lane, for Never reports');
      const loaded = await ok(unit(sb, 'load', 'garden'));
      expect(loaded).toContain('OPEN WAITS\n  w2 on lane silent-lane, for Never reports (about wire)\n');
      const laneLoaded = await ok(unit(sb, 'load', 'garden', '--lane=silent-lane'));
      expect(laneLoaded).toContain(
        'HANDED FROM wire: Wire the sensor\nOPEN WAITS\n  w2 on lane silent-lane, for Never reports (about wire)\n',
      );
    },
  );
});

describe('round five history and events', () => {
  it.skipIf(ROOT_USER)(
    'history before, store and declaration history, UTC marks, events, status acts, lane parts, reopened outcome, closed refers, and joined arrival read as they stood',
    async () => {
      const sb = stage('posix', 'round-five-history');
      plantUnitDeclarations(sb);
      const ok = async (r: Promise<Awaited<ReturnType<typeof run>>>): Promise<string> => {
        const done = await r;
        expect([done.code, done.stderr]).toEqual([0, '']);
        return done.stdout;
      };
      const UTC_LINE = /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC /;
      const everyLineMarked = (out: string): void => {
        const lines = out.split('\n').slice(1).filter((line) => line !== '');
        expect(lines.length, out).toBeGreaterThan(0);
        for (const line of lines) expect(line, out).toMatch(UTC_LINE);
      };

      // planted setup: a unit with two scopes, a note, two waits, and findings; a closed unit with
      // a referred scope; and one store declaration and record with valid mechanical fields
      plant(sb, `${RECORD_ROOT}/garden.md`, 'title: "garden"\nobjective: "Water the garden"\nstatus: "active"\n');
      plant(
        sb,
        `${RECORD_ROOT}/garden/scope/wire.md`,
        'objective: "Wire the sensor"\nstatus: "in_hand"\npart_of: "unit#garden"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/scope/winter.md`,
        'objective: "Winter work"\nstatus: "waiting"\npart_of: "unit#garden"\n',
      );
      plant(sb, `${RECORD_ROOT}/garden/note/n1.md`, 'text: "A note for digests"\nstatus: "in_front"\n');
      plant(sb, `${RECORD_ROOT}/garden/wait/w1.md`, 'on: "human"\nfor: "the ruling"\nabout: "wire"\nstatus: "open"\n');
      plant(
        sb,
        `${RECORD_ROOT}/garden/wait/w2.md`,
        'on: "human"\nfor: "the colour ruling"\nabout: "wire"\nstatus: "open"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/finding/READ_RATE.md`,
        'statement: "Readings every five minutes"\nstatus: "stands"\nsettled_in: "wire"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/finding/SENSOR_MODEL.md`,
        'statement: "The sensor model is fixed"\nstatus: "stands"\nsaid_by: "human"\nsettled_in: "wire"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/gone.md`,
        'title: "gone"\nobjective: "A unit that closes"\nstatus: "closed"\noutcome: "nothing was needed"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/closedu.md`,
        'title: "closedu"\nobjective: "Closed unit"\nstatus: "closed"\noutcome: "done"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/closedu/scope/first.md`,
        'objective: "First scope"\nstatus: "concluded"\npart_of: "unit#closedu"\n',
      );
      plant(
        sb,
        `${RECORD_ROOT}/closedu/finding/F.md`,
        'statement: "Refers to first"\nstatus: "stands"\nref: "unit#closedu/scope/first"\n',
      );
      const BORN = '2026-12-20T09:00:00.000001Z';
      plant(
        sb,
        `${STORE_ROOT}/_decl/memo`,
        'module: "store"\nparent: ""\nname: "memo"\ndescription: "Short memos"\nminting: "given"\nfields: "title: optional line"\nfields: "body: optional line"\nremove: "never"\n' +
          `_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
      );
      plant(
        sb,
        `${STORE_ROOT}/memo/m2`,
        'title: "First title"\nbody: "First body"\n' +
          `_born: "${BORN}"\n_changed: "${BORN}"\n_change: "not_said"\n_version: "1"\n`,
      );

      // updates on parts that stood empty: each history says before: none for that part, and
      // refs shows its own old value rather than another part's text
      await ok(
        unit(sb, 'scope', 'update', 'garden', 'wire', '--part=description', '--set=Wire two sensors', '--changed=first'),
      );
      await ok(unit(sb, 'scope', 'update', 'garden', 'wire', '--part=refs', '--set=unit#garden', '--changed=a'));
      await ok(
        unit(sb, 'scope', 'update', 'garden', 'wire', '--part=refs', '--set=unit#garden/finding/READ_RATE', '--changed=b'),
      );
      const scopeHistory = await ok(unit(sb, 'history', 'unit#garden/scope/wire'));
      expect(scopeHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part description, changed: first; before: none$/m,
      );
      expect(scopeHistory).toMatch(/^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part refs, changed: a; before: none$/m);
      expect(scopeHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part refs, changed: b; before: unit#garden$/m,
      );
      expect(scopeHistory).not.toContain('before: Wire the sensor');
      everyLineMarked(scopeHistory);

      await ok(
        unit(sb, 'finding', 'update', 'garden', 'READ_RATE', '--part=details', '--set=Deep detail', '--changed=first'),
      );
      await ok(
        unit(sb, 'finding', 'update', 'garden', 'READ_RATE', '--part=ruled_out', '--set=Readings on demand', '--changed=first'),
      );
      await ok(unit(sb, 'finding', 'update', 'garden', 'READ_RATE', '--part=digests', '--set=n1', '--changed=first'));
      const findingHistory = await ok(unit(sb, 'history', 'unit#garden/finding/READ_RATE'));
      expect(findingHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part details, changed: first; before: none$/m,
      );
      expect(findingHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part ruled_out, changed: first; before: none$/m,
      );
      expect(findingHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part digests, changed: first; before: none$/m,
      );
      expect(findingHistory).not.toContain('before: Readings every five minutes');
      everyLineMarked(findingHistory);

      await ok(unit(sb, 'update', 'garden', '--part=repos', '--set=repo-a', '--changed=first'));
      const unitHistory = await ok(unit(sb, 'history', 'unit#garden'));
      expect(unitHistory).toMatch(/^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part repos, changed: first; before: none$/m);
      expect(unitHistory).not.toContain('before: Water the garden');
      everyLineMarked(unitHistory);

      // a store declaration answers no traces before its change and its field line after it;
      // a store record's history names each changed field and its own old value
      expect(await ok(unit(sb, 'history', 'store#containers/memo'))).toBe(
        'history of store#containers/memo\n  no traces\n',
      );
      await ok(run(sb, ['store', 'set', 'memo/m2', '--title=Second title', '--body=Second body']));
      await ok(run(sb, ['store', 'set', 'containers/memo', '--description=Short memos, better']));
      const storeHistory = await ok(unit(sb, 'history', 'store#memo/m2'));
      expect(storeHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part title, not said; before: First title$/m,
      );
      expect(storeHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part body, not said; before: First body$/m,
      );
      everyLineMarked(storeHistory);
      const declarationHistory = await ok(unit(sb, 'history', 'store#containers/memo'));
      expect(declarationHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part description, not said; before: Short memos$/m,
      );
      everyLineMarked(declarationHistory);

      // a scope dropped and reopened reads dropped then reopened in the events, never as an update
      await ok(unit(sb, 'scope', 'drop', 'garden', 'winter', '--why=nowhere'));
      await ok(unit(sb, 'scope', 'reopen', 'garden', 'winter', '--changed=back'));
      const events = await ok(unit(sb, 'events', 'garden'));
      expect(events).toContain('scope winter dropped: nowhere\n');
      expect(events).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC reopened unit#garden\/scope\/winter, changed: back$/m,
      );
      expect(events).not.toContain('updated unit#garden/scope/winter, part status');
      everyLineMarked(events);

      // a wait let go and a finding withdrawn show the act and why in history, not not said
      await ok(unit(sb, 'wait', 'let-go', 'garden', 'w1', '--why=no budget'));
      const waitHistory = await ok(unit(sb, 'history', 'unit#garden/wait/w1'));
      expect(waitHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part status, let go: no budget; before: open$/m,
      );
      everyLineMarked(waitHistory);
      await ok(unit(sb, 'finding', 'withdraw', 'garden', 'SENSOR_MODEL', '--why=wrong material'));
      const withdrawnHistory = await ok(unit(sb, 'history', 'unit#garden/finding/SENSOR_MODEL'));
      expect(withdrawnHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part status, withdrawn: wrong material; before: stands$/m,
      );
      everyLineMarked(withdrawnHistory);

      // a reopened active unit's get omits its old outcome
      await ok(unit(sb, 'reopen', 'gone', '--changed=back'));
      const goneGet = await ok(unit(sb, 'get', 'unit#gone'));
      expect(goneGet).toBe('unit#gone: A unit that closes\n  title: gone\n  status: active\n');
      expect(goneGet).not.toContain('outcome');

      // refers on a closed unit without --all notes that closed units were left out
      const refers = await unit(sb, 'refers', 'unit#closedu/scope/first');
      expect([refers.code, refers.stdout, refers.stderr]).toEqual([
        1,
        '',
        'refused: refers: nothing refers to unit#closedu/scope/first; closed units were left out (add --all); check the address or read it whole (ctx unit get unit#closedu/scope/first)\n',
      ]);

      // a joined wait arrived plus finding settle says next: carry on and no settle hint
      const joined = await ok(
        unit(
          sb,
          'wait',
          'arrived',
          'garden',
          'w2',
          '--what=blue',
          '+',
          'finding',
          'settle',
          'garden',
          'COLOUR',
          '--statement=City blue',
          '--reason=the human said so',
          '--in=wire',
        ),
      );
      expect(joined).toContain(
        'arrived on w2 (on human): blue\n  closed for every scope it was about: wire\n  read at unit#garden/finding/COLOUR\nnext: carry on\nsettled COLOUR: City blue\n',
      );
      expect(joined).toContain(
        'next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n2 acts landed as one write\n',
      );
      expect(joined).not.toContain('if what came rules something, settle it');

      // a lane's brief and report section histories show their part alone, and its return lands as
      // a load arrival whose time is marked UTC
      await ok(
        unit(
          sb,
          'lane',
          'delegate',
          'garden',
          'l1',
          ...laneFlags(['--goal=Old goal', '--report=RESULT :: what it carries']),
        ),
      );
      await ok(
        unit(
          sb,
          'lane',
          'delegate',
          'garden',
          'l1',
          '--replace',
          ...laneFlags(['--goal=New goal', '--report=RESULT :: what it carries']),
        ),
      );
      await ok(run(sb, ['unit', 'lane', 'report', 'garden', 'l1'], { input: 'RESULT :: 3.3 V supply\nLEFT_ON_DISK :: none\n' }));
      const briefHistory = await ok(unit(sb, 'history', 'unit#garden/lane/l1/brief'));
      expect(briefHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part brief, not said; before: goal: Old goal branch: /m,
      );
      expect(briefHistory).not.toContain('handed_from');
      everyLineMarked(briefHistory);
      const sectionHistory = await ok(unit(sb, 'history', 'unit#garden/lane/l1/report/RESULT'));
      expect(sectionHistory).toMatch(
        /^ {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC part report\/RESULT, not said; before: none$/m,
      );
      expect(sectionHistory).not.toContain('goal:');
      everyLineMarked(sectionHistory);
      const loaded = await ok(unit(sb, 'load', 'garden'));
      expect(loaded).toMatch(
        /^ {2}wire: lane return on w\d+ \(on lane l1\), \d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC: the report of lane l1 \(RESULT, LEFT_ON_DISK\)$/m,
      );
      expect(loaded).toContain('    read at ~/lane/l1/report\n');
    },
  );
});

describe('round five updates', () => {
  it.skipIf(ROOT_USER)(
    'equal updates land nothing, refs never duplicate, set-only parts name --set alone, rings refuse, and check and load name a ring',
    async () => {
      const sb = stage('posix', 'round-five-updates');
      plantUnitDeclarations(sb);
      const mechanical = (born: string): string =>
        `_born: "${born}"\n_changed: "${born}"\n_change: "not_said"\n_version: "1"\n`;
      const recordPath = (key: string): string => join(sb, RECORD_ROOT, `${key}.md`);

      // planted state: one unit with three scopes (wire with calibrate its part, and winter waiting),
      // a finding with two references, a wait, and three notes; every record carries its mechanical
      // fields at version 1 with _change not_said, so an equal write would show a trace or a move
      plant(
        sb,
        `${RECORD_ROOT}/garden.md`,
        `title: "garden"\nobjective: "Water the garden"\nstatus: "active"\n${mechanical('2026-12-25T09:00:00.000001Z')}`,
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/scope/wire.md`,
        `objective: "Wire the sensor"\nstatus: "in_hand"\npart_of: "unit#garden"\n${mechanical('2026-12-25T09:01:00.000001Z')}`,
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/scope/calibrate.md`,
        `objective: "Calibrate both sensors"\nstatus: "in_hand"\npart_of: "unit#garden/scope/wire"\n${mechanical('2026-12-25T09:03:00.000001Z')}`,
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/scope/winter.md`,
        `objective: "Winter work"\nstatus: "waiting"\npart_of: "unit#garden"\n${mechanical('2026-12-25T09:02:00.000001Z')}`,
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/finding/F.md`,
        'statement: "A fact"\nreason: "because"\nsettled_in: "unit#garden/scope/wire"\nstatus: "stands"\n' +
          'ref: "unit#garden/note/n1"\nref: "unit#garden/note/n2"\n' +
          mechanical('2026-12-25T09:04:00.000001Z'),
      );
      plant(
        sb,
        `${RECORD_ROOT}/garden/wait/w1.md`,
        `on: "human"\nfor: "the ruling"\nabout: "unit#garden/scope/wire"\nstatus: "open"\n${mechanical('2026-12-25T09:05:00.000001Z')}`,
      );
      for (const [id, text, born] of [
        ['n1', 'one', '2026-12-25T09:06:00.000001Z'],
        ['n2', 'two', '2026-12-25T09:07:00.000001Z'],
        ['n3', 'three', '2026-12-25T09:08:00.000001Z'],
      ] as const)
        plant(
          sb,
          `${RECORD_ROOT}/garden/note/${id}.md`,
          `text: "${text}"\nabout: "unit#garden/scope/wire"\nstatus: "in_front"\n${mechanical(born)}`,
        );

      const traceRoot = join(sb, RECORD_ROOT, '_trace');
      const unchanged = async (args: string[], key: string, expected: string): Promise<void> => {
        const file = recordPath(key);
        const bytes = readFileSync(file, 'utf8');
        const r = await unit(sb, ...args);
        expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
        expect(
          r.stdout
            .split('\n')
            .filter((line) => !line.startsWith('  what refers to it: ')),
          args.join(' '),
        ).toEqual(expected.split('\n'));
        expect(readFileSync(file, 'utf8'), args.join(' ')).toBe(bytes);
      };

      // equal updates answer unchanged with no trace and no moved mark for all five kinds in their
      // applicable set, add, and replace forms; a referrer line, when any, is not part of the shape
      await unchanged(
        ['update', 'garden', '--part=objective', '--set=Water the garden', '--changed=same'],
        'garden',
        'unchanged unit#garden, part objective: nothing changes\n  before: Water the garden\n  now: Water the garden\nnext: carry on\n',
      );
      await unchanged(
        ['update', 'garden', '--part=objective', '--replace=Water the garden', '--with=Water the garden', '--changed=same'],
        'garden',
        'unchanged unit#garden, part objective: nothing changes\n  before: Water the garden\n  now: Water the garden\nnext: carry on\n',
      );
      await unchanged(
        ['scope', 'update', 'garden', 'wire', '--part=objective', '--set=Wire the sensor', '--changed=same'],
        'garden/scope/wire',
        'unchanged unit#garden/scope/wire, part objective: nothing changes\n  before: Wire the sensor\n  now: Wire the sensor\nnext: carry on\n',
      );
      await unchanged(
        ['scope', 'update', 'garden', 'wire', '--part=objective', '--replace=Wire the sensor', '--with=Wire the sensor', '--wrong=same'],
        'garden/scope/wire',
        'unchanged unit#garden/scope/wire, part objective: nothing changes\n  before: Wire the sensor\n  now: Wire the sensor\nnext: carry on\n',
      );
      await unchanged(
        ['finding', 'update', 'garden', 'F', '--part=statement', '--set=A fact', '--changed=same'],
        'garden/finding/F',
        'unchanged unit#garden/finding/F, part statement: nothing changes\n  before: A fact\n  now: A fact\nnext: carry on\n',
      );
      await unchanged(
        ['finding', 'update', 'garden', 'F', '--part=statement', '--replace=A fact', '--with=A fact', '--changed=same'],
        'garden/finding/F',
        'unchanged unit#garden/finding/F, part statement: nothing changes\n  before: A fact\n  now: A fact\nnext: carry on\n',
      );
      await unchanged(
        ['finding', 'update', 'garden', 'F', '--part=refs', '--add=unit#garden/note/n1', '--changed=same'],
        'garden/finding/F',
        'unchanged unit#garden/finding/F, part refs: nothing changes\n  before: unit#garden/note/n1, unit#garden/note/n2\n  now: unit#garden/note/n1, unit#garden/note/n2\nnext: carry on\n',
      );
      await unchanged(
        [
          'finding',
          'update',
          'garden',
          'F',
          '--part=refs',
          '--replace=unit#garden/note/n1',
          '--with=unit#garden/note/n1',
          '--changed=same',
        ],
        'garden/finding/F',
        'unchanged unit#garden/finding/F, part refs: nothing changes\n  before: unit#garden/note/n1, unit#garden/note/n2\n  now: unit#garden/note/n1, unit#garden/note/n2\nnext: carry on\n',
      );
      await unchanged(
        ['wait', 'update', 'garden', 'w1', '--part=for', '--set=the ruling', '--changed=same'],
        'garden/wait/w1',
        'unchanged unit#garden/wait/w1, part for: nothing changes\n  before: the ruling\n  now: the ruling\nnext: carry on\n',
      );
      await unchanged(
        ['wait', 'update', 'garden', 'w1', '--part=for', '--replace=the ruling', '--with=the ruling', '--changed=same'],
        'garden/wait/w1',
        'unchanged unit#garden/wait/w1, part for: nothing changes\n  before: the ruling\n  now: the ruling\nnext: carry on\n',
      );
      await unchanged(
        ['note', 'update', 'garden', 'n3', '--part=about', '--set=wire', '--wrong=same'],
        'garden/note/n3',
        'unchanged unit#garden/note/n3, part about: nothing changes\n  before: wire\n  now: wire\nnext: carry on\n',
      );
      expect(existsSync(traceRoot)).toBe(false);

      // set-only parts refuse add and replace rc 1 naming --set alone, for every part and both forms
      const setOnly: Array<[string[], string]> = [
        [
          ['update', 'garden', '--part=repos', '--add=x', '--changed=why'],
          'refused: update: repos takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['update', 'garden', '--part=repos', '--replace=a', '--with=b', '--changed=why'],
          'refused: update: repos takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['update', 'garden', '--part=part_of', '--add=x', '--changed=why'],
          'refused: update: part_of takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['update', 'garden', '--part=part_of', '--replace=a', '--with=b', '--changed=why'],
          'refused: update: part_of takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['update', 'garden', '--part=ref_units', '--add=x', '--changed=why'],
          'refused: update: ref_units takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['update', 'garden', '--part=ref_units', '--replace=a', '--with=b', '--changed=why'],
          'refused: update: ref_units takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['scope', 'update', 'garden', 'wire', '--part=part_of', '--add=x', '--changed=why'],
          'refused: scope update: part_of takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['scope', 'update', 'garden', 'wire', '--part=part_of', '--replace=a', '--with=b', '--changed=why'],
          'refused: scope update: part_of takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['finding', 'update', 'garden', 'F', '--part=digests', '--add=x', '--changed=why'],
          'refused: finding update: digests takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['finding', 'update', 'garden', 'F', '--part=digests', '--replace=a', '--with=b', '--changed=why'],
          'refused: finding update: digests takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['wait', 'update', 'garden', 'w1', '--part=about', '--add=x', '--changed=why'],
          'refused: wait update: about takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['wait', 'update', 'garden', 'w1', '--part=about', '--replace=a', '--with=b', '--changed=why'],
          'refused: wait update: about takes --set alone; give one part and one form (--set) with --changed or --wrong',
        ],
        [
          ['note', 'update', 'garden', 'n3', '--part=about', '--add=x', '--changed=why'],
          'refused: note update: about takes --set alone; give --part=about with --set and --changed or --wrong',
        ],
        [
          ['note', 'update', 'garden', 'n3', '--part=about', '--replace=a', '--with=b', '--changed=why'],
          'refused: note update: about takes --set alone; give --part=about with --set and --changed or --wrong',
        ],
      ];
      for (const [args, err] of setOnly) {
        const r = await unit(sb, ...args);
        expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', `${err}\n`]);
      }

      // the four ring writes refuse rc 1 naming the ring
      const rings: Array<[string[], string]> = [
        [
          ['scope', 'update', 'garden', 'wire', '--part=part_of', '--set=wire', '--changed=ring'],
          'refused: scope update: part_of would form a ring: wire > wire; give another parent or none (--set=<scope>|none)',
        ],
        [
          ['scope', 'update', 'garden', 'wire', '--part=part_of', '--set=calibrate', '--changed=ring'],
          'refused: scope update: part_of would form a ring: wire > calibrate > wire; give another parent or none (--set=<scope>|none)',
        ],
        [
          ['update', 'garden', '--part=ref_units', '--set=unit#garden', '--changed=ring'],
          'refused: update: ref_units would form a ring: garden names itself; drop the unit from the list (--set=<units>)',
        ],
        [
          ['update', 'garden', '--part=part_of', '--set=unit#garden/scope/wire', '--changed=ring'],
          "refused: update: part_of would form a ring: the unit > wire; give another unit's scope or none (--set=<unit#<unit>/scope/<scope>>|none)",
        ],
      ];
      for (const [args, err] of rings) {
        const r = await unit(sb, ...args);
        expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', `${err}\n`]);
      }
      expect(existsSync(traceRoot)).toBe(false);

      // a replace that removes one address and names one already held stores the address once and
      // answers it once, never twice
      const dedupe = await unit(
        sb,
        'finding',
        'update',
        'garden',
        'F',
        '--part=refs',
        '--replace=unit#garden/note/n2',
        '--with=unit#garden/note/n1',
        '--changed=one address',
      );
      expect([dedupe.code, dedupe.stderr]).toEqual([0, '']);
      expect(dedupe.stdout).toContain('updated unit#garden/finding/F, part refs: changed: one address\n');
      expect(dedupe.stdout).toContain('  now: unit#garden/note/n1\n');
      expect(dedupe.stdout).not.toContain('unit#garden/note/n1, unit#garden/note/n1');
      const storedFinding = readFileSync(recordPath('garden/finding/F'), 'utf8');
      expect(storedFinding.match(/ref: "unit#garden\/note\/n1"/g)).toHaveLength(1);
      expect(storedFinding).not.toContain('unit#garden/note/n2');
      expect(existsSync(traceRoot)).toBe(true);

      // plant a stored ring the writes refuse; check names the ring and the load ends its next line
      // at the ring, naming the break command
      plant(
        sb,
        `${RECORD_ROOT}/garden/scope/wire.md`,
        `objective: "Wire the sensor"\nstatus: "in_hand"\npart_of: "unit#garden/scope/calibrate"\n${mechanical('2026-12-25T09:01:00.000001Z')}`,
      );
      const checked = await unit(sb, 'check', 'garden');
      expect([checked.code, checked.stdout, checked.stderr]).toEqual([
        1,
        '',
        'unit garden: 1 records break their declarations\nrefused: check: unit#garden/scope/wire: part_of forms a ring: wire > calibrate > wire (see the declaration of scope)\n',
      ]);
      const loaded = await unit(sb, 'load', 'garden');
      expect([loaded.code, loaded.stderr]).toEqual([0, '']);
      expect(loaded.stdout.split('\n').find((line) => line.startsWith('next: '))).toBe(
        'next: ring: the unit > wire > calibrate > wire; break it with ctx unit scope update garden wire --part=part_of --set=none',
      );
    },
  );
});

describe('round five help usage', () => {
  it.skipIf(ROOT_USER)(
    'alias usage lines resolve to their commands, gone verbs print their gone lines, the task group lists its target lines, lane usage lists the lane lines, and an unknown name refuses rc 1',
    async () => {
      const sb = stage('posix', 'round-five-help-usage');
      const usage = async (...args: string[]): Promise<string> => {
        const r = await run(sb, ['unit', 'help', '--usage', ...args]);
        expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
        return r.stdout;
      };

      // an alias's usage line resolves to the command it stands for
      expect(await usage('bootstrap')).toBe(
        'usage:\n' +
          '  ctx unit begin <unit> --objective="..." [--note="..."] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm="<name> <N> <GATE>"]\n',
      );

      // a gone verb's usage prints its gone line
      expect(await usage('audit', 'stamp', 'refresh')).toBe(
        'usage:\n' +
          '  ctx unit audit: gone (the old unit audit; ctx unit check <unit>)\n' +
          '  ctx unit stamp: gone (the stamp is the --rhythm flag on an act that writes into the unit; ctx rhythm current <unit>)\n' +
          '  ctx unit refresh: gone (no refresh sweep; ctx unit load <unit>)\n',
      );

      // the task group alias lists the lines of the commands its subcommands stand for
      expect(await usage('task')).toBe(
        'usage:\n' +
          '  ctx unit scope begin <unit> <scope> --objective="..." [--criteria="..."] [--description="..."] [--details="..."] [--plan="..."]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: part_of) [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit scope turn-to <unit> <scope> [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit scope conclude <unit> [<scope>] --outcome="..." [--met="..."] [--digests=<address>...] [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit scope park <unit> [<scope>] [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit scope reopen <unit> [<scope>] (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit scope drop <unit> [<scope>] --why="..." [--rhythm="<name> <N> <GATE>"]\n' +
          '  ctx unit load <unit> [<page>] [--lane=<lane>] [--json]\n' +
          '  ctx unit load refs <ref_1> ... <ref_N> [<page>]\n' +
          '  ctx unit get <address>... [--json]\n',
      );

      // ctx lane help --usage prints the lane lines
      const laneUsage = await run(sb, ['lane', 'help', '--usage']);
      expect([laneUsage.code, laneUsage.stderr]).toEqual([0, '']);
      expect(laneUsage.stdout).toBe(
        'usage:\n' +
          '  ctx unit lane delegate <unit> <lane> --goal="..." --branch="..." --writes="..." --scope="..."... --report="..."... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/scope/<slug>>]... [--decision=<address>]... [--rhythm="<name> <N> <GATE>"] [--fact="..."]... [--substrate="..."] [--replace]\n' +
          '  ctx unit lane record <unit> <lane> --what="..." [--slug=<slug>] [--thread="<what it awaits>"] [--ref=<address>]...\n' +
          '  ctx unit lane report <unit> <lane> < report.txt\n' +
          '  ctx unit get <address>... [--json]\n',
      );

      // a name that is no command refuses rc 1, printing no usage and naming the unknown verb
      const unknown = await run(sb, ['unit', 'help', '--usage', 'nope']);
      expect([unknown.code, unknown.stdout]).toEqual([1, '']);
      expect(unknown.stderr.startsWith('ctx: unknown verb: nope\n')).toBe(true);
      expect(unknown.stderr).toContain('ctx unit: the unit module:');
    },
  );
});

describe('round five init ceiling', () => {
  it.skipIf(ROOT_USER)(
    'ctx init lands on an empty target that is its own ceiling inside a drawer from inside it and from its parent with --dir, and a target below the drawer refuses naming it',
    async () => {
      const sb = stage('posix', 'round-five-init-ceiling');
      const inside = join(sb, 'empty-one');
      const second = join(sb, 'empty-two');
      const below = join(sb, 'nested/below');
      mkdirSync(inside, { recursive: true });
      mkdirSync(second, { recursive: true });
      mkdirSync(below, { recursive: true });
      const version = readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8').match(
        /^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m,
      )?.[1] ?? '';
      const installed = (target: string): string =>
        `\nContexture ${version} installed in ${target}\n` +
        `  catalog: ahmetegesel/contexture/extensions@v${version} (the default; ctx extension search lists it)\n` +
        `  law layer: AGENTS.generated.md (composed)\n` +
        `  extensions installed: none (core only; ctx extension search lists the catalogs)\n` +
        `\nNext steps:\n` +
        `  1. Prompt your AI agent to finish workspace setup:\n` +
        `     Guided (new to contexture; plain-English walkthrough, one confirmation, closing orientation):\n` +
        `       "Read .contexture/ONBOARDING.md and onboard this workspace in guided mode."\n` +
        `     Fast (already familiar; crisp plan, single confirmation, brief receipt):\n` +
        `       "Read .contexture/ONBOARDING.md and onboard this workspace in familiar mode."\n` +
        `  2. Once onboarding closes, start a fresh chat so your agent boots from AGENTS.md on turn 1.\n` +
        `  3. Inspect or add optional extensions anytime with: ctx extension search\n`;
      const initFrom = (cwd: string, args: readonly string[], ceiling: string) =>
        exec(CTX, ['init', '--non-interactive', '--extensions=none', ...args], {
          cwd,
          env: { CTX_CEILING_DIRECTORIES: ceiling },
        });

      // from inside the target that is its own ceiling it lands rc 0
      const one = await initFrom(inside, [], inside);
      expect([one.code, one.stdout, one.stderr]).toEqual([0, installed(inside), 'compose: composed AGENTS.generated.md\n']);
      expect(existsSync(join(inside, 'AGENTS.md'))).toBe(true);
      expect(existsSync(join(inside, '.contexture/config'))).toBe(true);

      // from its parent with --dir on a second fresh target that is its own ceiling it lands rc 0
      const two = await initFrom(sb, [`--dir=${second}`], second);
      expect([two.code, two.stdout, two.stderr]).toEqual([0, installed(second), 'compose: composed AGENTS.generated.md\n']);
      expect(existsSync(join(second, 'AGENTS.md'))).toBe(true);
      expect(existsSync(join(second, '.contexture/config'))).toBe(true);

      // a target below the drawer and not itself a ceiling refuses rc 1 naming the drawer
      const refused = await initFrom(below, [], sb);
      expect([refused.code, refused.stdout]).toEqual([1, '']);
      expect(refused.stderr).toBe(
        `ctx: ctx init: error: cannot initialize ${below}: it is inside the contexture drawer at ${sb}; initialize a workspace outside it, or the drawer's own root (ERR_INVALID_ARGUMENT)\n\n`,
      );
      expect(existsSync(join(below, 'AGENTS.md'))).toBe(false);
      expect(existsSync(join(below, '.contexture/config'))).toBe(false);
    },
  );
});
