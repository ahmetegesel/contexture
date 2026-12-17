import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';

// The comparer's own plants: one small logged pair per detection the compare tool carries, the
// real tool read as designed, and a scratch copy with that one detection taken out. The pairs are
// JSONL logs in the launch log's format, built under the run root, never by a suite run; the copy
// is the committed source with one contiguous region changed, so the diff proof has one region
// and the committed file is never edited. A detection is located by its exact source anchor; an
// anchor that moved or was renamed refuses here, so a detection renamed away fails the test
// instead of skipping itself.

export const TOOL = join(ROOT, 'tests/support/compare-calls.ts');
export const SOURCE = readFileSync(TOOL, 'utf8');
export const TODAY = '2026-12-10';
export const TZ = 'UTC';
export const BIN_A = 'a'.repeat(64);
export const BIN_B = 'b'.repeat(64);
export const H40_A = '1'.repeat(40);
export const H40_B = '2'.repeat(40);
export const H64_A = '3'.repeat(64);
export const H64_B = '4'.repeat(64);

export const sha1 = (bytes: Buffer | string): string => createHash('sha1').update(bytes).digest('hex');
const b64 = (text: string): string => Buffer.from(text, 'latin1').toString('base64');

// POSIX cksum's CRC, the same table the engine folds: the installer's record line carries
// '<crc>:<size>' of the bytes it placed, so the plant's line carries the cksum the tool computes
const CRC: readonly number[] = Array.from({ length: 256 }, (_, i) => {
  let c = i << 24;
  for (let k = 0; k < 8; k += 1) c = (c & 0x8000_0000) !== 0 ? ((c << 1) ^ 0x04c1_1db7) >>> 0 : (c << 1) >>> 0;
  return c >>> 0;
});

export function posixCksum(bytes: Buffer): string {
  let c = 0;
  for (const byte of bytes) c = (((c << 8) >>> 0) ^ (CRC[((c >>> 24) ^ byte) & 0xff] as number)) >>> 0;
  let n = bytes.length;
  while (n !== 0) {
    c = (((c << 8) >>> 0) ^ (CRC[((c >>> 24) ^ (n & 0xff)) & 0xff] as number)) >>> 0;
    n = Math.floor(n / 256);
  }
  return `${(~c) >>> 0}:${bytes.length}`;
}

// a tree file's content and its mode; a bare string is a 644 file
export type TreeFile = string | { content: string; mode: string };
export type TreeFiles = Readonly<Record<string, TreeFile>>;

export interface PlantCall {
  fixture?: string;
  folder?: string;
  cmd?: string;
  args?: readonly string[];
  // a string is the input; null is a held-open input; omitted is the empty input
  stdin?: string | null;
  env?: Record<string, string>;
  stdout?: string;
  stderr?: string;
  code?: number;
  signal?: string | null;
  storage?: readonly string[] | null;
  pid?: number | null;
  overlap?: boolean;
  file?: string;
  place?: string;
  trees?: { before?: TreeFiles; after?: TreeFiles };
  // a planted damaged line: the field the call line must carry is left out
  broken?: 'stdout';
}

export interface PlantWorker {
  calls: readonly PlantCall[];
  root?: string;
  today?: string;
  tz?: string;
  binary?: string;
  hash?: string;
  commit?: string;
}

export interface Plant {
  before: readonly PlantWorker[];
  after: readonly PlantWorker[];
  list?: string;
  tasks?: string;
}

export interface Reading {
  code: number | null;
  stdout: string;
  stderr: string;
}

export interface PlantRun {
  dir: string;
  before: string;
  after: string;
  list: string;
  tasks?: string;
}

const contentOf = (file: TreeFile): string => (typeof file === 'string' ? file : file.content);
const modeOf = (file: TreeFile): string => (typeof file === 'string' ? '644' : file.mode);

function treeText(files: TreeFiles): string {
  const lines: string[] = [];
  for (const [path, file] of Object.entries(files)) lines.push(`${path} ${modeOf(file)} ${sha1(Buffer.from(contentOf(file), 'latin1'))}`);
  return lines.sort().join('\n');
}

interface TreePart {
  id: string;
  text: string;
  carry: boolean;
}

function emitTree(files: TreeFiles, dir: string, blobs: string, seen: Set<string>): TreePart {
  const text = treeText(files);
  const id = sha1(text);
  for (const file of Object.values(files)) {
    const content = Buffer.from(contentOf(file), 'latin1');
    writeFileSync(join(blobs, sha1(content)), content);
  }
  const carry = !seen.has(id);
  seen.add(id);
  return { id, text, carry };
}

interface Resolved {
  fixture: string;
  folder: string;
  cmd: string;
  args: readonly string[];
  stdin: string | null;
  env: Record<string, string>;
  stdout: string;
  stderr: string;
  code: number;
  signal: string | null;
  storage: readonly string[] | null;
  pid: number | null;
  overlap: boolean;
  file: string;
  place: string;
  trees?: { before?: TreeFiles; after?: TreeFiles };
  broken?: 'stdout';
}

const call = (c: PlantCall): Resolved => ({
  fixture: c.fixture ?? 'probe-abc123',
  folder: c.folder ?? '.',
  cmd: c.cmd ?? 'ctx',
  args: c.args ?? ['unit', 'list'],
  stdin: c.stdin === undefined ? '' : c.stdin,
  env: c.env ?? {},
  stdout: c.stdout ?? '',
  stderr: c.stderr ?? '',
  code: c.code ?? 0,
  signal: c.signal ?? null,
  storage: c.storage ?? null,
  pid: c.pid ?? null,
  overlap: c.overlap ?? false,
  file: c.file ?? 'tool-plants/plants.test.ts',
  place: c.place ?? 'body',
  ...(c.trees === undefined ? {} : { trees: c.trees }),
  ...(c.broken === undefined ? {} : { broken: c.broken }),
});

function writeSide(dir: string, workers: readonly PlantWorker[], label: 'before' | 'after'): void {
  mkdirSync(dir, { recursive: true });
  const blobs = join(dir, 'blobs');
  mkdirSync(blobs, { recursive: true });
  const seen = new Set<string>();
  workers.forEach((worker, index) => {
    const root = worker.root ?? `/run/${label}`;
    const today = worker.today ?? TODAY;
    const tz = worker.tz ?? TZ;
    const binary = worker.binary ?? 'target/release/ctx';
    const hash = worker.hash ?? (label === 'before' ? BIN_A : BIN_B);
    const commit = worker.commit ?? (label === 'before' ? 'aaaaaaa' : 'bbbbbbb');
    const lines: string[] = [];
    lines.push(JSON.stringify({ kind: 'run', root, today, tz, pid: 1000 + index, binary, binarySha256: hash, commit }));
    for (const raw of worker.calls) {
      const c = call(raw);
      let tb: string | null = null;
      let ta: string | null = null;
      let tbt: string | undefined;
      let tat: string | undefined;
      if (c.trees !== undefined) {
        const beforePart = emitTree(c.trees.before ?? {}, dir, blobs, seen);
        const afterPart = emitTree(c.trees.after ?? c.trees.before ?? {}, dir, blobs, seen);
        tb = beforePart.id;
        ta = afterPart.id;
        if (beforePart.carry) tbt = beforePart.text;
        if (afterPart.carry) tat = afterPart.text;
      }
      const line: Record<string, unknown> = {
        kind: 'call',
        file: c.file,
        place: c.place,
        case: null,
        fixture: c.fixture,
        folder: c.folder,
        overlap: c.overlap,
        cmd: c.cmd,
        args: [...c.args],
        env: { ...c.env },
        stdin: c.stdin === null ? null : b64(c.stdin),
        code: c.code,
        signal: c.signal,
        pid: c.pid,
        timedOut: false,
        stdout: b64(c.stdout),
        stderr: b64(c.stderr),
        tb,
        ta,
        storage: c.storage === null ? null : [...c.storage],
      };
      if (tbt !== undefined) line.tbt = tbt;
      if (tat !== undefined) line.tat = tat;
      if (c.broken === 'stdout') delete line.stdout;
      lines.push(JSON.stringify(line));
    }
    writeFileSync(join(dir, `worker-${index + 1}.jsonl`), `${lines.join('\n')}\n`);
  });
}

export function buildPlant(plant: Plant): PlantRun {
  const dir = sandbox('tool-plants');
  const before = join(dir, 'before');
  const after = join(dir, 'after');
  writeSide(before, plant.before, 'before');
  writeSide(after, plant.after, 'after');
  const list = join(dir, 'list.tsv');
  writeFileSync(list, plant.list ?? '');
  return plant.tasks === undefined ? { dir, before, after, list } : { dir, before, after, list, tasks: plant.tasks };
}

export function execute(run: PlantRun, tool = TOOL): Reading {
  const argv = [tool, run.before, run.after, `--list=${run.list}`];
  if (run.tasks !== undefined) argv.push(`--tasks=${run.tasks}`);
  const r = spawnSync('bun', argv, { cwd: ROOT, encoding: 'utf8', timeout: 120_000, maxBuffer: 64 * 1024 * 1024 });
  if (r.error !== undefined) throw r.error;
  return { code: r.status, stdout: r.stdout ?? '', stderr: r.stderr ?? '' };
}

// ---------------------------------------------------------------- the detection edits
// One contiguous source region, replaced: the copy equals the committed source before and after
// it, which is the diff proof. The key names the detection the region belongs to.
export interface Edit {
  key: string;
  start: number;
  end: number;
  replacement: string;
}

export function applyEdit(source: string, edit: Edit): string {
  return source.slice(0, edit.start) + edit.replacement + source.slice(edit.end);
}

const lineOf = (source: string, offset: number): number => source.slice(0, offset).split('\n').length;

export interface Proof {
  line: number;
  region: string;
  before: string;
  after: string;
}

// the one-region proof: the copy is the source with the region in place of the original bytes
export function proof(source: string, edit: Edit): Proof {
  const region = source.slice(edit.start, edit.end);
  return { line: lineOf(source, edit.start), region, before: source.slice(0, edit.start), after: source.slice(edit.end) };
}

function unique(source: string, needle: string, key: string): number {
  if (needle === '') throw new Error(`${key}: the anchor is empty`);
  const at = source.indexOf(needle);
  if (at < 0) throw new Error(`${key}: the anchor was not found, so the detection was renamed or moved away: ${JSON.stringify(needle.slice(0, 120))}`);
  if (source.indexOf(needle, at + 1) >= 0) throw new Error(`${key}: the anchor is not unique`);
  return at;
}

export function oneLine(source: string, key: string, needle: string, replacement: string): Edit {
  const at = unique(source, needle, key);
  return { key, start: at, end: at + needle.length, replacement };
}

// an insertion after an exact anchor, the anchor itself unchanged
export function insertAfter(source: string, key: string, anchor: string, insertion: string): Edit {
  const at = unique(source, anchor, key);
  const end = at + anchor.length;
  return { key, start: end, end, replacement: insertion };
}

interface MaskSpan {
  start: number;
  end: number;
  nameAt: number;
}

// the object literal a mask name opens: the nearest '  {' line before it through the next
// '  },' line after it, the arrays' uniform two-space layout
export function maskSpan(source: string, name: string): MaskSpan {
  const key = `mask ${name}`;
  const nameAt = unique(source, `name: '${name}'`, key);
  const open = source.lastIndexOf('\n  {', nameAt);
  if (open < 0) throw new Error(`${key}: no object opening before its name`);
  const close = source.indexOf('\n  },\n', nameAt);
  if (close < 0) throw new Error(`${key}: no object close after its name`);
  return { start: open + 1, end: close + '\n  },\n'.length, nameAt };
}

// the detection taken out: the whole mask object removed from its array
export function maskRemoval(source: string, name: string): Edit {
  const span = maskSpan(source, name);
  return { key: `mask ${name}`, start: span.start, end: span.end, replacement: '' };
}

// the narrowed mask widened back to its old reach: one anchor inside the mask object changed
export function maskWiden(source: string, name: string, needle: string, replacement: string): Edit {
  const span = maskSpan(source, name);
  const body = source.slice(span.start, span.end);
  const at = unique(body, needle, `mask ${name}`);
  const start = span.start + at;
  return { key: `mask ${name}`, start, end: start + needle.length, replacement };
}

export function writeCopy(run: PlantRun, edit: Edit, name: string): string {
  const path = join(run.dir, `${name}.ts`);
  writeFileSync(path, applyEdit(SOURCE, edit));
  return path;
}

export function writeDecoy(run: PlantRun): string {
  const path = join(run.dir, 'decoy.ts');
  writeFileSync(path, `${SOURCE}\n// the decoy: a copy with no detection removed\n`);
  return path;
}
