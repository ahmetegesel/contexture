import { createHash } from 'node:crypto';
import { closeSync, copyFileSync, fstatSync, linkSync, lstatSync, openSync, readFileSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { NATIVE_BINARY } from '../support/native';
import {
  cloneFile,
  detachPlaced,
  INODE_FALLBACK,
  linkPlacedFile,
  linkWorks,
  linkedEntries,
  PLACED_ENTRIES,
  replacePlaced,
  restorePlaced,
  sameFile,
} from '../support/placed';
import { sandbox } from '../support/sandbox';
import { fresh, seed, seedSteps } from '../support/snapshot';
import { stage, stageCopy } from '../support/stage';

const sha256 = (path: string): string => createHash('sha256').update(readFileSync(path)).digest('hex');

// the explicit link source for link-mode cases: a scratch copy of the built binary, never a hard
// link to NATIVE_BINARY, so no test in a default run creates, renames, or unlinks a target link
function scratchSource(label: string): string {
  const sb = sandbox(label);
  const path = join(sb, 'ctx-link-source');
  copyFileSync(NATIVE_BINARY, path);
  return path;
}

function expectLinkedOrFallback(sb: string, rel: string, canLink: boolean, source: string): void {
  const path = join(sb, rel);
  const st = lstatSync(path);
  expect(st.isFile(), `${rel} is a regular file`).toBe(true);
  expect(st.isSymbolicLink(), `${rel} is not a symlink`).toBe(false);
  if (canLink) {
    expect(sameFile(path, source), `${rel} is a hard link to the link source`).toBe(true);
  } else {
    expect(sameFile(path, source), `${rel} is the named copy fallback`).toBe(false);
    expect(readFileSync(path).equals(readFileSync(source)), `${rel} has the binary's bytes`).toBe(true);
  }
}

function expectCopy(sb: string, rel: string): void {
  const path = join(sb, rel);
  const st = lstatSync(path);
  expect(st.isFile(), `${rel} is a regular file`).toBe(true);
  expect(st.isSymbolicLink(), `${rel} is not a symlink`).toBe(false);
  expect(sameFile(path, NATIVE_BINARY), `${rel} is a private copy, not a link to the shared binary`).toBe(false);
  expect(readFileSync(path).equals(readFileSync(NATIVE_BINARY)), `${rel} has the binary's bytes`).toBe(true);
}

describe('placed tools: scratch-source hard links, planting unlinked first, snapshot links kept', () => {
  it('[testing-r13] a staged sandbox holds the seven placed entries as regular files linked to the explicit link source, or named fallback copies', () => {
    const source = scratchSource('placed-links-stage-src');
    const sb = stage('posix', 'placed-links-stage', 'link', source);
    const canLink = linkWorks(join(sb, '.contexture', 'tmp'), source);
    expect(PLACED_ENTRIES).toHaveLength(7);
    for (const rel of PLACED_ENTRIES) expectLinkedOrFallback(sb, rel, canLink, source);
  });

  it('[testing-r13] a copy-mode staged sandbox holds the seven placed entries as plain private copies', () => {
    const sb = stageCopy('posix', 'placed-links-copy');
    expect(PLACED_ENTRIES).toHaveLength(7);
    for (const rel of PLACED_ENTRIES) expectCopy(sb, rel);
  });

  it('[testing-r2] replacePlaced unlinks a copy-mode placed entry first: the shared binary is unchanged while the entry gets a new inode and its planted content', () => {
    const sb = stageCopy('posix', 'placed-links-replace');
    const rel = PLACED_ENTRIES[0]!;
    const path = join(sb, rel);
    const beforeSha = sha256(NATIVE_BINARY);
    const beforeBytes = readFileSync(NATIVE_BINARY);
    const saved = readFileSync(path);
    // pin the old file open across the replace so its inode stays allocated, since Linux may
    // reuse a just-freed inode for the new entry
    const pinned = openSync(path, 'r');
    try {
      const beforeIno = fstatSync(pinned).ino;
      replacePlaced(path, '#!/bin/sh\nexit 0\n');
      expect(sha256(NATIVE_BINARY)).toBe(beforeSha);
      expect(readFileSync(NATIVE_BINARY).equals(beforeBytes)).toBe(true);
      expect(readFileSync(path, 'utf8')).toBe('#!/bin/sh\nexit 0\n');
      expect(statSync(path).ino).not.toBe(beforeIno);
      expect(sameFile(path, NATIVE_BINARY)).toBe(false);
      expect(restorePlaced(path, saved, false)).toBe('copy');
      expect(readFileSync(path).equals(beforeBytes)).toBe(true);
      expect(sameFile(path, NATIVE_BINARY)).toBe(false);
      expect(sha256(NATIVE_BINARY)).toBe(beforeSha);
    } finally {
      closeSync(pinned);
    }
  });

  it('[testing-r2] replacePlaced, restorePlaced, and detachPlaced refuse a hard link to the link source and leave the link and the source untouched', () => {
    const source = scratchSource('placed-links-guard-src');
    const sb = stage('posix', 'placed-links-guard', 'link', source);
    const canLink = linkWorks(join(sb, '.contexture', 'tmp'), source);
    if (!canLink) {
      for (const rel of PLACED_ENTRIES) expectCopy(sb, rel);
      return;
    }
    const path = join(sb, PLACED_ENTRIES[0]!);
    expect(sameFile(path, source)).toBe(true);
    const beforeSha = sha256(source);
    const beforeIno = statSync(path).ino;
    expect(() => replacePlaced(path, '#!/bin/sh\nexit 0\n', undefined, source)).toThrow(/hard link to the shared binary/);
    expect(() => restorePlaced(path, null, true, source)).toThrow(/hard link to the shared binary/);
    expect(() => detachPlaced(path, source)).toThrow(/linked to the shared binary/);
    expect(sameFile(path, source)).toBe(true);
    expect(statSync(path).ino).toBe(beforeIno);
    expect(readFileSync(path).equals(readFileSync(source))).toBe(true);
    expect(sha256(source)).toBe(beforeSha);
  });

  it('[testing-r13] a fresh clone of a link-mode snapshot keeps the seven placed links to the link source, and fresh(snapshot, copy) gives private copies', () => {
    const source = scratchSource('placed-links-snap-src');
    const snap = stage('posix', 'placed-links-snap', 'link', source);
    const copy = fresh(snap, 'link', source);
    const canLink = linkWorks(join(copy, '.contexture', 'tmp'), source);
    for (const rel of PLACED_ENTRIES) expectLinkedOrFallback(copy, rel, canLink, source);
    const privateCopy = fresh(snap, 'copy', source);
    for (const rel of PLACED_ENTRIES) expectCopy(privateCopy, rel);
  });

  it('[testing-r13] a fresh snapshot clone of a copy-mode seed keeps copies and a planted regular file independent', async () => {
    const plantedRel = PLACED_ENTRIES[0]!;
    const plantedText = '#!/bin/sh\necho planted\n';
    const snap = await seed(async (sb) => {
      replacePlaced(join(sb, plantedRel), plantedText);
    }, 'posix', 'placed-links-seed', 'copy');
    expect(readFileSync(join(snap, plantedRel), 'utf8')).toBe(plantedText);
    const copy = fresh(snap);
    for (const rel of PLACED_ENTRIES) {
      if (rel === plantedRel) continue;
      expectCopy(copy, rel);
    }
    const plantedCopy = join(copy, plantedRel);
    expect(readFileSync(plantedCopy, 'utf8')).toBe(plantedText);
    expect(sameFile(plantedCopy, NATIVE_BINARY)).toBe(false);
    expect(statSync(plantedCopy).ino).not.toBe(statSync(join(snap, plantedRel)).ino);
    const beforeSha = sha256(NATIVE_BINARY);
    writeFileSync(plantedCopy, 'changed in the copy\n');
    expect(readFileSync(join(snap, plantedRel), 'utf8')).toBe(plantedText);
    expect(sha256(NATIVE_BINARY)).toBe(beforeSha);
  });

  it('[testing-r13] seedSteps copies preserve the placed links to the explicit link source', async () => {
    const source = scratchSource('placed-links-steps-src');
    const step = seedSteps('placed-links-steps', [
      { name: 'one', build: async () => undefined },
      { name: 'two', build: async () => undefined },
    ], 'posix', 'link', source);
    const sb = await step('two');
    const canLink = linkWorks(join(sb, '.contexture', 'tmp'), source);
    for (const rel of PLACED_ENTRIES) expectLinkedOrFallback(sb, rel, canLink, source);
  });

  it('[testing-r2] detachPlaced on a copy-mode entry changes nothing: utimes on that entry leaves the shared binary mtime unchanged', () => {
    const sb = stageCopy('posix', 'placed-links-detach');
    const path = join(sb, PLACED_ENTRIES[2]!);
    expect(detachPlaced(path)).toBe(false);
    expect(sameFile(path, NATIVE_BINARY)).toBe(false);
    const beforeMtime = statSync(NATIVE_BINARY).mtimeMs;
    const future = new Date('2030-01-01T00:00:00Z');
    utimesSync(path, future, future);
    expect(statSync(NATIVE_BINARY).mtimeMs).toBe(beforeMtime);
    expect(statSync(path).mtimeMs).toBe(future.getTime());
    expect(readFileSync(path).equals(readFileSync(NATIVE_BINARY))).toBe(true);
  });

  it('[testing-r2] the scratch-copy null check: a raw write through a scratch hard link changes the scratch copy, while replacePlaced on a scratch link leaves it unchanged', () => {
    const binarySha = sha256(NATIVE_BINARY);
    const sb = sandbox('placed-links-scratch');
    const shared = join(sb, 'shared-ctx');
    copyFileSync(NATIVE_BINARY, shared);
    const rawLink = join(sb, 'raw-link');
    linkSync(shared, rawLink);
    const rawSha = sha256(shared);
    writeFileSync(rawLink, 'raw direct write through a hard link\n');
    expect(sha256(shared)).not.toBe(rawSha);

    const sharedTwo = join(sb, 'shared-ctx-two');
    copyFileSync(NATIVE_BINARY, sharedTwo);
    const replacedLink = join(sb, 'replaced-link');
    linkSync(sharedTwo, replacedLink);
    const keptSha = sha256(sharedTwo);
    replacePlaced(replacedLink, 'planted\n');
    expect(sha256(sharedTwo)).toBe(keptSha);
    expect(readFileSync(replacedLink, 'utf8')).toBe('planted\n');
    expect(sameFile(replacedLink, sharedTwo)).toBe(false);
    expect(sha256(NATIVE_BINARY)).toBe(binarySha);
  });

  it('[testing-r13] without inode identity the named fallback copies instead of linking, relinks none, and refuses an entry not provably private', () => {
    const source = scratchSource('placed-links-ino-src');
    const sb = sandbox('placed-links-ino');
    const fallback = join(sb, 'fallback-entry');
    expect(linkPlacedFile(fallback, source, false)).toBe('copy');
    expect(readFileSync(fallback).equals(readFileSync(source))).toBe(true);
    expect(linkWorks(join(sb, '.contexture', 'tmp'), source, false)).toBe(false);
    expect(sameFile(fallback, fallback, false)).toBe(false);

    const linkedSb = stage('posix', 'placed-links-ino-stage', 'link', source);
    expect(linkedEntries(linkedSb, source, false)).toEqual([]);

    const shared = join(sb, 'ino-shared');
    writeFileSync(shared, 'shared content\n');
    const linked = join(sb, 'ino-linked');
    linkSync(shared, linked);
    expect(() => replacePlaced(linked, 'planted\n', undefined, shared, false)).toThrow(new RegExp(INODE_FALLBACK));
    expect(() => detachPlaced(linked, shared, false)).toThrow(new RegExp(INODE_FALLBACK));
    expect(statSync(linked).nlink).toBe(2);

    const privateFile = join(sb, 'ino-private');
    writeFileSync(privateFile, 'private content\n');
    replacePlaced(privateFile, 'planted private\n', undefined, source, false);
    expect(readFileSync(privateFile, 'utf8')).toBe('planted private\n');
    expect(detachPlaced(privateFile, source, false)).toBe(false);
  });

  it.skipIf(process.platform !== 'darwin')('[testing-r13] darwin cloneFile refuses a failed APFS clone instead of a silent full-copy fallback (needs darwin APFS)', () => {
    const sb = sandbox('placed-links-clone');
    const cloned = join(sb, 'cloned-ctx');
    cloneFile(NATIVE_BINARY, cloned);
    expect(readFileSync(cloned).equals(readFileSync(NATIVE_BINARY))).toBe(true);
    expect(sameFile(cloned, NATIVE_BINARY)).toBe(false);
    const dest = join(sb, 'clone-failure-dest');
    expect(() => cloneFile(join(sb, 'absent-source'), dest)).toThrow(/APFS clone failed.*silent full-copy fallback/);
  });
});
