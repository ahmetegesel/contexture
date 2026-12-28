import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { copyExtensionTree, placeHostBinary } from '@support/extension-copy';
import { sandbox } from '@support/sandbox';
import { fresh, seed } from '@support/snapshot';
import { CORPUS, docs, placeDist, PLUGIN, SAMPLE } from '../support/corpus';
import { git, gitCommit, gitInit } from '../support/git';
import { CTX } from '@support/ctx';

// the docs namespace rooted in the drawer: an adopter's own docs folder is never the corpus,
// the install hook's old-place guard, and the data-format acceptance gate over an unconverted
// corpus with the upgrade hook handing its record writes back for ctx migrate to land

const ctx = (sb: string, args: readonly string[], env: Record<string, string> = {}, input = ''): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env: { GIT_CEILING_DIRECTORIES: dirname(sb), ...env }, input });

const install = (sb: string, pkg: string = PLUGIN): Promise<Run> => ctx(sb, ['extension', 'install', pkg]);

async function must(r: Promise<Run>, what: string): Promise<Run> {
  const run = await r;
  if (run.code !== 0) throw new Error(`${what}: rc ${run.code}: ${run.stdout}${run.stderr}`);
  return run;
}

const OLD_DOC = '@doc capability demo\n  repo: workspace\n  description: "demo"\n  sources: [src/demo.sh]\n  keywords: [demo]\n';

// the extension as the format-1 release shipped it: its corpus is plain markdown under the
// same drawer folder, and its install record holds data-format 1
function oldPackage(): string {
  const pkg = join(sandbox('docs-old-format'), 'docs-discipline');
  copyExtensionTree(PLUGIN, pkg, (src) => src !== join(PLUGIN, 'tests'));
  placeHostBinary(PLUGIN, pkg);
  const manifest = join(pkg, '.contexture/extensions/modules/docs/module');
  writeFileSync(manifest, readFileSync(manifest, 'utf8').replace(/^# data-format: 2$/m, '# data-format: 1'));
  return pkg;
}

function files(dir: string, base = dir): Record<string, string> {
  if (!existsSync(dir)) return {};
  const out: Record<string, string> = {};
  for (const name of readdirSync(dir).sort()) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) Object.assign(out, files(path, base));
    else out[path.slice(base.length + 1)] = readFileSync(path, 'utf8');
  }
  return out;
}

function hookEnv(sb: string): Record<string, string> {
  return {
    CTX_ROOT: sb,
    CTX_MODULE: 'docs',
    CTX_MODULE_DIR: join(sb, '.contexture/extensions/modules/docs'),
    CTX_BIN: CTX,
    LC_ALL: 'C',
  };
}

const HOOK_REFUSAL = /^docs install: the corpus still sits at its old place \(docs\/<repo>\/ for (.+)\) while the corpus this module serves holds no doc; move each of those folders once, as docs\/adoption.md \(Updating\) shows, then install again$/m;
const MIGRATE_OWED = 'docs install: the docs corpus is at its old data format; ctx migrate is owed to convert it\n';
const MIGRATE_REFUSAL = 'the docs corpus is not migrated yet; run ctx migrate to convert it (ERR_INVALID_TRANSITION)';

beforeAll(() => {
  placeDist();
});

describe("the docs namespace rooted in the drawer, beside an adopter's own docs folder", () => {
  it('[docs-module-r2, docs-module-r5] a tracked guide and an adopter\'s nested pages are never corpus docs, keys, or strays', async () => {
    const sb = await seed(async (s) => {
      await must(install(s), 'install');
      mkdirSync(join(s, 'src'));
      writeFileSync(join(s, 'src/demo.sh'), '#!/bin/sh\necho demo\n');
      await must(docs(s, ['new', 'workspace', 'demo', '--kind=capability', '--description=The demo unit.', '--sources=src/demo.sh', '--keywords=demo']), 'demo');
      mkdirSync(join(s, 'docs/guides'), { recursive: true });
      mkdirSync(join(s, 'docs/notes'), { recursive: true });
      writeFileSync(join(s, 'docs/guide.md'), '# The guide\n\nA tracked human guide.\n');
      writeFileSync(join(s, 'docs/guides/intro.md'), '# Intro\n\nAn adopter\'s own nested page.\n');
      writeFileSync(join(s, 'docs/notes/backlog.md'), '@task t\n  STATUS: TODO\n');
      writeFileSync(join(s, '.gitignore'), '.contexture/\n');
      await gitInit(s, '.gitignore', 'docs/guide.md');
      await gitCommit(s, 'h0');
    }, 'posix', 'root-adopter');
    expect(CORPUS).toBe('.contexture/docs');
    expect(existsSync(join(sb, CORPUS, 'workspace/demo.md'))).toBe(true);
    expect((await git(sb, 'ls-files', 'docs/guide.md')).stdout).toBe('docs/guide.md\n');
    const audit = await docs(sb, ['audit']);
    expect([audit.code, audit.stdout, audit.stderr]).toEqual([0, '', '']);
    const index = await docs(sb, ['query', '--index']);
    expect(index.code, index.stderr).toBe(0);
    expect(index.stdout.split('\n').filter((l) => l.trim() && !l.startsWith('index complete')).map((l) => l.split(/\s+/).slice(0, 2).join('/'))).toEqual(['workspace/demo']);
    expect(index.stdout).toContain('index complete: 1 entries');
    const get = await docs(sb, ['get', 'guides/intro/header']);
    expect([get.code, get.stdout]).toEqual([1, '']);
    expect(get.stderr).toContain('no such doc: guides/intro');
    for (const fn of [['storage.leftovers', 'docs'], ['storage.sweep', 'docs', '--dry-run']]) {
      const r = await exec('./.contexture/storage/scripts/driver-resolver', fn, { cwd: sb });
      expect(r.code, r.stderr).toBe(0);
      const answer = JSON.parse(r.stdout) as { root: { state: string; kinds: Record<string, { count: number; bytes: number }> } };
      expect(answer.root.state).toBe('walked');
      expect(Object.keys(answer.root.kinds).length).toBeGreaterThan(0);
      for (const [kind, { count, bytes }] of Object.entries(answer.root.kinds)) expect([fn[0], kind, count, bytes]).toEqual([fn[0], kind, 0, 0]);
    }
  });
});

describe('the install hook old-place guard and data-format acceptance gate', { concurrent: true }, () => {
  let legacy: string;
  beforeAll(async () => {
    legacy = await seed(async (sb) => {
      await must(install(sb, oldPackage()), 'the old package');
      mkdirSync(join(sb, '.contexture/docs/workspace'), { recursive: true });
      writeFileSync(join(sb, '.contexture/docs/workspace/demo.md'), OLD_DOC);
      const updated = await install(sb);
      if (updated.code !== 0 || !updated.stderr.includes(MIGRATE_OWED)) {
        throw new Error(`update over format 1: rc ${updated.code}: ${updated.stdout}${updated.stderr}`);
      }
    }, 'posix', 'root-legacy');
  });

  it('[plugins-r2, modules-r13] install over a format-1 install record accepts, prints ctx migrate is owed, and docs verbs refuse rc 1 until migration', async () => {
    const sb = fresh(legacy);
    const before = files(join(sb, '.contexture/docs/workspace'));
    expect(before).toEqual({ 'demo.md': OLD_DOC });
    const r = await install(sb);
    expect(r.code, r.stdout + r.stderr).toBe(0);
    expect(r.stderr).toContain(MIGRATE_OWED);
    expect(r.stderr).not.toContain('cannot read the corpus index');
    expect(files(join(sb, '.contexture/docs/workspace'))).toEqual(before);
    for (const args of [['query', '--index'], ['read', 'workspace', 'demo'], ['audit']]) {
      const refused = await docs(sb, args);
      expect(refused.code, args.join(' ')).toBe(1);
      expect(refused.stderr).toContain(MIGRATE_REFUSAL);
    }
  });

  it('[plugins-r2, modules-r13] the upgrade hook converts the old markdown over _data reads, emits records, and writes nothing', async () => {
    const sb = fresh(legacy);
    const hook = await exec(join(sb, '.contexture/extensions/modules/docs/bin/docs'), ['lifecycle', 'upgrade'], { cwd: sb, env: hookEnv(sb) });
    expect(hook.code, hook.stderr).toBe(0);
    expect(hook.stderr).toContain('docs upgrade: conversion counts:');
    expect(hook.stderr).toContain('doc: 1');
    expect(hook.stderr).toContain('blank lines (including structural separators)');
    expect(hook.stdout).toContain('item=record');
    expect(hook.stdout).toContain('container=doc');
    expect(hook.stdout).toContain('address=workspace/demo');
    expect(hook.stdout).toContain('container=repo_version');
    expect(hook.stdout).not.toContain('\n_born:');
    expect(hook.stdout).not.toContain('\n_changed:');
    expect(hook.stdout).not.toContain('\n_change:');
    expect(hook.stdout).not.toContain('\n_version:');
    expect(hook.stdout).not.toMatch(/\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z/);
    expect(readFileSync(join(sb, '.contexture/docs/workspace/demo.md'), 'utf8')).toBe(OLD_DOC);
    expect(existsSync(join(sb, '.contexture/docs/workspace/demo'))).toBe(false);
    rmSync(join(sb, '.contexture/docs/workspace/demo.md'));
    const landed = await ctx(sb, ['_data', 'record-write'], hookEnv(sb), hook.stdout);
    expect(landed.code, landed.stderr).toBe(0);
    expect(landed.stdout).toContain('"state":"created"');
    const state = join(sb, '.contexture/extensions/.state/docs-discipline.files');
    writeFileSync(state, readFileSync(state, 'utf8').replace(/^data-format docs 1$/m, 'data-format docs 2'));
    const read = await docs(sb, ['read', 'workspace', 'demo']);
    expect(read.code, read.stderr).toBe(0);
    expect(read.stdout).toBe(OLD_DOC);
  });

  it('[plugins-r2] the upgrade hook passes over a malformed old doc, naming the piece, what is off, and the fix command', async () => {
    const sb = fresh(legacy);
    writeFileSync(
      join(sb, '.contexture/docs/workspace/demo.md'),
      `${OLD_DOC}\n@see_also\n  - ref: one\n\n@see_also\n  - ref: two\n`,
    );
    const hook = await exec(join(sb, '.contexture/extensions/modules/docs/bin/docs'), ['lifecycle', 'upgrade'], { cwd: sb, env: hookEnv(sb) });
    expect(hook.code).toBe(0);
    expect(hook.stderr).toContain("docs upgrade: docs#workspace/demo: duplicate block name '@see_also' merged");
    expect(hook.stderr).toContain('fix: ctx docs remove workspace demo --reason="fix duplicate block @see_also" && ctx docs write workspace demo < <doc>');
    expect(hook.stderr).not.toContain('edit the old doc');
    expect(hook.stdout).toContain('item=record');
  });

  it('[plugins-r2, modules-r13] a fresh install beside adopter pages that are no corpus docs passes the guard and seeds nothing', async () => {
    const sb = await seed(async (s) => {
      for (const [path, body] of [
        ['docs/guides/intro.md', '# Intro\n'],
        ['docs/odd/page.md', '@doc capability other\n  repo: odd\n'],
        ['docs/my repo/page.md', '@doc capability page\n  repo: x\n'],
        ['docs/notes/late.md', '\n@doc capability late\n'],
        ['docs/.hidden/dot.md', '@doc capability dot\n'],
      ]) {
        mkdirSync(dirname(join(s, path)), { recursive: true });
        writeFileSync(join(s, path), body);
      }
    }, 'posix', 'root-pages');
    const r = await install(sb);
    expect(r.code, r.stdout + r.stderr).toBe(0);
    expect(r.stdout + r.stderr).not.toContain('docs install');
    expect(existsSync(join(sb, CORPUS, 'workspace'))).toBe(false);
    expect((await docs(sb, ['query', '--index'])).stderr).toBe('ctx docs query: the corpus is empty\n');
  });

  it('[plugins-r2] a fresh install over corpus docs left in two repos names both', async () => {
    const sb = await seed(async (s) => {
      mkdirSync(join(s, 'docs/legacy'), { recursive: true });
      mkdirSync(join(s, 'docs/api'), { recursive: true });
      writeFileSync(join(s, 'docs/legacy/old.md'), '@doc capability old\n  repo: legacy\n  description: "x"\n');
      writeFileSync(join(s, 'docs/api/svc.md'), '@doc structural svc\n  repo: api\n  description: "y"');
    }, 'posix', 'root-plant');
    const r = await install(sb);
    expect(r.code, r.stdout + r.stderr).toBe(2);
    expect(HOOK_REFUSAL.exec(r.stderr)?.[1]).toBe('api, legacy');
    expect(existsSync(join(sb, CORPUS, 'api'))).toBe(false);
    expect((await docs(sb, ['query', '--index'])).stderr).toBe('ctx docs query: the corpus is empty\n');
  });
});
