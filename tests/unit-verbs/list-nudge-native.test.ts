import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { FALLBACK_ROOT, LEFTOVERS_STAMP, RECORD_ROOT, leaks } from '../support/drawer';
import { fresh, seed } from '../support/snapshot';
import { seedUnit, unit } from '../support/unit';


// the leftovers nudge of ctx unit list: the storage layer's read only probe at
// most once a day through the day's mark in the drawer's scratch, its one line after the
// answer, and the sweep run holding it back, over a sandbox record with and without leftovers

const nudge = (items: string, bytes: number): string =>
  `NUDGE: the record's storage holds ${items} (${bytes} bytes) beyond its documents; the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)\n`;

function plant(sb: string, rel: string, bytes: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

// three items, nine bytes: a stray file and a key outside the document rules (old lane scratch)
// in one unit's folder, and a lock remnant at the top of the deprecated root
function plantLeftovers(sb: string): void {
  plant(sb, join(RECORD_ROOT, 'ln-a/notes.txt'), '12345');
  plant(sb, join(RECORD_ROOT, 'ln-a/lanes/old/scratch/run.md'), 'run\n');
  mkdirSync(join(sb, FALLBACK_ROOT, '.lock'), { recursive: true });
}

const pad = (n: number): string => String(n).padStart(2, '0');
const today = (): string => {
  const d = new Date();
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
};
const mark = (sb: string): string => readFileSync(join(sb, LEFTOVERS_STAMP), 'utf8');

describe.concurrent('ctx unit list: the leftovers nudge', () => {
  let snap: string;
  let clean: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await seedUnit(sb, 'ln-a', 'the nudge unit');
      await seedUnit(sb, 'ln-b', 'the clean unit');
    }, 'posix', 'list-nudge');
    clean = (await unit(snap, 'list')).stdout;
    rmSync(join(snap, LEFTOVERS_STAMP), { force: true });
  });

  it('[the-record-r-nudge] the first listing of the day over a record holding leftovers keeps its answer and prints the nudge once after it, its counts the dry run\'s closing counts, naming no path; a clean record measured the same way prints none', async () => {
    const sb = fresh(snap);
    plantLeftovers(sb);
    const r = await unit(sb, 'list');
    expect([r.code, r.stdout, r.stderr]).toEqual([0, clean, nudge('3 items', 9)]);
    expect(mark(sb)).toBe(`${today()} 3 9\n`);
    const dry = await unit(sb, 'migrate', '--sweep', '--dry-run', '--all');
    expect(dry.stdout).toMatch(/^dry run: would move 3 items \(9 bytes\) and empty \d+ folders?; nothing written$/m);
    expect(leaks(r.stderr), 'the nudge names no record storage path').toBe(false);
    expect(r.stderr).not.toMatch(/ - |—|–/);
    const none = fresh(snap);
    const c = await unit(none, 'list');
    expect([c.code, c.stdout, c.stderr]).toEqual([0, clean, '']);
    expect(mark(none), 'the clean record was measured, so the silence is the measure\'s').toBe(`${today()} 0 0\n`);
    const all = fresh(snap);
    plantLeftovers(all);
    const a = await unit(all, 'list', '--all');
    expect([a.code, a.stderr], 'every form of a listing that answers measures').toEqual([0, nudge('3 items', 9)]);
    const refused = fresh(snap);
    plantLeftovers(refused);
    const f = await unit(refused, 'list', '--repo=none-such');
    expect(f.code).toBe(1);
    expect(f.stderr).toMatch(/^ERROR: no unit touches repo: none-such/);
    expect(f.stderr, 'a refusing listing prints its refusal line alone').not.toContain('NUDGE');
    expect(() => mark(refused), 'and measures nothing').toThrow();
  });





































































  it('[the-record-r-nudge] a render warning and the nudge keep the shell order: the view warning first, then the nudge', async () => {
    const sb = fresh(snap);
    plantLeftovers(sb);
    rmSync(join(sb, RECORD_ROOT, 'ln-b/backlog.md'), { force: true });
    const r = await unit(sb, 'list');
    expect(r.code).toBe(0);
    expect(r.stderr).toBe(`WARNING: missing backlog: unit ln-b\n${nudge('3 items', 9)}`);
  });
});
