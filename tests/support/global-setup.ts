import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import type { TestProject } from 'vitest/node';
import { placeFixture } from './fixture';
import { buildNative } from './native';
import { ROOT } from './root';
import { announceUnmarked, sweepDeadRuns, writeOwnerMark } from './run-root';

declare module 'vitest' {
  export interface ProvidedContext {
    sandboxRoot: string;
  }
}

let built = false;

// the host's release triple, the key the extension manifests' '# binary:' lines use
function hostTriple(): string {
  const arch = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
  if (process.platform === 'darwin') return `${arch}-apple-darwin`;
  if (process.platform === 'win32') return `${arch}-pc-windows-msvc`;
  return `${arch}-unknown-linux-musl`;
}

// the workspace's own ideas module is a Rust binary the manifest names at bin/ideas; a fresh
// tree has no build, so the suite builds the crate once and places the host's binary where the
// manifest names it (the module's .gitignore keeps it out of the tracked tree)
function buildIdeas(): void {
  const crate = join(ROOT, '.contexture/modules/ideas/rust');
  const r = spawnSync('cargo', ['build', '--release', '--quiet', '--manifest-path', join(crate, 'Cargo.toml')], { cwd: crate, env: process.env, encoding: 'utf8' });
  if (r.error || r.status !== 0) {
    throw new Error(`the ideas module is not built: run cargo build --release --manifest-path ${join(crate, 'Cargo.toml')}\n${r.error ?? r.stderr}`);
  }
  const exe = process.platform === 'win32' ? '.exe' : '';
  const dir = join(ROOT, '.contexture/modules/ideas/bin');
  mkdirSync(dir, { recursive: true });
  // the manifest names bin/ideas on every host, and the engine resolves a module-relative
  // program by that exact path: the Windows build lands under the installed name too, no .exe
  // suffix, since a path handed to CreateProcess is not given one
  const tmp = join(dir, `ideas.placing-${process.pid}`);
  copyFileSync(join(crate, 'target', 'release', `ideas${exe}`), tmp);
  renameSync(tmp, join(dir, 'ideas'));
}


// the fixture driver's part: the thin second driver, a small Rust program that runs the product
// file driver under the fixture's name and place; every hook is a copy of it under the name the
// hook is invoked by
function buildFixture(): void {
  const crate = join(ROOT, 'tests/fixtures/storage-fixture/rust');
  const r = spawnSync('cargo', ['build', '--release', '--quiet', '--manifest-path', join(crate, 'Cargo.toml')], { cwd: crate, env: process.env, encoding: 'utf8' });
  if (r.error || r.status !== 0) {
    throw new Error(`the thin second driver is not built: run cargo build --release --manifest-path ${join(crate, 'Cargo.toml')}\n${r.error ?? r.stderr}`);
  }
  const exe = process.platform === 'win32' ? '.exe' : '';
  const part = join(ROOT, 'tests/fixtures/storage-fixture/.contexture/extensions/storage/drivers/fixture');
  const file = join(crate, 'target', 'release', `storage-fixture${exe}`);
  placeFixture(part, file);
}

// the graph project's cases run the crate's debug binary; workers read it read-only, so the
// suite builds it once here before any worker starts
function buildGraph(): void {
  const crate = join(ROOT, 'extensions/ast-doc-graph/rust');
  const manifest = join(crate, 'Cargo.toml');
  const r = spawnSync('cargo', ['build', '--quiet', '--locked', '--manifest-path', manifest], { cwd: crate, env: process.env, encoding: 'utf8' });
  if (r.error || r.status !== 0) {
    throw new Error(`the ast-doc-graph crate is not built: run cargo build --manifest-path ${manifest}\n${r.error ?? r.stderr}`);
  }
}

// the docs and toolchain projects' cases run the extensions' built binaries, which their support
// reads from the crate's release build and from rust/dist; a fresh tree has neither, so the suite
// builds and places them once here beside base
function buildExtension(name: string, bin: string): void {
  const crate = join(ROOT, 'extensions', name, 'rust');
  const manifest = join(crate, 'Cargo.toml');
  const r = spawnSync('cargo', ['build', '--release', '--quiet', '--manifest-path', manifest], { cwd: crate, env: process.env, encoding: 'utf8' });
  if (r.error || r.status !== 0) {
    throw new Error(`the ${name} extension is not built: run cargo build --release --manifest-path ${manifest}\n${r.error ?? r.stderr}`);
  }
  const exe = process.platform === 'win32' ? '.exe' : '';
  const dist = join(crate, 'dist', hostTriple());
  mkdirSync(dist, { recursive: true });
  const tmp = join(dist, `${bin}${exe}.placing-${process.pid}`);
  copyFileSync(join(crate, 'target', 'release', `${bin}${exe}`), tmp);
  renameSync(tmp, join(dist, `${bin}${exe}`));
}

export interface PreparedRunRoot {
  root: string;
  teardown: () => void;
}

export function prepareRunRoot(
  scratch: string,
  write: (line: string) => void = (line) => {
    process.stdout.write(`${line}\n`);
  },
): PreparedRunRoot {
  mkdirSync(scratch, { recursive: true });
  const swept = sweepDeadRuns(scratch);
  announceUnmarked(scratch, swept.unmarked, write);
  const root = mkdtempSync(join(scratch, 'vitest-'));
  writeOwnerMark(root);
  return { root, teardown: () => rmSync(root, { recursive: true, force: true }) };
}

export default function setup(project: TestProject): () => void {
  if (!built) {
    buildNative();
    buildIdeas();
    buildFixture();
    buildGraph();
    buildExtension('docs-discipline', 'docs');
    buildExtension('toolchain-filters', 'toolchain-filter');
    built = true;
  }
  const { root, teardown } = prepareRunRoot(join(ROOT, '.contexture', 'tmp'));
  project.provide('sandboxRoot', root);
  return teardown;
}
