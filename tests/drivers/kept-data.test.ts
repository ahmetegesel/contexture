import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { exec, type Run } from '../support/exec';
import { holdMove } from '../support/locks';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { type Action, batchPayload, listAnswer } from '../support/store';
import { put } from '../support/tree';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const STORE_DATA = join(ROOT, 'base/.contexture/storage/scripts/store-data');

// kept: a kept data declaration as the uninstaller writes it: the data file's bytes beside its
// origin (the package, version, and module <installed name> <original name> lines)
function kept(sb: string, ns: string, data: string, pkg = 'pkg-a', original = ns): string {
  const dir = join(sb, '.contexture/extensions/.state/retained', ns);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'data'), data);
  writeFileSync(join(dir, 'origin'), `package ${pkg}\nversion 1.0.0\nmodule ${ns} ${original}\n`);
  return join(dir, 'data');
}

function workspace(): string {
  const sb = sandbox('kept-data');
  mkdirSync(join(sb, '.contexture/modules'), { recursive: true });
  return sb;
}

const storeData = (sb: string, ...args: string[]): Promise<Run> => exec(STORE_DATA, args, { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });
const ROOTED = 'root: shared\nfallback_root: old-shared\nkey: <a>/<b>\n';
const SHADOW = (ns: string) => `store-data: the kept data of namespace '${ns}' is shadowed by a module of that name, so it is left out\n`;

describe.concurrent('store-data: the kept data tier', () => {


  it('[the-engine-r-cj0ey] a module root of the name serves it ahead of the kept data, and an origin that cannot be read refuses rc 2 naming no path', async () => {
    const sb = workspace();
    kept(sb, 'memos', 'key: <a>\n');
    dataFile(sb, 'extensions', 'memos', 'root: live\nkey: <a>/<b>\n');
    expect((await storeData(sb, 'memos')).stdout.split('\n')[1]).toBe('live');
    const lone = workspace();
    kept(lone, 'solo', 'key: <a>\n');
    chmodSync(join(lone, '.contexture/extensions/.state/retained/solo/origin'), 0o000);
    try {
      expect(await storeData(lone, 'solo')).toMatchObject({ code: 2, stdout: '', stderr: "store-data: the origin of the kept data of namespace 'solo' cannot be read, so its storage root is unknown\n" });
    } finally {
      chmodSync(join(lone, '.contexture/extensions/.state/retained/solo/origin'), 0o644);
    }
  });



  it('[the-engine-r-cj0ey] an install record area that cannot be read leaves an undeclared namespace unknown rc 2, and the listing partial with one line', async () => {
    const sb = workspace();
    dataFile(sb, 'modules', 'alpha', 'key: <a>\n');
    kept(sb, 'beta', 'key: <a>\n');
    const state = join(sb, '.contexture/extensions/.state');
    chmodSync(state, 0o000);
    try {
      expect(await storeData(sb, 'beta')).toMatchObject({ code: 2, stdout: '', stderr: "store-data: the install record area cannot be read, so whether namespace 'beta' is kept data is unknown\n" });
      expect(await storeData(sb, '--list')).toMatchObject({ code: 1, stdout: 'alpha\talpha\n', stderr: 'store-data: the install record area cannot be read, so the kept data declarations are unknown\n' });
    } finally {
      chmodSync(state, 0o755);
    }
  });
});

for (const driver of ['posix'] as const) {
  describe(`kept data through the resolver and store-clear on ${driver}`, { concurrent: true }, () => {
    const rsv = (sb: string, args: readonly string[], input = '', env: Record<string, string> = {}): Promise<Run> =>
      exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });
    const clear = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
      exec(join(sb, '.contexture/storage/scripts/store-clear'), args, { cwd: sb, env: { CTX_ROOT: sb, ...env } });

    async function seeded(n: number): Promise<string> {
      const sb = stage(driver, 'kept-clear');
      kept(sb, 'notebook', 'key: <a>/<b>\n', 'pkg-a', 'memos');
      const puts = Array.from({ length: n }, (_, i): Action => ({ action: 'put', key: `k${i}/x`, value: `v${i}\n` }));
      answer(await rsv(sb, ['store.batch', 'notebook'], batchPayload(puts)), 'store.batch');
      return sb;
    }

    it('[the-engine-r-cj0ey, the-engine-r26] a resolver call naming a kept namespace is served: put, list, get, health, and delete', async () => {
      const sb = await seeded(2);
      expect((await rsv(sb, ['store.list', 'notebook'])).stdout).toBe(listAnswer('notebook', ['k0/x', 'k1/x']));
      expect((await rsv(sb, ['store.get', 'notebook', 'k1/x'])).stdout).toBe('v1\n');
      expect(answer(await rsv(sb, ['storage.health', 'notebook']), 'storage.health').store).toBe('present');
      answer(await rsv(sb, ['store.delete', 'notebook', 'k0/x']), 'store.delete');
      expect((await rsv(sb, ['store.list', 'notebook'])).stdout).toBe(listAnswer('notebook', ['k1/x']));
    });

    it('[the-engine-r-cj0ey] store-clear counts a namespace, deletes the listed keys a file names, then every key, each run idempotent, in batches of 200', async () => {
      const sb = await seeded(203);
      expect(await clear(sb, ['count', 'notebook'])).toMatchObject({ code: 0, stdout: '203\n', stderr: '' });
      const file = put(join(sandbox('kept-keys'), 'keys'), 'k1/x\nk2/x\nnot/here\nk1/x\n');
      expect(await clear(sb, ['keys', 'notebook', file])).toMatchObject({ code: 0, stdout: '2\n', stderr: '' });
      expect(await clear(sb, ['keys', 'notebook', file])).toMatchObject({ code: 0, stdout: '0\n', stderr: '' });
      expect(await clear(sb, ['namespace', '--driver=' + driver, 'notebook'])).toMatchObject({ code: 0, stdout: '201\n', stderr: '' });
      expect(await clear(sb, ['namespace', 'notebook'])).toMatchObject({ code: 0, stdout: '0\n', stderr: '' });
      expect((await rsv(sb, ['store.list', 'notebook'])).stdout).toBe(listAnswer('notebook', []));
      expect(readFileSync(join(sb, '.contexture/extensions/.state/retained/notebook/data'), 'utf8')).toBe('key: <a>/<b>\n');
    });

    it('[the-engine-r-cj0ey, the-engine-r-mvf01] a refused batch stops store-clear with its rc and code, naming the namespace and the keys deleted before it, and the caller\'s token passes through', async () => {
      const sb = await seeded(2);
      const release = holdMove(sb, driver, 'live', driver);
      try {
        refused(await clear(sb, ['namespace', 'notebook']), 'store-clear namespace', 2, 'ERR_STORAGE_LOCKED',
          "deleting the keys of namespace 'notebook' stopped after 0 of 2 keys: storage is being moved to another driver; retry after the move ends");
        expect(await clear(sb, ['count', 'notebook'])).toMatchObject({ code: 0, stdout: '2\n' });
        expect(await clear(sb, ['namespace', 'notebook'], { CTX_STORAGE_MOVE: String(process.pid) })).toMatchObject({ code: 0, stdout: '2\n', stderr: '' });
      } finally {
        release();
      }
    });

    it('[the-engine-r-cj0ey] store-clear and the resolver it calls take no thread stack size from the environment: a RUST_MIN_STACK no system can hold still counts', async () => {
      const sb = await seeded(2);
      expect(await clear(sb, ['count', 'notebook'], { RUST_MIN_STACK: '999999999999999' })).toMatchObject({ code: 0, stdout: '2\n', stderr: '' });
    });

    it('[the-engine-r-cj0ey] store-clear refuses a bad argument rc 1 and an undeclared namespace with the listing\'s line', async () => {
      const sb = stage(driver, 'kept-clear-bad');
      refused(await clear(sb, []), 'store-clear', 1, 'ERR_INVALID_ARGUMENT', 'takes a command: count, namespace, or keys');
      refused(await clear(sb, ['wipe', 'x']), 'store-clear', 1, 'ERR_INVALID_ARGUMENT', "unknown command 'wipe' (count, namespace, or keys)");
      refused(await clear(sb, ['count']), 'store-clear count', 1, 'ERR_INVALID_ARGUMENT', 'takes [--driver=<name>] <namespace>');
      refused(await clear(sb, ['count', 'a', 'b']), 'store-clear count', 1, 'ERR_INVALID_ARGUMENT', 'takes [--driver=<name>] <namespace>');
      refused(await clear(sb, ['keys', 'a']), 'store-clear keys', 1, 'ERR_INVALID_ARGUMENT', 'takes [--driver=<name>] <namespace> <key file>');
      refused(await clear(sb, ['count', 'Bad']), 'store-clear count', 1, 'ERR_INVALID_ARGUMENT', "malformed namespace 'Bad'");
      refused(await clear(sb, ['count', '--x', 'a']), 'store-clear count', 1, 'ERR_INVALID_ARGUMENT', "unknown option '--x'");
      refused(await clear(sb, ['count', 'nosuch']), 'store-clear count', 1, 'ERR_ENTITY_NOT_FOUND',
        "the keys of namespace 'nosuch' cannot be listed: namespace 'nosuch' is declared by no module data file");
    });
  });
}
