import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { FLOOR, NAMES, ROOTS, SOURCE_ROOT, scan } from './driver-environment';

// The driver-environment source census: the product sources hold neither environment name in
// code or comments, with each crate's src above its file floor; planted env_bytes and
// std::env::var_os lines, and a comment naming either value, each read red; a missing or empty
// root reads short and never green.

function planted(rel: string, line: string): { root: string; file: string } {
  const root = sandbox('driver-environment-plant');
  cpSync(join(ROOT, SOURCE_ROOT), join(root, SOURCE_ROOT), { recursive: true });
  const file = join(root, rel);
  writeFileSync(file, `${line}\n${readFileSync(file, 'utf8')}`);
  return { root, file };
}

describe('the driver-environment census: the file driver reads no environment value for its name or place', () => {
  it('reads zero sites over the real product sources, every crate src above its floor', () => {
    const r = scan(ROOT);
    expect(r.files).toEqual(r.scanned);
    expect(r.floor).toBe(FLOOR);
    expect(FLOOR).toBe(210);
    expect(r.files.length).toBeGreaterThanOrEqual(FLOOR);
    expect(r.short).toEqual([]);
    for (const entry of ROOTS) {
      const count = r.roots.find((x) => x.root === `${SOURCE_ROOT}/${entry.crate}/src`);
      expect(count, entry.crate).toBeDefined();
      expect(count!.files, entry.crate).toBeGreaterThanOrEqual(entry.floor);
      expect(count!.floor, entry.crate).toBe(entry.floor);
    }
    expect(r.hits).toEqual([]);
    expect(NAMES).toEqual(['CTX_DRIVER_NAME', 'CTX_DRIVER_PLACE']);
  });

  it('a missing or empty root reads short and never green', () => {
    const missing = sandbox('driver-environment-missing');
    const rm = scan(missing);
    expect(rm.files).toEqual([]);
    expect(rm.scanned).toEqual([]);
    expect(rm.hits).toEqual([]);
    expect(rm.short).toEqual(ROOTS.map((entry) => `${SOURCE_ROOT}/${entry.crate}/src`));
    expect(rm.files.length).toBeLessThan(rm.floor);
    const empty = sandbox('driver-environment-empty');
    for (const entry of ROOTS) {
      mkdirSync(join(empty, `${SOURCE_ROOT}/${entry.crate}/src`), { recursive: true });
    }
    const re = scan(empty);
    expect(re.files).toEqual([]);
    expect(re.hits).toEqual([]);
    expect(re.short).toEqual(rm.short);
  });

  it.each([
    ['env_bytes name read', 'base/crates/storage/src/posix/mod.rs', 'let _ = env_bytes("CTX_DRIVER_NAME");', 'CTX_DRIVER_NAME'],
    ['std::env::var_os place read', 'base/crates/ctx-loop/src/store.rs', 'let _ = std::env::var_os("CTX_DRIVER_PLACE");', 'CTX_DRIVER_PLACE'],
  ] as const)('a planted %s reads red, with the floor still met', (_label, rel, line, name) => {
    const { root } = planted(rel, line);
    const r = scan(root);
    expect(r.short).toEqual([]);
    expect(r.hits).toHaveLength(1);
    expect(r.hits[0]).toEqual({ file: rel, at: 1, name, text: line });
  });

  it('a comment naming either environment value reads red too', () => {
    const line = '// the driver reads CTX_DRIVER_PLACE from its caller';
    const { root } = planted('base/crates/storage/src/lib.rs', line);
    const r = scan(root);
    expect(r.short).toEqual([]);
    expect(r.hits).toHaveLength(1);
    expect(r.hits[0]).toEqual({
      file: 'base/crates/storage/src/lib.rs',
      at: 1,
      name: 'CTX_DRIVER_PLACE',
      text: line,
    });
  });
});
