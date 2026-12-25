import { existsSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { stage } from '@support/stage';
import { unit } from '@support/unit';
import { CONVENTIONS_LINE, CORPUS, docs, MODULE, placeDist, PLUGIN, SAMPLE, stageSeed } from '../support/corpus';
import { CTX } from '@support/ctx';

let ws: string;
let binary: string;
const ctx = (args: readonly string[]): Promise<Run> => exec(CTX, args, { cwd: ws, env: { GIT_CEILING_DIRECTORIES: dirname(ws) } });
const stored = (): string => readFileSync(join(ws, CORPUS, 'workspace/conventions.md'), 'utf8');

beforeAll(() => {
  binary = placeDist();
  ws = stage('posix', 'hooks');
});

describe('the docs module part hooks, in order on one workspace', { concurrent: false }, () => {
  it('RS3a [plugins-r1, plugins-r2, modules-r13] an extension install runs the root move guard alone, silent over an empty corpus, and writes no conventions doc', async () => {
    const r = await ctx(['extension', 'install', PLUGIN]);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(ws, '.contexture/extensions/modules/docs/bin/docs'))).toBe(true);
    expect(r.stdout + r.stderr).not.toContain('docs install');
    expect((await docs(ws, ['query', 'workspace', 'conventions'])).code).toBe(1);
  });

  it('RS3b a conventions doc the workspace writes reads back through ctx docs query', async () => {
    const w = await docs(ws, ['write', 'workspace', 'conventions'], { input: readFileSync(join(SAMPLE, 'docs/workspace/conventions.md')) });
    expect(w.code, w.stderr).toBe(0);
    expect((await docs(ws, ['header', 'workspace', 'conventions', '--description=A locally kept description'])).code).toBe(0);
    const r = await docs(ws, ['query', 'workspace', 'conventions']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('A locally kept description');
  });

  it('RS3c [plugins-r2, modules-r13] a re-install leaves a present conventions doc byte for byte', async () => {
    const before = stored();
    const r = await ctx(['extension', 'install', PLUGIN]);
    expect(r.code, r.stderr).toBe(0);
    expect(stored()).toBe(before);
  });

  it('RS3d [plugins-r2, modules-r13] uninstall on the keep answer leaves the corpus whole, the hook claiming nothing about it', async () => {
    const before = stored();
    const r = await ctx(['extension', 'uninstall', 'docs-discipline', '--keep-data']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout + r.stderr).not.toContain('docs uninstall');
    expect(existsSync(join(ws, '.contexture/extensions/modules/docs'))).toBe(false);
    expect(stored()).toBe(before);
    expect(before).toContain('A locally kept description');
  });

  it('RS3e install refuses rc 2 without the workspace root context', async () => {
    const r = await exec(binary, ['lifecycle', 'install'], { cwd: ws, env: {} });
    expect(r.code).toBe(2);
    expect(r.stdout + r.stderr).toContain('CTX_ROOT is not set');
  });

  it('RS3f uninstall refuses rc 2 without the workspace root context', async () => {
    const r = await exec(binary, ['lifecycle', 'uninstall'], { cwd: ws, env: {} });
    expect(r.code).toBe(2);
    expect(r.stdout + r.stderr).toContain('CTX_ROOT is not set');
  });
});

function hookEnv(sb: string, extra: Record<string, string> = {}): Record<string, string> {
  return {
    CTX_ROOT: sb,
    CTX_MODULE: 'docs',
    CTX_MODULE_DIR: join(sb, '.contexture/extensions/modules/docs'),
    CTX_BIN: CTX,
    LC_ALL: 'C',
    ...extra,
  };
}

function lifecycle(sb: string, kind: string, extra: Record<string, string> = {}): Promise<Run> {
  return exec(binary, ['lifecycle', kind], { cwd: sb, env: hookEnv(sb, extra) });
}

describe('the docs module handlers on scope-in-hand and load-end, in order on one workspace', { concurrent: false }, () => {
  let handlers: string;
  const lastPage = async (): Promise<Run> => {
    for (let page = 1; page <= 20; page++) {
      const r = await unit(handlers, 'load', 'handlers-demo', String(page));
      if (r.code !== 0) throw new Error(`load page ${page}: ${r.stderr}`);
      if (r.stdout.includes('load complete:')) return r;
    }
    throw new Error('the load did not reach its last page');
  };

  beforeAll(async () => {
    handlers = await stageSeed('posix', 'handlers');
    const r = await unit(handlers, 'bootstrap', 'handlers-demo', 'the handler cases');
    if (r.code !== 0) throw new Error(`bootstrap: ${r.stderr}`);
  });

  it('RS4a [docs-module-r26, modules-r5] a task add prints no nudge', async () => {
    const r = await unit(handlers, 'task', 'add', 'handlers-demo', 'start-nudge', '--objective=Install the local toolchain and run the demo-orders service', '--desc=Set up the environment, run the build, and test the checkout path on demo-orders.');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('RS4b [docs-module-r26, modules-r5] scope-in-hand nudge reads scopes in hand as JSON data and leads with the conventions line', async () => {
    const start = await unit(handlers, 'task', 'start', 'handlers-demo', 'start-nudge');
    expect(start.code, start.stderr).toBe(0);
    const r = await lifecycle(handlers, 'scope-in-hand', { CTX_UNIT: 'handlers-demo', CTX_SCOPE: 'start-nudge' });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.match(/^\[CONTEXT NUDGE: Task 'start-nudge'\]$/gm)).toHaveLength(1);
    expect(r.stdout).toContain(`${CONVENTIONS_LINE}\n[CONTEXT NUDGE: Task 'start-nudge']`);
  });

  it('RS4d [docs-module-r26, modules-r5] a finished task prints no nudge and an in-hand one does', async () => {
    const complete = await unit(handlers, 'task', 'complete', 'handlers-demo', 'start-nudge', '--evidence=the handler case is green');
    expect(complete.code, complete.stderr).toBe(0);
    expect(complete.stdout).not.toContain('[CONTEXT NUDGE');
    const add = await unit(handlers, 'task', 'add', 'handlers-demo', 'reopen-me', '--objective=Install the local toolchain');
    expect(add.code, add.stderr).toBe(0);
    const start = await unit(handlers, 'task', 'start', 'handlers-demo', 'reopen-me');
    expect(start.code, start.stderr).toBe(0);
    const r = await lifecycle(handlers, 'scope-in-hand', { CTX_UNIT: 'handlers-demo', CTX_SCOPE: 'reopen-me' });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain("[CONTEXT NUDGE: Task 'reopen-me']");
    const complete = await unit(handlers, 'task', 'complete', 'handlers-demo', 'reopen-me', '--evidence=covered');
    expect(complete.code, complete.stderr).toBe(0);
    expect(complete.stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('RS4e [docs-module-r26, modules-r5] the load-end prints nothing when no scope is in hand', async () => {
    const last = await lastPage();
    expect(last.stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('RS4f [docs-module-r26, modules-r5] a failing load-end nudge warns at its point and the load stands', async () => {
    const nudge = join(handlers, '.contexture/extensions/modules/docs/bin/docs');
    const add = await unit(handlers, 'task', 'add', 'handlers-demo', 'warn-nudge', '--objective=Install the local toolchain');
    expect(add.code, add.stderr).toBe(0);
    await unit(handlers, 'task', 'start', 'handlers-demo', 'warn-nudge');
    renameSync(nudge, `${nudge}.off`);
    try {
      const last = await lastPage();
      expect(last.stderr).toContain('hook failed at load-end: docs: bin/docs');
      expect(last.stderr).toContain('continuing');
      expect(last.stdout).toContain('load complete:');
    } finally {
      renameSync(`${nudge}.off`, nudge);
    }
    const done = await unit(handlers, 'task', 'complete', 'handlers-demo', 'warn-nudge', '--evidence=done');
    expect(done.code, done.stderr).toBe(0);
  });
});

describe('the docs module handlers on a workspace without the conventions doc', { concurrent: false }, () => {
  let bare: string;
  const task = 'bare-nudge';
  const lastPage = async (): Promise<Run> => {
    for (let page = 1; page <= 20; page++) {
      const r = await unit(bare, 'load', 'handlers-bare', String(page));
      if (r.code !== 0) throw new Error(`load page ${page}: ${r.stderr}`);
      if (r.stdout.includes('load complete:')) return r;
    }
    throw new Error('the load did not reach its last page');
  };

  beforeAll(async () => {
    bare = await stageSeed('posix', 'handlers-bare', async (sb) => {
      const removed = await docs(sb, ['remove', 'workspace', 'conventions', '--reason=bare handler case']);
      if (removed.code !== 0) throw new Error(`remove conventions: ${removed.stderr}`);
      for (const args of [
        ['bootstrap', 'handlers-bare', 'the bare handler case'],
        ['task', 'add', 'handlers-bare', task, '--objective=Install the local toolchain and run the demo-orders service and test the checkout path on demo-orders'],
      ]) {
        const r = await unit(sb, ...args);
        if (r.code !== 0) throw new Error(`unit ${args.join(' ')}: ${r.stderr}`);
      }
    });
  });

  it('RS4g [docs-module-r26, modules-r5] scope-in-hand and the load end nudge without the conventions line when the corpus lacks the doc', async () => {
    expect(existsSync(join(bare, CORPUS, 'workspace/conventions.md'))).toBe(false);
    const start = await unit(bare, 'task', 'start', 'handlers-bare', task);
    expect(start.code, start.stderr).toBe(0);
    const scope = await lifecycle(bare, 'scope-in-hand', { CTX_UNIT: 'handlers-bare', CTX_SCOPE: task });
    expect(scope.code, scope.stderr).toBe(0);
    expect(scope.stdout).toContain(`[CONTEXT NUDGE: Task '${task}']`);
    expect(scope.stdout).not.toContain(CONVENTIONS_LINE);
    const last = await lastPage();
    expect(last.stdout).toContain(`[CONTEXT NUDGE: Task '${task}']`);
    expect(last.stdout).not.toContain(CONVENTIONS_LINE);
  });
});
