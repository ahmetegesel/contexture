import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The loop-job census's reader (loop-job.test.ts holds its cases): the shared loop carries a job
// through its decision, turn, landing, and answer, and a job tells it through its own functions,
// so the loop's sources outside their tests name no case of the job, except the reference walk's
// own local read probes that build a read job for the loop's data door. The cases are read from
// the core's own Job enum, never a list that could drift from it; a comment, a string, a char
// literal, and a #[cfg(test)] module carry no site.

export const LOOP = 'base/crates/ctx-loop';
export const SRC = `${LOOP}/src`;
export const JOB = 'base/crates/ctx-core/src/job.rs';

export type Allow = { file: string; case: string; text: string; why: string };

// The reference walk's local probes answer the core's own owners in process through the loop's
// data door: each builds a read job and reads without a turn, a hook, or a child, while the
// loop's run matches on no case. Each site is exact by file, case, and source line, and a row no
// line holds reads dead, so the exception cannot outlive its sites.
export const ALLOW: readonly Allow[] = [
  {
    file: `${SRC}/address.rs`,
    case: 'RecordGet',
    text: 'let job = Job::RecordGet(RecordJob {',
    why: 'the unit owner probe reads one record through the data door in process, with no turn, no hook, and no child started',
  },
  {
    file: `${SRC}/address.rs`,
    case: 'Show',
    text: 'b"task" => Job::Show(Show {',
    why: 'the legacy unit probe reads one task through the data door in process, with no turn, no hook, and no child started',
  },
  {
    file: `${SRC}/address.rs`,
    case: 'EntryShow',
    text: 'b"entry" => Job::EntryShow(EntryShow {',
    why: 'the legacy unit probe reads one entry through the data door in process, with no turn, no hook, and no child started',
  },
  {
    file: `${SRC}/address.rs`,
    case: 'FindingShow',
    text: '_ => Job::FindingShow(FindingShow {',
    why: 'the legacy unit probe reads one finding through the data door in process, with no turn, no hook, and no child started',
  },
  {
    file: `${SRC}/address.rs`,
    case: 'LaneGet',
    text: 'let job = Job::LaneGet(LaneGet {',
    why: 'the legacy unit probe reads one lane artifact through the data door in process, with no turn, no hook, and no child started',
  },
  {
    file: `${SRC}/address.rs`,
    case: 'StoreGet',
    text: 'let job = Job::StoreGet(StoreGet {',
    why: 'the store owner probe reads one store record through the data door in process, with no turn, no hook, and no child started',
  },
];

// a case read as a path: Job::<Case>
export function rule(cases: readonly string[]): RegExp {
  return new RegExp(`\\bJob::(?:${cases.join('|')})\\b`);
}

// the Job enum's case names, read from its declaration; a renamed or missing enum throws, so the
// census cannot quietly scan for nothing
export function jobCases(root: string): string[] {
  const source = readFileSync(join(root, JOB), 'utf8');
  const open = /^pub enum Job \{$/m.exec(source);
  if (open === null) throw new Error(`${JOB} holds no 'pub enum Job {'`);
  const from = open.index + open[0].length;
  const close = source.indexOf('\n}', from);
  if (close < 0) throw new Error('the Job enum is not closed at column 0');
  const names = [...source.slice(from, close).matchAll(/^\s*([A-Z]\w*)\s*(?:[({,]|$)/gm)].map((m) => m[1]!);
  if (names.length === 0) throw new Error('the Job enum holds no case');
  return names;
}

// z: every string, byte string, raw string, and char literal blanked at its own length, so no
// pattern reads text inside one and a trailing comment still cuts where it did
function z(line: string): string {
  return line
    .replace(/b?r#*".*?"#*/g, (m) => ' '.repeat(m.length))
    .replace(/b?"(?:[^"\\]|\\.)*"/g, (m) => ' '.repeat(m.length))
    .replace(/'(?:\\.|[^'\\])'/g, '  ');
}

export type Hit = { file: string; at: number; text: string };
export type Scan = { scanned: string[]; hits: Hit[]; remainder: string[]; dead: string[] };

const key = (h: { file: string; text: string }): string => `${h.file}\n${h.text}`;

export function scan(
  root: string,
  cases: readonly string[],
  folder = SRC,
  rows: readonly Allow[] = ALLOW,
): Scan {
  const regex = rule(cases);
  const files = walk(join(root, folder)).filter((f) => f.endsWith('.rs'));
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const remainder: string[] = [];
  const allowed = new Map<string, Allow[]>();
  for (const r of rows) {
    const k = key(r);
    allowed.set(k, [...(allowed.get(k) ?? []), r]);
  }
  for (const file of files) {
    scanned.push(sourceKey(root, file));
    for (const l of codeLines(root, file)) {
      const code = z(l.text).replace(/\/\/.*$/, '');
      if (!regex.test(code)) continue;
      const hit: Hit = { file: l.file, at: l.at, text: l.text };
      hits.push(hit);
      const open = allowed.get(key(hit));
      if (open !== undefined && open.length > 0) open.shift();
      else remainder.push(`${l.file}:${l.at}: ${l.text}`);
    }
  }
  const dead = [...allowed.values()]
    .flat()
    .filter((r) => scanned.includes(r.file))
    .map((r) => `DEAD ${r.case} ${r.file}: ${r.text}`);
  return { scanned, hits, remainder, dead };
}
