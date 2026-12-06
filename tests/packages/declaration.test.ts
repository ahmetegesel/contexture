import { chmodSync, existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, extPath, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { twinPkg } from '../support/twin';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = () => stage('posix', 'pkg-decl');
const ctx = (sb: string, args: string[]): Promise<Run> => exec(CTX, args, { cwd: sb });
const conf = (sb: string): string => join(sb, '.contexture/config');
const confText = (sb: string): string => (existsSync(conf(sb)) ? readFileSync(conf(sb), 'utf8').replace(/^record\.format: 1\n/, '') : '');

function pkg(sb: string, name: string, module = name.replace(/^pkg-/, '')): string {
  const p = newPkg(sb, name);
  addModule(p, module);
  writeManifest(p);
  return p;
}

const PRESET = '# the workspace configuration\nstorage.driver: posix\n\n# a trailing note\n';
const SKIPPED = (name: string): string => `extension install: skipped the driver extension '${name}': a driver extension installs only by name (ctx extension install ${name}), since its install moves the record`;

describe.concurrent('the extension declaration in the workspace configuration', () => {















































































  it('[install/config-read] an unreadable configuration refuses rc 2 naming it in every verb, the drawer gate reading the format first', async () => {
    const sb = sandbox();
    put(join(sb, 'extensions/pkg-locked/README.md'), '# locked\n');
    addModule(join(sb, 'extensions/pkg-locked'), 'locked');
    writeManifest(join(sb, 'extensions/pkg-locked'), '1.0.0');
    writeFileSync(conf(sb), 'extension.pkg-locked: pkg-locked\n');
    chmodSync(conf(sb), 0o000);
    try {
      for (const args of [
        ['extension', 'list'],
        ['extension', 'catalog'],
        ['extension', 'info', 'pkg-locked'],
      ]) {
        const r = await ctx(sb, args);
        expect([r.code, r.stdout, r.stderr]).toEqual([2, '', `ctx: cannot read the workspace configuration at ${conf(sb)}; fix its permissions or contents (ERR_STORAGE_READ)\n`]);
      }
      const names = await ctx(sb, ['extension', 'catalog', '--names']);
      expect([names.code, names.stdout, names.stderr]).toEqual([2, '', `ctx: cannot read the workspace configuration at ${conf(sb)}; fix its permissions or contents (ERR_STORAGE_READ)\n`]);
    } finally {
      chmodSync(conf(sb), 0o644);
    }
  });

















































































































});

describe.concurrent('ctx extension list: the declared packages against the installed ones', () => {




































  it('[the-engine-r22] an install record area or record that exists but cannot be read refuses rc 2 with one line naming no path, never answering that nothing is installed', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-ok', 'okmod');
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-ok'])).code).toBe(0);
    const state = join(sb, '.contexture/extensions/.state');
    chmodSync(state, 0o000);
    try {
      const r = await ctx(sb, ['extension', 'list']);
      expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'ctx: extension list: the install record area cannot be read\n']);
    } finally {
      chmodSync(state, 0o755);
    }
    chmodSync(recordPath(sb, 'pkg-ok'), 0o000);
    try {
      const r = await ctx(sb, ['extension', 'list']);
      expect([r.code, r.stdout, r.stderr]).toEqual([2, '', "ctx: extension list: the install record of 'pkg-ok' cannot be read\n"]);
    } finally {
      chmodSync(recordPath(sb, 'pkg-ok'), 0o644);
    }
    expect((await ctx(sb, ['extension', 'list'])).code).toBe(0);
  });























});
