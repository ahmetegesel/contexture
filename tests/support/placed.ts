import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, linkSync, lstatSync, mkdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { NATIVE_BINARY, PLACED, placedName } from './native';

// the seven placed storage and data paths of a staged drawer, relative to the drawer root, in
// the host's executable name (Windows carries .exe on every placed path)
export const PLACED_ENTRIES: readonly string[] = PLACED.map((rel) => relative('base', placedName(rel)));

export type PlaceStatus = 'link' | 'copy';

// the named fallback when the host leaves inode numbers at 0: device and inode cannot prove two
// names are one file, so link shape reads unavailable, staged entries are copies, and guards
// refuse any entry whose private copy cannot be proven
export const INODE_FALLBACK = 'inode-identity-unavailable';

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

// inode identity is probed once for the run: on a volume that reports ino 0 the host cannot prove
// two names are one file, so link shape takes the named copy fallback instead of guessing
let inodes: boolean | undefined;

export function inodesAvailable(): boolean {
  if (inodes === undefined) {
    try {
      inodes = statSync(NATIVE_BINARY).ino !== 0;
    } catch {
      inodes = false;
    }
  }
  return inodes;
}

function sameIdentity(left: { dev: number; ino: number }, right: { dev: number; ino: number }, useInodes: boolean): boolean {
  if (!useInodes) return false;
  return left.dev === right.dev && left.ino === right.ino && left.ino !== 0;
}

function hardLinkedTo(path: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): boolean {
  try {
    const entry = lstatSync(path);
    if (entry.isSymbolicLink()) return false;
    if (!useInodes) return false;
    const target = lstatSync(source);
    return sameIdentity(entry, target, true);
  } catch {
    return false;
  }
}

// when inodes are unavailable, a hard link cannot be named, so private is proven by the link
// count alone: a file with one name cannot be a link to the shared binary, which is a name itself
function provablyPrivate(path: string, source: string, useInodes: boolean): boolean {
  try {
    const entry = lstatSync(path);
    if (entry.isSymbolicLink()) return false;
    if (useInodes) return !hardLinkedTo(path, source, true);
    return entry.nlink === 1;
  } catch {
    return true;
  }
}

function refuseSharedLink(path: string, action: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): void {
  if (useInodes) {
    if (!hardLinkedTo(path, source, true)) return;
    throw new Error(
      `${action}: refusing to unlink ${path}: it is a hard link to the shared binary ${source}; stage this sandbox in copy mode (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the mutation touches a private copy`,
    );
  }
  if (provablyPrivate(path, source, false)) return;
  throw new Error(
    `${action}: refusing to unlink ${path}: it is not provably private (${INODE_FALLBACK}); stage this sandbox in copy mode (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the mutation touches a private copy`,
  );
}

// a hard link to the one built binary, or a copy where the host refuses a link (another volume
// under CTX_TEST_BINARY, a filesystem without hard links, or a privilege the host lacks): either
// way the entry is a plain regular file to lstat and to the product's anchor check, never a symlink;
// when the host reports no inode numbers the link shape takes the named copy fallback instead
export function linkPlacedFile(path: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): PlaceStatus {
  refuseSharedLink(path, 'linkPlacedFile', source, useInodes);
  mkdirSync(dirname(path), { recursive: true });
  rmSync(path, { force: true });
  if (!useInodes) {
    copyFileSync(source, path);
    chmodSync(path, 0o755);
    return 'copy';
  }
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
// link is never modified. On macOS a failed APFS clone is refused loudly, never silently falling
// back to a full copy that could exhaust the disk; verify clone support (`/bin/cp -c -p` on an
// APFS volume) before running copy mode on another volume.
export function cloneFile(source: string, dest: string): void {
  mkdirSync(dirname(dest), { recursive: true });
  rmSync(dest, { force: true });
  if (process.platform === 'darwin') {
    const r = spawnSync('/bin/cp', ['-c', '-p', source, dest], { encoding: 'utf8' });
    if (!r.error && r.status === 0) return;
    rmSync(dest, { force: true });
    const reason = r.error !== undefined ? r.error.message : `exit ${r.status ?? 'none'}${r.stderr.trim() === '' ? '' : `: ${r.stderr.trim()}`}`;
    throw new Error(
      `cloneFile: APFS clone failed for ${source} -> ${dest} (${reason}); refusing the silent full-copy fallback: verify APFS clone support with /bin/cp -c -p`,
    );
  }
  copyFileSync(source, dest);
  const st = statSync(source);
  chmodSync(dest, st.mode & 0o777);
  utimesSync(dest, st.atime, st.mtime);
}

export function copyPlacedFile(path: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): PlaceStatus {
  refuseSharedLink(path, 'copyPlacedFile', source, useInodes);
  cloneFile(source, path);
  chmodSync(path, 0o755);
  return 'copy';
}

export function linkPlaced(root: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): PlacedEntry[] {
  return PLACED_ENTRIES.map((rel) => {
    const path = join(root, rel);
    return { rel, path, status: linkPlacedFile(path, source, useInodes) };
  });
}

export function copyPlaced(root: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): PlacedEntry[] {
  return PLACED_ENTRIES.map((rel) => {
    const path = join(root, rel);
    return { rel, path, status: copyPlacedFile(path, source, useInodes) };
  });
}

// whether two paths are the same file by device and inode; when the host leaves inode numbers at
// 0 the identity cannot prove a link, so it reads false and a copy stays a copy
export function sameFile(a: string, b: string, useInodes: boolean = inodesAvailable()): boolean {
  try {
    const left = statSync(a);
    const right = statSync(b);
    return sameIdentity(left, right, useInodes);
  } catch {
    return false;
  }
}

export const isLinkedToBinary = (path: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): boolean => sameFile(path, source, useInodes);

// whether a hard link can be made in a folder: a scratch file in the folder linked to a second
// name there, removed at once, with the volume checked against the one built binary both sit on,
// so a test can name the copy fallback where the host refuses a link without touching the shared
// binary's own links; without inode identity the link shape reads unavailable (named fallback)
export function linkWorks(dir: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): boolean {
  if (!useInodes) return false;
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
// is refused loudly, since unlinking it during concurrent tests kills unrelated runs on macOS, and
// an entry not provably private under the inode fallback is refused too
export function replacePlaced(
  path: string,
  content: string | Buffer,
  mode = 0o755,
  source: string = NATIVE_BINARY,
  useInodes: boolean = inodesAvailable(),
): void {
  refuseSharedLink(path, 'replacePlaced', source, useInodes);
  rmSync(path, { force: true });
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content, { mode });
}

// restorePlaced: unlink the planted entry first, then relink it to the one built binary when it
// was a placed tool link, or copy the saved file back when it was an ordinary file; the entry
// must be a planted copy, never a hard link to the shared binary
export function restorePlaced(
  path: string,
  saved: string | Buffer | null,
  linked: boolean,
  source: string = NATIVE_BINARY,
  useInodes: boolean = inodesAvailable(),
): PlaceStatus {
  refuseSharedLink(path, 'restorePlaced', source, useInodes);
  rmSync(path, { force: true });
  if (linked) return linkPlacedFile(path, source, useInodes);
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
// false without touching the entry; without inode identity only one name (nlink 1) is provably
// private, and any other existing entry is refused naming the fallback
export function detachPlaced(path: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): boolean {
  if (useInodes) {
    if (!sameFile(path, source, true)) return false;
    throw new Error(
      `detachPlaced: refusing to change ${path}: it is linked to the shared binary ${source}; stage this sandbox in copy mode (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the metadata change touches a private copy`,
    );
  }
  let entry;
  try {
    entry = lstatSync(path);
  } catch {
    return false;
  }
  if (!entry.isSymbolicLink() && entry.nlink === 1) return false;
  throw new Error(
    `detachPlaced: refusing to change ${path}: it is not provably private (${INODE_FALLBACK}); stage this sandbox in copy mode (stageCopy, seed with mode copy, or fresh(snapshot, 'copy')) so the metadata change touches a private copy`,
  );
}

// the placed entries of src that are still links to the one built binary, named relative to the
// drawer: snapshot copies link these again after cpSync copies them as plain files, while a
// planted regular file at one of the paths stays its own copy. When inode numbers are unavailable
// the named fallback treats every entry as a private copy, so none is relinked and snapshot copies
// become private copies
export function linkedEntries(src: string, source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): string[] {
  if (!useInodes) return [];
  return PLACED_ENTRIES.filter((rel) => sameFile(join(src, rel), source, true));
}

export function relinkEntries(dest: string, entries: readonly string[], source: string = NATIVE_BINARY, useInodes: boolean = inodesAvailable()): PlaceStatus[] {
  return entries.map((rel) => linkPlacedFile(join(dest, rel), source, useInodes));
}
