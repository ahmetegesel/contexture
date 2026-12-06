import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { beforeAll, expect, describe, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { fileKey } from '../support/keys';
import { recordPath, recordText } from '../support/packages';
import { FILE_MODE } from '../support/plants';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { CTX } from '../support/ctx';


// Catalog names: the catalog.<name> configuration lines, a catalog repository's catalog file
// with ./ sources relative to its folder, the local catalog folder searched first, name@catalog
// on ambiguity, an install from a catalog name with the declaration preview, the official
// default and its off switch, the management verbs, and the no-catalog-file refusal. Every
// repository reaches a local bare copy through a sandbox git configuration, so no test reaches
// the network.

const VERSION = /^version = "(.*)"$/m.exec(readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8'))![1]!;
const OFFICIAL = `ahmetegesel/contexture/extensions@v${VERSION}`;

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, timeout: 240_000 });
const from = (sb: string, source: string, env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'install', source], env);
const bare = (sb: string, env: Record<string, string> = {}): Promise<Run> => run(sb, ['extension', 'install'], env);
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const confText = (sb: string): string => (existsSync(confPath(sb)) ? readFileSync(confPath(sb), 'utf8').replace(/^record\.format: 1\n/, '') : '');
const cache = (sb: string): string => join(sb, '.contexture', 'tmp', 'cache');
const cacheKey = (url: string): string => createHash('sha256').update(url).digest('hex');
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
  push: () => void;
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
  // the sandbox git runs under the leg's deep scratch, whose cache clone passes MAX_PATH; Git for
  // Windows needs long paths on, and the mapped bare repository's file transport is the fixture's
  writeFileSync(global, '[core]\n\tlongpaths = true\n[protocol "file"]\n\tallow = always\n');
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
    // a file URL is the host's path with forward slashes: pathToFileURL spells a Windows drive
    // as file:///D:/..., where the old file://D:\... was not a URL git could resolve
    url: pathToFileURL(bareRepo).href,
    env,
    sha: (rev = 'HEAD') => git(['rev-parse', `${rev}^{commit}`]).trim(),
    commit: (msg) => {
      git(['add', '-A']);
      git(['commit', '-qm', msg]);
    },
    tag: (t) => git(['tag', '-a', t, '-m', t]),
    push: () => git(['push', '-q', '--force', bareRepo, 'HEAD:main']),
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
  put(join(root, '.contexture', 'extensions', 'modules', module, 'scripts', 'hello'), '#!/bin/sh\necho hello\n', FILE_MODE);
}

let catalog: Repo;
let catalogTwo: Repo;
let badCatalog: Repo;
let noCatalog: Repo;
let outside: Repo;
let official: Repo;
let several: Repo;
let single: Repo;
let moving: Repo;

beforeAll(() => {
  const base = stage('posix', 'catalog-fixtures');
  catalog = makeRepo(base, 'catalog');
  writeExt(join(catalog.src, 'catpkg'), 'catpkg', 'catpkg', '1.0.0');
  writeExt(join(catalog.src, 'catpkg2'), 'catpkg2', 'catpkg2', '1.0.0');
  outside = makeRepo(base, 'extsrc');
  writeExt(outside.src, 'extsrc', 'extsrc', '1.0.0');
  outside.commit('one');
  outside.tag('v1');
  outside.makeBare();
  put(join(catalog.src, 'catalog'), `catpkg ./catpkg A catalog extension\ncatpkg2 ./catpkg2 A second catalog extension\nextsrc ${outside.url}#v1 An outside git source\n`);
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
  official = makeRepo(base, 'official');
  writeExt(join(official.src, 'extensions', 'offpkg'), 'offpkg', 'offpkg', '2.0.0');
  put(join(official.src, 'extensions', 'catalog'), 'offpkg ./offpkg The official catalog fixture\n');
  official.commit('one');
  official.tag(`v${VERSION}`);
  official.makeBare();
  mapGitHub(official, 'https://github.com/ahmetegesel/contexture', catalog.env.GIT_CONFIG_GLOBAL!);
  several = makeRepo(base, 'several');
  writeExt(join(several.src, 'aaa'), 'aaa', 'aaa', '1.0.0');
  writeExt(join(several.src, 'bbb'), 'bbb', 'bbb', '1.0.0');
  several.commit('one');
  several.tag('v1');
  several.makeBare();
  mapGitHub(several, 'https://github.com/owner/several', catalog.env.GIT_CONFIG_GLOBAL!);
  single = makeRepo(base, 'single');
  writeExt(join(single.src, 'only'), 'only', 'only', '1.0.0');
  single.commit('one');
  single.tag('v1');
  single.makeBare();
  mapGitHub(single, 'https://github.com/owner/single', catalog.env.GIT_CONFIG_GLOBAL!);
  moving = makeRepo(base, 'moving');
  writeExt(join(moving.src, 'moved'), 'moved', 'moved', '1.0.0');
  put(join(moving.src, 'catalog'), 'moved ./moved A moving catalog\n');
  moving.commit('one');
  moving.tag('v1');
  moving.makeBare();
  mapGitHub(moving, 'https://github.com/owner/moving', catalog.env.GIT_CONFIG_GLOBAL!);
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
    put(confPath(sb), 'catalog.official: none\ncatalog.one: owner/catalog@v1\ncatalog.two: owner/catalog2@v1\n');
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

  it('[the-engine-r22] the local catalog folder is searched first, name@catalog does not read it, the line stays a local name with no pin, and config load warns on no catalog key', async () => {
    const sb = stage('posix', 'catalog-local');
    put(confPath(sb), 'catalog.official: none\ncatalog.one: owner/catalog@v1\n');
    const local = join(sb, '.contexture', 'catalog', 'catpkg');
    mkdirSync(join(sb, '.contexture', 'catalog'), { recursive: true });
    cpSync(join(catalog.src, 'catpkg'), local, { recursive: true });
    for (const f of [join(local, 'manifest'), join(local, '.contexture/extensions/modules/catpkg/module')]) {
      writeFileSync(f, readFileSync(f, 'utf8').replace('# version: 1.0.0', '# version: 9.9.9'));
    }
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const r = await from(sb, 'catpkg', env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extension install: preview of catpkg (catpkg)');
    expect(confText(sb)).toContain('extension.catpkg: catpkg\n');
    expect(recordText(sb, 'catpkg')).not.toContain('\npin ');
    expect(moduleVersion(sb, 'catpkg')).toBe('9.9.9');
    const named = await from(sb, 'catpkg@one', env);
    expect(named.code, named.stderr).toBe(0);
    expect(moduleVersion(sb, 'catpkg')).toBe('1.0.0');
    expect(confText(sb)).toContain(`extension.catpkg: owner/catalog/catpkg@v1 pin=${catalog.sha('v1')}\n`);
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

  it('[the-engine-r22] a catalog repository installs each of its own extensions and one outside source by name, and a fresh clone bare installs all three from their pins', async () => {
    const sb = stage('posix', 'catalog-each');
    put(confPath(sb), 'catalog.official: owner/catalog@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const c1 = catalog.sha('v1');
    const oc = outside.sha('v1');
    for (const n of ['catpkg', 'catpkg2', 'extsrc']) {
      const r = await from(sb, n, env);
      expect(r.code, `${n}: ${r.stderr}`).toBe(0);
    }
    expect(confText(sb)).toContain(`extension.catpkg: owner/catalog/catpkg@v1 pin=${c1}\n`);
    expect(confText(sb)).toContain(`extension.catpkg2: owner/catalog/catpkg2@v1 pin=${c1}\n`);
    expect(confText(sb)).toContain(`extension.extsrc: ${outside.url} pin=${oc} ref=v1\n`);
    expect(moduleVersion(sb, 'catpkg2')).toBe('1.0.0');
    const clone = stage('posix', 'catalog-each-clone');
    cpSync(confPath(sb), confPath(clone));
    const fresh = await bare(clone, { CTX_CACHE: cache(clone), ...catalog.env });
    expect(fresh.code, fresh.stderr).toBe(0);
    expect(recordText(clone, 'catpkg')).toContain(`\npin ${c1}\n`);
    expect(recordText(clone, 'catpkg2')).toContain(`\npin ${c1}\n`);
    expect(recordText(clone, 'extsrc')).toContain(`\npin ${oc}\n`);
  });

  it('[the-engine-r22] a repository holding several extension folders and no catalog file refuses rc 1 listing the folders and the owner/repo/<sub>@<ref> form; the form installs one', async () => {
    const sb = stage('posix', 'catalog-several');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const r = await from(sb, 'owner/several@v1', env);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain("the repository 'owner/several@v1' holds several extensions and no catalog file: aaa, bbb");
    expect(r.stderr).toContain('name one as owner/several/<subfolder>@v1');
    expect(r.stderr).toContain('owner/several/aaa@v1');
    expect(existsSync(recordPath(sb, 'aaa'))).toBe(false);
    expect(confText(sb)).toBe('');
    const gitUrl = await from(sb, `${several.url}#v1`, env);
    expect(gitUrl.code).toBe(1);
    expect(gitUrl.stderr).toContain('holds several extensions and no catalog file: aaa, bbb');
    expect(gitUrl.stderr).toContain('a git URL names no subfolder');
    const one = await from(sb, 'owner/several/aaa@v1', env);
    expect(one.code, one.stderr).toBe(0);
    expect(confText(sb)).toContain('extension.aaa: owner/several/aaa@v1 pin=');
    expect(moduleVersion(sb, 'aaa')).toBe('1.0.0');
    const single = await from(sb, 'owner/single@v1', env);
    expect(single.code, single.stderr).toBe(0);
    expect(confText(sb)).toContain('extension.only: owner/single@v1 pin=');
    expect(moduleVersion(sb, 'only')).toBe('1.0.0');
  });
});

describe('extension catalogs: the official default, the off switch, and the management verbs', () => {
  it('[the-engine-r22] the official default is the schema default pinned to the build tag, and catalog.official: none turns it off', async () => {
    const sb = stage('posix', 'catalog-official-default');
    const list = await run(sb, ['extension', 'catalog', 'list']);
    expect([list.code, list.stderr]).toEqual([0, '']);
    expect(list.stdout).toBe(`catalog official: ${OFFICIAL} (default)\ncatalog list: 1 configured\n`);
    expect((await run(sb, ['config', 'get', 'catalog.official'])).stdout).toBe(`${OFFICIAL}\n`);
    expect((await run(sb, ['config', 'load'])).stdout).toContain(`catalog.official: ${OFFICIAL} (default)\n`);
    const off = stage('posix', 'catalog-official-off');
    put(confPath(off), 'catalog.official: none\n');
    const offList = await run(off, ['extension', 'catalog', 'list']);
    expect(offList.stdout).toContain('catalog official: off (catalog.official: none)\n');
    expect(offList.stdout).toContain('catalog list: 0 configured\n');
    expect((await run(off, ['config', 'get', 'catalog.official'])).stdout).toBe('none\n');
    const r = await from(off, 'offpkg', { CTX_CACHE: cache(off), ...catalog.env });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("no extension named 'offpkg'");
  });

  it('[the-engine-r22] the official default installs its catalog entry by name, resolves the ./ source at the tag, and update pins the default', async () => {
    const sb = stage('posix', 'catalog-official-install');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const c = official.sha(`v${VERSION}`);
    const r = await from(sb, 'offpkg', env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`extension install: preview of offpkg (ahmetegesel/contexture/extensions/offpkg@v${VERSION})`);
    expect(confText(sb)).toContain(`extension.offpkg: ahmetegesel/contexture/extensions/offpkg@v${VERSION} pin=${c}\n`);
    expect(moduleVersion(sb, 'offpkg')).toBe('2.0.0');
    const up = await run(sb, ['extension', 'catalog', 'update', 'official'], env);
    expect(up.code, up.stderr).toBe(0);
    expect(up.stdout).toBe(`catalog official: pinned to ${c}\n`);
    expect(confText(sb)).toContain(`catalog.official: ${OFFICIAL} pin=${c}\n`);
    const again = await run(sb, ['extension', 'catalog', 'update', 'official'], env);
    expect(again.stdout).toBe(`catalog official: up to date at ${c}\n`);
  });

  it('[the-engine-r22] catalog add writes a line (a pinned one included), remove deletes it and keeps the installed extension, and a missing name refuses', async () => {
    const sb = stage('posix', 'catalog-manage');
    put(confPath(sb), 'catalog.official: owner/catalog@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    expect((await from(sb, 'catpkg', env)).code).toBe(0);
    const rec = recordText(sb, 'catpkg');
    const c1 = catalog.sha('v1');
    const add = await run(sb, ['extension', 'catalog', 'add', 'mine', 'owner/catalog2@v1']);
    expect([add.code, add.stderr]).toEqual([0, '']);
    expect(add.stdout).toBe('catalog mine: owner/catalog2@v1\n');
    expect(confText(sb)).toContain('catalog.mine: owner/catalog2@v1\n');
    const pinned = await run(sb, ['extension', 'catalog', 'add', 'pin', `owner/catalog@v1 pin=${c1}`]);
    expect(pinned.code, pinned.stderr).toBe(0);
    expect(confText(sb)).toContain(`catalog.pin: owner/catalog@v1 pin=${c1}\n`);
    const list = await run(sb, ['extension', 'catalog', 'list']);
    expect(list.stdout).toContain('catalog mine: owner/catalog2@v1\n');
    expect(list.stdout).toContain(`catalog pin: owner/catalog@v1 pin=${c1}\n`);
    const rem = await run(sb, ['extension', 'catalog', 'remove', 'mine']);
    expect(rem.code).toBe(0);
    expect(confText(sb)).not.toContain('catalog.mine');
    expect(recordText(sb, 'catpkg')).toBe(rec);
    expect(moduleVersion(sb, 'catpkg')).toBe('1.0.0');
    const missing = await run(sb, ['extension', 'catalog', 'remove', 'nope']);
    expect(missing.code).toBe(1);
    expect(missing.stderr).toContain("no catalog named 'nope' is configured");
    const bad = await run(sb, ['extension', 'catalog', 'add', 'Bad Name', 'owner/x@v1']);
    expect(bad.code).toBe(1);
    const badPin = await run(sb, ['extension', 'catalog', 'add', 'bad', 'owner/catalog@v1 pin=xyz']);
    expect(badPin.code).toBe(1);
    expect(badPin.stderr).toContain('malformed catalog pin');
    const arch = await run(sb, ['extension', 'catalog', 'add', 'zip', 'https://e/x.tar.gz']);
    expect(arch.code).toBe(1);
    expect(arch.stderr).toContain('not an archive');
  });

  it('[the-engine-r22] catalog add accepts an existing folder and refuses a missing one; a repeated name, a malformed name, and a value the reader cannot parse each refuse rc 1, and a configured source the parser refuses refuses its name', async () => {
    const sb = stage('posix', 'catalog-lines');
    mkdirSync(join(sb, 'mycat'), { recursive: true });
    const folder = await run(sb, ['extension', 'catalog', 'add', 'loc', './mycat']);
    expect([folder.code, folder.stderr]).toEqual([0, '']);
    expect(confText(sb)).toContain('catalog.loc: ./mycat\n');
    const missing = await run(sb, ['extension', 'catalog', 'add', 'gone', './no/such']);
    expect([missing.code, missing.stdout]).toEqual([1, '']);
    expect(missing.stderr).toContain("the catalog folder './no/such' cannot be read");
    const git = await run(sb, ['extension', 'catalog', 'add', 'url', 'https://example.invalid/r.git#v2']);
    expect(git.code, git.stderr).toBe(0);
    expect(confText(sb)).toContain('catalog.url: "https://example.invalid/r.git#v2"\n');
    expect((await run(sb, ['extension', 'catalog', 'list'])).stdout).toContain('catalog url: https://example.invalid/r.git#v2\n');

    put(confPath(sb), 'catalog.official: none\ncatalog.dup: owner/catalog@v1\ncatalog.dup: owner/catalog2@v1\n');
    const dup = await run(sb, ['extension', 'catalog', 'list']);
    expect(dup.code).toBe(1);
    expect(dup.stderr).toContain("catalog 'dup' is declared twice");

    put(confPath(sb), 'catalog.official: none\ncatalog.Bad Name: owner/catalog@v1\n');
    const badname = await run(sb, ['extension', 'catalog', 'list']);
    expect([badname.code, badname.stdout]).toEqual([1, '']);
    expect(badname.stderr).toContain('malformed catalog name');

    put(confPath(sb), `catalog.official: none\ncatalog.q: "my cat" pin=${catalog.sha('v1')}\n`);
    const unread = await run(sb, ['extension', 'catalog', 'list']);
    expect([unread.code, unread.stdout]).toEqual([1, '']);
    expect(unread.stderr).toContain('catalog.q is not read as a value');

    put(confPath(sb), 'catalog.official: none\ncatalog.bad: nonsense\n');
    const use = await from(sb, 'whatever@bad', { CTX_CACHE: cache(sb), ...catalog.env });
    expect(use.code).toBe(1);
    expect(use.stderr).toContain('a catalog address is a GitHub owner/repo[/subfolder]@<ref>, a git URL, or a folder path');
  });

  it('[the-engine-r22] catalog remove official writes catalog.official: none, and a later remove reads already off', async () => {
    const sb = stage('posix', 'catalog-official-remove');
    const off = await run(sb, ['extension', 'catalog', 'remove', 'official']);
    expect([off.code, off.stderr]).toEqual([0, '']);
    expect(off.stdout).toBe('catalog official: off (catalog.official: none)\n');
    expect(confText(sb)).toContain('catalog.official: none\n');
    const again = await run(sb, ['extension', 'catalog', 'remove', 'official']);
    expect(again.stdout).toBe('catalog official: already off (catalog.official: none)\n');
    const add = await run(sb, ['extension', 'catalog', 'add', 'official', 'owner/catalog@v1']);
    expect(add.code, add.stderr).toBe(0);
    expect(confText(sb)).toContain('catalog.official: owner/catalog@v1\n');
  });

  it('[the-engine-r22] catalog update pins an unpinned catalog, moves the pin when its ref moved, keeps the installed extension, and the pinned catalog resolves at the pin', async () => {
    const sb = stage('posix', 'catalog-update');
    put(confPath(sb), 'catalog.official: none\ncatalog.mine: owner/moving@main\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const c1 = moving.sha('main');
    expect((await from(sb, 'moved', env)).code).toBe(0);
    const rec = recordText(sb, 'moved');
    expect(rec).toContain(`\npin ${c1}\n`);
    const up1 = await run(sb, ['extension', 'catalog', 'update', 'mine'], env);
    expect(up1.code, up1.stderr).toBe(0);
    expect(up1.stdout).toBe(`catalog mine: pinned to ${c1}\n`);
    expect(confText(sb)).toContain(`catalog.mine: owner/moving@main pin=${c1}\n`);
    writeExt(join(moving.src, 'moved'), 'moved', 'moved', '1.0.1');
    moving.commit('two');
    moving.push();
    const c2 = moving.sha('main');
    expect(c2).not.toBe(c1);
    const up2 = await run(sb, ['extension', 'catalog', 'update', 'mine'], env);
    expect(up2.code, up2.stderr).toBe(0);
    expect(up2.stdout).toBe(`catalog mine: the pin moved to ${c2} (was ${c1})\n`);
    expect(recordText(sb, 'moved')).toBe(rec);
    expect(moduleVersion(sb, 'moved')).toBe('1.0.0');
    expect((await run(sb, ['extension', 'uninstall', 'moved'])).code).toBe(0);
    const again = await from(sb, 'moved', env);
    expect(again.code, again.stderr).toBe(0);
    expect(moduleVersion(sb, 'moved')).toBe('1.0.1');
    expect(confText(sb)).toContain(`extension.moved: owner/moving/moved@main pin=${c2}\n`);
    const up3 = await run(sb, ['extension', 'catalog', 'update', 'mine'], env);
    expect(up3.stdout).toBe(`catalog mine: up to date at ${c2}\n`);
  });

  it('[the-engine-r22] a local folder catalog has no commit to move, and an unknown or off catalog refuses naming the configured ones', async () => {
    const sb = stage('posix', 'catalog-update-folder');
    mkdirSync(join(sb, '.contexture', 'catalog'), { recursive: true });
    put(confPath(sb), 'catalog.official: none\ncatalog.local: ./.contexture/catalog\n');
    const r = await run(sb, ['extension', 'catalog', 'update', 'local']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('a local folder; a folder has no commit to move');
    const nope = await run(sb, ['extension', 'catalog', 'update', 'nope']);
    expect(nope.code).toBe(1);
    expect(nope.stderr).toContain("no catalog named 'nope' is configured (the configured catalogs: local)");
    put(confPath(sb), 'catalog.official: none\n');
    const off = await run(sb, ['extension', 'catalog', 'update', 'official']);
    expect(off.code).toBe(1);
    expect(off.stderr).toContain('the official catalog is off (catalog.official: none)');
  });
});

describe('extension search and info: every catalog, the cache, and the fetch', () => {
  it('[the-engine-r22] search with no text lists the local folder, a configured catalog, and the official, with readiness only for what the cache holds', async () => {
    const sb = stage('posix', 'catalog-search-all');
    put(confPath(sb), 'catalog.one: owner/catalog@v1\n');
    writeExt(join(sb, '.contexture', 'catalog', 'localpkg'), 'localpkg', 'localpkg', '9.9.9');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    expect((await from(sb, 'catpkg@one', env)).code, 'install catpkg@one').toBe(0);
    expect((await from(sb, 'offpkg', env)).code, 'install offpkg').toBe(0);
    const r = await run(sb, ['extension', 'search'], env);
    expect(r.code, r.stderr).toBe(0);
    const c1 = catalog.sha('v1');
    expect(r.stdout).toContain('catalog local: the workspace\'s local catalog folders (1 entries)');
    expect(r.stdout).toContain('localpkg [local] (9.9.9, feature) [not installed] [probe: ready] .contexture/catalog/localpkg');
    expect(r.stdout).toContain(`catalog one: owner/catalog@v1 at ${c1} (3 entries)`);
    expect(r.stdout).toContain('catpkg@one (1.0.0, feature) [installed 1.0.0] [probe: ready] ./catpkg');
    expect(r.stdout).toContain('catpkg2@one [not installed] [not cached]');
    expect(r.stdout).toContain('the cache holds no \'catpkg2\' tree; install it with ctx extension install catpkg2@one (on the human\'s go) to fetch its tree, or read its manifest with ctx extension info catpkg2@one --fetch');
    expect(r.stdout).toContain('extsrc@one [not installed] [not cached]');
    expect(r.stdout).toContain('the cache holds no \'extsrc\' tree; install it with ctx extension install extsrc@one (on the human\'s go) to fetch its tree, or read its manifest with ctx extension info extsrc@one --fetch');
    expect(r.stdout).toContain('offpkg@official (2.0.0, feature) [installed 2.0.0] [probe: ready]');
    expect(r.stdout).toContain('search: 5 entries (3 held, 2 not cached)');
    expect(r.stdout).not.toContain('more than one catalog');
  });

  it('[the-engine-r22] search filters case-insensitively, keeps a local row a bare name, and is read only by default', async () => {
    const sb = stage('posix', 'catalog-search-text');
    put(confPath(sb), 'catalog.one: owner/catalog@v1\n');
    writeExt(join(sb, '.contexture', 'catalog', 'localpkg'), 'localpkg', 'localpkg', '9.9.9');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    expect((await from(sb, 'catpkg@one', env)).code).toBe(0);
    expect((await from(sb, 'offpkg', env)).code).toBe(0);
    const cat = await run(sb, ['extension', 'search', 'catpkg'], env);
    expect(cat.code, cat.stderr).toBe(0);
    expect(cat.stdout).toContain('catpkg@one');
    expect(cat.stdout).toContain('catpkg2@one');
    expect(cat.stdout).not.toContain('offpkg@official');
    expect(cat.stdout).not.toContain('localpkg [local]');
    expect(cat.stdout).toContain('search: 2 entries');
    const off = await run(sb, ['extension', 'search', 'OFF'], env);
    expect(off.stdout).toContain('offpkg@official');
    expect(off.stdout).not.toContain('catpkg@one');
    const local = await run(sb, ['extension', 'search', 'LOCALPKG'], env);
    expect(local.stdout).toContain('localpkg [local]');
    const miss = await run(sb, ['extension', 'search', 'nothing-here'], env);
    expect([miss.code, miss.stderr]).toEqual([0, '']);
    expect(miss.stdout).toBe("search: no entry matches 'nothing-here'\n");
    const names = await run(sb, ['extension', 'catalog', '--names'], env);
    expect([names.code, names.stderr, names.stdout]).toEqual([0, '', 'localpkg\n']);
    const js = await run(sb, ['extension', 'search', '--json'], env);
    expect(js.code, js.stderr).toBe(0);
    const parsed = JSON.parse(js.stdout);
    expect(parsed.catalogs).toHaveLength(3);
    const catpkg = parsed.extensions.find((e: any) => e.address === 'catpkg@one');
    expect(catpkg).toMatchObject({ name: 'catpkg', catalog: 'one', cached: true, version: '1.0.0', kind: 'feature' });
    const extsrc = parsed.extensions.find((e: any) => e.address === 'extsrc@one');
    expect(extsrc).toMatchObject({ name: 'extsrc', catalog: 'one', cached: false });
    expect(extsrc.note).toContain('--fetch');
    expect(parsed.extensions.find((e: any) => e.address === 'localpkg')).toMatchObject({ local: true, version: '9.9.9' });
    expect(parsed.ambiguous).toEqual([]);
  });

  it('[the-engine-r22] search reads only the cache by default, and --fetch fetches the catalog lists on the human go so every entry is listed', async () => {
    const sb = stage('posix', 'catalog-search-fetch');
    put(confPath(sb), 'catalog.one: owner/catalog@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const dry = await run(sb, ['extension', 'search'], env);
    expect(dry.code, dry.stderr).toBe(0);
    expect(dry.stdout).toContain('catalog one: owner/catalog@v1 (not cached; ctx extension search --fetch fetches it, on the human\'s go)');
    expect(dry.stdout).toContain('catalog official:');
    expect(dry.stdout).toContain('(not cached; ctx extension search --fetch fetches it, on the human\'s go)');
    expect(dry.stdout).toContain('search: no entry is available');
    expect(existsSync(join(cache(sb), 'git'))).toBe(false);
    const wet = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(wet.code, wet.stderr).toBe(0);
    expect(wet.stdout).toContain('catpkg@one');
    expect(wet.stdout).toContain('catpkg2@one');
    expect(wet.stdout).toContain('offpkg@official');
    expect(wet.stdout).toContain('extsrc@one [not installed] [not cached]');
    expect(wet.stdout).toContain('search: 4 entries (0 held, 4 not cached)');
    expect(existsSync(join(cache(sb), 'git'))).toBe(true);
  });

  it('[the-engine-r22] a name in two configured catalogs lists both rows as name@catalog and names the ambiguity', async () => {
    const sb = stage('posix', 'catalog-search-ambiguous');
    put(confPath(sb), 'catalog.official: none\ncatalog.one: owner/catalog@v1\ncatalog.two: owner/catalog2@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    expect((await from(sb, 'catpkg@one', env)).code).toBe(0);
    expect((await from(sb, 'catpkg@two', env)).code).toBe(0);
    const r = await run(sb, ['extension', 'search', 'catpkg'], env);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('catpkg@one (1.0.0, feature)');
    expect(r.stdout).toContain('catpkg@two (1.0.1, feature)');
    expect(r.stdout).toContain("the extension 'catpkg' is in more than one catalog (one, two); name it catpkg@<catalog>");
    const js = await run(sb, ['extension', 'search', 'catpkg', '--json'], env);
    expect(JSON.parse(js.stdout).ambiguous).toEqual([{ name: 'catpkg', catalogs: ['one', 'two'] }]);
    const unrelated = await run(sb, ['extension', 'search', 'catpkg2'], env);
    expect([unrelated.code, unrelated.stderr]).toEqual([0, '']);
    expect(unrelated.stdout).toContain('catpkg2@one');
    expect(unrelated.stdout).not.toContain('more than one catalog');
  });

  it('[the-engine-r22] a configured catalog named local keeps name@local, and a source leaving its folder or a malformed manifest is never read as ready', async () => {
    const sb = stage('posix', 'catalog-search-edges');
    writeExt(join(sb, '.contexture', 'catalog', 'localpkg'), 'localpkg', 'localpkg', '9.9.9');
    const cat = join(sb, 'cat');
    mkdirSync(cat, { recursive: true });
    writeExt(join(sb, 'outside', 'pkg'), 'pkg', 'pkg', '1.0.0');
    mkdirSync(join(cat, 'bad'), { recursive: true });
    put(join(cat, 'bad', 'manifest'), 'not a manifest\n');
    put(join(cat, 'catalog'), 'pkg ./../outside/pkg An escaping source\nbad ./bad A malformed manifest\n');
    put(confPath(sb), `catalog.official: none\ncatalog.local: ${fileKey(cat)}\n`);
    const env = { CTX_CACHE: cache(sb) };
    const s = await run(sb, ['extension', 'search'], env);
    expect([s.code, s.stderr]).toEqual([0, '']);
    expect(s.stdout).toContain('localpkg [local]');
    expect(s.stdout).toContain('pkg@local [local]');
    expect(s.stdout).toContain("the catalog source './../outside/pkg' leaves the catalog folder");
    expect(s.stdout).toContain('bad@local [local] [not installed] [unreadable manifest] ./bad');
    expect(s.stdout).toContain('malformed extension manifest: line 1: not a # header line');
    expect(s.stdout).not.toContain('pkg@local (1.0.0');
    const esc = await from(sb, 'pkg@local', env);
    expect(esc.code).toBe(1);
    expect(esc.stderr).toContain("source './../outside/pkg' leaves the catalog folder");
    expect(confText(sb)).not.toContain('extension.pkg:');
  });

  it('[the-engine-r22] info reads the manifest from the cache with no fetch, names the fetch for an outside tree, and fetches it on --fetch', async () => {
    const sb = stage('posix', 'catalog-info-cache');
    put(confPath(sb), 'catalog.official: none\ncatalog.one: owner/catalog@v1\ncatalog.two: owner/catalog2@v1\n');
    const env = { CTX_CACHE: cache(sb), ...catalog.env };
    const c1 = catalog.sha('v1');
    expect((await from(sb, 'catpkg@one', env)).code).toBe(0);
    const namedFetch = await run(sb, ['extension', 'info', 'catpkg@one', '--fetch'], env);
    expect([namedFetch.code, namedFetch.stderr]).toEqual([0, '']);
    expect(existsSync(join(cache(sb), 'git', cacheKey('https://github.com/owner/catalog2')))).toBe(false);
    const blank = join(sb, '.contexture', 'tmp', 'blank-gitconfig');
    writeFileSync(blank, '');
    const offline = { ...env, GIT_CONFIG_GLOBAL: blank };
    const cached = await run(sb, ['extension', 'info', 'catpkg@one'], offline);
    expect([cached.code, cached.stderr]).toEqual([0, '']);
    expect(cached.stdout).toContain('extension: catpkg\ncatalog: one\nsource: owner/catalog/catpkg@v1\n');
    expect(cached.stdout).toContain(`cached: ${c1}\n`);
    expect(cached.stdout).toContain('version: 1.0.0\nkind: feature\n');
    expect(cached.stdout).toContain('status: installed 1.0.0, declared');
    expect(cached.stdout).toContain('probe: ready');
    const unqualified = await run(sb, ['extension', 'info', 'catpkg'], offline);
    expect([unqualified.code, unqualified.stderr]).toEqual([0, '']);
    expect(unqualified.stdout).toContain('extension: catpkg');
    const missing = await run(sb, ['extension', 'info', 'extsrc@one'], offline);
    expect([missing.code, missing.stdout]).toEqual([1, '']);
    expect(missing.stderr).toContain("the cache holds no 'extsrc' tree");
    expect(missing.stderr).toContain('ctx extension info extsrc@one --fetch');
    const fetched = await run(sb, ['extension', 'info', 'extsrc@one', '--fetch'], env);
    expect([fetched.code, fetched.stderr]).toEqual([0, '']);
    expect(fetched.stdout).toContain(`source: ${outside.url}#v1\ncached: ${outside.sha('v1')}\n`);
    expect(fetched.stdout).toContain('version: 1.0.0\nkind: feature\n');
    const folderFetch = await run(sb, ['extension', 'info', './catpkg', '--fetch'], env);
    expect(folderFetch.code).toBe(1);
    expect(folderFetch.stderr).toContain('a folder is read directly');
  });
});
