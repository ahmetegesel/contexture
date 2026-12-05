import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { POSIX_REASONS, type PosixKind } from '../support/posix';

// The posix-only scan: one place that says what a POSIX-only test source looks like, so the
// census can refuse a marker-bearing case whose skip is missing and the skip helper can state
// its four reasons. It lives beside the census test, not in it, so the scanner's own source is
// never a subject of its scan.
export const KINDS = Object.keys(POSIX_REASONS) as PosixKind[];

export const MARKERS: Record<PosixKind, readonly RegExp[]> = {
  // a test driver that spawns a POSIX shell, or sources one through the sh helpers
  sh: [
    /\bexec\s*\(\s*['"](sh|bash|dash|ksh)['"]/,
    /\bspawn\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bspawnSync\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bexecFileSync\s*\(\s*['"](sh|bash|dash)['"]/,
    /\blaunch\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bshFunction\s*\(/,
    /\bmoduleCall\s*\(/,
    /['"]\/bin\/(sh|bash)['"]/,
  ],
  // a mode written or changed: an executable fixture, a read-only plant, a preserved mode
  modes: [/\b0o[0-7]{3}\b/, /\bchmodSync\s*\(/, /\bchmod\s/],
  // a signal to a process or a group, and the tests that name one
  signals: [/\bprocess\.kill\s*\(/, /\bSIG(TERM|KILL|INT|HUP|QUIT)\b/, /\bgroup:\s*true\b/, /\.signal\s*\(/],
  // the shell and engine signal exit tiers
  exits: [/\b(129|130|143)\b/],
};

export function classify(source: string): PosixKind[] {
  return KINDS.filter((kind) => MARKERS[kind].some((marker) => marker.test(source)));
}

const CALLS = /\bposixOnly\(([^)]*)\)/g;
const QUOTED = /['"]([a-z]+)['"]/g;

const named = (source: string): string[] => [...source.matchAll(CALLS)].flatMap((call) => [...(call[1] ?? '').matchAll(QUOTED)].map((q) => q[1] ?? ''));

const vitestNames = (source: string): string[] => {
  const line = /^import \{([^}]*)\} from 'vitest';$/m.exec(source);
  return line === null ? [] : line[1]!.split(',').map((n) => n.trim()).filter(Boolean);
};

export interface Row {
  file: string;
  kinds: PosixKind[];
  reasons: string[];
}

export interface Problem {
  file: string;
  problem: string;
}

function walk(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...walk(p));
    else if (name.endsWith('.test.ts')) out.push(p);
  }
  return out;
}

// scan: every test source under <root>/tests, its POSIX kinds, the reasons its posixOnly calls
// name, and every file where the two disagree or the helper is not the one making describe/it
export function scan(root: string): { marked: Row[]; problems: Problem[] } {
  const marked: Row[] = [];
  const problems: Problem[] = [];
  for (const file of walk(join(root, 'tests'))) {
    const rel = relative(root, file);
    const source = readFileSync(file, 'utf8');
    const kinds = classify(source);
    const reasons = named(source);
    const unknown = reasons.filter((r) => !KINDS.some((k) => k === r));
    if (kinds.length === 0) {
      if (reasons.length > 0) problems.push({ file: rel, problem: `names a POSIX reason (${reasons.join(', ')}) its source does not carry` });
      continue;
    }
    marked.push({ file: rel, kinds, reasons });
    if (reasons.length === 0) {
      problems.push({ file: rel, problem: `POSIX-only (${kinds.join(', ')}) without a posixOnly reason` });
      continue;
    }
    if (unknown.length > 0) problems.push({ file: rel, problem: `names unknown POSIX reason${unknown.length > 1 ? 's' : ''} ${unknown.join(', ')}` });
    const missing = kinds.filter((k) => !reasons.includes(k));
    if (missing.length > 0) problems.push({ file: rel, problem: `POSIX-only (${kinds.join(', ')}) names no reason for ${missing.join(', ')}` });
    const extra = reasons.filter((r) => KINDS.some((k) => k === r) && !kinds.includes(r as PosixKind));
    if (extra.length > 0) problems.push({ file: rel, problem: `names reason${extra.length > 1 ? 's' : ''} ${extra.join(', ')} its source does not carry` });
    const stillImported = vitestNames(source).filter((n) => n === 'describe' || n === 'it');
    if (stillImported.length > 0) problems.push({ file: rel, problem: `imports ${stillImported.join(' and ')} from vitest beside the helper, so the helper cannot skip the file` });
  }
  return { marked, problems };
}
