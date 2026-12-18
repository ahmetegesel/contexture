import { chmodSync, copyFileSync, linkSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { NATIVE_BINARY, PLACED, placedName } from './native';

// the seven placed storage and data paths of a staged drawer, relative to the drawer root, in
// the host's executable name (Windows carries .exe on every placed path)
export const PLACED_ENTRIES: readonly string[] = PLACED.map((rel) => relative('base', placedName(rel)));

export type PlaceStatus = 'link' | 'copy';

export interface PlacedEntry {
  rel: string;
  path: string;
  status: PlaceStatus;
}

// a hard link to the one built binary, or a copy where the host refuses a link (another volume
// under CTX_TEST_BINARY, a filesystem without hard links, or a privilege the host lacks): either
// way the entry is a plain regular file to lstat and to the product's anchor check, never a symlink
export function linkPlacedFile(path: string, source: string = NATIVE_BINARY): PlaceStatus {
  mkdirSync(dirname(path), { recursive: true });
  rmSync(path, { force: true });
  try {
    linkSync(source, path);
    return 'link';
  } catch {
    copyFileSync(source, path);
    chmodSync(path, 0o755);
    return 'copy';
  }
}

export function linkPlaced(root: string, source: string = NATIVE_BINARY): PlacedEntry[] {
  return PLACED_ENTRIES.map((rel) => {
    const path = join(root, rel);
    return { rel, path, status: linkPlacedFile(path, source) };
  });
}

// whether two paths are the same file by device and inode; an inode the host leaves at 0 cannot
// prove a link, so it reads false and a copy stays a copy
export function sameFile(a: string, b: string): boolean {
  try {
    const left = statSync(a);
    const right = statSync(b);
    return left.dev === right.dev && left.ino === right.ino && left.ino !== 0;
  } catch {
    return false;
  }
}

export const isLinkedToBinary = (path: string, source: string = NATIVE_BINARY): boolean => sameFile(path, source);

// whether a hard link can be made in a folder: a scratch file in the folder linked to a second
// name there, removed at once, with the volume checked against the one built binary both sit on,
// so a test can name the copy fallback where the host refuses a link without touching the shared
// binary's own links
export function linkWorks(dir: string, source: string = NATIVE_BINARY): boolean {
  mkdirSync(dir, { recursive: true });
  try {
    if (statSync(dir).dev !== statSync(source).dev) return false;
  } catch {
    return false;
  }
  const probe = join(dir, `.placed-link-probe-${process.pid}-${Math.random().toString(36).slice(2, 10)}`);
  const linked = `${probe}-link`;
  try {
    writeFileSync(probe, 'probe\n', { mode: 0o644 });
    linkSync(probe, linked);
    return true;
  } catch {
    return false;
  } finally {
    rmSync(linked, { force: true });
    rmSync(probe, { force: true });
  }
}

// replacePlaced: unlink the entry first so no write travels through a placed link into the shared
// binary, then write the planted content as a new regular file
export function replacePlaced(path: string, content: string | Buffer, mode = 0o755): void {
  rmSync(path, { force: true });
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content, { mode });
}

// restorePlaced: unlink the planted entry first, then relink it to the one built binary when it
// was a placed tool link, or copy the saved file back when it was an ordinary file
export function restorePlaced(path: string, saved: string | Buffer | null, linked: boolean, source: string = NATIVE_BINARY): PlaceStatus {
  rmSync(path, { force: true });
  if (linked) return linkPlacedFile(path, source);
  if (saved === null) throw new Error(`restorePlaced: ${path} was not a placed link and carries no saved file`);
  mkdirSync(dirname(path), { recursive: true });
  if (typeof saved === 'string') {
    copyFileSync(saved, path);
    chmodSync(path, 0o755);
  } else {
    writeFileSync(path, saved, { mode: 0o755 });
  }
  return 'copy';
}

// detachPlaced: a test that must change a placed entry's own metadata (a timestamp or a mode)
// turns the sandbox entry into a regular copy first, so the change never reaches the shared
// binary's inode; returns whether it detached a link
export function detachPlaced(path: string, source: string = NATIVE_BINARY): boolean {
  if (!sameFile(path, source)) return false;
  replacePlaced(path, readFileSync(path));
  return true;
}

// the placed entries of src that are still links to the one built binary, named relative to the
// drawer: snapshot copies link these again after cpSync copies them as plain files, while a
// planted regular file at one of the paths stays its own copy
export function linkedEntries(src: string, source: string = NATIVE_BINARY): string[] {
  return PLACED_ENTRIES.filter((rel) => sameFile(join(src, rel), source));
}

export function relinkEntries(dest: string, entries: readonly string[], source: string = NATIVE_BINARY): PlaceStatus[] {
  return entries.map((rel) => linkPlacedFile(join(dest, rel), source));
}
