import { existsSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec } from '../support/exec';
import { detachPlaced } from '../support/placed';
import { holdMove } from '../support/locks';
import { stage, stageCopy } from '../support/stage';
import { put, treeState } from '../support/tree';
import { run } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function writeFakeDriver(sb: string, name: string, valid = true, schema = ''): void {
  const dir = join(sb, '.contexture/extensions/storage/drivers', name);
  const body = valid
    ? [
        '#!/bin/sh',
        'case "$1" in',
        '  capability)',
        '    printf \'%s\\n\' \'{"driver":"planted","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"exact match"}]}\'',
        '    exit 0 ;;',
        '  store.list) printf \'{"namespace":"unit","keys":[]}\\n\'; exit 0 ;;',
        '  *) exit 0 ;;',
        'esac',
      ].join('\n')
    : '#!/bin/sh\necho "broken handshake" >&2\nexit 1\n';
  put(join(dir, 'driver'), `${body}\n`, 0o755);
  if (schema) put(join(dir, 'config'), schema);
}

describe.concurrent('ctx store config', () => {
  it('[store-r-0s40c] refuses unsetting a required driver key and, for a driver holding nothing, a setting change updates config mtime so resolver verdict cache invalidates', async () => {
    const sb = stageCopy('posix', 'store-config-verdict');
    writeFakeDriver(sb, 'alt', true);
    writeFakeDriver(sb, 'reqdrv', true, 'endpoint: required string\n  Required endpoint.\n');

    writeFileSync(join(sb, '.contexture/config'), 'storage.driver: alt\n');
    const baseSec = Math.floor(Date.now() / 1000) * 1000;
    const oldTime = new Date(baseSec - 20_000);
    utimesSync(join(sb, '.contexture/config'), oldTime, oldTime);

    // Populate dispatch and require verdict caches for alt
    const execBefore = await exec('.contexture/storage/scripts/driver-resolver', ['exec', 'store.list', 'unit'], { cwd: sb });
    expect(execBefore.code, execBefore.stderr).toBe(0);
    const reqBefore = await exec('.contexture/storage/scripts/driver-resolver', ['require', 'store'], { cwd: sb });
    expect(reqBefore.code, reqBefore.stderr).toBe(0);

    const verdictsDir = join(sb, '.contexture/tmp/driver-verdicts');
    const altFiles = readdirSync(verdictsDir).filter((n) => readFileSync(join(verdictsDir, n), 'utf8').includes('/alt/driver'));
    expect(altFiles.length).toBeGreaterThanOrEqual(2);

    // Cannot unset required driver key
    const reqUnset = await run(sb, ['store', 'config', 'unset', 'endpoint']);
    expect([reqUnset.code, reqUnset.stdout]).toEqual([1, '']);
    expect(reqUnset.stderr).toContain('ERR_SCHEMA_VIOLATION');

    writeFileSync(join(sb, '.contexture/config'), 'storage.driver: reqdrv\n');

    // Populate verdict caches for reqdrv, backdate verdicts to MID, and prove cache hit while config is older
    const execReq = await exec('.contexture/storage/scripts/driver-resolver', ['exec', 'store.list', 'unit'], { cwd: sb });
    expect(execReq.code, execReq.stderr).toBe(0);
    const reqReq = await exec('.contexture/storage/scripts/driver-resolver', ['require', 'store'], { cwd: sb });
    expect(reqReq.code, reqReq.stderr).toBe(0);
    const reqFiles = readdirSync(verdictsDir).filter((n) => readFileSync(join(verdictsDir, n), 'utf8').includes('/reqdrv/driver'));
    expect(reqFiles.length).toBeGreaterThanOrEqual(2);

    const midTime = new Date(baseSec - 10_000);
    utimesSync(join(sb, '.contexture/extensions/storage/drivers/reqdrv/driver'), oldTime, oldTime);
    detachPlaced(join(sb, '.contexture/storage/scripts/driver-resolver'));
    utimesSync(join(sb, '.contexture/storage/scripts/driver-resolver'), oldTime, oldTime);
    utimesSync(join(sb, '.contexture/config'), oldTime, oldTime);
    for (const f of reqFiles) utimesSync(join(verdictsDir, f), midTime, midTime);

    expect((await exec('.contexture/storage/scripts/driver-resolver', ['exec', 'store.list', 'unit'], { cwd: sb })).code).toBe(0);
    for (const f of reqFiles) expect(statSync(join(verdictsDir, f)).mtimeMs).toBe(midTime.getTime());

    // Mutating a driver setting via ctx store config set advances config mtime and invalidates cached verdicts
    const setOpt = await run(sb, ['store', 'config', 'set', 'endpoint', 'https://local']);
    expect([setOpt.code, setOpt.stderr]).toEqual([0, '']);
    expect((await exec('.contexture/storage/scripts/driver-resolver', ['exec', 'store.list', 'unit'], { cwd: sb })).code).toBe(0);
    expect((await exec('.contexture/storage/scripts/driver-resolver', ['require', 'store'], { cwd: sb })).code).toBe(0);
    for (const f of reqFiles) expect(statSync(join(verdictsDir, f)).mtimeMs).toBeGreaterThan(midTime.getTime());
  });

  it('[store-r-0s40c] supports load, get, set, unset, and schema across core driver and installed driver schema keys', async () => {
    const sb = stage('posix', 'store-config-crud');
    writeFakeDriver(
      sb,
      'alt',
      true,
      [
        'mode: optional string one-of fast|strict default fast',
        '  Storage mode for alt driver.',
        'cache_mb: optional integer min 4 max 512 default 64',
        '  Cache budget in megabytes.',
        '',
      ].join('\n'),
    );

    const schema = await run(sb, ['store', 'config', 'schema', '--json']);
    expect([schema.code, schema.stderr]).toEqual([0, '']);
    const parsedSchema = JSON.parse(schema.stdout);
    expect(parsedSchema.schemas).toHaveLength(1);
    expect(parsedSchema.schemas[0].namespace).toBe('storage');
    expect(parsedSchema.schemas[0].keys.map((k: { key: string }) => k.key)).toEqual(['driver', 'mode', 'cache_mb']);

    expect((await run(sb, ['store', 'config', 'get', 'driver'])).stdout).toBe('posix\n');
    expect((await run(sb, ['store', 'config', 'get', 'mode'])).stdout).toBe('fast\n');

    // Rejects namespace-prefixed key
    const prefixed = await run(sb, ['store', 'config', 'get', 'storage.driver']);
    expect(prefixed.code).toBe(1);
    expect(prefixed.stderr).toContain('ERR_INVALID_ARGUMENT');

    // Rejects invalid schema bounds/enum
    const badMode = await run(sb, ['store', 'config', 'set', 'mode', 'turbo']);
    expect(badMode.code).toBe(1);
    expect(badMode.stderr).toContain('ERR_SCHEMA_VIOLATION');

    const badCache = await run(sb, ['store', 'config', 'set', 'cache_mb', '2']);
    expect(badCache.code).toBe(1);
    expect(badCache.stderr).toContain('ERR_SCHEMA_VIOLATION');

    const okCache = await run(sb, ['store', 'config', 'set', 'cache_mb', '128']);
    expect([okCache.code, okCache.stdout, okCache.stderr]).toEqual([0, '', '']);
    expect((await run(sb, ['store', 'config', 'get', 'cache_mb'])).stdout).toBe('128\n');

    const loadJson = await run(sb, ['store', 'config', 'load', '--json']);
    expect([loadJson.code, loadJson.stderr]).toEqual([0, '']);
    expect(JSON.parse(loadJson.stdout).entries).toEqual([
      { namespace: 'storage', key: 'driver', full_key: 'storage.driver', value: 'posix', type: 'string', source: 'default' },
      { namespace: 'storage', key: 'mode', full_key: 'storage.mode', value: 'fast', type: 'string', source: 'default' },
      { namespace: 'storage', key: 'cache_mb', full_key: 'storage.cache_mb', value: '128', type: 'integer', source: 'config' },
    ]);

    const unsetCache = await run(sb, ['store', 'config', 'unset', 'cache_mb']);
    expect([unsetCache.code, unsetCache.stdout, unsetCache.stderr]).toEqual([0, '', '']);
    expect((await run(sb, ['store', 'config', 'get', 'cache_mb'])).stdout).toBe('64\n');
  });
});
