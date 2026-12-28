import { lstatSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileKey } from '../support/keys';
import { POSIX_REASONS, type PosixKind } from '../support/posix';

// The posix-only scan: one place that says what a POSIX-only test source looks like, so the
// census can refuse a marker-bearing case whose skip is missing and the skip helper can state
// its four reasons. It lives beside the census test, not in it, so the scanner's own source is
// never a subject of its scan.
//
// Named limits: a MARKER hidden behind a shared helper or inside a data string is invisible
// unless the test source carries one of the call shapes above (the helper-mediated reach is
// covered for the known helpers, not for every abstraction); a raw skip whose title is a
// variable cannot be read and is reported nameless; a raw skip whose condition holds a closing
// parenthesis (a negated group) is not read, since the reader takes the simple `[^)]*` form;
// a file that calls posixOnly anywhere is not read for raw win32 skips, since the helper's own
// skipIf titles carry their reason at runtime, and such a file's vitest import is flagged by
// the helper check instead; the walk skips node_modules and never follows a symbolic link, so a
// linked test source outside the tracked tree is not counted.
export const KINDS = Object.keys(POSIX_REASONS) as PosixKind[];

// the suite's fixture driver is the thin second driver, a Rust program running the product file
// driver under another name and place, not the retired sh shell: its cases need POSIX file
// modes and signals, so the stage marker and the fixtureOnly helper both read as those two
// kinds, never as sh.
const FIXTURE = /\bstage(?:FormatOne)?\s*\(\s*['"]fixture['"]/;

export const MARKERS: Record<PosixKind, readonly RegExp[]> = {
  // a test driver that spawns a POSIX shell, or sources one through the sh helpers; and a shell
  // driver card written beside its driver path, quoted or through the `driver` variable
  sh: [
    /\bexec\s*\(\s*['"](sh|bash|dash|ksh)['"]/,
    /\bspawn\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bspawnSync\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bexecFileSync\s*\(\s*['"](sh|bash|dash)['"]/,
    /\blaunch\s*\(\s*['"](sh|bash|dash)['"]/,
    /\bshFunction\s*\(/,
    /\bmoduleCall\s*\(/,
    /['"]\/bin\/(sh|bash)['"]/,
    /['"]driver['"][\s\S]{0,200}?#!\s*\/bin\/sh\b/,
    /writeFileSync\(\s*driver\s*,\s*['"]#!\s*\/bin\/sh\b/,
  ],
  // a mode written or changed, or asserted through the shared helper: an executable fixture, a
  // read-only plant, a preserved mode, and isExec's stat mode read (the helper-mediated reach);
  // the fixture driver's cases are modes
  modes: [/\b0o[0-7]{3}\b/, /\bchmodSync\s*\(/, /\bchmod\s/, /\bisExec\s*\(/, FIXTURE],
  // a signal to a process or a group, and the tests that name one, SIGPIPE included; the
  // fixture driver's cases are signals
  signals: [/\bprocess\.kill\s*\(/, /\bSIG(TERM|KILL|INT|HUP|QUIT|PIPE)\b/, /\bgroup:\s*true\b/, /\.signal\s*\(/, FIXTURE],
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
// so the cross-platform cases in the same file still run on Windows. A file whose only POSIX
// evidence is a caseSkip call is still a marked file: the skip itself names the reason, and the
// case's facility may sit in a helper the source does not spell. The fixture driver is the suite's
// thin Rust second driver, so its cases are modes and signals, never sh.
const caseSkipped = (source: string): PosixKind[] => {
  const kinds: PosixKind[] = [];
  for (const call of stripComments(source).matchAll(/\bcaseSkip\(\s*CASE_SKIP_REASONS\.(sh|signals|modes|exits)\s*\)/g)) kinds.push(call[1] as PosixKind);
  if (/\bfixtureOnly\([\s\S]*?\bFIXTURE_DRIVER_REASON\b/.test(stripComments(source))) kinds.push('modes', 'signals');
  return kinds;
};

// a raw platform skip: it.skipIf(process.platform === 'win32')(...) and its describe twin. The
// census cannot read a reason out of a condition, so the title must carry one, the form the
// helper's own suffix prints: "(POSIX only: <reason>)". A literal title is the only readable
// form; a title in a variable is reported as nameless, the safe side of the check.
const RAW_SKIP = /\b(?:it|describe)\.skipIf\(\s*([^)]*)\)\s*\(\s*(['"])((?:\\.|(?!\2)[\s\S])*?)\2/g;
const RAW_REASON = /\(POSIX only: ([^)]+)\)/;
const rawSkipped = (source: string): { kinds: PosixKind[]; named: PosixKind[]; nameless: string[] } => {
  const found = { kinds: [] as PosixKind[], named: [] as PosixKind[], nameless: [] as string[] };
  const code = stripComments(source);
  // a whole-file posixOnly file's describe and it are the helper's, whose skipIf already appends
  // the reason to every title; only a file that did not take the helper carries a raw skip
  if (/\bposixOnly\s*\(/.test(code)) return found;
  for (const call of code.matchAll(RAW_SKIP)) {
    const condition = call[1] ?? '';
    if (!/\bwin32\b|\bWINDOWS\b/.test(condition)) continue;
    // the raw skip can carry any POSIX facility; the census's coarsest kind, sh, marks the file
    // as a POSIX-bearing mixed file, while the title's reason is the human answer
    found.kinds.push('sh');
    const title = call[3] ?? '';
    if (RAW_REASON.test(title)) found.named.push('sh');
    else found.nameless.push(title.trim() === '' ? 'its title is not a literal' : title.trim());
  }
  return found;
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

// the walk reads the tracked tree, never what an install left beside it: node_modules is skipped
// by name, and a symbolic link is never followed, so a self-link (the main checkout's
// tests/node_modules/node_modules) or a planted cycle is a non-entry instead of an ELOOP that
// fails the collection. A test source behind a symlink is not scanned; the tracked tree holds
// the real files.
function walk(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    if (name === 'node_modules') continue;
    const p = join(dir, name);
    const st = lstatSync(p);
    if (st.isSymbolicLink()) continue;
    if (st.isDirectory()) out.push(...walk(p));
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
    const whole = named(source);
    const per = caseSkipped(source);
    const raw = rawSkipped(source);
    // a caseSkip-only or raw-skip-only file is marked by its own per-case evidence, not only by
    // a source marker: the facility usually lives in the helper the case calls
    const kinds = [...new Set([...classify(source), ...per, ...raw.kinds])];
    const reasons = [...new Set([...whole, ...per, ...raw.named])];
    const unknown = whole.filter((r) => !KINDS.some((k) => k === r));
    if (kinds.length === 0) {
      if (whole.length > 0) problems.push({ file: rel, problem: `names a POSIX reason (${whole.join(', ')}) its source does not carry` });
      continue;
    }
    marked.push({ file: rel, kinds, reasons });
    if (raw.nameless.length > 0) {
      problems.push({ file: rel, problem: `a raw win32 skip does not name its POSIX reason: ${raw.nameless.join('; ')}` });
      continue;
    }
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
