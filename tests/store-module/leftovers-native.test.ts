import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { leaks } from '../support/drawer';
import { fileKey } from '../support/keys';
import { declare, INV, refused, snapshot, store, storeState } from './support';


let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-leftovers', async (sb) => {
    await declare(sb, 'items', 'given', ['what: required line']);
    await store(sb, ['put', 'items/a', '--what=a']);
    await store(sb, ['put', 'items/b', '--what=b']);
  });
});

describe.concurrent('the store check --leftovers: what the store\'s storage holds beyond its keys', () => {
  const plantStore = (sb: string): void => {
    const root = join(sb, '.contexture/store');
    writeFileSync(join(root, 'stray.txt'), 'five!');
    mkdirSync(join(root, 'items/x/y'), { recursive: true });
    writeFileSync(join(root, 'items/x/y/deep'), 'abc');
    mkdirSync(join(root, 'dropped'));
  };
  const KIND_LINES = 'root: stray files: 1 (5 bytes)\nroot: folders outside the key shape: 1 (3 bytes)\nroot: empty folders: 1 (0 bytes)\n';

  it('[store-r6, the-engine-r-swp01] check --leftovers --sweep: the dry run writes nothing and prints what the run moves; the run moves the dropped container\'s empty folder and every stray into the stamped backup, records and declarations untouched, and a second run moves nothing', async () => {
    const sb = sandbox();
    plantStore(sb);
    const before = storeState(sb);
    const records = await store(sb, ['list', 'items']);
    const dry = await store(sb, ['check', '--leftovers', '--sweep', '--dry-run']);
    expect([dry.code, dry.stdout, dry.stderr]).toEqual([0, `${KIND_LINES}dry run: would move 3 items (8 bytes) and empty 0 folders; nothing written\n`, '']);
    expect(storeState(sb)).toBe(before);
    const r = await store(sb, ['check', '--leftovers', '--sweep']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n').filter(leaks)).toEqual([]);
    const stamp = /^swept: moved 3 items \(8 bytes\) into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+) and emptied 0 folders$/m.exec(r.stdout)?.[1];
    expect(r.stdout.startsWith(KIND_LINES), r.stdout).toBe(true);
    expect(stamp, r.stdout).toBeDefined();
    const backup = join(sb, '.contexture/backups', `sweep-${stamp}`, 'store/root');
    expect(readdirSync(backup, { recursive: true }).map(String).map(fileKey).sort()).toEqual(['dropped', 'items', 'items/x', 'items/x/y', 'items/x/y/deep', 'stray.txt']);
    expect(await store(sb, ['list', 'items'])).toEqual(records);
    expect(await store(sb, ['check', '--leftovers'])).toMatchObject({ code: 0, stdout: '', stderr: '' });
    expect(await store(sb, ['check', '--leftovers', '--sweep'])).toMatchObject({ code: 0, stdout: 'swept: nothing beyond the documents; nothing moved\n', stderr: '' });
  });

});
