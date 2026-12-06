import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createServer, type Server } from 'node:http';
import { basename, dirname, join } from 'node:path';
import { cpSync, existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import { gunzipSync, gzipSync } from 'node:zlib';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, newPkg, recordPath, recordText, uninstall, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes');


function addressOf(server: Server): number {
  const a = server.address();
  if (a === null || typeof a === 'string') throw new Error('the test server has no port');
  return a.port;
}

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, timeout: 180_000 });
const from = (sb: string, source: string, env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'install', source], env);
const bare = (sb: string, env: Record<string, string> = {}): Promise<Run> => run(sb, ['extension', 'install'], env);
const confPath = (sb: string): string => join(sb, '.contexture', 'config');
const confText = (sb: string): string => (existsSync(confPath(sb)) ? readFileSync(confPath(sb), 'utf8').replace(/^record\.format: 1\n/, '') : '');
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

type Entry = { name: string; type?: '0' | '2'; body?: string; target?: string };

function octal(header: Buffer, at: number, len: number, value: number): void {
  header.write(value.toString(8).padStart(len - 1, '0'), at, 'ascii');
  header[at + len - 1] = 0;
}

// one ustar entry, hand built so a hostile name or a link kind gets past tar's own spelling
function entry(e: Entry): Buffer {
  const h = Buffer.alloc(512, 0);
  Buffer.from(e.name).copy(h, 0, 0, 100);
  octal(h, 100, 8, 0o644);
  octal(h, 108, 8, 0);
  octal(h, 116, 8, 0);
  const body = Buffer.from(e.body ?? '');
  octal(h, 124, 12, body.length);
  octal(h, 136, 12, 0);
  h[156] = (e.type ?? '0').charCodeAt(0);
  if (e.target) Buffer.from(e.target).copy(h, 157, 0, 100);
  h.write('ustar\0', 257, 'binary');
  h.write('00', 263, 'binary');
  h.fill(0x20, 148, 156);
  let sum = 0;
  for (const b of h) sum += b;
  h.write(sum.toString(8).padStart(6, '0'), 148, 'ascii');
  h[154] = 0;
  h[155] = 0x20;
  return Buffer.concat([h, body, Buffer.alloc((512 - (body.length % 512)) % 512)]);
}

// a valid package archive with hostile entries appended where its end marker stood
function withEntries(archive: Buffer, extra: readonly Entry[]): Buffer {
  const raw = gunzipSync(archive);
  let end = raw.length;
  while (end >= 512 && raw.subarray(end - 512, end).every((b) => b === 0)) end -= 512;
  return gzipSync(Buffer.concat([raw.subarray(0, end), ...extra.map(entry), Buffer.alloc(1024)]));
}

async function serve(
  body: Buffer,
  name = 'pkg.tar.gz',
  methods?: string[],
): Promise<{ url: string; server: Server }> {
  const server = createServer((req, res) => {
    methods?.push(req.method ?? '');
    res.writeHead(200, { 'content-type': 'application/gzip', 'content-length': String(body.length) });
    res.end(body);
  });
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready));
  return { url: `http://127.0.0.1:${addressOf(server)}/${name}`, server };
}

async function stop(server: Server): Promise<void> {
  await new Promise<void>((done) => server.close(() => done()));
}

// one URL that answers a redirect before the archive, so a HEAD that does not follow reads the
// redirect's own declared length instead of the archive's
async function serveRedirect(body: Buffer, methods?: string[]): Promise<{ url: string; server: Server }> {
  const server = createServer((req, res) => {
    methods?.push(`${req.method} ${req.url}`);
    if (req.url === '/redir.tar.gz') {
      res.writeHead(302, { location: '/pkg.tar.gz', 'content-length': '0' });
      res.end();
      return;
    }
    if (req.url === '/pkg.tar.gz') {
      res.writeHead(200, { 'content-type': 'application/gzip', 'content-length': String(body.length) });
      res.end(body);
      return;
    }
    res.writeHead(404);
    res.end();
  });
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready));
  return { url: `http://127.0.0.1:${addressOf(server)}/redir.tar.gz`, server };
}

// one URL whose body changes between requests, so an update re-fetches the same source
async function serveLive(body: Buffer, name = 'pkg.tar.gz'): Promise<{ url: string; set: (b: Buffer) => void; server: Server }> {
  let current = body;
  const server = createServer((_req, res) => {
    res.writeHead(200, { 'content-type': 'application/gzip', 'content-length': String(current.length) });
    res.end(current);
  });
  await new Promise<void>((ready) => server.listen(0, '127.0.0.1', ready));
  return { url: `http://127.0.0.1:${addressOf(server)}/${name}`, set: (b) => { current = b; }, server };
}





















































describe('extension sources: the archive form and the cache', () => {
















































































  it('[the-engine-r22] an archive update re-fetches its URL, compares the sha256, installs changed content with the preview, and moves its pin only then', async () => {
    const sb = stage('posix', 'src-archive-update');
    const cache = join(sb, '.contexture', 'tmp', 'cache');
    const pkg = folderPkg(sb, 'archivesrc', 'archivesrc');
    const v1 = tgz(pkg);
    const live = await serveLive(v1);
    const pin1 = sha(v1);
    try {
      const r = await from(sb, live.url, { CTX_CACHE: cache });
      expect(r.code, r.stderr).toBe(0);
      expect(confText(sb)).toBe(`extension.archivesrc: ${live.url} pin=${pin1}\n`);
      writeManifest(pkg, '1.0.1');
      const mod = join(pkg, '.contexture/extensions/modules/archivesrc/module');
      writeFileSync(mod, readFileSync(mod, 'utf8').replace('# description:', '# command: hello2 scripts/hello2\n# description:'));
      put(join(pkg, '.contexture/extensions/modules/archivesrc/scripts/hello2'), '#!/bin/sh\necho hello2\n', 0o755);
      const v2 = tgz(pkg);
      live.set(v2);
      const pin2 = sha(v2);
      const up = await run(sb, ['extension', 'update', 'archivesrc'], { CTX_CACHE: cache });
      expect(up.code, up.stderr).toBe(0);
      expect(up.stdout).toContain(`extension update: preview of archivesrc (${live.url})`);
      expect(up.stdout).toContain('  changed: added command archivesrc: hello2\n');
      expect(up.stdout).toContain(`extension update: archivesrc: updated to ${pin2}`);
      expect(up.stdout).not.toContain('extension-install: installed');
      expect(confText(sb)).toBe(`extension.archivesrc: ${live.url} pin=${pin2}\n`);
      expect(recordText(sb, 'archivesrc')).toContain(`\npin ${pin2}\n`);
      expect(recordText(sb, 'archivesrc')).toContain('\nversion 1.0.1\n');
      const before = [confText(sb), recordText(sb, 'archivesrc'), treeState(join(sb, '.contexture', 'extensions'))].join('\n');
      const again = await run(sb, ['extension', 'update', 'archivesrc'], { CTX_CACHE: cache });
      expect(again.code, again.stderr).toBe(0);
      expect(again.stdout).toContain('extension update: preview of archivesrc (');
      expect(again.stdout).toContain(`extension update: archivesrc: up to date at ${pin2}`);
      expect([confText(sb), recordText(sb, 'archivesrc'), treeState(join(sb, '.contexture', 'extensions'))].join('\n')).toBe(before);
      const tree = treeState(join(sb, '.contexture', 'extensions'));
      put(confPath(sb), `extension.archivesrc: ${live.url} pin=${'f'.repeat(64)}\n`);
      const moved = await run(sb, ['extension', 'update', 'archivesrc'], { CTX_CACHE: cache });
      expect(moved.code, moved.stderr).toBe(0);
      expect(moved.stdout).toContain(`extension update: archivesrc: the pin moved to ${pin2} (the installed tree is at that content)`);
      expect(confText(sb)).toBe(`extension.archivesrc: ${live.url} pin=${pin2}\n`);
      expect(treeState(join(sb, '.contexture', 'extensions'))).toBe(tree);
    } finally {
      await stop(live.server);
    }
  });


























  it('[the-engine-r22] an archive with no tar, and a .zip with no unzip or tar, each refuse rc 2 naming the need', async () => {
    const sb = stage('posix', 'src-no-extract');
    const bin = join(sb, '.contexture', 'tmp', 'curl-bin');
    mkdirSync(bin, { recursive: true });
    const curl = execFileSync('sh', ['-c', 'command -v curl'], { encoding: 'utf8' }).trim();
    symlinkSync(curl, join(bin, 'curl'));
    const cache = join(sb, '.contexture', 'tmp', 'cache');
    const pkg = folderPkg(sb, 'extractless', 'extractless');
    const body = tgz(pkg);
    for (const [name, line] of [['pkg.tar.gz', 'needs tar to extract it'], ['pkg.zip', 'needs unzip or tar to extract it']] as const) {
      const { url, server } = await serve(body, name);
      try {
        const r = await from(sb, url, { CTX_CACHE: cache, PATH: bin });
        expect(r.code, name).toBe(2);
        expect(r.stderr, name).toContain(line);
        expect(existsSync(recordPath(sb, 'extractless')), name).toBe(false);
      } finally {
        await stop(server);
      }
    }
  });

  it.skipIf(process.platform === 'win32')('[the-engine-r22] with no CTX_CACHE the OS cache folder holds the tree, the macOS arm or the Linux XDG arm', async () => {
    const sb = stage('posix', 'src-os-cache');
    const home = join(sb, '.contexture', 'tmp', 'home');
    const cache = process.platform === 'darwin' ? join(home, 'Library', 'Caches', 'contexture') : join(home, 'xdg', 'contexture');
    const pkg = folderPkg(sb, 'ossrc', 'ossrc');
    const body = tgz(pkg);
    const pin = sha(body);
    const { url, server } = await serve(body);
    try {
      // CTX_CACHE: '' proves the OS cache default: the harness sets a sandbox cache for every
      // child, and the product reads an empty value as unset
      const r = await from(sb, url, { HOME: home, XDG_CACHE_HOME: join(home, 'xdg'), CTX_CACHE: '' });
      expect(r.code, r.stderr).toBe(0);
      expect(existsSync(join(cache, 'archives', sha(Buffer.from(url)), pin, 'tree', 'ossrc', 'manifest'))).toBe(true);
    } finally {
      await stop(server);
    }
  });
});

































