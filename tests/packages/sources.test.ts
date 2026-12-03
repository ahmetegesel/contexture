import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createServer, type Server } from 'node:http';
import { basename, dirname, join } from 'node:path';
import { cpSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, newPkg, recordPath, recordText, uninstall, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';

function addressOf(server: Server): number {
  const a = server.address();
  if (a === null || typeof a === 'string') throw new Error('the test server has no port');
  return a.port;
}

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec('./.contexture/ctx', args, { cwd: sb, env, timeout: 180_000 });
const from = (sb: string, source: string, env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'install', source], env);
const bare = (sb: string, env: Record<string, string> = {}): Promise<Run> => run(sb, ['extension', 'install'], env);
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const confText = (sb: string): string => (existsSync(confPath(sb)) ? readFileSync(confPath(sb), 'utf8') : '');
const sha = (b: Buffer): string => createHash('sha256').update(b).digest('hex');

function folderPkg(sb: string, name: string, module: string): string {
  const p = newPkg(sb, name);
  addModule(p, module);
  writeManifest(p, '1.0.0');
  return p;
}

function tgz(dir: string): Buffer {
  const out = join(dirname(dir), `${basename(dir)}.tar.gz`);
  execFileSync('tar', ['-czf', out, '-C', dirname(dir), basename(dir)]);
  return readFileSync(out);
}

async function serve(body: Buffer): Promise<{ url: string; server: Server }> {
  const server = createServer((_req, res) => {
    res.writeHead(200, { 'content-type': 'application/gzip', 'content-length': String(body.length) });
    res.end(body);
  });
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready));
  return { url: `http://127.0.0.1:${addressOf(server)}/pkg.tar.gz`, server };
}

async function stop(server: Server): Promise<void> {
  await new Promise<void>((done) => server.close(() => done()));
}

describe('extension sources: the parser order and the refusals', () => {
  it('[the-engine-r22] a GitHub, a git URL, a named catalog, a missing folder, and a malformed archive each refuse rc 1 with one line, writing nothing', async () => {
    const sb = stage('posix', 'src-refusals');
    const cases: readonly [string, string][] = [
      ['owner/repo', 'a GitHub source is not supported yet'],
      ['https://example.invalid/o/r.git#main', 'a git URL source is not supported yet'],
      ['git@example.invalid:o/r.git#main', 'a git URL source is not supported yet'],
      ['name@official', 'a named catalog source is not supported yet'],
      ['./catalog/absent', 'no extension folder at ./catalog/absent'],
      ['/nowhere/absent', 'no extension folder at /nowhere/absent'],
      ['https://example.invalid/x.tar.gz#sha256=zz', 'malformed archive source'],
      ['file:///x.tar.gz', 'an archive source is an http or https URL'],
    ];
    const before = treeState(sb);
    for (const [source, line] of cases) {
      const r = await from(sb, source);
      expect(r.code, source).toBe(1);
      expect(r.stderr, source).toContain(line);
      expect(r.stdout, source).toBe('');
    }
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] an archive with no curl or wget on the PATH refuses rc 2 naming the need', async () => {
    const sb = stage('posix', 'src-no-tool');
    const empty = join(sb, '.contexture', 'tmp', 'empty-bin');
    mkdirSync(empty, { recursive: true });
    const r = await from(sb, 'https://example.invalid/x.tar.gz', {
      CTX_CACHE: join(sb, '.contexture', 'tmp', 'cache'),
      PATH: empty,
    });
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('an archive source needs curl or wget');
    expect(existsSync(recordPath(sb, 'x'))).toBe(false);
  });
});

describe('extension sources: the folder form', () => {
  it('[the-engine-r22, modules-r15] a folder installs with no pin, and a fresh clone bare-installs the same line', async () => {
    const sb = stage('posix', 'src-folder');
    folderPkg(sb, 'foldersrc', 'foldersrc');
    expect((await from(sb, './catalog/foldersrc')).code).toBe(0);
    expect(confText(sb)).toBe('extension.foldersrc: ./catalog/foldersrc\n');
    expect(recordText(sb, 'foldersrc')).not.toContain('\npin ');
    const clone = stage('posix', 'src-folder-clone');
    cpSync(join(sb, 'catalog/foldersrc'), join(clone, 'catalog/foldersrc'), { recursive: true });
    cpSync(confPath(sb), confPath(clone));
    const r = await bare(clone);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(recordPath(clone, 'foldersrc'))).toBe(true);
    expect(confText(clone)).toBe('extension.foldersrc: ./catalog/foldersrc\n');
  });
});

describe('extension sources: the archive form and the cache', () => {
  it('[the-engine-r22, modules-r15] an archive downloads, checks and pins its sha256, installs from the cache, and a fresh clone reproduces the pin with no server', async () => {
    const sb = stage('posix', 'src-archive');
    const cache = join(sb, '.contexture', 'tmp', 'cache');
    const pkg = folderPkg(sb, 'archivesrc', 'archivesrc');
    const body = tgz(pkg);
    const pin = sha(body);
    const { url, server } = await serve(body);
    try {
      const r = await from(sb, url, { CTX_CACHE: cache });
      expect(r.code, r.stderr).toBe(0);
      expect(confText(sb)).toBe(`extension.archivesrc: ${url} pin=${pin}\n`);
      expect(recordText(sb, 'archivesrc')).toContain(`\npin ${pin}\n`);
      const key = sha(Buffer.from(url));
      expect(existsSync(join(cache, 'archives', key, pin, 'tree', 'archivesrc', 'manifest'))).toBe(true);
      const given = await from(sb, `${url}#sha256=${pin}`, { CTX_CACHE: cache });
      expect(given.code, given.stderr).toBe(0);
      expect(confText(sb)).toBe(`extension.archivesrc: ${url} pin=${pin}\n`);
      const wrong = await from(sb, `${url}#sha256=${'0'.repeat(64)}`, { CTX_CACHE: cache });
      expect(wrong.code).toBe(2);
      expect(wrong.stderr).toContain('checksum mismatch');
    } finally {
      await stop(server);
    }
    expect((await uninstall(sb, 'archivesrc')).code).toBe(0);
    const cached = await from(sb, `${url}#sha256=${pin}`, { CTX_CACHE: cache });
    expect(cached.code, cached.stderr).toBe(0);
    expect(confText(sb)).toContain(`extension.archivesrc: ${url} pin=${pin}`);
    expect(recordText(sb, 'archivesrc')).toContain(`\npin ${pin}\n`);
    const clone = stage('posix', 'src-archive-clone');
    cpSync(confPath(sb), confPath(clone));
    const fresh = await bare(clone, { CTX_CACHE: cache });
    expect(fresh.code, fresh.stderr).toBe(0);
    expect(existsSync(recordPath(clone, 'archivesrc'))).toBe(true);
    expect(confText(clone)).toContain(`extension.archivesrc: ${url} pin=${pin}`);
    expect(recordText(clone, 'archivesrc')).toContain(`\npin ${pin}\n`);
  });

  it('[the-engine-r22] an archive whose top folder breaks the extension name rule refuses rc 1 after the download', async () => {
    const sb = stage('posix', 'src-badname');
    const parent = join(sb, '.contexture', 'tmp', 'badname');
    mkdirSync(join(parent, 'bad name'), { recursive: true });
    put(join(parent, 'bad name', 'manifest'), '# summary: bad\n# version: 1.0.0\n# kind: feature\n# part: module modules/bad\n');
    const body = tgz(join(parent, 'bad name'));
    const { url, server } = await serve(body);
    try {
      const r = await from(sb, url, { CTX_CACHE: join(sb, '.contexture', 'tmp', 'cache') });
      expect(r.code).toBe(1);
      expect(r.stderr).toContain("the archive's top folder 'bad name' breaks the extension name rule");
    } finally {
      await stop(server);
    }
  });
});
