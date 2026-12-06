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

  it('lists the config verb in the help of a module that carries a command', async () => {
    const sb = stage('posix', 'module-config-listed');
    put(join(ctxDir(sb), 'modules/tuner/module'), '# summary: the tuner\n# command: tune bin/tune\n# config: owner\n');
    put(join(ctxDir(sb), 'modules/tuner/help/tune'), 'summary: tune the module\n');
    put(join(ctxDir(sb), 'modules/tuner/bin/tune'), '#!/bin/sh\necho tuned\n', 0o755);
    put(join(ctxDir(sb), 'modules/tuner/config'), 'level: optional integer default 2\n');
    const table = await run(sb, ['tuner', 'help']);
    expect(table.code).toBe(0);
    expect(table.stdout).toContain('  config     module configuration (load, get, set, unset, schema)');
    expect((await run(sb, ['tuner', 'tune'])).stdout).toBe('tuned\n');
    expect((await run(sb, ['tuner', 'config', 'get', 'level'])).stdout).toBe('2\n');
    expect((await run(sb, ['tuner', 'config', 'set', 'level', '5'])).code).toBe(0);
    expect((await run(sb, ['tuner', 'config', 'get', 'level'])).stdout).toBe('5\n');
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

  it('refuses the config line without its schema file, line numbered, writing nothing', async () => {
    const sb = stage('posix', 'module-config-noschema');
    put(join(ctxDir(sb), 'modules/noschema/module'), '# summary: no schema\n# command: hi bin/hi\n# config: owner\n');
    put(join(ctxDir(sb), 'modules/noschema/help/hi'), 'summary: hi\n');
    put(join(ctxDir(sb), 'modules/noschema/bin/hi'), '#!/bin/sh\necho hi\n', 0o755);
    const before = treeState(ctxDir(sb));
    const top = await run(sb, ['help']);
    expect(top.code).toBe(0);
    expect(top.stderr).toContain('skipping module noschema: line 3: the config line needs a config schema file beside the manifest');
    const attempt = await run(sb, ['noschema', 'config']);
    expect(attempt.code).toBe(1);
    expect(attempt.stderr).toContain('unknown command: noschema');
    expect(treeState(ctxDir(sb))).toBe(before);
  });

  it('refuses the config line beside a declared config command, line numbered, writing nothing', async () => {
    const sb = stage('posix', 'module-config-command');
    put(join(ctxDir(sb), 'modules/cfgcmd/module'), '# summary: own config\n# command: config bin/config\n# config: owner\n');
    put(join(ctxDir(sb), 'modules/cfgcmd/help/config'), 'summary: own config\n');
    put(join(ctxDir(sb), 'modules/cfgcmd/bin/config'), '#!/bin/sh\necho own\n', 0o755);
    put(join(ctxDir(sb), 'modules/cfgcmd/config'), 'mode: optional string\n');
    const before = treeState(ctxDir(sb));
    const top = await run(sb, ['help']);
    expect(top.code).toBe(0);
    expect(top.stderr).toContain('skipping module cfgcmd: line 3: a module declaring # config: owner cannot declare a config command');
    const attempt = await run(sb, ['cfgcmd', 'config']);
    expect(attempt.code).toBe(1);
    expect(attempt.stderr).toContain('unknown command: cfgcmd');
    expect(treeState(ctxDir(sb))).toBe(before);
  });

  it('serves the unit module receipt count: default 3, set, unset, schema, the effective read, and a bad value refused', async () => {
    const sb = stage('posix', 'module-config-unit');
    const load = await run(sb, ['unit', 'config', 'load']);
    expect([load.code, load.stdout]).toEqual([0, 'unit.receipts: 3 (default)\n']);
    expect((await run(sb, ['unit', 'config', 'get', 'receipts'])).stdout).toBe('3\n');
    expect((await run(sb, ['config', 'get', 'unit.receipts'])).stdout).toBe('3\n');
    expect((await run(sb, ['unit', 'config', 'set', 'receipts', '1'])).code).toBe(0);
    expect((await run(sb, ['unit', 'config', 'get', 'receipts'])).stdout).toBe('1\n');
    expect((await run(sb, ['config', 'get', 'unit.receipts'])).stdout).toBe('1\n');
    expect(readFileSync(conf(sb), 'utf8')).toContain('unit.receipts: 1\n');
    const bad = await run(sb, ['unit', 'config', 'set', 'receipts', '-1']);
    expect(bad.code).toBe(1);
    expect(bad.stderr).toContain('ERR_SCHEMA_VIOLATION');
    expect((await run(sb, ['unit', 'config', 'get', 'receipts'])).stdout).toBe('1\n');
    expect((await run(sb, ['unit', 'config', 'unset', 'receipts'])).code).toBe(0);
    expect((await run(sb, ['unit', 'config', 'get', 'receipts'])).stdout).toBe('3\n');
    expect((await run(sb, ['unit', 'config', 'schema'])).stdout).toBe(
      'unit:\n  receipts: optional integer min 0 default 3\n    Completion receipts that load whole, the most recently finished tasks first; older live receipts load as one line.\n',
    );
    const table = await run(sb, ['unit', 'help']);
    expect(table.stdout).toContain('  config     module configuration (load, get, set, unset, schema)');
    const help = await run(sb, ['unit', 'help', 'config']);
    expect([help.code, help.stderr]).toEqual([0, '']);
    expect(help.stdout).toContain('ctx unit config: module configuration (load, get, set, unset, schema)');
    expect(help.stdout).toContain('detail: ctx unit help config <subcommand>');
    expect((await run(sb, ['unit', 'config', '--help'])).stdout).toBe(help.stdout);
    const bare = await run(sb, ['unit', 'config']);
    expect([bare.code, bare.stderr]).toEqual([0, '']);
    expect(bare.stdout).toContain('usage: ctx unit config <subcommand> [args...]');
    expect(bare.stdout).toContain('schema [--json]       show configuration schema for unit');
  });

  it('answers no config verb for a module without the line and runs a declared config command', async () => {
    const sb = stage('posix', 'module-config-null');
    put(join(ctxDir(sb), 'modules/plain/module'), '# summary: the plain module\n# command: go bin/go\n');
    put(join(ctxDir(sb), 'modules/plain/help/go'), 'summary: go\n');
    put(join(ctxDir(sb), 'modules/plain/bin/go'), '#!/bin/sh\necho gone\n', 0o755);
    put(join(ctxDir(sb), 'modules/own/module'), '# summary: the own module\n# command: config bin/config\n');
    put(join(ctxDir(sb), 'modules/own/help/config'), 'summary: own config\n');
    put(join(ctxDir(sb), 'modules/own/bin/config'), '#!/bin/sh\necho own config\n', 0o755);
    const plain = await run(sb, ['plain', 'config']);
    expect(plain.code).toBe(1);
    expect(plain.stderr).toContain('unknown verb: config');
    const own = await run(sb, ['own', 'config']);
    expect([own.code, own.stdout, own.stderr]).toEqual([0, 'own config\n', '']);
  });
});
