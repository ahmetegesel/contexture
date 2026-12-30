import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, inject, it } from 'vitest';
import { prepareRunRoot } from '../support/global-setup';
import { announceUnmarked, ownerAlive, OWNER_MARK, processStart, RUN_PREFIX, sweepDeadRuns, writeOwnerMark } from '../support/run-root';
import { sandbox } from '../support/sandbox';

const DEAD_PID = 2_147_483_647;

function makeRun(scratch: string, name: string): string {
  const dir = join(scratch, `${RUN_PREFIX}${name}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'sandbox.txt'), `${name}\n`);
  return dir;
}

function alternateStart(start: string): string {
  if (process.platform === 'win32') return start.replace(/Z$/, '+00:00');
  return new Date(`${start} UTC`).toISOString();
}

describe('the run root sweep clears dead runs and leaves everything else whole', () => {
  it('a dead marked run is removed, a pid-reused mark is removed, and a live marked run stays whole', () => {
    const scratch = sandbox('run-root-dead-live');
    const dead = makeRun(scratch, 'dead');
    writeOwnerMark(dead, DEAD_PID, 'dead-start');
    const reused = makeRun(scratch, 'reused');
    writeOwnerMark(reused, process.pid, 'not-the-real-start');
    const live = makeRun(scratch, 'live');
    writeOwnerMark(live);

    const swept = sweepDeadRuns(scratch);

    expect(swept.removed).toEqual(['vitest-dead', 'vitest-reused']);
    expect(swept.unmarked).toEqual([]);
    expect(existsSync(dead)).toBe(false);
    expect(existsSync(reused)).toBe(false);
    expect(existsSync(live)).toBe(true);
    expect(existsSync(join(live, 'sandbox.txt'))).toBe(true);
    expect(existsSync(join(live, OWNER_MARK))).toBe(true);
  });

  it('a live pid whose mark is the same instant in another text form is pid reuse and removed, beside dead and live folders', () => {
    const scratch = sandbox('run-root-parse');
    const dead = makeRun(scratch, 'dead');
    writeOwnerMark(dead, DEAD_PID, 'dead-start');
    const live = makeRun(scratch, 'live');
    writeOwnerMark(live);
    const parseVariant = makeRun(scratch, 'parse-variant');
    const start = processStart(process.pid);
    expect(start).not.toBeNull();
    const variant = alternateStart(start as string);
    expect(variant).not.toBe(start);
    writeOwnerMark(parseVariant, process.pid, variant);

    const swept = sweepDeadRuns(scratch);

    expect(swept.removed).toEqual(['vitest-dead', 'vitest-parse-variant']);
    expect(swept.unmarked).toEqual([]);
    expect(existsSync(dead)).toBe(false);
    expect(existsSync(parseVariant)).toBe(false);
    expect(existsSync(live)).toBe(true);
    expect(existsSync(join(live, OWNER_MARK))).toBe(true);
  });

  it('the start reading is pinned to UTC and unchanged when the parent time zone changes', () => {
    const before = processStart(process.pid);
    expect(before).not.toBeNull();
    const saved = process.env.TZ;
    try {
      process.env.TZ = 'Pacific/Honolulu';
      const west = processStart(process.pid);
      process.env.TZ = 'Asia/Tokyo';
      const east = processStart(process.pid);
      expect(west).toBe(before);
      expect(east).toBe(before);
    } finally {
      if (saved === undefined) delete process.env.TZ;
      else process.env.TZ = saved;
    }
  });

  it('an unmarked vitest-* run is left whole and named in one line, once per scratch', () => {
    const scratch = sandbox('run-root-unmarked');
    const unmarked = makeRun(scratch, 'unmarked');

    const swept = sweepDeadRuns(scratch);

    expect(swept.removed).toEqual([]);
    expect(swept.unmarked).toEqual(['vitest-unmarked']);
    expect(existsSync(unmarked)).toBe(true);
    expect(existsSync(join(unmarked, 'sandbox.txt'))).toBe(true);

    const lines: string[] = [];
    expect(announceUnmarked(scratch, swept.unmarked, (line) => lines.push(line))).toBe(true);
    expect(announceUnmarked(scratch, swept.unmarked, (line) => lines.push(line))).toBe(false);
    expect(lines).toEqual(['tests: unmarked run folders left in place: vitest-unmarked']);
    expect(announceUnmarked(scratch, [], (line) => lines.push(line))).toBe(false);
    expect(lines).toHaveLength(1);
  });

  it('fixed folders, product scratch, files, and nested folders are never touched while a direct dead run is removed', () => {
    const scratch = sandbox('run-root-fixed');
    const releaseGate = join(scratch, 'release-gate', 'fast');
    const instrument = join(scratch, 'closed-list-instrument');
    const tools = join(scratch, 'build-census-tools');
    const stamp = join(scratch, 'unit-leftovers.stamp');
    const locks = join(scratch, 'locks');
    const cache = join(scratch, 'cache');
    const loader = join(scratch, 'AGENTS.loader.md');
    const vitestFile = join(scratch, 'vitest-file');
    const nestedDead = join(scratch, 'other', 'vitest-dead');
    const dead = makeRun(scratch, 'dead');
    for (const dir of [releaseGate, instrument, tools, locks, cache, nestedDead]) mkdirSync(dir, { recursive: true });
    // fixed folders carrying a dead mark still stay: only direct vitest-* folders are candidates
    writeOwnerMark(join(scratch, 'release-gate'), DEAD_PID, 'dead-start');
    writeOwnerMark(releaseGate, DEAD_PID, 'dead-start');
    writeOwnerMark(instrument, DEAD_PID, 'dead-start');
    writeOwnerMark(dead, DEAD_PID, 'dead-start');
    for (const file of [stamp, loader, vitestFile]) writeFileSync(file, 'kept\n');

    const swept = sweepDeadRuns(scratch);

    expect(swept.removed).toEqual(['vitest-dead']);
    expect(swept.unmarked).toEqual([]);
    expect(existsSync(dead)).toBe(false);
    for (const kept of [releaseGate, instrument, tools, locks, cache, nestedDead, stamp, loader, vitestFile]) {
      expect(existsSync(kept), kept).toBe(true);
    }
  });

  it('the setup prepares the run root by sweeping, announcing unmarked names once, marking the new root, and tearing down only that root', () => {
    const scratch = sandbox('run-root-prepare');
    const dead = makeRun(scratch, 'dead');
    writeOwnerMark(dead, DEAD_PID, 'dead-start');
    const live = makeRun(scratch, 'live');
    writeOwnerMark(live);
    const unmarked = makeRun(scratch, 'unmarked');
    const fixed = join(scratch, 'release-gate', 'fast');
    mkdirSync(fixed, { recursive: true });
    writeOwnerMark(join(scratch, 'release-gate'), DEAD_PID, 'dead-start');
    const lines: string[] = [];
    const write = (line: string): void => {
      lines.push(line);
    };

    const first = prepareRunRoot(scratch, write);
    const second = prepareRunRoot(scratch, write);

    expect(existsSync(dead)).toBe(false);
    for (const kept of [live, unmarked, fixed]) expect(existsSync(kept), kept).toBe(true);
    expect(lines).toEqual(['tests: unmarked run folders left in place: vitest-unmarked']);
    expect(first.root).not.toBe(second.root);
    for (const root of [first.root, second.root]) {
      expect(existsSync(root), root).toBe(true);
      const owner = JSON.parse(readFileSync(join(root, OWNER_MARK), 'utf8')) as { pid: number; start: string };
      expect(owner.pid).toBeGreaterThan(0);
      expect(owner.start).not.toBe('');
      expect(ownerAlive(owner)).toBe(true);
    }
    first.teardown();
    expect(existsSync(first.root)).toBe(false);
    expect(existsSync(second.root)).toBe(true);
    for (const kept of [live, unmarked, fixed]) expect(existsSync(kept), kept).toBe(true);
    second.teardown();
    expect(existsSync(second.root)).toBe(false);
    for (const kept of [live, unmarked, fixed]) expect(existsSync(kept), kept).toBe(true);
  });

  it('the run setup marks the current run root with a live owner', () => {
    const root = inject('sandboxRoot');
    const owner = JSON.parse(readFileSync(join(root, OWNER_MARK), 'utf8')) as { pid: number; start: string };
    expect(Number.isInteger(owner.pid)).toBe(true);
    expect(owner.pid).toBeGreaterThan(0);
    expect(owner.start).not.toBe('');
    expect(ownerAlive(owner)).toBe(true);
  });

  it('liveness reads the current owner as alive, a dead pid as dead, and a mismatched start as dead', () => {
    expect(ownerAlive(writeOwnerMark(sandbox('run-root-live-owner')))).toBe(true);
    expect(ownerAlive({ pid: DEAD_PID, start: 'dead-start' })).toBe(false);
    expect(ownerAlive({ pid: process.pid, start: 'not-the-real-start' })).toBe(false);
    expect(ownerAlive({ pid: process.pid, start: '' })).toBe(true);
  });
});
