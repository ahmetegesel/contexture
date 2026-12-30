import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { FALLBACK_ROOT, LEFTOVERS_STAMP, RECORD_ROOT, namespaceLock } from '../support/drawer';
import { launch } from '../support/exec';
import { takeLock } from '../support/locks';
import { sandbox } from '../support/sandbox';
import { fresh, seed } from '../support/snapshot';
import { must, plantLegacyUnitData, run, seedUnit, unit, waitFor } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'signals', 'exits');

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
const setMark = (sb: string, line: string): void => plant(sb, LEFTOVERS_STAMP, `${line}\n`);

// the library counter's standing lines and trace lines for every storage call of one run
interface Counter {
  env: Record<string, string>;
  calls: () => string[];
  trace: () => Array<{ op: string; args: string[]; writes?: number }>;
}

function counting(): Counter {
  const dir = sandbox('list-nudge-counter');
  const log = join(dir, 'storage.log');
  const trace = join(dir, 'trace.jsonl');
  writeFileSync(log, '');
  writeFileSync(trace, '');
  const take = (file: string): string[] => {
    const seen = readFileSync(file, 'utf8').split('\n').filter(Boolean);
    writeFileSync(file, '');
    return seen;
  };
  return {
    env: { CTX_TEST_STORAGE_LOG: log, CTX_TEST_STORAGE_TRACE: trace },
    calls: () => take(log),
    trace: () => take(trace).map((line) => JSON.parse(line) as { op: string; args: string[]; writes?: number }),
  };
}

const probes = (calls: readonly string[]): number => calls.filter((c) => c === 'storage.leftovers').length;
const CEILING_MS = 60_000;

describe.concurrent('ctx unit list: the leftovers nudge', () => {
  let snap: string;
  let clean: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      plantLegacyUnitData(sb);
      await seedUnit(sb, 'ln-a', 'the nudge unit');
      await seedUnit(sb, 'ln-b', 'the clean unit');
    }, 'posix', 'list-nudge');
    clean = (await unit(snap, 'list')).stdout;
    rmSync(join(snap, LEFTOVERS_STAMP), { force: true });
  });

  it('[the-record-r-nudge] never during a sweep: a sweep run calls no probe and holds the mark at today sweeping, with its pid, while it sweeps, a listing under a mark whose sweep lives probes nothing, and a dry run leaves the mark as it was', async () => {
    const sb = fresh(snap);
    plantLeftovers(sb);
    const counter = counting();
    await must(run(sb, ['unit', 'list'], { env: counter.env }));
    counter.calls();
    counter.trace();
    const before = mark(sb);
    await must(run(sb, ['unit', 'migrate', '--sweep', '--dry-run', '--all'], { env: counter.env }));
    expect(probes(counter.calls())).toBe(0);
    expect(mark(sb), 'a dry run changes no count, so the mark stays').toBe(before);
    const dryTrace = counter.trace();
    expect(dryTrace.filter((row) => row.op === 'storage.leftovers'), 'the dry run never runs the probe').toEqual([]);
    expect(dryTrace.some((row) => row.op === 'storage.sweep'), 'the dry run reads the sweep surface').toBe(true);
    const release = await takeLock(sb, namespaceLock('unit'));
    const sweep = launch(CTX, ['unit', 'migrate', '--sweep', '--all'], { cwd: sb, env: counter.env, input: null });
    expect(await waitFor(() => {
      try {
        return new RegExp(`^${today()} sweeping [0-9]+\\n$`).test(mark(sb));
      } catch {
        return false;
      }
    }, CEILING_MS), 'the running sweep marks the day with its own pid').toBe(true);
    expect(mark(sb), 'the mark of a sweep in progress carries the verb\'s pid').toBe(`${today()} sweeping ${sweep.child.pid}\n`);
    release();
    const runSweep = await sweep.result;
    expect([runSweep.code, runSweep.stderr]).toEqual([0, '']);
    const calls = counter.calls();
    expect(calls).toContain('storage.sweep');
    expect(probes(calls), 'the sweep never runs the probe').toBe(0);
    const sweepTrace = counter.trace().filter((row) => row.op === 'storage.sweep');
    expect(sweepTrace.length).toBeGreaterThan(0);
    expect(sweepTrace.every((row) => Array.isArray(row.args) && row.args.length > 0), 'every sweep call names its namespace in the trace').toBe(true);
    expect(() => mark(sb), 'the finished sweep clears its mark').toThrow();
    plantLeftovers(sb);
    setMark(sb, `${today()} sweeping ${process.pid}`);
    const during = await run(sb, ['unit', 'list'], { env: counter.env });
    expect([during.code, during.stderr]).toEqual([0, '']);
    expect(probes(counter.calls()), 'a listing during a sweep probes nothing').toBe(0);
    setMark(sb, `2000-01-01 sweeping ${process.pid}`);
    const night = await run(sb, ['unit', 'list'], { env: counter.env });
    expect([night.code, night.stderr], 'a sweep that crossed midnight still holds the probe back').toEqual([0, '']);
    expect(probes(counter.calls())).toBe(0);
  });

  it('[the-record-r-nudge] a sweep mark whose pid is gone, or that names none, reads as no mark: the listing probes and nudges', async () => {
    const gone = spawnSync('sh', ['-c', 'echo $$'], { encoding: 'utf8' }).stdout.trim();
    expect(gone).toMatch(/^[0-9]+$/);
    for (const line of [`${today()} sweeping ${gone}`, `${today()} sweeping`]) {
      const sb = fresh(snap);
      plantLeftovers(sb);
      setMark(sb, line);
      const counter = counting();
      const r = await run(sb, ['unit', 'list'], { env: counter.env });
      expect([r.code, r.stdout, r.stderr], line).toEqual([0, clean, nudge('3 items', 9)]);
      expect(probes(counter.calls()), line).toBe(1);
      expect(counter.trace().filter((row) => row.op === 'storage.leftovers'), line).toEqual([{ op: 'storage.leftovers', args: ['unit'] }]);
      expect(mark(sb)).toBe(`${today()} 3 9\n`);
    }
  });

  it('[the-record-r-nudge] a sweep stopped by a signal removes its mark, so the next listing measures the remainder again', { timeout: 300_000 }, async () => {
    const sb = fresh(snap);
    const total = 4500;
    for (let i = 0; i < total; i++) writeFileSync(join(sb, RECORD_ROOT, 'ln-a', `k${i}.md`), '');
    const left = () => readdirSync(join(sb, RECORD_ROOT, 'ln-a')).filter((n) => /^k[0-9]+\.md$/.test(n)).length;
    // the test takes the namespace lock once the first batch moved, so the sweep waits for it
    // before its next batch and the signal finds it running with work left however long the
    // test takes to send it
    const sweep = launch(CTX, ['unit', 'migrate', '--sweep', 'ln-a'], { cwd: sb, input: null, timeout: 180_000 });
    expect(await waitFor(() => left() < total, 120_000, 20), 'the first batch moved').toBe(true);
    const release = await takeLock(sb, namespaceLock('unit'));
    expect(left(), 'the sweep stands between two batches').toBeGreaterThan(0);
    expect(mark(sb), 'the running sweep marks the day with its own pid').toBe(`${today()} sweeping ${sweep.child.pid}\n`);
    sweep.signal('SIGTERM');
    const r = await sweep.result;
    release();
    expect(r.code).toBe(143);
    const remaining = left();
    expect(remaining).toBeGreaterThan(0);
    expect(() => mark(sb), 'the stop removed the mark').toThrow();
    const next = await unit(sb, 'list');
    expect([next.code, next.stderr]).toEqual([0, nudge(`${remaining} items`, 0)]);
  });

});
