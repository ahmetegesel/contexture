import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import config from '../vitest.config.mjs';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';
import { text, walk } from './walk';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const UNIT = join(ROOT, 'base/.contexture/modules/unit');
const UNIT_HEAD = join(ROOT, 'base/crates/engine/src/builtin_data/unit');
const UNIT_VERBS_SRC = join(ROOT, 'base/crates/engine/src/unit_verbs');
const UNIT_VERBS = join(ROOT, 'tests/unit-verbs');
const HOOKS = join(ROOT, 'tests/hooks');

// a builtin's private program is placed as the ctx binary itself once the module is native, so a
// script is a text file: a file holding a NUL byte in its head is the binary, not a verb
const isText = (f: string): boolean => !readFileSync(f).subarray(0, 4096).includes(0);

const scripts = (): string[] =>
  readdirSync(join(UNIT, 'scripts'))
    .filter((n) => !n.startsWith('.'))
    .sort()
    .map((n) => join(UNIT, 'scripts', n))
    .filter(isText);

// a module's declared commands: the manifest lines alone, never a script header
export function declaredCommands(module: string): string[] {
  const file = join(module, 'module');
  return existsSync(file) ? [...readFileSync(file, 'utf8').matchAll(/^# command: (\S+)/gm)].map((m) => m[1]!) : [];
}

// a module's declared hook points: the manifest lines alone, never a script header
export function declaredHookPoints(module: string): string[] {
  const file = join(module, 'module');
  return existsSync(file) ? [...readFileSync(file, 'utf8').matchAll(/^# hook: (\S+)/gm)].map((m) => m[1]!) : [];
}

// the builtin table's head files are a builtin's verb list once its verbs run in process: the
// binary carries each verb's help, so a script never adds one
function shippedVerbs(): string[] {
  const native = readdirSync(UNIT_HEAD)
    .filter((n) => n !== 'module')
    .sort();
  return [...new Set([...native, ...declaredCommands(UNIT)])].sort();
}

function declaredVerbs(): string[] {
  const line = text(join(UNIT_VERBS, 'verb-surface.test.ts')).match(/^export const DECLARED = \[(.*)\];$/m)?.[1] ?? '';
  return line.split(',').map((v) => v.trim().replace(/'/g, '')).filter(Boolean);
}

function derivedPoints(): string[] {
  const points = new Set<string>();
  for (const f of scripts()) {
    for (const m of text(f).matchAll(/fire_hooks\("([a-z-]*)"/g)) points.add(m[1]);
    for (const m of text(f).matchAll(/vb_hook ([a-z-]*)/g)) points.add(m[1]);
  }
  for (const f of walk(UNIT_VERBS_SRC)) {
    // a formatted call may put its arguments on their own lines: the point name is what counts
    for (const m of text(f).matchAll(/point\(\s*root,\s*b"([a-z-]+)"/g)) points.add(m[1]!);
    for (const m of text(f).matchAll(/"((?:load-pre|load-post|load-end|refresh))(?:[^"]*)"/g)) points.add(m[1]!);
  }
  return [...points].sort();
}

type Project = { test?: { name?: string; root?: string; include?: string[] } };

function testFiles(root: string, include: readonly string[]): string[] {
  return include.flatMap((glob) => walk(join(root, glob.slice(0, glob.indexOf('/**')))).filter((f) => f.endsWith('.test.ts')));
}

describe.concurrent('presence: every shipped surface has its tests', () => {
  it('every shipped unit verb is declared in the unit-verbs verb surface test', () => {
    expect(declaredVerbs()).toEqual(shippedVerbs());
    expect(shippedVerbs().length).toBeGreaterThan(15);
  });

  it('each shipped unit verb is called by a unit-verbs test beside the verb surface', () => {
    const bodies = readdirSync(UNIT_VERBS)
      .filter((n) => n.endsWith('.test.ts') && n !== 'verb-surface.test.ts')
      .map((n) => text(join(UNIT_VERBS, n)));
    expect(shippedVerbs().filter((v) => !bodies.some((b) => b.includes(`'${v}'`)))).toEqual([]);
  });

  it('[modules-r5] the derived hook points are the shipped seven', () => {
    expect(derivedPoints()).toEqual(['close', 'load-end', 'load-post', 'load-pre', 'refresh', 'stamp', 'task-landing']);
  });

  it('every hook point has a case in the hooks project and a fixture manifest line', () => {
    const cases = text(join(HOOKS, 'around-verbs.test.ts'));
    const manifests = walk(join(HOOKS, 'fixtures')).filter((f) => f.endsWith('/module')).map(text).join('\n');
    expect(derivedPoints().filter((p) => !cases.includes(p))).toEqual([]);
    expect(derivedPoints().filter((p) => !new RegExp(`^# hook: ${p}( |$)`, 'm').test(manifests))).toEqual([]);
  });

  it('a planted header declares nothing and a planted manifest line counts', () => {
    const dir = sandbox('presence-manifest');
    put(join(dir, 'module'), '# summary: a census plant\n');
    put(join(dir, 'scripts/real'), '#!/bin/sh\n# summary: a stray header verb\nprintf real\\n\n', 0o755);
    put(join(dir, 'hooks/10-point'), '#!/bin/sh\n# ctx-hook: stamp\nprintf point\\n\n', 0o755);
    expect([declaredCommands(dir), declaredHookPoints(dir)]).toEqual([[], []]);
    put(join(dir, 'module'), '# summary: a census plant\n# command: real scripts/real\n# hook: stamp hooks/10-point\n');
    expect([declaredCommands(dir), declaredHookPoints(dir)]).toEqual([['real'], ['stamp']]);
  });

  it('every declared vitest project holds at least one test file', () => {
    const projects = (config.test?.projects ?? []) as Project[];
    expect(projects.length).toBeGreaterThan(10);
    const empty = projects.filter((p) => testFiles(p.test?.root ?? join(ROOT, 'tests'), p.test?.include ?? []).length === 0).map((p) => p.test?.name);
    expect(empty).toEqual([]);
  });

  it('the project file count reads an empty project as empty', () => {
    const dir = sandbox('presence');
    put(join(dir, 'area/helper.ts'), '');
    expect(testFiles(dir, ['area/**/*.test.ts'])).toEqual([]);
    put(join(dir, 'area/deep/one.test.ts'), '');
    expect(testFiles(dir, ['area/**/*.test.ts'])).toHaveLength(1);
  });
});
