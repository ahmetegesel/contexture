import { existsSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { stage } from '@support/stage';
import { unit } from '@support/unit';
import { CONVENTIONS_LINE, CORPUS, docs, MODULE, PLUGIN, SAMPLE, stageSeed } from '../support/corpus';
import { CTX } from '@support/ctx';

let ws: string;
const ctx = (args: readonly string[]): Promise<Run> => exec(CTX, args, { cwd: ws, env: { GIT_CEILING_DIRECTORIES: dirname(ws) } });
const stored = (): string => readFileSync(join(ws, CORPUS, 'workspace/conventions.md'), 'utf8');

beforeAll(() => {
  ws = stage('posix', 'hooks');
});

describe('the docs module part hooks, in order on one workspace', { concurrent: false }, () => {
  it('RS3a [plugins-r1, plugins-r2, modules-r13] an extension install runs the root move guard alone, silent over an empty corpus, and writes no conventions doc', async () => {
    const r = await ctx(['extension', 'install', PLUGIN]);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(ws, '.contexture/extensions/modules/docs/uninstall'))).toBe(true);
    expect(existsSync(join(ws, '.contexture/extensions/modules/docs/install'))).toBe(true);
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
    const r = await exec(join(MODULE, 'install'), [], { cwd: ws, env: {} });
    expect(r.code).toBe(2);
    expect(r.stdout + r.stderr).toContain('CTX_ROOT is not set');
  });

  it('RS3f uninstall refuses rc 2 without the workspace root context', async () => {
    const r = await exec(join(MODULE, 'uninstall'), [], { cwd: ws, env: {} });
    expect(r.code).toBe(2);
    expect(r.stdout + r.stderr).toContain('CTX_ROOT is not set');
  });
});

describe('the docs module handler files on the unit points, in order on one workspace', { concurrent: false }, () => {
  let handlers: string;
  const loadPages = async (): Promise<Run[]> => {
    const pages: Run[] = [];
    for (let page = 1; page <= 20; page++) {
      const r = await unit(handlers, 'load', 'handlers-demo', String(page));
      if (r.code !== 0) throw new Error(`load page ${page}: ${r.stderr}`);
      pages.push(r);
      if (r.stdout.includes('load complete:')) return pages;
    }
    throw new Error('the load did not reach its last page');
  };

  beforeAll(async () => {
    handlers = await stageSeed('posix', 'handlers');
    const r = await unit(handlers, 'bootstrap', 'handlers-demo', 'the handler cases');
    if (r.code !== 0) throw new Error(`bootstrap: ${r.stderr}`);
  });

  it('RS4a [docs-module-r26, modules-r5] a task add fires the point but prints no nudge', async () => {
    const r = await unit(handlers, 'task', 'add', 'handlers-demo', 'start-nudge', '--objective=Install the local toolchain and run the demo-orders service', '--desc=Set up the environment, run the build, and test the checkout path on demo-orders.');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('RS4b [docs-module-r26, modules-r5] a task start prints one nudge block for the task, led by the conventions line', async () => {
    const r = await unit(handlers, 'task', 'start', 'handlers-demo', 'start-nudge');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.match(/^\[CONTEXT NUDGE: Task 'start-nudge'\]$/gm)).toHaveLength(1);
    expect(r.stdout).toContain(`${CONVENTIONS_LINE}\n[CONTEXT NUDGE: Task 'start-nudge']`);
  });

  it('RS4c [docs-module-r26, modules-r5] the last load page nudges the in-progress tasks, after the render and behind the conventions line; earlier pages never', async () => {
    const pages = await loadPages();
    const last = pages[pages.length - 1] as Run;
    // the bootstrapped fixture is one page, so the last page is page 1 and this loop is empty
    // here; RS4h proves the earlier pages never nudge on a multi-page load
    for (const earlier of pages.slice(0, -1)) expect(earlier.stdout).not.toContain('[CONTEXT NUDGE');
    expect(last.stdout.match(/^\[CONTEXT NUDGE: Task 'start-nudge'\]$/gm)).toHaveLength(1);
    expect(last.stdout.indexOf('load complete:')).toBeLessThan(last.stdout.indexOf(CONVENTIONS_LINE));
    expect(last.stdout.indexOf(CONVENTIONS_LINE)).toBeLessThan(last.stdout.indexOf('[CONTEXT NUDGE'));
  });

  it('RS4d [docs-module-r26, modules-r5] complete and drop print no nudge, and reopen off an in-progress task prints none', async () => {
    const complete = await unit(handlers, 'task', 'complete', 'handlers-demo', 'start-nudge', '--evidence=the handler case is green');
    expect(complete.code, complete.stderr).toBe(0);
    expect(complete.stdout).not.toContain('[CONTEXT NUDGE');
    const add = await unit(handlers, 'task', 'add', 'handlers-demo', 'reopen-me', '--objective=Install the local toolchain');
    expect(add.code, add.stderr).toBe(0);
    const start = await unit(handlers, 'task', 'start', 'handlers-demo', 'reopen-me');
    expect(start.code, start.stderr).toBe(0);
    expect(start.stdout).toContain("[CONTEXT NUDGE: Task 'reopen-me']");
    const reopen = await unit(handlers, 'task', 'reopen', 'handlers-demo', 'reopen-me');
    expect(reopen.code, reopen.stderr).toBe(0);
    expect(reopen.stdout).not.toContain('[CONTEXT NUDGE');
    const drop = await unit(handlers, 'task', 'drop', 'handlers-demo', 'reopen-me', '--reason=covered');
    expect(drop.code, drop.stderr).toBe(0);
    expect(drop.stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('RS4e [docs-module-r26, modules-r5] the load-end prints nothing when no task is in progress', async () => {
    const pages = await loadPages();
    expect((pages[pages.length - 1] as Run).stdout).not.toContain('[CONTEXT NUDGE');
  });

  it('RS4f [docs-module-r26, modules-r5] a failing nudge warns at its point and the task write lands', async () => {
    // the nudge is the native program now, so the hook fails when that program is gone
    const nudge = join(handlers, '.contexture/extensions/modules/docs/bin/docs');
    renameSync(nudge, `${nudge}.off`);
    try {
      const add = await unit(handlers, 'task', 'add', 'handlers-demo', 'warn-nudge', '--objective=Install the local toolchain');
      expect(add.code, add.stderr).toBe(0);
      const start = await unit(handlers, 'task', 'start', 'handlers-demo', 'warn-nudge');
      expect(start.code, start.stderr).toBe(0);
      expect(start.stderr).toContain('hook failed at task-landing: docs: hooks/task-landing');
      expect(start.stderr).toContain('continuing');
    } finally {
      renameSync(`${nudge}.off`, nudge);
    }
  });
});

describe('the docs module handler files on a multi-page load', { concurrent: false }, () => {
  let multi: string;
  const task = 'bulk-nudge';
  const loadPages = async (): Promise<Run[]> => {
    const pages: Run[] = [];
    for (let page = 1; page <= 40; page++) {
      const r = await unit(multi, 'load', 'long-load', String(page));
      if (r.code !== 0) throw new Error(`load page ${page}: ${r.stderr}`);
      pages.push(r);
      if (r.stdout.includes('load complete:')) return pages;
    }
    throw new Error('the load did not reach its last page');
  };

  beforeAll(async () => {
    multi = await stageSeed('posix', 'handlers-long', async (sb) => {
      const r = await unit(sb, 'bootstrap', 'long-load', 'the long load case');
      if (r.code !== 0) throw new Error(`bootstrap: ${r.stderr}`);
      const body = Array.from({ length: 560 }, (_, i) => `the checkout path ${i} on demo-orders at the local toolchain`).join('\n');
      const add = await unit(sb, 'task', 'add', 'long-load', task, '--objective=Install the local toolchain and run the demo-orders service', `--desc=${body}`);
      if (add.code !== 0) throw new Error(`task add: ${add.stderr}`);
      const start = await unit(sb, 'task', 'start', 'long-load', task);
      if (start.code !== 0) throw new Error(`task start: ${start.stderr}`);
    });
  });

  it('RS4h [docs-module-r26, modules-r5] a multi-page load never nudges an earlier page and the last page nudges after the render, behind the conventions line', async () => {
    const pages = await loadPages();
    expect(pages.length).toBeGreaterThan(1);
    for (const earlier of pages.slice(0, -1)) expect(earlier.stdout).not.toContain('[CONTEXT NUDGE');
    const last = pages[pages.length - 1] as Run;
    expect(last.stdout.match(/^\[CONTEXT NUDGE: Task '[^']+'\]$/gm)).toHaveLength(1);
    expect(last.stdout.indexOf('load complete:')).toBeLessThan(last.stdout.indexOf(CONVENTIONS_LINE));
    expect(last.stdout.indexOf(CONVENTIONS_LINE)).toBeLessThan(last.stdout.indexOf('[CONTEXT NUDGE'));
  });
});

describe('the docs module handler files on a workspace without the conventions doc', { concurrent: false }, () => {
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
      rmSync(join(sb, CORPUS, 'workspace/conventions.md'));
      for (const args of [
        ['bootstrap', 'handlers-bare', 'the bare handler case'],
        ['task', 'add', 'handlers-bare', task, '--objective=Install the local toolchain and run the demo-orders service and test the checkout path on demo-orders'],
      ]) {
        const r = await unit(sb, ...args);
        if (r.code !== 0) throw new Error(`unit ${args.join(' ')}: ${r.stderr}`);
      }
    });
  });

  it('RS4g [docs-module-r26, modules-r5] a task start and the load end nudge without the conventions line when the corpus lacks the doc', async () => {
    expect(existsSync(join(bare, CORPUS, 'workspace/conventions.md'))).toBe(false);
    const start = await unit(bare, 'task', 'start', 'handlers-bare', task);
    expect(start.code, start.stderr).toBe(0);
    expect(start.stdout).toContain(`[CONTEXT NUDGE: Task '${task}']`);
    expect(start.stdout).not.toContain(CONVENTIONS_LINE);
    const last = await lastPage();
    expect(last.stdout).toContain(`[CONTEXT NUDGE: Task '${task}']`);
    expect(last.stdout).not.toContain(CONVENTIONS_LINE);
  });
});
