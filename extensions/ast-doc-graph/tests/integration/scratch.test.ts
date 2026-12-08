import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '@support/ctx';
import { sandbox } from '@support/sandbox';
import { exec } from '@support/exec';
import { ROOT } from '@support/root';
import { stage } from '@support/stage';
import { ctxGraph, index, installExtension, miniRepo, readStore, STORE, writeConfiguration } from '../support/graph';

const DOCS_PLUGIN = join(ROOT, 'extensions/docs-discipline');
const FIXTURE_DOC = readFileSync(join(ROOT, 'extensions/ast-doc-graph/tests/fixtures/mini-repo/docs/orders/order-flow.md'), 'utf8');

const listing = (dir: string): string[] => (existsSync(dir) ? readdirSync(dir).sort() : ['<absent>']);

async function installDocs(repo: string): Promise<void> {
  const install = await exec(CTX, ['extension', 'install', DOCS_PLUGIN], { cwd: repo });
  if (install.code !== 0) throw new Error(`docs install: ${install.stderr}`);
  const write = await exec(CTX, ['docs', 'write', 'orders', 'order-flow'], { cwd: repo, input: FIXTURE_DOC });
  if (write.code !== 0) throw new Error(`docs write: ${write.stderr}`);
}

describe('the drawer rule and the store folder', { concurrent: true }, () => {
  it('[ast-doc-graph-r4] an index leaves no run scratch: the drawer tmp stays empty and no mount folder sits beside the store', async () => {
    const repo = miniRepo('scratch-none');
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(listing(join(repo, '.contexture/tmp'))).toEqual([]);
    expect(listing(join(repo, '.contexture/cache/ast-doc-graph'))).toEqual(['graph.json']);
  });

  it('[ast-doc-graph-r3, ast-doc-graph-r5] a repository root that holds no .contexture refuses rc 1 naming the need, before any write', async () => {
    const cwd = stage('posix', 'drawer-none-cwd');
    const bare = sandbox('drawer-none-bare');
    mkdirSync(join(bare, 'docs'), { recursive: true });
    writeFileSync(join(bare, 'docs/x.md'), '@doc structural x\n  repo: w\n  description: "x"\n  sources: [src/**]\n');
    const r = await index(bare, ['--clean'], { cwd });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('runs inside a contexture drawer');
    expect(existsSync(STORE(bare))).toBe(false);
  });

  it("[ast-doc-graph-r3] under ctx the drawer is CTX_ROOT: a repository without its own .contexture indexes, its store under itself", async () => {
    const workspace = stage('posix', 'drawer-ctx-root');
    const repo = miniRepo('drawer-ctx-repo');
    const r = await index(repo, ['--clean'], { cwd: workspace, env: { CTX_ROOT: workspace } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('DOCS: 1');
    expect(existsSync(STORE(repo))).toBe(true);
  });

  it('[ast-doc-graph-r3, ast-doc-graph-r5] a CTX_ROOT that holds no .contexture refuses rc 1 naming it, before any write', async () => {
    const cwd = stage('posix', 'drawer-stray-cwd');
    const stray = miniRepo('drawer-stray-root');
    const { rmSync } = await import('node:fs');
    rmSync(join(stray, '.contexture'), { recursive: true });
    const repo = miniRepo('drawer-stray-repo');
    const r = await index(repo, ['--clean'], { cwd, env: { CTX_ROOT: stray } });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(`${stray} holds no .contexture folder`);
    expect(r.stderr).toContain('ctx ast-doc-graph index');
    expect(existsSync(STORE(repo))).toBe(false);
  });

  it('[ast-doc-graph-r5] the store defaults to .contexture/cache/ast-doc-graph/graph.json and its parent is created on the first run', async () => {
    const repo = miniRepo('store-default');
    expect(existsSync(join(repo, '.contexture/cache/ast-doc-graph'))).toBe(false);
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(STORE(repo))).toBe(true);
    expect(existsSync(join(repo, 'graph.db'))).toBe(false);
    expect(readStore(repo).format).toBe('graph/1');
  });

  it('[ast-doc-graph-r4] --cache-dir keeps the read mode corpus under <cache>/docs-mount/docs', async () => {
    const repo = stage('posix', 'scratch-cache');
    await installDocs(repo);
    const cache = join(repo, 'cache');
    const r = await index(repo, ['--clean', '--cache-dir', cache]);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`  MOUNT: ${join(cache, 'docs-mount/docs')}`);
    expect(existsSync(join(cache, 'docs-mount/docs/orders/order-flow.md'))).toBe(true);
  });

  it('[ast-doc-graph-r4] a delta with --cache-dir keeps the read mode corpus under <cache>/docs-mount/docs', async () => {
    const repo = stage('posix', 'scratch-delta-cache');
    await installDocs(repo);
    expect((await index(repo, ['--clean'])).code).toBe(0);
    const cache = join(repo, 'delta-cache');
    const r = await index(repo, ['--delta', '--cache-dir', cache, 'docs/orders/order-flow.md']);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(cache, 'docs-mount/docs/orders/order-flow.md'))).toBe(true);
    expect(listing(join(repo, '.contexture/cache/ast-doc-graph'))).toEqual(['graph.json']);
  });

  it('[ast-doc-graph-r4] a read mode run without --cache-dir removes its mount and leaves only the store', async () => {
    const repo = stage('posix', 'scratch-mount');
    await installDocs(repo);
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    expect(listing(join(repo, '.contexture/cache/ast-doc-graph'))).toEqual(['graph.json']);
    expect(readStore(repo).graph_meta?.docs_mode).toBe('read');
  });

  it('[ast-doc-graph-r4, ast-doc-graph-r5] the scratch install places the binary from the dist triple, and ctx ast-doc-graph index and query answer through it', async () => {
    const workspace = stage('posix', 'install-workspace');
    const installed = await installExtension(workspace);
    expect(installed.code, installed.stdout + installed.stderr).toBe(0);
    expect(installed.stdout).toContain('ast-doc-graph');
    const module = join(workspace, '.contexture/extensions/modules/ast-doc-graph');
    expect(existsSync(join(module, 'bin', 'ast-doc-graph'))).toBe(true);
    const repo = miniRepo('install-repo');
    const indexed = await ctxGraph(workspace, ['index', '--repo-root', repo, '--clean']);
    expect(indexed.code, indexed.stderr).toBe(0);
    expect(indexed.stdout).toContain('SYMBOLS: ');
    const queried = await ctxGraph(workspace, ['query', 'symbol', 'validateCart', '--no-sync', '--db', STORE(repo)]);
    expect(queried.code, queried.stderr).toBe(0);
    expect(queried.stdout).toContain('@symbol validateCart');
  });

  it('[ast-doc-graph-r5] an index writes only the derived store: every source and doc byte stays as it was', async () => {
    const repo = miniRepo('scratch-untouched');
    const before = new Map<string, string>();
    for (const rel of ['src/cart/store.ts', 'src/orders/price.ts', 'src/orders/validate.ts', 'docs/orders/order-flow.md']) before.set(rel, readFileSync(join(repo, rel), 'utf8'));
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    for (const [rel, text] of before) expect(readFileSync(join(repo, rel), 'utf8')).toBe(text);
    expect(listing(join(repo, '.contexture'))).toEqual(['cache', 'config', 'tmp']);
  });
});
