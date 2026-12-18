import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, linkSync, lstatSync, mkdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { NATIVE_BINARY, PLACED, placedName } from './native';

// the seven placed storage and data paths of a staged drawer, relative to the drawer root, in
// the host's executable name (Windows carries .exe on every placed path)
export const PLACED_ENTRIES: readonly string[] = PLACED.map((rel) => relative('base', placedName(rel)));

export type PlaceStatus = 'link' | 'copy';

// link: the default stage and snapshot shape, the seven entries are hard links to the one built
// binary; copy: a copy-mode sandbox, the seven entries are plain private files a test may remove,
// rename, replace, or retime without touching the shared binary's own links. The Vitest suite
// sets CTX_TEST_PLACE_MODE=copy because macOS AppleSystemPolicy intermittently denies an exec
// whose shared binary inode has its link count or timestamps changed by a concurrent link or
// directory move; an explicit mode still selects either shape, and the default outside that
// configuration stays link.
export type PlaceMode = 'link' | 'copy';

export const defaultPlaceMode = (): PlaceMode => (process.env.CTX_TEST_PLACE_MODE === 'copy' ? 'copy' : 'link');

export interface PlacedEntry {
  rel: string;
  path: string;
  status: PlaceStatus;
}

function hardLinkedTo(path: string, source: string = NATIVE_BINARY): boolean {
  try {
    const entry = lstatSync(path);
    if (entry.isSymbolicLink()) return false;
    const target = lstatSync(source);
    return entry.dev === target.dev && entry.ino === target.ino && entry.ino !== 0;
  } catch {
    return false;
  }
}

function refuseSharedLink(path: string, action: string, source: string = NATIVE_BINARY): void {
  if (!hardLinkedTo(path, source)) return;
  throw new Error(
    `${action}: refusing to unlink ${path}: it is a hard link to the shared binary ${source}; stage this sandbox in copy mode (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the mutation touches a private copy`,
  );
}

// a hard link to the one built binary, or a copy where the host refuses a link (another volume
// under CTX_TEST_BINARY, a filesystem without hard links, or a privilege the host lacks): either
// way the entry is a plain regular file to lstat and to the product's anchor check, never a symlink
export function linkPlacedFile(path: string, source: string = NATIVE_BINARY): PlaceStatus {
  refuseSharedLink(path, 'linkPlacedFile', source);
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

// cloneFile: a private file with a new inode, sharing extents where the filesystem can (macOS
// cp -c on APFS; Node's COPYFILE_FICLONE falls back to a full copy here), else a plain copy. Used
// by copy-mode sandboxes so the suite's many copies do not write a fresh multi-megabyte binary
// each time and exhaust the disk; the source's mode and times are preserved, and a target hard
// link is never modified.
export function cloneFile(source: string, dest: string): void {
  mkdirSync(dirname(dest), { recursive: true });
  rmSync(dest, { force: true });
  if (process.platform === 'darwin') {
    const r = spawnSync('/bin/cp', ['-c', '-p', source, dest], { encoding: 'utf8' });
    if (!r.error && r.status === 0) return;
  }
  copyFileSync(source, dest);
  const st = statSync(source);
  chmodSync(dest, st.mode & 0o777);
  utimesSync(dest, st.atime, st.mtime);
}

export function copyPlacedFile(path: string, source: string = NATIVE_BINARY): PlaceStatus {
  refuseSharedLink(path, 'copyPlacedFile', source);
  cloneFile(source, path);
  chmodSync(path, 0o755);
  return 'copy';
}

export function linkPlaced(root: string, source: string = NATIVE_BINARY): PlacedEntry[] {
  return PLACED_ENTRIES.map((rel) => {
    const path = join(root, rel);
    return { rel, path, status: linkPlacedFile(path, source) };
  });
}

export function copyPlaced(root: string, source: string = NATIVE_BINARY): PlacedEntry[] {
  return PLACED_ENTRIES.map((rel) => {
    const path = join(root, rel);
    return { rel, path, status: copyPlacedFile(path, source) };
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
// binary, then write the planted content as a new regular file; a hard link to the shared binary
// is refused loudly, since unlinking it during concurrent tests kills unrelated runs on macOS
export function replacePlaced(path: string, content: string | Buffer, mode = 0o755): void {
  refuseSharedLink(path, 'replacePlaced');
  rmSync(path, { force: true });
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content, { mode });
}

// restorePlaced: unlink the planted entry first, then relink it to the one built binary when it
// was a placed tool link, or copy the saved file back when it was an ordinary file; the entry
// must be a planted copy, never a hard link to the shared binary
export function restorePlaced(path: string, saved: string | Buffer | null, linked: boolean, source: string = NATIVE_BINARY): PlaceStatus {
  refuseSharedLink(path, 'restorePlaced', source);
  rmSync(path, { force: true });
  if (linked) return linkPlacedFile(path, source);
  if (saved === null) throw new Error(`restorePlaced: ${path} was not a placed link and carries no saved file`);
  mkdirSync(dirname(path), { recursive: true });
  if (typeof saved === 'string') {
    cloneFile(saved, path);
    chmodSync(path, 0o755);
  } else {
    writeFileSync(path, saved, { mode: 0o755 });
  }
  return 'copy';
}

// detachPlaced: a test that must change a placed entry's own metadata (a timestamp or a mode)
// would reach the shared binary's inode through a link or a symlink, so it refuses one loudly;
// a copy-mode sandbox already holds a private copy, so there is nothing to detach and it reads
// false without touching the entry
export function detachPlaced(path: string, source: string = NATIVE_BINARY): boolean {
  if (!sameFile(path, source)) return false;
  throw new Error(
    `detachPlaced: refusing to change ${path}: it is linked to the shared binary ${source}; stage this sandbox in copy mode (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the metadata change touches a private copy`,
  );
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
