import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';

// An extension tree copy skips the crate's Rust build outputs: rust/target and rust/dist are
// shared build trees written before workers or read-only placed binaries, never payload, so a
// copy traversing them races a writer and drags build state into the sandbox.
export function extensionCopyFilter(root: string, extra?: (src: string) => boolean): (src: string) => boolean {
  return (src: string): boolean => {
    if (extra && !extra(src)) return false;
    const parts = relative(root, src).split(sep);
    return !(parts[0] === 'rust' && (parts[1] === 'target' || parts[1] === 'dist'));
  };
}

export function copyExtensionTree(from: string, to: string, extra?: (src: string) => boolean): void {
  cpSync(from, to, { recursive: true, filter: extensionCopyFilter(from, extra) });
}

export function extensionHostTriple(): string {
  const arch = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
  if (process.platform === 'darwin') return `${arch}-apple-darwin`;
  if (process.platform === 'win32') return `${arch}-pc-windows-msvc`;
  return `${arch}-unknown-linux-musl`;
}

// The host binary a copied extension package carries, as a release archive does: the manifest's
// matching '# binary:' file copied from the source's placed dist, the file alone, never the tree.
export function placeHostBinary(from: string, to: string): void {
  const manifest = join(from, 'manifest');
  if (!existsSync(manifest)) return;
  const triple = extensionHostTriple();
  for (const line of readFileSync(manifest, 'utf8').split('\n')) {
    const match = /^# binary: \S+ (\S+) (\S+)$/.exec(line);
    if (!match || match[1] !== triple) continue;
    const rel = match[2] ?? '';
    const src = join(from, rel);
    if (!existsSync(src)) continue;
    const dest = join(to, rel);
    mkdirSync(dirname(dest), { recursive: true });
    copyFileSync(src, dest);
  }
}
