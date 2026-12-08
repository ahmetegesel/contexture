import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, cpSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT } from '@support/root';
import { stage } from '@support/stage';

export const MODULE = join(ROOT, 'extensions/toolchain-filters/.contexture/extensions/modules/toolchain-filters');
const CRATE = join(ROOT, 'extensions/toolchain-filters/rust');
const EXE = process.platform === 'win32' ? '.exe' : '';

let built: string | null = null;

// The crate's debug binary, built once per test process. The installed extension carries a
// release binary per platform; the tests exercise the same program, and building the crate is
// part of the extension's own test contract, never the adopter's install.
function binary(): string {
  if (built) return built;
  const out = join(CRATE, 'target', 'debug', `toolchain-filter${EXE}`);
  const r = spawnSync('cargo', ['build', '--quiet', '--manifest-path', join(CRATE, 'Cargo.toml')], {
    cwd: ROOT,
    encoding: 'utf8',
  });
  if (r.error || r.status !== 0) {
    throw new Error(`the toolchain-filter crate did not build: ${r.error ?? r.stderr}`);
  }
  built = out;
  return out;
}

export function staged(label: string): string {
  const sb = stage('posix', label);
  const module = join(sb, '.contexture/extensions/modules/toolchain-filters');
  cpSync(MODULE, module, { recursive: true });
  mkdirSync(join(module, 'bin'), { recursive: true });
  const installed = join(module, 'bin', 'toolchain-filter');
  copyFileSync(binary(), installed);
  chmodSync(installed, 0o755);
  return sb;
}
