import { existsSync, readdirSync, statSync } from 'node:fs';
import { cp } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { copyExtensionTree, extensionCopyFilter, placeHostBinary } from '@support/extension-copy';
import { addModule, HOST_TRIPLE, PLUGIN, placeDist } from '../support/corpus';

const stats = (path: string) => statSync(path, { bigint: true });

describe('the shared docs dist is placed once by global setup and read-only in workers', () => {
  it('[docs-module-r15] repeated placeDist and addModule calls leave the shared dist inode and mtime unchanged with no temp entry', () => {
    const dist = placeDist();
    const folder = dirname(dist);
    const before = stats(dist);
    expect(placeDist()).toBe(dist);
    placeDist();
    addModule(sandbox('place-dist-module-a'));
    addModule(sandbox('place-dist-module-b'));
    const after = stats(dist);
    expect(after.ino).toBe(before.ino);
    expect(after.mtimeNs).toBe(before.mtimeNs);
    expect(readdirSync(folder).filter((name) => name.includes('.tmp-'))).toEqual([]);
  });

  it('[docs-module-r15] concurrent placeDist and addModule calls beside extension tree copies leave the shared dist unchanged and copy cleanly', async () => {
    const dist = placeDist();
    const folder = dirname(dist);
    const before = stats(dist);
    const copies: Promise<void>[] = [];
    for (let i = 0; i < 4; i += 1) {
      const pkg = join(sandbox(`place-dist-copy-${i}`), 'docs-discipline');
      copies.push(
        (async () => {
          await cp(PLUGIN, pkg, { recursive: true, filter: extensionCopyFilter(PLUGIN, (src) => src !== join(PLUGIN, 'tests')) });
          placeHostBinary(PLUGIN, pkg);
        })(),
      );
      copyExtensionTree(PLUGIN, join(sandbox(`place-dist-sync-copy-${i}`), 'docs-discipline'), (src) => src !== join(PLUGIN, 'tests'));
    }
    const calls = (async () => {
      for (let i = 0; i < 8; i += 1) {
        placeDist();
        addModule(sandbox(`place-dist-concurrent-${i}`));
      }
    })();
    await Promise.all([...copies, calls]);
    const after = stats(dist);
    expect(after.ino).toBe(before.ino);
    expect(after.mtimeNs).toBe(before.mtimeNs);
    expect(readdirSync(folder).filter((name) => name.includes('.tmp-'))).toEqual([]);
  });

  it('[docs-module-r15] extension tree copies skip rust/target and rust/dist and carry only the placed host binary', () => {
    const filter = extensionCopyFilter(PLUGIN);
    expect(filter(join(PLUGIN, 'rust', 'target'))).toBe(false);
    expect(filter(join(PLUGIN, 'rust', 'target', 'release', 'docs'))).toBe(false);
    expect(filter(join(PLUGIN, 'rust', 'dist'))).toBe(false);
    expect(filter(join(PLUGIN, 'rust', 'dist', HOST_TRIPLE, 'docs'))).toBe(false);
    expect(filter(join(PLUGIN, 'manifest'))).toBe(true);
    const pkg = join(sandbox('place-dist-filter'), 'docs-discipline');
    copyExtensionTree(PLUGIN, pkg, (src) => src !== join(PLUGIN, 'tests'));
    expect(existsSync(join(pkg, 'rust', 'target'))).toBe(false);
    expect(existsSync(join(pkg, 'rust', 'dist'))).toBe(false);
    placeHostBinary(PLUGIN, pkg);
    expect(readdirSync(join(pkg, 'rust', 'dist'))).toEqual([HOST_TRIPLE]);
  });
});
