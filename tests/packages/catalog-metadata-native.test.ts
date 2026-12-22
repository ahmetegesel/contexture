import { execFileSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { beforeAll, expect, describe, it } from 'vitest';
import { FILE_MODE } from '../support/plants';
import { put } from '../support/tree';
import { exec, type Run } from '../support/exec';
import { stage } from '../support/stage';
import { CTX } from '../support/ctx';


// The selection side reads one catalog file: a shallow, blobless partial clone at the catalog's
// ref or pin, the exact commit resolved, the catalog file read at the addressed folder, the list
// cache keyed by the catalog source and exact commit, the shared clone keyed by the repository
// source, and the 1 MiB cap read from the file's size before the process reads its contents. A
// planted large extension proves its bytes stay unfetched; a host that ignores the filter falls
// back to the repository's files while the list still reads the one catalog file; a repository's
// two catalogs share one clone and keep two list keys, and an unpinned catalog never reads a
// pinned sibling's commit; info --fetch fetches the selected entry's tree at the list commit, an
// unpinned ref reads fresh on every --fetch, the cap reads exactly 1 MiB, and a remote catalog
// with no catalog file refuses. Every repository reaches a local bare copy through a sandbox git
// configuration, so no test reaches the network.

// Local bounds above the 240 s helper and Vitest guards that cut this file on a slow hosted host:
// main x64-2 ran the whole file in 49,944 ms, but PR x64-2 ran it in 605,908 ms with one case cut
// at 240,016 ms and the other cases 10 to 62 s each while a single data-lock-race round stalled
// about 242 s. The call bound 600,000 ms and the case bound 720,000 ms (the same case bound the
// migrate LF-block case uses) keep a genuine hang loud and finite.
const CATALOG_METADATA_CALL_TIMEOUT_MS = 600_000;
const CATALOG_METADATA_CASE_TIMEOUT_MS = 720_000;
const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, timeout: CATALOG_METADATA_CALL_TIMEOUT_MS });
const cache = (sb: string): string => join(sb, '.contexture', 'tmp', 'cache');
const key = (s: string): string => createHash('sha256').update(s).digest('hex');
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const metaRoot = (sb: string, url: string): string => join(cache(sb), 'git', 'meta', key(url));
const listFile = (sb: string, source: string, commit: string): string =>
  join(cache(sb), 'lists', key(source), commit, 'catalog');
const pickedTree = (sb: string, source: string, commit: string, name: string): string =>
  join(cache(sb), 'git', key(source), commit, name);

function dirSize(dir: string): { files: number; bytes: number } {
  let files = 0;
  let bytes = 0;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) {
      const s = dirSize(p);
      files += s.files;
      bytes += s.bytes;
    } else {
      files += 1;
      if (e.isFile()) bytes += statSync(p).size;
    }
  }
  return { files, bytes };
}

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
  push: () => void;
};

function makeRepo(sb: string, name: string): Repo {
  const root = join(sb, '.contexture', 'tmp', 'repos', name);
  const src = join(root, 'src');
  const bare = join(root, `${name}.git`);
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
    bare,
    // a file URL is the host's path with forward slashes: pathToFileURL spells a Windows drive
    // as file:///D:/..., where the old file://D:\... was not a URL git could resolve
    url: pathToFileURL(bare).href,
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
    push: () => {
      git(['push', '-q', bare, 'main', '--tags']);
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
  put(join(root, '.contexture', 'extensions', 'modules', name, 'scripts', 'hello'), '#!/bin/sh\necho hello\n', FILE_MODE);
}

// The object names and kinds a clone's own object database holds; a partial clone lists only what
// it fetched, so a missing blob is evidence it was never fetched. The test's own read of the deep
// cache clone carries the same long-path setting the product's git children inherit, so a path
// over MAX_PATH cannot fail this read after the product read succeeds.
function objects(repo: string, format: 'names' | 'sizes'): string {
  return execFileSync(
    'git',
    ['-c', 'core.longpaths=true', '-C', repo, 'cat-file', `--batch-check=${format === 'names' ? '%(objectname)' : '%(objecttype) %(objectsize)'}`, '--batch-all-objects'],
    { encoding: 'utf8' },
  );
}

describe('catalog metadata: one file, a blobless clone, the split keys, and the cap', { timeout: CATALOG_METADATA_CASE_TIMEOUT_MS }, () => {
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
    expect(execFileSync('git', ['-c', 'core.longpaths=true', '-C', clone, 'config', '--get', 'remote.origin.promisor'], { encoding: 'utf8' }).trim()).toBe('true');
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

  it('a host that ignores the filter falls back to the repository files, and the install still copies only the picked folder', async () => {
    const base = stage('posix', 'catalog-meta-fallback');
    const fb = makeRepo(base, 'fbcat');
    writeExt(join(fb.src, 'fbpkg'), 'fbpkg');
    writeFileSync(join(fb.src, 'fbpkg', 'payload.bin'), randomBytes(2 * 1024 * 1024));
    writeExt(join(fb.src, 'otherpkg'), 'otherpkg');
    writeFileSync(join(fb.src, 'otherpkg', 'payload.bin'), randomBytes(2 * 1024 * 1024));
    put(join(fb.src, 'catalog'), 'fbpkg ./fbpkg A fallback extension\n');
    fb.commit('one');
    fb.tag('v1');
    fb.makeBare(false);
    mapGitHub(fb, 'https://github.com/owner/fbcat');
    const sb = stage('posix', 'catalog-meta-fallback-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.fb: owner/fbcat@v1\n');
    const c1 = fb.sha('v1');
    const env = { CTX_CACHE: cache(sb), ...fb.env };
    const r = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`catalog fb: owner/fbcat@v1 at ${c1}`);
    expect(r.stdout).toContain('fbpkg@fb [not installed] [not cached]');
    const clone = join(metaRoot(sb, 'https://github.com/owner/fbcat'), c1, 'fbcat');
    expect(readdirSync(clone).filter((n) => n !== '.git')).toEqual([]);
    expect(objects(clone, 'names')).toContain(fb.raw('v1:fbpkg/payload.bin'));
    expect(readFileSync(listFile(sb, 'owner/fbcat@v1', c1))).toEqual(readFileSync(join(fb.src, 'catalog')));

    const source = 'owner/fbcat/fbpkg@v1';
    const size = dirSize(join(fb.src, 'fbpkg'));
    const installed = await run(sb, ['extension', 'install', 'fbpkg@fb'], env);
    expect(installed.code, installed.stderr).toBe(0);
    expect(installed.stdout).toContain(`  fetch: ${size.files} files, ${size.bytes} bytes\n`);
    const picked = pickedTree(sb, source, c1, 'fbpkg');
    expect(existsSync(join(picked, 'manifest'))).toBe(true);
    expect(existsSync(join(pickedTree(sb, source, c1, 'otherpkg')))).toBe(false);
    expect(objects(clone, 'names')).toContain(fb.raw('v1:otherpkg/payload.bin'));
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

  it('info --fetch reads only the entry manifest at the list commit, and the install fetches only the picked folder', async () => {
    const sb = stage('posix', 'catalog-meta-info');
    put(confPath(sb), 'catalog.official: none\ncatalog.big: owner/bigcat@v1\n');
    const env = { CTX_CACHE: cache(sb), ...big.env };
    const c1 = big.sha('v1');
    const source = 'owner/bigcat/bigpkg@v1';
    const list = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(list.code, list.stderr).toBe(0);
    expect(list.stdout).toContain('bigpkg@big [not installed] [not cached]');

    const info = await run(sb, ['extension', 'info', 'bigpkg@big', '--fetch'], env);
    expect(info.code, info.stderr).toBe(0);
    expect(info.stdout).toContain('version: 1.0.0');
    expect(info.stdout).toContain(`cached: ${c1}`);
    expect(info.stdout).toContain('status: not installed');
    const clone = join(metaRoot(sb, 'https://github.com/owner/bigcat'), c1, 'bigcat');
    expect(readdirSync(clone).filter((n) => n !== '.git')).toEqual([]);
    const heldNames = objects(clone, 'names');
    expect(heldNames).toContain(big.raw('v1:bigpkg/manifest'));
    expect(heldNames).not.toContain(big.raw('v1:bigpkg/payload.bin'));
    expect(heldNames).not.toContain(big.raw('v1:bigpkg/.contexture/extensions/modules/bigpkg/module'));
    expect(existsSync(pickedTree(sb, source, c1, 'bigpkg'))).toBe(false);
    const before = await run(sb, ['extension', 'search'], env);
    expect(before.code, before.stderr).toBe(0);
    expect(before.stdout).toContain('bigpkg@big [not installed] [not cached]');

    const size = dirSize(join(big.src, 'bigpkg'));
    const installed = await run(sb, ['extension', 'install', 'bigpkg@big'], env);
    expect(installed.code, installed.stderr).toBe(0);
    expect(installed.stdout).toContain(`  fetch: ${size.files} files, ${size.bytes} bytes\n`);
    const picked = pickedTree(sb, source, c1, 'bigpkg');
    expect(readdirSync(picked).sort()).toEqual(['.contexture', 'manifest', 'payload.bin']);
    expect(readdirSync(clone).filter((n) => n !== '.git')).toEqual([]);

    const held = await run(sb, ['extension', 'search'], env);
    expect(held.code, held.stderr).toBe(0);
    expect(held.stdout).toContain('bigpkg@big (1.0.0, feature) [installed 1.0.0] [probe: ready]');
    expect(held.stdout).toContain('search: 1 entries (1 held, 0 not cached)');
  });

  it('a catalog at exactly 1 MiB reads and caches, one byte over refuses', async () => {
    const base = stage('posix', 'catalog-meta-exact');
    const exact = makeRepo(base, 'exactcat');
    writeExt(join(exact.src, 'edgepkg'), 'edgepkg');
    const line = 'edgepkg ./edgepkg An edge package\n';
    const pad = 1024 * 1024 - line.length - 1;
    writeFileSync(join(exact.src, 'catalog'), line + '#'.repeat(pad) + '\n');
    expect(readFileSync(join(exact.src, 'catalog')).length).toBe(1024 * 1024);
    exact.commit('one');
    exact.tag('v1');
    exact.makeBare();
    mapGitHub(exact, 'https://github.com/owner/exactcat');
    const sb = stage('posix', 'catalog-meta-exact-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.exact: owner/exactcat@v1\n');
    const c1 = exact.sha('v1');
    const r = await run(sb, ['extension', 'search', '--fetch'], { CTX_CACHE: cache(sb), ...exact.env });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('edgepkg@exact');
    const cached = listFile(sb, 'owner/exactcat@v1', c1);
    expect(readFileSync(cached).length).toBe(1024 * 1024);
    expect(readFileSync(cached)).toEqual(readFileSync(join(exact.src, 'catalog')));
  });

  it('an unpinned catalog ref reads fresh on --fetch after the ref moves', async () => {
    const base = stage('posix', 'catalog-meta-refresh');
    const moved = makeRepo(base, 'refreshcat');
    writeExt(join(moved.src, 'apkg'), 'apkg');
    put(join(moved.src, 'catalog'), 'apkg ./apkg The a package\n');
    moved.commit('one');
    moved.makeBare();
    mapGitHub(moved, 'https://github.com/owner/refreshcat');
    const sb = stage('posix', 'catalog-meta-refresh-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.ref: owner/refreshcat@main\n');
    const env = { CTX_CACHE: cache(sb), ...moved.env };
    const c1 = moved.sha('main');
    const first = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(first.code, first.stderr).toBe(0);
    expect(first.stdout).toContain(`catalog ref: owner/refreshcat@main at ${c1} (1 entries)`);
    writeExt(join(moved.src, 'bpkg'), 'bpkg');
    put(join(moved.src, 'catalog'), 'apkg ./apkg The a package\nbpkg ./bpkg The b package\n');
    moved.commit('two');
    execFileSync('git', ['-C', moved.bare, 'fetch', '-q', moved.src, 'main:main'], {
      env: { ...process.env, ...moved.env },
    });
    const c2 = moved.sha('main');
    expect(c2).not.toBe(c1);
    const second = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain(`catalog ref: owner/refreshcat@main at ${c2} (2 entries)`);
    expect(second.stdout).toContain('bpkg@ref');
  });

  it('an unpinned catalog does not read a pinned sibling clone at another commit', async () => {
    const base = stage('posix', 'catalog-meta-cross');
    const cross = makeRepo(base, 'crosscat');
    writeExt(join(cross.src, 'apkg'), 'apkg');
    put(join(cross.src, 'catalog'), 'apkg ./apkg The a package\n');
    cross.commit('one');
    const c1 = cross.sha('main');
    writeExt(join(cross.src, 'bpkg'), 'bpkg');
    put(join(cross.src, 'catalog'), 'apkg ./apkg The a package\nbpkg ./bpkg The b package\n');
    cross.commit('two');
    const c2 = cross.sha('main');
    expect(c2).not.toBe(c1);
    cross.makeBare();
    mapGitHub(cross, 'https://github.com/owner/crosscat');
    const sb = stage('posix', 'catalog-meta-cross-sb');
    const env = { CTX_CACHE: cache(sb), ...cross.env };
    put(confPath(sb), 'catalog.official: none\ncatalog.u: owner/crosscat\n');
    const first = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(first.code, first.stderr).toBe(0);
    expect(first.stdout).toContain(`catalog u: owner/crosscat at ${c2} (2 entries)`);
    put(confPath(sb), `catalog.official: none\ncatalog.u: owner/crosscat\ncatalog.p: owner/crosscat pin=${c1}\n`);
    const second = await run(sb, ['extension', 'search', '--fetch'], env);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain(`catalog p: owner/crosscat at ${c1} (1 entries)`);
    const cached = await run(sb, ['extension', 'search'], env);
    expect(cached.code, cached.stderr).toBe(0);
    expect(cached.stdout).toContain(`catalog u: owner/crosscat at ${c2} (2 entries)`);
    expect(cached.stdout).toContain(`catalog p: owner/crosscat at ${c1} (1 entries)`);
    // the install leaves a picked tree, not the full checkout of the catalog repository
    const installed = await run(sb, ['extension', 'install', 'apkg@p'], env);
    expect(installed.code, installed.stderr).toBe(0);
    expect(existsSync(join(pickedTree(sb, 'owner/crosscat/apkg', c1, 'apkg'), 'manifest'))).toBe(
      true,
    );
    expect(
      existsSync(join(cache(sb), 'git', key('https://github.com/owner/crosscat'), c1, 'crosscat')),
    ).toBe(false);
    rmSync(join(cache(sb), 'lists'), { recursive: true, force: true });
    rmSync(join(cache(sb), 'git', 'meta'), { recursive: true, force: true });
    const held = await run(sb, ['extension', 'search'], env);
    expect(held.code, held.stderr).toBe(0);
    expect(held.stdout).toContain('catalog u: owner/crosscat (not cached;');
    expect(held.stdout).toContain(`catalog p: owner/crosscat (not cached at its pin ${c1}`);
  });

  it('a configured remote catalog with no catalog file refuses rc 1, with or without --fetch', async () => {
    const base = stage('posix', 'catalog-meta-nofile');
    const none = makeRepo(base, 'nocat');
    writeExt(join(none.src, 'onlypkg'), 'onlypkg');
    none.commit('one');
    none.tag('v1');
    none.makeBare();
    mapGitHub(none, 'https://github.com/owner/nocat');
    const sb = stage('posix', 'catalog-meta-nofile-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.none: owner/nocat@v1\n');
    const env = { CTX_CACHE: cache(sb), ...none.env };
    const fetched = await run(sb, ['extension', 'search', '--fetch'], env);
    expect([fetched.code, fetched.stdout]).toEqual([1, '']);
    expect(fetched.stderr).toContain("the catalog 'owner/nocat@v1' holds no catalog file at its addressed folder");
    expect(existsSync(join(cache(sb), 'lists', key('owner/nocat@v1')))).toBe(false);
    const cached = await run(sb, ['extension', 'search'], env);
    expect([cached.code, cached.stdout]).toEqual([1, '']);
    expect(cached.stderr).toContain("the catalog 'owner/nocat@v1' holds no catalog file at its addressed folder");
  });

  it('a picked folder of exactly 10,000 files installs and 10,001 refuses, its glob path read literally', async () => {
    const base = stage('posix', 'catalog-meta-many');
    const many = makeRepo(base, 'manycat');
    // the folder path holds a gitignore metacharacter: the tree count and the sparse checkout
    // must read it as the literal folder, not the pattern v1/manypkg
    const folder = 'v[1]/manypkg';
    const source = `owner/manycat/${folder}@v1`;
    writeExt(join(many.src, folder), 'manypkg');
    mkdirSync(join(many.src, folder, 'data'), { recursive: true });
    for (let i = 0; i < 9_997; i += 1) {
      writeFileSync(join(many.src, folder, 'data', `f${i}.txt`), 'x');
    }
    put(join(many.src, 'catalog'), 'manypkg ./v[1]/manypkg A boundary entry\n');
    many.commit('one');
    many.tag('v1');
    many.makeBare();
    mapGitHub(many, 'https://github.com/owner/manycat');
    const sb = stage('posix', 'catalog-meta-many-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.many: owner/manycat@v1\n');
    const env = { CTX_CACHE: cache(sb), ...many.env };
    const c1 = many.sha('v1');
    const exact = await run(sb, ['extension', 'install', 'manypkg@many'], env);
    expect(exact.code, exact.stderr).toBe(0);
    expect(exact.stdout).toContain('  fetch: 10000 files, ');
    expect(existsSync(join(pickedTree(sb, source, c1, 'manypkg'), 'manifest'))).toBe(true);
    const clone = join(metaRoot(sb, 'https://github.com/owner/manycat'), c1, 'manycat');
    expect(existsSync(join(clone, '.git'))).toBe(true);
    expect(readdirSync(clone).filter((n) => n !== '.git')).toEqual([]);
    expect(objects(clone, 'names')).toContain(many.raw('v1:v[1]/manypkg/data/f0.txt'));
    // one more file makes 10,001; the next tag's install must refuse before fetching its content
    writeFileSync(join(many.src, folder, 'data', 'f9998.txt'), 'x');
    many.commit('two');
    many.tag('v2');
    many.push();
    const c2 = many.sha('v2');
    put(confPath(sb), 'catalog.official: none\ncatalog.many: owner/manycat@v2\n');
    const over = await run(sb, ['extension', 'install', 'manypkg@many'], env);
    expect([over.code, over.stdout]).toEqual([1, '']);
    expect(over.stderr).toContain("the entry 'manypkg' holds 10001 files, over the 10,000 file limit");
    expect(existsSync(pickedTree(sb, `owner/manycat/${folder}@v2`, c2, 'manypkg'))).toBe(false);
    const clone2 = join(metaRoot(sb, 'https://github.com/owner/manycat'), c2, 'manycat');
    expect(existsSync(join(clone2, '.git'))).toBe(true);
    expect(readdirSync(clone2).filter((n) => n !== '.git')).toEqual([]);
    expect(objects(clone2, 'names')).not.toContain(many.raw('v2:v[1]/manypkg/data/f0.txt'));
  });

  it('a manifest of exactly 1 MiB reads and one byte over refuses naming the size', async () => {
    const base = stage('posix', 'catalog-meta-manifest-cap');
    const cap = makeRepo(base, 'capcat');
    const manifest = (size: number, name: string): string => {
      const tail = `# part: module modules/${name}\n# version: 1.0.0\n# kind: feature\n`;
      const head = '# summary: ';
      return head + 'x'.repeat(size - tail.length - head.length - 1) + '\n' + tail;
    };
    writeExt(join(cap.src, 'edgepkg'), 'edgepkg');
    writeFileSync(join(cap.src, 'edgepkg', 'manifest'), manifest(1_048_576, 'edgepkg'));
    writeExt(join(cap.src, 'overpkg'), 'overpkg');
    writeFileSync(join(cap.src, 'overpkg', 'manifest'), manifest(1_048_577, 'overpkg'));
    put(join(cap.src, 'catalog'), 'edgepkg ./edgepkg exactly one MiB\noverpkg ./overpkg one byte over\n');
    cap.commit('one');
    cap.tag('v1');
    cap.makeBare();
    mapGitHub(cap, 'https://github.com/owner/capcat');
    const sb = stage('posix', 'catalog-meta-manifest-cap-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.cap: owner/capcat@v1\n');
    const env = { CTX_CACHE: cache(sb), ...cap.env };
    const c1 = cap.sha('v1');
    const exact = await run(sb, ['extension', 'info', 'edgepkg@cap', '--fetch'], env);
    expect(exact.code, exact.stderr).toBe(0);
    expect(exact.stdout).toContain('version: 1.0.0');
    expect(exact.stdout).toContain(`cached: ${c1}`);
    const over = await run(sb, ['extension', 'info', 'overpkg@cap', '--fetch'], env);
    expect([over.code, over.stdout]).toEqual([1, '']);
    expect(over.stderr).toContain("the extension 'overpkg' manifest file is 1048577 bytes, over the 1 MiB limit");
  });

  it('a manifest-only info refuses --probe with a declared probe and names the install that fetches the tree', async () => {
    const base = stage('posix', 'catalog-meta-probe-refusal');
    const probe = makeRepo(base, 'probecat');
    writeExt(join(probe.src, 'probepkg'), 'probepkg');
    put(join(probe.src, 'probepkg', 'manifest'), '# summary: probepkg fixture\n# version: 1.0.0\n# kind: feature\n# part: module modules/probepkg\n# probe: scripts/probe\n');
    put(join(probe.src, 'catalog'), 'probepkg ./probepkg A declared probe\n');
    probe.commit('one');
    probe.tag('v1');
    probe.makeBare();
    mapGitHub(probe, 'https://github.com/owner/probecat');
    const sb = stage('posix', 'catalog-meta-probe-refusal-sb');
    put(confPath(sb), 'catalog.official: none\ncatalog.p: owner/probecat@v1\n');
    const env = { CTX_CACHE: cache(sb), ...probe.env };
    const r = await run(sb, ['extension', 'info', 'probepkg@p', '--fetch', '--probe'], env);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain('--probe runs the declared probe from the extension tree; info --fetch reads only the manifest');
    expect(r.stderr).toContain('install the extension first and probe the installed copy');
    const read = await run(sb, ['extension', 'info', 'probepkg@p', '--fetch'], env);
    expect(read.code, read.stderr).toBe(0);
    expect(read.stdout).toContain('version: 1.0.0');
    expect(read.stdout).toContain('probe: not run');
  });
});
