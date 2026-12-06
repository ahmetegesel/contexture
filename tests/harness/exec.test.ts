import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { inject, afterEach, beforeEach, describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { fileKey, hostPath } from '../support/keys';
import { sandbox } from '../support/sandbox';

// the Windows process environment names the OS and Node supply beside the explicit env; they
// carry no drawer, temp or cache leak, so the exact-env case allows the ones actually present
const WINDOWS_OS = [
  'COMSPEC',
  'HOMEDRIVE',
  'HOMEPATH',
  'LOGONSERVER',
  'PATHEXT',
  'PROCESSOR_ARCHITECTURE',
  'SYSTEMDRIVE',
  'SYSTEMROOT',
  'USERDOMAIN',
  'USERNAME',
  'USERPROFILE',
  'WINDIR',
];

const LEAKS: Record<string, string> = {
  CTX_ROOT: '/leak/root',
  CTX_STORAGE_DRIVER: 'fixture',
  CTX_CACHE: '/leak/cache',
  COMPACT_DISABLE: '1',
  TMPDIR: '/leak/tmp',
  TEMP: '/leak/temp',
  TMP: '/leak/tmp',
  LANG: 'en_US.UTF-8',
  LC_ALL: 'en_US.UTF-8',
};

const DUMP = 'for (const [k, v] of Object.entries(process.env)) console.log(`${k}=${v}`);';

const parse = (out: string): Record<string, string> =>
  Object.fromEntries(
    out
      .split('\n')
      .filter(Boolean)
      .map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]),
  );

describe('exec env hygiene', () => {
  const saved: Record<string, string | undefined> = {};
  beforeEach(() => {
    for (const [k, v] of Object.entries(LEAKS)) {
      saved[k] = process.env[k];
      process.env[k] = v;
    }
  });
  afterEach(() => {
    for (const [k, v] of Object.entries(saved)) {
      if (v === undefined) delete process.env[k];
      else process.env[k] = v;
    }
  });

  it('a child sees only the explicit env: PATH, HOME, USER, TZ, LC_ALL=C, a sandbox TMPDIR, TEMP and TMP, a sandbox CTX_CACHE, and the sandbox ceiling', async () => {
    const sb = sandbox('env');
    const r = await exec(process.execPath, ['-e', DUMP], { cwd: sb });
    expect(r.code, r.stderr).toBe(0);
    const env = parse(r.stdout);
    const passed = ['PATH', 'HOME', 'USER', 'TZ'].filter((k) => process.env[k] !== undefined);
    // node on macOS adds its own CoreFoundation text encoding variable to the child it starts,
    // and Windows supplies its own process environment names; the named additions are allowed,
    // every inherited leak is not
    const injected =
      process.platform === 'darwin'
        ? ['__CF_USER_TEXT_ENCODING']
        : process.platform === 'win32'
          ? WINDOWS_OS.filter((k) => env[k] !== undefined)
          : [];
    expect(Object.keys(env).sort()).toEqual([...passed, 'CTX_CEILING_DIRECTORIES', 'LC_ALL', 'TMPDIR', 'TEMP', 'TMP', 'CTX_CACHE', ...injected].sort());
    expect(env.LC_ALL).toBe('C');
    expect(env.TMPDIR).toBe(join(sb, '.contexture', 'tmp'));
    expect(env.TEMP).toBe(join(sb, '.contexture', 'tmp'));
    expect(env.TMP).toBe(join(sb, '.contexture', 'tmp'));
    expect(env.CTX_CACHE).toBe(join(sb, '.contexture', 'tmp', 'cache'));
    expect(env.CTX_CEILING_DIRECTORIES).toBe(inject('sandboxRoot'));
  });

  it('null check: the same instrument over the inherited env sees every planted leak, temp and cache included', () => {
    const env = parse(spawnSync(process.execPath, ['-e', DUMP], { encoding: 'utf8', env: process.env }).stdout);
    for (const [k, v] of Object.entries(LEAKS)) expect(env[k], k).toBe(v);
  });
});

describe('the path key normalizer', () => {
  it('a filesystem path reads as the record spelling on either host, a trailing separator dropped', () => {
    expect(fileKey('tests\\drivers\\reserved-keys.test.ts')).toBe('tests/drivers/reserved-keys.test.ts');
    expect(fileKey('tests/drivers/reserved-keys.test.ts')).toBe('tests/drivers/reserved-keys.test.ts');
    expect(fileKey('D:\\a\\contexture\\contexture\\')).toBe('D:/a/contexture/contexture');
    expect(fileKey('/Users/a/contexture/')).toBe('/Users/a/contexture');
  });

  it('a record key reads as the host path for a filesystem call on both platform parameters', () => {
    expect(hostPath('tests/drivers/reserved-keys.test.ts', 'win32')).toBe('tests\\drivers\\reserved-keys.test.ts');
    expect(hostPath('tests/drivers/reserved-keys.test.ts', 'darwin')).toBe('tests/drivers/reserved-keys.test.ts');
    expect(hostPath('/Users/a/contexture', 'linux')).toBe('/Users/a/contexture');
  });
});
