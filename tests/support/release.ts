import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { placeNative } from './native';
import { ROOT } from './root';

// the platforms a release ships the native ctx for, each one archive named after its target
// triple: install.sh picks one by uname, and the release workflow builds each; the unix row is
// the archive build job's matrix, the Windows row the windows job's, each gated on its tests
export const UNIX_TRIPLES: readonly string[] = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-musl', 'aarch64-unknown-linux-musl'];
export const WINDOWS_TRIPLES: readonly string[] = ['x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc'];
export const TRIPLES: readonly string[] = [...UNIX_TRIPLES, ...WINDOWS_TRIPLES];
// the Windows archives place each binary at its .exe name
export const isWindows = (triple: string): boolean => triple.includes('-pc-windows-');
// the committed tree an archive carries beside the placed binary: the loader, the drawer, and
// the catalog, so the Rust sources (base/Cargo.toml, base/crates) and every untracked file stay out
export const ARCHIVED: readonly string[] = ['base/AGENTS.md', 'base/.contexture', 'extensions'];
export const SUMS = 'SHA256SUMS';

export const archiveName = (triple: string): string => `contexture-${triple}.tar.gz`;

function run(cmd: string, args: readonly string[], cwd: string): void {
  const r = spawnSync(cmd, args, { cwd, encoding: 'utf8', env: { ...process.env, COPYFILE_DISABLE: '1' } });
  if (r.error || r.status !== 0) throw new Error(`${cmd} ${args.join(' ')}: ${r.error ?? r.stderr.trim()}`);
}

// the archive's line in the format sha256sum writes, '<hex>  <name>', replacing the line an
// earlier run wrote for the same name, so one folder collects every platform's sum
function recordSum(out: string, name: string): string {
  const line = `${createHash('sha256').update(readFileSync(join(out, name))).digest('hex')}  ${name}`;
  const path = join(out, SUMS);
  const kept = existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter((l) => l !== '' && !l.endsWith(`  ${name}`)) : [];
  writeFileSync(path, `${[...kept, line].sort((a, b) => a.slice(66).localeCompare(b.slice(66))).join('\n')}\n`);
  return line;
}

// GNU tar reads a Windows path holding a drive colon as a remote host; --force-local keeps it
// a file, and a drive path goes in with forward slashes so no shell conversion rewrites it
const FORCE_LOCAL: readonly string[] = process.platform === 'win32' ? ['--force-local'] : [];
const tarPath = (p: string): string => (process.platform === 'win32' ? p.replace(/\\/g, '/') : p);

// assembles <out>/contexture-<triple>.tar.gz from the tree HEAD commits with the binary at every
// placed path, each entry owned by uid and gid 0 with no account name (GNU tar and bsdtar take
// the same flags), then records its sum; returns the sum line
export function assemble(triple: string, binary: string, out: string): string {
  if (!TRIPLES.includes(triple)) throw new Error(`no release ships ${triple} (the shipped: ${TRIPLES.join(', ')})`);
  const bin = resolve(binary);
  if (!existsSync(bin)) throw new Error(`no built binary at ${bin}`);
  const dest = resolve(out);
  mkdirSync(dest, { recursive: true });
  const stage = mkdtempSync(join(dest, '.stage-'));
  try {
    const tree = join(stage, 'tree');
    mkdirSync(tree);
    run('git', ['-c', 'tar.umask=022', 'archive', '--format=tar', '-o', join(stage, 'tree.tar'), 'HEAD', '--', ...ARCHIVED], ROOT);
    run('tar', [...FORCE_LOCAL, '-x', '-p', '-f', tarPath(join(stage, 'tree.tar')), '-C', tarPath(tree)], stage);
    placeNative(tree, bin, isWindows(triple));
    run('tar', [...FORCE_LOCAL, '--no-xattrs', '--owner=0', '--group=0', '--numeric-owner', '-c', '-z', '-f', tarPath(join(dest, archiveName(triple))), '-C', tarPath(tree), 'base', 'extensions'], stage);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
  return recordSum(dest, archiveName(triple));
}
