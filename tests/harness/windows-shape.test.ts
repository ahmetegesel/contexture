import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import config from '../vitest.config.mjs';
import { windowsTreeKill } from '../support/exec';
import { hostCommand, CTX_FILE, DEFAULT_BINARY, exeName, NATIVE_REL, PLACED, placedName } from '../support/native';
import { NATIVE_CORE_PROJECTS, windowsSelection } from '../support/projects';
import { ROOT } from '../support/root';

// the Windows shapes are pure: this host cannot run taskkill or a PE binary, so the cases pin
// the exact command and every name the Windows run will use, and the same functions build the
// unix side, which the suite's ordinary runs already prove byte for byte.
type Project = { test?: { name?: string } };
const declared = ((config.test?.projects ?? []) as Project[]).map((p) => p.test?.name ?? '');
const scripts = (): Record<string, string> => JSON.parse(readFileSync(join(ROOT, 'tests/package.json'), 'utf8')).scripts;

describe('the Windows shapes, pinned on this host', () => {
  it('the tree kill is taskkill over the pid, the whole tree, forced', () => {
    expect(windowsTreeKill(4242)).toEqual({ command: 'taskkill', args: ['/PID', '4242', '/T', '/F'] });
  });

  it('[host/exe-names] a placed path carries .exe on Windows and its bare name on unix', () => {
    expect(exeName('ctx', 'win32')).toBe('ctx.exe');
    expect(exeName('ctx.exe', 'win32')).toBe('ctx.exe');
    expect(exeName('ctx', 'darwin')).toBe('ctx');
    expect(exeName('store-data', 'linux')).toBe('store-data');
    expect(placedName(NATIVE_REL, true)).toBe(`${NATIVE_REL}.exe`);
    expect(placedName(NATIVE_REL, false)).toBe(NATIVE_REL);
    for (const p of PLACED) {
      expect(placedName(p, true)).toBe(`${p}.exe`);
      expect(placedName(p, false)).toBe(p);
    }
    // this host keeps the names the suite has always spawned, and the built default binary
    // follows the same rule its placed copies do (the suite's binary is the default unless the
    // support code's value names another build)
    expect(CTX_FILE).toBe(exeName('ctx'));
    expect(DEFAULT_BINARY).toBe(join(ROOT, 'target', 'release', CTX_FILE));
  });

  it('the one spawn doorway names a placed tool with .exe on Windows and leaves unix and other programs alone', () => {
    const resolver = '/w/.contexture/storage/scripts/driver-resolver';
    expect(hostCommand(resolver, 'win32')).toBe(`${resolver}.exe`);
    expect(hostCommand('.contexture/storage/scripts/driver-resolver', 'win32')).toBe('.contexture/storage/scripts/driver-resolver.exe');
    expect(hostCommand('base/.contexture/ctx', 'win32')).toBe('base/.contexture/ctx.exe');
    expect(hostCommand(resolver.replace(/\//g, '\\'), 'win32')).toBe(`${resolver.replace(/\//g, '\\')}.exe`);
    expect(hostCommand('/w/base/.contexture/ctx', 'win32')).toBe('/w/base/.contexture/ctx.exe');
    expect(hostCommand('/w/.contexture/extensions/storage/drivers/fixture/driver', 'win32')).toBe('/w/.contexture/extensions/storage/drivers/fixture/driver');
    expect(hostCommand('/w/.contexture/storage/scripts/driver-resolver.exe', 'win32')).toBe('/w/.contexture/storage/scripts/driver-resolver.exe');
    expect(hostCommand(resolver, 'darwin')).toBe(resolver);
    expect(hostCommand('taskkill', 'win32')).toBe('taskkill');
  });

  it('the Windows project selection is the native core, never an extension project', () => {
    expect(windowsSelection(declared).sort()).toEqual([...NATIVE_CORE_PROJECTS].sort());
    expect(declared.filter((p) => !NATIVE_CORE_PROJECTS.includes(p)).sort()).toEqual(['ast-doc-graph', 'docs-discipline', 'toolchain-filters']);
    const selected = [...(scripts()['test:windows'] ?? '').matchAll(/--project (\S+)/g)].map((m) => m[1]);
    expect(selected).toEqual([...NATIVE_CORE_PROJECTS]);
  });
});
