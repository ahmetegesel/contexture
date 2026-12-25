import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { MODULE, PLUGIN } from '../support/corpus';

const TRIPLES = [
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'x86_64-unknown-linux-musl',
  'aarch64-unknown-linux-musl',
  'x86_64-pc-windows-msvc',
  'aarch64-pc-windows-msvc',
];

describe('the docs-discipline package shape', () => {
  it('[plugins-r1] mirrors the extension root: the module and its rhythms, no shared templates part, and no corpus seed at the package root', () => {
    expect(readdirSync(join(PLUGIN, '.contexture/extensions')).sort()).toEqual(['modules', 'rhythms']);
    expect(existsSync(join(PLUGIN, '.contexture/extensions/templates'))).toBe(false);
    expect(readdirSync(join(PLUGIN, 'docs'))).toEqual(['work.md']);
  });

  it('[plugins-r1, plugins-r2] carries the grammar asset inside the module scripts', () => {
    expect(existsSync(join(MODULE, 'scripts/doc.grammar'))).toBe(true);
  });

  it('[modules-r11, plugins-r2] declares the six binary lines for the one docs program, the installed path inside the module and the file outside the extension tree', () => {
    const manifest = readFileSync(join(PLUGIN, 'manifest'), 'utf8');
    const binaries = [...manifest.matchAll(/^# binary: (\S+) (\S+) (\S+)$/gm)].map((m) => [m[1], m[2], m[3]]);
    expect(binaries).toEqual(
      TRIPLES.map((triple) => [
        'modules/docs/bin/docs',
        triple,
        `rust/dist/${triple}/docs${triple.endsWith('pc-windows-msvc') ? '.exe' : ''}`,
      ]),
    );
    expect(manifest).not.toMatch(/^# needs: (sh|awk)\b/m);
    expect(manifest).not.toMatch(/^# probe:/m);
  });

  it('[modules-r11, modules-r13] declares the eighteen verbs, the five hook lines, and data format 2 at version 1.16.0, every one at bin/docs', () => {
    const manifest = readFileSync(join(MODULE, 'module'), 'utf8');
    const commands = [...manifest.matchAll(/^# command: (\S+) (\S+)(?: (.*))?$/gm)];
    expect(commands.map((m) => m[1])).toEqual(['audit', 'check', 'entry', 'gate', 'get', 'header', 'ids', 'new', 'nudge', 'pitfall', 'query', 'read', 'remove', 'replace', 'rule', 'search', 'section', 'write']);
    for (const [, verb, program, arg] of commands) {
      expect(program).toBe('bin/docs');
      expect(arg).toBe(verb);
      expect(existsSync(join(MODULE, 'help', verb!))).toBe(true);
    }
    const hooks = [...manifest.matchAll(/^# hook: (\S+) (\S+) (.+)$/gm)].map((m) => [m[1], m[2], m[3]]);
    expect(hooks).toEqual([
      ['scope-in-hand', 'bin/docs', 'lifecycle scope-in-hand'],
      ['load-end', 'bin/docs', 'lifecycle load-end'],
      ['install', 'bin/docs', 'lifecycle install'],
      ['uninstall', 'bin/docs', 'lifecycle uninstall'],
      ['upgrade', 'bin/docs', 'lifecycle upgrade'],
    ]);
    expect(manifest).toContain('# version: 1.16.0');
    expect(manifest).toContain('# data-format: 2');
    expect(existsSync(join(MODULE, 'declarations/doc'))).toBe(true);
    expect(readdirSync(join(MODULE, 'declarations')).length).toBe(25);
  });

  it('[plugins-r2, modules-r13] ships no shell or awk program: the scripts folder is the grammar asset alone and the hook and lifecycle files are gone', () => {
    expect(readdirSync(join(MODULE, 'scripts'))).toEqual(['doc.grammar']);
    expect(existsSync(join(MODULE, 'hooks'))).toBe(false);
    expect(existsSync(join(MODULE, 'install'))).toBe(false);
    expect(existsSync(join(MODULE, 'uninstall'))).toBe(false);
    expect(existsSync(join(PLUGIN, 'hooks/probe'))).toBe(false);
  });
});
