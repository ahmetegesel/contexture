import { mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { expect, describe, it } from 'vitest';
import { ctx } from '../support/ctx';
import { fileKey } from '../support/keys';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { kids, text, walk } from './walk';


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
];
const FLOOR_FILES = 60;
const FLOOR_CTX = 120;
const FLOOR_CHANGELOG = 20;

const SKIP = (path: string): boolean => {
  const key = fileKey(path);
  return /\/\.contexture\/(ctx|ctx\.exe)$/.test(key) || /\/\.contexture\/tmp(\/|$)/.test(key) || /\/node_modules(\/|$)/.test(key);
};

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
      const rel = fileKey(relative(root, file));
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
  it('the shipped roots, the builtin help and the scripts carry no in-drawer literal above the file and ctx floors, and the changelog is the one file-wide save', () => {
    const r = scan(ROOT);
    const floors: Record<string, number> = {
      'the drawer payload': 12,
      'the guides': 8,
      'the extension READMEs': 5,
      'the extension trees': 10,
      'the builtin help and authoring data': 25,
    };
    for (const [name, floor] of Object.entries(floors)) expect(r.counts[name], `${name} scanned too few files`).toBeGreaterThanOrEqual(floor);
    expect(r.files).toBeGreaterThanOrEqual(FLOOR_FILES);
    expect(r.ctxTokens).toBeGreaterThanOrEqual(FLOOR_CTX);
    expect(r.remainder.join('\n')).toBe('');
    expect(r.allowed).toBeGreaterThanOrEqual(FLOOR_CHANGELOG);
    expect(r.flagged).toBe(r.allowed);
    expect(FILE_ALLOW.map(([f]) => f)).toEqual(['CHANGELOG.md']);
  });

  it('the guide plant reads red with one remainder', () => {
    const file = planted('docs/modules.md', 'Run .contexture/ctx compose before the boot.');
    const r = fileHits('docs/modules.md', text(file));
    expect(r.remainder).toHaveLength(1);
    expect(r.remainder[0]).toContain('.contexture/ctx compose');
  });

  it('the law fragment plant reads red', () => {
    const file = planted('base/.contexture/laws/core.md', '  planted: run .contexture/ctx compose');
    const r = fileHits('base/.contexture/laws/core.md', text(file));
    expect(r.remainder).toHaveLength(1);
  });












  it('the lane prompt plant reads red in the prompt scanner', () => {
    const body = 'You are a dispatched subagent working lane x of unit y. Your full brief is the lane recipe: .contexture/ctx lane show y x recipe\n';
    expect(scanBody(body)).toHaveLength(1);
    expect(scanBody('read it first and follow it exactly: ctx lane show y x recipe')).toEqual([]);
  });

  it('the changelog is file-wide green, and the exact row machinery proves a changed line red', () => {
    const plantedChangelog = planted('CHANGELOG.md', 'a planted historical .contexture/ctx line');
    expect(fileHits('CHANGELOG.md', text(plantedChangelog)).remainder).toEqual([]);
    const line = 'workspace-migrate: the shell era drawer at .contexture/ctx is served to ctx migrate';
    const rows: [string, string, string][] = [['docs/modules.md', line, 'a synthetic exact row']];
    expect(allowLine('docs/modules.md', line, rows)).toBe(true);
    expect(allowLine('docs/modules.md', `${line} changed`, rows)).toBe(false);
    expect(fileHits('docs/modules.md', line, rows).remainder).toEqual([]);
  });

  it('a CRLF copy of a guide reads red, so the read is line-ending tolerant', () => {
    const file = planted('docs/modules.md', 'Run .contexture/ctx compose before the boot.', true);
    expect(text(file)).toContain('\r\n');
    expect(fileHits('docs/modules.md', text(file)).remainder).toHaveLength(1);
  });

  it('the scope stops at the shipped text: a format 0 fixture and a dev placement stay outside it', () => {
    const files = collect(ROOT).flatMap(([, list]) => list.map((f) => relative(ROOT, f)));
    expect(files).not.toContain('tests/base/init.test.ts');
    expect(files).not.toContain('tests/support/native.ts');
    expect(text(join(ROOT, 'tests/base/init.test.ts'))).toContain('.contexture/ctx');
  });

  it('a broken walk reads red on the file floor', () => {
    const short = scan(ROOT, ['the guides', 'the drawer payload', 'the extension trees', 'the builtin help and authoring data']);
    expect(short.files).toBeLessThan(FLOOR_FILES);
  });

  it('the exact rows are exact: the test guide dev placement is allowed, a changed line and a shell era line read red', () => {
    expect(ROW_ALLOW.map(([file]) => file)).toEqual([
      'tests/README.md',
      'tests/README.md',
      'base/crates/engine/src/migrate.rs',
      'base/crates/engine/src/migrate.rs',
    ]);
    for (const [file, line] of ROW_ALLOW) {
      expect(fileHits(file, line)).toEqual({ flagged: 1, remainder: [] });
      expect(fileHits(file, `${line} changed`).remainder).toHaveLength(1);
    }
    expect(fileHits('docs/modules.md', 'a shell era line at .contexture/ctx').remainder).toHaveLength(1);
  });

  it('the three output probes read green: help --all, the lane help and a scratch lane create, and a failing install refusal', async () => {
    const sb = stage('posix', 'machine-text-probes');
    const help = await ctx(sb, 'help', '--all');
    expect(help.code).toBe(0);
    expect(scanBody(help.stdout + help.stderr)).toEqual([]);

    const laneHelp = await ctx(sb, 'lane', 'help', 'create');
    expect(laneHelp.code).toBe(0);
    expect(scanBody(laneHelp.stdout + laneHelp.stderr)).toEqual([]);

    expect((await ctx(sb, 'unit', 'bootstrap', 'mt-probe', 'machine text probe')).code).toBe(0);
    const created = await ctx(
      sb,
      'lane',
      'create',
      'mt-probe',
      'mt-lane',
      '--goal=probe the machine text output; stop at the report',
      '--branch=the sandbox checkout at its seed',
      '--writes=read only',
      '--scope=probe the prompt; done when the output is scanned',
      '--report=OPEN :: nothing',
    );
    expect(created.code).toBe(0);
    expect(scanBody(created.stdout + created.stderr)).toEqual([]);
    const recipe = await ctx(sb, 'lane', 'show', 'mt-probe', 'mt-lane', 'recipe');
    expect(recipe.code).toBe(0);
    expect(scanBody(recipe.stdout + recipe.stderr)).toEqual([]);

    const refused = await ctx(sb, 'extension', 'install', './absent-extension');
    expect(refused.code).not.toBe(0);
    expect(scanBody(refused.stdout + refused.stderr)).toEqual([]);
  });
});
