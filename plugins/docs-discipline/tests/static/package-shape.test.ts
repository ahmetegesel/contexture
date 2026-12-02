import { accessSync, constants, existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { MODULE, PLUGIN } from '../support/corpus';

describe('the docs-discipline package shape', () => {
  it('[plugins-r1] mirrors the extension root: the module and its rhythms, no shared templates part, and no corpus seed at the package root', () => {
    expect(readdirSync(join(PLUGIN, '.contexture/extensions')).sort()).toEqual(['modules', 'rhythms']);
    expect(existsSync(join(PLUGIN, '.contexture/extensions/templates'))).toBe(false);
    expect(readdirSync(join(PLUGIN, 'docs'))).toEqual(['work.md']);
  });

  it('[plugins-r1, plugins-r2] carries the grammar asset inside the module scripts', () => {
    expect(existsSync(join(MODULE, 'scripts/doc.grammar'))).toBe(true);
  });

  it('[plugins-r2, modules-r13] ships the uninstall part hook and the install part hook, the root move guard, executable', () => {
    for (const hook of ['uninstall', 'install']) expect(() => accessSync(join(MODULE, hook), constants.X_OK)).not.toThrow();
  });

  it.each(['task-landing', 'load-end'])('[plugins-r2, modules-r5] ships the %s handler executable', (hook) => {
    expect(() => accessSync(join(MODULE, 'hooks', hook), constants.X_OK)).not.toThrow();
  });

  it('[modules-r11, modules-r13] declares every verb, both point hooks, and both lifecycle lines in the manifest', () => {
    const manifest = readFileSync(join(MODULE, 'module'), 'utf8');
    const commands = [...manifest.matchAll(/^# command: (\S+) /gm)].map((m) => m[1]);
    expect(commands).toEqual(['audit', 'check', 'entry', 'gate', 'get', 'header', 'ids', 'new', 'nudge', 'pitfall', 'query', 'read', 'remove', 'replace', 'rule', 'search', 'section', 'write']);
    for (const v of commands) expect(existsSync(join(MODULE, 'help', v))).toBe(true);
    const hooks = [...manifest.matchAll(/^# hook: (\S+) /gm)].map((m) => m[1]);
    expect(hooks).toEqual(['task-landing', 'load-end', 'install', 'uninstall']);
    for (const f of readdirSync(join(MODULE, 'scripts'))) {
      expect(readFileSync(join(MODULE, 'scripts', f), 'utf8')).not.toMatch(/^# (summary|usage|help|help-from|subcommand):/m);
    }
    for (const hook of ['task-landing', 'load-end']) {
      expect(readFileSync(join(MODULE, 'hooks', hook), 'utf8')).not.toMatch(/^# ctx-hook:/m);
    }
  });
});
