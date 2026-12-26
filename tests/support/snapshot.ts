import { constants, cpSync, existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { basename, join, relative } from 'node:path';
import { inject } from 'vitest';
import { cloneFile, defaultPlaceMode, linkedEntries, PLACED_ENTRIES, relinkEntries, type PlaceMode } from './placed';
import { NATIVE_BINARY } from './native';
import { sandbox } from './sandbox';
import { stage, stageFormatOne, type Driver, type RecordFormat } from './stage';

const PLACED_SET = new Set(PLACED_ENTRIES.map((rel) => rel.replace(/\\/g, '/')));

export async function seed(build: (sb: string) => Promise<void>, driver: Driver = 'posix', label = 'seed', mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY, format: RecordFormat = 2): Promise<string> {
  const sb = format === 1 ? stageFormatOne(driver, label, mode, source) : stage(driver, label, mode, source);
  await build(sb);
  return sb;
}

function copy(src: string, label: string, mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY): string {
  const sb = sandbox(label);
  // cpSync would copy the seven placed binaries byte for byte; skip them and give each entry its
  // own treatment: in link mode the entries that are links to the built binary (or to the named
  // scratch link source) are relinked in the copy, while a copy-mode source (or a planted regular
  // file at one path) gets a private clone, sharing disk extents where the host can, never a full
  // copy.
  const linked = mode === 'link' ? linkedEntries(src, source) : [];
  const linkedSet = new Set(linked);
  cpSync(src, sb, {
    recursive: true,
    mode: constants.COPYFILE_FICLONE,
    preserveTimestamps: true,
    filter: (path) => {
      const rel = relative(src, path).replace(/\\/g, '/');
      return !PLACED_SET.has(rel);
    },
  });
  for (const rel of PLACED_ENTRIES) {
    const source = join(src, rel);
    if (!existsSync(source)) continue;
    if (linkedSet.has(rel)) continue;
    cloneFile(source, join(sb, rel));
  }
  if (linked.length > 0) relinkEntries(sb, linked, source);
  return sb;
}

export function fresh(snapshot: string, mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY): string {
  return copy(snapshot, `${basename(snapshot)}-copy`, mode, source);
}

export interface Step {
  name: string;
  from?: string;
  build: (sb: string) => Promise<void>;
}

async function published(path: string): Promise<string> {
  for (;;) {
    if (existsSync(path)) return path;
    if (existsSync(`${path}.failed`)) throw new Error(`the snapshot ${basename(path)} failed in another worker: ${readFileSync(`${path}.failed`, 'utf8')}`);
    await new Promise((done) => setTimeout(done, 50));
  }
}

// Windows can refuse a rename into a just-written tree with EPERM, EACCES, or EBUSY while a
// scanner or an indexer still holds a handle on it; the x64 runner met five of them in one
// publish. A transient refusal is retried a bounded number of times, then thrown as before.
const RENAME_WAITS_MS = [10, 25, 50, 100, 200, 400, 800, 1200, 1600, 1600, 1600, 1600];
const TRANSIENT_RENAME = new Set(['EPERM', 'EACCES', 'EBUSY']);

export async function publishRename(from: string, to: string, rename: (from: string, to: string) => void = renameSync): Promise<void> {
  for (let attempt = 0; ; attempt++) {
    try {
      rename(from, to);
      return;
    } catch (e) {
      const code = (e as NodeJS.ErrnoException).code;
      if (attempt >= RENAME_WAITS_MS.length || code === undefined || !TRANSIENT_RENAME.has(code)) throw e;
      await new Promise((done) => setTimeout(done, RENAME_WAITS_MS[attempt]));
    }
  }
}

async function publish(path: string, build: () => Promise<string>): Promise<string> {
  if (existsSync(path)) return path;
  try {
    mkdirSync(`${path}.lock`);
  } catch {
    return published(path);
  }
  try {
    await publishRename(await build(), path);
    return path;
  } catch (e) {
    writeFileSync(`${path}.failed`, String(e));
    throw e;
  }
}

export function seedSteps(id: string, steps: readonly Step[], driver: Driver = 'posix', mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY, format: RecordFormat = 2): (name: string) => Promise<string> {
  const parent = new Map(steps.map((s, i) => [s.name, s.from ?? steps[i - 1]?.name]));
  const build = new Map(steps.map((s) => [s.name, s.build]));
  const memo = new Map<string, Promise<string>>();
  const snap = (name: string): Promise<string> => {
    const known = memo.get(name);
    if (known) return known;
    const make = build.get(name);
    if (!make) throw new Error(`no snapshot step '${name}'`);
    const from = parent.get(name);
    const label = `${id}-${name}`;
    const made = publish(join(inject('sandboxRoot'), label), async () => {
      const sb = from === undefined ? (format === 1 ? stageFormatOne(driver, `${label}-build`, mode, source) : stage(driver, `${label}-build`, mode, source)) : copy(await snap(from), `${label}-build`, mode, source);
      await make(sb);
      return sb;
    });
    memo.set(name, made);
    return made;
  };
  return snap;
}
