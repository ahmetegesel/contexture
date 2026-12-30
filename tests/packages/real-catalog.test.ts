import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { ctx, ctxIn } from '../support/ctx';
import { exec } from '../support/exec';
import { compose, count, layer, layerBytes, lineOf, moduleBlock } from '../support/laws';
import { catalogCopy, extPath, install, out, uninstall } from '../support/packages';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { ROOT } from '../support/root';
import { stage, stageCopy } from '../support/stage';
import { firstByteDifference } from '../support/tree';

const sandbox = () => stage('posix', 'pkg-catalog');
const WINDOWS = process.platform === 'win32';
const extCase = caseSkip(CASE_SKIP_REASONS.extensions);
const PLUGINS = ['docs-discipline', 'ast-doc-graph', 'toolchain-filters', 'starter-rhythms', 'git'] as const;
// the host's release triple, the key the manifest's six binary lines use
const TRIPLE = process.platform === 'darwin' ? (process.arch === 'arm64' ? 'aarch64-apple-darwin' : 'x86_64-apple-darwin') : process.arch === 'arm64' ? 'aarch64-unknown-linux-musl' : 'x86_64-unknown-linux-musl';
const manifest = (p: string): string => join(ROOT, 'extensions', p, 'manifest');
const AUTHORING = 'authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose';
const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";

describe.concurrent('the real catalog installs by catalog name through ctx extension', () => {
  extCase.it('[plugins-r1, plugins-r2, plugins-r6, modules-r13, modules-r10] docs-discipline lands its module, grammar, and rhythms under the extension root, writes no conventions doc, and serves its store; starter-rhythms owns work.md', async () => {
    const sb = sandbox();
    const docs = catalogCopy(sb, 'docs-discipline');
    expect((await install(sb, docs)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/docs/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'modules/docs/scripts/doc.grammar'))).toBe(true);
    expect(existsSync(extPath(sb, 'templates/doc.md'))).toBe(false);
    expect(existsSync(extPath(sb, 'templates'))).toBe(false);
    expect(existsSync(extPath(sb, 'rhythms/docs-authoring.md'))).toBe(true);
    expect(existsSync(extPath(sb, 'rhythms/docs-drift.md'))).toBe(true);
    expect(existsSync(extPath(sb, 'rhythms/work.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/docs/workspace/conventions.md'))).toBe(false);
    expect(existsSync(join(sb, 'docs/workspace'))).toBe(false);
    const sd = (await exec('./.contexture/storage/scripts/store-data', ['docs'], { cwd: sb })).stdout.split('\n');
    expect(sd.slice(0, 4)).toEqual(['docs', '.contexture/docs', '.md', '<repo>/<path...>']);
    expect(sd[4]).toBe(join(realpathSync(sb), '.contexture/extensions/modules/docs/data'));
    expect((await ctx(sb, 'docs', 'query', 'workspace', 'conventions')).code).toBe(1);
    const written = await ctxIn(sb, readFileSync(join(ROOT, 'extensions/docs-discipline/tests/sample/docs/workspace/conventions.md'), 'utf8'), 'docs', 'write', 'workspace', 'conventions');
    expect(written.code, written.stderr).toBe(0);
    const starter = catalogCopy(sb, 'starter-rhythms');
    expect((await install(sb, starter)).code).toBe(0);
    expect(existsSync(extPath(sb, 'rhythms/work.md'))).toBe(true);
    expect(readFileSync(extPath(sb, 'rhythms/work.md'), 'utf8')).toContain('a work request arrives');
    expect((await uninstall(sb, starter)).code).toBe(0);
    expect(existsSync(extPath(sb, 'rhythms/work.md'))).toBe(false);
    const asked = await uninstall(sb, docs);
    expect([asked.code, asked.stdout]).toEqual([1, '']);
    expect(asked.stderr).toBe("extension-uninstall: uninstalling 'docs-discipline' leaves its data: docs (14 keys); this needs the human's answer, keep (--keep-data) or delete (--delete-data): relay the question and run it again with the flag the human chooses (the answer is the human's, never a default)\n");
    expect(existsSync(extPath(sb, 'modules/docs/module'))).toBe(true);
    const kept = await uninstall(sb, docs, '--keep-data');
    expect(kept.code).toBe(0);
    expect(kept.stdout).toContain('extension-uninstall: kept the data of docs (14 keys); install docs-discipline again to use it\n');
    expect(existsSync(extPath(sb, 'modules/docs/module'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/docs/workspace/conventions.md'))).toBe(true);
    const back = await install(sb, docs);
    expect(back.code).toBe(0);
    expect(back.stdout).toContain('took back the kept data of docs');
    expect((await ctx(sb, 'docs', 'query', 'workspace', 'conventions')).stdout).toContain('conventions: conventions');
    const deleted = await uninstall(sb, docs, '--delete-data');
    expect(deleted.code).toBe(0);
    expect(deleted.stdout).toContain('extension-uninstall: deleted 14 keys of docs\n');
    expect(existsSync(join(sb, '.contexture/docs/workspace/conventions.md'))).toBe(false);
  });

  extCase.it('[plugins-r6] docs-discipline installs on a pre-rhythm drawer without rhythm records, leaving its rhythm files for migrate, and uninstalls cleanly', async () => {
    const sb = sandbox();
    rmSync(join(sb, '.contexture/modules/rhythm/data'));
    const docs = catalogCopy(sb, 'docs-discipline');
    const installed = await install(sb, docs);
    expect(installed.code, installed.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'rhythms/docs-authoring.md'))).toBe(true);
    expect(existsSync(extPath(sb, 'rhythms/docs-drift.md'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/rhythms/docs-discipline'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/docs/_decl/doc.md'))).toBe(true);
    const removed = await uninstall(sb, docs, '--keep-data');
    expect(removed.code, removed.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'rhythms/docs-authoring.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/rhythms/docs-discipline'))).toBe(false);
  });

  it('[plugins-r6, modules-r20] starter-rhythms puts work and debug in the rhythm list with their use-when and activation', async () => {
    const sb = sandbox();
    expect(out(await ctx(sb, 'rhythm', 'list'))).toBe(`${AUTHORING}\n${SELECT}`);
    expect((await install(sb, catalogCopy(sb, 'starter-rhythms'))).code).toBe(0);
    const listed = await ctx(sb, 'rhythm', 'list');
    expect([listed.code, listed.stderr]).toEqual([0, '']);
    expect(out(listed).split('\n')).toEqual([
      'debug | extension | use when: a failure needs root-cause: a bug, a flaky test, an unexpected behavior | activation: propose',
      'work | extension | use when: a work request arrives and no other rhythm matches | activation: auto',
      AUTHORING,
      SELECT,
    ]);
  });

  extCase.it('[plugins-r6] ast-doc-graph installs and uninstalls by its catalog name, leaving nothing of its own', async () => {
    const sb = sandbox();
    const p = catalogCopy(sb, 'ast-doc-graph');
    // the shipped extension carries a prebuilt binary per triple; this case proves the install
    // and uninstall of the catalog entry, so a placeholder stands where the release puts it
    const dist = join(sb, 'extensions/ast-doc-graph/rust/dist', TRIPLE);
    mkdirSync(dist, { recursive: true });
    writeFileSync(join(dist, 'ast-doc-graph'), '#!/bin/sh\nexit 0\n');
    expect((await install(sb, p)).code).toBe(0);
    expect((await uninstall(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/ast-doc-graph/module'))).toBe(false);
  });

  it.each([
    ['toolchain-filters', 'modules/toolchain-filters/filters'],
    ['starter-rhythms', 'rhythms/work.md'],
  ])('[plugins-r6] %s installs and uninstalls by its catalog name, leaving nothing of its own', async (plugin, landed) => {
    const sb = sandbox();
    const p = catalogCopy(sb, plugin);
    expect((await install(sb, p)).code).toBe(0);
    expect((await uninstall(sb, p)).code).toBe(0);
    expect(existsSync(extPath(sb, landed))).toBe(false);
  });

  it('[plugins-r6, modules-r19] git lands its module and laws, creates the @git section after @update with both clauses, appends the boot ground clause, and uninstalls to the pre-install layer bytes', async () => {
    const sb = stageCopy('posix', 'pkg-catalog');
    expect((await compose(sb)).code).toBe(0);
    const before = layerBytes(sb);
    expect(before).toBeDefined();
    const git = catalogCopy(sb, 'git');
    expect((await install(sb, git)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/git/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'modules/git/laws'))).toBe(true);
    const g = layer(sb);
    expect(count(g, /^@module git$/)).toBe(1);
    expect(moduleBlock(g, 'git')).toContain('summary: git management: the gitignore strategy');
    expect(moduleBlock(g, 'git')).not.toContain('help: ctx git help');
    expect(readFileSync(extPath(sb, 'modules/git/module'), 'utf8')).toContain('# hook: close git worktree list --porcelain');
    expect(count(g, /^@git$/)).toBe(1);
    expect(lineOf(g, /^@git$/)).toBeGreaterThan(lineOf(g, /^@update$/));
    expect(count(g, /^ {2}the gitignore strategy is decided per topology/)).toBe(1);
    expect(count(g, /^ {2}branch\/worktree on demand/)).toBe(1);
    expect(count(g, /^ {2}branch\/worktree on demand: .*a worktree lives while its unit is active and goes at its unit's close/)).toBe(1);
    expect(count(g, /^ {2}ground check \(a git workspace\)/)).toBe(1);
    expect((await uninstall(sb, git)).code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/git/module'))).toBe(false);
    expect(firstByteDifference(layerBytes(sb)!, before!)).toBe(-1);
  });
});

describe.concurrent('the real package manifests', () => {
  let sb: string;
  beforeAll(() => {
    sb = sandbox();
  });
  const pkgv = async (p: string, field: string) => out(await ctx(sb, '_package', manifest(p), field));

  it.each(PLUGINS)('[plugins-r9, modules-r16] %s carries an extension manifest that validates', async (p) => {
    expect(existsSync(manifest(p))).toBe(true);
    expect((await ctx(sb, '_package', manifest(p), 'validate')).code).toBe(0);
  });

  it('[plugins-r9, modules-r16] the kinds, parts, driver name, and storage format read as declared', async () => {
    expect(await pkgv('docs-discipline', 'kind')).toBe('feature');
    expect(await pkgv('docs-discipline', 'parts')).toBe('module modules/docs\nrhythms rhythms');
    expect(await pkgv('ast-doc-graph', 'kind')).toBe('feature');
    expect(await pkgv('toolchain-filters', 'parts')).toBe('module modules/toolchain-filters');
    expect(await pkgv('starter-rhythms', 'parts')).toBe('rhythms rhythms');
    expect(await pkgv('git', 'kind')).toBe('feature');
    expect(await pkgv('git', 'parts')).toBe('module modules/git');
    for (const p of PLUGINS) expect(await pkgv(p, 'format')).toBe('');
  });

  // the docs port retired the shell and awk engines, so the extension declares no needs
  const NEEDS: Record<string, string[]> = {
    'docs-discipline': [],
    'ast-doc-graph': [],
    git: ['git'],
    'toolchain-filters': [],
    'starter-rhythms': [],
  };

  it('[plugins-r9, modules-r16] every real catalog plugin carries rich optional metadata; the catalog and info readiness runs on POSIX, the shipped extensions are out of scope on Windows', async () => {
    const sb = sandbox();
    for (const p of PLUGINS) {
      if (!WINDOWS) catalogCopy(sb, p);
      expect(await pkgv(p, 'category')).not.toBe('');
      expect(await pkgv(p, 'pitch')).not.toBe('');
      expect(await pkgv(p, 'when')).not.toBe('');
      expect((await pkgv(p, 'needs')).split('\n').filter(Boolean)).toEqual(NEEDS[p]);
      expect(await pkgv(p, 'tags')).not.toBe('');
      expect(await pkgv(p, 'description')).not.toBe('');
    }
    // the manifest half is the Windows assertion: the catalog and info readiness reads each
    // shipped shell extension's declared needs and probe, and WINDOWS_EXTENSIONS_OUT leaves
    // those extensions out of scope there
    if (WINDOWS) return;
    const names = await ctx(sb, 'extension', 'catalog', '--names');
    expect([names.code, names.stderr]).toEqual([0, '']);
    expect(out(names).split('\n')).toEqual([...PLUGINS].sort());

    const catNoProbe = await ctx(sb, 'extension', 'catalog', '--no-probe', '--json');
    expect([catNoProbe.code, catNoProbe.stderr]).toEqual([0, '']);
    const parsedCat = JSON.parse(catNoProbe.stdout);
    expect(parsedCat.extensions.map((p: any) => p.name)).toEqual([...PLUGINS].sort());
    // the docs and graph ports retired the manifest probe lines, so no shipped extension declares
    // one and each reads ready without a run
    expect(parsedCat.extensions.find((p: any) => p.name === 'docs-discipline').probe.status).toBe('ready');
    expect(parsedCat.extensions.find((p: any) => p.name === 'ast-doc-graph').probe.status).toBe('ready');
    expect(
      parsedCat.extensions
        .filter((p: any) => ['git', 'toolchain-filters', 'starter-rhythms'].includes(p.name))
        .every((p: any) => p.probe.status === 'ready'),
    ).toBe(true);

    const catLive = await ctx(sb, 'extension', 'catalog', '--json');
    expect([catLive.code, catLive.stderr]).toEqual([0, '']);
    const parsedLive = JSON.parse(catLive.stdout);
    const starter = parsedLive.extensions.find((p: any) => p.name === 'starter-rhythms');
    expect(starter.version).toBe('1.1.4');
    expect(starter.probe).toEqual({ status: 'ready', code: 0, detail: '' });
    expect(starter.needs).toEqual([]);
    const ast = parsedLive.extensions.find((p: any) => p.name === 'ast-doc-graph');
    expect(ast.needs).toEqual([]);

    for (const p of PLUGINS) {
      const info = await ctx(sb, 'extension', 'info', p, '--json');
      expect([info.code, info.stderr]).toEqual([0, '']);
      const obj = JSON.parse(info.stdout);
      expect(obj.name).toBe(p);
      expect(obj.category).toBeTruthy();
      expect(obj.tags.length).toBeGreaterThan(0);
      expect(obj.description).toBeTruthy();
      expect(obj.lifecycle).toEqual([]);
    }
  });

  it('[plugins-r9, modules-r12] the lane-isolation package is retired into the lane module laws', () => {
    expect(existsSync(join(ROOT, 'extensions/lane-isolation'))).toBe(false);
    expect(readFileSync(join(ROOT, 'base/.contexture/modules/lane/laws'), 'utf8')).toContain('branch/worktree');
  });
});
