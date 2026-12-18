import { mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { expect } from 'vitest';
import { ctx } from '../support/ctx';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { kids, text, walk } from './walk';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// the machine install names the runtime `ctx` on the PATH. This census forbids the in-drawer
// spelling in every shipped agent-facing surface: the loader, the law sources, the onboarding,
// the guides, the extension READMEs and scripts, the builtin help and authoring data, the lane
// create prompt, and the package refusals. The changelog is the one file-wide save, because
// every occurrence there is history; every later save is an exact file and line row added by the
// review that writes the line (workspace-migrate's shell-era rows), never a wildcard.
const MACHINE = /\.contexture[\\/]ctx(?:\.exe)?/;
const COMMENT = /^[ \t]*(\/\/|\/\*|\*)/;
const TEST_MODULE = /^#\[cfg\(test\)\]/;

const FILE_ALLOW: readonly [file: string, why: string][] = [
  ['CHANGELOG.md', 'the changelog history, every past name, the one file-wide save AC 4 names'],
];

// workspace-migrate's shell-era refusal lines join this list as exact rows, each with its reason.
// The repository test guide's dev placement is the same exactness: it names the build output the
// suite stages, which is not shipped text, and the line must change only through a review.
const ROW_ALLOW: readonly [file: string, line: string, why: string][] = [
  [
    'tests/README.md',
    "The product is a native binary (the engine and the storage core) plus the builtin modules it carries and the extensions' programs (the shipped extensions' verbs run as their own binaries; the worked example keeps its shell), and its failures are quiet: one edited filter branch, record rule, or lock path silently changes what every unit sees, and nothing errors when it does. This folder is the regression net: vitest projects written in TypeScript that run the shipped product as child processes, staged from `base/` and `extensions/` exactly as shipped, one area per project, so a change runs the tests of its own area in seconds and the whole suite before a release. The subject under test is the shipped core: every project stages the base (`base/`, with the seven placed storage and data paths as plain private copies in the suite's configured copy mode (the stage helpers default to hard links to the one built binary, or copies where a link cannot be made, and on macOS the Vitest configuration selects copy mode during a run because AppleSystemPolicy intermittently denies an exec of a shared inode whose link count or timestamps change; explicit link mode is pinned by placed-links), and no engine entry; a test that removes, renames, replaces, or retimes a placed tool stages in copy mode so the seven are plain private copies) and its modules, and runs the built binary (`target/release/ctx`; the dev tree also places it at `base/.contexture/ctx`), never the live drawer; the extension projects exercise each extension's own copy under `extensions/<name>/`, never the adopted copy in the live drawer, because the two drift. Every test stages its sandbox under the workspace's gitignored `.contexture/tmp/` (one run root per project run, a fresh folder per sandbox, never a fixed name) and keeps its locks, stores, and scratch inside it, because the files of a run execute in parallel and two runs may share the host.",
    'the repository test guide names the dev build placement the suite stages, outside the machine shape',
  ],
  [
    'tests/README.md',
    "- A law change (the core source, a module's laws or description, the composer, the loader) runs `bun run test:laws`; a loader or core-source change also runs `bun run test:governance` (the loader section census), and a composer change also `bun run test:engine`, whose `ctx compose` builtin cases pin the composer's usage refusal and its help; a change to a law source, and the release's own version stamp (line 1 of `base/AGENTS.md` and of the core source), regenerates `tests/laws/fixtures/base-only.golden` with the compose, never by hand: from the repository root, after `bun run build:native` from `tests/`, `base/.contexture/ctx compose && cp base/AGENTS.generated.md tests/laws/fixtures/base-only.golden` (`base/` composes the same inputs as the staged sandbox, and `base/AGENTS.generated.md` is gitignored; the project's base-only byte comparison and its golden-version check both read the golden), while an extension version bump moves no golden.",
    'the golden regeneration names the dev build placement; the command must run as written',
  ],
  [
    'base/crates/engine/src/migrate.rs',
    'const ENTRY: &[u8] = b".contexture/ctx";',
    'the format 0 step reads the shell era engine entry as its marker; the plan and refusals use the constant rather than repeating the path',
  ],
  [
    'base/crates/engine/src/migrate.rs',
    'const ENTRY_EXE: &[u8] = b".contexture/ctx.exe";',
    'the Windows copy of the shell era engine entry the format 0 step reads',
  ],
];

const EXTENSIONS = kids(join(ROOT, 'extensions'))
  .filter((p) => statSync(p).isDirectory())
  .map((p) => relative(ROOT, p));
const ENGINE_FILES = [
  'base/crates/engine/src/help_texts.rs',
  'base/crates/engine/src/lane_verbs/create.rs',
  'base/crates/engine/src/migrate.rs',
  'base/crates/engine/src/package/install.rs',
  'base/crates/engine/src/package/uninstall.rs',
  'base/crates/engine/src/extension_templates/sh/script',
  '.contexture/modules/ideas/scripts/ideas',
];
const FLOOR_FILES = 60;
const FLOOR_CTX = 120;
const FLOOR_CHANGELOG = 20;

const SKIP = (path: string): boolean =>
  /\/\.contexture\/(ctx|ctx\.exe)$/.test(path) || /\/\.contexture\/tmp(\/|$)/.test(path) || /\/node_modules(\/|$)/.test(path);

type Scan = {
  counts: Record<string, number>;
  files: number;
  ctxTokens: number;
  flagged: number;
  allowed: number;
  remainder: string[];
};

function collect(root: string, drop: readonly string[] = []): [string, string[]][] {
  const groups: [string, string[]][] = [
    ['root files', ['base/AGENTS.md', 'README.md', 'tests/README.md', 'install.ps1'].map((f) => join(root, f))],
    ['the drawer payload', walk(join(root, 'base/.contexture'), SKIP)],
    ['the guides', walk(join(root, 'docs'), SKIP).filter((f) => f.endsWith('.md'))],
    ['the extension READMEs', EXTENSIONS.map((e) => join(root, e, 'README.md'))],
    ['the extension trees', EXTENSIONS.flatMap((e) => walk(join(root, e, '.contexture'), SKIP))],
    ['the builtin help and authoring data', [...walk(join(root, 'base/crates/engine/src/builtin_data'), SKIP), ...walk(join(root, 'base/crates/ctx-loop/src/builtin_data'), SKIP), ...walk(join(root, 'base/crates/engine/src/package/guide'), SKIP)]],
    ['the engine strings', ENGINE_FILES.map((f) => join(root, f))],
    ['the changelog', [join(root, 'CHANGELOG.md')]],
  ];
  return groups.filter(([name]) => !drop.includes(name));
}

function rustBody(path: string): string[] {
  const lines = text(path).split('\n');
  const out: string[] = [];
  let tests = false;
  for (const line of lines) {
    if (TEST_MODULE.test(line)) tests = true;
    if (tests) continue;
    if (COMMENT.test(line)) continue;
    out.push(line);
  }
  return out;
}

function allowLine(rel: string, line: string, rows = ROW_ALLOW): boolean {
  return FILE_ALLOW.some(([f]) => f === rel) || rows.some(([f, l]) => f === rel && l === line);
}

function scan(root: string, drop: readonly string[] = [], rows = ROW_ALLOW): Scan {
  const groups = collect(root, drop);
  const out: Scan = { counts: {}, files: 0, ctxTokens: 0, flagged: 0, allowed: 0, remainder: [] };
  for (const [name, files] of groups) {
    out.counts[name] = files.length;
    out.files += files.length;
    for (const file of files) {
      const rel = relative(root, file);
      const lines = file.endsWith('.rs') ? rustBody(file) : text(file).split('\n');
      lines.forEach((raw, i) => {
        const line = raw.replace(/\r$/, '');
        if (/(^|[^.\w])ctx(\.exe)?\s/.test(line)) out.ctxTokens++;
        if (!MACHINE.test(line)) return;
        out.flagged++;
        if (allowLine(rel, line, rows)) {
          out.allowed++;
          return;
        }
        out.remainder.push(`${rel}:${i + 1}: ${line}`);
      });
    }
  }
  return out;
}

// one body of output (a help table, a printed prompt, a refusal) through the same line rule
function scanBody(body: string): string[] {
  const out: string[] = [];
  body.split('\n').forEach((raw, i) => {
    const line = raw.replace(/\r$/, '');
    if (MACHINE.test(line)) out.push(`${i + 1}: ${line}`);
  });
  return out;
}

function fileHits(rel: string, body: string, rows = ROW_ALLOW): { flagged: number; remainder: string[] } {
  const out = { flagged: 0, remainder: [] as string[] };
  body.split('\n').forEach((raw, i) => {
    const line = raw.replace(/\r$/, '');
    if (!MACHINE.test(line)) return;
    out.flagged++;
    if (!allowLine(rel, line, rows)) out.remainder.push(`${rel}:${i + 1}: ${line}`);
  });
  return out;
}

function planted(rel: string, line: string, crlf = false): string {
  const tree = sandbox('machine-text-plant');
  const file = join(tree, rel);
  mkdirSync(dirname(file), { recursive: true });
  let body = readFileSync(join(ROOT, rel), 'utf8');
  if (crlf) body = body.replace(/\r?\n/g, '\r\n');
  writeFileSync(file, `${body}${crlf ? '\r\n' : '\n'}${line}${crlf ? '\r\n' : '\n'}`);
  return file;
}

describe.concurrent('the machine text census: no shipped agent-facing surface names the in-drawer runtime', () => {































  it('the help plant reads red in the ctx help --all surface', async () => {
    const sb = stage('posix', 'machine-text-help-plant');
    const dir = join(sb, '.contexture/modules/mtplant');
    mkdirSync(join(dir, 'scripts'), { recursive: true });
    writeFileSync(join(dir, 'module'), '# summary: run .contexture/ctx compose in the planted module\n# command: mtplant scripts/mtplant\n');
    writeFileSync(join(dir, 'scripts/mtplant'), '#!/bin/sh\nprintf planted\n', { mode: 0o755 });
    const r = await ctx(sb, 'help', '--all');
    expect(r.code).toBe(0);
    expect(scanBody(r.stdout + r.stderr).length).toBeGreaterThanOrEqual(1);
  });


















































































});
