import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { driverPath } from '../support/driver';
import { exec } from '../support/exec';
import { FALLBACK_ROOT, RECORD_ROOT, namespaceLock } from '../support/drawer';
import { holdLock } from '../support/locks';
import { ROOT_USER, chmodPlant, shimPath } from '../support/plants';
import { sandbox } from '../support/sandbox';
import { SEARCH_DATA } from '../support/search-fixture';
import { fresh } from '../support/snapshot';
import { stage } from '../support/stage';
import { DOCS_KEYS, docsStore, listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function plant(sb: string, rel: string, bytes: string | Buffer): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), bytes);
}

const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}) =>
  exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });

async function healthOf(sb: string, namespace: string): Promise<{ driver: string; health: string; detail: string; store: string }> {
  const a = answer(await rsv(sb, ['storage.health', namespace]), 'storage.health');
  expect(a.detail, 'a health detail names no folder').not.toContain('/');
  return a;
}

describe('the posix store on disk', { concurrent: true }, () => {
  let empty: string;
  beforeAll(async () => {
    empty = await docsStore('posix', false);
  });







  it.skipIf(ROOT_USER)('[the-engine-r21] refuses a scan meeting an unreadable file, naming its key, with no partial answer', async ({ onTestFinished }) => {
    const sb = fresh(empty);
    dataFile(sb, 'modules', 'scanprobe', 'root: scan-root\nsuffix: .txt\nkey: <a>/<b>\n');
    plant(sb, 'scan-root/x/a.txt', 'a\n');
    plant(sb, 'scan-root/x/ro.txt', 'unreadable\n');
    chmodPlant(join(sb, 'scan-root/x/ro.txt'), 0o000, 0o600, onTestFinished);
    refused(await store(sb, 'posix').scan('scanprobe'), 'store.scan', 2, 'ERR_STORAGE_READ', "cannot read key 'x/ro' in namespace 'scanprobe'");
  });

  it.skipIf(ROOT_USER)('[the-engine-r21] refuses a get of an unreadable key file with its one refusal line, naming no folder', async ({ onTestFinished }) => {
    const sb = fresh(empty);
    plant(sb, 'docs/workspace/ro.md', 'unreadable\n');
    chmodPlant(join(sb, 'docs/workspace/ro.md'), 0o000, 0o600, onTestFinished);
    const r = await store(sb, 'posix').get('docs', 'workspace/ro');
    expect(r.stderr).not.toContain('docs/workspace');
    refused(r, 'store.get', 2, 'ERR_STORAGE_READ', "cannot read key 'workspace/ro' in namespace 'docs'");
  });


  it.skipIf(ROOT_USER)('[the-engine-r24] reports an unwritable root as error with its true presence, ahead of a held lock', async ({ onTestFinished }) => {
    const sb = stage('posix');
    const root = join(sb, RECORD_ROOT);
    mkdirSync(root);
    chmodPlant(root, 0o555, 0o755, onTestFinished);
    expect(await healthOf(sb, 'unit')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not writable for the namespace', store: 'absent' });
    chmodSync(root, 0o755);
    answer(await store(sb, 'posix').put('unit', 'u/state', 'x\n'), 'store.put');
    chmodSync(root, 0o555);
    holdLock(sb, namespaceLock('unit'), 'live');
    expect(await healthOf(sb, 'unit')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not writable for the namespace', store: 'present' });
  });

  it.skipIf(ROOT_USER)('[the-engine-r24] reports an unreadable root as error with the store absent', async ({ onTestFinished }) => {
    const sb = stage('posix');
    answer(await store(sb, 'posix').put('unit', 'u/state', 'x\n'), 'store.put');
    chmodPlant(join(sb, RECORD_ROOT), 0o311, 0o755, onTestFinished);
    expect(await healthOf(sb, 'unit')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not readable for the namespace', store: 'absent' });
  });


  it.skipIf(ROOT_USER)('a writer with USER unset and the drawer\'s scratch folder unwritable lands its put through the per-user lock folder', async ({ onTestFinished }) => {
    const sb = stage('posix');
    dataFile(sb, 'modules', 'minimal', 'key: <a>/<b>\n');
    const temp = sandbox('no-user-temp');
    chmodPlant(join(sb, '.contexture/tmp'), 0o555, 0o755, onTestFinished);
    const r = await exec('env', ['-u', 'USER', driverPath(sb, 'posix'), 'store.put', 'minimal', 'a/b'], { cwd: sb, input: 'x\n', env: { TMPDIR: temp } });
    expect(r.stderr).toBe('');
    expect(r.stdout).toBe('{"namespace":"minimal","key":"a/b"}\n');
    expect(readFileSync(join(sb, 'minimal/a/b'), 'utf8')).toBe('x\n');
  });
});

