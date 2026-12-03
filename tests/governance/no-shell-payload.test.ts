import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';
import { walk } from './walk';

// The no-shell payload census: base/.contexture is the shipped payload, and it holds no shell or
// awk program once the module library and its four tools retired into the native binary and the
// ctx _data doorway. A file is refused by its extension and by its content: a .sh, .bash, .dash,
// .ksh, .zsh, or .awk name, or a text file whose first line runs a shell or awk by its shebang.
// The binaries the build places there are not text and read clean.
const SHELL_EXT = /\.(?:sh|bash|dash|ksh|zsh|ash|awk)$/;
const SHEBANG = /^#![^\n]*\b(?:sh|bash|dash|ksh|zsh|ash|awk|gawk|mawk|busybox)\b/;

function text(path: string): string | null {
  const bytes = readFileSync(path);
  // a placed binary holds NUL bytes; no shell or awk source does
  return bytes.includes(0) ? null : bytes.toString('utf8');
}

export function census(root: string): string[] {
  const drawer = join(root, 'base/.contexture');
  return walk(drawer)
    .filter((file) => {
      if (SHELL_EXT.test(file)) return true;
      const body = text(file);
      return body !== null && SHEBANG.test(body.split('\n', 1)[0] ?? '');
    })
    .sort();
}

describe.concurrent('the no-shell payload census: base/.contexture carries no shell or awk program', () => {
  it('[the-engine-r19, store-r4] the shipped base holds no shell or awk file by extension or by shebang', () => {
    // the drawer still holds the module declarations, the laws, the storage configuration, and
    // the READMEs (the native binary's eight placed paths are skipped as build output), so the
    // walk cannot read as empty
    expect(walk(join(ROOT, 'base/.contexture')).length).toBeGreaterThan(14);
    expect(census(ROOT)).toEqual([]);
  });

  it('[the-engine-r19, store-r4] a planted shell name, two extensionless shebangs, and an awk file each read red', () => {
    const root = sandbox('no-shell-plant');
    const planted = [
      'base/.contexture/scripts/plant.sh',
      'base/.contexture/modules/plant/run',
      'base/.contexture/modules/plant/run-ash',
      'base/.contexture/laws/plant.awk',
    ];
    put(join(root, planted[0]!), '#!/bin/sh\necho x\n');
    put(join(root, planted[1]!), '#!/bin/sh\necho x\n');
    put(join(root, planted[2]!), '#!/bin/ash\necho x\n');
    put(join(root, planted[3]!), 'BEGIN { print "x" }\n');
    put(join(root, 'base/.contexture/config'), 'storage.driver: posix\n');
    expect(census(root)).toEqual(planted.map((p) => join(root, p)).sort());
  });
});
