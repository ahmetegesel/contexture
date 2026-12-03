import { execFileSync } from 'node:child_process';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { recordPath, recordText } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';

// Catalog names: the catalog.<name> configuration lines, a catalog repository's catalog file
// with ./ sources relative to its folder, the local catalog folder searched first, name@catalog
// on ambiguity, and an install from a catalog name with the declaration preview. Every
// repository reaches a local bare copy through a sandbox git configuration, so no test reaches
// the network.

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec('./.contexture/ctx', args, { cwd: sb, env, timeout: 240_000 });
const from = (sb: string, source: string, env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'install', source], env);
const bare = (sb: string, env: Record<string, string> = {}): Promise<Run> => run(sb, ['extension', 'install'], env);
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const confText = (sb: string): string => (existsSync(confPath(sb)) ? readFileSync(confPath(sb), 'utf8') : '');
const cache = (sb: string): string => join(sb, '.contexture', 'tmp', 'cache');
const moduleDir = (sb: string, module: string): string => join(sb, '.contexture', 'extensions', 'modules', module);
const moduleVersion = (sb: string, module: string): string =>
  /^# version: (.*)$/m.exec(readFileSync(join(moduleDir(sb, module), 'module'), 'utf8'))?.[1] ?? '';

type Repo = {
  src: string;
  bare: string;
  url: string;
  env: Record<string, string>;
  sha: (rev?: string) => string;
  commit: (msg: string) => void;
  tag: (t: string) => void;
  makeBare: () => void;
};

function makeRepo(sb: string, name: string): Repo {
  const root = join(sb, '.contexture', 'tmp', 'repos', name);
  const src = join(root, 'src');
  const bareRepo = join(root, `${name}.git`);
  const home = join(root, 'home');
  const global = join(root, 'gitconfig');
  mkdirSync(src, { recursive: true });
  mkdirSync(home, { recursive: true });
  writeFileSync(global, '');
  const env = {
    HOME: home,
    GIT_CONFIG_GLOBAL: global,
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_AUTHOR_NAME: 'fixture',
    GIT_AUTHOR_EMAIL: 'fixture@example.invalid',
    GIT_COMMITTER_NAME: 'fixture',
    GIT_COMMITTER_EMAIL: 'fixture@example.invalid',
  };
  const git = (args: readonly string[], cwd = src): string =>
    execFileSync('git', args, { cwd, env: { ...process.env, ...env }, encoding: 'utf8' });
  git(['init', '-q', '-b', 'main']);
  return {
    src,
    bare: bareRepo,
    url: `file://${bareRepo}`,
    env,
    sha: (rev = 'HEAD') => git(['rev-parse', `${rev}^{commit}`]).trim(),
    commit: (msg) => {
      git(['add', '-A']);
      git(['commit', '-qm', msg]);
    },
    tag: (t) => git(['tag', '-a', t, '-m', t]),
    makeBare: () => git(['clone', '--bare', '-q', src, bareRepo]),
  };
}

function mapGitHub(repo: Repo, address: string, global = repo.env.GIT_CONFIG_GLOBAL!): void {
  appendFileSync(global, `[url "${repo.url}"]\n\tinsteadOf = ${address}\n`);
}

function writeExt(root: string, name: string, module: string, version: string): void {
  put(join(root, 'manifest'), `# summary: ${name} fixture\n# version: ${version}\n# kind: feature\n# part: module modules/${module}\n`);
  put(
    join(root, '.contexture', 'extensions', 'modules', module, 'module'),
    `# summary: the ${module} module\n# version: ${version}\n# command: hello scripts/hello\n# description:\n# A fixture module for the catalog suite.\n`,
  );
  put(join(root, '.contexture', 'extensions', 'modules', module, 'help', 'hello'), `summary: say hello from ${module}\n`);
  put(join(root, '.contexture', 'extensions', 'modules', module, 'scripts', 'hello'), '#!/bin/sh\necho hello\n', 0o755);
}

let catalog: Repo;
let catalogTwo: Repo;
let badCatalog: Repo;
let noCatalog: Repo;
let outside: Repo;

beforeAll(() => {
  const base = stage('posix', 'catalog-fixtures');
  catalog = makeRepo(base, 'catalog');
  writeExt(join(catalog.src, 'catpkg'), 'catpkg', 'catpkg', '1.0.0');
  outside = makeRepo(base, 'extsrc');
  writeExt(outside.src, 'extsrc', 'extsrc', '1.0.0');
  outside.commit('one');
  outside.tag('v1');
  outside.makeBare();
  put(join(catalog.src, 'catalog'), `catpkg ./catpkg A catalog extension\nextsrc ${outside.url}#v1 An outside git source\n`);
  catalog.commit('one');
  catalog.tag('v1');
  catalog.makeBare();
  mapGitHub(catalog, 'https://github.com/owner/catalog');
  catalogTwo = makeRepo(base, 'catalog2');
  writeExt(join(catalogTwo.src, 'catpkg'), 'catpkg', 'catpkg', '1.0.1');
  put(join(catalogTwo.src, 'catalog'), 'catpkg ./catpkg A second catalog extension\n');
  catalogTwo.commit('one');
  catalogTwo.tag('v1');
  catalogTwo.makeBare();
  mapGitHub(catalogTwo, 'https://github.com/owner/catalog2', catalog.env.GIT_CONFIG_GLOBAL!);
  badCatalog = makeRepo(base, 'badcat');
  put(join(badCatalog.src, 'catalog'), 'onlyname\n');
  badCatalog.commit('one');
  badCatalog.tag('v1');
  badCatalog.makeBare();
  mapGitHub(badCatalog, 'https://github.com/owner/badcat', catalog.env.GIT_CONFIG_GLOBAL!);
  noCatalog = makeRepo(base, 'nocat');
  writeExt(join(noCatalog.src, 'catpkg'), 'catpkg', 'catpkg', '1.0.0');
  noCatalog.commit('one');
  noCatalog.tag('v1');
  noCatalog.makeBare();
  mapGitHub(noCatalog, 'https://github.com/owner/nocat', catalog.env.GIT_CONFIG_GLOBAL!);
});

describe('extension sources: the catalog name', () => {
  it('[the-engine-r22] a configured catalog resolves a ./ source inside it to a pinned GitHub line, installs with the preview, and a fresh clone reproduces the pin', async () => {
    const sb = stage('posix', 'catalog-install');
    put(confPath(sb), 'catalog.official: owner/catalog@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const c1 = catalog.sha('v1');
    const r = await from(sb, 'catpkg', env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extension install: preview of catpkg (owner/catalog/catpkg@v1)');
    expect(confText(sb)).toContain(`extension.catpkg: owner/catalog/catpkg@v1 pin=${c1}\n`);
    expect(recordText(sb, 'catpkg')).toContain(`\npin ${c1}\n`);
    expect(moduleVersion(sb, 'catpkg')).toBe('1.0.0');
    const clone = stage('posix', 'catalog-clone');
    cpSync(confPath(sb), confPath(clone));
    const fresh = await bare(clone, { CTX_CACHE: cache(clone), ...catalog.env });
    expect(fresh.code, fresh.stderr).toBe(0);
    expect(recordText(clone, 'catpkg')).toContain(`\npin ${c1}\n`);
  });

  it('[the-engine-r22] a name in two catalogs refuses naming both and name@catalog; a named catalog installs its own; a missing catalog names the configured ones', async () => {
    const sb = stage('posix', 'catalog-ambiguous');
    put(confPath(sb), 'catalog.one: owner/catalog@v1\ncatalog.two: owner/catalog2@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const before = confText(sb);
    const ambiguous = await from(sb, 'catpkg', env);
    expect(ambiguous.code).toBe(1);
    expect(ambiguous.stderr).toContain("the extension 'catpkg' is in more than one catalog (one, two); name it catpkg@<catalog>");
    expect(confText(sb)).toBe(before);
    expect(existsSync(recordPath(sb, 'catpkg'))).toBe(false);
    const missing = await from(sb, 'catpkg@nope', env);
    expect(missing.code).toBe(1);
    expect(missing.stderr).toContain("no catalog named 'nope' is configured (the configured catalogs: one, two)");
    const c1 = catalog.sha('v1');
    const one = await from(sb, 'catpkg@one', env);
    expect(one.code, one.stderr).toBe(0);
    expect(confText(sb)).toContain(`extension.catpkg: owner/catalog/catpkg@v1 pin=${c1}\n`);
    expect(moduleVersion(sb, 'catpkg')).toBe('1.0.0');
    expect((await run(sb, ['extension', 'uninstall', 'catpkg'], env)).code).toBe(0);
    const c2 = catalogTwo.sha('v1');
    const two = await from(sb, 'catpkg@two', env);
    expect(two.code, two.stderr).toBe(0);
    expect(confText(sb)).toContain(`extension.catpkg: owner/catalog2/catpkg@v1 pin=${c2}\n`);
    expect(moduleVersion(sb, 'catpkg')).toBe('1.0.1');
  });

  it('[the-engine-r22] the local catalog folder is searched first, the line stays a local name with no pin, and config load warns on no catalog key', async () => {
    const sb = stage('posix', 'catalog-local');
    put(confPath(sb), 'catalog.one: owner/catalog@v1\n');
    mkdirSync(join(sb, '.contexture', 'catalog'), { recursive: true });
    cpSync(join(catalog.src, 'catpkg'), join(sb, '.contexture', 'catalog', 'catpkg'), { recursive: true });
    const r = await from(sb, 'catpkg', { CTX_CACHE: cache(sb), ...catalog.env });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extension install: preview of catpkg (catpkg)');
    expect(confText(sb)).toContain('extension.catpkg: catpkg\n');
    expect(recordText(sb, 'catpkg')).not.toContain('\npin ');
    const load = await run(sb, ['config', 'load']);
    expect(load.code).toBe(0);
    expect(load.stderr).not.toContain('undeclared configuration key');
  });

  it('[the-engine-r22] an outside source in a catalog file installs as its own pinned source', async () => {
    const sb = stage('posix', 'catalog-outside');
    put(confPath(sb), 'catalog.official: owner/catalog@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const c = outside.sha('v1');
    const r = await from(sb, 'extsrc', env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`extension install: preview of extsrc (${outside.url})`);
    expect(confText(sb)).toContain(`extension.extsrc: ${outside.url} pin=${c} ref=v1\n`);
    expect(recordText(sb, 'extsrc')).toContain(`\npin ${c}\n`);
  });

  it('[the-engine-r22] a catalog with no file, and a malformed catalog line, each refuse naming the catalog and its line', async () => {
    const nofile = stage('posix', 'catalog-nofile');
    put(confPath(nofile), 'catalog.none: owner/nocat@v1\n');
    const r = await from(nofile, 'catpkg@none', { CTX_CACHE: cache(nofile), ...catalog.env });
    expect(r.stderr).toContain("the catalog 'owner/nocat@v1' holds no catalog file");
    expect(r.code).toBe(1);
    const bad = stage('posix', 'catalog-badline');
    put(confPath(bad), 'catalog.bad: owner/badcat@v1\n');
    const b = await from(bad, 'catpkg@bad', { CTX_CACHE: cache(bad), ...catalog.env });
    expect(b.code).toBe(1);
    expect(b.stderr).toContain("the catalog 'owner/badcat@v1' line 1: a line is '<name> <source> [<description>]'");
    expect(existsSync(recordPath(bad, 'catpkg'))).toBe(false);
  });
});
