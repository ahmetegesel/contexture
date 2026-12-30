import {
  appendFileSync,
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec, type Run } from '../support/exec';
import { FALLBACK_ROOT, lockPath, moveMarker, RECORD_ROOT } from '../support/drawer';
import { sandbox } from '../support/sandbox';
import { plantShellRuntime, shellCtx, shellEra, shellRelease } from '../support/shell-era';
import { stageFormatOne } from '../support/stage';
import { put, putExec, treeState } from '../support/tree';

const WINDOWS = process.platform === 'win32';
// A full format 0 migrate takes the storage freeze and drains 20 quiet rounds, asking the source
// driver storage.healths once per round: 20 sequential driver child starts plus 19 quiet sleeps.
// On the x64-2 Windows runner the same product and test body spanned 11.0 s, 118.2 s and over
// 180 s across rounds, so the two full format 0 migrate calls of the LF-block case take a local
// 300 s bound each and the case 720 s (two calls plus three shellEra fixtures and the plan
// refusal, which pays no freeze); a stuck migrate still fails loudly at 300 s.
const FORMAT_ZERO_MIGRATE_TIMEOUT_MS = 300_000;
const LF_CASE_TIMEOUT_MS = 720_000;

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}, timeout?: number): Promise<Run> =>
  exec(CTX, args, timeout === undefined ? { cwd: sb, env } : { cwd: sb, env, timeout });
const config = (sb: string): string => readFileSync(join(sb, '.contexture/config'), 'utf8');
const journal = (sb: string, unit = 'u1'): string => join(sb, RECORD_ROOT, unit, 'journal.md');
const backups = (sb: string): string[] =>
  existsSync(join(sb, '.contexture/backups'))
    ? readdirSync(join(sb, '.contexture/backups')).filter((n) => n.startsWith('migrate-'))
    : [];
const resolver = (sb: string): string =>
  join(sb, '.contexture/storage/scripts', WINDOWS ? 'driver-resolver.exe' : 'driver-resolver');
// the drawer's one absolute runtime anchor and the seven entries that follow it: each entry's
// link target is its own relative path to the anchor, so moving the binary re-points one link
const ANCHOR_LINKS: readonly [string, string][] = [
  ['.contexture/storage/scripts/driver-resolver', '../../runtime'],
  ['.contexture/storage/scripts/store-data', '../../runtime'],
  ['.contexture/storage/scripts/store-clear', '../../runtime'],
  ['.contexture/storage/scripts/store-move', '../../runtime'],
  ['.contexture/storage/scripts/driver-behavior', '../../runtime'],
  ['.contexture/storage/drivers/posix/driver', '../../../runtime'],
  ['.contexture/modules/unit/scripts/data', '../../../runtime'],
];
// the Windows anchor is one runtime.exe copy and the seven entries as hard links or copies, each
// carrying the host suffix on its last segment; the unix anchor is the one absolute link
const anchorFile = join('.contexture', WINDOWS ? 'runtime.exe' : 'runtime');
const entryFile = (rel: string): string => (WINDOWS ? `${rel}.exe` : rel);
const SHIPPED_NAMES = ['docs-discipline', 'ast-doc-graph', 'git', 'starter-rhythms', 'toolchain-filters'];
// the format 0 step's run summary: the five shipped shell extensions are left uninstalled out of
// scope on Windows and named by their own lines; the summary names their count only when the run
// met them, so a resumed run that already left them carries no clause
const extensionsLine = (reinstalled: number, unmet: number, outOfScope = WINDOWS ? 5 : 0): string =>
  `format-0 extensions: ${reinstalled} reinstalled, ${unmet} left uninstalled for an unmet need` +
  (outOfScope > 0
    ? `, ${outOfScope} left uninstalled out of scope on Windows (their data kept)`
    : '');
const recordField = (sb: string, name: string, field: string): string | undefined =>
  new RegExp(`^${field} (.+)$`, 'm').exec(
    readFileSync(join(sb, '.contexture/extensions/.state', `${name}.files`), 'utf8'),
  )?.[1];
const recordVersion = (sb: string, name: string): string | undefined =>
  recordField(sb, name, 'version')?.replace(/\r$/, '');
const recordKind = (sb: string, name: string): string | undefined =>
  recordField(sb, name, 'kind')?.replace(/\r$/, '');

const entry = (slug: string, ref: string): string =>
  `\n@entry ${slug}\n  ANCHOR: A1\n  WHAT: "an old pointer"\n  THREAD: none\n  REF: "${ref}"\n`;

// the runtime copies the format 0 step backs up, relative to the drawer's .contexture
const RUNTIME_COPIES: readonly string[] = [
  'ctx',
  'storage/scripts/store-data',
  'storage/scripts/driver-resolver',
  'storage/scripts/store-clear',
  'storage/scripts/store-move',
  'storage/scripts/driver-behavior',
  'storage/drivers/posix/driver',
  'modules/unit/scripts/data',
  'modules/unit/module',
  'modules/lane/module',
  'modules/rhythm/module',
  'modules/store/module',
  'laws/core.md',
  'ONBOARDING.md',
  'catalog/catalog',
];

// A workspace module in its own folder: an ordinary one declares its verb in the manifest; the
// unported one carries the shell era config verb that sources config-lib for config_owner_verb.
function writeWorkspaceModule(sb: string, name: string, unported: boolean): void {
  const dir = join(sb, '.contexture/modules', name);
  mkdirSync(join(dir, 'scripts'), { recursive: true });
  mkdirSync(join(dir, 'help'), { recursive: true });
  writeFileSync(
    join(dir, 'module'),
    `# summary: the ${name} workspace module\n# version: 0.1.0\n# command: list scripts/list\n`,
  );
  writeFileSync(join(dir, 'help/list'), `lists the ${name} probe\n`);
  putExec(join(dir, 'scripts/list'), '#!/bin/sh\nprintf "%s\\n" "${CTX_MODULE:-notes}"\n');
  if (unported) {
    putExec(
      join(dir, 'scripts/config'),
      '#!/bin/sh\n[ -f "$CTX_ROOT/.contexture/config-lib" ] && . "$CTX_ROOT/.contexture/config-lib"\nconfig_owner_verb notes "ctx notes config" "" "$@"\n',
    );
  }
}

async function unit(sb: string, name = 'u1'): Promise<void> {
  const r = await exec(shellCtx(sb), ['unit', 'bootstrap', name, 'probe'], { cwd: sb });
  expect(r.code, r.stderr).toBe(0);
}

// A format 1 workspace before any record write: the old-document unit the format 1 gate refuses
// to create through ctx, planted directly so the migration reads it.
function plantOldUnit(sb: string, name = 'u1'): void {
  const dir = join(sb, RECORD_ROOT, name);
  put(join(dir, 'state.md'), `status: ACTIVE\ncurrent_anchor: A1\nobjective: "${name} objective"\nrepos: [contexture]\n`);
  put(join(dir, 'backlog.md'), '@task open-task\n  STATUS: TODO\n  OBJECTIVE: "Open task"\n');
  put(join(dir, 'knowledge.md'), '@finding OPEN_ONE\n  SUMMARY ::\n    an open finding\n');
  put(join(dir, 'journal.md'), '@anchor A1\n\n@entry 2026-12-25-entry-1\n  ANCHOR: A1\n  WHAT: "an old entry"\n  THREAD: none\n');
}

async function version(sb: string): Promise<string> {
  const r = await run(sb, ['--version']);
  expect(r.code).toBe(0);
  return r.stdout.trim().replace(/^ctx /, '');
}

describe('ctx migrate: the plan and the dry run', () => {
  it('prints the plan and each step changes and writes nothing', async () => {
    const sb = stageFormatOne('posix', 'migrate-dry');
    plantOldUnit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const before = treeState(join(sb, '.contexture'));
    const r = await run(sb, ['migrate', '--dry-run']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('ctx migrate: plan (record.format 1, written by no ctx yet)');
    expect(r.stdout).toContain('step pointer-rewrite: 1 old pointer in 1 artifacts (u1/journal: 1)');
    expect(r.stdout).toContain('step record-format: write record.format 2 and record.written-by ctx');
    expect(r.stdout).not.toContain('step runtime-anchor');
    expect(r.stdout).toContain('dry run: 4 steps, nothing written');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);
    expect(readFileSync(journal(sb), 'utf8')).toContain('REF: "journal#old"');
  });

  it("leaves a dead writer's batch untouched, so the dry run writes nothing", async () => {
    const sb = stageFormatOne('posix', 'migrate-dry-dead');
    plantOldUnit(sb);
    const planted = join(sb, RECORD_ROOT, 'u1/planted.txt');
    put(planted, 'planted\n');
    const stageDir = join(sb, '.contexture/tmp/store-batch.dry-read');
    put(join(stageDir, 'log'), `posix-batch 1 99999999 unit ${sb}\np - ${RECORD_ROOT}/u1/planted.txt\n`);
    const before = treeState(join(sb, '.contexture'));
    const r = await run(sb, ['migrate', '--dry-run']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(existsSync(planted)).toBe(true);
    expect(existsSync(stageDir)).toBe(true);
  });

  it('answers --help without a plan', async () => {
    const sb = stageFormatOne('posix', 'migrate-help');
    const r = await run(sb, ['migrate', '--help']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('usage: ctx migrate [--dry-run]');
  });
});

describe('ctx migrate: the run, the backup and the stamp', () => {
  it('rewrites the pointer, backs the old bytes up, and stamps the format with the writing ctx', async () => {
    const sb = stageFormatOne('posix', 'migrate-run');
    plantOldUnit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const ctxVersion = await version(sb);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain(`migrated: 4 steps; record.format 2, written by ctx ${ctxVersion}`);
    // the pointer rewrite changed the old journal after the run's backup, so cleanup leaves it named
    expect(existsSync(journal(sb))).toBe(true);
    expect(r.stdout).toContain(
      'records-cleanup: left old document u1/journal in place: its record stands and the backup holds no byte-equal copy',
    );
    expect(r.stdout).toContain(
      'records-cleanup: removed 3 old documents and 0 old rhythm files after the switch; the backup holds them; left 1 in place',
    );
    expect(config(sb)).toContain('record.format: 2');
    expect(config(sb)).toContain(`record.written-by: ${ctxVersion}`);
    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = join(sb, '.contexture/backups', made[0]);
    expect(readFileSync(join(kept, 'files/u1/journal.md'), 'utf8')).toContain('REF: "journal#old"');
    expect(readFileSync(join(kept, 'MANIFEST'), 'utf8')).toContain(`ctx: ${ctxVersion}`);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    const load = await run(sb, ['unit', 'load', 'u1']);
    expect([load.code, load.stderr]).toEqual([0, '']);
  });

  it('moves a unit still in the deprecated root whole and removes the emptied root', async () => {
    const sb = stageFormatOne('posix', 'migrate-root');
    plantOldUnit(sb);
    put(join(sb, FALLBACK_ROOT, 'u2/state.md'), 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "fallback"\nrepos: []\n');
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.stdout).toContain('step root-move: check 2 units; 1 in the deprecated root (u2)');
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u2/state.md'))).toBe(true);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('root-move: 2 units checked, 1 moved out of the deprecated root');
    expect(existsSync(join(sb, RECORD_ROOT, 'u2.md'))).toBe(true);
    expect(existsSync(join(sb, FALLBACK_ROOT))).toBe(false);
  });

  it('refuses a unit held in both roots and moves nothing of it', async () => {
    const sb = stageFormatOne('posix', 'migrate-root-conflict');
    plantOldUnit(sb);
    put(join(sb, FALLBACK_ROOT, 'u1/state.md'), 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "both"\nrepos: []\n');
    put(join(sb, FALLBACK_ROOT, 'u2/state.md'), 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "fallback"\nrepos: []\n');
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("key prefix 'u1/' is held in both roots");
    expect(r.stderr).toContain('ERR_ENTITY_EXISTS');
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u2/state.md'))).toBe(true);
  });

  it('refuses a unit held in both roots alone, with no fallback unit to trigger the step', async () => {
    const sb = stageFormatOne('posix', 'migrate-root-both-alone');
    plantOldUnit(sb);
    mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
    cpSync(join(sb, RECORD_ROOT, 'u1'), join(sb, FALLBACK_ROOT, 'u1'), { recursive: true });
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('a unit held in both roots (u1)');
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("key prefix 'u1/' is held in both roots");
    expect(r.stderr).toContain('ERR_ENTITY_EXISTS');
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(true);
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u1/state.md'))).toBe(true);
  });

  it('refuses before moving an earlier fallback unit when a later unit is held in both roots', async () => {
    const sb = stageFormatOne('posix', 'migrate-root-both-later');
    plantOldUnit(sb);
    mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
    cpSync(join(sb, RECORD_ROOT, 'u1'), join(sb, FALLBACK_ROOT, 'u0'), { recursive: true });
    cpSync(join(sb, RECORD_ROOT, 'u1'), join(sb, RECORD_ROOT, 'u2'), { recursive: true });
    cpSync(join(sb, RECORD_ROOT, 'u1'), join(sb, FALLBACK_ROOT, 'u2'), { recursive: true });
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("key prefix 'u2/' is held in both roots");
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u0/state.md'))).toBe(true);
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u2/state.md'))).toBe(true);
  });
});

describe('ctx migrate: the freeze', () => {
  it('reports and clears a dead holder before the run', async () => {
    const sb = stageFormatOne('posix', 'migrate-dead-holder');
    plantOldUnit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const mark = lockPath(sb, moveMarker());
    put(join(mark, 'pid'), '99999999\n');
    put(join(mark, 'target'), 'posix\n');
    put(join(mark, 'source'), 'posix\n');
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('dead holder left the storage freeze');
    expect(existsSync(mark)).toBe(false);
    const state = await exec(resolver(sb), ['move-state'], { cwd: sb });
    expect(state.stdout).toBe('free\n');
  });

  it('refuses while a live holder holds the freeze and leaves its marker', async () => {
    const sb = stageFormatOne('posix', 'migrate-live-holder');
    plantOldUnit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const mark = lockPath(sb, moveMarker());
    put(join(mark, 'pid'), `${process.pid}\n`);
    put(join(mark, 'target'), 'posix\n');
    put(join(mark, 'source'), 'posix\n');
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('live holder');
    expect(r.stderr).toContain('ERR_STORAGE_LOCKED');
    expect(existsSync(mark)).toBe(true);
  });
});

describe('ctx migrate: the resume', () => {
  it('resumes from the last stamped step, skips it, and reuses the backup', async () => {
    const sb = stageFormatOne('posix', 'migrate-resume');
    plantOldUnit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const first = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'pointer-rewrite' });
    expect(first.code).toBe(1);
    expect(first.stdout).toContain('step pointer-rewrite: done; stamped');
    const stamp = join(sb, '.contexture/tmp/migrate/state/steps/pointer-rewrite');
    expect(existsSync(stamp)).toBe(true);
    const backup = /ctx migrate: backup (.+)\n/.exec(first.stdout)?.[1];
    expect(backup).toBeTruthy();
    const second = await run(sb, ['migrate']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toContain('3 steps, resuming from the last stamped step');
    expect(second.stdout).toContain('resume: pointer-rewrite already stamped at ctx ');
    expect(second.stdout).toContain(`ctx migrate: backup ${backup}`);
    expect(second.stdout).toContain('migrated: 3 steps');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    expect(config(sb)).toContain('record.written-by: ');
  });
});

describe('ctx migrate: the refusals', () => {
  it('refuses a drawer newer than this ctx, naming the ctx that wrote it', async () => {
    const sb = stageFormatOne('posix', 'migrate-newer');
    writeFileSync(join(sb, '.contexture/config'), 'record.format: 3\nrecord.written-by: 9.9.9\n');
    for (const args of [['unit', 'list'], ['migrate'], ['migrate', '--dry-run']]) {
      const r = await run(sb, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('record.format is 3, written by ctx 9.9.9');
      expect(r.stderr).toContain('newer than this ctx reads (2)');
      expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    }
  });

  it('serves a shell-era drawer to ctx migrate alone', async () => {
    const sb = await shellEra('migrate-shell-serve');
    plantShellRuntime(sb);
    expect(lstatSync(join(sb, entryFile('.contexture/ctx'))).isFile()).toBe(true);
    expect(config(sb)).not.toContain('record.format');
    const writes = await run(sb, ['unit', 'list']);
    expect(writes.code).toBe(1);
    expect(writes.stderr).toContain('shell-era drawer (record format 0)');
    expect(writes.stderr).toContain('ctx migrate');
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('step format-0: accept the last in-drawer release (v0.89.1)');
  });
});

const probeSource = (sb: string): string => join(sb, 'sources/probe');
const probeModule = (sb: string): string => join(sb, '.contexture/extensions/modules/probe');

function writeProbe(sb: string, needs = false): void {
  const src = probeSource(sb);
  mkdirSync(join(src, '.contexture/extensions/modules/probe/scripts'), { recursive: true });
  mkdirSync(join(src, 'hooks'), { recursive: true });
  writeFileSync(
    join(src, 'manifest'),
    `# summary: the migrate probe\n# kind: feature\n# version: 0.1.0\n# part: module modules/probe\n# needs: sh\n${needs ? '# needs: migrate-no-such-program\n' : ''}`,
  );
  writeFileSync(
    join(src, '.contexture/extensions/modules/probe/module'),
    '# summary: the migrate probe module\n# command: probe scripts/probe\n# command: probe-ping scripts/ping\n# hook: install sh {module}/scripts/part-install\n# hook: uninstall sh {module}/scripts/part-uninstall\n',
  );
  writeFileSync(join(src, '.contexture/extensions/modules/probe/data'), 'root: .contexture/probe\nkey: <id>\n');
  for (const p of ['probe', 'ping']) {
    const at = join(src, `.contexture/extensions/modules/probe/scripts/${p}`);
    putExec(at, `#!/bin/sh\nprintf '${p}\\n'\n`);
  }
  for (const p of ['part-install', 'part-uninstall']) {
    const at = join(src, `.contexture/extensions/modules/probe/scripts/${p}`);
    putExec(at, `#!/bin/sh\nprintf ran > "$CTX_ROOT/.contexture/tmp/probe-${p}"\n`);
  }
  for (const p of ['install', 'uninstall']) {
    const hook = join(src, `hooks/${p}`);
    putExec(hook, `#!/bin/sh\nprintf ran > "$CTX_ROOT/.contexture/tmp/probe-${p === 'install' ? 'hook' : 'uninstall-hook'}"\n`);
  }
}

const probeMarker = (sb: string, name: string): string => join(sb, '.contexture/tmp', name);
const probeMarkers = (sb: string): string[] =>
  ['probe-hook', 'probe-uninstall-hook', 'probe-part-install', 'probe-part-uninstall'].map((n) =>
    probeMarker(sb, n),
  );
const clearProbeMarkers = (sb: string): void => {
  for (const p of probeMarkers(sb)) rmSync(p, { force: true });
};

async function installProbe(sb: string): Promise<void> {
  const r = await exec(shellCtx(sb), ['extension', 'install', './sources/probe'], { cwd: sb });
  expect(r.code, r.stderr).toBe(0);
}

async function putProbeData(sb: string): Promise<void> {
  const r = await exec(resolver(sb), ['record.put', 'probe', 'probe1'], {
    cwd: sb,
    input: 'kept\n',
    env: { CTX_ROOT: sb },
  });
  expect(r.code, r.stderr).toBe(0);
}

function firstLine(path: string): string {
  return readFileSync(path, 'utf8').split('\n')[0]!;
}

function replaceLine(path: string, from: string, to: string): void {
  const body = readFileSync(path, 'utf8');
  expect(body).toContain(from);
  writeFileSync(path, body.replace(from, to));
}

const upgraderSource = (sb: string): string => join(sb, 'sources/upgrader');
const upgraderModule = (sb: string): string => join(sb, '.contexture/extensions/modules/upgrader');
const upgraderMarker = (sb: string): string => join(sb, '.contexture/tmp/upgrader-ran');

function writeUpgraderModule(format: number, hook: boolean): string {
  return `# summary: the migrate upgrader module\n# command: upgrader-ping scripts/ping\n# data-format: ${format}\n${hook ? '# hook: upgrade sh {module}/scripts/upgrade\n' : ''}`;
}

const UPGRADED_DECLARATION = [
  'module: "upgrader"',
  'parent: ""',
  'name: "upgraded"',
  'description: "an upgraded item"',
  'minting: "given"',
  'fields: "text: required block"',
  '_born: "2026-12-25T08:00:00.000000Z"',
  '_changed: "2026-12-25T08:00:00.000000Z"',
  '_change: "not_said"',
  '_version: "1"',
  '',
].join('\n');

function writeUpgrader(sb: string, format: number, hook = true, wire = ''): void {
  const src = upgraderSource(sb);
  const mod = join(src, '.contexture/extensions/modules/upgrader');
  mkdirSync(join(mod, 'scripts'), { recursive: true });
  mkdirSync(join(mod, 'declarations'), { recursive: true });
  writeFileSync(
    join(src, 'manifest'),
    '# summary: the migrate upgrader\n# kind: feature\n# version: 0.1.0\n# part: module modules/upgrader\n# needs: sh\n',
  );
  writeFileSync(join(mod, 'module'), writeUpgraderModule(format, hook));
  writeFileSync(join(mod, 'data'), 'root: .contexture/upgrader\nkey: <id>\n');
  writeFileSync(join(mod, 'declarations/upgraded'), UPGRADED_DECLARATION);
  const ping = join(mod, 'scripts/ping');
  putExec(ping, "#!/bin/sh\nprintf 'pong\\n'\n");
  const upgrade = join(mod, 'scripts/upgrade');
  const body =
    wire === ''
      ? "item=record\ncontainer=upgraded\naddress=upgraded\ntext ::\n  new\n"
      : wire;
  putExec(
    upgrade,
    `#!/bin/sh
printf '%s|%s|%s\\n' "$CTX_MODULE" "$CTX_HOOK_POINT" "$CTX_MODULE_DIR" > "$CTX_ROOT/.contexture/tmp/upgrader-ran"
[ -f "$CTX_ROOT/.contexture/tmp/upgrader-fail" ] && exit 3
printf '${body}'
`,
  );
}

function expectUpgradedRecord(sb: string): void {
  const upgraded = readFileSync(join(sb, '.contexture/upgrader/upgraded'), 'utf8');
  expect(upgraded).toContain('text ::\n  new\n');
  expect(upgraded).toContain('_change: "not_said"');
  expect(upgraded).toContain('_version: "1"');
  expect(upgraded).not.toContain('_born');
  expect(upgraded).not.toContain('_changed');
}

async function installUpgrader(sb: string): Promise<void> {
  const r = await run(sb, ['extension', 'install', './sources/upgrader']);
  expect(r.code, r.stderr).toBe(0);
}

async function putUpgraderData(sb: string): Promise<void> {
  const r = await exec(resolver(sb), ['record.put', 'upgrader', 'probe1'], {
    cwd: sb,
    input: 'kept\n',
    env: { CTX_ROOT: sb },
  });
  expect(r.code, r.stderr).toBe(0);
}

function raiseUpgrader(sb: string, format: number, hook = true): void {
  writeFileSync(join(upgraderModule(sb), 'module'), writeUpgraderModule(format, hook));
}

async function currentWriter(sb: string): Promise<void> {
  appendFileSync(join(sb, '.contexture/config'), `record.written-by: ${await version(sb)}\n`);
}

describe('ctx migrate: the extension data formats and upgrade hooks', () => {
  it('records the install data format, backs the module data up, runs the upgrade hook after it, and stamps the new number', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-upgrade');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    await putUpgraderData(sb);
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 1');
    await currentWriter(sb);
    raiseUpgrader(sb, 2);

    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('step extension-data-format: 1 module (1 upgrade)');
    expect(dry.stdout).toContain('upgrader: data format 1 -> 2');
    expect(dry.stdout).toContain('dry run: 4 steps, nothing written');
    expect(treeState(join(sb, '.contexture'))).toBe(before);

    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extension-data-format: upgrader data format 1 -> 2');
    expect(r.stdout).toContain('extension-data-format: upgrader upgraded to 2; the record reads 2');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 2');
    // the hook's CTX_MODULE_DIR reads in the workspace's one spelling, forward slashes, on every host
    expect(readFileSync(upgraderMarker(sb), 'utf8')).toBe(
      `upgrader|upgrade|${upgraderModule(sb).replace(/\\/g, '/')}\n`,
    );
    expectUpgradedRecord(sb);
    expect(readFileSync(join(sb, '.contexture/upgrader/probe1'), 'utf8')).toBe('kept\n');

    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = join(sb, '.contexture/backups', made[0]!);
    expect(readFileSync(join(kept, 'extensions/upgrader/probe1'), 'utf8')).toBe('kept\n');
    expect(existsSync(join(kept, 'extensions/upgrader/upgraded'))).toBe(false);
    expect(readFileSync(join(kept, 'MANIFEST'), 'utf8')).toContain(
      'extension: upgrader data-format 1 -> 2',
    );

    const again = await run(sb, ['migrate', '--dry-run']);
    expect(again.code).toBe(0);
    expect(again.stdout).toContain('nothing to migrate, nothing written');
  });

  it('dry-runs an upgrade hook preview, relaying its issues and command names, and writes nothing', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-preview');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    await currentWriter(sb);
    raiseUpgrader(sb, 2);
    putExec(
      join(upgraderModule(sb), 'scripts/upgrade'),
      `#!/bin/sh
if [ "$CTX_MIGRATE_DRY_RUN" = "1" ]; then
  printf 'docs upgrade: docs#r/demo: duplicate block name %s merged; fix: ctx docs write r demo --replace --reason="fix duplicate block" < <doc>\\n' '@see_also' >&2
  exit 0
fi
printf 'upgrader-ran\\n' >> "$CTX_ROOT/.contexture/tmp/upgrader-ran"
printf 'item=record\\ncontainer=upgraded\\naddress=upgraded\\ntext ::\\n  new\\n'
`,
    );
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.code).toBe(0);
    expect(dry.stdout).toContain('step extension-data-format: 1 module (1 upgrade)');
    expect(dry.stderr).toContain(
      'docs upgrade: docs#r/demo: duplicate block name @see_also merged; fix: ctx docs write r demo --replace --reason="fix duplicate block" < <doc>',
    );
    expect(dry.stdout).toContain('dry run: 4 steps, nothing written');
    expect(existsSync(upgraderMarker(sb))).toBe(false);
    expect(treeState(join(sb, '.contexture'))).toBe(before);
  });

  it('refuses a landed record list before the switch, leaves the step unstamped and format 1', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-landing-refusal');
    plantOldUnit(sb);
    writeUpgrader(sb, 1, true, 'item=remove\ncontainer=upgraded\naddress=upgraded\nreason=gone\n');
    await installUpgrader(sb);
    await currentWriter(sb);
    raiseUpgrader(sb, 2);
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe(
      "ctx migrate: error: landing the converted records of module 'upgrader' refused: record.write: error: a migrated record list carries no removals (ERR_INVALID_ARGUMENT); the step is not stamped, so a rerun resumes (ERR_INVALID_TRANSITION)\n",
    );
    expect(config(sb)).toContain('record.format: 1');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 1');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/steps/extension-data-format'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/upgrader/upgraded'))).toBe(false);
  });

  it('clears an old document colliding with the incoming migrated record, keeps the backup, and lands null-time bytes', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-collision');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    await putUpgraderData(sb);
    put(join(sb, '.contexture/upgrader/upgraded'), 'old document bytes\n');
    await currentWriter(sb);
    raiseUpgrader(sb, 2);
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    const made = backups(sb);
    expect(made.length).toBe(1);
    expect(readFileSync(join(sb, '.contexture/backups', made[0]!, 'extensions/upgrader/upgraded'), 'utf8')).toBe('old document bytes\n');
    const landed = readFileSync(join(sb, '.contexture/upgrader/upgraded'), 'utf8');
    expect(landed).toContain('text ::\n  new\n');
    expect(landed).toContain('_change: "not_said"');
    expect(landed).toContain('_version: "1"');
    expect(landed).not.toContain('_born');
    expect(landed).not.toContain('_changed');
  });

  it('restores a colliding old document when the landing refuses, keeps format 1 and the step unstamped, and reruns to land it', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-collision-refusal');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    put(join(sb, '.contexture/upgrader/upgraded'), 'old document bytes\n');
    putExec(
      join(upgraderModule(sb), 'scripts/upgrade'),
      `#!/bin/sh
if [ -f "$CTX_ROOT/.contexture/tmp/upgrader-refuse" ]; then
  printf 'item=record\\ncontainer=upgraded\\naddress=upgraded\\ntext ::\\n  new\\nitem=remove\\ncontainer=upgraded\\naddress=gone\\nreason=gone\\n'
  exit 0
fi
printf 'item=record\\ncontainer=upgraded\\naddress=upgraded\\ntext ::\\n  new\\n'
`,
    );
    put(join(sb, '.contexture/tmp/upgrader-refuse'), 'refuse\n');
    await currentWriter(sb);
    raiseUpgrader(sb, 2);
    const first = await run(sb, ['migrate']);
    expect(first.code).toBe(1);
    expect(first.stderr).toContain("landing the converted records of module 'upgrader' refused:");
    expect(first.stderr).toContain('a migrated record list carries no removals');
    expect(first.stderr).toContain('the step is not stamped, so a rerun resumes');
    expect(readFileSync(join(sb, '.contexture/upgrader/upgraded'), 'utf8')).toBe('old document bytes\n');
    expect(config(sb)).toContain('record.format: 1');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 1');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/steps/extension-data-format'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/tmp/upgrade-pending/upgrader'))).toBe(false);
    rmSync(join(sb, '.contexture/tmp/upgrader-refuse'));
    const second = await run(sb, ['migrate']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(config(sb)).toContain('record.format: 2');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 2');
    const landed = readFileSync(join(sb, '.contexture/upgrader/upgraded'), 'utf8');
    expect(landed).toContain('text ::\n  new\n');
    expect(landed).toContain('_change: "not_said"');
    expect(landed).toContain('_version: "1"');
    expect(existsSync(join(sb, '.contexture/upgrader/gone'))).toBe(false);
  });

  it('separates two upgrade hook lines outputs with a blank line so both lists land', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-two-hooks');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    putExec(
      join(upgraderModule(sb), 'scripts/upgrade-one'),
      "#!/bin/sh\nprintf 'item=record\\ncontainer=upgraded\\naddress=first\\ntext ::\\n  one\\n'\n",
    );
    putExec(
      join(upgraderModule(sb), 'scripts/upgrade-two'),
      "#!/bin/sh\nprintf 'item=record\\ncontainer=upgraded\\naddress=second\\ntext ::\\n  two\\n'\n",
    );
    writeFileSync(
      join(upgraderModule(sb), 'module'),
      '# summary: the migrate upgrader module\n# command: upgrader-ping scripts/ping\n# data-format: 2\n# hook: upgrade sh {module}/scripts/upgrade-one\n# hook: upgrade sh {module}/scripts/upgrade-two\n',
    );
    await currentWriter(sb);
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(
      'extension-data-format: upgrader upgraded to 2; the record reads 2; 2 record lists landed',
    );
    expect(readFileSync(join(sb, '.contexture/upgrader/first'), 'utf8')).toContain('text ::\n  one\n');
    expect(readFileSync(join(sb, '.contexture/upgrader/second'), 'utf8')).toContain('text ::\n  two\n');
  });

  it('keeps indented block blank lines inside a list and separates lists only at truly empty lines', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-block-blank');
    plantOldUnit(sb);
    const wire =
      'item=record\ncontainer=upgraded\naddress=upgraded\ntext ::\n  first\n  \n  second\n' +
      '\n' +
      'item=record\ncontainer=upgraded\naddress=second\ntext ::\n  one\n';
    writeUpgrader(sb, 1, true, wire);
    await installUpgrader(sb);
    await currentWriter(sb);
    raiseUpgrader(sb, 2);
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extension-data-format: upgrader upgraded to 2; the record reads 2; 2 record lists landed');
    const first = readFileSync(join(sb, '.contexture/upgrader/upgraded'), 'utf8');
    expect(first).toContain('first');
    expect(first).toContain('second');
    expect(first).toContain('_version: "1"');
    const second = readFileSync(join(sb, '.contexture/upgrader/second'), 'utf8');
    expect(second).toContain('text ::\n  one\n');
  });

  it('lets the dry-run preview hook read the private doorway in its format 1 scratch copy', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-preview-read');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    await currentWriter(sb);
    raiseUpgrader(sb, 2);
    putExec(
      join(upgraderModule(sb), 'scripts/upgrade'),
      `#!/bin/sh
printf 'preview-read: ' >&2
"$CTX_BIN" _data root >&2 2>&1
printf '\\n' >&2
exit 0
`,
    );
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr.includes('record format 1')]).toEqual([0, false]);
    expect(dry.stderr).toContain('preview-read: ');
    expect(existsSync(upgraderMarker(sb))).toBe(false);
    expect(treeState(join(sb, '.contexture'))).toBe(before);
  });

  it('refuses a lower manifest number naming both, and writes nothing', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-lower');
    plantOldUnit(sb);
    writeUpgrader(sb, 2);
    await installUpgrader(sb);
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 2');
    await currentWriter(sb);
    raiseUpgrader(sb, 1, false);
    const before = treeState(join(sb, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(sb, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('module \'upgrader\' declares data format 1 but its install record reads 2');
      expect(r.stderr).toContain('a data format never goes down');
      expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    }
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(existsSync(upgraderMarker(sb))).toBe(false);
    expect(backups(sb)).toEqual([]);
  });

  it('refuses a rise with no upgrade hook, naming the missing line', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-no-hook');
    plantOldUnit(sb);
    writeUpgrader(sb, 1, false);
    await installUpgrader(sb);
    await currentWriter(sb);
    raiseUpgrader(sb, 2, false);
    const before = treeState(join(sb, '.contexture'));
    const r = await run(sb, ['migrate', '--dry-run']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("carries no '# hook: upgrade' line");
    expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
  });

  it('stops on a failing upgrade hook, keeps the old record, and resumes after the hook is fixed', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-fail');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    await putUpgraderData(sb);
    await currentWriter(sb);
    raiseUpgrader(sb, 3);
    put(join(sb, '.contexture/tmp/upgrader-fail'), 'fail\n');

    const first = await run(sb, ['migrate']);
    expect(first.code).toBe(1);
    expect(first.stderr).toContain("the upgrade hook of module 'upgrader' failed (rc 3)");
    expect(first.stderr).toContain('the step is not stamped, so a rerun resumes');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 1');
    expect(readFileSync(upgraderMarker(sb), 'utf8')).toContain('upgrader|upgrade|');
    expect(existsSync(join(sb, '.contexture/upgrader/upgraded'))).toBe(false);
    const made = backups(sb);
    expect(made.length).toBe(1);
    expect(
      readFileSync(join(sb, '.contexture/backups', made[0]!, 'extensions/upgrader/probe1'), 'utf8'),
    ).toBe('kept\n');
    expect(
      existsSync(join(sb, '.contexture/tmp/migrate/state/steps/extension-data-format')),
    ).toBe(false);

    rmSync(join(sb, '.contexture/tmp/upgrader-fail'));
    const second = await run(sb, ['migrate']);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain('resuming from the last stamped step');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 3');
    expectUpgradedRecord(sb);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
  });

  it('leaves a module with no data-format line out of the record and the compare', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-absent');
    plantOldUnit(sb);
    writeProbe(sb);
    await installProbe(sb);
    expect(recordField(sb, 'probe', 'data-format')).toBeUndefined();
    await currentWriter(sb);
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).not.toContain('extension-data-format');
    expect(dry.stdout).toContain('dry run: 3 steps, nothing written');
  });

  it('refuses a broken install record, a malformed installed module file, and a number it cannot compare, writing nothing', async () => {
    const sb = stageFormatOne('posix', 'migrate-format-broken');
    plantOldUnit(sb);
    writeUpgrader(sb, 1);
    await installUpgrader(sb);
    await currentWriter(sb);
    const state = join(sb, '.contexture/extensions/.state');
    const installed = join(upgraderModule(sb), 'module');

    mkdirSync(join(state, 'broken.files'));
    const recordBefore = treeState(join(sb, '.contexture'));
    const record = await run(sb, ['migrate', '--dry-run']);
    expect(record.code).toBe(2);
    expect(record.stderr).toContain("the install record of 'broken' cannot be read");
    expect(record.stderr).toContain('ERR_STORAGE_READ');
    expect(treeState(join(sb, '.contexture'))).toBe(recordBefore);
    rmSync(join(state, 'broken.files'), { recursive: true });

    writeFileSync(installed, '# summary: the migrate upgrader module\n# data-format: x\n');
    const malformedBefore = treeState(join(sb, '.contexture'));
    const malformed = await run(sb, ['migrate', '--dry-run']);
    expect(malformed.code).toBe(2);
    expect(malformed.stderr).toContain(
      "the installed module 'upgrader' of extension 'upgrader' cannot be read",
    );
    expect(treeState(join(sb, '.contexture'))).toBe(malformedBefore);

    writeFileSync(
      installed,
      '# summary: the migrate upgrader module\n# data-format: 999999999999999999999\n',
    );
    const hugeBefore = treeState(join(sb, '.contexture'));
    const huge = await run(sb, ['migrate', '--dry-run']);
    expect(huge.code).toBe(2);
    expect(huge.stderr).toContain('which this ctx cannot compare');
    expect(treeState(join(sb, '.contexture'))).toBe(hugeBefore);
  });
});

describe('ctx migrate: the format 0 shell-era step', () => {
  it.skipIf(process.platform === 'win32')(
    'refuses a CTX_RELEASE_ASSETS folder that lacks the host archive instead of using the tag twin (POSIX only: a POSIX sh fixture)',
    async () => {
      const empty = stageFormatOne('posix', 'migrate-assets-missing');
      const saved = process.env.CTX_RELEASE_ASSETS;
      process.env.CTX_RELEASE_ASSETS = empty;
      try {
        await expect(shellEra('migrate-assets-caller')).rejects.toThrow(
          `CTX_RELEASE_ASSETS names ${empty}, which lacks SHA256SUMS`,
        );
      } finally {
        if (saved === undefined) delete process.env.CTX_RELEASE_ASSETS;
        else process.env.CTX_RELEASE_ASSETS = saved;
      }
    },
  );

  it('migrates a v0.89.1 drawer built from its release or its tag: the runtime copies go, the extensions reinstall with their data, and the drawer boots', async () => {
    const sb = await shellEra('migrate-shell-full');
    const release = shellRelease(sb);
    if (release) {
      // the real fixture: the release archive's own binary and runtime copies, checked against
      // the archive that SHA256SUMS validated, before the migration moves any of them
      const shell = await exec(join(sb, entryFile('.contexture/ctx')), ['--version'], { cwd: sb });
      expect(shell.stdout.trim()).toBe('ctx 0.89.1');
      for (const rel of RUNTIME_COPIES) {
        // the drawer's vendored catalog is the archive's extensions/catalog, staged by install.sh
        const from =
          rel === 'catalog/catalog'
            ? join(release, 'extensions/catalog')
            : join(release, 'base/.contexture', rel);
        expect(readFileSync(join(sb, '.contexture', rel)).equals(readFileSync(from)), rel).toBe(
          true,
        );
      }
    }
    await unit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    mkdirSync(join(sb, '.contexture/docs/probe'), { recursive: true });
    writeFileSync(join(sb, '.contexture/docs/probe/probe.md'), '# probe\n\nA doc kept across the migration.\n');
    cpSync(join(sb, '.contexture/catalog/git'), join(sb, 'sources/git'), { recursive: true });
    writeProbe(sb);
    await installProbe(sb);
    await putProbeData(sb);
    for (const n of ['probe-hook', 'probe-part-install']) {
      expect(existsSync(probeMarker(sb, n)), n).toBe(true);
    }
    clearProbeMarkers(sb);
    replaceLine(join(sb, '.contexture/config'), 'extension.git: git', 'extension.git: ./sources/git');
    replaceLine(
      join(sb, '.contexture/config'),
      'extension.docs-discipline: docs-discipline',
      'package.docs-discipline: docs-discipline',
    );
    writeFileSync(join(sb, '.gitattributes'), '* text=auto\n*.sh text eol=lf\n');
    if (WINDOWS) copyFileSync(join(sb, 'AGENTS.md'), join(sb, 'CLAUDE.md'));
    else symlinkSync('AGENTS.md', join(sb, 'CLAUDE.md'));
    plantShellRuntime(sb);

    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('ctx migrate: plan (shell-era drawer v0.89.1, record format 0, written by no ctx yet)');
    expect(dry.stdout).toContain('step format-0: accept the last in-drawer release (v0.89.1)');
    expect(dry.stdout).toContain('runtime: back up and remove');
    expect(dry.stdout).toContain('package lines: 1 rewritten as extension lines');
    expect(dry.stdout).toContain('extensions: 6 installed reinstalled from their sources');
    if (WINDOWS) {
      // the preview names the Windows policy before the run enacts it
      expect(dry.stdout).toContain(
        'the five shipped shell extensions are left uninstalled with their data kept and named',
      );
    }
    // the Windows copy of AGENTS.md at CLAUDE.md is a second loader the plan counts; the unix
    // symlink resolves to the one file
    expect(dry.stdout).toContain(`loaders: ${WINDOWS ? 2 : 1} rewritten to ctx compose`);
    expect(dry.stdout).toContain('LF block: seed once, last');
    expect(dry.stdout).toContain('step pointer-rewrite: 1 old pointer');
    expect(dry.stdout).toContain('dry run: 2 steps, nothing written');
    expect(treeState(join(sb, '.contexture'))).toBe(before);

    const real = await run(sb, ['migrate']);
    expect(real.code, real.stderr).toBe(0);
    expect(real.stderr).not.toContain('error');
    expect(real.stdout).toContain('migrated: 2 steps; record.format 2, written by ctx');
    expect(real.stdout).toContain(extensionsLine(WINDOWS ? 1 : 6, 0));
    expect(real.stdout).toContain(`format-0 loaders: ${WINDOWS ? 2 : 1} rewritten to ctx compose`);
    expect(real.stdout).toContain(
      'git ls-files -z -- .contexture AGENTS.md AGENTS.workspace.md AGENTS.local.md CLAUDE.md GEMINI.md | git add --renormalize --pathspec-from-file=- --pathspec-file-nul',
    );

    const cfg = config(sb);
    expect(cfg).not.toContain('package.');
    expect(cfg).toContain('extension.docs-discipline: ahmetegesel/contexture/extensions/docs-discipline@v0.89.1');
    expect(cfg).toContain('extension.git: ./sources/git');
    expect(cfg).toContain('extension.probe: ./sources/probe');
    expect(cfg).toContain('record.format: 2');
    expect(cfg).toContain('record.written-by: ');

    if (WINDOWS) {
      // the five shipped shell extensions are left uninstalled with their data kept and named
      for (const name of SHIPPED_NAMES) {
        expect(existsSync(join(sb, '.contexture/extensions/.state', `${name}.files`)), name).toBe(false);
        expect(real.stdout).toContain(`format-0 extension ${name} at `);
        expect(real.stdout).toContain(
          'left uninstalled, its data kept: the shipped shell extension is out of scope on Windows (WINDOWS_EXTENSIONS_OUT)',
        );
      }
      expect(existsSync(join(sb, '.contexture/extensions/.state/retained'))).toBe(true);
      expect(recordVersion(sb, 'probe')).toBe('0.1.0');
    } else {
      for (const [name, version] of [
        ['docs-discipline', '1.13.0'],
        ['ast-doc-graph', '1.6.4'],
        ['git', '1.1.2'],
        ['starter-rhythms', '1.1.2'],
        ['toolchain-filters', '1.1.2'],
        ['probe', '0.1.0'],
      ] as const) {
        expect(recordVersion(sb, name), name).toBe(version);
      }
    }

    expect(existsSync(join(sb, '.contexture/ctx'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/ctx.exe'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/catalog'))).toBe(false);
    const anchor = join(sb, anchorFile);
    if (WINDOWS) {
      expect(lstatSync(anchor).isFile()).toBe(true);
      for (const [rel] of ANCHOR_LINKS) {
        const at = join(sb, entryFile(rel));
        expect(lstatSync(at).isFile(), rel).toBe(true);
        expect(readFileSync(at).equals(readFileSync(anchor)), rel).toBe(true);
      }
    } else {
      expect(lstatSync(anchor).isSymbolicLink()).toBe(true);
      expect(readlinkSync(anchor)).toBe(CTX);
      for (const [rel, target] of ANCHOR_LINKS) {
        const at = join(sb, rel);
        expect(lstatSync(at).isSymbolicLink(), rel).toBe(true);
        expect(readlinkSync(at), rel).toBe(target);
      }
    }
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).not.toContain('.contexture/ctx');
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toContain('ctx compose');
    expect(firstLine(join(sb, 'AGENTS.md'))).toContain('# contexture v');
    if (WINDOWS) {
      expect(lstatSync(join(sb, 'CLAUDE.md')).isFile()).toBe(true);
      expect(readFileSync(join(sb, 'CLAUDE.md'), 'utf8')).toContain('ctx compose');
    } else {
      expect(lstatSync(join(sb, 'CLAUDE.md')).isSymbolicLink()).toBe(true);
      expect(readlinkSync(join(sb, 'CLAUDE.md'))).toBe('AGENTS.md');
    }

    const attrs = readFileSync(join(sb, '.gitattributes'), 'utf8');
    expect(attrs.split('# contexture: begin LF line endings').length - 1).toBe(1);
    expect(attrs).toContain('* text=auto\n*.sh text eol=lf\n');

    expect(readFileSync(journal(sb), 'utf8')).toContain('REF: "unit#u1/entry/old"');
    expect(readFileSync(join(sb, '.contexture/docs/probe/probe.md'), 'utf8')).toContain('A doc kept');
    for (const m of probeMarkers(sb)) expect(existsSync(m), m).toBe(false);
    expect(readFileSync(join(sb, '.contexture/probe/probe1'), 'utf8')).toBe('kept\n');
    expect(readFileSync(join(sb, '.contexture/extensions/.state/probe.files'), 'utf8')).toContain('version 0.1.0');

    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = join(sb, '.contexture/backups', made[0]!);
    for (const rel of [
      entryFile('runtime/.contexture/ctx'),
      entryFile('runtime/.contexture/storage/scripts/store-data'),
      'runtime/.contexture/laws/core.md',
      'runtime/.contexture/ONBOARDING.md',
      entryFile('runtime/.contexture/modules/unit/scripts/data'),
      'runtime/.contexture/catalog/catalog',
    ]) {
      expect(existsSync(join(kept, rel)), rel).toBe(true);
    }
    expect(readFileSync(join(kept, 'root/AGENTS.md'), 'utf8')).toContain('.contexture/ctx');
    expect(readFileSync(join(kept, 'files/u1/journal.md'), 'utf8')).toContain('REF: "journal#old"');

    expect((await run(sb, ['unit', 'list'])).code).toBe(0);
    expect((await run(sb, ['compose', '--check'])).code).toBe(0);
    const again = await run(sb, ['migrate', '--dry-run']);
    expect(again.code).toBe(0);
    expect(again.stdout).toContain('step records-2');
    const settled = await run(sb, ['migrate']);
    expect(settled.code, settled.stderr).toBe(0);
    expect((await run(sb, ['migrate', '--dry-run'])).stdout).toContain(
      'nothing to migrate, nothing written',
    );
  });

  it('plans the format 0 step alone for a transplanted runtime, backs its plain files up, and reseeds so the record steps run next', async () => {
    const sb = await shellEra('migrate-shell-transplant');
    await unit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    plantShellRuntime(sb);
    // the checkout with core.symlinks false: each runtime entry lands as a plain file holding the
    // target text, so nothing is executable and the storage core cannot start
    rmSync(join(sb, '.contexture/runtime'), { force: true });
    rmSync(join(sb, '.contexture/runtime.exe'), { force: true });
    for (const [rel] of ANCHOR_LINKS) {
      rmSync(join(sb, rel), { force: true });
      rmSync(join(sb, entryFile(rel)), { force: true });
      put(join(sb, rel), '../runtime\n');
    }
    rmSync(join(sb, '.contexture/ctx'), { force: true });
    rmSync(join(sb, '.contexture/ctx.exe'), { force: true });
    put(join(sb, '.contexture/ctx'), '../runtime\n');

    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.code).toBe(0);
    expect(dry.stderr).toContain('the transplanted shape');
    expect(dry.stdout).toContain('step format-0: accept the last in-drawer release (v0.89.1)');
    expect(dry.stdout).not.toContain('step pointer-rewrite');
    expect(readFileSync(journal(sb), 'utf8')).toContain('REF: "journal#old"');
    // the deferred plan is still a dry run: the write-free invariant holds on this path too
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);

    const real = await run(sb, ['migrate']);
    expect(real.code, real.stderr).toBe(0);
    expect(real.stdout).toContain('format-0 extensions:');
    expect(config(sb)).toContain('record.format: 2');
    // the backup holds the transplanted entries as plain files
    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = join(sb, '.contexture/backups', made[0]!);
    expect(readFileSync(join(kept, 'runtime/.contexture/storage/scripts/store-data'), 'utf8')).toBe(
      '../runtime\n',
    );
    expect(readFileSync(join(kept, 'runtime/.contexture/ctx'), 'utf8')).toBe('../runtime\n');
    // the reseed wrote the machine runtime, so the record steps are planned by the next run
    const again = await run(sb, ['migrate', '--dry-run']);
    expect([again.code, again.stderr]).toEqual([0, '']);
    expect(again.stdout).toContain('step pointer-rewrite: 1 old pointer');
    const settled = await run(sb, ['migrate']);
    expect(settled.code, settled.stderr).toBe(0);
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/entry/2026-01-01-old.md'), 'utf8')).toContain('ref: "unit#u1/entry/old"');
    // the pointer rewrite changed the old journal after the run's backup, so the next plan names its cleanup
    const next = await run(sb, ['migrate', '--dry-run']);
    expect(next.code, next.stderr).toBe(0);
    expect(next.stdout).toContain('step records-cleanup: remove 1 old documents');
    expect(next.stdout).toContain('old document u1/journal: its record stands; it is not a source; left in place');
    expect((await run(sb, ['unit', 'list'])).code).toBe(0);
  });

  it('normalizes a current drawer whose runtime entries are absolute links: one runtime-anchor step, record.format 1 untouched, and a second dry run reads nothing', async () => {
    if (WINDOWS) {
      // the hand-built Windows machine shape from before the anchor: the seven plain copies and
      // no anchor. A machine drawer carries the payload, so it is initialized first, then the
      // anchor and its links become plain copies, and the writing ctx an older one. The plan
      // leaves a plain-files runtime alone, so no runtime-anchor step is planned and no anchor is
      // written; only the format stamp runs.
      const sb = sandbox('migrate-anchor-windows');
      expect((await run(sb, ['init', '--extensions=none', '--non-interactive'])).code).toBe(0);
      rmSync(join(sb, anchorFile), { force: true });
      for (const [rel] of ANCHOR_LINKS) {
        const at = join(sb, entryFile(rel));
        rmSync(at, { force: true });
        copyFileSync(CTX, at);
      }
      const configPath = join(sb, '.contexture/config');
      writeFileSync(
        configPath,
        readFileSync(configPath, 'utf8').replace(/^record\.written-by: .*$/m, 'record.written-by: 0.90.1'),
      );
      const dry = await run(sb, ['migrate', '--dry-run']);
      expect([dry.code, dry.stderr]).toEqual([0, '']);
      expect(dry.stdout).not.toContain('step runtime-anchor');
      expect(dry.stdout).toContain('step record-format');
      const learned = await run(sb, ['migrate']);
      expect(learned.code, learned.stderr).toBe(0);
      expect(existsSync(join(sb, anchorFile))).toBe(false);
      for (const [rel] of ANCHOR_LINKS) {
        expect(readFileSync(join(sb, entryFile(rel))).equals(readFileSync(CTX)), rel).toBe(true);
      }
      expect(config(sb)).toContain('record.written-by: ');
      return;
    }
    const sb = sandbox('migrate-anchor-normalize');
    expect((await run(sb, ['init', '--extensions=none', '--non-interactive'])).code).toBe(0);
    expect((await run(sb, ['migrate'])).code).toBe(0);
    expect((await run(sb, ['migrate', '--dry-run'])).stdout).toContain('nothing to migrate, nothing written');
    // the pre anchor shape: the seven entries and no anchor, each an absolute link to the binary
    rmSync(join(sb, '.contexture/runtime'));
    for (const [rel] of ANCHOR_LINKS) {
      rmSync(join(sb, rel));
      symlinkSync(CTX, join(sb, rel));
    }
    const before = config(sb);
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.code).toBe(0);
    expect(dry.stdout).toContain('step runtime-anchor:');
    expect(dry.stdout).toContain('dry run: 1 step, nothing written');
    expect(config(sb)).toBe(before);
    const learned = await run(sb, ['migrate']);
    expect(learned.code, learned.stderr).toBe(0);
    expect(learned.stdout).toContain('step runtime-anchor: done; stamped');
    expect(learned.stdout).toContain('record.format 2');
    expect(config(sb)).toBe(before);
    expect(readlinkSync(join(sb, '.contexture/runtime'))).toBe(CTX);
    for (const [rel, target] of ANCHOR_LINKS) {
      expect(readlinkSync(join(sb, rel)), rel).toBe(target);
    }
    const settled = await run(sb, ['migrate', '--dry-run']);
    expect(settled.code).toBe(0);
    expect(settled.stdout).toContain('nothing to migrate, nothing written');
  });

  it.skipIf(WINDOWS)(
    'names the one re-point when the runtime anchor names no binary, and the re-point settles the plan (POSIX only: a symbolic link at the anchor)',
    async () => {
    const sb = sandbox('migrate-anchor-broken');
    expect((await run(sb, ['init', '--extensions=none', '--non-interactive'])).code).toBe(0);
    expect((await run(sb, ['migrate'])).code).toBe(0);
    // a clone whose drawer kept the seven links and not the anchor: record verbs still read and
    // write, while ctx migrate refuses because its freeze and hooks start through the placed tools
    rmSync(join(sb, '.contexture/runtime'));
    const absent = await run(sb, ['migrate', '--dry-run']);
    expect(absent.code).toBe(2);
    expect(absent.stderr).toContain("the drawer's runtime anchor names no runnable binary");
    expect(absent.stderr).toContain('the tools, moves, and hooks started through them cannot run');
    expect(absent.stderr).toContain('ln -sfn "$(command -v ctx)" .contexture/runtime');
    expect(absent.stderr).not.toContain('nothing reads');
    // a moved binary: the anchor is absolute but names nothing
    symlinkSync('/nonexistent/ctx', join(sb, '.contexture/runtime'));
    const dangling = await run(sb, ['migrate', '--dry-run']);
    expect(dangling.code).toBe(2);
    expect(dangling.stderr).toContain('re-point it at this ctx');
    // the one re-point is the whole fix: the plan then reads nothing to migrate
    rmSync(join(sb, '.contexture/runtime'));
    symlinkSync(CTX, join(sb, '.contexture/runtime'));
    const settledAgain = await run(sb, ['migrate', '--dry-run']);
    expect([settledAgain.code, settledAgain.stderr]).toEqual([0, '']);
    expect(settledAgain.stdout).toContain('nothing to migrate, nothing written');
  });

  it('refuses a drawer whose runtime anchor is past the child-start limit, naming the limit', async () => {
    const sb = sandbox('migrate-long');
    const root = join(sb, 'b'.repeat(Math.max(1, 250 - sb.length - 1)));
    mkdirSync(join(root, '.contexture'), { recursive: true });
    put(join(root, '.contexture/config'), 'record.format: 1\nrecord.written-by: 0.91.0\n');
    // the harness plants the scratch tmp folder before every child, so the baseline is read after
    // one child has run and the refusal's own tree can compare equal
    expect((await run(root, ['--version'])).code).toBe(0);
    const before = treeState(join(root, '.contexture'));
    const r = await run(root, ['migrate', '--dry-run']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('the runtime anchor');
    expect(r.stderr).toContain('child-start limit of 259');
    expect(treeState(join(root, '.contexture'))).toBe(before);
  });

  it('refuses a drawer whose migration backup or state folder is past the child-start limit, naming the path', async () => {
    // the workspace and the anchor fit under 259 while the backup's migrate-<stamp>-<pid> folder
    // (about 46 characters) does not; the state folder fits, so the backup is the named path
    const sb = sandbox('migrate-long-backup');
    const root = join(sb, 'c'.repeat(Math.max(1, 220 - sb.length - 1)));
    mkdirSync(join(root, '.contexture'), { recursive: true });
    put(join(root, '.contexture/config'), 'record.format: 1\nrecord.written-by: 0.91.0\n');
    expect((await run(root, ['--version'])).code).toBe(0);
    const before = treeState(join(root, '.contexture'));
    const r = await run(root, ['migrate', '--dry-run']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the migration's backup");
    expect(r.stderr).toContain('child-start limit of 259');
    expect(treeState(join(root, '.contexture'))).toBe(before);
  });

  it('refuses a workspace module whose config script sources config-lib, and keeps an ordinary one', async () => {
    const sb = await shellEra('migrate-shell-module');
    writeWorkspaceModule(sb, 'notes', false);
    writeWorkspaceModule(sb, 'mine', true);
    plantShellRuntime(sb);
    const before = treeState(join(sb, '.contexture'));
    const refused = await run(sb, ['migrate', '--dry-run']);
    expect(refused.code).toBe(1);
    expect(refused.stderr.trim()).toBe(
      "ctx migrate: error: the workspace module 'mine' carries 'scripts/config', which sources config-lib for config_owner_verb; the native engine has no config-lib: keep its config schema, declare '# config: owner' in its manifest, and delete the script verb, or disable it by name: move its folder out of the modules root (or rename it outside the module name rule), then retry (ERR_INVALID_TRANSITION)",
    );
    expect(treeState(join(sb, '.contexture'))).toBe(before);

    mkdirSync(join(sb, '.contexture/modules-disabled'), { recursive: true });
    renameSync(join(sb, '.contexture/modules/mine'), join(sb, '.contexture/modules-disabled/mine'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('workspace: 1 module kept: notes');
    const real = await run(sb, ['migrate']);
    expect(real.code, real.stderr).toBe(0);
    expect(real.stdout).toContain('format-0 workspace: 1 module kept: notes');

    const listed = await run(sb, ['notes', 'list']);
    expect([listed.code, listed.stderr]).toEqual([0, '']);
    expect(listed.stdout).toBe('notes\n');
  });

  it('rewrites the staged loader when a foreign AGENTS.md is preserved', async () => {
    const sb = await shellEra('migrate-shell-staged');
    mkdirSync(join(sb, '.contexture/tmp'), { recursive: true });
    const loader = readFileSync(join(sb, 'AGENTS.md'));
    writeFileSync(join(sb, '.contexture/tmp/AGENTS.loader.md'), loader);
    const foreign = '# the workspace rules\n\nKeep this file.\n';
    writeFileSync(join(sb, 'AGENTS.md'), foreign);
    plantShellRuntime(sb);
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toBe(foreign);
    expect(readFileSync(join(sb, '.contexture/tmp/AGENTS.loader.md'), 'utf8')).toContain('ctx compose');
    expect(r.stdout).toContain('format-0 loaders: 1 rewritten to ctx compose');
  });

  it('accepts the whole v0.89 line, v0.89.0 as well as the v0.89.1 patch', async () => {
    const sb = await shellEra('migrate-shell-line');
    writeFileSync(join(sb, 'AGENTS.md'), readFileSync(join(sb, 'AGENTS.md'), 'utf8').replace('v0.89.1', 'v0.89.0'));
    writeFileSync(join(sb, '.contexture/laws/core.md'), readFileSync(join(sb, '.contexture/laws/core.md'), 'utf8').replace('v0.89.1', 'v0.89.0'));
    plantShellRuntime(sb);
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('ctx migrate: plan (shell-era drawer v0.89.0, record format 0');
    expect(dry.stdout).toContain('official catalog at v0.89.0');
  });

  it('refuses an older drawer, naming its release Updating guide, and writes nothing', async () => {
    const sb = await shellEra('migrate-shell-older');
    writeFileSync(join(sb, 'AGENTS.md'), readFileSync(join(sb, 'AGENTS.md'), 'utf8').replace('v0.89.1', 'v0.88.0'));
    writeFileSync(join(sb, '.contexture/laws/core.md'), readFileSync(join(sb, '.contexture/laws/core.md'), 'utf8').replace('v0.89.1', 'v0.88.0'));
    plantShellRuntime(sb);
    const before = treeState(join(sb, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(sb, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('the drawer is contexture v0.88.0');
      expect(r.stderr).toContain('the format 0 step accepts only the last in-drawer release (the v0.89 line)');
      expect(r.stderr).toContain('v0.88.0 Updating guide (docs/adoption.md#updating at v0.88.0)');
      expect(r.stderr).toContain('ERR_CAPABILITY_UNSUPPORTED');
    }
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(existsSync(join(sb, entryFile('.contexture/ctx')))).toBe(true);

    // the v0.85.0 drawer the task names: refused toward its own Updating guide, never migrated
    const oldest = await shellEra('migrate-shell-v085');
    writeFileSync(join(oldest, 'AGENTS.md'), readFileSync(join(oldest, 'AGENTS.md'), 'utf8').replace('v0.89.1', 'v0.85.0'));
    writeFileSync(join(oldest, '.contexture/laws/core.md'), readFileSync(join(oldest, '.contexture/laws/core.md'), 'utf8').replace('v0.89.1', 'v0.85.0'));
    plantShellRuntime(oldest);
    const oldestBefore = treeState(join(oldest, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(oldest, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('the drawer is contexture v0.85.0');
      expect(r.stderr).toContain('v0.85.0 Updating guide (docs/adoption.md#updating at v0.85.0)');
      expect(r.stderr).toContain('ERR_CAPABILITY_UNSUPPORTED');
    }
    expect(treeState(join(oldest, '.contexture'))).toBe(oldestBefore);
    expect(existsSync(join(oldest, entryFile('.contexture/ctx')))).toBe(true);
  });

  it('refuses an above-line drawer, a malformed core header, and a mismatched pair, writing nothing', async () => {
    const above = await shellEra('migrate-shell-above');
    replaceLine(join(above, 'AGENTS.md'), 'v0.89.1', 'v0.90.0');
    replaceLine(join(above, '.contexture/laws/core.md'), 'v0.89.1', 'v0.90.0');
    plantShellRuntime(above);
    const aboveBefore = treeState(join(above, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(above, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('newer than the last in-drawer release');
      expect(r.stderr).toContain('its own Updating guide (docs/adoption.md#updating at v0.90.0)');
      expect(r.stderr).toContain('ERR_CAPABILITY_UNSUPPORTED');
    }
    expect(treeState(join(above, '.contexture'))).toBe(aboveBefore);
    expect(existsSync(join(above, entryFile('.contexture/ctx')))).toBe(true);

    const malformed = await shellEra('migrate-shell-malformed');
    const core = readFileSync(join(malformed, '.contexture/laws/core.md'), 'utf8').split('\n');
    core[0] = '# contexture v0.89';
    writeFileSync(join(malformed, '.contexture/laws/core.md'), core.join('\n'));
    plantShellRuntime(malformed);
    const malformedBefore = treeState(join(malformed, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(malformed, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('is not v<major>.<minor>.<patch>');
      expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    }
    expect(treeState(join(malformed, '.contexture'))).toBe(malformedBefore);
    expect(existsSync(join(malformed, entryFile('.contexture/ctx')))).toBe(true);

    const mismatch = await shellEra('migrate-shell-mismatch');
    replaceLine(join(mismatch, '.contexture/laws/core.md'), 'v0.89.1', 'v0.89.0');
    plantShellRuntime(mismatch);
    const mismatchBefore = treeState(join(mismatch, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(mismatch, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('the loader AGENTS.md says v0.89.1 and the core law source says v0.89.0');
      expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    }
    expect(treeState(join(mismatch, '.contexture'))).toBe(mismatchBefore);
    expect(existsSync(join(mismatch, entryFile('.contexture/ctx')))).toBe(true);
  });

  it('keeps the vendored catalog when a catalog line points at it or a folder beyond the five names it', async () => {
    const line = await shellEra('migrate-shell-catalog-line');
    appendFileSync(join(line, '.contexture/config'), 'catalog.mine: ./.contexture/catalog\n');
    plantShellRuntime(line);
    const r = await run(line, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(line, '.contexture/catalog'))).toBe(true);
    expect(config(line)).toContain('catalog.mine: ./.contexture/catalog');
    expect(config(line)).toContain('extension.docs-discipline: ahmetegesel/contexture/extensions/docs-discipline@v0.89.1');

    const extra = await shellEra('migrate-shell-catalog-extra');
    const mine = join(extra, '.contexture/catalog/mine');
    mkdirSync(join(mine, '.contexture/extensions/modules/mine'), { recursive: true });
    writeFileSync(join(mine, 'manifest'), '# summary: mine\n# kind: feature\n# version: 0.1.0\n# part: module modules/mine\n');
    writeFileSync(
      join(mine, '.contexture/extensions/modules/mine/module'),
      '# summary: mine\n# command: mine scripts/mine\n',
    );
    plantShellRuntime(extra);
    const e = await run(extra, ['migrate']);
    expect(e.code, e.stderr).toBe(0);
    expect(existsSync(join(extra, '.contexture/catalog'))).toBe(true);

    const path = await shellEra('migrate-shell-catalog-path');
    replaceLine(
      join(path, '.contexture/config'),
      'extension.docs-discipline: docs-discipline',
      'extension.docs-discipline: ./.contexture/catalog/docs-discipline',
    );
    plantShellRuntime(path);
    const p = await run(path, ['migrate']);
    expect(p.code, p.stderr).toBe(0);
    expect(existsSync(join(path, '.contexture/catalog'))).toBe(true);
    expect(config(path)).toContain('extension.docs-discipline: ./.contexture/catalog/docs-discipline');
  });

  it('refreshes the shipped sources to the configured official catalog, keeping the vendored copy when it is off or the folder itself', async () => {
    const mirror = await shellEra('migrate-shell-official-mirror');
    appendFileSync(join(mirror, '.contexture/config'), 'catalog.official: myorg/mirror/extensions\n');
    plantShellRuntime(mirror);
    const m = await run(mirror, ['migrate']);
    expect(m.code, m.stderr).toBe(0);
    expect(config(mirror)).toContain('extension.docs-discipline: myorg/mirror/extensions/docs-discipline@v0.89.1');
    expect(existsSync(join(mirror, '.contexture/catalog'))).toBe(false);

    const off = await shellEra('migrate-shell-official-off');
    appendFileSync(join(off, '.contexture/config'), 'catalog.official: none\n');
    plantShellRuntime(off);
    const o = await run(off, ['migrate']);
    expect(o.code, o.stderr).toBe(0);
    expect(config(off)).toContain('extension.docs-discipline: ./.contexture/catalog/docs-discipline');
    expect(existsSync(join(off, '.contexture/catalog'))).toBe(true);

    const folder = await shellEra('migrate-shell-official-folder');
    appendFileSync(join(folder, '.contexture/config'), 'catalog.official: ./.contexture/catalog\n');
    plantShellRuntime(folder);
    const f = await run(folder, ['migrate']);
    expect(f.code, f.stderr).toBe(0);
    expect(config(folder)).toContain('extension.docs-discipline: ./.contexture/catalog/docs-discipline');
    expect(existsSync(join(folder, '.contexture/catalog'))).toBe(true);
  });

  it('refuses an unreadable or malformed workspace configuration before any write', async () => {
    const nul = await shellEra('migrate-shell-config-nul');
    appendFileSync(join(nul, '.contexture/config'), '\0\n');
    plantShellRuntime(nul);
    const nulBefore = treeState(join(nul, '.contexture'));
    for (const args of [['migrate', '--dry-run'], ['migrate']]) {
      const r = await run(nul, args);
      expect(r.code, args.join(' ')).toBe(2);
      expect(r.stderr).toContain('NUL byte');
      expect(r.stderr).toContain('ERR_STORAGE_READ');
    }
    expect(treeState(join(nul, '.contexture'))).toBe(nulBefore);
    expect(existsSync(join(nul, entryFile('.contexture/ctx')))).toBe(true);

    const bad = await shellEra('migrate-shell-config-bad');
    appendFileSync(join(bad, '.contexture/config'), 'extension.probe: "unclosed\n');
    plantShellRuntime(bad);
    const badBefore = treeState(join(bad, '.contexture'));
    const r = await run(bad, ['migrate', '--dry-run']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the line 'extension.probe' is malformed");
    expect(r.stderr).toContain('ERR_INVALID_ARGUMENT');
    expect(treeState(join(bad, '.contexture'))).toBe(badBefore);
  });

  it('leaves a driver extension installed through the format 0 step, its LF and CRLF record kinds read alike', async () => {
    for (const [label, eol] of [
      ['migrate-shell-driver-lf', '\n'],
      ['migrate-shell-driver-crlf', '\r\n'],
    ] as const) {
      const sb = await shellEra(label);
      const state = join(sb, '.contexture/extensions/.state');
      mkdirSync(state, { recursive: true });
      writeFileSync(join(state, 'fakedriver.files'), `version 0.1.0${eol}kind driver${eol}`);
      mkdirSync(join(sb, '.contexture/extensions/modules/fakedriver'), { recursive: true });
      writeFileSync(
        join(sb, '.contexture/extensions/modules/fakedriver/module'),
        '# summary: a fake driver\n# command: fd scripts/fd\n',
      );
      appendFileSync(join(sb, '.contexture/config'), 'extension.fakedriver: ./sources/fakedriver\n');
      plantShellRuntime(sb);
      const r = await run(sb, ['migrate']);
      expect(r.code, r.stderr).toBe(0);
      expect(r.stdout).toContain('format-0 extension fakedriver: left installed');
      expect(recordKind(sb, 'fakedriver')).toBe('driver');
      expect(config(sb)).toContain('extension.fakedriver: ./sources/fakedriver');
    }
  });

  it('resumes after the vendored catalog removal from the backup copy', async () => {
    const sb = await shellEra('migrate-shell-resume-catalog');
    plantShellRuntime(sb);
    const first = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'format-0-catalog' });
    expect(first.code).toBe(1);
    expect(first.stderr).toContain('stopped after the vendored catalog removal');
    expect(existsSync(join(sb, '.contexture/catalog'))).toBe(false);
    const made = backups(sb);
    expect(made.length).toBe(1);
    expect(
      existsSync(
        join(sb, '.contexture/backups', made[0]!, 'runtime/.contexture/catalog/docs-discipline/manifest'),
      ),
    ).toBe(true);
    const second = await run(sb, ['migrate']);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain(extensionsLine(WINDOWS ? 0 : 5, 0, 0));
    expect(second.stdout).toContain('.contexture/backups/');
    expect(config(sb)).toContain('record.format: 2');
    const again = await run(sb, ['migrate', '--dry-run']);
    expect(again.stdout).toContain('step records-cleanup: remove 0 old documents and 4 old rhythm files');
    const done = await run(sb, ['migrate']);
    expect(done.code, done.stderr).toBe(0);
    expect((await run(sb, ['migrate', '--dry-run'])).stdout).toContain(
      'nothing to migrate, nothing written',
    );
  });

  it('leaves an extension with an unmet need uninstalled, its data kept and named', async () => {
    const sb = await shellEra('migrate-shell-unmet');
    writeProbe(sb);
    await installProbe(sb);
    await putProbeData(sb);
    clearProbeMarkers(sb);
    writeProbe(sb, true);
    plantShellRuntime(sb);
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(extensionsLine(WINDOWS ? 0 : 5, 1));
    expect(r.stdout).toContain('format-0 extension probe at 0.1.0: left uninstalled, its data kept: an unmet need');
    for (const m of probeMarkers(sb)) expect(existsSync(m), m).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/.state/probe.files'))).toBe(false);
    expect(existsSync(probeModule(sb))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/.state/retained/probe'))).toBe(true);
    expect(readFileSync(join(sb, '.contexture/probe/probe1'), 'utf8')).toBe('kept\n');
    expect(config(sb)).toContain('extension.probe: ./sources/probe');
    expect((await run(sb, ['unit', 'list'])).code).toBe(0);
  });

  it('resumes an interrupted format 0 step from its marker', async () => {
    const sb = await shellEra('migrate-shell-resume');
    plantShellRuntime(sb);
    const first = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'format-0-mid' });
    expect(first.code).toBe(1);
    expect(first.stderr).toContain('stopped inside the format 0 step');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/shell-era'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/ctx'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/ctx.exe'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/catalog'))).toBe(true);
    const second = await run(sb, ['migrate']);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain('resuming from the last stamped step');
    expect(second.stdout).toContain('format-0 loaders: 1 rewritten to ctx compose');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    expect(config(sb)).toContain('record.format: 2');

    // a kill past the step's stamp leaves no closing line; the run that settles the drawer must
    // still print the team command and name the drawer's real format
    const late = await shellEra('migrate-shell-resume-stamped');
    plantShellRuntime(late);
    const lateFirst = await run(late, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'format-0' });
    expect(lateFirst.code).toBe(1);
    expect(lateFirst.stdout).not.toContain('git ls-files -z -- .contexture');
    const lateSecond = await run(late, ['migrate']);
    expect(lateSecond.code, lateSecond.stderr).toBe(0);
    expect(lateSecond.stdout).toContain('record format 2');
    expect(lateSecond.stdout).toContain(
      'git ls-files -z -- .contexture AGENTS.md AGENTS.workspace.md AGENTS.local.md CLAUDE.md GEMINI.md | git add --renormalize --pathspec-from-file=- --pathspec-file-nul',
    );
  });

  it('seeds the LF block once when absent, keeps an existing block whole, and refuses a half block', { timeout: LF_CASE_TIMEOUT_MS }, async () => {
    const absent = await shellEra('migrate-shell-lf-absent');
    rmSync(join(absent, '.gitattributes'), { force: true });
    plantShellRuntime(absent);
    expect((await run(absent, ['migrate'], {}, FORMAT_ZERO_MIGRATE_TIMEOUT_MS)).code).toBe(0);
    const seeded = readFileSync(join(absent, '.gitattributes'), 'utf8');
    expect(seeded.startsWith('# contexture: begin LF line endings\n')).toBe(true);

    const whole = await shellEra('migrate-shell-lf-whole');
    const block = readFileSync(join(absent, '.gitattributes'), 'utf8').split('\n').filter((l) => l.startsWith('# contexture:') || l.startsWith('.contexture/') || l.startsWith('/AGENTS') || l.startsWith('/CLAUDE') || l.startsWith('/GEMINI')).join('\n');
    writeFileSync(join(whole, '.gitattributes'), `root text=auto\n${block}\n`);
    plantShellRuntime(whole);
    expect((await run(whole, ['migrate'], {}, FORMAT_ZERO_MIGRATE_TIMEOUT_MS)).code).toBe(0);
    expect(readFileSync(join(whole, '.gitattributes'), 'utf8')).toBe(`root text=auto\n${block}\n`);

    const half = await shellEra('migrate-shell-lf-half');
    writeFileSync(join(half, '.gitattributes'), 'root text=auto\n# contexture: begin LF line endings\n');
    plantShellRuntime(half);
    const before = treeState(join(half, '.contexture'));
    const r = await run(half, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('.gitattributes holds the LF block');
    expect(r.stderr).toContain('begin line without its end line');
    expect(treeState(join(half, '.contexture'))).toBe(before);
    expect(existsSync(join(half, entryFile('.contexture/ctx')))).toBe(true);
  });
});
