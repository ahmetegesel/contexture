import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { appendFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { extensionHostTriple } from './extension-copy';
import { ROOT } from './root';
import { TRIPLES } from './release';

// The extension archives and the catalog route a release ships, stood in for locally.
//
// A release's extensions-archive job (release.yml) packs each archived extension with its
// manifest, README.md, the .contexture payload tree, and rust/dist/<triple>/<binary> for all six
// release triples, then serves them from the release's catalog at the new tag. Here the archive
// is assembled to that shape from the workspace tree: the host binary the suite's global setup
// built at rust/dist/<host>/<binary> stands at every triple's path inside the archive, so only
// the host triple's file is the one an install on this machine picks and runs. The release tag's
// git catalog and its download URLs are stood in for by a local git repository at an annotated
// tag shaped like the new tag and a local HTTP server over the archive bytes.

export interface ExtensionArchive {
  readonly name: string;
  readonly file: string;
  readonly bytes: Buffer;
  readonly sha256: string;
}

// the '# binary: <installed> <platform> <file>' lines of an extension manifest
function manifestBinaries(dir: string): Array<{ platform: string; file: string }> {
  const rows: Array<{ platform: string; file: string }> = [];
  for (const line of readFileSync(join(dir, 'manifest'), 'utf8').split('\n')) {
    const match = /^# binary: \S+ (\S+) (\S+)$/.exec(line);
    if (match) rows.push({ platform: match[1]!, file: match[2]! });
  }
  return rows;
}

// One extension archive assembled as the release workflow packs it: manifest, README.md, .contexture,
// and rust/dist/<six triples>/<binary> filled from the host binary global setup placed at the
// manifest's host path; tarred with the extension folder as the archive's top folder and its
// sha256 computed, as release.yml's pack and sha256sum steps do.
export function extensionArchive(
  sb: string,
  name: string,
  outDir = join(sb, '.contexture/tmp/extension-archives'),
): ExtensionArchive {
  const source = join(ROOT, 'extensions', name);
  const host = extensionHostTriple();
  const binaries = manifestBinaries(source);
  const hostRow = binaries.find((b) => b.platform === host);
  if (!hostRow) throw new Error(`the ${name} manifest names no binary for the host ${host}`);
  const hostBytes = readFileSync(join(source, hostRow.file));
  const stageRoot = join(outDir, 'pkg');
  const stage = join(stageRoot, name);
  rmSync(stage, { recursive: true, force: true });
  mkdirSync(stage, { recursive: true });
  cpSync(join(source, 'manifest'), join(stage, 'manifest'));
  cpSync(join(source, 'README.md'), join(stage, 'README.md'));
  cpSync(join(source, '.contexture'), join(stage, '.contexture'), { recursive: true });
  for (const triple of TRIPLES) {
    const row = binaries.find((b) => b.platform === triple);
    if (!row) continue;
    const dest = join(stage, row.file);
    mkdirSync(dirname(dest), { recursive: true });
    writeFileSync(dest, hostBytes, { mode: 0o755 });
  }
  mkdirSync(join(outDir, 'dist'), { recursive: true });
  execFileSync('tar', ['-czf', `dist/${name}.tar.gz`, '-C', 'pkg', name], { cwd: outDir });
  const file = join(outDir, 'dist', `${name}.tar.gz`);
  const bytes = readFileSync(file);
  return { name, file, bytes, sha256: createHash('sha256').update(bytes).digest('hex') };
}

export interface ArchiveServer {
  readonly url: (name: string) => string;
  readonly close: () => Promise<void>;
}

// A local HTTP server over the assembled archives, answering HEAD (the length the preview reads
// before the download) and GET at /<name>.tar.gz on an ephemeral 127.0.0.1 port.
export function serveArchives(archives: Readonly<Record<string, Buffer>>): Promise<ArchiveServer> {
  const server = createServer((req, res) => {
    const match = /^\/([^/?]+)\.tar\.gz$/.exec(req.url ?? '');
    const body = match ? archives[match[1]!] : undefined;
    if (!body) {
      res.writeHead(404, { 'content-length': '0' });
      res.end();
      return;
    }
    res.writeHead(200, { 'content-type': 'application/gzip', 'content-length': String(body.length) });
    res.end(req.method === 'HEAD' ? undefined : body);
  });
  return new Promise<ArchiveServer>((ready, fail) => {
    server.once('error', fail);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      if (address === null || typeof address === 'string') {
        server.close();
        fail(new Error('the archive server has no port'));
        return;
      }
      ready({
        url: (name) => `http://127.0.0.1:${address.port}/${name}.tar.gz`,
        close: () =>
          new Promise<void>((done) => {
            server.close(() => done());
            server.closeAllConnections?.();
          }),
      });
    });
  });
}

export interface LocalReleaseCatalog {
  readonly tag: string;
  readonly commit: string;
  readonly env: Record<string, string>;
}

// The description of an extension line in the repository's own catalog, so the local catalog
// carries the shipped description beside the stand-in source.
function catalogDescription(name: string): string {
  for (const line of readFileSync(join(ROOT, 'extensions', 'catalog'), 'utf8').split('\n')) {
    if (!line.startsWith(`${name} `)) continue;
    const rest = line.split(' ').slice(2).join(' ');
    if (rest !== '') return rest;
  }
  return 'local proof extension';
}

// A local git catalog repository at an annotated tag shaped like the new release's tag, holding
// extensions/catalog and every ./<subfolder> entry's folder copied from the repository's own
// extensions/<subfolder>, cloned bare; its gitconfig maps https://github.com/ahmetegesel/contexture
// to that bare repository so the guide's catalog address runs unchanged, and the returned env
// carries the sandbox HOME, gitconfig, and author identity for the commands that fetch it.
export function localReleaseCatalog(
  sb: string,
  tag: string,
  entries: Readonly<Record<string, string>>,
): LocalReleaseCatalog {
  const base = join(sb, '.contexture/tmp/local-catalog');
  const src = join(base, 'src');
  const bare = join(base, 'contexture.git');
  const home = join(base, 'home');
  const gitconfig = join(base, 'gitconfig');
  mkdirSync(src, { recursive: true });
  mkdirSync(home, { recursive: true });
  writeFileSync(gitconfig, '[core]\n\tlongpaths = true\n[protocol "file"]\n\tallow = always\n');
  const env: Record<string, string> = {
    HOME: home,
    GIT_CONFIG_GLOBAL: gitconfig,
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_AUTHOR_NAME: 'fixture',
    GIT_AUTHOR_EMAIL: 'fixture@example.invalid',
    GIT_COMMITTER_NAME: 'fixture',
    GIT_COMMITTER_EMAIL: 'fixture@example.invalid',
  };
  const git = (args: readonly string[], cwd = src): string =>
    execFileSync('git', args, { cwd, env: { ...process.env, ...env }, encoding: 'utf8' });
  git(['init', '-q', '-b', 'main']);
  mkdirSync(join(src, 'extensions'), { recursive: true });
  const lines: string[] = [];
  for (const [name, source] of Object.entries(entries)) {
    lines.push(`${name} ${source} ${catalogDescription(name)}`);
    if (!source.startsWith('./')) continue;
    const sub = source.slice(2);
    const from = join(ROOT, 'extensions', sub);
    const under = (p: string, dir: string): boolean => p === dir || p.startsWith(`${dir}${sep}`);
    const skip = (p: string): boolean =>
      under(p, join(from, 'rust', 'target')) || under(p, join(from, 'rust', 'dist'));
    cpSync(from, join(src, 'extensions', sub), { recursive: true, filter: (p) => !skip(p) });
  }
  writeFileSync(join(src, 'extensions', 'catalog'), `${lines.join('\n')}\n`);
  git(['add', '-A']);
  git(['commit', '-qm', `the release catalog at ${tag}`]);
  git(['tag', '-a', tag, '-m', tag]);
  const commit = git(['rev-parse', `${tag}^{commit}`]).trim();
  git(['clone', '--bare', '-q', src, bare], base);
  const url = pathToFileURL(bare).href;
  appendFileSync(gitconfig, `[url "${url}"]\n\tinsteadOf = https://github.com/ahmetegesel/contexture\n`);
  return { tag, commit, env };
}
