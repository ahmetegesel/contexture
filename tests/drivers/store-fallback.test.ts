import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { FALLBACK_ROOT, FIXTURE_PLACE, RECORD_ROOT } from '../support/drawer';
import { ROOT_USER, chmodPlant } from '../support/plants';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { exec, type Run } from '../support/exec';
import { batchPayload, listAnswer, store } from '../support/store';
import { answer, refused } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes', 'signals');


const LEGACY = 'root: new-root\nfallback_root: old-root\nsuffix: .md\nkey: <u>/<path...>\n';
const notice = (fn: string) => `${fn}: notice: namespace 'legacy' was read from its deprecated fallback root\n`;
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}) =>
  exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });

function plant(sb: string, rel: string, text: string): void {
  mkdirSync(dirname(join(sb, rel)), { recursive: true });
  writeFileSync(join(sb, rel), text);
}

function twoRoots(sb: string): void {
  plant(sb, 'new-root/a/state.md', 'new a\n');
  plant(sb, 'old-root/a/state.md', 'old a\n');
  plant(sb, 'old-root/b/state.md', 'old b\n');
}

describe('the posix fallback root: reads after the root, writes to the root after moving the written folder there, and the promotion', { concurrent: true }, () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      dataFile(sb, 'modules', 'legacy', LEGACY);
    }, 'posix', 'fallback');
  });



















  it.skipIf(ROOT_USER)('[the-engine-r24] an unwritable fallback root reads error with its presence, an unreadable one error with the store absent', async ({ onTestFinished }) => {
    const sb = fresh(snap);
    plant(sb, 'new-root/a/state.md', 'new a\n');
    plant(sb, 'old-root/b/state.md', 'old b\n');
    chmodPlant(join(sb, 'old-root'), 0o555, 0o755, onTestFinished);
    expect(answer(await rsv(sb, ['storage.health', 'legacy']), 'storage.health')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not writable for the namespace', store: 'present' });
    chmodPlant(join(sb, 'old-root'), 0o311, 0o755, onTestFinished);
    expect(answer(await rsv(sb, ['storage.health', 'legacy']), 'storage.health')).toEqual({ driver: 'posix', health: 'error', detail: 'the storage layer is not readable for the namespace', store: 'absent' });
  });
});

describe('a store driver and the posix roots', () => {
  it('[the-engine-r-b3r6t] files planted under the record\'s root and its fallback root stay invisible to the fixture driver, which writes below its own place', async () => {
    const sb = stage('fixture', 'fallback-fixture');
    for (const root of [RECORD_ROOT, FALLBACK_ROOT]) plant(sb, `${root}/u/state.md`, `planted under ${root}\n`);
    const s = store(sb, 'fixture');
    expect(await s.list('unit')).toMatchObject({ code: 0, stdout: listAnswer('unit', []), stderr: '' });
    refused(await s.get('unit', 'u/state'), 'store.get', 1, 'ERR_ENTITY_NOT_FOUND', "key 'u/state' not found in namespace 'unit'");
    answer(await s.put('unit', 'v/state', 'stored\n'), 'store.put');
    expect(await s.list('unit')).toMatchObject({ code: 0, stdout: listAnswer('unit', ['v/state']), stderr: '' });
    expect(existsSync(join(sb, FIXTURE_PLACE, RECORD_ROOT, 'v'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'v'))).toBe(false);
  });
});
