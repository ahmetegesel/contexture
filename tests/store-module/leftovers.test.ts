import { chmodSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { ROOT_USER } from '../support/plants';
import { declare, snapshot, store } from './support';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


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































  it.skipIf(ROOT_USER)('[store-r6, the-engine-r-swp01] check --leftovers --sweep leaves a folder it cannot read untouched, its rights unchanged, and names it on its own line and in the closing line, the dry run alike', async ({ onTestFinished }) => {
    const sb = sandbox();
    const root = join(sb, '.contexture/store');
    writeFileSync(join(root, 'stray.txt'), 'five!');
    mkdirSync(join(root, 'locked'));
    writeFileSync(join(root, 'locked/inside'), 'x');
    chmodSync(join(root, 'locked'), 0o000);
    onTestFinished(() => chmodSync(join(root, 'locked'), 0o755));
    const probe = await store(sb, ['check', '--leftovers']);
    expect([probe.code, probe.stdout]).toEqual([1, 'root: stray files: 1 (5 bytes)\nroot: unreadable folders: 1 (0 bytes)\n']);
    const dry = await store(sb, ['check', '--leftovers', '--sweep', '--delete', '--dry-run']);
    expect([dry.code, dry.stdout, dry.stderr]).toEqual([0, 'root: stray files: 1 (5 bytes)\nroot: unreadable folders left: 1\ndry run: would delete 1 item (5 bytes) and empty 0 folders, leaving 1 unreadable folder untouched (its rights need fixing); nothing written\n', '']);
    const r = await store(sb, ['check', '--leftovers', '--sweep', '--delete']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'root: stray files: 1 (5 bytes)\nroot: unreadable folders left: 1\nswept: deleted 1 item (5 bytes) with no backup kept and emptied 0 folders, leaving 1 unreadable folder untouched (its rights need fixing)\n', '']);
    expect(statSync(join(root, 'locked')).mode & 0o777, 'no rights granted').toBe(0);
    const again = await store(sb, ['check', '--leftovers', '--sweep']);
    expect([again.code, again.stdout, again.stderr]).toEqual([0, 'root: unreadable folders left: 1\nswept: nothing moved, leaving 1 unreadable folder untouched (its rights need fixing)\n', '']);
    chmodSync(join(root, 'locked'), 0o755);
    expect(readFileSync(join(root, 'locked/inside'), 'utf8')).toBe('x');
  });
































  it('[store-r6, the-engine-r-swp01] a name holding a newline is named by its own kind, and the sweep refuses it, the dry run too, moving nothing', async () => {
    const sb = sandbox();
    const root = join(sb, '.contexture/store');
    writeFileSync(join(root, 'bad\nname'), 'abc');
    writeFileSync(join(root, 'stray.txt'), 'five!');
    const probe = await store(sb, ['check', '--leftovers']);
    expect([probe.code, probe.stdout]).toEqual([1, 'root: stray files: 1 (5 bytes)\nroot: names holding a newline: 1 (3 bytes)\n']);
    for (const flags of [['--dry-run'], [], ['--delete']]) {
      const r = await store(sb, ['check', '--leftovers', '--sweep', ...flags]);
      expect([r.code, r.stdout, r.stderr], flags.join(' ')).toEqual([2, '', "store check: error: 1 entry whose name holds a newline lies in the sweep's reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first) (ERR_STORAGE_READ)\n"]);
    }
    expect(readFileSync(join(root, 'bad\nname'), 'utf8')).toBe('abc');
    expect(readFileSync(join(root, 'stray.txt'), 'utf8')).toBe('five!');
  });

});
