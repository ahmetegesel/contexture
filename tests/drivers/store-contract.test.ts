import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { DOCS_SHAPED, dataFile } from '../support/data-file';
import { RECORD_ROOT, namespaceLock, placed } from '../support/drawer';
import { holdLock } from '../support/locks';
import { fresh } from '../support/snapshot';
import { stage } from '../support/stage';
import { docsStore, listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';


async function healthOf(s: ReturnType<typeof store>, namespace: string): Promise<{ driver: string; namespace: string; made: boolean; readable: boolean; writable: boolean; present: boolean; locked: boolean }> {
  return answer(await s.op('storage.health', [namespace]), 'storage.health');
}

for (const driver of ['posix'] as const) {
  describe(`the store contract on ${driver}`, { concurrent: true }, () => {
    let empty: string;
    let keyed: string;
    beforeAll(async () => {
      [empty, keyed] = await Promise.all([docsStore(driver, false), docsStore(driver, true)]);
    });

    describe('reads', () => {
      it('[the-engine-r19, the-engine-r21] refuses a bad scan with its one fixed line', async () => {
        refused(await store(fresh(empty), driver).scan(), 'store.scan', 1, 'ERR_INVALID_ARGUMENT', 'store.scan takes one argument, the namespace');
      });
    });

    describe('the key rule and the wire refusals', () => {
      it.each([
        ['store.put', ['docs', 'workspace/x', '--bogus'], 1, 'ERR_INVALID_ARGUMENT', "unknown argument '--bogus'"],
        ['store.put', ['docs', 'workspace', '--bogus'], 1, 'ERR_INVALID_ARGUMENT', "unknown argument '--bogus'"],
        ['store.put', ['docs', 'workspace/x', '--op=write'], 1, 'ERR_INVALID_ARGUMENT', "unknown argument '--op=write'"],
        ['store.put', ['docs', 'workspace/x', '--head=none'], 1, 'ERR_INVALID_ARGUMENT', "unknown argument '--head=none'"],
        ['store.delete', ['docs', 'workspace/x', '--op=remove'], 1, 'ERR_INVALID_ARGUMENT', "unknown argument '--op=remove'"],
        ['store.list', ['docs', 'extra', 'another'], 1, 'ERR_INVALID_ARGUMENT', 'store.list takes the namespace and an optional key prefix'],
        ['store.get', ['docs'], 1, 'ERR_INVALID_ARGUMENT', 'store.get takes the namespace and the key'],
        ['store.put', ['docs'], 1, 'ERR_INVALID_ARGUMENT', 'store.put takes the namespace and the key'],
        ['store.delete', ['docs'], 1, 'ERR_INVALID_ARGUMENT', 'store.delete takes the namespace and the key'],
        ['store.changes', ['docs'], 2, 'ERR_CAPABILITY_UNSUPPORTED', "unknown function 'store.changes'"],
        ['nosuch.op', [], 2, 'ERR_CAPABILITY_UNSUPPORTED', "unknown function 'nosuch.op'"],
      ] as const)('[the-engine-r9, the-engine-r21] %s %j refuses its one fixed line', async (fn, args, rc, code, message) => {
        refused(await store(fresh(empty), driver).op(fn, args, 'x\n'), fn, rc, code, message);
      });
    });

    describe('module data files through the driver', () => {
      it('[modules-r10, the-engine-r19] serves a second module\'s data file and filters the list by its pattern', async () => {
        const sb = fresh(empty);
        dataFile(sb, 'modules', 'probe', 'root: probe-root\nsuffix: .txt\nkey: <a>/<b>\n');
        const s = store(sb, driver);
        expect((await s.put('probe', 'x/y', 'x\n')).stdout).toBe('{"namespace":"probe","key":"x/y"}\n');
        expect((await s.list('probe')).stdout).toBe(listAnswer('probe', ['x/y']));
      });

      it('[modules-r10, modules-r15, the-engine-r-cj0ey] an aliased docs beside a plain docs keeps two stores apart: the alias stores under its installed name, never under the root its data file declares', async () => {
        const sb = fresh(empty);
        dataFile(sb, 'extensions', 'docs2', DOCS_SHAPED);
        mkdirSync(join(sb, '.contexture/extensions/.state'), { recursive: true });
        writeFileSync(join(sb, '.contexture/extensions/.state/docs-pro.files'), 'package docs-pro\nversion 1.0.0\nkind feature\nmodule docs2 docs\n');
        const s = store(sb, driver);
        answer(await s.put('docs', 'workspace/a', 'plain\n'), 'store.put');
        answer(await s.put('docs2', 'workspace/a', 'aliased\n'), 'store.put');
        expect((await s.get('docs', 'workspace/a')).stdout).toBe('plain\n');
        expect((await s.get('docs2', 'workspace/a')).stdout).toBe('aliased\n');
        answer(await s.del('docs2', 'workspace/a'), 'store.delete');
        expect((await s.list('docs2')).stdout).toBe(listAnswer('docs2', []));
        expect((await s.list('docs')).stdout).toBe(listAnswer('docs', ['workspace/a']));
      });

      it('[modules-r10, the-engine-r19] serves the minimum declaration with its defaults', async () => {
        const sb = fresh(empty);
        dataFile(sb, 'modules', 'minimal', 'key: <a>/<b>\n');
        const s = store(sb, driver);
        expect((await s.put('minimal', 'a/b', 'x\n')).stdout).toBe('{"namespace":"minimal","key":"a/b"}\n');
        expect((await s.get('minimal', 'a/b')).stdout).toBe('x\n');
        expect((await s.list('minimal')).stdout).toBe(listAnswer('minimal', ['a/b']));
      });
    });

    describe('batch', () => {
      it('[the-engine-r19, the-engine-r21] names a semantic failure at action 2 and leaves action 1 unwritten', async () => {
        const s = store(fresh(empty), driver);
        refused(await s.batch('docs', [{ action: 'put', key: 'workspace/bat4', value: 'two\n' }, { action: 'delete', key: 'workspace/bat9' }]),
          'store.batch', 1, 'ERR_ENTITY_NOT_FOUND', "action 2 (delete 'workspace/bat9'): key 'workspace/bat9' not found in namespace 'docs'");
        refused(await s.get('docs', 'workspace/bat4'), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'workspace/bat4' not found in namespace 'docs'");
      });

      it.each([
        ['action=bogus\nkey=workspace/bat6\n', "action 1 (bogus '?'): unknown action 'bogus' (put or delete)"],
        ['action=put\nkey=workspace/bat6\n', "action 1 (put 'workspace/bat6'): a put carries no value"],
        ['action=delete\nkey=workspace/bat2\nvalue_b64=aGk=\n', "action 1 (delete 'workspace/bat2'): a delete carries no value"],
        ['', "action 1 (? '?'): the batch carries no actions"],
        ['key=workspace/b\naction=put\nvalue_b64=eA==\n', "action 1 (? '?'): a payload line outside an action"],
        ['action=put\nkey=workspace/b\nvalue_b64=***\n', "action 1 (put 'workspace/b'): malformed base64 value"],
        ['bogus=1\naction=put\nkey=workspace/b\nvalue_b64=eA==\n', "action 1 (? '?'): unknown payload line 'bogus=1'"],
        ['action=put\nkey=workspace/b\nhead=none\nvalue_b64=eA==\n', "action 1 (put 'workspace/b'): unknown payload line 'head=none'"],
      ])('[the-engine-r9, the-engine-r21] refuses the malformed batch %j with its action context', async (input, message) => {
        refused(await store(fresh(empty), driver).batch('docs', input), 'store.batch', 1, 'ERR_INVALID_ARGUMENT', message);
      });

      it.each([
        ['key=workspace/c', "duplicate payload line 'key='"],
        ['value_b64=eA==', "duplicate payload line 'value_b64='"],
        ['bogus=1', "unknown payload line 'bogus=1'"],
      ])('[the-engine-r9, the-engine-r21] names the 1-based action of a refused %s line inside it', async (line, message) => {
        refused(await store(fresh(empty), driver).batch('docs', `action=put\nkey=workspace/a\nvalue_b64=eA==\naction=put\nkey=workspace/b\nvalue_b64=eA==\n${line}\n`),
          'store.batch', 1, 'ERR_INVALID_ARGUMENT', `action 2 (put 'workspace/b'): ${message}`);
      });

      it('[the-engine-r9] strips a carriage return from every payload line', async () => {
        const s = store(fresh(empty), driver);
        expect((await s.batch('docs', 'action=put\r\nkey=workspace/crlf\r\nvalue_b64=eA==\r\n')).stdout).toBe('{"namespace":"docs","actions":1}\n');
        expect((await s.get('docs', 'workspace/crlf')).stdout).toBe('x');
      });
    });

    describe('the card and the health', () => {
      it('[the-engine-r24] reports the plain locked fact while a writer holds the unit namespace lock, and unlocked once it is released or its holder is gone', async () => {
        const sb = stage(driver);
        const s = store(sb, driver);
        answer(await s.put('unit', 'probe/state', 'x\n'), 'store.put');
        const locked = async () => (await healthOf(s, 'unit')).locked;
        const release = holdLock(sb, namespaceLock('unit'), 'live');
        expect(await locked()).toBe(true);
        release();
        expect(await locked()).toBe(false);
        holdLock(sb, namespaceLock('unit'), 'pidless');
        expect(await locked()).toBe(true);
        holdLock(sb, namespaceLock('unit'), 'dead');
        expect(await locked()).toBe(false);
      });

      it.each([
        ['no argument', [], 'ERR_INVALID_ARGUMENT', 'storage.health takes the namespace'],
        ['an extra argument', ['unit', 'extra'], 'ERR_INVALID_ARGUMENT', "unexpected argument 'extra'"],
      ])('[the-engine-r24] refuses %s rc 1 before any probe', async (_, args, code, message) => {
        refused(await store(fresh(empty), driver).op('storage.health', args), 'storage.health', 1, code, message);
      });

      it('[the-engine-r24] scopes the plain present and locked facts to the named namespace: a docs key and a held docs lock leave unit absent and unlocked', async () => {
        const sb = fresh(keyed);
        mkdirSync(join(sb, placed(driver, RECORD_ROOT)), { recursive: true });
        const s = store(sb, driver);
        expect(await healthOf(s, 'unit')).toMatchObject({ made: true, present: false, locked: false });
        expect(await healthOf(s, 'docs')).toMatchObject({ made: true, present: true, locked: false });
        const release = holdLock(sb, namespaceLock('docs'), 'live');
        expect(await healthOf(s, 'unit')).toMatchObject({ present: false, locked: false });
        expect(await healthOf(s, 'docs')).toMatchObject({ present: true, locked: true });
        release();
        holdLock(sb, namespaceLock('unit'), 'live');
        expect(await healthOf(s, 'unit')).toMatchObject({ present: false, locked: true });
        expect(await healthOf(s, 'docs')).toMatchObject({ present: true, locked: false });
      });

    });
  });
}

