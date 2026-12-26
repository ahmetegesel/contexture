import { copyFileSync, existsSync, linkSync, lstatSync, mkdirSync, readFileSync, readlinkSync, statSync, symlinkSync, unlinkSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, inject, it } from 'vitest';
import { exec } from '../support/exec';
import { catalogExt } from '../support/init-catalog';
import { NATIVE_BINARY } from '../support/native';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { RECORD_ROOT } from '../support/drawer';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';

const VERSION = readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8').match(/^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m)?.[1] ?? '';
const WINDOWS = process.platform === 'win32';
const EXE = WINDOWS ? '.exe' : '';
const shCase = caseSkip(CASE_SKIP_REASONS.sh);
const suite = describe.concurrent;

const BLOCK_LF = [
  '# contexture: begin LF line endings',
  '.contexture/** text=auto eol=lf',
  '/AGENTS.md text=auto eol=lf',
  '/AGENTS.workspace.md text=auto eol=lf',
  '/AGENTS.local.md text=auto eol=lf',
  '/CLAUDE.md text=auto eol=lf',
  '/GEMINI.md text=auto eol=lf',
  '# contexture: end LF line endings',
].join('\n') + '\n';

// the test harness and every child it starts see the sandbox root as the drawer ceiling, so the
// enclosing-drawer walk stops below the live workspace's own drawer
const ceiling = (): string => inject('sandboxRoot');

const init = (sb: string, args: readonly string[] = [], env: Record<string, string> = {}) =>
  exec(NATIVE_BINARY, ['init', ...args], { cwd: sb, env: { CTX_CEILING_DIRECTORIES: ceiling(), ...env } });

const boot = (sb: string, args: readonly string[]) =>
  exec(CTX, args, { cwd: sb, env: { CTX_CEILING_DIRECTORIES: ceiling() } });

// the one path spelling the product prints on every host: forward slashes and an uppercase drive
const spell = (p: string): string => p.replace(/\\/g, '/').replace(/^([a-z]):/, (_, d: string) => `${d.toUpperCase()}:`);

// the seven entries and the targets their links carry, relative to the drawer's runtime anchor
const ANCHOR_LINKS: readonly [string, string][] = [
  ['.contexture/storage/scripts/driver-resolver', '../../runtime'],
  ['.contexture/storage/scripts/store-data', '../../runtime'],
  ['.contexture/storage/scripts/store-clear', '../../runtime'],
  ['.contexture/storage/scripts/store-move', '../../runtime'],
  ['.contexture/storage/scripts/driver-behavior', '../../runtime'],
  ['.contexture/storage/drivers/posix/driver', '../../../runtime'],
  ['.contexture/modules/unit/scripts/data', '../../../runtime'],
];

const configText = (sb: string): string => readFileSync(join(sb, '.contexture/config'), 'utf8');
const loaderText = (sb: string): string => readFileSync(join(sb, 'AGENTS.md'), 'utf8');

suite('ctx init: the fresh workspace', () => {
  it('writes the loader, the drawer, the configuration, the onboarding and the LF block, composes, and boots', async () => {
    const sb = sandbox('init-core');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`Contexture ${VERSION} installed`);

    const loader = loaderText(sb);
    expect(loader.startsWith(`# contexture v${VERSION}`)).toBe(true);
    expect(loader).toContain('ctx compose');
    expect(loader).not.toContain('.contexture/ctx');

    expect(configText(sb).split('\n').slice(0, 3)).toEqual([
      'record.format: 2',
      `record.written-by: ${VERSION}`,
      `catalog.official: ahmetegesel/contexture/extensions@v${VERSION}`,
    ]);
    for (const rel of [
      '.contexture/laws/core.md',
      '.contexture/modules/unit/module',
      '.contexture/modules/unit/laws',
      '.contexture/modules/unit/data',
      '.contexture/modules/store/module',
      '.contexture/modules/store/laws',
      '.contexture/modules/store/data',
      '.contexture/modules/lane/module',
      '.contexture/modules/lane/laws',
      '.contexture/modules/rhythm/module',
      '.contexture/modules/rhythm/data',
      '.contexture/storage/config',
      '.contexture/ONBOARDING.md',
      'AGENTS.generated.md',
    ]) {
      expect(existsSync(join(sb, rel)), rel).toBe(true);
    }
    let born = '';
    for (const key of ['unit', 'unit/scope', 'unit/note', 'unit/wait', 'unit/finding', 'unit/entry', 'unit/lane', 'unit/lane/journal']) {
      const decl = join(sb, RECORD_ROOT, `_decl/${key}.md`);
      expect(existsSync(decl), decl).toBe(true);
      const text = readFileSync(decl, 'utf8');
      const stamp = /^_born: "([^"]+)"$/m.exec(text)?.[1] ?? '';
      expect(stamp, key).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z$/);
      if (born === '') born = stamp;
      expect(stamp, `${key} uses the init clock`).toBe(born);
      expect(text).toContain('remove: "never"');
      expect(text).toContain('_change: "not_said"');
      expect(text).toContain('_version: "1"');
    }
    expect(existsSync(join(sb, RECORD_ROOT, '_trace')), 'fresh declarations are untraced').toBe(false);
    const rhythmDecl = join(sb, '.contexture/rhythms/_decl/rhythm.md');
    expect(existsSync(rhythmDecl), rhythmDecl).toBe(true);
    const rhythmText = readFileSync(rhythmDecl, 'utf8');
    expect(rhythmText).toContain('name: "rhythm"');
    expect(rhythmText).toContain(`_born: "${born}"`);
    expect(rhythmText).toContain('remove: "never"');
    expect(existsSync(join(sb, '.contexture/rhythms/_trace')), 'fresh declarations are untraced').toBe(false);
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).toContain('@module unit');
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).not.toContain('.contexture/ctx');
    expect(readFileSync(join(sb, '.gitattributes'), 'utf8')).toBe(BLOCK_LF);
    expect(existsSync(join(sb, `.contexture/ctx${EXE}`)), 'the drawer carries no engine entry').toBe(false);

    expect((await boot(sb, ['compose', '--check'])).code).toBe(0);
    const help = await boot(sb, ['help']);
    expect(help.stdout).toContain('unit');
    expect((await boot(sb, ['unit', 'begin', 'boot', '--objective=the boot probe unit'])).code).toBe(0);
    expect((await boot(sb, ['unit', 'scope', 'begin', 'boot', 'first', '--objective=probe scope'])).code).toBe(0);
    expect((await boot(sb, ['unit', 'note', 'add', 'boot', '--what=hello'])).code).toBe(0);
    let load = '';
    for (let page = 1; page <= 4; page++) {
      const r = await boot(sb, ['unit', 'load', 'boot', ...(page === 1 ? [] : [String(page)])]);
      expect(r.code, r.stderr).toBe(0);
      load += r.stdout;
      if (load.includes('LOAD COMPLETE')) break;
    }
    expect(load).toContain('LOAD COMPLETE');
    expect(load).toContain('boot: the boot probe unit');
    expect(load).toContain('first (part of the unit): probe scope');
  });

  shCase.it('installs a local catalog shell extension and its command runs', async () => {
    const sb = sandbox('init-extension');
    catalogExt(sb, 'testext');
    const r = await init(sb, ['--extensions=testext']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('extensions installed: testext');
    expect(configText(sb)).toContain('extension.testext:');
    expect(existsSync(join(sb, '.contexture/extensions/modules/testext/module'))).toBe(true);
    const hello = await boot(sb, ['testext', 'hello']);
    expect(hello.code, hello.stderr).toBe(0);
    expect(hello.stdout).toBe('hello\n');
  });

  it('writes the host anchor shape: one link the seven follow on unix, one copy with its seven entries on Windows', async () => {
    const sb = sandbox('init-anchor');
    expect((await init(sb, ['--extensions=none'])).code).toBe(0);
    const anchor = join(sb, `.contexture/runtime${EXE}`);
    if (WINDOWS) {
      expect(lstatSync(anchor).isFile()).toBe(true);
      expect(statSync(anchor).size).toBe(statSync(CTX).size);
      for (const [rel] of ANCHOR_LINKS) {
        const at = join(sb, `${rel}${EXE}`);
        expect(lstatSync(at).isFile(), rel).toBe(true);
        expect(statSync(at).size, rel).toBe(statSync(CTX).size);
      }
      // the design's shape is one copy plus seven hard links, with plain copies as the fallback on
      // a volume that refuses them; the file index tells the two apart, and a mix is never right
      const inos = [anchor, ...ANCHOR_LINKS.map(([rel]) => join(sb, `${rel}${EXE}`))].map((p) => statSync(p).ino);
      const probe = join(sb, 'hardlink-probe');
      const probeLink = join(sb, 'hardlink-probe-link');
      put(probe, 'x\n');
      let linked = true;
      try {
        linkSync(probe, probeLink);
      } catch {
        linked = false;
      }
      if (linked) {
        expect(new Set(inos).size, 'the anchor and its seven entries are one file index').toBe(1);
      } else {
        expect(new Set(inos).size, 'the copy fallback stands as eight distinct files').toBe(8);
      }
      expect(existsSync(join(sb, '.contexture/ctx.exe')), 'the drawer carries no ctx entry').toBe(false);
    } else {
      expect(lstatSync(anchor).isSymbolicLink()).toBe(true);
      expect(readlinkSync(anchor)).toBe(CTX);
      for (const [rel, target] of ANCHOR_LINKS) {
        expect(lstatSync(join(sb, rel)).isSymbolicLink(), rel).toBe(true);
        expect(readlinkSync(join(sb, rel)), rel).toBe(target);
      }
      const written = ANCHOR_LINKS.map(([rel]) => readlinkSync(join(sb, rel)));
      const moved = join(sandbox('init-anchor-bin'), 'ctx');
      copyFileSync(CTX, moved);
      const before = ANCHOR_LINKS.map(([rel]) => statSync(join(sb, rel)).ino);
      expect(new Set(before).size, 'the seven entries resolve to the one binary').toBe(1);
      unlinkSync(anchor);
      symlinkSync(moved, anchor);
      const after = ANCHOR_LINKS.map(([rel]) => statSync(join(sb, rel)).ino);
      expect(new Set(after).size, 'the seven still resolve to one binary').toBe(1);
      expect(after[0], 'and it is the moved one').toBe(statSync(moved).ino);
      expect(after).not.toEqual(before);
      expect(ANCHOR_LINKS.map(([rel]) => readlinkSync(join(sb, rel))), 'no entry link was rewritten').toEqual(written);
    }
  });

  it('seeds the LF block into a planted .gitattributes with other lines and one already holding the block, keeping the other bytes', async () => {
    const sb = sandbox('init-lf-present');
    const original = `*.txt text\n# a comment\n${BLOCK_LF}*.bin binary\n`;
    put(join(sb, '.gitattributes'), original);
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, '.gitattributes'), 'utf8')).toBe(original);
  });

  it('creates an absent .gitattributes holding the block', async () => {
    const sb = sandbox('init-lf-absent');
    expect(existsSync(join(sb, '.gitattributes'))).toBe(false);
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, '.gitattributes'), 'utf8')).toBe(BLOCK_LF);
  });

  it('refuses a half block naming the .gitattributes and writes no workspace', async () => {
    const sb = sandbox('init-lf-half');
    put(join(sb, '.gitattributes'), '*.txt text\n# contexture: begin LF line endings\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('.gitattributes');
    expect(r.stderr).toContain('end line');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/config'))).toBe(false);
  });

  it('appends the block in a CRLF file own line ending and keeps the other bytes', async () => {
    const sb = sandbox('init-lf-crlf');
    const original = '*.txt text\r\n*.bin binary\r\n';
    put(join(sb, '.gitattributes'), original);
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    const got = readFileSync(join(sb, '.gitattributes'), 'latin1');
    expect(got.startsWith(original)).toBe(true);
    expect(got.slice(original.length)).toBe(BLOCK_LF.replace(/\n/g, '\r\n'));
  });
});

suite('ctx init: the guards', () => {
  it('refuses inside an enclosing drawer naming it', async () => {
    const root = sandbox('init-enclosing');
    const drawer = join(root, 'drawer');
    put(join(drawer, '.contexture/config'), 'record.format: 1\n');
    const target = join(drawer, 'sub');
    put(join(target, 'keep.txt'), 'x\n');
    const r = await init(target, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(spell(drawer));
    expect(r.stderr).toContain('inside');
    expect(existsSync(join(target, 'AGENTS.md'))).toBe(false);
  });

  it('refuses a target past the child-start limit, naming the limit and writing nothing', async () => {
    const sb = sandbox('init-long');
    const target = join(sb, 'a'.repeat(Math.max(1, 260 - sb.length - 1)));
    mkdirSync(target, { recursive: true });
    const r = await init(sb, [`--dir=${target}`, '--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('child-start limit of 259');
    expect(r.stderr).toContain('ERR_INVALID_ARGUMENT');
    expect(existsSync(join(target, 'AGENTS.md'))).toBe(false);
    expect(existsSync(join(target, '.contexture/config'))).toBe(false);
  });

  it('refuses a stage past the child-start limit when the target and the anchor fit', async () => {
    const sb = sandbox('init-stage-long');
    // the anchor suffix is /.contexture/runtime plus .exe on Windows; the target leaves it at 259
    // exactly so the stage, about twenty-nine characters longer, is the path the guard refuses
    const anchorSuffix = WINDOWS ? 24 : 20;
    const target = join(sb, 'a'.repeat(Math.max(1, 259 - anchorSuffix - sb.length - 1)));
    mkdirSync(target, { recursive: true });
    const r = await init(sb, [`--dir=${target}`, '--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('the init stage');
    expect(r.stderr).toContain('child-start limit of 259');
    expect(r.stderr).toContain('ERR_INVALID_ARGUMENT');
    expect(existsSync(join(target, 'AGENTS.md'))).toBe(false);
  });

  it('points a shell-era drawer at ctx migrate', async () => {
    const sb = sandbox('init-shell-era');
    put(join(sb, '.contexture/config'), 'storage.driver: posix\n');
    put(join(sb, '.contexture/ctx'), '#!/bin/sh\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('ctx migrate');
    expect(r.stderr).toContain('shell-era');
  });

  it('treats a configuration with no record.format and no runtime copy as a current drawer', async () => {
    const sb = sandbox('init-current');
    put(join(sb, '.contexture/config'), 'storage.driver: posix\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('already holds a current contexture drawer');
    expect(r.stderr).not.toContain('shell-era');
    expect(r.stderr).not.toContain('ctx migrate');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(false);
  });

  it('refuses a malformed record.format as malformed, not shell-era', async () => {
    const sb = sandbox('init-malformed');
    put(join(sb, '.contexture/config'), 'record.format: two\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("malformed record.format 'two'");
    expect(r.stderr).toContain('ERR_INVALID_ARGUMENT');
    expect(r.stderr).not.toContain('shell-era');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(false);
  });

  it('reads a machine drawer whose record.format line went missing as current, not shell-era', async () => {
    const sb = sandbox('init-nofmt');
    expect((await init(sb, ['--extensions=none'])).code).toBe(0);
    const conf = join(sb, '.contexture/config');
    put(
      conf,
      readFileSync(conf, 'utf8')
        .split('\n')
        .filter((line) => !line.startsWith('record.format:'))
        .join('\n'),
    );
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('already holds a current contexture drawer');
    expect(r.stderr).not.toContain('shell-era');
    expect(r.stderr).not.toContain('ctx migrate');
  });

  it('refuses a second init and names the engine entry beside the record format', async () => {
    const sb = sandbox('init-second');
    expect((await init(sb, ['--extensions=none'])).code).toBe(0);
    // a dev-tree convenience entry beside the machine drawer does not make init claim it has
    // nothing to set up: the format gate reads the entry as format 0, so the guard names it
    put(join(sb, '.contexture/ctx'), '#!/bin/sh\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('record format 2');
    expect(r.stderr).toContain('shell-era engine entry');
    expect(r.stderr).toContain('ctx migrate');
    expect(r.stderr).not.toContain('nothing for ctx init to set up');
  });

  it('points a shell-era drawer marked only by its executable ctx at ctx migrate', async () => {
    const sb = sandbox('init-shell-era-ctx');
    put(join(sb, '.contexture/ctx'), '#!/bin/sh\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('ctx migrate');
    expect(r.stderr).toContain('shell-era');
  });

  it('treats a configuration-less .contexture holding only payload folders as not fresh, not shell-era', async () => {
    const sb = sandbox('init-half-copy');
    put(join(sb, '.contexture/laws/core.md'), 'law\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('not a fresh workspace');
    expect(r.stderr).toContain("'laws'");
    expect(r.stderr).not.toContain('shell-era');
  });

  it('preserves a non-contexture AGENTS.md and stages the loader beside it', async () => {
    const sb = sandbox('init-preserve');
    const mine = '# my rules\n\nkeep this.\n';
    put(join(sb, 'AGENTS.md'), mine);
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toBe(mine);
    const staged = readFileSync(join(sb, '.contexture/tmp/AGENTS.loader.md'), 'utf8');
    expect(staged.startsWith(`# contexture v${VERSION}`)).toBe(true);
    expect(staged).toContain('ctx compose');
    expect(r.stdout).toContain('staged at .contexture/tmp/AGENTS.loader.md');
  });

  it('replaces an existing contexture loader', async () => {
    const sb = sandbox('init-replace');
    put(join(sb, 'AGENTS.md'), '# contexture v0.0.1: the base loader; old\n');
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    expect(loaderText(sb).startsWith(`# contexture v${VERSION}`)).toBe(true);
    expect(existsSync(join(sb, '.contexture/tmp/AGENTS.loader.md'))).toBe(false);
  });

  it('preserves a linked AGENTS.md and stages the loader', async () => {
    const outside = sandbox('init-link-outside');
    const target = join(outside, 'rules.md');
    const mine = '# linked rules\n';
    put(target, mine);
    const sb = sandbox('init-link');
    // a Windows file symlink needs a privilege a runner may lack; a hard link is the same
    // pre-existing-file shape, and the case's point is that the linked file is preserved
    if (WINDOWS) linkSync(target, join(sb, 'AGENTS.md'));
    else symlinkSync(target, join(sb, 'AGENTS.md'));
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    if (!WINDOWS) expect(lstatSync(join(sb, 'AGENTS.md')).isSymbolicLink()).toBe(true);
    expect(readFileSync(target, 'utf8')).toBe(mine);
    expect(existsSync(join(sb, '.contexture/tmp/AGENTS.loader.md'))).toBe(true);
  });

  it('refuses a .contexture/tmp link before writing outside the workspace', async () => {
    const outside = sandbox('init-tmp-link-outside');
    const sb = sandbox('init-tmp-link');
    mkdirSync(join(sb, '.contexture'), { recursive: true });
    // a junction is the unprivileged Windows directory link the guard must read as a reparse
    if (WINDOWS) symlinkSync(outside, join(sb, '.contexture/tmp'), 'junction');
    else symlinkSync(outside, join(sb, '.contexture/tmp'));
    const r = await init(sb, ['--extensions=none']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('.contexture/tmp');
    expect(r.stderr).toContain('symbolic link');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(false);
  });

  it('settles a dead run landing before the fresh-workspace guard reads the target', async () => {
    const sb = sandbox('init-settle');
    const dot = join(sb, '.contexture');
    const pid = 4_000_000_000;
    const stage = join(dot, 'tmp', `init.${pid}.0`);
    put(join(stage, 'pre/AGENTS.md'), '# my rules\n\nkeep this.\n');
    put(join(stage, 'pre/.gitattributes'), '*.txt text\n');
    put(join(dot, 'laws/core.md'), 'half landed\n');
    put(join(dot, 'config'), 'record.format: 1\n');
    put(join(dot, 'extra'), 'x\n');
    put(join(sb, 'AGENTS.md'), '# contexture v0.0.1: the base loader; old\n');
    put(join(sb, '.gitattributes'), `*.txt text\n${BLOCK_LF}`);
    put(
      join(dot, 'tmp', `init.${pid}.landed`),
      `stage: init.${pid}.0\nmoved: laws\nmoved: config\nmoved: extra\ntouched: AGENTS.md\ntouched: AGENTS.generated.md\ntouched: .gitattributes\n`,
    );
    const r = await init(sb, ['--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    // the pre-state AGENTS.md was restored, so the new run preserves it and stages the loader
    expect(readFileSync(join(sb, 'AGENTS.md'), 'utf8')).toBe('# my rules\n\nkeep this.\n');
    expect(existsSync(join(sb, '.contexture/tmp/AGENTS.loader.md'))).toBe(true);
    // the pre-existing attribute file came back and the LF seed appended the block to it
    expect(readFileSync(join(sb, '.gitattributes'), 'utf8')).toBe(`*.txt text\n${BLOCK_LF}`);
    // the moved entries were removed, so the guard read a fresh target and the run wrote its own
    expect(existsSync(join(dot, 'extra')), 'the moved entry the payload never writes is gone').toBe(false);
    expect(existsSync(join(dot, 'config'))).toBe(true);
    expect(existsSync(stage), 'the dead stage is removed').toBe(false);
    expect(existsSync(join(dot, 'tmp', `init.${pid}.landed`)), 'the landing note is removed').toBe(false);
  });
});

suite('ctx init: the flags and the pause', () => {
  it('--dry-run prints the plan and writes nothing', async () => {
    const sb = sandbox('init-dry');
    await exec(NATIVE_BINARY, ['--version'], { cwd: sb });
    const before = treeState(sb);
    const r = await init(sb, ['--dry-run', '--extensions=none']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('dry-run');
    expect(r.stdout).toContain('record.format: 2');
    expect(r.stdout).toContain(`record.written-by: ${VERSION}`);
    expect(treeState(sb)).toBe(before);
  });

  it('a declined Proceed writes nothing and exits 0', async () => {
    const sb = sandbox('init-decline');
    const tty = sandbox('init-decline-tty');
    put(join(tty, 'answer'), 'n\n');
    await exec(NATIVE_BINARY, ['--version'], { cwd: sb });
    const before = treeState(sb);
    const r = await init(sb, [], { CTX_INSTALL_TTY: join(tty, 'answer') });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('Proceed?');
    expect(r.stdout).toContain('Installation cancelled.');
    expect(treeState(sb)).toBe(before);
  });

  it('--non-interactive skips the pause and never opens the tty seam', async () => {
    const sb = sandbox('init-noninteractive');
    const r = await init(sb, ['--non-interactive'], { CTX_INSTALL_TTY: join(sb, 'no-such-tty') });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).not.toContain('Proceed?');
    expect(r.stderr).not.toContain('no interactive terminal');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(true);
    expect(configText(sb)).not.toContain('extension.');
  });

  it('falls back to core only with its notice on a headless run', async () => {
    const sb = sandbox('init-headless');
    const r = await init(sb, [], { CTX_INSTALL_TTY: join(sb, 'no-such-tty') });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain('no interactive terminal; installing core only');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(true);
    expect(configText(sb)).not.toContain('extension.');
  });

  it('accepts the old --plugins spelling and the separated --dir form', async () => {
    const sb = sandbox('init-flags');
    catalogExt(sb, 'testext', '', false);
    const r = await init(sb, ['--plugins', 'testext', '--dir', sb]);
    expect(r.code, r.stderr).toBe(0);
    expect(configText(sb)).toContain('extension.testext:');
  });

  it('a failing extension install leaves no half workspace', async () => {
    const sb = sandbox('init-failing-ext');
    catalogExt(sb, 'bad', '# needs: definitely-not-a-program\n', false);
    const r = await init(sb, ['--extensions=bad']);
    expect(r.code).not.toBe(0);
    expect(r.stderr).toContain('bad');
    expect(existsSync(join(sb, 'AGENTS.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/config'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/catalog/bad/manifest'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
  });

  it('a bare Enter at the install confirmation cancels the selection', async () => {
    const sb = sandbox('init-menu-default');
    const tty = sandbox('init-menu-default-tty');
    catalogExt(sb, 'testext', '', false);
    put(join(tty, 'answer'), 'y\n1\n\n');
    const r = await init(sb, [], { CTX_INSTALL_TTY: join(tty, 'answer') });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('Selection cancelled.');
    expect(configText(sb)).not.toContain('extension.');
  });
});
