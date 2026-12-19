import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { leaks } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { holdLock } from '../support/locks';
import { verb, writeModule } from '../support/modules';
import { addModule, newPkg, writeManifest } from '../support/packages';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { run } from '../support/unit';
import { CTX } from '../support/ctx';

const conf = (sb: string): string => join(sb, '.contexture/config');
const confText = (sb: string): string => (existsSync(conf(sb)) ? readFileSync(conf(sb), 'utf8') : '');
const VERSION = /^version = "(.*)"$/m.exec(readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8'))![1]!;
const OFFICIAL = `ahmetegesel/contexture/extensions@v${VERSION}`;

function plantPkg(sb: string, name: string, module = name.replace(/^pkg-/, '')): string {
  const p = newPkg(sb, name);
  addModule(p, module);
  writeManifest(p);
  return p;
}

describe.concurrent('the ctx config builtin', () => {
  it('[the-engine-r-08d1g] load omits unset keys without defaults, excludes extension.* silently, filters by --module, and warns on undeclared and legacy config without failing', async () => {
    const sb = stage('posix', 'config-load');
    writeModule(sb, 'modules', 'demo', {
      manifest: '# summary: demo module\n',
      files: {
        config: [
          'enabled: optional boolean default false',
          '  Enable demo behavior.',
          'token: optional string',
          '  Optional token with no default.',
          '',
        ].join('\n'),
      },
    });
    writeFileSync(
      conf(sb),
      [
        'extension.my-pkg: ./catalog/my-pkg --as=x=y',
        'search.timeout: 25',
        'demo.enabled: true',
        'session.storage.driver: posix',
        'uninstalled.setting: value',
        '',
      ].join('\n'),
    );
    writeFileSync(join(sb, '.contexture/storage.conf'), 'storage.driver: posix\n');

    const r = await run(sb, ['config', 'load']);
    expect(r.code).toBe(0);
    expect(r.stdout).toBe(`search.timeout: 25\nstorage.driver: posix (default)\ncatalog.official: ${OFFICIAL} (default)\ndemo.enabled: true\n`);
    expect(r.stdout).not.toContain('demo.token');
    expect(r.stdout).not.toContain('extension.');
    expect(r.stderr).toContain('legacy storage configuration is deprecated');
    expect(r.stderr).toContain("legacy key 'session.storage.driver' is deprecated");
    expect(r.stderr).toContain("undeclared configuration key 'uninstalled.setting'");
    expect(r.stderr).not.toContain('extension.my-pkg');

    const json = await run(sb, ['config', 'load', '--json']);
    expect(json.code).toBe(0);
    expect(JSON.parse(json.stdout)).toEqual({
      entries: [
        { namespace: 'search', key: 'timeout', full_key: 'search.timeout', value: '25', type: 'integer', source: 'config' },
        { namespace: 'storage', key: 'driver', full_key: 'storage.driver', value: 'posix', type: 'string', source: 'default' },
        { namespace: 'catalog', key: 'official', full_key: 'catalog.official', value: OFFICIAL, type: 'string', source: 'default' },
        { namespace: 'demo', key: 'enabled', full_key: 'demo.enabled', value: 'true', type: 'boolean', source: 'config' },
      ],
    });

    // Scoped --module=search should not emit false undeclared warnings for declared storage/demo keys
    const modOnly = await run(sb, ['config', 'load', '--module=search', '--json']);
    expect([modOnly.code, modOnly.stderr]).toEqual([0, '']);
    expect(JSON.parse(modOnly.stdout)).toEqual({
      entries: [{ namespace: 'search', key: 'timeout', full_key: 'search.timeout', value: '25', type: 'integer', source: 'config' }],
    });

    const badMod = await run(sb, ['config', 'load', '--module=nosuch']);
    expect(badMod.code).toBe(1);
    expect(badMod.stderr).toContain('ERR_ENTITY_NOT_FOUND');

    const emptyMod = await run(sb, ['config', 'load', '--module=']);
    expect(emptyMod.code).toBe(1);
    expect(emptyMod.stderr).toContain('--module=');
  });

  it('[the-engine-r-08d1g] get reads set values and defaults, refuses extension.<name> pointing to ctx extension list, and refuses unset/unknown keys rc 1', async () => {
    const sb = stage('posix', 'config-get');
    writeModule(sb, 'modules', 'demo', {
      manifest: '# summary: demo module\n',
      files: {
        config: 'port: optional integer min 1 default 8080\n  Port number.\nsecret: optional string\n  Optional secret.\n',
      },
    });
    writeFileSync(conf(sb), 'extension.my-pkg: my-pkg\nsearch.timeout: 30\n');

    expect((await run(sb, ['config', 'get', 'search.timeout'])).stdout).toBe('30\n');
    expect((await run(sb, ['config', 'get', 'storage.driver'])).stdout).toBe('posix\n');
    expect((await run(sb, ['config', 'get', 'demo.port'])).stdout).toBe('8080\n');

    const pkg = await run(sb, ['config', 'get', 'extension.my-pkg']);
    expect([pkg.code, pkg.stdout]).toEqual([1, '']);
    expect(pkg.stderr).toContain('ctx extension list');

    const unset = await run(sb, ['config', 'get', 'demo.secret']);
    expect([unset.code, unset.stdout]).toEqual([1, '']);
    expect(unset.stderr).toContain('ERR_ENTITY_NOT_FOUND');

    const unkKey = await run(sb, ['config', 'get', 'demo.missing']);
    expect([unkKey.code, unkKey.stdout]).toEqual([1, '']);
    expect(unkKey.stderr).toContain('ERR_SCHEMA_VIOLATION');

    const unkNs = await run(sb, ['config', 'get', 'missing.key']);
    expect([unkNs.code, unkNs.stdout]).toEqual([1, '']);
    expect(unkNs.stderr).toContain('ERR_ENTITY_NOT_FOUND');

    const badArg = await run(sb, ['config', 'get', 'nodot']);
    expect([badArg.code, badArg.stdout]).toEqual([1, '']);
    expect(badArg.stderr).toContain('ERR_INVALID_ARGUMENT');
  });
  it('schema lists core and module schemas (including aliased modules) in text and JSON and filters by namespace', async () => {
    const sb = stage('posix', 'config-schema');
    const pkg = plantPkg(sb, 'pkg-memo', 'memo');
    put(join(pkg, '.contexture/extensions/modules/memo/config'), 'limit: optional integer min 1 default 20\n  Max memos.\n');
    writeManifest(pkg);
    expect((await exec(CTX, ['extension', 'install', '--as=memo=memo2', './catalog/pkg-memo'], { cwd: sb })).code).toBe(0);

    const text = await run(sb, ['config', 'schema']);
    expect([text.code, text.stderr]).toEqual([0, '']);
    expect(text.stdout).toContain('search:\n');
    expect(text.stdout).toContain('storage:\n');
    expect(text.stdout).toContain('memo2 (alias of memo from extension pkg-memo):\n');

    const json = await run(sb, ['config', 'schema', 'memo2', '--json']);
    expect([json.code, json.stderr]).toEqual([0, '']);
    expect(JSON.parse(json.stdout)).toEqual({
      schemas: [
        {
          namespace: 'memo2',
          alias_of: 'memo',
          extension: 'pkg-memo',
          keys: [{ key: 'limit', full_key: 'memo2.limit', presence: 'optional', type: 'integer', min: 1, default: '20', description: 'Max memos.' }],
        },
      ],
    });

    const miss = await run(sb, ['config', 'schema', 'nope']);
    expect([miss.code, miss.stdout]).toEqual([1, '']);
    expect(miss.stderr).toContain('ERR_ENTITY_NOT_FOUND');
  });

});

describe.concurrent('ctx extension and the configuration owner locked writer integration', () => {
  it('install/uninstall preserves comments and unrelated keys byte-exact, and waits cleanly on config.lock', async () => {
    const sb = stage('posix', 'config-pkg-lock');
    const preset = '# header comment\nstorage.driver: posix\nsearch.timeout: 15\n\n# trailing comment\n';
    writeFileSync(conf(sb), preset);
    plantPkg(sb, 'pkg-one', 'one');
    plantPkg(sb, 'pkg-two', 'two');

    // Held live lock causes extension install write to refuse rc 2 cleanly after the native writer's 60 s wait
    const release = holdLock(sb, 'config.lock', 'live');
    const locked = await exec(CTX, ['extension', 'install', './catalog/pkg-one'], { cwd: sb, timeout: 180_000 });
    release();
    expect(locked.code).toBe(2);
    expect(locked.stderr).toContain('ERR_STORAGE_LOCKED');

    // Dead lock is broken immediately and install succeeds
    holdLock(sb, 'config.lock', 'dead');
    const inst1 = await run(sb, ['extension', 'install', './catalog/pkg-one']);
    expect(inst1.code).toBe(0);
    expect(confText(sb)).toBe(`${preset}extension.pkg-one: ./catalog/pkg-one\n`);

    // Concurrent config mutations (search config + extension install) serialize under config.lock without lost lines
    const [sRes, pRes] = await Promise.all([
      run(sb, ['search', 'config', 'set', 'timeout', '22']),
      run(sb, ['extension', 'install', './catalog/pkg-two']),
    ]);
    expect([sRes.code, pRes.code]).toEqual([0, 0]);
    const finalConf = confText(sb);
    expect(finalConf).toContain('# header comment\n');
    expect(finalConf).toContain('storage.driver: posix\n');
    expect(finalConf).toContain('search.timeout: 22\n');
    expect(finalConf).toContain('extension.pkg-one: ./catalog/pkg-one\n');
    expect(finalConf).toContain('extension.pkg-two: ./catalog/pkg-two\n');
    expect(finalConf).toContain('# trailing comment\n');

    // Uninstall removes only its extension line and keeps everything else intact
    const un1 = await run(sb, ['extension', 'uninstall', 'pkg-one']);
    expect(un1.code).toBe(0);
    expect(confText(sb)).not.toContain('extension.pkg-one');
    expect(confText(sb)).toContain('extension.pkg-two: ./catalog/pkg-two\n');
    expect(confText(sb)).toContain('search.timeout: 22\n');
  });

});
