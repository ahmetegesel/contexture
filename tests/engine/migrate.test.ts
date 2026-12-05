import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec, type Run } from '../support/exec';
import { FALLBACK_ROOT, lockPath, moveMarker, RECORD_ROOT } from '../support/drawer';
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

  it('serves a shell-era drawer to ctx migrate alone: the dry run plans it, a run stops at the format 0 step', async () => {
    const sb = stage('posix', 'migrate-shell');
    put(join(sb, '.contexture/ctx'), '#!/bin/sh\n', 0o755);
    const writes = await run(sb, ['unit', 'list']);
    expect(writes.code).toBe(1);
    expect(writes.stderr).toContain('shell-era drawer (record format 0)');
    expect(writes.stderr).toContain('ctx migrate');
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('step format-0: [not built in this ctx yet]');
    expect(dry.stdout).toContain('dry run: 1 step, nothing written');
    const real = await run(sb, ['migrate']);
    expect(real.code).toBe(2);
    expect(real.stderr).toContain('the format 0 step is not built into this ctx yet');
    expect(real.stderr).toContain('ERR_CAPABILITY_UNSUPPORTED');
  });
});
