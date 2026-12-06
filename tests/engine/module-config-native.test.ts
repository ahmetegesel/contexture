import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { run } from '../support/unit';
const ctxDir = (sb: string): string => join(sb, '.contexture');
const conf = (sb: string): string => join(ctxDir(sb), 'config');

function knobs(sb: string, name: string, summary = ''): void {
  put(join(ctxDir(sb), 'modules', name, 'module'), `${summary}# config: owner\n# description:\n# A module with no code.\n`);
  put(join(ctxDir(sb), 'modules', name, 'config'), 'mode: optional string one-of fast|slow default fast\n  Picks the mode.\nretries: optional integer min 1 max 9 default 3\n');
}
describe.concurrent('the module config verb', () => {
  it('answers every owner sub-verb and the help forms for a module with no code, unlisted in ctx help', async () => {
    const sb = stage('posix', 'module-config-verbs');
    knobs(sb, 'knobs');
    const top = await run(sb, ['help']);
    expect(top.code).toBe(0);
    expect(top.stdout).not.toContain('knobs');

    const table = await run(sb, ['knobs', 'config']);
    expect([table.code, table.stderr]).toEqual([0, '']);
    expect(table.stdout).toContain('usage: ctx knobs config <subcommand> [args...]');
    for (const line of [
      'load [--json]         show effective configuration for knobs',
      'get <key>             read one configuration value for knobs',
      'set <key> <value>     validate and write one configuration value for knobs',
      'unset <key>           remove one configuration value for knobs',
      'schema [--json]       show configuration schema for knobs',
    ]) expect(table.stdout).toContain(line);

    const load = await run(sb, ['knobs', 'config', 'load']);
    expect([load.code, load.stdout]).toEqual([0, 'knobs.mode: fast (default)\nknobs.retries: 3 (default)\n']);
    expect((await run(sb, ['knobs', 'config', 'get', 'mode'])).stdout).toBe('fast\n');
    expect((await run(sb, ['knobs', 'config', 'set', 'mode', 'slow'])).code).toBe(0);
    expect((await run(sb, ['knobs', 'config', 'get', 'mode'])).stdout).toBe('slow\n');
    expect((await run(sb, ['config', 'get', 'knobs.mode'])).stdout).toBe('slow\n');
    expect(readFileSync(conf(sb), 'utf8')).toContain('knobs.mode: slow\n');

    const bad = await run(sb, ['knobs', 'config', 'set', 'retries', '10']);
    expect(bad.code).toBe(1);
    expect(bad.stderr).toContain('ERR_SCHEMA_VIOLATION');
    expect((await run(sb, ['knobs', 'config', 'get', 'retries'])).stdout).toBe('3\n');
    expect((await run(sb, ['knobs', 'config', 'unset', 'retries'])).code).toBe(0);
    expect((await run(sb, ['knobs', 'config', 'get', 'retries'])).stdout).toBe('3\n');

    const schema = await run(sb, ['knobs', 'config', 'schema']);
    expect([schema.code, schema.stdout]).toEqual([
      0,
      'knobs:\n  mode: optional string one-of fast|slow default fast\n    Picks the mode.\n  retries: optional integer min 1 max 9 default 3\n',
    ]);
    const json = await run(sb, ['knobs', 'config', 'schema', '--json']);
    expect(json.code).toBe(0);
    expect(JSON.parse(json.stdout).schemas[0].keys.map((k: { full_key: string }) => k.full_key)).toEqual(['knobs.mode', 'knobs.retries']);

    const help = await run(sb, ['knobs', 'help', 'config']);
    expect(help.code).toBe(0);
    expect(help.stdout).toContain('ctx knobs config: module configuration (load, get, set, unset, schema)');
    expect(help.stdout).toContain('detail: ctx knobs help config <subcommand>');
    expect((await run(sb, ['knobs', 'config', '--help'])).stdout).toBe(help.stdout);
    const section = await run(sb, ['knobs', 'help', 'config', 'get']);
    expect([section.code, section.stdout]).toEqual([
      0,
      'ctx knobs config get: read one configuration value\n\nusage: ctx knobs config get <key>\nread one configuration value for knobs using its local key name\n',
    ]);
    expect((await run(sb, ['knobs', 'config', 'get', '-h'])).stdout).toBe(section.stdout);
    const unknown = await run(sb, ['knobs', 'config', 'bogus']);
    expect(unknown.code).toBe(1);
    expect(unknown.stderr).toContain('unknown subcommand: bogus');
  });
  it('scopes the namespace, keys, and schema to an installed alias and names the original', async () => {
    const sb = stage('posix', 'module-config-alias');
    const pkg = newPkg(sb, 'cfg-pkg');
    put(join(pkg, '.contexture/extensions/modules/memos/module'), '# config: owner\n# description:\n# A memos module with no code.\n');
    put(join(pkg, '.contexture/extensions/modules/memos/config'), 'retention: optional integer min 1 default 30\n  Days to retain.\n');
    writeManifest(pkg);
    const install = await run(sb, ['extension', 'install', pkg, '--as=memos=notes']);
    expect(install.code).toBe(0);
    expect(install.stderr).not.toContain('error');

    expect((await run(sb, ['notes', 'config', 'get', 'retention'])).stdout).toBe('30\n');
    expect((await run(sb, ['notes', 'config', 'set', 'retention', '45'])).code).toBe(0);
    expect((await run(sb, ['config', 'get', 'notes.retention'])).stdout).toBe('45\n');
    expect((await run(sb, ['notes', 'config', 'load'])).stdout).toBe('notes.retention: 45\n');
    expect((await run(sb, ['config', 'schema', 'notes'])).stdout).toBe('notes (alias of memos from extension cfg-pkg):\n  retention: optional integer min 1 default 30\n    Days to retain.\n');
    expect((await run(sb, ['notes', 'help', 'config'])).stdout).toContain('ctx notes config: module configuration');
    const original = await run(sb, ['memos', 'config']);
    expect(original.code).toBe(1);
    expect(original.stderr).toContain('unknown command: memos');
    const moduleHelp = await run(sb, ['notes', 'help']);
    expect(moduleHelp.code).toBe(1);
    expect(moduleHelp.stderr).toContain('unknown command: notes');
  });
});
