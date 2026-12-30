import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export const RUN_PREFIX = 'vitest-';
export const OWNER_MARK = '.owner';

export interface RunOwner {
  pid: number;
  start: string;
}

export interface SweepResult {
  removed: string[];
  unmarked: string[];
}

// the host's start time for a live process, read with a pinned locale and time zone so the
// stored and current readings compare as read; null when the host cannot read it
export function processStart(pid: number): string | null {
  if (!Number.isInteger(pid) || pid <= 0) return null;
  if (process.platform === 'win32') {
    const r = spawnSync(
      'powershell',
      ['-NoProfile', '-NonInteractive', '-Command', `(Get-Process -Id ${pid} -ErrorAction SilentlyContinue).StartTime.ToUniversalTime().ToString('o')`],
      { encoding: 'utf8' },
    );
    if (r.error || r.status !== 0) return null;
    const out = r.stdout.trim();
    return out === '' ? null : out;
  }
  const r = spawnSync('ps', ['-o', 'lstart=', '-p', String(pid)], {
    encoding: 'utf8',
    env: { ...process.env, LC_ALL: 'C', TZ: 'UTC' },
  });
  if (r.error || r.status !== 0) return null;
  const out = r.stdout.trim().replace(/\s+/g, ' ');
  return out === '' ? null : out;
}

export function pidAlive(pid: number): boolean {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === 'EPERM';
  }
}

export function ownerAlive(owner: RunOwner): boolean {
  if (!pidAlive(owner.pid)) return false;
  if (owner.start === '') return true;
  const start = processStart(owner.pid);
  if (start === null) return true;
  return start === owner.start;
}

export function writeOwnerMark(root: string, pid: number = process.pid, start?: string): RunOwner {
  const owner: RunOwner = { pid, start: start ?? processStart(pid) ?? '' };
  writeFileSync(join(root, OWNER_MARK), `${JSON.stringify(owner)}\n`);
  return owner;
}

function readOwnerMark(root: string): RunOwner | null {
  try {
    const parsed = JSON.parse(readFileSync(join(root, OWNER_MARK), 'utf8')) as Partial<RunOwner>;
    if (typeof parsed.pid !== 'number' || !Number.isInteger(parsed.pid) || parsed.pid <= 0) return null;
    if (typeof parsed.start !== 'string') return null;
    return { pid: parsed.pid, start: parsed.start };
  } catch {
    return null;
  }
}

// removes the direct vitest-* folders under the scratch whose marked process no longer lives;
// a live marked folder, an unmarked vitest-* folder, and every other entry stay
export function sweepDeadRuns(scratch: string): SweepResult {
  const removed: string[] = [];
  const unmarked: string[] = [];
  if (!existsSync(scratch)) return { removed, unmarked };
  for (const entry of readdirSync(scratch, { withFileTypes: true })) {
    if (!entry.name.startsWith(RUN_PREFIX) || !entry.isDirectory()) continue;
    const dir = join(scratch, entry.name);
    const owner = readOwnerMark(dir);
    if (owner === null) {
      unmarked.push(entry.name);
      continue;
    }
    if (ownerAlive(owner)) continue;
    rmSync(dir, { recursive: true, force: true });
    removed.push(entry.name);
  }
  removed.sort();
  unmarked.sort();
  return { removed, unmarked };
}

const announced = new Set<string>();

export function announceUnmarked(
  scratch: string,
  unmarked: readonly string[],
  write: (line: string) => void = (line) => {
    process.stdout.write(`${line}\n`);
  },
): boolean {
  if (unmarked.length === 0 || announced.has(scratch)) return false;
  announced.add(scratch);
  write(`tests: unmarked run folders left in place: ${unmarked.join(', ')}`);
  return true;
}
