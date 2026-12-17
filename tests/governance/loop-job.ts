import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { codeLines, sourceKey } from './rust-lines';
import { walk } from './walk';

// The loop-job census's reader (loop-job.test.ts holds its cases): the shared loop carries a job
// through its decision, turn, landing, and answer, and a job tells it through its own functions,
// so the loop's sources outside their tests name no case of the job. The cases are read from the
// core's own Job enum, never a list that could drift from it; a comment, a string, a char
// literal, and a #[cfg(test)] module carry no site.

export const LOOP = 'base/crates/ctx-loop';
export const SRC = `${LOOP}/src`;
export const JOB = 'base/crates/ctx-core/src/job.rs';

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
export type Scan = { scanned: string[]; hits: Hit[]; remainder: string[] };

export function scan(root: string, cases: readonly string[], folder = SRC): Scan {
  const regex = rule(cases);
  const files = walk(join(root, folder)).filter((f) => f.endsWith('.rs'));
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const remainder: string[] = [];
  for (const file of files) {
    scanned.push(sourceKey(root, file));
    for (const l of codeLines(root, file)) {
      const code = z(l.text).replace(/\/\/.*$/, '');
      if (!regex.test(code)) continue;
      hits.push({ file: l.file, at: l.at, text: l.text });
      remainder.push(`${l.file}:${l.at}: ${l.text}`);
    }
  }
  return { scanned, hits, remainder };
}
