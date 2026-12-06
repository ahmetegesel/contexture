import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, beforeAll, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { lockPath, moveMarker, namespaceLock } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { holdLock } from '../support/locks';
import { fresh, seed } from '../support/snapshot';
import { type Driver, stage } from '../support/stage';
import { answer, refused } from '../support/wire';


const FROZEN = 'storage is being moved to another driver; retry after the move ends';
const LOCKED = 'ERR_STORAGE_LOCKED';
const DRAIN_CEILING = 300_000;
const resolver = (sb: string) => join(sb, '.contexture/storage/scripts/driver-resolver');
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}, timeout?: number): Promise<Run> =>
  exec(resolver(sb), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env }, timeout });
const marker = (sb: string) => lockPath(sb, moveMarker());
const held = (sb: string): Record<string, string> | undefined =>
  existsSync(marker(sb)) ? Object.fromEntries(readdirSync(marker(sb)).sort().map((f) => [f, readFileSync(join(marker(sb), f), 'utf8')])) : undefined;
const own = (message: string, code: string) => `driver-resolver: ERROR: ${message} (${code})\n`;
const PID = String(process.pid);

function frozen(r: Run, fn: string): void {
  refused(r, fn, 2, LOCKED, FROZEN);
}

const MV = 'key: <c>/<id>\n';

function seeded(driver: Driver, label: string): Promise<string> {
  return seed(async (sb) => {
    dataFile(sb, 'modules', 'mv', MV);
    answer(await rsv(sb, ['store.put', 'mv', 'a/one'], 'one\n'), 'store.put');
  }, driver, label);
}

describe('the drain reads the namespaces of the workspace it freezes', () => {
  it('[the-engine-r-mvf01] with CTX_STORE_WORKSPACE exported toward another workspace, a live lock on a namespace only this one declares still holds the take to the bound', { timeout: DRAIN_CEILING }, async () => {
    const sb = fresh(await seeded('posix', 'freeze-ws'));
    const elsewhere = stage('posix', 'freeze-elsewhere');
    holdLock(sb, namespaceLock('mv'), 'live');
    const r = await rsv(sb, ['move-freeze', PID, 'posix'], '', { CTX_STORE_WORKSPACE: elsewhere }, DRAIN_CEILING - 10_000);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', own("the storage layer's namespace 'mv' is still locked by a writer (60 s timeout)", LOCKED)]);
    expect(held(sb)).toBeUndefined();
  });
});
