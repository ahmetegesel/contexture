import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { stage } from '@support/stage';
import { CORPUS, HOST_TRIPLE, MODULE, placeDist, PLUGIN, SAMPLE } from '../support/corpus';
import { CTX } from '@support/ctx';

// the docs module installed under the alias corpus: its writes, its unit hooks, and its
// search rows reach the module by its installed name, so the alias needs no change in its code
let ws: string;
const ctx = (args: readonly string[], input = ''): Promise<Run> => exec(CTX, args, { cwd: ws, input, env: { GIT_CEILING_DIRECTORIES: dirname(ws) } });
const conventions = (): string => readFileSync(join(SAMPLE, 'docs/workspace/conventions.md'), 'utf8');

let installed: Run;
beforeAll(async () => {
  placeDist();
  ws = stage('posix', 'docs-alias');
  installed = await ctx(['extension', 'install', '--as=docs=corpus', PLUGIN]);
});

describe('the docs module installed under an alias', { concurrent: false }, () => {
  it('[modules-r15] the install under the alias writes no corpus doc, and a doc written through the alias lands in its own store and reads back through it', async () => {
    expect(installed.code, installed.stderr).toBe(0);
    expect(installed.stdout).not.toContain('docs install');
    expect((await ctx(['corpus', 'query', 'workspace', 'conventions'])).code).toBe(1);
    const w = await ctx(['corpus', 'write', 'workspace', 'conventions'], conventions());
    expect([w.code, w.stderr]).toEqual([0, '']);
    expect(existsSync(join(ws, 'corpus/workspace/conventions.md'))).toBe(true);
    expect((await ctx(['corpus', 'query', 'workspace', 'conventions'])).stdout).toContain('Universal workspace conventions');
  });

  it('[docs-module-r15] the audit through the alias reads the corpus and names the alias in its refusals', async () => {
    const ok = await ctx(['corpus', 'audit']);
    expect([ok.code, ok.stdout, ok.stderr]).toEqual([0, '', '']);
    const miss = await ctx(['corpus', 'audit', 'nosuchrepo']);
    expect([miss.code, miss.stderr]).toEqual([1, 'ctx corpus audit: no such repo: nosuchrepo\n']);
  });

  it('[docs-module-r-yyfxd] the search rows name the alias as their module, address owner, and read, so the alias answers its own search', async () => {
    const r = await ctx(['corpus', 'search', 'Conventional Commits', '--json']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    const out = JSON.parse(r.stdout) as { query: string; mode: string; total: number; rows: { module: string; address: string; read: string }[] };
    expect([out.query, out.mode, out.total]).toEqual(['Conventional Commits', 'exact', 1]);
    const row = out.rows[0];
    expect(row?.module).toBe('corpus');
    expect(row?.address).toMatch(/^corpus#workspace\/conventions\//);
    expect(row?.read).toBe(`ctx corpus get ${row?.address.slice('corpus#'.length)}`);
    const read = await ctx(['corpus', 'get', row?.address.slice('corpus#'.length) ?? '']);
    expect([read.code, read.stdout]).toEqual([0, expect.stringContaining('Conventional Commits')]);
    const text = await ctx(['corpus', 'search', 'Conventional Commits']);
    expect(text.stdout.split('\n')[0]).toMatch(/^corpus search "Conventional Commits": \d+ match/);
    expect(text.stdout).toMatch(/^ {2}\S+ corpus#workspace\/conventions\//m);
    expect(text.stdout).toContain('read one: ctx corpus get <repo>/<slug>/<key> (the address after corpus#)');
    expect(text.stdout).not.toMatch(/docs#/);
  });

  it('the ctx search fan-out reaches a manifest-declared binary search verb (known gap: the engine still launches scripts/search for a non-builtin module)', async () => {
    // The shell retirement exposes an engine gap outside this extension: ctx search's child
    // launcher (base/crates/engine/src/search.rs) runs modules/<name>/scripts/search for every
    // non-builtin module instead of the module's declared search command, so a binary verb never
    // starts. This case pins the current answer; the base fix (read the module's manifest
    // command) flips it to rc 0 and this case changes with it.
    const r = await ctx(['search', 'Conventional Commits', '--module=corpus', '--json']);
    expect(r.code).toBe(2);
    expect(r.stdout).toContain('"status":"failed"');
    expect(r.stdout).toContain('modules/corpus/scripts/search');
  });

  it('[modules-r5, modules-r13] the unit hooks nudge through the alias: a task start and the load\'s last page nudge the task, no hook failing', async () => {
    expect((await ctx(['unit', 'bootstrap', 'alias-demo', 'the alias hook case'])).code).toBe(0);
    expect((await ctx(['unit', 'task', 'add', 'alias-demo', 'alias-task', '--objective=Run the alias case'])).code).toBe(0);
    const start = await ctx(['unit', 'task', 'start', 'alias-demo', 'alias-task']);
    expect(start.code, start.stderr).toBe(0);
    expect(start.stderr).not.toMatch(/hook failed|unknown command/);
    expect(start.stdout).toContain("[CONTEXT NUDGE: Task 'alias-task']");
    let last: Run | undefined;
    for (let page = 1; page <= 20 && !last?.stdout.includes('load complete:'); page++) {
      last = await ctx(['unit', 'load', 'alias-demo', String(page)]);
      expect(last.stderr).not.toMatch(/hook failed|unknown command/);
    }
    expect(last?.stdout).toContain("[CONTEXT NUDGE: Task 'alias-task']");
  });

  it('[modules-r10, modules-r15] a plain docs installed beside the alias keeps its own store: a doc written through it lands in its own store, and a removal through it never reaches the alias', async () => {
    const copy = join(ws, 'catalog/docs-copy');
    cpSync(MODULE, join(copy, '.contexture/extensions/modules/docs'), { recursive: true, filter: (src) => src !== join(MODULE, 'laws') });
    mkdirSync(join(copy, 'rust/dist', HOST_TRIPLE), { recursive: true });
    copyFileSync(placeDist(), join(copy, 'rust/dist', HOST_TRIPLE, 'docs'));
    writeFileSync(join(copy, 'manifest'), `# summary: a module copy of the docs module\n# version: 1.0.0\n# kind: feature\n# part: module modules/docs\n# binary: modules/docs/bin/docs ${HOST_TRIPLE} rust/dist/${HOST_TRIPLE}/docs\n`);
    const plain = await ctx(['extension', 'install', copy]);
    expect(plain.code, plain.stderr).toBe(0);
    expect((await ctx(['docs', 'query', 'workspace', 'conventions'])).code).toBe(1);
    const w = await ctx(['docs', 'write', 'workspace', 'conventions'], conventions());
    expect([w.code, w.stderr]).toEqual([0, '']);
    expect(existsSync(join(ws, 'corpus/workspace/conventions.md'))).toBe(true);
    expect(existsSync(join(ws, CORPUS, 'workspace/conventions.md'))).toBe(true);
    expect((await ctx(['docs', 'remove', 'workspace', 'conventions'])).code).toBe(0);
    expect((await ctx(['docs', 'query', 'workspace', 'conventions'])).code).toBe(1);
    expect((await ctx(['corpus', 'query', 'workspace', 'conventions'])).stdout).toContain('Universal workspace conventions');
  });
});
