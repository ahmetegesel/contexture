import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { CTX } from './ctx';
import { exec } from './exec';
import { PLACED, placedName } from './native';
import { ROOT } from './root';
import { sandbox } from './sandbox';

// the five extensions the v0.89 line's official catalog ships
export const SHIPPED: readonly string[] = [
  'docs-discipline',
  'ast-doc-graph',
  'git',
  'starter-rhythms',
  'toolchain-filters',
];

// the tracked tree a v0.89.1 drawer is built from when the release assets are absent: the tag's
// loader, payload and catalog. The real assets are the end-to-end fixture; this is its hermetic
// twin for CI, which carries the tags but no 16 MB platform archive.
const ARCHIVED: readonly string[] = ['base/AGENTS.md', 'base/.contexture', 'extensions'];

const WINDOWS = process.platform === 'win32';

const TRIPLES: Record<string, string> = {
  'darwin-arm64': 'aarch64-apple-darwin',
  'darwin-x64': 'x86_64-apple-darwin',
  'linux-arm64': 'aarch64-unknown-linux-musl',
  'linux-x64': 'x86_64-unknown-linux-musl',
};

const triple = (): string | undefined => TRIPLES[`${process.platform}-${process.arch}`];

const sha256 = (path: string): string => createHash('sha256').update(readFileSync(path)).digest('hex');

// The historical v0.89.1 ast-doc-graph extension asks its readiness probe for sqlite3's FTS5
// trigram tokenizer, which GitHub's macOS runner's system sqlite3 lacks. That extension is
// fixture data here, not the product under test: when the host probe fails, the tag twin drops
// the probe line from the extracted catalog manifest before the five installs and the format 0
// reinstall read it. The real release assets path and the Windows staged fixture stay unchanged.
const SQLITE_TRIGRAM = "CREATE VIRTUAL TABLE _p USING fts5(x, tokenize='trigram');";

function hostHasSqliteTrigram(): boolean {
  const probe = spawnSync('sqlite3', [':memory:', SQLITE_TRIGRAM], { encoding: 'utf8' });
  return probe.status === 0;
}

function stripTrigramProbe(sb: string): void {
  const manifest = join(sb, '.contexture/catalog/ast-doc-graph/manifest');
  if (!existsSync(manifest)) return;
  const kept = readFileSync(manifest, 'utf8')
    .split('\n')
    .filter((line) => line.replace(/\r$/, '') !== '# probe: hooks/probe')
    .join('\n');
  writeFileSync(manifest, kept);
}

// The v0.89.1 release assets: CTX_RELEASE_ASSETS names the folder holding the host triple's
// contexture-<triple>.tar.gz and the release's SHA256SUMS (the end-to-end run points it at the
// release's own files). Unset means the tag fixture; a set folder missing either file refuses,
// so a real run pointed at the wrong folder cannot pass on the twin.
function releaseAssets(): string | undefined {
  const t = triple();
  const dir = process.env.CTX_RELEASE_ASSETS;
  if (!t || !dir) return undefined;
  for (const name of ['SHA256SUMS', `contexture-${t}.tar.gz`]) {
    if (!existsSync(join(dir, name))) {
      throw new Error(`CTX_RELEASE_ASSETS names ${dir}, which lacks ${name}`);
    }
  }
  return dir;
}

// The archive's own line in SHA256SUMS, checked before it is extracted: the release's checksum
// list is the one source for every runtime copy the drawer then carries.
function verifyArchive(dir: string, archive: string): void {
  const name = basename(archive);
  const line = readFileSync(join(dir, 'SHA256SUMS'), 'utf8')
    .split('\n')
    .find((l) => l.trim().split(/\s+/)[1] === name);
  if (!line) throw new Error(`SHA256SUMS holds no line for ${name}`);
  const want = line.trim().split(/\s+/)[0];
  const got = sha256(archive);
  if (want !== got) throw new Error(`SHA256SUMS says ${want} for ${name}, the archive reads ${got}`);
}

const releaseUnder = (sb: string): string => join(dirname(sb), `${basename(sb)}-release`);

// The extracted platform archive, the release's own install.sh and its own binary build the
// drawer: install.sh --from the extracted tree places the payload and installs the five from
// the vendored catalog through the v0.89.1 ctx, which stays at the engine entry as format 0.
async function realShell(sb: string, assets: string): Promise<void> {
  const t = triple()!;
  const archive = join(assets, `contexture-${t}.tar.gz`);
  verifyArchive(assets, archive);
  const release = releaseUnder(sb);
  mkdirSync(release, { recursive: true });
  const extract = spawnSync('tar', ['-x', '-z', '-f', archive, '-C', release]);
  if (extract.status !== 0) throw new Error(`tar ${archive}: ${extract.error ?? extract.stderr}`);
  const installer = spawnSync('git', ['show', 'v0.89.1:install.sh'], {
    cwd: ROOT,
    maxBuffer: 8 * 1024 * 1024,
  });
  if (installer.status !== 0)
    throw new Error(`git show v0.89.1:install.sh: ${installer.error ?? installer.stderr}`);
  const script = join(release, 'install.sh');
  writeFileSync(script, installer.stdout);
  chmodSync(script, 0o755);
  const install = spawnSync(
    'sh',
    [
      script,
      `--from=${release}`,
      `--dir=${sb}`,
      '--non-interactive',
      `--extensions=${SHIPPED.join(',')}`,
    ],
    { cwd: sb, encoding: 'utf8', env: { ...process.env, LC_ALL: 'C' } },
  );
  if (install.status !== 0)
    throw new Error(`the v0.89.1 install.sh --from refused: ${install.stderr || install.stdout}`);
}

// A v0.89.1 shell era drawer. With the release assets at hand it is the real end-to-end fixture:
// the platform archive checked against SHA256SUMS, extracted, and installed by its own
// install.sh --from through its own binary. Without them it is the tag's tracked tree, its five
// extensions installed through this build while the drawer still reads current, and the caller
// plants the runtime copies last.
export async function shellEra(label = 'shell-era'): Promise<string> {
  const sb = sandbox(label);
  const assets = releaseAssets();
  if (assets) {
    await realShell(sb, assets);
    return sb;
  }
  const tree = spawnSync('git', ['archive', '--format=tar', 'v0.89.1', '--', ...ARCHIVED], {
    cwd: ROOT,
    maxBuffer: 64 * 1024 * 1024,
  });
  if (tree.status !== 0) throw new Error(`git archive v0.89.1: ${tree.error ?? tree.stderr}`);
  // the archive and tar run inside the sandbox with a relative name: a Windows tar reads a
  // drive-lettered -f argument as a remote host:path, and the stdin pipe once ended as an EOF
  const archive = 'v0.89.1.tar';
  writeFileSync(join(sb, archive), tree.stdout);
  const extract = spawnSync('tar', ['-x', '-p', '-f', archive], { cwd: sb });
  rmSync(join(sb, archive), { force: true });
  if (extract.status !== 0) throw new Error(`tar: ${extract.error ?? extract.stderr}`);
  cpSync(join(sb, 'base/.contexture'), join(sb, '.contexture'), { recursive: true });
  cpSync(join(sb, 'base/AGENTS.md'), join(sb, 'AGENTS.md'));
  cpSync(join(sb, 'extensions'), join(sb, '.contexture/catalog'), { recursive: true });
  // the current manifest parser refuses the removed task-landing point; the v0.89.1 catalog's
  // docs module line is fixture data here, so it takes the accepted point name before its install
  for (const rel of readdirSync(join(sb, '.contexture/catalog'), { recursive: true })) {
    if (basename(String(rel)) !== 'module') continue;
    const file = join(sb, '.contexture/catalog', String(rel));
    const text = readFileSync(file, 'utf8');
    if (text.includes('# hook: task-landing ')) {
      writeFileSync(file, text.replaceAll('# hook: task-landing ', '# hook: scope-in-hand '));
    }
  }
  rmSync(join(sb, 'base'), { recursive: true, force: true });
  rmSync(join(sb, 'extensions'), { recursive: true, force: true });
  writeFileSync(join(sb, '.contexture/config'), '');
  plantShellTools(sb);
  if (WINDOWS) {
    // the five installed shape is staged from the committed fixture, never installed: their
    // declared needs (sh, awk, bash, sqlite3) are absent or out of scope on the Windows runner,
    // and the format 0 step's Windows branch removes them with their data kept and named, which
    // is the branch under test
    cpSync(join(ROOT, 'tests/fixtures/shell-era-five/extensions'), join(sb, '.contexture/extensions'), {
      recursive: true,
    });
    writeFileSync(
      join(sb, '.contexture/config'),
      readFileSync(join(ROOT, 'tests/fixtures/shell-era-five/config'), 'utf8'),
    );
    // a real install leaves the drawer's scratch folder behind; a refused migration compares the
    // drawer before and after, so the staged shape carries it too
    mkdirSync(join(sb, '.contexture/tmp'), { recursive: true });
  } else {
    if (!hostHasSqliteTrigram()) stripTrigramProbe(sb);
    for (const name of SHIPPED) {
      const r = await exec(CTX, ['extension', 'install', name], { cwd: sb });
      if (r.code !== 0) throw new Error(`shell-era install ${name}: ${r.stderr}`);
    }
  }
  return sb;
}

// The drawer's own ctx while it still carries a runtime copy: the release's binary in the real
// fixture, this build in the tag fixture. Setup verbs run through it; the migration is the first
// act of the new build.
export function shellCtx(sb: string): string {
  const entry = join(sb, placedName('.contexture/ctx'));
  return existsSync(entry) ? entry : CTX;
}

// The extracted platform archive in the real fixture, none in the tag fixture, so a test can
// compare the drawer's runtime copies with the release's own files.
export function shellRelease(sb: string): string | undefined {
  const release = releaseUnder(sb);
  return existsSync(join(release, 'base/.contexture/ctx')) ? release : undefined;
}

const ENGINE = 'base/.contexture/ctx';

function place(sb: string, rel: string): void {
  // every entry carries the host's suffix: a Windows v0.89 drawer lays ctx.exe and the seven
  // placed names with .exe, the shape the migration's runtime copy list reads
  const target = join(sb, placedName(rel.replace(/^base\//, '')));
  mkdirSync(dirname(target), { recursive: true });
  rmSync(target, { force: true });
  copyFileSync(CTX, target);
  chmodSync(target, 0o755);
}

// The seven placed storage and data paths, copies of this build as the v0.89.1 archive lays them
// down. The engine entry stays out: the drawer still reads current, so the setup verbs run.
function plantShellTools(sb: string): void {
  for (const rel of PLACED.filter((p) => p !== ENGINE)) place(sb, rel);
}

// Plants the format 0 marker too, the shape the v0.89.1 archive lays down. After this the drawer
// reads format 0 and every verb but ctx migrate refuses, so all setup writes happen before it.
// The real fixture already carries the release's own entry and copies; nothing is replaced.
export function plantShellRuntime(sb: string): void {
  if (existsSync(join(sb, placedName('.contexture/ctx')))) return;
  // a shell era drawer carries no runtime anchor: the format 0 step reseeds the machine shape
  rmSync(join(sb, '.contexture/runtime'), { force: true });
  rmSync(join(sb, '.contexture/runtime.exe'), { force: true });
  plantShellTools(sb);
  place(sb, ENGINE);
}
