import { accessSync, constants, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { beforeAll, describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { exec } from '../support/exec';
import { NATIVE_BINARY, PLACED } from '../support/native';
import { archiveName, assemble, SUMS, TRIPLES } from '../support/release';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { FIXTURE_PACKAGE } from '../support/stage';
import { put, treeState } from '../support/tree';

const INSTALL_SH = join(ROOT, 'install.sh');
const CATALOG = ['ast-doc-graph', 'docs-discipline', 'git', 'starter-rhythms', 'toolchain-filters'];
const SKIP_BASE = new Set(['tmp', 'AGENTS.generated.md', 'target']);

function baseExecutables(dir = join(ROOT, 'base'), rel = ''): string[] {
  const out: string[] = [];
  for (const ent of readdirSync(join(dir, rel), { withFileTypes: true })) {
    if (SKIP_BASE.has(ent.name)) continue;
    const next = rel ? join(rel, ent.name) : ent.name;
    const full = join(dir, next);
    if (ent.isDirectory()) out.push(...baseExecutables(dir, next));
    else if (ent.isFile() && (statSync(full).mode & 0o111) !== 0) out.push(next);
  }
  return out.sort();
}

function executable(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function buildCleanBaseCopy(dest: string): void {
  cpSync(join(ROOT, 'base'), join(dest, 'base'), {
    recursive: true,
    filter: (src) => {
      const rel = relative(join(ROOT, 'base'), src);
      return rel !== 'AGENTS.generated.md' && rel !== '.contexture/tmp' && !rel.startsWith('.contexture/tmp/') && rel !== '.contexture/laws/AGENTS.generated.md' && rel !== 'target' && !rel.startsWith('target/');
    },
  });
  cpSync(join(ROOT, 'extensions'), join(dest, 'extensions'), { recursive: true });
}

// driverSource: a source tree holding the payload, the catalog, and the fixture driver extension
// in it, so the installer's driver first order meets a driver extension
function driverSource(label: string): string {
  const src = sandbox(label);
  buildCleanBaseCopy(src);
  cpSync(FIXTURE_PACKAGE, join(src, 'extensions/storage-fixture'), { recursive: true });
  return src;
}

function pathWithoutGit(label: string): string {
  const bin = sandbox(label);
  for (const dir of ['/bin', '/usr/bin']) {
    if (!existsSync(dir)) continue;
    for (const name of readdirSync(dir)) {
      if (name === 'git') continue;
      const dst = join(bin, name);
      if (!existsSync(dst)) symlinkSync(join(dir, name), dst);
    }
  }
  return bin;
}

// a PATH holding every command of the POSIX folders but sha256sum, so the installer takes its
// shasum fallback: that tool escapes a path holding a backslash in its output line as Git
// Bash's GNU sha256sum does, while macOS's /sbin/sha256sum does not escape at all, so the
// fallback is the branch that can read the backslash case red on this host
function pathWithoutSha256sum(label: string): string {
  const bin = sandbox(label);
  for (const dir of ['/bin', '/usr/bin']) {
    if (!existsSync(dir)) continue;
    for (const name of readdirSync(dir)) {
      if (name === 'sha256sum') continue;
      const dst = join(bin, name);
      if (!existsSync(dst)) symlinkSync(join(dir, name), dst);
    }
  }
  return bin;
}

describe.concurrent('the root installer install.sh', () => {
  it('fresh install from local checkout stages base, strips extension tests, preserves all executables, composes laws, and cleans tmp stage', async () => {
    const sb = sandbox('install-local');
    const caller = sandbox('install-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(true);
    expect(existsSync(join(sb, 'AGENTS.generated.md'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/ONBOARDING.md'))).toBe(true);
    expect(executable(join(sb, '.contexture/ctx'))).toBe(true);

    const execs = baseExecutables();
    // the floor follows the deleted verb scripts alone: the nine write verbs and then transfer,
    // diagnose, and migrate
    // the floor follows the store, lane, and rhythm scripts deleted with their native verbs, then
    // the three run filters deleted with their native stream functions, then the private engine
    // entry deleted with its last native callers, then store-b64 and store-pack with the module
    // library
    expect(execs.length).toBeGreaterThanOrEqual(8);
    for (const rel of execs) expect(executable(join(sb, rel)), rel).toBe(true);

    const installedPlugins = readdirSync(join(sb, '.contexture/catalog'))
      .filter((n) => statSync(join(sb, '.contexture/catalog', n)).isDirectory())
      .sort();
    expect(installedPlugins).toEqual(CATALOG);
    for (const p of CATALOG) expect(existsSync(join(sb, '.contexture/catalog', p, 'tests'))).toBe(false);
    // the catalog list rides into the in-drawer catalog beside the folders it names
    expect(existsSync(join(sb, '.contexture/catalog/catalog'))).toBe(true);

    const tmpEntries = existsSync(join(sb, '.contexture/tmp')) ? readdirSync(join(sb, '.contexture/tmp')) : [];
    expect(tmpEntries.filter((e) => e.startsWith('install.'))).toEqual([]);
    expect(existsSync(join(sb, '.contexture/tmp/AGENTS.loader.md'))).toBe(false);

    expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
    const help = await ctx(sb, 'help');
    expect(help.code).toBe(0);
    for (const b of ['lane', 'rhythm', 'store', 'unit']) expect(help.stdout).toContain(`  ${b} `);
    const cat = await ctx(sb, 'extension', 'catalog', '--no-probe');
    expect(cat.code).toBe(0);
    for (const p of CATALOG) expect(cat.stdout).toContain(p);
  });

  it('fresh install from local tar.gz archives works for both GitHub-prefixed and flat archive layouts without --strip-components', async () => {
    const srcRoot = sandbox('tar-src');
    const prefixedStage = join(srcRoot, 'prefixed');
    const flatStage = join(srcRoot, 'flat');
    mkdirSync(join(prefixedStage, 'contexture-0.80.0'), { recursive: true });
    mkdirSync(flatStage, { recursive: true });
    buildCleanBaseCopy(join(prefixedStage, 'contexture-0.80.0'));
    buildCleanBaseCopy(flatStage);

    const prefixedTar = join(srcRoot, 'prefixed.tar.gz');
    const flatTar = join(srcRoot, 'flat.tar.gz');
    expect((await exec('tar', ['-czf', prefixedTar, 'contexture-0.80.0'], { cwd: prefixedStage })).code).toBe(0);
    expect((await exec('tar', ['-czf', flatTar, 'base', 'extensions'], { cwd: flatStage })).code).toBe(0);

    for (const archive of [prefixedTar, flatTar]) {
      const sb = sandbox('install-tar');
      const caller = sandbox('install-tar-caller');
      const r = await exec('sh', [INSTALL_SH, '--from', archive, '--dir', sb, '--non-interactive'], { cwd: caller });
      expect(r.code, r.stderr).toBe(0);
      expect(executable(join(sb, '.contexture/ctx'))).toBe(true);
      expect(executable(join(sb, '.contexture/storage/drivers/posix/driver'))).toBe(true);
      expect(readdirSync(join(sb, '.contexture/catalog')).filter((n) => statSync(join(sb, '.contexture/catalog', n)).isDirectory()).sort()).toEqual(CATALOG);
      expect(existsSync(join(sb, '.contexture/catalog/catalog'))).toBe(true);
      expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
    }
  });

  it('runs cleanly in a non-git workspace with git completely absent from PATH', async () => {
    const sb = sandbox('install-nogit');
    const caller = sandbox('install-nogit-caller');
    const cleanBin = pathWithoutGit('nogit-bin');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], {
      cwd: caller,
      env: { PATH: cleanBin },
    });
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(sb, 'AGENTS.generated.md'))).toBe(true);
    expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
  });

  it('preserves a pre-existing non-contexture AGENTS.md untouched and stages the loader in .contexture/tmp/AGENTS.loader.md', async () => {
    const sb = sandbox('install-preserve');
    const caller = sandbox('install-preserve-caller');
    const existing = '# My Existing Workspace Rules\n\nKeep this file intact during install.\n';
    writeFileSync(join(sb, 'AGENTS.md'), existing);

    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toBe(existing);
    expect(readFileSync(join(sb, '.contexture/tmp/AGENTS.loader.md'), 'utf8')).toBe(readFileSync(join(ROOT, 'base/AGENTS.md'), 'utf8'));
    expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
    expect(r.stdout).toContain('.contexture/tmp/AGENTS.loader.md');
    expect(r.stdout).toContain('onboard this workspace in guided mode');
    expect(r.stdout).toContain('onboard this workspace in familiar mode');
    expect(r.stdout).toContain('boots from AGENTS.md');
    expect(r.stdout).toContain('.contexture/ctx extension catalog');
  });

  it('replaces a pre-existing contexture loader AGENTS.md directly when .contexture/ctx is absent (including single-line without trailing newline)', async () => {
    const sb = sandbox('install-replace-loader');
    const caller = sandbox('install-replace-caller');
    writeFileSync(join(sb, 'AGENTS.md'), '# contexture v0.1.0: old loader');

    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toBe(readFileSync(join(ROOT, 'base/AGENTS.md'), 'utf8'));
    expect(existsSync(join(sb, '.contexture/tmp/AGENTS.loader.md'))).toBe(false);
  });

  it('refuses rc 1 when AGENTS.md is a directory without writing anything', async () => {
    const sb = sandbox('install-agents-dir');
    const caller = sandbox('install-agents-dir-caller');
    mkdirSync(join(sb, 'AGENTS.md'));

    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(r.code).toBe(1);
    expect(existsSync(join(sb, '.contexture'))).toBe(false);
  });

  it('fresh-workspace guard refuses rc 1 when .contexture/ctx already exists and points to docs/adoption.md#updating', async () => {
    const sb = sandbox('install-already');
    const caller = sandbox('install-already-caller');
    expect((await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller })).code).toBe(0);

    const again = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(again.code).toBe(1);
    expect(again.stderr).toContain('docs/adoption.md#updating');
  });

  it('the fresh-workspace guard refuses either placed name on every host: a shell era .contexture/ctx on a ctx.exe host, and a .contexture/ctx.exe here', async () => {
    const caller = sandbox('install-guard-both-caller');

    const winTarget = sandbox('install-guard-bare');
    put(join(winTarget, '.contexture/ctx'), 'shell era\n', 0o755);
    const winBefore = treeState(winTarget);
    const win = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', winTarget, '--non-interactive', '--dry-run'], {
      cwd: caller,
      env: unameShim('MINGW64_NT-10.0-19045', 'x86_64'),
    });
    expect(win.code, win.stderr).toBe(1);
    expect(win.stderr).toContain('contexture is already installed');
    expect(win.stderr).toContain('.contexture/ctx');
    expect(treeState(winTarget)).toBe(winBefore);

    const exeTarget = sandbox('install-guard-exe');
    put(join(exeTarget, '.contexture/ctx.exe'), 'windows era\n', 0o755);
    const exeBefore = treeState(exeTarget);
    const exe = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', exeTarget, '--non-interactive', '--dry-run'], { cwd: caller });
    expect(exe.code, exe.stderr).toBe(1);
    expect(exe.stderr).toContain('contexture is already installed');
    expect(exe.stderr).toContain('.contexture/ctx.exe');
    expect(treeState(exeTarget)).toBe(exeBefore);
  });

  it('sha256_of refuses when its tool cannot read the archive, so the caller prints its cannot compute the sha256 text', async () => {
    const sb = sandbox('install-sha-missing');
    const source = readFileSync(INSTALL_SH, 'utf8');
    const start = source.indexOf('sha256_of() {');
    const end = source.indexOf('\n}\n', start);
    expect(start, 'the function is in install.sh').toBeGreaterThan(-1);
    expect(end).toBeGreaterThan(start);
    writeFileSync(join(sb, 'sha256_of.sh'), source.slice(start, end + 3));
    writeFileSync(
      join(sb, 'case.sh'),
      [
        '#!/bin/sh',
        'set -u',
        'die() { rc=$1; shift; printf "install.sh: %s\\n" "$*" >&2; exit "$rc"; }',
        '. ./sha256_of.sh',
        'asset=contexture-missing.tar.gz',
        'got=$(sha256_of ./missing.tar.gz) || die 2 "cannot compute the sha256 of $asset"',
        'printf "%s\\n" "$got"',
        '',
      ].join('\n'),
    );
    const r = await exec('sh', ['case.sh'], { cwd: sb });
    expect(r.code, r.stderr).toBe(2);
    expect(r.stderr).toContain('cannot compute the sha256 of contexture-missing.tar.gz');
    expect(r.stdout).toBe('');
  });

  it('a --from source holding only the other placed name refuses before any write, naming the platform mismatch', async () => {
    const src = sandbox('install-from-other-src');
    buildCleanBaseCopy(src);
    const sb = sandbox('install-from-other');
    const caller = sandbox('install-from-other-caller');
    const before = treeState(sb);
    const r = await exec('sh', [INSTALL_SH, '--from', src, '--dir', sb, '--non-interactive'], {
      cwd: caller,
      env: unameShim('MINGW64_NT-10.0-19045', 'x86_64'),
    });
    expect(r.code, r.stderr).toBe(2);
    expect(r.stderr).toContain('holds base/.contexture/ctx, not base/.contexture/ctx.exe for this host');
    expect(treeState(sb)).toBe(before);
  });

  it('a --from source predating the extension rename refuses, naming that release\'s own installer', async () => {
    const src = sandbox('install-old-source');
    buildCleanBaseCopy(src);
    rmSync(join(src, 'extensions'), { recursive: true, force: true });
    mkdirSync(join(src, 'plugins'), { recursive: true });
    const sb = sandbox('install-old-source-target');
    const caller = sandbox('install-old-source-caller');
    const before = treeState(sb);
    const r = await exec('sh', [INSTALL_SH, '--from', src, '--dir', sb, '--non-interactive', '--dry-run'], { cwd: caller });
    expect(r.code, r.stderr).toBe(2);
    expect(r.stderr).toContain('predates the extension rename (v0.89.0)');
    expect(treeState(sb)).toBe(before);
  });

  it('a --from source missing the posix storage leaves no half-installed drawer, keeps a pre-existing .contexture, and a rerun with a good source installs', async () => {
    const src = sandbox('install-partial-src');
    buildCleanBaseCopy(src);
    rmSync(join(src, 'base/.contexture/storage'), { recursive: true, force: true });

    const sb = sandbox('install-partial');
    const caller = sandbox('install-partial-caller');
    put(join(sb, '.contexture/config'), 'record.format: 1\n');
    put(join(sb, '.contexture/keep/note'), 'the workspace keeps this\n');
    put(join(sb, '.contexture/modules/workspace-note/module'), '# summary: the workspace note module\n');
    const before = treeState(sb);

    const failed = await exec('sh', [INSTALL_SH, '--from', src, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(failed.code, failed.stderr).toBe(2);
    expect(failed.stderr).toContain('executable bit missing on posix storage driver after install');
    // the failed run put back every byte the target held and left nothing of its own
    expect(treeState(sb)).toBe(before);

    const again = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(again.code, again.stderr).toBe(0);
    expect(executable(join(sb, '.contexture/ctx'))).toBe(true);
    // a successful install merges the payload into the pre-existing drawer, keeping the module
    expect(readFileSync(join(sb, '.contexture/modules/workspace-note/module'), 'utf8')).toContain('workspace note module');
    expect(existsSync(join(sb, '.contexture/modules/unit/module'))).toBe(true);
    expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
  });

  it('a compose failure or a selected extension failure after placement leaves no half-installed drawer, and a rerun with a good source installs', async () => {
    const caller = sandbox('install-after-caller');

    const composeSrc = sandbox('install-compose-src');
    buildCleanBaseCopy(composeSrc);
    rmSync(join(composeSrc, 'base/.contexture/laws/core.md'), { force: true });

    const pluginSrc = sandbox('install-extension-src');
    buildCleanBaseCopy(pluginSrc);
    const manifest = join(pluginSrc, 'extensions/git/manifest');
    writeFileSync(manifest, readFileSync(manifest, 'utf8').replace(/^# needs: git$/m, '# needs: git\n# needs: ctx-no-such-program-installer-recovery'));

    for (const [label, from, args, rc, said] of [
      ['compose', composeSrc, [], 2, 'missing core law source'],
      ['extension', pluginSrc, ['--extensions=git'], 1, "unmet need 'ctx-no-such-program-installer-recovery'"],
    ] as const) {
      const sb = sandbox(`install-after-${label}`);
      const before = treeState(sb);
      const failed = await exec('sh', [INSTALL_SH, '--from', from, '--dir', sb, '--non-interactive', ...args], { cwd: caller });
      expect(failed.code, `${label}: ${failed.stderr}`).toBe(rc);
      expect(failed.stderr, label).toContain(said);
      expect(treeState(sb), label).toBe(before);

      const again = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
      expect(again.code, `${label}: ${again.stderr}`).toBe(0);
      expect(executable(join(sb, '.contexture/ctx')), label).toBe(true);
      expect((await ctx(sb, 'compose', '--check')).code, label).toBe(0);
    }
  });

  it('a compose failure or a selected extension failure restores a pre-existing drawer byte for byte, including its config and extensions', async () => {
    const caller = sandbox('install-seeded-caller');

    const composeSrc = sandbox('install-seeded-compose-src');
    buildCleanBaseCopy(composeSrc);
    rmSync(join(composeSrc, 'base/.contexture/laws/core.md'), { force: true });

    const pluginSrc = sandbox('install-seeded-extension-src');
    buildCleanBaseCopy(pluginSrc);
    const manifest = join(pluginSrc, 'extensions/git/manifest');
    writeFileSync(manifest, readFileSync(manifest, 'utf8').replace(/^# needs: git$/m, '# needs: git\n# needs: ctx-no-such-program-installer-recovery'));

    const seed = (sb: string): void => {
      put(join(sb, '.contexture/config'), 'record.format: 1\n');
      put(join(sb, '.contexture/extensions/old/data'), 'the pre-existing extension\n');
      put(join(sb, '.contexture/keep/note'), 'the workspace keeps this\n');
      put(join(sb, '.contexture/modules/workspace-note/module'), '# summary: the workspace note module\n');
      put(join(sb, '.contexture/ONBOARDING.md'), '# the pre-existing onboarding text\n');
    };

    for (const [label, from, args, rc, said] of [
      ['compose', composeSrc, [], 2, 'missing core law source'],
      ['extension', pluginSrc, ['--extensions=starter-rhythms,git'], 1, "unmet need 'ctx-no-such-program-installer-recovery'"],
    ] as const) {
      const sb = sandbox(`install-seeded-${label}`);
      seed(sb);
      const before = treeState(sb);
      const failed = await exec('sh', [INSTALL_SH, '--from', from, '--dir', sb, '--non-interactive', ...args], { cwd: caller });
      expect(failed.code, `${label}: ${failed.stderr}`).toBe(rc);
      expect(failed.stderr, label).toContain(said);
      expect(treeState(sb), label).toBe(before);

      const again = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive'], { cwd: caller });
      expect(again.code, `${label}: ${again.stderr}`).toBe(0);
      expect(readFileSync(join(sb, '.contexture/config'), 'utf8'), label).toBe('record.format: 1\n');
      expect(existsSync(join(sb, '.contexture/extensions/old/data')), label).toBe(true);
      expect((await ctx(sb, 'compose', '--check')).code, label).toBe(0);
    }
  });

  it('--dry-run prints the resolved plan and exits 0 without creating .contexture/ or writing any file', async () => {
    const sb = sandbox('install-dry-run');
    const caller = sandbox('install-dry-run-caller');
    writeFileSync(join(sb, 'AGENTS.md'), '# Custom project file\n');

    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive', '--extensions=git', '--dry-run'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('dry-run: fresh install plan');
    expect(r.stdout).toContain('preserve existing');
    expect(r.stdout).toContain('extensions: git');
    expect(existsSync(join(sb, '.contexture'))).toBe(false);
    expect(existsSync(join(sb, 'AGENTS.generated.md'))).toBe(false);
  });

  it('--non-interactive --extensions=starter-rhythms,git installs both packages, writes config, recomposes, and leaves zero drift', async () => {
    const sb = sandbox('install-extensions');
    const caller = sandbox('install-extensions-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive', '--extensions=starter-rhythms,git'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('starter-rhythms git');
    expect(r.stdout).not.toContain('storage driver:');

    const cfg = readFileSync(join(sb, '.contexture/config'), 'utf8');
    expect(cfg).toContain('extension.starter-rhythms:');
    expect(cfg).toContain('extension.git:');
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).toContain('@git');

    const list = await ctx(sb, 'extension', 'list');
    expect(list.code).toBe(0);
    expect(list.stdout).toContain('0 drift');
  });

  it('--non-interactive --extensions=storage-fixture (alone or after another extension) installs the driver extension first, moving the empty record into it, and closes naming the active storage driver with no activation step', { timeout: 600_000 }, async () => {
    const src = driverSource('install-fixture-src');
    const sbSolo = sandbox('install-fixture-solo');
    const caller = sandbox('install-fixture-caller');
    const rSolo = await exec('sh', [INSTALL_SH, '--from', src, '--dir', sbSolo, '--non-interactive', '--extensions=storage-fixture'], { cwd: caller, timeout: 300_000 });
    expect(rSolo.code, rSolo.stderr).toBe(0);
    expect(rSolo.stdout).toContain('extensions installed: storage-fixture');
    expect(rSolo.stdout).toContain('storage driver: fixture (its extension install moved the record into it)');
    expect(rSolo.stdout).not.toContain('store config set driver');
    expect(rSolo.stdout).not.toContain('installed: activate');
    expect(readFileSync(join(sbSolo, '.contexture/config'), 'utf8')).toContain('extension.storage-fixture:');
    expect(readFileSync(join(sbSolo, '.contexture/config'), 'utf8')).toMatch(/^storage\.driver: fixture$/m);

    const sbMulti = sandbox('install-fixture-multi');
    const rMulti = await exec('sh', [INSTALL_SH, '--from', src, '--dir', sbMulti, '--non-interactive', '--extensions=git,storage-fixture'], { cwd: caller, timeout: 300_000 });
    expect(rMulti.code, rMulti.stderr).toBe(0);
    expect(rMulti.stdout).toContain('extensions installed: storage-fixture git');
    expect(rMulti.stdout).toContain('storage driver: fixture (its extension install moved the record into it)');
    expect(rMulti.stdout).not.toContain('store config set driver');
    expect(readFileSync(join(sbMulti, '.contexture/config'), 'utf8')).toMatch(/^storage\.driver: fixture$/m);
    expect(readFileSync(join(sbMulti, '.contexture/config'), 'utf8')).toContain('extension.storage-fixture:');
    expect(readFileSync(join(sbMulti, '.contexture/config'), 'utf8')).toContain('extension.git:');
  });

  it('--non-interactive --extensions=docs-discipline installs the docs module and seeds no corpus doc, so ctx docs gate refuses the empty corpus until a first doc lands', async () => {
    const sb = sandbox('install-docs');
    const caller = sandbox('install-docs-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive', '--extensions=docs-discipline'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extensions installed: docs-discipline');
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('extension.docs-discipline:');
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).toContain('@module docs');

    expect((await ctx(sb, 'docs', 'query', 'workspace', 'conventions')).code).toBe(1);
    const index = await ctx(sb, 'docs', 'query', '--index');
    expect(index.code).toBe(1);
    expect(index.stderr).toContain('ctx docs query: the corpus is empty');
    const audit = await ctx(sb, 'docs', 'audit');
    expect(audit.code).toBe(1);
    expect(audit.stderr).toContain('the corpus is empty');
    const gate = await ctx(sb, 'docs', 'gate');
    expect(gate.code).toBe(1);
    expect(gate.stderr).toContain('ctx docs gate: the corpus is empty');
  });

  it('--non-interactive --extensions=docs-discipline,storage-fixture installs storage-fixture first, so its move finds the record empty and needs no old copy answer, and the docs corpus lives in the fixture store', { timeout: 600_000 }, async () => {
    const src = driverSource('install-fixture-docs-src');
    const sb = sandbox('install-fixture-docs');
    const caller = sandbox('install-fixture-docs-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', src, '--dir', sb, '--non-interactive', '--extensions=docs-discipline,storage-fixture'], { cwd: caller, timeout: 300_000 });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extensions installed: storage-fixture docs-discipline');
    expect(r.stdout).toContain('storage driver: fixture (its extension install moved the record into it)');
    expect(r.stdout).not.toContain('store config set driver');
    expect(r.stdout).not.toContain('installed: activate');
    const cfg = readFileSync(join(sb, '.contexture/config'), 'utf8');
    expect(cfg).toMatch(/^storage\.driver: fixture$/m);
    expect(cfg).toContain('extension.storage-fixture:');
    expect(cfg).toContain('extension.docs-discipline:');

    expect((await ctx(sb, 'store', 'config', 'get', 'driver')).stdout.trim()).toBe('fixture');
    expect((await ctx(sb, 'docs', 'query', '--index')).stderr).toContain('ctx docs query: the corpus is empty');
    mkdirSync(join(sb, 'src'));
    writeFileSync(join(sb, 'src/demo.sh'), '#!/bin/sh\n');
    const created = await ctx(sb, 'docs', 'new', 'workspace', 'demo', '--kind=capability', '--description=The demo unit.', '--sources=src/demo.sh', '--keywords=demo');
    expect(created.code, created.stderr).toBe(0);
    const demo = await ctx(sb, 'docs', 'query', 'workspace', 'demo');
    expect(demo.code, demo.stderr).toBe(0);
    expect(demo.stdout).toContain('The demo unit.');
    expect(existsSync(join(sb, '.contexture/docs'))).toBe(false);
  });

  it('--extensions=none installs core only rc 0 while invalid or unknown --extensions refuses rc 1 without installing any extension', async () => {
    const sbNone = sandbox('install-none');
    const caller = sandbox('install-none-caller');
    const ok = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbNone, '--non-interactive', '--extensions=none'], { cwd: caller });
    expect(ok.code, ok.stderr).toBe(0);
    expect(ok.stdout).not.toContain('storage driver:');
    expect(existsSync(join(sbNone, '.contexture/extensions'))).toBe(false);

    for (const bad of ['bogus', '../x', 'starter-rhythms,bogus', 'git,git', 'all', '']) {
      const sbBad = sandbox('install-bad-extension');
      const res = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbBad, '--non-interactive', `--extensions=${bad}`], { cwd: caller });
      expect(res.code, `bad --extensions=${bad}`).toBe(1);
      expect(existsSync(join(sbBad, '.contexture/extensions'))).toBe(false);
    }
  });

  it('--plugins is still accepted as the old name of --extensions', async () => {
    const sb = sandbox('install-plugins-alias');
    const caller = sandbox('install-plugins-alias-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb, '--non-interactive', '--plugins=git'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extensions installed: git');
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('extension.git:');
  });

  it('refuses unknown flags, empty --tag/--from, --tag + --from conflict, and missing --dir with rc 1, and answers --help / -h rc 0', async () => {
    const sb = sandbox('install-cli');
    const caller = sandbox('install-cli-caller');

    expect((await exec('sh', [INSTALL_SH, '--unknown-flag'], { cwd: caller })).code).toBe(1);
    expect((await exec('sh', [INSTALL_SH, '--tag=', '--dir', sb], { cwd: caller })).code).toBe(1);
    expect((await exec('sh', [INSTALL_SH, '--from=', '--dir', sb], { cwd: caller })).code).toBe(1);
    expect((await exec('sh', [INSTALL_SH, '--tag', 'v0.80.0', '--from', ROOT, '--dir', sb], { cwd: caller })).code).toBe(1);
    expect((await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', join(sb, 'does-not-exist')], { cwd: caller })).code).toBe(1);

    for (const flag of ['--help', '-h']) {
      const h = await exec('sh', [INSTALL_SH, flag], { cwd: caller });
      expect(h.code).toBe(0);
      expect(h.stdout).toContain('usage: install.sh');
    }
  });

  it('headless non-TTY without --non-interactive does not hang, prints stderr notice, and installs core only rc 0', async () => {
    const sb = sandbox('install-nontty');
    const caller = sandbox('install-nontty-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: '/nonexistent' },
    });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain('no interactive terminal; installing core only');
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
  });

  it('interactive menu via CTX_INSTALL_TTY supports info inspection, cancel/reselect, number+name selection, and Enter for core-only', async () => {
    const caller = sandbox('install-tty-caller');

    const sbPick = sandbox('install-tty-pick');
    const ttyPick = join(caller, 'tty-pick.txt');
    // catalog order: 1 ast-doc-graph, 2 docs-discipline, 3 git, 4 starter-rhythms, 5 toolchain-filters
    writeFileSync(ttyPick, 'y\ninfo git\n4\nn\nstarter-rhythms,3\ny\n');
    const picked = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbPick], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyPick },
    });
    expect(picked.code, picked.stderr).toBe(0);
    expect(picked.stdout).toContain('This will install contexture in');
    expect(picked.stdout).toContain('Adds: AGENTS.md (loader), AGENTS.generated.md (composed laws), and .contexture/');
    expect(picked.stdout).toContain('No other project files are modified; optional extensions come next only if you select them.');
    expect(picked.stdout).toContain('Proceed? [Y/n]:');
    expect(picked.stdout).toContain('Core is ready now:');
    expect(picked.stdout).toContain('Optional extensions add project capabilities');
    expect(picked.stdout).toContain('git (');
    expect(picked.stdout).toContain('Selection cancelled.');
    expect(picked.stdout).toContain('extensions installed: starter-rhythms git');
    expect(readFileSync(join(sbPick, '.contexture/config'), 'utf8')).toContain('extension.starter-rhythms:');
    expect(readFileSync(join(sbPick, '.contexture/config'), 'utf8')).toContain('extension.git:');

    const sbEnter = sandbox('install-tty-enter');
    const ttyEnter = join(caller, 'tty-enter.txt');
    writeFileSync(ttyEnter, '\n\n');
    const empty = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbEnter], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyEnter },
    });
    expect(empty.code, empty.stderr).toBe(0);
    expect(empty.stdout).toContain('extensions installed: none (core only');
    expect(existsSync(join(sbEnter, '.contexture/extensions'))).toBe(false);

    // Wildcard selection does not glob against files in the caller working directory
    const globCaller = sandbox('install-tty-glob-caller');
    writeFileSync(join(globCaller, 'git'), 'decoy');
    const ttyGlob = join(globCaller, 'tty-glob.txt');
    writeFileSync(ttyGlob, 'y\n*\n\n');
    const sbGlob = sandbox('install-tty-glob');
    const globRes = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbGlob], {
      cwd: globCaller,
      env: { CTX_INSTALL_TTY: ttyGlob },
    });
    expect(globRes.code, globRes.stderr).toBe(0);
    expect(globRes.stdout).toContain("Unknown extension selection '*'");
    expect(existsSync(join(sbGlob, '.contexture/extensions'))).toBe(false);
  });

  it('declining or EOF on Proceed? [Y/n] (including replace disposition and after invalid input) exits 0 with zero files or directories written', async () => {
    const caller = sandbox('install-decline-caller');

    const sbFresh = sandbox('install-decline-fresh');
    const ttyDecline = join(caller, 'tty-decline.txt');
    writeFileSync(ttyDecline, 'n\n');
    const freshRes = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbFresh], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyDecline },
    });
    expect(freshRes.code, freshRes.stderr).toBe(0);
    expect(freshRes.stdout).toContain('Installation cancelled.');
    expect(existsSync(join(sbFresh, '.contexture'))).toBe(false);
    expect(existsSync(join(sbFresh, 'AGENTS.md'))).toBe(false);
    expect(existsSync(join(sbFresh, 'AGENTS.generated.md'))).toBe(false);

    const sbEof = sandbox('install-decline-eof');
    const ttyEof = join(caller, 'tty-eof.txt');
    writeFileSync(ttyEof, '');
    const eofRes = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbEof], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyEof },
    });
    expect(eofRes.code, eofRes.stderr).toBe(0);
    expect(eofRes.stdout).toContain('Installation cancelled.');
    expect(existsSync(join(sbEof, '.contexture'))).toBe(false);
    expect(existsSync(join(sbEof, 'AGENTS.md'))).toBe(false);
    expect(existsSync(join(sbEof, 'AGENTS.generated.md'))).toBe(false);

    const sbReplace = sandbox('install-decline-replace');
    const oldLoader = '# contexture v0.1.0: old loader\n';
    writeFileSync(join(sbReplace, 'AGENTS.md'), oldLoader);
    const replaceRes = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbReplace], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyDecline },
    });
    expect(replaceRes.code, replaceRes.stderr).toBe(0);
    expect(replaceRes.stdout).toContain('Updates: AGENTS.md (existing loader), AGENTS.generated.md (composed laws), and adds .contexture/');
    expect(replaceRes.stdout).toContain('Installation cancelled.');
    expect(existsSync(join(sbReplace, '.contexture'))).toBe(false);
    expect(existsSync(join(sbReplace, 'AGENTS.generated.md'))).toBe(false);
    expect(readFileSync(join(sbReplace, 'AGENTS.md'), 'utf8')).toBe(oldLoader);

    const sbRetry = sandbox('install-decline-retry');
    const existing = '# Existing Rules\n\nDo not modify on cancel.\n';
    writeFileSync(join(sbRetry, 'AGENTS.md'), existing);
    const ttyRetry = join(caller, 'tty-retry.txt');
    writeFileSync(ttyRetry, 'maybe\nn\n');
    const retryRes = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbRetry], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyRetry },
    });
    expect(retryRes.code, retryRes.stderr).toBe(0);
    expect(retryRes.stdout).toContain('Preserves existing AGENTS.md untouched');
    expect(retryRes.stdout).toContain('Please enter y or n.');
    expect(retryRes.stdout).toContain('Installation cancelled.');
    expect(existsSync(join(sbRetry, '.contexture'))).toBe(false);
    expect(existsSync(join(sbRetry, 'AGENTS.generated.md'))).toBe(false);
    expect(readFileSync(join(sbRetry, 'AGENTS.md'), 'utf8')).toBe(existing);
  });

  it('accepting Proceed? [Y/n] followed by EOF at the extension menu installs core only rc 0', async () => {
    const caller = sandbox('install-menu-eof-caller');
    const sb = sandbox('install-menu-eof');
    const ttyMenuEof = join(caller, 'tty-menu-eof.txt');
    writeFileSync(ttyMenuEof, 'y\n');
    const r = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sb], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyMenuEof },
    });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('Proceed? [Y/n]:');
    expect(r.stdout).toContain('extensions installed: none (core only');
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
  });

  it('--extensions, --non-interactive, and --dry-run skip Proceed? [Y/n] and the interactive menu even when CTX_INSTALL_TTY is readable', async () => {
    const caller = sandbox('install-extensions-skip-tty-caller');
    const ttyDecline = join(caller, 'tty-n.txt');
    writeFileSync(ttyDecline, 'n\n');

    const sbPlugins = sandbox('install-extensions-skip-tty');
    const rPlugins = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbPlugins, '--extensions=git'], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyDecline },
    });
    expect(rPlugins.code, rPlugins.stderr).toBe(0);
    expect(rPlugins.stdout).not.toContain('Proceed? [Y/n]:');
    expect(rPlugins.stdout).toContain('extensions installed: git');
    expect(readFileSync(join(sbPlugins, '.contexture/config'), 'utf8')).toContain('extension.git:');

    const sbNonInt = sandbox('install-nonint-skip-tty');
    const rNonInt = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbNonInt, '--non-interactive'], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyDecline },
    });
    expect(rNonInt.code, rNonInt.stderr).toBe(0);
    expect(rNonInt.stdout).not.toContain('Proceed? [Y/n]:');
    expect(rNonInt.stdout).toContain('extensions installed: none (core only');

    const sbDry = sandbox('install-dry-skip-tty');
    const rDry = await exec('sh', [INSTALL_SH, '--from', ROOT, '--dir', sbDry, '--dry-run'], {
      cwd: caller,
      env: { CTX_INSTALL_TTY: ttyDecline },
    });
    expect(rDry.code, rDry.stderr).toBe(0);
    expect(rDry.stdout).toContain('dry-run: fresh install plan');
    expect(rDry.stdout).not.toContain('Proceed? [Y/n]:');
    expect(existsSync(join(sbDry, '.contexture'))).toBe(false);
  });
});

// the first tag whose GitHub Release carries the platform archives, and the last shell release
const TAG = 'v0.86.0';
const SHELL_TAG = 'v0.85.0';
// this machine's release platform, the archive install.sh picks here
const HOST = (
  {
    'darwin/arm64': 'aarch64-apple-darwin',
    'darwin/x64': 'x86_64-apple-darwin',
    'linux/x64': 'x86_64-unknown-linux-musl',
    'linux/arm64': 'aarch64-unknown-linux-musl',
  } as Record<string, string>
)[`${process.platform}/${process.arch}`];

const cargoVersion = (): string => readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8').match(/^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m)?.[1] ?? '';

// a folder holding a uname that answers the given system and machine, put first on PATH; given
// translated, a sysctl answering sysctl.proc_translated with it, or refusing the key when null
function unameShim(os: string, arch: string, translated?: string | null): Record<string, string> {
  const bin = sandbox('uname-shim');
  put(join(bin, 'uname'), `#!/bin/sh\ncase "$1" in -m) echo ${arch} ;; *) echo ${os} ;; esac\n`, 0o755);
  if (translated !== undefined) {
    const answer = translated === null ? `echo "sysctl: unknown oid '$2'" >&2; exit 1` : `echo ${translated}`;
    put(join(bin, 'sysctl'), `#!/bin/sh\n[ "$1 $2" = "-n sysctl.proc_translated" ] || exit 1\n${answer}\n`, 0o755);
  }
  return { PATH: `${bin}:${process.env.PATH ?? ''}` };
}

// each entry of a gzipped tar whose header, or pax record, names an owner other than uid and gid
// 0 with no account name: '<entry> <uid>:<gid>:<uname>:<gname> <pax owner records>'
function ownedEntries(tgz: string): string[] {
  const t = gunzipSync(readFileSync(tgz));
  const field = (h: Buffer, at: number, n: number): string => h.subarray(at, at + n).toString('latin1').replace(/\0[\s\S]*$/, '');
  const octal = (h: Buffer, at: number, n: number): number => parseInt(field(h, at, n).trim() || '0', 8);
  const out: string[] = [];
  for (let at = 0; at + 512 <= t.length; ) {
    const h = t.subarray(at, at + 512);
    if (h.every((b) => b === 0)) break;
    const size = octal(h, 124, 12);
    const owner = [octal(h, 108, 8), octal(h, 116, 8), field(h, 265, 32), field(h, 297, 32)].join(':');
    const type = field(h, 156, 1);
    const pax = type === 'x' || type === 'g' ? (t.subarray(at + 512, at + 512 + size).toString('latin1').match(/ (uid|gid|uname|gname)=[^\n]*/g) ?? []) : [];
    if (owner !== '0:0::' || pax.some((r) => !/^ (uid=0|gid=0|uname=|gname=)$/.test(r))) out.push(`${field(h, 0, 100)} ${owner} ${pax.join('')}`);
    at += 512 + Math.ceil(size / 512) * 512;
  }
  return out;
}

// install.sh against a repository served from a folder: its release downloads and source
// tarballs read as file:// URLs, so the download path runs with no network
const served = (repo: string, env: Record<string, string> = {}): Record<string, string> => ({ CTX_INSTALL_REPO_URL: `file://${repo}`, ...env });

(HOST ? describe.concurrent : describe.skip)('the root installer install.sh: the platform archive of a release', () => {
  let repo: string;
  beforeAll(() => {
    repo = sandbox('release-repo');
    assemble(HOST!, NATIVE_BINARY, join(repo, 'releases/download', TAG));
  });

  const copyRepo = (label: string): string => {
    const copy = sandbox(label);
    cpSync(repo, copy, { recursive: true });
    return copy;
  };

  async function expectBooted(sb: string): Promise<void> {
    for (const rel of PLACED) {
      const placed = join(sb, rel.replace(/^base\//, ''));
      expect(executable(placed), rel).toBe(true);
      expect(readFileSync(placed).equals(readFileSync(NATIVE_BINARY)), rel).toBe(true);
    }
    for (const cargo of ['Cargo.toml', 'Cargo.lock', 'crates', '.contexture/Cargo.toml', '.contexture/crates']) expect(existsSync(join(sb, cargo)), cargo).toBe(false);
    const version = await ctx(sb, '--version');
    expect(version.code, version.stderr).toBe(0);
    expect(version.stdout).toBe(`ctx ${cargoVersion()}\n`);
    expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
  }

  it(`--tag ${TAG} downloads the tag's archive for this platform and SHA256SUMS from the release, checks the sum, and installs the binary at every placed path`, async () => {
    const sb = sandbox('install-asset');
    const caller = sandbox('install-asset-caller');
    const r = await exec('sh', [INSTALL_SH, `--tag=${TAG}`, '--dir', sb, '--non-interactive'], { cwd: caller, env: served(repo) });
    expect(r.code, r.stderr).toBe(0);
    await expectBooted(sb);
    expect(readdirSync(join(sb, '.contexture/catalog')).filter((n) => statSync(join(sb, '.contexture/catalog', n)).isDirectory()).sort()).toEqual(CATALOG);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((e) => e.startsWith('install.'))).toEqual([]);
  });

  it('a target folder whose name holds a backslash still checks the release sum and installs, through the shasum fallback whose tool would escape that path as an argument', async () => {
    const sb = sandbox('install-backslash-\\-target');
    const caller = sandbox('install-backslash-caller');
    expect(sb).toContain('\\');
    // the shasum route is pinned where shasum exists, since macOS's sha256sum does not escape;
    // a host without shasum keeps its GNU sha256sum, which escapes on its own
    const hasShasum = ['/usr/bin/shasum', '/bin/shasum'].some((p) => existsSync(p));
    const env = served(repo, hasShasum ? { PATH: pathWithoutSha256sum('install-backslash-bin') } : {});
    const r = await exec('sh', [INSTALL_SH, `--tag=${TAG}`, '--dir', sb, '--non-interactive'], { cwd: caller, env });
    expect(r.code, r.stderr).toBe(0);
    await expectBooted(sb);
  });

  it('the assembled archive owns every entry by uid and gid 0 with no account name, so an extraction as root never hands the drawer to the build machine account', async () => {
    expect(ownedEntries(join(repo, 'releases/download', TAG, archiveName(HOST!)))).toEqual([]);
    const planted = sandbox('owned-planted');
    put(join(planted, 't/f'), 'x\n');
    expect((await exec('tar', ['--owner=4242', '--group=4242', '-c', '-z', '-f', join(planted, 'o.tgz'), '-C', planted, 't'], { cwd: planted })).code).toBe(0);
    expect(ownedEntries(join(planted, 'o.tgz'))).not.toEqual([]);
  });

  it('--from a local platform archive installs the binary at every placed path, and the workspace boots', async () => {
    const sb = sandbox('install-from-asset');
    const caller = sandbox('install-from-asset-caller');
    const r = await exec('sh', [INSTALL_SH, '--from', join(repo, 'releases/download', TAG, archiveName(HOST!)), '--dir', sb, '--non-interactive'], { cwd: caller });
    expect(r.code, r.stderr).toBe(0);
    await expectBooted(sb);
  });

  it('a sum that does not match the downloaded archive, or a SHA256SUMS naming no archive for this platform, refuses rc 2 and installs nothing', async () => {
    const bad = copyRepo('release-bad-sum');
    const sums = join(bad, 'releases/download', TAG, SUMS);
    writeFileSync(sums, readFileSync(sums, 'utf8').replace(/^[0-9a-f]{64}/m, '0'.repeat(64)));
    const missing = copyRepo('release-no-line');
    writeFileSync(join(missing, 'releases/download', TAG, SUMS), `${'1'.repeat(64)}  contexture-other.tar.gz\n`);
    const caller = sandbox('install-bad-sum-caller');
    for (const [from, said] of [
      [bad, `checksum mismatch for ${archiveName(HOST!)}`],
      [missing, `SHA256SUMS of ${TAG} names no ${archiveName(HOST!)}`],
    ] as const) {
      const sb = sandbox('install-bad-sum');
      const r = await exec('sh', [INSTALL_SH, `--tag=${TAG}`, '--dir', sb, '--non-interactive'], { cwd: caller, env: served(from) });
      expect(r.code, r.stderr).toBe(2);
      expect(r.stderr).toContain(said);
      expect(existsSync(join(sb, '.contexture'))).toBe(false);
      expect(existsSync(join(sb, 'AGENTS.md'))).toBe(false);
    }
  });

  it(`a platform no release ships refuses rc 1 naming the shipped platforms and ${SHELL_TAG}, the last shell release, and installs nothing`, async () => {
    const sb = sandbox('install-unshipped');
    const caller = sandbox('install-unshipped-caller');
    const r = await exec('sh', [INSTALL_SH, `--tag=${TAG}`, '--dir', sb, '--non-interactive'], { cwd: caller, env: served(repo, unameShim('FreeBSD', 'amd64')) });
    expect(r.code, r.stderr).toBe(1);
    expect(r.stderr).toContain('FreeBSD amd64');
    for (const t of TRIPLES) expect(r.stderr).toContain(t);
    expect(r.stderr).toContain(`--tag=${SHELL_TAG}`);
    expect(existsSync(join(sb, '.contexture'))).toBe(false);
  });

  it.each([
    ['Darwin', 'arm64', 'aarch64-apple-darwin'],
    ['Darwin', 'x86_64', 'x86_64-apple-darwin'],
    ['Linux', 'x86_64', 'x86_64-unknown-linux-musl'],
    ['Linux', 'aarch64', 'aarch64-unknown-linux-musl'],
    ['Linux', 'arm64', 'aarch64-unknown-linux-musl'],
  ])('uname -s %s and uname -m %s pick the archive %s from the release of a tag from v0.86.0 on', async (os, arch, triple) => {
    const caller = sandbox('install-pick-caller');
    for (const tag of [TAG, 'v0.86.3', 'v1.0.0']) {
      const sb = sandbox('install-pick');
      const r = await exec('sh', [INSTALL_SH, `--tag=${tag}`, '--dir', sb, '--dry-run'], { cwd: caller, env: served(repo, unameShim(os, arch)) });
      expect(r.code, r.stderr).toBe(0);
      expect(r.stdout).toContain(`file://${repo}/releases/download/${tag}/contexture-${triple}.tar.gz`);
    }
  });

  it('a shell under Rosetta on Apple silicon (uname -m x86_64, sysctl.proc_translated 1) picks the native aarch64-apple-darwin archive, while an untranslated shell and an Intel Mac without the key keep x86_64-apple-darwin', async () => {
    const caller = sandbox('install-rosetta-caller');
    for (const [translated, triple] of [
      ['1', 'aarch64-apple-darwin'],
      ['0', 'x86_64-apple-darwin'],
      [null, 'x86_64-apple-darwin'],
    ] as const) {
      const sb = sandbox('install-rosetta');
      const r = await exec('sh', [INSTALL_SH, `--tag=${TAG}`, '--dir', sb, '--dry-run'], { cwd: caller, env: served(repo, unameShim('Darwin', 'x86_64', translated)) });
      expect(r.code, r.stderr).toBe(0);
      expect(r.stdout, `translated ${translated}`).toContain(`file://${repo}/releases/download/${TAG}/contexture-${triple}.tar.gz`);
    }
  });

  it.each([
    ['MINGW64_NT-10.0-19045', 'x86_64', 'x86_64-pc-windows-msvc'],
    ['MSYS_NT-10.0-19045', 'x86_64', 'x86_64-pc-windows-msvc'],
    ['CYGWIN_NT-10.0-19045', 'x86_64', 'x86_64-pc-windows-msvc'],
    ['MINGW64_NT-10.0-26100', 'aarch64', 'aarch64-pc-windows-msvc'],
    ['MSYS_NT-10.0-26100', 'arm64', 'aarch64-pc-windows-msvc'],
    ['CYGWIN_NT-10.0-26100', 'aarch64', 'aarch64-pc-windows-msvc'],
  ])('uname -s %s and uname -m %s pick the Windows archive %s, with ctx.exe as the entry', async (os, arch, triple) => {
    const caller = sandbox('install-windows-pick-caller');
    for (const tag of [TAG, 'v0.86.3', 'v1.0.0']) {
      const sb = sandbox('install-windows-pick');
      const r = await exec('sh', [INSTALL_SH, `--tag=${tag}`, '--dir', sb, '--dry-run'], { cwd: caller, env: served(repo, unameShim(os, arch)) });
      expect(r.code, r.stderr).toBe(0);
      expect(r.stdout).toContain(`file://${repo}/releases/download/${tag}/contexture-${triple}.tar.gz`);
      expect(r.stdout).toContain('run .contexture/ctx.exe compose');
    }
  });

  it('the Windows archive places ctx.exe at every placed path and no bare placed name', async () => {
    const repoWin = sandbox('windows-archive');
    const out = sandbox('windows-archive-out');
    assemble('x86_64-pc-windows-msvc', NATIVE_BINARY, repoWin);
    const r = await exec('tar', ['-xzf', join(repoWin, archiveName('x86_64-pc-windows-msvc')), '-C', out], { cwd: out });
    expect(r.code, r.stderr).toBe(0);
    for (const rel of PLACED) {
      expect(existsSync(join(out, `${rel}.exe`)), rel).toBe(true);
      expect(existsSync(join(out, rel)), rel).toBe(false);
    }
  });

  it(`a tag before ${TAG} keeps its source tarball on any platform, unchecked, as before`, async () => {
    const caller = sandbox('install-shell-tag-caller');
    for (const tag of [SHELL_TAG, 'v0.9.9', 'v0.85.12']) {
      const sb = sandbox('install-shell-tag');
      const r = await exec('sh', [INSTALL_SH, `--tag=${tag}`, '--dir', sb, '--dry-run'], { cwd: caller, env: served(repo, unameShim('FreeBSD', 'amd64')) });
      expect(r.code, r.stderr).toBe(0);
      expect(r.stdout).toContain(`file://${repo}/archive/refs/tags/${tag}.tar.gz`);
    }
    const old = sandbox('release-shell-repo');
    const stage = join(old, 'stage', 'contexture-0.85.0');
    buildCleanBaseCopy(stage);
    mkdirSync(join(old, 'archive/refs/tags'), { recursive: true });
    expect((await exec('tar', ['-czf', join(old, 'archive/refs/tags', `${SHELL_TAG}.tar.gz`), 'contexture-0.85.0'], { cwd: join(old, 'stage') })).code).toBe(0);
    const sb = sandbox('install-shell-tag-real');
    const r = await exec('sh', [INSTALL_SH, `--tag=${SHELL_TAG}`, '--dir', sb, '--non-interactive'], { cwd: caller, env: served(old) });
    expect(r.code, r.stderr).toBe(0);
    expect(executable(join(sb, '.contexture/ctx'))).toBe(true);
    expect((await ctx(sb, 'compose', '--check')).code).toBe(0);
  });
});
