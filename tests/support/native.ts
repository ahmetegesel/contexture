import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, renameSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { ROOT } from './root';

// the native ctx: one multi call binary built from base/Cargo.toml into target/ at the
// repository root, then placed at each shell file it replaces (gitignored there)
export const NATIVE_BINARY = join(ROOT, 'target', 'release', 'ctx');
export const PLACED: readonly string[] = [
  'base/.contexture/storage/scripts/store-data',
  'base/.contexture/storage/drivers/posix/driver',
  'base/.contexture/storage/scripts/driver-resolver',
  'base/.contexture/storage/scripts/store-clear',
  'base/.contexture/storage/scripts/store-move',
  'base/.contexture/storage/scripts/driver-behavior',
];
// the Rust sources under base/, and cargo's output when it runs inside base/ without
// CARGO_TARGET_DIR, never shipped: the stage, the payload censuses, and install.sh's payload
// copy leave them out
export const CARGO_FILES: readonly string[] = ['base/Cargo.toml', 'base/Cargo.lock', 'base/crates', 'base/target'];
export const BUILD_COMMAND = 'CARGO_TARGET_DIR=target cargo build --release --manifest-path base/Cargo.toml';

export const isPlaced = (rel: string): boolean => PLACED.includes(rel);
export const isCargoFile = (rel: string): boolean => CARGO_FILES.some((c) => rel === c || rel.startsWith(`${c}/`));

// builds the binary (a no-op when it is current) and places it; a missing cargo or a failed
// build refuses naming the command
export function buildNative(): void {
  const r = spawnSync('cargo', ['build', '--release', '--quiet', '--manifest-path', join(ROOT, 'base/Cargo.toml')], {
    cwd: ROOT,
    env: { ...process.env, CARGO_TARGET_DIR: join(ROOT, 'target') },
    encoding: 'utf8',
  });
  if (r.error || r.status !== 0) {
    throw new Error(`the native ctx is not built: run ${BUILD_COMMAND} from the repository root\n${r.error ?? r.stderr}`);
  }
  placeNative();
}

// copies the binary to each replaced path through a rename, so a process running the old
// copy keeps its file, and leaves an equal copy untouched
export function placeNative(): void {
  const bin = readFileSync(NATIVE_BINARY);
  for (const rel of PLACED) {
    const dest = join(ROOT, rel);
    if (existsSync(dest) && readFileSync(dest).equals(bin)) continue;
    mkdirSync(dirname(dest), { recursive: true });
    const tmp = `${dest}.placing-${process.pid}`;
    copyFileSync(NATIVE_BINARY, tmp);
    chmodSync(tmp, 0o755);
    renameSync(tmp, dest);
  }
}
