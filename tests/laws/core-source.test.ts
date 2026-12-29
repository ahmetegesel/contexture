import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { blockClauses, CORE_SRC } from '../support/laws';
import { PLACED } from '../support/native';

const SKELETON = 'laws layout boot record journal backlog query interact rhythms subagents refresh close handoff update';

describe.concurrent('the core law source and the composer', () => {
  it('ships the core source, and the composer is ctx compose itself: the build places nothing in the laws folder', () => {
    expect(existsSync(CORE_SRC)).toBe(true);
    expect(PLACED.filter((p) => p.startsWith('base/.contexture/laws/'))).toEqual([]);
  });

  it('keeps the 14-block skeleton in order, the version on line 1, the storage layout line, and an empty @record', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const blocks = core.split('\n').filter((l) => /^@[A-Za-z0-9._-]+$/.test(l)).map((l) => l.slice(1));
    expect(blocks.join(' ')).toBe(SKELETON);
    expect(core.split('\n')[0]).toMatch(/^# contexture v\d+\.\d+\.\d+:/);
    const storage = core.split('\n').filter((l) => /^ {2}\.contexture\/storage\/: the storage core/.test(l));
    expect(storage).toHaveLength(1);
    expect(storage[0]).toContain('the driver resolver, the store-data reader, the move engine (off with driver extensions until the storage move is reworked), the module-facing library, the store contract, and the built-in posix driver;');
    expect(blockClauses(core, 'record')).toEqual([]);
    expect(blockClauses(core, 'refresh')).toEqual([]);
    expect(core).not.toContain('.contexture/rhythms/');
  });

  it('carries the one extension authoring law line pointing at the guide and the builtin rhythm', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const laws = blockClauses(core, 'laws');
    expect(laws).toContain('extension-authoring');
    const line = core.split('\n').find((l) => l.startsWith('  extension-authoring: '));
    expect(line).toBeDefined();
    expect(line).toContain('ctx extension guide');
    expect(line).toContain('ctx rhythm show authoring');
    expect(line!.split('\n')).toHaveLength(1);
  });

  it('says in the layout that driver extensions are off until the storage move is reworked, naming no store-move engine and no driver backup or delete answer', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const layout = core.slice(core.indexOf('@layout\n'), core.indexOf('\n@boot\n'));
    expect(layout).toContain('driver extensions are off until the storage move is reworked');
    expect(layout).toContain('the move engine (off with driver extensions until the storage move is reworked)');
    expect(layout).not.toContain('store-move');
    expect(layout).not.toContain("a driver extension's backup or delete answer");
  });
});
