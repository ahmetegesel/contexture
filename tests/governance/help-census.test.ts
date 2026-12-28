import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { exec } from '../support/exec';
import { fileKey } from '../support/keys';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { verb, writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { kids } from './walk';

const AWKHELP = join(ROOT, 'tests/governance/awkhelp.awk');
const IDEAS = join(ROOT, '.contexture/modules/ideas');
// the shell verb scripts retired with their binaries: the unit data program is the one file
// left, and the AWKHELP instrument's plants prove it still reads a help arm red
const FILE_FLOOR = 1;
const VERB_FLOOR = 23;
const SUB_COUNT = 51;

const isFile = (f: string): boolean => statSync(f).isFile();
const scripts = (module: string): string[] => kids(join(module, 'scripts')).filter(isFile);

function censusModules(root = ROOT): string[] {
  return [
    ...kids(join(root, 'base/.contexture/modules')),
    join(root, '.contexture/modules/ideas'),
    ...kids(join(root, 'extensions')).flatMap((p) => kids(join(p, '.contexture/extensions/modules'))),
  ];
}

function censusFiles(root = ROOT): string[] {
  return censusModules(root)
    .flatMap(scripts)
    .filter((f) => !/\.(awk|grammar)$/.test(f));
}

// the commands a module manifest declares, the manifest form of the header census
function declared(module: string): number {
  const file = join(module, 'module');
  return existsSync(file) ? (readFileSync(file, 'utf8').match(/^# command: /gm) ?? []).length : 0;
}

const census = (files: readonly string[]) => exec('awk', ['-f', AWKHELP, ...files], { cwd: sandbox('help-census'), input: '' });

// the line numbers a help census names: the path before the number may hold a drive colon on
// Windows, so read the number by its own `:<n>: ` shape, never by splitting at the first colon
const found = (out: string): string[] =>
  out
    .split('\n')
    .filter((l) => /:\d+: /.test(l))
    .map((l) => /:(\d+): /.exec(l)![1]!);

function arms(stdout: string, root = ROOT): string[] {
  return stdout
    .split('\n')
    .filter((l) => /^\S+:\d+: /.test(l))
    .map((l) => {
      const m = /^(\S+):\d+: (.*)$/.exec(l)!;
      return `${fileKey(relative(root, m[1]!))}: ${m[2]}`;
    });
}

// no shipped verb declares the help hook, so the census plants one: a workspace module whose
// verb computes a manual in help mode, which keeps the hook cases below from going blind
const PLANTED_HOOK = 'hookplant manual';
const plantedHook = verb(
  'manual',
  'the planted help hook verb: a manual computed in help mode',
  [
    'if [ "${CTX_HELP:-}" = 1 ]; then',
    '  printf "The manual of ctx %s %s, computed in help mode.\\n" "$CTX_HELP_MODULE" "$CTX_HELP_VERB"',
    '  exit 0',
    'fi',
    'printf "manual\\n"',
  ].join('\n'),
  '# usage: ctx hookplant manual',
  '# help: the fixed line above the computed manual',
  '# help-from: code',
);

function staged(label: string): string {
  const sb = stage('posix', label);
  for (const p of kids(join(ROOT, 'extensions'))) if (existsSync(join(p, '.contexture'))) cpSync(join(p, '.contexture'), join(sb, '.contexture'), { recursive: true });
  if (existsSync(IDEAS)) cpSync(IDEAS, join(sb, '.contexture/modules/ideas'), { recursive: true });
  writeModule(sb, 'modules', 'hookplant', { manifest: '# summary: the help census plant\n', verbs: [plantedHook] });
  return sb;
}

const table = (help: string, head: string): string[] =>
  ((help.split(new RegExp(`^${head}:$`, 'm'))[1] ?? '').split(/\n\n/)[0] ?? '')
    .split('\n')
    .filter((l) => /^ {2}[a-z]/.test(l))
    .map((l) => l.trim().split(/ +/)[0]!);

async function verbs(sb: string): Promise<[string, string][]> {
  const out: [string, string][] = [];
  for (const m of table((await ctx(sb, 'help')).stdout, 'modules')) for (const v of table((await ctx(sb, m, 'help')).stdout, 'verbs')) out.push([m, v]);
  return out;
}

async function subcommands(sb: string, shipped: readonly [string, string][]): Promise<[string, string, string][]> {
  const out: [string, string, string][] = [];
  for (const [m, v] of shipped) for (const s of table((await ctx(sb, m, 'help', v)).stdout, 'subcommands')) out.push([m, v, s]);
  return out;
}

// every verb declaring the help hook (the shipped ones and the plant), as <module> <module dir> <verb>
function hooked(sb: string): [string, string, string][] {
  const roots = [join(sb, '.contexture/modules'), join(sb, '.contexture/extensions/modules')];
  return roots.flatMap((r) =>
    kids(r).flatMap((md) => {
      const name = fileKey(md).split('/').pop()!;
      const help = join(md, 'help');
      if (!existsSync(help)) return [];
      return kids(help)
        .filter(isFile)
        .filter((f) => /^help-from: code$/m.test(readFileSync(f, 'utf8')))
        .map((f): [string, string, string] => [name, md, fileKey(f).split('/').pop()!]);
    }),
  );
}

const direct = (sb: string, m: string, md: string, v: string) =>
  exec(join(md, 'scripts', v), [], {
    cwd: sb,
    input: '',
    env: { CTX_ROOT: sb, CTX_MODULE_DIR: md, CTX_BIN: join(sb, '.contexture/ctx'), CTX_SCRATCH_ROOT: sandbox('help-mode'), LC_ALL: 'C', CTX_HELP: '1', CTX_HELP_MODULE: m, CTX_HELP_VERB: v, CTX_HELP_SUB: '' },
  });

// the engine bounds a help hook's child at 20 s of wall clock (base/crates/engine/src/helphook.rs),
// moved from 5 s after the x64 host swing starved the planted hook twice: run 47945980045 crossed
// at 5,065 ms inside the old three-calls-per-verb fan-out, and run 48039190048 crossed again with
// this case's fan-out already at one hook verb at a time. The case keeps its own fan-out, the hook
// verbs one at a time and the rest four at a time, so the engine's bound keeps its headroom; a
// real hang still crosses it, and the engine project's slow1 case (tests/engine/help.test.ts)
// keeps that red. The three calls of a hook verb run in sequence for the same reason, and a plain
// verb's three stay concurrent inside its slot
const HOOK_FAN_OUT = 1;
const VERB_FAN_OUT = 4;

async function pooled<T>(items: readonly T[], limit: number, work: (item: T) => Promise<void>): Promise<void> {
  let next = 0;
  const lane = async (): Promise<void> => {
    for (let at = next++; at < items.length; at = next++) await work(items[at]!);
  };
  await Promise.all(Array.from({ length: Math.min(limit, items.length) }, lane));
}

describe.concurrent('the verb help census: the engine owns a sole -h or --help after every verb and every declared subcommand, so no verb script carries a help arm', () => {
  let sb: string;
  let shipped: [string, string][];
  let subs: [string, string, string][];
  beforeAll(async () => {
    sb = staged('help-census');
    shipped = await verbs(sb);
    subs = await subcommands(sb, shipped);
  });

  it('[the-engine-r7] over the census roots, private engines included, above the file and verb floors, no script carries a help arm', async () => {
    const files = censusFiles();
    expect(files.length).toBeGreaterThanOrEqual(FILE_FLOOR);
    const verbs = files.filter((f) => /^# summary: /m.test(readFileSync(f, 'utf8'))).length + censusModules().reduce((n, m) => n + declared(m), 0);
    expect(verbs).toBeGreaterThanOrEqual(VERB_FLOOR);
    const r = await census(files);
    expect(r.code).toBe(0);
    expect(arms(r.stdout)).toEqual([]);
    expect(r.stdout.trimEnd().split('\n').pop()).toBe(`files ${files.length} arms 0`);
  });

  it('[the-engine-r7, the-engine-r4] every declared subcommand\'s sole -h and --help print ctx <module> help <verb> <sub> byte for byte on stdout rc 0 with an empty stderr, its first line naming the subcommand', async () => {
    const per = (m: string, v: string): number => subs.filter(([a, b]) => a === m && b === v).length;
    expect([per('unit', 'entry'), per('unit', 'finding'), per('unit', 'lane'), per('unit', 'note'), per('unit', 'plan'), per('unit', 'scope'), per('unit', 'task'), per('unit', 'wait'), per('store', 'config'), per('ast-doc-graph', 'query')]).toEqual([3, 9, 3, 3, 2, 7, 8, 4, 5, 7]);
    expect(subs).toHaveLength(SUB_COUNT);
    const bad = (
      await Promise.all(
        subs.map(async ([m, v, s]) => {
          const [t, h, help] = await Promise.all([ctx(sb, m, 'help', v, s), ctx(sb, m, v, s, '-h'), ctx(sb, m, v, s, '--help')]);
          const head = t.code === 0 && t.stderr === '' && t.stdout.startsWith(`ctx ${m} ${v} ${s}`) ? [] : [`ctx ${m} help ${v} ${s}: rc ${t.code}: ${t.stderr.split('\n')[0]}`];
          return [...head, ...[h, help].flatMap((r, i) => (r.code === 0 && r.stderr === '' && r.stdout === t.stdout ? [] : [`ctx ${m} ${v} ${s} ${i ? '--help' : '-h'}: rc ${r.code}: ${r.stderr.split('\n')[0]}`]))];
        }),
      )
    ).flat();
    expect(bad).toEqual([]);
  });

  it('[the-engine-r4] a sectioned verb whose summary ends in a parenthesised list names its declared subcommands there in order, so the module table never drifts from the sections', async () => {
    const lists: [string, string, string][] = [];
    for (const mv of [...new Set(subs.map(([m, v]) => `${m} ${v}`))].sort()) {
      const [m = '', v = ''] = mv.split(' ');
      const summary = (await ctx(sb, m, 'help', v)).stdout.split('\n')[0] ?? '';
      const list = /\(([a-z][a-z0-9_-]*(?:, [a-z][a-z0-9_-]*)*)\)$/.exec(summary)?.[1];
      if (list !== undefined) lists.push([mv, list, subs.filter(([a, b]) => a === m && b === v).map(([, , s]) => s).join(', ')]);
    }
    expect(lists.map(([mv]) => mv)).toEqual(['store config', 'unit entry', 'unit finding', 'unit lane', 'unit note', 'unit plan', 'unit scope', 'unit task', 'unit wait']);
    expect(lists.filter(([, list, declared]) => list !== declared)).toEqual([]);
  });

  it('[the-engine-r7] a help arm planted in an extension module reads red under its extensions/ path', async () => {
    const rel = 'extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/scripts/probe-arm';
    const tree = sandbox('help-census-extension');
    const file = join(tree, rel);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, '#!/bin/sh\ncase "$1" in\n  --help|-h) x ;;\nesac\n');
    const r = await census([file]);
    expect(arms(r.stdout, tree)).toEqual([`${rel}:   --help|-h) x ;;`]);
  });

  it('[the-engine-r7] the census reads the seven planted help arms, blanks around a bar or before the paren included, and none of the five non help arms', async () => {
    const plant = put(
      join(sandbox('help-census-plant'), 'plant.sh'),
      [
        '  --help|-h) x ;;',
        '  "help") y ;;',
        'case "$1" in -h) z ;; esac',
        '  a) b ;; help|x) c ;;',
        '  "$x"|-h) d ;;',
        '  --help | -h) a ;;',
        '  -h|--help ) b ;;',
        '  --helpx|-hh) n ;;',
        '  # --help|-h) a comment',
        '  printf "-h)"',
        '  --json) j ;;',
        '  helper) h ;;',
        '',
      ].join('\n'),
    );
    const r = await census([plant]);
    expect(found(r.stdout)).toEqual(['1', '2', '3', '4', '5', '6', '7']);
    expect(r.stdout).toContain('files 1 arms 7');
  });

  it('[the-engine-r7] every listed verb\'s sole -h and --help print ctx <module> help <verb> byte for byte on stdout rc 0 with an empty stderr', async () => {
    expect(shipped.length).toBeGreaterThanOrEqual(VERB_FLOOR);
    for (const must of [PLANTED_HOOK, 'unit objective', 'lane create', 'rhythm show', 'store config', 'ideas add', 'docs search', 'ast-doc-graph query']) expect(shipped.map((s) => s.join(' '))).toContain(must);
    const hooks = new Set(hooked(sb).map(([m, , v]) => `${m} ${v}`));
    const check = async ([m, v]: [string, string]): Promise<string[]> => {
      const [t, h, help] = hooks.has(`${m} ${v}`)
        ? [await ctx(sb, m, 'help', v), await ctx(sb, m, v, '-h'), await ctx(sb, m, v, '--help')]
        : await Promise.all([ctx(sb, m, 'help', v), ctx(sb, m, v, '-h'), ctx(sb, m, v, '--help')]);
      return [h, help].flatMap((r, i) => (t.code === 0 && r.code === 0 && r.stderr === '' && r.stdout === t.stdout ? [] : [`ctx ${m} ${v} ${i ? '--help' : '-h'}: rc ${r.code}: ${r.stderr.split('\n')[0]}`]));
    };
    const bad: string[] = [];
    await pooled(shipped.filter(([m, v]) => hooks.has(`${m} ${v}`)), HOOK_FAN_OUT, async (mv) => {
      bad.push(...(await check(mv)));
    });
    await pooled(shipped.filter(([m, v]) => !hooks.has(`${m} ${v}`)), VERB_FAN_OUT, async (mv) => {
      bad.push(...(await check(mv)));
    });
    expect(bad).toEqual([]);
  });

  // the direct run starts the module's own sh script by its path: a POSIX sh fixture the
  // Windows host cannot spawn without its interpreter, while the host's help dispatch path
  // (the cases above) already proves the hook through the product's own launcher
  const { it: shIt } = caseSkip(CASE_SKIP_REASONS.sh);
  shIt('[the-engine-r7, modules-r2] every verb declaring the help hook, the planted one among them, run directly in help mode, exits 0 with an empty stderr, its stdout the tail ctx <module> help <verb> prints after the table; a plant without the line yields no tail', async () => {
    const hooks = hooked(sb);
    expect(hooks.map(([m, , v]) => `${m} ${v}`)).toContain(PLANTED_HOOK);
    const plain = staged('help-census-plain');
    for (const [m, md, v] of hooks) {
      const [full, run] = await Promise.all([ctx(sb, m, 'help', v), direct(sb, m, md, v)]);
      expect([run.code, run.stderr], `${m} ${v}`).toEqual([0, '']);
      expect(run.stdout.length, `${m} ${v}`).toBeGreaterThan(0);
      const file = join(plain, relative(sb, md), 'help', v);
      writeFileSync(file, readFileSync(file, 'utf8').replace(/^help-from: code\n/m, ''));
      const bare = await ctx(plain, m, 'help', v);
      expect([bare.code, bare.stderr]).toEqual([0, '']);
      expect(full.stdout).toBe(`${bare.stdout}\n${run.stdout}`);
      expect(bare.stdout).not.toContain(run.stdout.split('\n')[0]!);
    }
  });

  it('[the-engine-r7] a scratch workspace\'s git status and store listing are unchanged after every hook verb\'s -h', async () => {
    const w = staged('help-census-quiet');
    writeFileSync(join(w, '.gitignore'), '.contexture/tmp/\n');
    const git = (...args: string[]) => exec('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], { cwd: w, input: '' });
    expect((await git('init', '-q')).code).toBe(0);
    expect((await git('add', '-A')).code).toBe(0);
    expect((await git('commit', '-q', '-m', 'stage')).code).toBe(0);
    const listing = async () => [(await ctx(w, 'store', 'list', 'containers')).stdout, (await ctx(w, 'unit', 'list')).stdout];
    const before = await listing();
    const hooks = hooked(w);
    expect(hooks.length).toBeGreaterThan(0);
    for (const [m, , v] of hooks) expect((await ctx(w, m, v, '-h')).code).toBe(0);
    expect((await git('status', '--porcelain')).stdout).toBe('');
    expect(await listing()).toEqual(before);
  });
});
