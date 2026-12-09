import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileKey } from '../support/keys';
import { POSIX_REASONS, type PosixKind } from '../support/posix';

// The posix-only scan: one place that says what a POSIX-only test source looks like, so the
// census can refuse a marker-bearing case whose skip is missing and the skip helper can state
// its four reasons. It lives beside the census test, not in it, so the scanner's own source is
// never a subject of its scan.
export const KINDS = Object.keys(POSIX_REASONS) as PosixKind[];

export const MARKERS: Record<PosixKind, readonly RegExp[]> = {
  // a test driver that spawns a POSIX shell, or sources one through the sh helpers; the shell
  // fixture driver staged by name; and a shell driver card written beside its driver path
  sh: [
    /\bexec\s*\(\s*['"](sh|bash|dash|ksh)['"]/,
    /\bspawn\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bspawnSync\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bexecFileSync\s*\(\s*['"](sh|bash|dash)['"]/,
    /\blaunch\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bshFunction\s*\(/,
    /\bmoduleCall\s*\(/,
    /['"]\/bin\/(sh|bash)['"]/,
    /\bstage\s*\(\s*['"]fixture['"]/,
    /['"]driver['"][\s\S]{0,200}?#!\s*\/bin\/sh\b/,
  ],
  // a mode written or changed, or asserted through the shared helper: an executable fixture, a
  // read-only plant, a preserved mode, and isExec's stat mode read (the helper-mediated reach)
  modes: [/\b0o[0-7]{3}\b/, /\bchmodSync\s*\(/, /\bchmod\s/, /\bisExec\s*\(/],
  // a signal to a process or a group, and the tests that name one, SIGPIPE included
  signals: [/\bprocess\.kill\s*\(/, /\bSIG(TERM|KILL|INT|HUP|QUIT|PIPE)\b/, /\bgroup:\s*true\b/, /\.signal\s*\(/],
  // the shell and engine signal exit tiers, 141 (SIGPIPE) among them
  exits: [/\b(129|130|141|143)\b/],
};

// a marker in prose is not the facility it names: the scanner reads code, never comments
const stripComments = (source: string): string => source.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/[^\n]*/g, '');

export function classify(source: string): PosixKind[] {
  const code = stripComments(source);
  return KINDS.filter((kind) => MARKERS[kind].some((marker) => marker.test(code)));
}

const CALLS = /\bposixOnly\(([^)]*)\)/g;
const QUOTED = /['"]([a-z]+)['"]/g;

const named = (source: string): string[] => [...stripComments(source).matchAll(CALLS)].flatMap((call) => [...(call[1] ?? '').matchAll(QUOTED)].map((q) => q[1] ?? ''));

// a mixed file names its POSIX cases one by one: caseSkip carries the reason constant, and the
// fixture driver's cases name FIXTURE_DRIVER_REASON through fixtureOnly. Both are per-case skips,
// so the cross-platform cases in the same file still run on Windows.
const caseSkipped = (source: string): PosixKind[] => {
  const kinds: PosixKind[] = [];
  for (const call of stripComments(source).matchAll(/\bcaseSkip\(\s*CASE_SKIP_REASONS\.(sh|signals|modes|exits)\s*\)/g)) kinds.push(call[1] as PosixKind);
  if (/\bfixtureOnly\([\s\S]*?\bFIXTURE_DRIVER_REASON\b/.test(stripComments(source))) kinds.push('sh');
  return kinds;
};

interface VitestImport {
  names: string[];
  namespace: boolean;
  default: boolean;
}

// every binding form vitest can be imported in: named (single or double quoted, multiline, aliased),
// namespace, and default. Any of them beside the helper can carry a describe or it the helper cannot skip.
const vitestImport = (source: string): VitestImport => {
  const found: VitestImport = { names: [], namespace: false, default: false };
  for (const match of stripComments(source).matchAll(/import\s+(?:type\s+)?([\s\S]*?)\s+from\s+['"]vitest['"]/g)) {
    const clause = match[1]!.trim();
    if (clause.startsWith('{')) {
      for (const part of clause.slice(1, clause.lastIndexOf('}')).split(',')) {
        const name = part.trim().replace(/^type\s+/, '').split(/\s+as\s+/)[0]!.trim();
        if (name !== '') found.names.push(name);
      }
    } else if (clause.startsWith('*')) {
      found.namespace = true;
    } else {
      found.default = true;
    }
  }
  return found;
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

// the one shared key normalizer lives in tests/support/keys.ts; this module re-exports it so the
// census keeps one name and one implementation
export { fileKey };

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
    const rel = fileKey(relative(root, file));
    const source = readFileSync(file, 'utf8');
    const kinds = classify(source);
    const whole = named(source);
    const per = caseSkipped(source).filter((k) => kinds.includes(k));
    const reasons = [...new Set([...whole, ...per])];
    const unknown = whole.filter((r) => !KINDS.some((k) => k === r));
    if (kinds.length === 0) {
      if (whole.length > 0) problems.push({ file: rel, problem: `names a POSIX reason (${whole.join(', ')}) its source does not carry` });
      continue;
    }
    marked.push({ file: rel, kinds, reasons });
    if (reasons.length === 0) {
      problems.push({ file: rel, problem: `POSIX-only (${kinds.join(', ')}) without a covering reason` });
      continue;
    }
    if (unknown.length > 0) problems.push({ file: rel, problem: `names unknown POSIX reason${unknown.length > 1 ? 's' : ''} ${unknown.join(', ')}` });
    const missing = kinds.filter((k) => !reasons.includes(k));
    if (missing.length > 0) problems.push({ file: rel, problem: `POSIX-only (${kinds.join(', ')}) names no reason for ${missing.join(', ')}` });
    const extra = whole.filter((r) => KINDS.some((k) => k === r) && !kinds.includes(r as PosixKind));
    if (extra.length > 0) problems.push({ file: rel, problem: `names reason${extra.length > 1 ? 's' : ''} ${extra.join(', ')} its source does not carry` });
    // a whole-file skip takes posixOnly, so a vitest describe or it beside it can escape the skip;
    // a mixed file keeps vitest's declarations for its cross-platform cases on purpose
    if (whole.length > 0) {
      const imported = vitestImport(source);
      if (imported.namespace) problems.push({ file: rel, problem: 'imports vitest as a namespace beside the helper, so the helper cannot skip the file' });
      if (imported.default) problems.push({ file: rel, problem: 'imports vitest as a default binding beside the helper, so the helper cannot skip the file' });
      const stillImported = imported.names.filter((n) => n === 'describe' || n === 'it');
      if (stillImported.length > 0) problems.push({ file: rel, problem: `imports ${stillImported.join(' and ')} from vitest beside the helper, so the helper cannot skip the file` });
    }
  }
  return { marked, problems };
}
