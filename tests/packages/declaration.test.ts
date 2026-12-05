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
  it('[the-engine-r22] an install writes its extension line, a path inside the workspace relative to its root, every alias the record holds; a re-install replaces it in place; every other line stays byte for byte', async () => {
    const sb = sandbox();
    writeFileSync(conf(sb), PRESET);
    pkg(sb, 'pkg-alpha');
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-alpha'])).code).toBe(0);
    expect(confText(sb)).toBe(`${PRESET}extension.pkg-alpha: ./catalog/pkg-alpha\n`);
    expect((await ctx(sb, ['extension', 'install', '--as=alpha=alpha2', './catalog/pkg-alpha'])).code).toBe(0);
    expect(confText(sb)).toBe(`${PRESET}extension.pkg-alpha: ./catalog/pkg-alpha --as=alpha=alpha2\n`);
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-alpha'])).code).toBe(0);
    expect(confText(sb)).toBe(`${PRESET}extension.pkg-alpha: ./catalog/pkg-alpha --as=alpha=alpha2\n`);
    expect(existsSync(extPath(sb, 'modules/alpha2/module'))).toBe(true);
  });

  it('[the-engine-r22] a leftover package.<name> line refuses rc 1 naming ctx migrate, before any extension verb', async () => {
    const sb = sandbox();
    writeFileSync(conf(sb), 'package.pkg-legacy: pkg-legacy\n');
    const r = await ctx(sb, ['extension', 'list']);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain('ctx migrate');
    expect(r.stderr).toContain('package.pkg-legacy');
  });

  it('[the-engine-r22] a catalog name is declared by its name, the file made when absent; an uninstall removes the line alone', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-beta');
    put(join(sb, 'extensions/pkg-gamma/README.md'), '# gamma\n');
    addModule(join(sb, 'extensions/pkg-gamma'), 'gamma');
    writeManifest(join(sb, 'extensions/pkg-gamma'));
    expect(existsSync(conf(sb))).toBe(true);
    expect((await ctx(sb, ['extension', 'install', 'pkg-gamma'])).code).toBe(0);
    expect(confText(sb)).toBe('extension.pkg-gamma: pkg-gamma\n');
    writeFileSync(conf(sb), `${PRESET}${confText(sb)}`);
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-beta'])).code).toBe(0);
    expect((await ctx(sb, ['extension', 'uninstall', 'pkg-gamma'])).code).toBe(0);
    expect(confText(sb)).toBe(`${PRESET}extension.pkg-beta: ./catalog/pkg-beta\n`);
  });

  it('[the-engine-r22] an uninstall the configuration holds no line for writes nothing: an absent file stays absent, and a file lacking the line stays byte for byte', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-delta');
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-delta'])).code).toBe(0);
    writeFileSync(conf(sb), '');
    expect((await ctx(sb, ['extension', 'uninstall', 'pkg-delta'])).code).toBe(0);
    expect(existsSync(conf(sb))).toBe(true);
    expect(confText(sb)).toBe('');
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-delta'])).code).toBe(0);
    writeFileSync(conf(sb), 'storage.driver: posix');
    expect((await ctx(sb, ['extension', 'uninstall', 'pkg-delta'])).code).toBe(0);
    expect(confText(sb)).toBe('storage.driver: posix');
  });

  it('[the-engine-r22, install/equals-form] the declarations read the one configuration grammar: an equals separator and a quoted source, single or double, list and install alike', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-eq');
    pkg(sb, 'pkg-sq', 'sq');
    writeFileSync(conf(sb), 'extension.pkg-eq = "./catalog/pkg-eq"\nextension.pkg-sq: \'./catalog/pkg-sq\'\n');
    const listed = await ctx(sb, ['extension', 'list']);
    expect(listed.code).toBe(0);
    expect(listed.stdout).toContain('pkg-eq: declared, not installed (drift)');
    expect(listed.stdout).toContain('pkg-sq: declared, not installed (drift)');
    expect(listed.stdout).toContain('extension list: 2 declared, 0 installed, 2 drift');
    const bare = await ctx(sb, ['extension', 'install']);
    expect(bare.code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/eq/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'modules/sq/module'))).toBe(true);
  });

  it('[the-engine-r22, install/equals-form] a quoted source holding a blank reads whole through the one grammar: an extension under a folder with a space lists and installs by its declared source', async () => {
    const sb = sandbox();
    pkg(sb, 'space dir/pkg-space', 'spacemod');
    writeFileSync(conf(sb), 'extension.pkg-space = "./catalog/space dir/pkg-space"\n');
    const listed = await ctx(sb, ['extension', 'list']);
    expect(listed.code).toBe(0);
    expect(listed.stdout).toContain('pkg-space: declared, not installed (drift)');
    const bare = await ctx(sb, ['extension', 'install']);
    expect(bare.code, bare.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'modules/spacemod/module'))).toBe(true);
  });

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

  it('[the-engine-r22, plugins-r6] the bare install installs every declared extension the record lacks, with its declared flags, and a second bare install prints one line and writes nothing', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-one');
    pkg(sb, 'pkg-two', 'two');
    expect((await ctx(sb, ['extension', 'install', './catalog/pkg-one'])).code).toBe(0);
    writeFileSync(conf(sb), `${confText(sb)}extension.pkg-two: ./catalog/pkg-two --as=two=second # the second one\n`);
    const bare = await ctx(sb, ['extension', 'install']);
    expect(bare.code).toBe(0);
    expect(bare.stdout).toContain('extension-install: installed pkg-two');
    expect(bare.stdout).not.toContain('installed pkg-one');
    expect(existsSync(extPath(sb, 'modules/second/module'))).toBe(true);
    expect(existsSync(recordPath(sb, 'pkg-two'))).toBe(true);
    const before = treeState(sb);
    const again = await ctx(sb, ['extension', 'install']);
    expect([again.code, again.stdout, again.stderr]).toEqual([0, 'extension install: nothing to install: every declared extension is installed\n', '']);
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22, plugins-r6] the bare install leaves a declared driver extension to an install by name, one line naming it: a feature and a driver declared install the feature alone, ctx extension list keeping the driver declared and not installed', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-feat');
    twinPkg(sb, { name: 'pkg-drv', driver: 'drv' });
    writeFileSync(conf(sb), 'extension.pkg-feat: ./catalog/pkg-feat\nextension.pkg-drv: ./catalog/pkg-drv\n');
    const bare = await ctx(sb, ['extension', 'install']);
    expect(bare.code, bare.stderr).toBe(0);
    expect(bare.stdout.split('\n')[0]).toBe(SKIPPED('pkg-drv'));
    expect(bare.stdout).toContain('extension-install: installed pkg-feat');
    expect(existsSync(recordPath(sb, 'pkg-feat'))).toBe(true);
    expect(existsSync(recordPath(sb, 'pkg-drv'))).toBe(false);
    expect(existsSync(extPath(sb, 'storage/drivers/drv'))).toBe(false);
    expect(confText(sb)).toContain('extension.pkg-drv: ./catalog/pkg-drv\n');
    expect((await ctx(sb, ['extension', 'list'])).stdout).toContain('pkg-drv: declared, not installed (drift)');
  });

  it('[the-engine-r22, plugins-r6] a bare install of a declared driver extension alone installs nothing rc 0, the nothing to install line after its skip line', async () => {
    const sb = sandbox();
    twinPkg(sb, { name: 'pkg-drv', driver: 'drv' });
    writeFileSync(conf(sb), 'extension.pkg-drv: ./catalog/pkg-drv\n');
    const before = treeState(sb);
    const r = await ctx(sb, ['extension', 'install']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, `${SKIPPED('pkg-drv')}\nextension install: nothing to install: every other declared extension is installed\n`, '']);
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] a bare install whose pending declared extension carries a manifest the reader refuses stops rc 1 naming the extension, before any install', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-ok', 'ok');
    const bad = pkg(sb, 'pkg-bad');
    writeFileSync(join(bad, 'manifest'), '# summary: a refused manifest\n# version: 1.0.0\n# kind: gadget\n# part: module modules/bad\n');
    writeFileSync(conf(sb), 'extension.pkg-ok: ./catalog/pkg-ok\nextension.pkg-bad: ./catalog/pkg-bad\n');
    const before = treeState(sb);
    const r = await ctx(sb, ['extension', 'install']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "ctx: extension install: extension.pkg-bad: malformed extension manifest: line 3: kind 'gadget' is not feature or driver\n"]);
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] a bare install with nothing declared prints one plain line rc 0 and writes nothing, and the compose never installs a declared extension', async () => {
    const sb = sandbox();
    writeFileSync(conf(sb), PRESET);
    const before = treeState(sb);
    const r = await ctx(sb, ['extension', 'install']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'extension install: no extension is declared (the workspace configuration holds no extension.<name> line)\n', '']);
    expect(treeState(sb)).toBe(before);
    pkg(sb, 'pkg-lazy');
    writeFileSync(conf(sb), `${PRESET}extension.pkg-lazy: ./catalog/pkg-lazy\n`);
    expect((await ctx(sb, ['compose'])).code).toBe(0);
    expect(existsSync(recordPath(sb, 'pkg-lazy'))).toBe(false);
    expect(existsSync(extPath(sb, 'modules/lazy'))).toBe(false);
  });

  it.each([
    ['extension.pkg-x: ./catalog/pkg-x --as=x\n', "ctx: extension install: extension.pkg-x: malformed --as '--as=x' (--as=<module>=<alias>)"],
    ['extension.pkg-x: ./catalog/pkg-x --as=x=Upper\n', "ctx: extension install: extension.pkg-x: malformed --as '--as=x=Upper': a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit"],
    ['extension.pkg-x: ./catalog/pkg-x --as=x=-dash\n', "ctx: extension install: extension.pkg-x: malformed --as '--as=x=-dash': a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit"],
    ['extension.pkg-x: ./catalog/absent\n', 'ctx: extension install: extension.pkg-x: no extension at ./catalog/absent'],
    ['extension.pkg-y: ./catalog/pkg-x\n', "ctx: extension install: extension.pkg-y names the extension 'pkg-x' at ./catalog/pkg-x"],
    ['extension.pkg-x:\n', 'ctx: extension install: extension.pkg-x declares no source'],
    ['extension.pkg-x: ./catalog/pkg-x\nextension.pkg-x: ./catalog/pkg-ok\n', "ctx: extension install: extension 'pkg-x' is declared twice in the workspace configuration"],
  ])('[the-engine-r22] a bare install refuses the declaration %j rc 1 with one line before any install, writing nothing', async (lines, line) => {
    const sb = sandbox();
    pkg(sb, 'pkg-x');
    pkg(sb, 'pkg-ok', 'ok');
    writeFileSync(conf(sb), `extension.pkg-ok: ./catalog/pkg-ok\n${lines}`);
    const before = treeState(sb);
    const r = await ctx(sb, ['extension', 'install']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', `${line}\n`]);
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] a declared install that fails stops naming the extension, the packages before it staying installed', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-first', 'first');
    pkg(sb, 'pkg-clash', 'First');
    writeFileSync(conf(sb), 'extension.pkg-first: ./catalog/pkg-first\nextension.pkg-clash: ./catalog/pkg-clash\n');
    const r = await ctx(sb, ['extension', 'install']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("extension-install: malformed module name 'First': a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit");
    expect(r.stderr).toMatch(/^ctx: extension install: the declared extension 'pkg-clash' did not install \(rc 1\); the extensions before it stay installed$/m);
    expect(existsSync(recordPath(sb, 'pkg-first'))).toBe(true);
    expect(existsSync(recordPath(sb, 'pkg-clash'))).toBe(false);
  });

  it('[the-engine-r25] the configuration\'s value readers stay undisturbed by extension lines: the resolver still takes the storage driver line', async () => {
    const sb = sandbox();
    writeFileSync(conf(sb), 'extension.pkg-z: ./catalog/pkg-z --as=z=y\nstorage.driver: nosuchdriver\n');
    const r = await exec('.contexture/storage/scripts/driver-resolver', ['resolve'], { cwd: sb });
    expect(r.code).not.toBe(0);
    expect(r.stderr).toContain('nosuchdriver');
    writeFileSync(conf(sb), 'extension.pkg-z: ./catalog/pkg-z --as=z=y\nstorage.driver: posix\n');
    const ok = await exec('.contexture/storage/scripts/driver-resolver', ['resolve'], { cwd: sb });
    expect([ok.code, ok.stdout.trim()]).toEqual([0, expect.stringMatching(/\/drivers\/posix\/driver$/)]);
  });
});

describe.concurrent('ctx extension list: the declared packages against the installed ones', () => {
  it('[the-engine-r22] names nothing declared or installed in one line rc 0', async () => {
    const r = await ctx(sandbox(), ['extension', 'list']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'extension list: no extension is declared or installed\n', '']);
  });

  it('[the-engine-r22] lists versions, modules, and aliases in name order and flags the three drifts, read only, its text naming no storage or implementation path', async () => {
    const sb = sandbox();
    pkg(sb, 'pkg-ok', 'okmod');
    pkg(sb, 'pkg-alias', 'memo');
    pkg(sb, 'pkg-stray', 'stray');
    pkg(sb, 'pkg-bumped', 'bumped');
    pkg(sb, 'pkg-old', 'old');
    for (const args of [['./catalog/pkg-ok'], ['--as=memo=memo2', './catalog/pkg-alias'], ['./catalog/pkg-stray'], ['./catalog/pkg-bumped'], ['./catalog/pkg-old']]) {
      expect((await ctx(sb, ['extension', 'install', ...args])).code).toBe(0);
    }
    writeManifest(join(sb, 'catalog/pkg-bumped'), '1.1.0');
    const rec = recordPath(sb, 'pkg-old');
    writeFileSync(rec, readFileSync(rec, 'utf8').split('\n').filter((l) => !l.startsWith('module ')).join('\n'));
    writeFileSync(conf(sb), confText(sb).split('\n').filter((l) => !l.startsWith('extension.pkg-stray:')).join('\n') + 'extension.pkg-ghost: ./catalog/pkg-ghost\n');
    const before = treeState(sb);
    const r = await ctx(sb, ['extension', 'list']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe([
      'pkg-alias: installed 1.0.0, declared; modules: memo2 (alias of memo)',
      'pkg-bumped: installed 1.0.0, declared, the declared source holds 1.1.0 (drift); modules: bumped',
      'pkg-ghost: declared, not installed (drift)',
      'pkg-ok: installed 1.0.0, declared; modules: okmod',
      'pkg-old: installed 1.0.0, declared; modules: old',
      'pkg-stray: installed 1.0.0, not declared (drift); modules: stray',
      'extension list: 5 declared, 5 installed, 3 drift',
      '',
    ].join('\n'));
    expect(r.stdout).not.toMatch(/\.contexture|\.state|\.files/);
    expect(treeState(sb)).toBe(before);
  });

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

  it('[the-engine-r22] .contexture/plugins/<name> takes precedence over ./extensions/<name> for bare declared install and list drift detection', async () => {
    const sb = sandbox();
    put(join(sb, 'extensions/pkg-shadow/README.md'), '# fallback\n');
    addModule(join(sb, 'extensions/pkg-shadow'), 'fb');
    writeManifest(join(sb, 'extensions/pkg-shadow'), '1.0.0');

    put(join(sb, '.contexture/plugins/pkg-shadow/README.md'), '# primary\n');
    addModule(join(sb, '.contexture/plugins/pkg-shadow'), 'pri');
    writeManifest(join(sb, '.contexture/plugins/pkg-shadow'), '1.2.0');

    writeFileSync(conf(sb), 'extension.pkg-shadow: pkg-shadow\n');
    const bare = await ctx(sb, ['extension', 'install']);
    expect(bare.code).toBe(0);
    expect(existsSync(extPath(sb, 'modules/pri/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'modules/fb/module'))).toBe(false);
    expect(recordText(sb, 'pkg-shadow')).toContain('version 1.2.0');

    writeManifest(join(sb, '.contexture/plugins/pkg-shadow'), '1.3.0');
    const listed = await ctx(sb, ['extension', 'list']);
    expect(listed.code).toBe(0);
    expect(listed.stdout).toContain('pkg-shadow: installed 1.2.0, declared, the declared source holds 1.3.0 (drift)');
  });
});
