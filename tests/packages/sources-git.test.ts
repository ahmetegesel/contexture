import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { recordPath, recordText, uninstall } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// A git source's fetch through the machine's git: a file:// bare repository stands in for a
// private repository, and an owner/repo source reaches a local bare repository through a
// sandbox git configuration's url.<base>.insteadOf (GIT_CONFIG_GLOBAL), so no test reaches the
// network. Every repository carries a tag, a branch and commits, and the second one a subfolder.

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, timeout: 240_000 });
const from = (sb: string, source: string, env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'install', source], env);
const bare = (sb: string, env: Record<string, string> = {}): Promise<Run> => run(sb, ['extension', 'install'], env);
const update = (sb: string, names: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'update', ...names], env);
const list = (sb: string): Promise<Run> => run(sb, ['extension', 'list']);
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const confText = (sb: string): string => (existsSync(confPath(sb)) ? readFileSync(confPath(sb), 'utf8').replace(/^record\.format: 1\n/, '') : '');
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
  push: () => void;
  makeBare: () => void;
};

// one repository's working copy, its bare home and the isolated git configuration both share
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
  const repo: Repo = {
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
    push: () => {
      git(['push', '-q', bareRepo, 'main']);
      git(['push', '-q', '--tags', '--force', bareRepo]);
    },
    makeBare: () => git(['clone', '--bare', '-q', src, bareRepo]),
  };
  return repo;
}

// map one https://github.com address onto the repository's local bare copy
function mapGitHub(repo: Repo, address: string): void {
  appendFileSync(repo.env.GIT_CONFIG_GLOBAL!, `[url "${repo.url}"]\n\tinsteadOf = ${address}\n`);
}

function writeExt(root: string, name: string, module: string, version: string): void {
  put(join(root, 'manifest'), `# summary: ${name} fixture\n# version: ${version}\n# kind: feature\n# part: module modules/${module}\n`);
  put(
    join(root, '.contexture', 'extensions', 'modules', module, 'module'),
    `# summary: the ${module} module\n# version: ${version}\n# command: hello scripts/hello\n# description:\n# A fixture module for the git source suite.\n`,
  );
  put(join(root, '.contexture', 'extensions', 'modules', module, 'help', 'hello'), `summary: say hello from ${module}\n`);
  put(join(root, '.contexture', 'extensions', 'modules', module, 'scripts', 'hello'), '#!/bin/sh\necho hello\n', 0o755);
}

// the repository whose extension sits at its root, named after the repository
function rootRepo(sb: string, name: string, version = '1.0.0'): Repo {
  const repo = makeRepo(sb, name);
  writeExt(repo.src, name, name, version);
  repo.commit('one');
  repo.tag('v1');
  repo.makeBare();
  return repo;
}

// the repository whose extension sits under ext/subext
function subRepo(sb: string, name: string, version = '1.0.0'): Repo {
  const repo = makeRepo(sb, name);
  put(join(repo.src, 'README.md'), '# a repository holding one extension under ext\n');
  writeExt(join(repo.src, 'ext', 'subext'), name, 'subext', version);
  repo.commit('one');
  repo.tag('v1');
  repo.makeBare();
  return repo;
}

describe('extension sources: the git URL form', () => {
  it('[the-engine-r22, modules-r15] a file:// bare repository installs by tag with its exact commit pinned, and a fresh clone reproduces the pin from the cache and by the pin alone', async () => {
    const sb = stage('posix', 'git-tag');
    const repo = rootRepo(sb, 'gitrepo');
    const c1 = repo.sha('v1');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    const r = await from(sb, `${repo.url}#v1`, env);
    expect(r.code, r.stderr).toBe(0);
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${c1} ref=v1\n`);
    expect(recordText(sb, 'gitrepo')).toContain(`\npin ${c1}\n`);
    expect(moduleVersion(sb, 'gitrepo')).toBe('1.0.0');
    const key = join(cache(sb), 'git', createHash('sha256').update(repo.url).digest('hex'));
    expect(existsSync(join(key, c1, 'gitrepo', '.git'))).toBe(true);
    const clone = stage('posix', 'git-tag-clone');
    cpSync(confPath(sb), confPath(clone));
    const cached = await bare(clone, { CTX_CACHE: cache(sb), ...repo.env });
    expect(cached.code, cached.stderr).toBe(0);
    expect(cached.stdout).toContain('extension install: preview of gitrepo (');
    expect(cached.stdout).toContain('  commands: gitrepo: hello\n');
    expect(recordText(clone, 'gitrepo')).toContain(`\npin ${c1}\n`);
    const fresh = stage('posix', 'git-tag-pinned');
    cpSync(confPath(sb), confPath(fresh));
    const fetched = await bare(fresh, { CTX_CACHE: cache(fresh), ...repo.env });
    expect(fetched.code, fetched.stderr).toBe(0);
    expect(recordText(fresh, 'gitrepo')).toContain(`\npin ${c1}\n`);
  });

  it('[the-engine-r22] a branch and an exact commit ref each resolve to their own commit', async () => {
    const sb = stage('posix', 'git-refs');
    const repo = rootRepo(sb, 'gitrepo');
    const c1 = repo.sha('v1');
    writeExt(repo.src, 'gitrepo', 'gitrepo', '1.0.1');
    repo.commit('two');
    repo.push();
    const c2 = repo.sha('main');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    const branch = await from(sb, `${repo.url}#main`, env);
    expect(branch.code, branch.stderr).toBe(0);
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${c2} ref=main\n`);
    expect(moduleVersion(sb, 'gitrepo')).toBe('1.0.1');
    expect((await uninstall(sb, 'gitrepo')).code).toBe(0);
    const commit = await from(sb, `${repo.url}#${c1}`, env);
    expect(commit.code, commit.stderr).toBe(0);
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${c1} ref=${c1}\n`);
    expect(moduleVersion(sb, 'gitrepo')).toBe('1.0.0');
  });

  it('[the-engine-r22] an absent ref and a pin the repository no longer holds each refuse rc 1, writing nothing', async () => {
    const sb = stage('posix', 'git-refusals');
    const repo = rootRepo(sb, 'gitrepo');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    const absent = await from(sb, `${repo.url}#nosuch`, env);
    expect(absent.code).toBe(1);
    expect(absent.stderr).toContain("the git source holds no ref 'nosuch'");
    expect(existsSync(recordPath(sb, 'gitrepo'))).toBe(false);
    put(confPath(sb), `extension.gitrepo: ${repo.url} pin=${'0'.repeat(40)}\n`);
    const before = treeState(sb);
    const pinned = await bare(sb, env);
    expect(pinned.code).toBe(1);
    expect(pinned.stderr).toContain(`no longer holds the pinned commit ${'0'.repeat(40)}`);
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22, modules-r15] a run with no git refuses rc 2 naming the need, writing nothing', async () => {
    const sb = stage('posix', 'git-no-tool');
    const repo = rootRepo(sb, 'gitrepo');
    const empty = join(sb, '.contexture', 'tmp', 'empty-bin');
    mkdirSync(empty, { recursive: true });
    const before = confText(sb);
    const r = await from(sb, `${repo.url}#v1`, { CTX_CACHE: cache(sb), ...repo.env, PATH: empty });
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('a git source needs git on the machine');
    expect(existsSync(recordPath(sb, 'gitrepo'))).toBe(false);
    expect(confText(sb)).toBe(before);
    expect(existsSync(join(sb, '.contexture', 'extensions', 'modules', 'gitrepo'))).toBe(false);
  });

  it('[the-engine-r22] a malformed ref and a clone that fails each refuse, naming the cause, writing nothing', async () => {
    const sb = stage('posix', 'git-fetch-refusals');
    const repo = rootRepo(sb, 'gitrepo');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    for (const bad of ['-main', 'ma in']) {
      const r = await from(sb, `${repo.url}#${bad}`, env);
      expect(r.code).toBe(1);
      expect(r.stderr).toContain(`the git source's ref '${bad}' is malformed`);
      expect(existsSync(recordPath(sb, 'gitrepo'))).toBe(false);
    }
    const failed = await from(sb, `file://${join(sb, 'no-such-repo')}#main`, env);
    expect(failed.code).toBe(2);
    expect(failed.stderr).toContain('the git source could not be fetched');
    expect(failed.stderr).toContain('check the URL and your git credentials');
    expect(existsSync(recordPath(sb, 'gitrepo'))).toBe(false);
  });

  it('[the-engine-r22] an inherited GIT_DIR cannot redirect the fetch or its checkout', async () => {
    const sb = stage('posix', 'git-env');
    const repo = rootRepo(sb, 'gitrepo');
    const decoy = makeRepo(sb, 'decoy');
    writeExt(decoy.src, 'decoy', 'decoy', '9.9.9');
    decoy.commit('decoy');
    const env = { CTX_CACHE: cache(sb), ...repo.env, GIT_DIR: join(decoy.src, '.git') };
    const r = await from(sb, `${repo.url}#v1`, env);
    expect(r.code, r.stderr).toBe(0);
    expect(moduleVersion(sb, 'gitrepo')).toBe('1.0.0');
    expect(recordText(sb, 'gitrepo')).toContain(`\npin ${repo.sha('v1')}\n`);
  });
});

describe('extension sources: the GitHub form through a sandbox git configuration', () => {
  it('[the-engine-r22, modules-r15] owner/repo/sub@tag installs the subfolder under its own name, and a fresh clone fetches the pinned commit through the mapping', async () => {
    const sb = stage('posix', 'git-github');
    const repo = subRepo(sb, 'subrepo');
    const c1 = repo.sha('v1');
    mapGitHub(repo, 'https://github.com/owner/subrepo');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    const r = await from(sb, 'owner/subrepo/ext/subext@v1', env);
    expect(r.code, r.stderr).toBe(0);
    expect(confText(sb)).toBe(`extension.subext: owner/subrepo/ext/subext@v1 pin=${c1}\n`);
    expect(recordText(sb, 'subext')).toContain(`\npin ${c1}\n`);
    expect(moduleVersion(sb, 'subext')).toBe('1.0.0');
    expect(existsSync(join(sb, '.contexture', 'extensions', 'modules', 'subext', 'scripts', 'hello'))).toBe(true);
    const clone = stage('posix', 'git-github-clone');
    cpSync(confPath(sb), confPath(clone));
    const fresh = await bare(clone, { CTX_CACHE: cache(clone), ...repo.env });
    expect(fresh.code, fresh.stderr).toBe(0);
    expect(recordText(clone, 'subext')).toContain(`\npin ${c1}\n`);
    const wrong = stage('posix', 'git-github-wrongname');
    put(confPath(wrong), `extension.other: owner/subrepo/ext/subext@v1 pin=${c1}\n`);
    const refused = await bare(wrong, { CTX_CACHE: cache(clone), ...repo.env });
    expect(refused.code).toBe(1);
    expect(refused.stderr).toContain("names the extension 'subext'");
  });

  it('[the-engine-r22] owner/repo@branch installs under the repository name', async () => {
    const sb = stage('posix', 'git-github-root');
    const repo = rootRepo(sb, 'gitrepo');
    const c1 = repo.sha('v1');
    mapGitHub(repo, 'https://github.com/owner/gitrepo');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    const r = await from(sb, 'owner/gitrepo@main', env);
    expect(r.code, r.stderr).toBe(0);
    expect(confText(sb)).toBe(`extension.gitrepo: owner/gitrepo@main pin=${c1}\n`);
    expect(moduleVersion(sb, 'gitrepo')).toBe('1.0.0');
  });

  it('[the-engine-r22] a subfolder the commit does not hold refuses rc 1 naming it, writing nothing', async () => {
    const sb = stage('posix', 'git-github-nosub');
    const repo = subRepo(sb, 'subrepo');
    mapGitHub(repo, 'https://github.com/owner/subrepo');
    const r = await from(sb, 'owner/subrepo/absent@v1', { CTX_CACHE: cache(sb), ...repo.env });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the git source holds no subfolder 'absent'");
    expect(existsSync(recordPath(sb, 'absent'))).toBe(false);
  });
});

describe('extension sources: ctx extension update and the pin', () => {
  it('[the-engine-r22] update fetches the declared ref, resolves its new commit, installs the new tree, and moves the line and record pins together', async () => {
    const sb = stage('posix', 'git-update');
    const repo = rootRepo(sb, 'gitrepo');
    const c1 = repo.sha('v1');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    expect((await from(sb, `${repo.url}#main`, env)).code).toBe(0);
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${c1} ref=main\n`);
    writeExt(repo.src, 'gitrepo', 'gitrepo', '1.0.1');
    const mod = join(repo.src, '.contexture/extensions/modules/gitrepo/module');
    writeFileSync(mod, readFileSync(mod, 'utf8').replace('# description:', '# command: hello2 scripts/hello2\n# description:'));
    put(join(repo.src, '.contexture/extensions/modules/gitrepo/scripts/hello2'), '#!/bin/sh\necho hello2\n', 0o755);
    repo.commit('two');
    repo.push();
    const c2 = repo.sha('main');
    const r = await update(sb, ['gitrepo'], env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`extension update: preview of gitrepo (${repo.url})`);
    expect(r.stdout).toContain('  changed: added command gitrepo: hello2\n');
    expect(r.stdout).toContain(`extension update: gitrepo: updated to ${c2}`);
    expect(r.stdout).not.toContain('extension-install: installed');
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${c2} ref=main\n`);
    expect(recordText(sb, 'gitrepo')).toContain(`\npin ${c2}\n`);
    expect(moduleVersion(sb, 'gitrepo')).toBe('1.0.1');
    const before = [confText(sb), recordText(sb, 'gitrepo'), treeState(join(sb, '.contexture', 'extensions'))].join('\n');
    const again = await update(sb, ['gitrepo'], env);
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toContain('extension update: preview of gitrepo (');
    expect(again.stdout).toContain(`extension update: gitrepo: up to date at ${c2}`);
    expect([confText(sb), recordText(sb, 'gitrepo'), treeState(join(sb, '.contexture', 'extensions'))].join('\n')).toBe(before);
  });

  it('[the-engine-r22] a configuration pin drifted from the record reads as drift, and update moves that pin alone, the installed tree untouched', async () => {
    const sb = stage('posix', 'git-drift');
    const repo = rootRepo(sb, 'gitrepo');
    const c1 = repo.sha('v1');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    expect((await from(sb, `${repo.url}#main`, env)).code).toBe(0);
    const fake = 'f'.repeat(40);
    put(confPath(sb), `extension.gitrepo: ${repo.url} pin=${fake} ref=main\n`);
    const listed = await list(sb);
    expect(listed.stdout).toContain(
      `gitrepo: installed 1.0.0, declared, the configuration pins ${fake}, the record pins ${c1} (drift)`,
    );
    expect(listed.stdout).toMatch(/^extension list: 1 declared, 1 installed, 1 drift$/m);
    const skipped = await bare(sb, env);
    expect(skipped.code, skipped.stderr).toBe(0);
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${fake} ref=main\n`);
    const before = treeState(join(sb, '.contexture', 'extensions'));
    const moved = await update(sb, ['gitrepo'], env);
    expect(moved.code, moved.stderr).toBe(0);
    expect(moved.stdout).toContain('extension update: preview of gitrepo (');
    expect(moved.stdout).toContain(`extension update: gitrepo: the pin moved to ${c1} (the installed tree is at that commit)`);
    expect(confText(sb)).toBe(`extension.gitrepo: ${repo.url} pin=${c1} ref=main\n`);
    expect(recordText(sb, 'gitrepo')).toContain(`\npin ${c1}\n`);
    expect(treeState(join(sb, '.contexture', 'extensions'))).toBe(before);
    expect((await list(sb)).stdout).toMatch(/^extension list: 1 declared, 1 installed, 0 drift$/m);
  });

  it('[the-engine-r22] update refuses a fetched tree whose name differs from the line, naming the found name', async () => {
    const sb = stage('posix', 'git-update-name');
    const repo = makeRepo(sb, 'subrepo');
    put(join(repo.src, 'README.md'), '# a repository holding two extensions under ext\n');
    writeExt(join(repo.src, 'ext', 'subext'), 'subrepo', 'subext', '1.0.0');
    writeExt(join(repo.src, 'ext', 'other'), 'subrepo', 'other', '1.0.0');
    repo.commit('one');
    repo.tag('v1');
    repo.makeBare();
    mapGitHub(repo, 'https://github.com/owner/subrepo');
    const c1 = repo.sha('v1');
    const env = { CTX_CACHE: cache(sb), ...repo.env };
    expect((await from(sb, 'owner/subrepo/ext/subext@v1', env)).code).toBe(0);
    put(confPath(sb), `extension.subext: owner/subrepo/ext/other@v1 pin=${c1}\n`);
    const r = await update(sb, ['subext'], env);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("names the extension 'other'");
    expect(existsSync(recordPath(sb, 'other'))).toBe(false);
    expect(recordText(sb, 'subext')).toContain(`\npin ${c1}\n`);
  });

  it('[the-engine-r22] update refuses a folder or catalog source, an undeclared name, a declared but uninstalled extension, a driver extension, and no name, naming the way forward', async () => {
    const sb = stage('posix', 'git-update-refusals');
    const pkg = join(sb, 'catalog', 'foldersrc');
    writeExt(pkg, 'foldersrc', 'foldersrc', '1.0.0');
    expect((await from(sb, './catalog/foldersrc')).code).toBe(0);
    const folder = await update(sb, ['foldersrc']);
    expect(folder.code).toBe(1);
    expect(folder.stderr).toContain('a folder source has no ref to follow');
    put(confPath(sb), 'extension.foldersrc: somecatalog\n');
    const catalog = await update(sb, ['foldersrc']);
    expect(catalog.code).toBe(1);
    expect(catalog.stderr).toContain('a catalog source has no ref to follow');
    expect(catalog.stderr).toContain('install it again with ctx extension install foldersrc');
    const undeclared = await update(sb, ['ghost']);
    expect(undeclared.code).toBe(1);
    expect(undeclared.stderr).toContain("the extension 'ghost' is not declared");
    put(confPath(sb), 'extension.uninstalled: ./catalog/foldersrc\n');
    const uninstalled = await update(sb, ['uninstalled']);
    expect(uninstalled.code).toBe(1);
    expect(uninstalled.stderr).toContain("the extension 'uninstalled' is declared but not installed");
    // a driver install moves the record, so the record is written directly to pin update's refusal
    put(recordPath(sb, 'drv'), 'kind driver\n');
    put(confPath(sb), 'extension.drv: ./catalog/foldersrc\n');
    const driver = await update(sb, ['drv']);
    expect(driver.code).toBe(1);
    expect(driver.stderr).toContain("'drv' is a driver extension");
    const none = await update(sb, []);
    expect(none.code).toBe(1);
    expect(none.stderr).toContain('usage: ctx extension update <extension>...');
  });
});
