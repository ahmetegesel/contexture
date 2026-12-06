import { accessSync, constants, existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { placedName } from '../support/native';
import { stage } from '../support/stage';

const bare = (): string => stage('posix', 'bare');
const runnable = (path: string): boolean => {
  try {
    // Windows carries no POSIX execute bit: existence is the runnable answer there, and the
    // placed entry's .exe name is the one the host starts
    accessSync(path, process.platform === 'win32' ? constants.F_OK : constants.X_OK);
    return true;
  } catch {
    return false;
  }
};
const modules = (help: string): string[] => {
  const at = help.indexOf('\nmodules:\n');
  return at < 0 ? [] : [...help.slice(at).matchAll(/^ {2}([a-z][a-z0-9-]*) /gm)].map((m) => m[1] ?? '');
};

describe.concurrent('the bare base: the no-plugin boot and help surface', () => {
  it('the stage carries no rhythms, docs, or plugins folder, and the storage core sits in it', () => {
    const sb = bare();
    for (const absent of ['.contexture/rhythms', 'docs', 'extensions']) expect(existsSync(join(sb, absent)), absent).toBe(false);
    expect(runnable(join(sb, placedName('.contexture/storage/scripts/driver-resolver')))).toBe(true);
    expect(existsSync(join(sb, '.contexture/storage/scripts/library'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/storage/scripts/store-fields.awk'))).toBe(false);
    expect(runnable(join(sb, placedName('.contexture/storage/drivers/posix/driver')))).toBe(true);
  });

  it('[the-engine-r1, modules-r14] help lists lane, rhythm, store, and unit from the workspace modules root, and never the storage core', async () => {
    const sb = bare();
    const help = await ctx(sb, 'help');
    expect(help.code).toBe(0);
    expect(modules(help.stdout)).toEqual(['lane', 'rhythm', 'store', 'unit']);
    const all = await ctx(sb, 'help', '--all');
    expect(all.code).toBe(0);
    expect(all.stdout).toContain('module unit:');
    expect(all.stdout).toContain('module lane:');
    expect(all.stdout).toContain('module rhythm:');
    expect(all.stdout).toContain('module store:');
    expect(all.stdout).not.toContain('module storage:');
  });

  it('[the-engine-r1, the-engine-r4] the lane module dispatches from the workspace modules root', async () => {
    const r = await ctx(bare(), 'lane', 'help');
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('create');
  });

  it('[the-engine-r1, modules-r14] the stage carries no extension root and lists no extension module', async () => {
    const sb = bare();
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
    const r = await ctx(sb, 'help');
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('');
    expect(modules(r.stdout)).toEqual(['lane', 'rhythm', 'store', 'unit']);
  });

  it('[the-engine-r5] ctx run answers its help, and docs and ast-doc-graph are unknown without their plugins', async () => {
    const sb = bare();
    expect((await ctx(sb, 'run', '--help')).code).toBe(0);
    for (const name of ['docs', 'ast-doc-graph']) {
      const r = await ctx(sb, name, 'help');
      expect(r.code, name).toBe(1);
      expect(r.stderr).toBe(`ctx: unknown command: ${name}\n`);
    }
  });

  it('an empty drawer reads no units yet', async () => {
    const r = await ctx(bare(), 'unit', 'list');
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('no units yet');
  });
});

const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>\n";
const AUTHORING = "authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose\n";

describe.concurrent('the bare base: the rhythm list without own or installed rhythms (BG1)', () => {
  it('[modules-r20] both rhythm roots absent print the builtin authoring line and the select line rc0 with no stderr', async () => {
    const r = await ctx(bare(), 'rhythm', 'list');
    expect({ code: r.code, stdout: r.stdout, stderr: r.stderr }).toEqual({ code: 0, stdout: `${AUTHORING}${SELECT}`, stderr: '' });
  });

  it('[modules-r20] empty rhythm roots print the same', async () => {
    const sb = bare();
    mkdirSync(join(sb, '.contexture/rhythms'));
    mkdirSync(join(sb, '.contexture/extensions/rhythms'), { recursive: true });
    const r = await ctx(sb, 'rhythm', 'list');
    expect({ code: r.code, stdout: r.stdout, stderr: r.stderr }).toEqual({ code: 0, stdout: `${AUTHORING}${SELECT}`, stderr: '' });
  });

  it('[modules-r20] an argument refuses rc1 with the usage line and the help pointer', async () => {
    const r = await ctx(bare(), 'rhythm', 'list', 'extra');
    expect({ code: r.code, stdout: r.stdout, stderr: r.stderr }).toEqual({ code: 1, stdout: '', stderr: 'Usage: ctx rhythm list\nhelp: ctx rhythm help\n' });
  });
});

const CARD = {
  driver: 'posix',
  version: '4.0.0',
  contract: '4',
  store: ['list', 'get', 'put', 'delete', 'batch', 'scan'],
  search_modes: [{ name: 'exact', description: 'a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver' }],
  optional: ['store', 'store.promote', 'store.cond'],
};

describe('the bare base: the posix descriptor, the contract 4 store-only card', () => {
  it('[the-engine-r19, the-engine-r24] diagnose names posix with the exact card and a healthy store after a bootstrap; a planted card reads against it', async () => {
    const sb = bare();
    expect((await ctx(sb, 'unit', 'bootstrap', 'baseonly', 'the base-only probe unit')).code).toBe(0);
    const r = await ctx(sb, 'unit', 'diagnose', '--json');
    expect(r.code).toBe(0);
    const d = JSON.parse(r.stdout);
    expect(d.driver.name).toBe('posix');
    expect([d.storage.health, d.storage.store]).toEqual(['ok', 'present']);
    const card = d.driver.descriptor;
    expect(isDeepStrictEqual(card, CARD)).toBe(true);
    const missing = { ...card, store: card.store.filter((s: string) => s !== 'batch') };
    expect(missing.store).toHaveLength(5);
    expect(isDeepStrictEqual(missing, CARD)).toBe(false);
    expect(isDeepStrictEqual({ ...card, functions: ['session.list'] }, CARD)).toBe(false);
  });
});
