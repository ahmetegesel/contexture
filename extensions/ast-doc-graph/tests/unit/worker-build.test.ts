import { existsSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { binary, CRATE, installableSource, stageModule } from '../support/graph';

function snapshot(root: string): string[] {
  const rows: string[] = [];
  const walk = (dir: string): void => {
    for (const name of readdirSync(dir).sort()) {
      const path = join(dir, name);
      const st = statSync(path, { bigint: true });
      rows.push(`${relative(root, path)}|${st.isDirectory() ? 'd' : 'f'}|${st.ino}|${st.mtimeNs}|${st.size}`);
      if (st.isDirectory()) walk(path);
    }
  };
  if (existsSync(root)) walk(root);
  return rows;
}

describe('the graph worker support is read-only over the shared crate target', () => {
  it('binary(), stageModule and installableSource leave rust/target untouched and place no build lock', () => {
    const target = join(CRATE, 'target');
    const before = snapshot(target);
    const bin = binary();
    const module = stageModule(sandbox('graph-read-only-stage'));
    const source = installableSource('graph-read-only-source');
    const after = snapshot(target);
    const exe = process.platform === 'win32' ? '.exe' : '';
    expect(existsSync(bin)).toBe(true);
    expect(existsSync(join(module, 'bin', `ast-doc-graph${exe}`))).toBe(true);
    expect(existsSync(join(source, 'rust', 'dist'))).toBe(true);
    expect(after).toEqual(before);
    expect(existsSync(join(target, '.ast-doc-graph-build-lock'))).toBe(false);
  });
});
