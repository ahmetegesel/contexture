import {
  appendFileSync,
  chmodSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec, type Run } from '../support/exec';
import { FALLBACK_ROOT, lockPath, moveMarker, RECORD_ROOT } from '../support/drawer';
import { plantShellRuntime, shellEra } from '../support/shell-era';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env });
const config = (sb: string): string => readFileSync(join(sb, '.contexture/config'), 'utf8');
const journal = (sb: string, unit = 'u1'): string => join(sb, RECORD_ROOT, unit, 'journal.md');
const backups = (sb: string): string[] =>
  existsSync(join(sb, '.contexture/backups'))
    ? readdirSync(join(sb, '.contexture/backups')).filter((n) => n.startsWith('migrate-'))
    : [];
const resolver = (sb: string): string => join(sb, '.contexture/storage/scripts/driver-resolver');

const entry = (slug: string, ref: string): string =>
  `\n@entry ${slug}\n  ANCHOR: A1\n  WHAT: "an old pointer"\n  THREAD: none\n  REF: "${ref}"\n`;

async function unit(sb: string, name = 'u1'): Promise<void> {
  const r = await run(sb, ['unit', 'bootstrap', name, 'probe']);
  expect(r.code, r.stderr).toBe(0);
}

async function version(sb: string): Promise<string> {
  const r = await run(sb, ['--version']);
  expect(r.code).toBe(0);
  return r.stdout.trim().replace(/^ctx /, '');
}

describe('ctx migrate: the plan and the dry run', () => {
  it('prints the plan and each step changes and writes nothing', async () => {
    const sb = stage('posix', 'migrate-dry');
    await unit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const before = treeState(join(sb, '.contexture'));
    const r = await run(sb, ['migrate', '--dry-run']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('ctx migrate: plan (record.format 1, written by no ctx yet)');
    expect(r.stdout).toContain('step pointer-rewrite: 1 old pointer in 1 artifacts (u1/journal: 1)');
    expect(r.stdout).toContain('step record-format: write record.format 1 and record.written-by ctx');
    expect(r.stdout).toContain('dry run: 2 steps, nothing written');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);
    expect(readFileSync(journal(sb), 'utf8')).toContain('REF: "journal#old"');
  });

  it("leaves a dead writer's batch untouched, so the dry run writes nothing", async () => {
    const sb = stage('posix', 'migrate-dry-dead');
    await unit(sb);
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
    const sb = stage('posix', 'migrate-help');
    const r = await run(sb, ['migrate', '--help']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('usage: ctx migrate [--dry-run]');
  });
});

describe('ctx migrate: the run, the backup and the stamp', () => {
  it('rewrites the pointer, backs the old bytes up, and stamps the format with the writing ctx', async () => {
    const sb = stage('posix', 'migrate-run');
    await unit(sb);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    const ctxVersion = await version(sb);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain(`migrated: 2 steps; record.format 1, written by ctx ${ctxVersion}`);
    expect(readFileSync(journal(sb), 'utf8')).toContain('REF: "unit#u1/entry/old"');
    expect(config(sb)).toContain('record.format: 1');
    expect(config(sb)).toContain(`record.written-by: ${ctxVersion}`);
    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = join(sb, '.contexture/backups', made[0]);
    expect(readFileSync(join(kept, 'files/u1/journal.md'), 'utf8')).toContain('REF: "journal#old"');
    expect(readFileSync(join(kept, 'MANIFEST'), 'utf8')).toContain(`ctx: ${ctxVersion}`);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    const audit = await run(sb, ['unit', 'audit', 'u1']);
    expect([audit.code, audit.stderr]).toEqual([0, '']);
  });

  it('moves a unit still in the deprecated root whole and removes the emptied root', async () => {
    const sb = stage('posix', 'migrate-root');
    await unit(sb);
    put(join(sb, FALLBACK_ROOT, 'u2/state.md'), 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "fallback"\nrepos: []\n');
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.stdout).toContain('step root-move: check 2 units; 1 in the deprecated root (u2)');
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u2/state.md'))).toBe(true);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('root-move: 2 units checked, 1 moved out of the deprecated root');
    expect(existsSync(join(sb, RECORD_ROOT, 'u2/state.md'))).toBe(true);
    expect(existsSync(join(sb, FALLBACK_ROOT))).toBe(false);
  });

  it('refuses a unit held in both roots and moves nothing of it', async () => {
    const sb = stage('posix', 'migrate-root-conflict');
    await unit(sb);
    put(join(sb, FALLBACK_ROOT, 'u1/state.md'), 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "both"\nrepos: []\n');
    put(join(sb, FALLBACK_ROOT, 'u2/state.md'), 'status: ACTIVE\ncurrent_anchor: A1\nobjective: "fallback"\nrepos: []\n');
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("key prefix 'u1/' is held in both roots");
    expect(r.stderr).toContain('ERR_ENTITY_EXISTS');
    expect(existsSync(join(sb, FALLBACK_ROOT, 'u2/state.md'))).toBe(true);
  });

  it('refuses a unit held in both roots alone, with no fallback unit to trigger the step', async () => {
    const sb = stage('posix', 'migrate-root-both-alone');
    await unit(sb);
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
    const sb = stage('posix', 'migrate-root-both-later');
    await unit(sb);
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
    const sb = stage('posix', 'migrate-dead-holder');
    await unit(sb);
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
    const sb = stage('posix', 'migrate-live-holder');
    await unit(sb);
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
    const sb = stage('posix', 'migrate-resume');
    await unit(sb);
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
    expect(second.stdout).toContain('1 step, resuming from the last stamped step');
    expect(second.stdout).toContain('resume: pointer-rewrite already stamped at ctx ');
    expect(second.stdout).toContain(`ctx migrate: backup ${backup}`);
    expect(second.stdout).toContain('migrated: 1 step');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    expect(config(sb)).toContain('record.written-by: ');
  });
});

describe('ctx migrate: the refusals', () => {
  it('refuses a drawer newer than this ctx, naming the ctx that wrote it', async () => {
    const sb = stage('posix', 'migrate-newer');
    writeFileSync(join(sb, '.contexture/config'), 'record.format: 3\nrecord.written-by: 9.9.9\n');
    for (const args of [['unit', 'list'], ['migrate'], ['migrate', '--dry-run']]) {
      const r = await run(sb, args);
      expect(r.code, args.join(' ')).toBe(1);
      expect(r.stderr).toContain('record.format is 3, written by ctx 9.9.9');
      expect(r.stderr).toContain('newer than this ctx reads (1)');
      expect(r.stderr).toContain('ERR_INVALID_TRANSITION');
    }
  });

  it('serves a shell-era drawer to ctx migrate alone', async () => {
    const sb = await shellEra('migrate-shell-serve');
    plantShellRuntime(sb);
    expect(lstatSync(join(sb, '.contexture/ctx')).isFile()).toBe(true);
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
    `# summary: the migrate probe\n# kind: feature\n# version: 0.1.0\n# part: module modules/probe\n${needs ? '# needs: migrate-no-such-program\n' : ''}`,
  );
  writeFileSync(
    join(src, '.contexture/extensions/modules/probe/module'),
    '# summary: the migrate probe module\n# command: probe scripts/probe\n# command: probe-ping scripts/ping\n',
  );
  writeFileSync(join(src, '.contexture/extensions/modules/probe/data'), 'root: .contexture/probe\nkey: <id>\n');
  for (const p of ['probe', 'ping']) {
    const at = join(src, `.contexture/extensions/modules/probe/scripts/${p}`);
    writeFileSync(at, `#!/bin/sh\nprintf '${p}\\n'\n`);
    chmodSync(at, 0o755);
  }
  const hook = join(src, 'hooks/install');
  writeFileSync(hook, '#!/bin/sh\nprintf ran > "$CTX_ROOT/.contexture/tmp/probe-hook"\n');
  chmodSync(hook, 0o755);
}

async function installProbe(sb: string): Promise<void> {
  const r = await run(sb, ['extension', 'install', './sources/probe']);
  expect(r.code, r.stderr).toBe(0);
}

async function putProbeData(sb: string): Promise<void> {
  const r = await exec(CTX, ['_data', 'put', 'probe1'], {
    cwd: sb,
    input: 'kept\n',
    env: { CTX_MODULE: 'probe', CTX_MODULE_DIR: probeModule(sb) },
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

describe('ctx migrate: the format 0 shell-era step', () => {
  it('migrates a v0.89.1 drawer built from its tag: the runtime copies go, the extensions reinstall with their data, and the drawer boots', async () => {
    const sb = await shellEra('migrate-shell-full');
    const unit = await run(sb, ['unit', 'bootstrap', 'u1', 'the shell era probe']);
    expect(unit.code, unit.stderr).toBe(0);
    appendFileSync(journal(sb), entry('2026-01-01-old', 'journal#old'));
    mkdirSync(join(sb, '.contexture/docs/probe'), { recursive: true });
    writeFileSync(join(sb, '.contexture/docs/probe/probe.md'), '# probe\n\nA doc kept across the migration.\n');
    cpSync(join(sb, '.contexture/catalog/git'), join(sb, 'sources/git'), { recursive: true });
    writeProbe(sb);
    await installProbe(sb);
    await putProbeData(sb);
    expect(existsSync(join(sb, '.contexture/tmp/probe-hook'))).toBe(true);
    rmSync(join(sb, '.contexture/tmp/probe-hook'), { force: true });
    replaceLine(join(sb, '.contexture/config'), 'extension.git: git', 'extension.git: ./sources/git');
    replaceLine(
      join(sb, '.contexture/config'),
      'extension.docs-discipline: docs-discipline',
      'package.docs-discipline: docs-discipline',
    );
    writeFileSync(join(sb, '.gitattributes'), '* text=auto\n*.sh text eol=lf\n');
    plantShellRuntime(sb);

    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('ctx migrate: plan (shell-era drawer v0.89.1, record format 0, written by no ctx yet)');
    expect(dry.stdout).toContain('step format-0: accept the last in-drawer release (v0.89.1)');
    expect(dry.stdout).toContain('runtime: back up and remove');
    expect(dry.stdout).toContain('package lines: 1 rewritten as extension lines');
    expect(dry.stdout).toContain('extensions: 6 installed reinstalled from their sources');
    expect(dry.stdout).toContain('loaders: 1 rewritten to ctx compose');
    expect(dry.stdout).toContain('LF block: seed once, last');
    expect(dry.stdout).toContain('step pointer-rewrite: 1 old pointer');
    expect(dry.stdout).toContain('dry run: 2 steps, nothing written');
    expect(treeState(join(sb, '.contexture'))).toBe(before);

    const real = await run(sb, ['migrate']);
    expect(real.code, real.stderr).toBe(0);
    expect(real.stderr).not.toContain('error');
    expect(real.stdout).toContain('migrated: 2 steps; record.format 1, written by ctx');
    expect(real.stdout).toContain('format-0 extensions: 6 reinstalled, 0 left uninstalled for an unmet need');
    expect(real.stdout).toContain('format-0 loaders: 1 rewritten to ctx compose');

    const cfg = config(sb);
    expect(cfg).not.toContain('package.');
    expect(cfg).toContain('extension.docs-discipline: ahmetegesel/contexture/extensions/docs-discipline@v0.89.1');
    expect(cfg).toContain('extension.git: ./sources/git');
    expect(cfg).toContain('extension.probe: ./sources/probe');
    expect(cfg).toContain('record.format: 1');
    expect(cfg).toContain('record.written-by: ');

    expect(existsSync(join(sb, '.contexture/ctx'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/catalog'))).toBe(false);
    const tool = join(sb, '.contexture/storage/scripts/store-clear');
    expect(lstatSync(tool).isSymbolicLink()).toBe(true);
    expect(readlinkSync(tool)).toBe(CTX);
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).not.toContain('.contexture/ctx');
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toContain('ctx compose');
    expect(firstLine(join(sb, 'AGENTS.md'))).toContain('# contexture v');

    const attrs = readFileSync(join(sb, '.gitattributes'), 'utf8');
    expect(attrs.split('# contexture: begin LF line endings').length - 1).toBe(1);
    expect(attrs).toContain('* text=auto\n*.sh text eol=lf\n');

    expect(readFileSync(journal(sb), 'utf8')).toContain('REF: "unit#u1/entry/old"');
    expect(readFileSync(join(sb, '.contexture/docs/probe/probe.md'), 'utf8')).toContain('A doc kept');
    expect(existsSync(join(sb, '.contexture/tmp/probe-hook'))).toBe(false);
    expect(readFileSync(join(sb, '.contexture/probe/probe1'), 'utf8')).toBe('kept\n');
    expect(readFileSync(join(sb, '.contexture/extensions/.state/probe.files'), 'utf8')).toContain('version 0.1.0');

    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = join(sb, '.contexture/backups', made[0]!);
    expect(readFileSync(join(kept, 'runtime/.contexture/ctx')).length).toBeGreaterThan(0);
    expect(readFileSync(join(kept, 'root/AGENTS.md'), 'utf8')).toContain('.contexture/ctx');
    expect(readFileSync(join(kept, 'files/u1/journal.md'), 'utf8')).toContain('REF: "journal#old"');

    expect((await run(sb, ['unit', 'list'])).code).toBe(0);
    expect((await run(sb, ['compose', '--check'])).code).toBe(0);
    const again = await run(sb, ['migrate', '--dry-run']);
    expect(again.code).toBe(0);
    expect(again.stdout).toContain('nothing to migrate, nothing written');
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
    expect(existsSync(join(sb, '.contexture/ctx'))).toBe(true);
  });

  it('leaves an extension with an unmet need uninstalled, its data kept and named', async () => {
    const sb = await shellEra('migrate-shell-unmet');
    writeProbe(sb);
    await installProbe(sb);
    await putProbeData(sb);
    writeProbe(sb, true);
    plantShellRuntime(sb);
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('format-0 extensions: 5 reinstalled, 1 left uninstalled for an unmet need');
    expect(r.stdout).toContain('format-0 extension probe at 0.1.0: left uninstalled, its data kept: an unmet need');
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
    expect(existsSync(join(sb, '.contexture/catalog'))).toBe(true);
    const second = await run(sb, ['migrate']);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain('resuming from the last stamped step');
    expect(second.stdout).toContain('format-0 loaders: 1 rewritten to ctx compose');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    expect(config(sb)).toContain('record.format: 1');
  });

  it('seeds the LF block once when absent, keeps an existing block whole, and refuses a half block', async () => {
    const absent = await shellEra('migrate-shell-lf-absent');
    writeFileSync(join(absent, '.gitattributes'), 'root text=auto\n');
    plantShellRuntime(absent);
    expect((await run(absent, ['migrate'])).code).toBe(0);
    const seeded = readFileSync(join(absent, '.gitattributes'), 'utf8');
    expect(seeded.startsWith('root text=auto\n# contexture: begin LF line endings\n')).toBe(true);

    const whole = await shellEra('migrate-shell-lf-whole');
    const block = readFileSync(join(absent, '.gitattributes'), 'utf8').split('\n').filter((l) => l.startsWith('# contexture:') || l.startsWith('.contexture/') || l.startsWith('/AGENTS') || l.startsWith('/CLAUDE') || l.startsWith('/GEMINI')).join('\n');
    writeFileSync(join(whole, '.gitattributes'), `root text=auto\n${block}\n`);
    plantShellRuntime(whole);
    expect((await run(whole, ['migrate'])).code).toBe(0);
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
    expect(existsSync(join(half, '.contexture/ctx'))).toBe(true);
  });
});
