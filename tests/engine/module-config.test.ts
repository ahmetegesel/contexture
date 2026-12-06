import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { run } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');
const ctxDir = (sb: string): string => join(sb, '.contexture');
const conf = (sb: string): string => join(ctxDir(sb), 'config');

function knobs(sb: string, name: string, summary = ''): void {
  put(join(ctxDir(sb), 'modules', name, 'module'), `${summary}# config: owner\n# description:\n# A module with no code.\n`);
  put(join(ctxDir(sb), 'modules', name, 'config'), 'mode: optional string one-of fast|slow default fast\n  Picks the mode.\nretries: optional integer min 1 max 9 default 3\n');
}
describe.concurrent('the module config verb', () => {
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
