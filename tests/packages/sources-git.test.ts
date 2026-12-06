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















































































});
