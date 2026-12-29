import { chmodSync, existsSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { LEFTOVERS_STAMP, RECORD_ROOT } from '../support/drawer';
import { ROOT_USER } from '../support/plants';
import { posixOnly } from '../support/posix';
import { run, unit } from '../support/unit';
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
