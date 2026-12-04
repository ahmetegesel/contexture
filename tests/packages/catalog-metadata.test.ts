import { execFileSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { put } from '../support/tree';
import { exec, type Run } from '../support/exec';
import { stage } from '../support/stage';

// The selection side reads one catalog file: a shallow, blobless partial clone at the catalog's
// ref or pin, the exact commit resolved, the catalog file read at the addressed folder, the list
// cache keyed by the catalog source and exact commit, the shared clone keyed by the repository
// source, and the 1 MiB cap read before the contents. A planted large extension proves its bytes
// stay unfetched; a host that ignores the filter falls back to the repository's files while the
// list still reads the one catalog file; a repository's two catalogs share one clone and keep two
// list keys. Every repository reaches a local bare copy through a sandbox git configuration, so no
// test reaches the network.

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec('./.contexture/ctx', args, { cwd: sb, env, timeout: 240_000 });
const cache = (sb: string): string => join(sb, '.contexture', 'tmp', 'cache');
const key = (s: string): string => createHash('sha256').update(s).digest('hex');
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const metaRoot = (sb: string, url: string): string => join(cache(sb), 'git', 'meta', key(url));
const listFile = (sb: string, source: string, commit: string): string =>
  join(cache(sb), 'lists', key(source), commit, 'catalog');

type Repo = {
  src: string;
  bare: string;
  url: string;
  env: Record<string, string>;
  sha: (rev?: string) => string;
  raw: (spec: string) => string;
  commit: (msg: string) => void;
  tag: (t: string) => void;
  makeBare: (filter?: boolean) => void;
};

function makeRepo(sb: string, name: string): Repo {
  const root = join(sb, '.contexture', 'tmp', 'repos', name);
  const src = join(root, 'src');
  const bare = join(root, `${name}.git`);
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
    bare,
    url: `file://${bare}`,
    env,
    sha: (rev = 'HEAD') => git(['rev-parse', `${rev}^{commit}`]).trim(),
    raw: (spec) => git(['rev-parse', spec]).trim(),
    commit: (msg) => {
      git(['add', '-A']);
      git(['commit', '-qm', msg]);
    },
    tag: (t) => git(['tag', '-a', t, '-m', t]),
    makeBare: (filter = true) => {
      git(['clone', '--bare', '-q', src, bare]);
      if (filter) git(['-C', bare, 'config', 'uploadpack.allowFilter', 'true']);
    },
  };
}

function mapGitHub(repo: Repo, address: string): void {
  appendFileSync(repo.env.GIT_CONFIG_GLOBAL!, `[url "${repo.url}"]\n\tinsteadOf = ${address}\n`);
}

function writeExt(root: string, name: string, version = '1.0.0'): void {
  put(join(root, 'manifest'), `# summary: ${name} fixture\n# version: ${version}\n# kind: feature\n# part: module modules/${name}\n`);
  put(
    join(root, '.contexture', 'extensions', 'modules', name, 'module'),
    `# summary: the ${name} module\n# version: ${version}\n# command: hello scripts/hello\n`,
  );
  put(join(root, '.contexture', 'extensions', 'modules', name, 'scripts', 'hello'), '#!/bin/sh\necho hello\n', 0o755);
}

// The object names and kinds a clone's own object database holds; a partial clone lists only what
// it fetched, so a missing blob is evidence it was never fetched.
function objects(repo: string, format: 'names' | 'sizes'): string {
  return execFileSync(
    'git',
    ['-C', repo, 'cat-file', `--batch-check=${format === 'names' ? '%(objectname)' : '%(objecttype) %(objectsize)'}`, '--batch-all-objects'],
    { encoding: 'utf8' },
  );
}

describe('catalog metadata: one file, a blobless clone, the split keys, and the cap', () => {
  let big: Repo;

  beforeAll(() => {
    const base = stage('posix', 'catalog-meta');
    big = makeRepo(base, 'bigcat');
    writeExt(join(big.src, 'bigpkg'), 'bigpkg');
    mkdirSync(join(big.src, 'bigpkg'), { recursive: true });
    writeFileSync(join(big.src, 'bigpkg', 'payload.bin'), randomBytes(2 * 1024 * 1024));
    put(join(big.src, 'catalog'), 'bigpkg ./bigpkg A planted large extension\n');
    big.commit('one');
    big.tag('v1');
    big.makeBare();
    mapGitHub(big, 'https://github.com/owner/bigcat');
  });

  it('a planted large extension stays unfetched: the list holds the catalog file alone, no extension blob, no checkout', async () => {
    const sb = stage('posix', 'catalog-meta-large');
    put(confPath(sb), 'catalog.official: none\ncatalog.big: owner/bigcat@v1\n');
    const env = { CTX_CACHE: cache(sb), ...big.env };
    const c1 = big.sha('v1');
    const r = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`catalog big: owner/bigcat@v1 at ${c1}`);
    expect(r.stdout).toContain('bigpkg@big [not installed] [not cached]');
    expect(r.stdout).toContain('search: 1 entries (0 held, 1 not cached)');

    const clone = join(metaRoot(sb, 'https://github.com/owner/bigcat'), c1, 'bigcat');
    expect(existsSync(join(clone, '.git'))).toBe(true);
    expect(readFileSync(join(clone, '.git', 'shallow'), 'utf8').trim()).toBe(c1);
    expect(execFileSync('git', ['-C', clone, 'config', '--get', 'remote.origin.promisor'], { encoding: 'utf8' }).trim()).toBe('true');
    expect(readdirSync(clone).filter((n) => n !== '.git')).toEqual([]);
    expect(existsSync(join(clone, 'bigpkg'))).toBe(false);

    const listed = objects(clone, 'names');
    expect(listed).not.toContain(big.raw('v1:bigpkg/payload.bin'));
    const sizes = objects(clone, 'sizes')
      .split('\n')
      .filter((l) => l.startsWith('blob '))
      .map((l) => Number(l.slice('blob '.length)));
    expect(sizes.length).toBe(1);
    expect(Math.max(...sizes)).toBeLessThan(1024 * 1024);

    expect(readFileSync(listFile(sb, 'owner/bigcat@v1', c1))).toEqual(readFileSync(join(big.src, 'catalog')));
  });

  it('a catalog file over 1 MiB refuses naming its size and the catalog, before any list is cached', async () => {
    const base = stage('posix', 'catalog-meta-cap');
    const cap = makeRepo(base, 'capcat');
    writeFileSync(join(cap.src, 'catalog'), 'x'.repeat(1024 * 1024 + 1));
    cap.commit('one');
    cap.tag('v1');
    cap.makeBare();
    mapGitHub(cap, 'https://github.com/owner/capcat');
    const sb = stage('posix', 'catalog-meta-cap-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.cap: owner/capcat@v1\n');
    const r = await run(sb, ['extension', 'search', '--fetch'], { CTX_CACHE: cache(sb), ...cap.env });
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain("the catalog 'owner/capcat@v1' file is 1048577 bytes");
    expect(r.stderr).toContain('over the 1 MiB limit');
    expect(existsSync(join(cache(sb), 'lists', key('owner/capcat@v1')))).toBe(false);
  });

  it('a host that ignores the filter falls back to the repository files, and the list still reads only the catalog file', async () => {
    const base = stage('posix', 'catalog-meta-fallback');
    const fb = makeRepo(base, 'fbcat');
    writeExt(join(fb.src, 'fbpkg'), 'fbpkg');
    writeFileSync(join(fb.src, 'fbpkg', 'payload.bin'), randomBytes(2 * 1024 * 1024));
    put(join(fb.src, 'catalog'), 'fbpkg ./fbpkg A fallback extension\n');
    fb.commit('one');
    fb.tag('v1');
    fb.makeBare(false);
    mapGitHub(fb, 'https://github.com/owner/fbcat');
    const sb = stage('posix', 'catalog-meta-fallback-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.fb: owner/fbcat@v1\n');
    const c1 = fb.sha('v1');
    const r = await run(sb, ['extension', 'search', '--fetch'], { CTX_CACHE: cache(sb), ...fb.env });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`catalog fb: owner/fbcat@v1 at ${c1}`);
    expect(r.stdout).toContain('fbpkg@fb [not installed] [not cached]');
    const clone = join(metaRoot(sb, 'https://github.com/owner/fbcat'), c1, 'fbcat');
    expect(readdirSync(clone).filter((n) => n !== '.git')).toEqual([]);
    expect(objects(clone, 'names')).toContain(fb.raw('v1:fbpkg/payload.bin'));
    expect(readFileSync(listFile(sb, 'owner/fbcat@v1', c1))).toEqual(readFileSync(join(fb.src, 'catalog')));
  });

  it('two catalogs in one repository share the repository clone and keep a list key each, read from the list cache with no clone', async () => {
    const base = stage('posix', 'catalog-meta-split');
    const split = makeRepo(base, 'splitcat');
    writeExt(join(split.src, 'apkg'), 'apkg');
    writeExt(join(split.src, 'bpkg'), 'bpkg');
    put(join(split.src, 'catalog-a', 'catalog'), 'apkg ./apkg The a catalog\n');
    put(join(split.src, 'catalog-b', 'catalog'), 'bpkg ./bpkg The b catalog\n');
    split.commit('one');
    split.tag('v1');
    split.makeBare();
    mapGitHub(split, 'https://github.com/owner/splitcat');
    const sb = stage('posix', 'catalog-meta-split-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.one: owner/splitcat/catalog-a@v1\ncatalog.two: owner/splitcat/catalog-b@v1\n');
    const env = { CTX_CACHE: cache(sb), ...split.env };
    const c1 = split.sha('v1');
    const r = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('apkg@one [not installed] [not cached]');
    expect(r.stdout).toContain('bpkg@two [not installed] [not cached]');
    const repoRoot = metaRoot(sb, 'https://github.com/owner/splitcat');
    expect(readdirSync(repoRoot)).toEqual([c1]);
    expect(readdirSync(join(repoRoot, c1))).toEqual(['splitcat']);
    expect(readFileSync(listFile(sb, 'owner/splitcat/catalog-a@v1', c1))).toEqual(readFileSync(join(split.src, 'catalog-a', 'catalog')));
    expect(readFileSync(listFile(sb, 'owner/splitcat/catalog-b@v1', c1))).toEqual(readFileSync(join(split.src, 'catalog-b', 'catalog')));
    expect(key('owner/splitcat/catalog-a@v1')).not.toBe(key('owner/splitcat/catalog-b@v1'));

    put(confPath(sb), `catalog.official: none\ncatalog.one: owner/splitcat/catalog-a@v1 pin=${c1}\ncatalog.two: owner/splitcat/catalog-b@v1 pin=${c1}\n`);
    rmSync(join(cache(sb), 'git'), { recursive: true, force: true });
    const blank = join(sb, '.contexture', 'tmp', 'blank-gitconfig');
    put(blank, '');
    const cached = await run(sb, ['extension', 'search'], { ...env, GIT_CONFIG_GLOBAL: blank });
    expect(cached.code, cached.stderr).toBe(0);
    expect(cached.stdout).toContain('catalog one: owner/splitcat/catalog-a@v1 at ' + c1);
    expect(cached.stdout).toContain('apkg@one [not installed] [not cached]');
    expect(cached.stdout).toContain('bpkg@two [not installed] [not cached]');
    expect(existsSync(join(cache(sb), 'git'))).toBe(false);
  });
});
