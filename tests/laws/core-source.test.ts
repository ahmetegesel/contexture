import { existsSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { blockClauses, CORE_SRC } from '../support/laws';
import { isPlaced, NATIVE_BINARY } from '../support/native';

const COMPOSE = 'base/.contexture/laws/compose';
const SKELETON = 'laws layout boot record journal backlog query interact rhythms subagents refresh close handoff update';

describe.concurrent('the core law source and the composer', () => {
  it('ships the core source, and the build places the native binary at the composer path, executable', () => {
    expect(existsSync(CORE_SRC)).toBe(true);
    expect(isPlaced(COMPOSE)).toBe(true);
    expect(statSync(join(ROOT, COMPOSE)).mode & 0o111).toBe(0o111);
    expect(readFileSync(join(ROOT, COMPOSE)).equals(readFileSync(NATIVE_BINARY))).toBe(true);
  });

  it('keeps the 14-block skeleton in order, the version on line 1, the storage layout line, and an empty @record', () => {
    const core = readFileSync(CORE_SRC, 'utf8');
    const blocks = core.split('\n').filter((l) => /^@[A-Za-z0-9._-]+$/.test(l)).map((l) => l.slice(1));
    expect(blocks.join(' ')).toBe(SKELETON);
    expect(core.split('\n')[0]).toMatch(/^# contexture v\d+\.\d+\.\d+:/);
    const storage = core.split('\n').slice(0, 25).filter((l) => /^ {2}\.contexture\/storage\/: the storage core/.test(l));
    expect(storage).toHaveLength(1);
    expect(storage[0]).toContain('the driver resolver, the store-data reader, the move engine (store-move, every namespace from one driver to another under the move\'s freeze), the module-facing library, the store contract, and the built-in posix driver;');
    expect(blockClauses(core, 'record')).toEqual([]);
  });
});
