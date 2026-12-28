import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { ctx } from '../support/ctx';
import { leaks } from '../support/drawer';
import { addFile, addModule, extPath, install, newPkg, recordPath } from '../support/packages';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes');


const sandbox = (label: string) => stage('posix', `pkg-cat-${label}`);

function makePkg(
  root: string,
  name: string,
  opts: {
    version?: string;
    kind?: 'feature' | 'driver';
    driver?: string;
    extraManifest?: string[];
    probe?: { body: string; mode?: number };
    installHook?: string;
    uninstallHook?: string;
  } = {},
): string {
  const p = join(root, name);
  mkdirSync(join(p, '.contexture/extensions'), { recursive: true });
  const kind = opts.kind ?? 'feature';
  const lines = [
    `# summary: summary for ${name}`,
    `# version: ${opts.version ?? '1.0.0'}`,
    `# kind: ${kind}`,
  ];
  if (kind === 'driver') {
    const drv = opts.driver ?? name;
    lines.push(`# driver: ${drv}`);
    lines.push('# format: 3');
    lines.push(`# part: driver storage/drivers/${drv}`);
    addFile(p, `storage/drivers/${drv}/driver`, '#!/bin/sh\nexit 0', 0o755);
  } else {
    addModule(p, `m-${name}`);
    lines.push(`# part: module modules/m-${name}`);
  }
  if (opts.probe) lines.push('# probe: hooks/probe');
  if (opts.extraManifest) lines.push(...opts.extraManifest.map((l) => (l.startsWith('#') ? l : `# ${l}`)));
  put(join(p, 'manifest'), lines.join('\n') + '\n');
  if (opts.probe) put(join(p, 'hooks/probe'), opts.probe.body, opts.probe.mode ?? 0o755);
  if (opts.installHook) put(join(p, 'hooks/install'), opts.installHook, 0o755);
  if (opts.uninstallHook) put(join(p, 'hooks/uninstall'), opts.uninstallHook, 0o755);
  return p;
}

describe.concurrent('ctx extension catalog', () => {
  it('[the-engine-r22] empty catalog prints plain message rc 0, empty --names, and empty --json array', async () => {
    const sb = sandbox('empty');
    const before = treeState(sb);
    const txt = await ctx(sb, 'extension', 'catalog');
    expect([txt.code, txt.stderr, txt.stdout]).toEqual([0, '', 'extension catalog: no catalog extensions found (.contexture/catalog/ and extensions/ hold none)\n']);
    const names = await ctx(sb, 'extension', 'catalog', '--names');
    expect([names.code, names.stderr, names.stdout]).toEqual([0, '', '']);
    const js = await ctx(sb, 'extension', 'catalog', '--json');
    expect([js.code, js.stderr]).toEqual([0, '']);
    expect(JSON.parse(js.stdout)).toEqual({ extensions: [] });
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] --names prints LC_ALL=C sorted names without running probes, refuses --json together and rejects extra args', async () => {
    const sb = sandbox('names');
    makePkg(join(sb, 'extensions'), 'zeta', {
      probe: { body: '#!/bin/sh\ntouch "$CTX_ROOT/probe-ran"\nexit 1\n' },
    });
    makePkg(join(sb, '.contexture/plugins'), 'alpha');
    makePkg(join(sb, 'extensions'), 'alpha');

    const r = await ctx(sb, 'extension', 'catalog', '--names');
    expect([r.code, r.stderr, r.stdout]).toEqual([0, '', 'alpha\nzeta\n']);
    expect(existsSync(join(sb, 'probe-ran'))).toBe(false);

    const conflict = await ctx(sb, 'extension', 'catalog', '--names', '--json');
    expect(conflict.code).toBe(1);
    expect(conflict.stderr).toContain('--names and --json cannot be used together');

    const extra = await ctx(sb, 'extension', 'catalog', '--names', 'extra');
    expect(extra.code).toBe(1);
    expect(extra.stderr).toContain('unexpected argument');

    const badFlag = await ctx(sb, 'extension', 'catalog', '--bogus');
    expect(badFlag.code).toBe(1);
    expect(badFlag.stderr).toContain('unknown option');
  });

  it('[the-engine-r22, plugins-r6] renders not run by default and ready, partial, unmet, error with --probe, absent probes, /dev/null stdin, installed/declared states, and shadowing with zero internal leaks', async () => {
    const sb = sandbox('states');
    const pluginsDir = join(sb, 'extensions');
    const ctxPluginsDir = join(sb, '.contexture/plugins');

    makePkg(pluginsDir, 'p-absent', {
      extraManifest: ['category: workflow', 'pitch: absent probe defaults ready'],
    });
    makePkg(pluginsDir, 'p-ready', {
      extraManifest: ['category: tools', 'needs: sh', 'tags: ok fast'],
      probe: {
        body: [
          '#!/bin/sh',
          'if [ -t 0 ] || read -r _u; then echo "stdin-open" >&2; exit 9; fi',
          'printf "all good from %s\\n" "$CTX_EXTENSION_NAME"',
          'exit 0',
          '',
        ].join('\n'),
      },
    });
    makePkg(pluginsDir, 'p-partial', {
      probe: { body: '#!/bin/sh\nprintf "optional tool missing\\n"\nexit 3\n' },
    });
    makePkg(pluginsDir, 'p-unmet', {
      extraManifest: ['needs: missing-bin'],
      probe: { body: '#!/bin/sh\nprintf "missing-bin absent\\n"\nexit 1\n' },
    });
    makePkg(pluginsDir, 'p-error', {
      probe: { body: '#!/bin/sh\nprintf "unexpected failure\\n" >&2\nexit 2\n' },
    });
    makePkg(pluginsDir, 'p-shadow', { version: '1.0.0', extraManifest: ['pitch: fallback pitch'] });
    makePkg(ctxPluginsDir, 'p-shadow', { version: '2.0.0', extraManifest: ['pitch: primary pitch'] });

    // Hidden dir, manifest-less dir (skipped silently), and malformed manifest (warned & skipped)
    mkdirSync(join(pluginsDir, '.hidden'), { recursive: true });
    mkdirSync(join(pluginsDir, 'no-manifest'), { recursive: true });
    put(join(pluginsDir, 'broken/manifest'), '# summary: broken\n# requires: nope\n');

    expect((await install(sb, 'p-ready')).code).toBe(0);
    writeFileSync(join(sb, '.contexture/config'), `${readFileSync(join(sb, '.contexture/config'), 'utf8')}extension.p-partial: p-partial\n`);

    const before = treeState(sb);
    const txt = await ctx(sb, 'extension', 'catalog');
    expect(txt.code).toBe(0);
    expect(txt.stderr).toContain("skipping 'broken'");
    expect(txt.stderr).not.toContain('.hidden');
    expect(txt.stderr).not.toContain('no-manifest');
    expect(txt.stdout).toContain('p-absent (1.0.0, feature, workflow) [not installed] [probe: ready]');
    expect(txt.stdout).toContain('p-ready (1.0.0, feature, tools) [installed 1.0.0] [probe: not run]');
    expect(txt.stdout).toContain('p-partial (1.0.0, feature) [declared, not installed] [probe: not run]');
    expect(txt.stdout).toContain('p-unmet (1.0.0, feature) [not installed] [probe: not run]');
    expect(txt.stdout).toContain('p-error (1.0.0, feature) [not installed] [probe: not run]');
    expect(txt.stdout).not.toContain('probe: rc 2: unexpected failure');
    expect(txt.stdout).toContain('p-shadow (2.0.0, feature) [not installed] [probe: ready]');
    expect(txt.stdout).toContain('primary pitch');
    expect(txt.stdout).not.toContain('fallback pitch');
    expect(txt.stdout).toContain('extension catalog: 6 extensions (1 installed, 2 ready, 0 partial, 0 unmet, 4 not run)');
    for (const line of txt.stdout.split('\n')) expect(leaks(line)).toBe(false);
    expect(treeState(sb)).toBe(before);

    const jsDefault = await ctx(sb, 'extension', 'catalog', '--json');
    expect(jsDefault.code).toBe(0);
    expect(JSON.parse(jsDefault.stdout).extensions.find((p: any) => p.name === 'p-ready').probe).toEqual({ status: 'not run', code: null, detail: '' });

    const live = await ctx(sb, 'extension', 'catalog', '--probe');
    expect(live.code).toBe(0);
    expect(live.stdout).toContain('p-absent (1.0.0, feature, workflow) [not installed] [probe: ready]');
    expect(live.stdout).toContain('p-ready (1.0.0, feature, tools) [installed 1.0.0] [probe: ready]');
    expect(live.stdout).toContain('p-partial (1.0.0, feature) [declared, not installed] [probe: partial]');
    expect(live.stdout).toContain('p-unmet (1.0.0, feature) [not installed] [probe: unmet]');
    expect(live.stdout).toContain('p-error (1.0.0, feature) [not installed] [probe: error]');
    expect(live.stdout).toContain('probe: rc 2: unexpected failure');
    expect(live.stdout).toContain('p-shadow (2.0.0, feature) [not installed] [probe: ready]');
    expect(live.stdout).toContain('extension catalog: 6 extensions (1 installed, 3 ready, 1 partial, 1 unmet, 1 error)');
    expect(treeState(sb)).toBe(before);

    const js = await ctx(sb, 'extension', 'catalog', '--probe', '--json');
    expect(js.code).toBe(0);
    const parsed = JSON.parse(js.stdout);
    expect(parsed.extensions).toHaveLength(6);
    expect(parsed.extensions.find((p: any) => p.name === 'p-shadow').version).toBe('2.0.0');
    expect(parsed.extensions.find((p: any) => p.name === 'p-ready').probe).toEqual({ status: 'ready', code: 0, detail: 'all good from p-ready' });
    expect(parsed.extensions.find((p: any) => p.name === 'p-partial').declared).toBe(true);
    expect(parsed.extensions.find((p: any) => p.name === 'p-error').probe).toEqual({ status: 'error', code: 2, detail: 'unexpected failure' });

    const skipped = await ctx(sb, 'extension', 'catalog', '--no-probe');
    expect(skipped.code).toBe(0);
    expect(skipped.stdout).toContain('extension catalog: 6 extensions (1 installed, 2 ready, 0 partial, 0 unmet, 4 not run)');
  });

  it.skipIf(ROOT_USER)('[the-engine-r22] unreadable install record area refuses rc 2', async ({ onTestFinished }) => {
    const sb = sandbox('unreadable-state');
    const p = makePkg(join(sb, 'extensions'), 'p-one');
    expect((await install(sb, p)).code).toBe(0);
    chmodPlant(extPath(sb, '.state'), 0o000, 0o755, onTestFinished);
    const r = await ctx(sb, 'extension', 'catalog');
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toContain('the install record area cannot be read');
  });
});

describe.concurrent('ctx extension info', () => {
  it('[the-engine-r22, modules-r16] inspects a catalog or path package in text and JSON, flags before or after, with zero internal leaks', async () => {
    const sb = sandbox('info');
    makePkg(join(sb, 'extensions'), 'feat', {
      version: '1.0.0',
      extraManifest: [
        'category: docs',
        'pitch: concise pitch',
        'when: when writing docs',
        'needs: awk',
        'tags: one two-three',
        'description:',
        'Line one of description.',
        'Line two of description.',
      ],
      probe: { body: '#!/bin/sh\nprintf "line 1\\nline 2\\n"\nexit 3\n' },
      installHook: '#!/bin/sh\nexit 0\n',
      uninstallHook: '#!/bin/sh\nexit 0\n',
    });
    makePkg(join(sb, '.contexture/plugins'), 'feat', {
      version: '1.2.0',
      extraManifest: ['pitch: shadowed pitch'],
      probe: { body: '#!/bin/sh\nprintf "shadow line 1\\nshadow line 2\\n"\nexit 0\n' },
      installHook: '#!/bin/sh\nexit 0\n',
    });

    expect((await install(sb, join(sb, 'extensions/feat'))).code).toBe(0);
    const txt = await ctx(sb, 'extension', 'info', 'feat');
    expect([txt.code, txt.stderr]).toEqual([0, '']);
    expect(txt.stdout).toContain('extension: feat');
    expect(txt.stdout).toContain('root: .contexture/plugins/feat');
    expect(txt.stdout).toContain('version: 1.2.0');
    expect(txt.stdout).toContain('parts (under .contexture/extensions/): module: modules/m-feat');
    expect(txt.stdout).toContain('status: installed 1.0.0, declared, catalog holds 1.2.0');
    expect(txt.stdout).toContain('probe: not run');
    expect(txt.stdout).not.toContain('shadow line 1');
    for (const line of txt.stdout.split('\n')) expect(leaks(line)).toBe(false);

    const live = await ctx(sb, 'extension', 'info', 'feat', '--probe');
    expect([live.code, live.stderr]).toEqual([0, '']);
    expect(live.stdout).toContain('probe: ready\n  shadow line 1\n  shadow line 2');
    for (const line of live.stdout.split('\n')) expect(leaks(line)).toBe(false);

    const pathTxt = await ctx(sb, 'extension', 'info', './extensions/feat', '--no-probe');
    expect([pathTxt.code, pathTxt.stderr]).toEqual([0, '']);
    expect(pathTxt.stdout).toContain('root: extensions/feat');
    expect(pathTxt.stdout).toContain('parts (under .contexture/extensions/): module: modules/m-feat');
    for (const line of pathTxt.stdout.split('\n')) expect(leaks(line)).toBe(false);

    const byPath = await ctx(sb, 'extension', 'info', '--json', '--no-probe', './extensions/feat');
    expect([byPath.code, byPath.stderr]).toEqual([0, '']);
    const parsed = JSON.parse(byPath.stdout);
    expect(parsed).toMatchObject({
      name: 'feat',
      version: '1.0.0',
      kind: 'feature',
      driver: null,
      format: null,
      category: 'docs',
      pitch: 'concise pitch',
      when: 'when writing docs',
      needs: [{ program: 'awk', range: null, found: null, met: true }],
      tags: ['one', 'two-three'],
      parts: [{ type: 'module', path: 'modules/m-feat' }],
      description: 'Line one of description.\nLine two of description.',
      installed: true,
      installed_version: '1.0.0',
      declared: true,
      lifecycle: ['probe', 'install', 'uninstall'],
      probe: { status: 'not run', code: null, lines: [] },
    });
  });

  it('[the-engine-r22, the-engine-r23] inspects a driver extension and handles error, missing, malformed, and usage refusals', async () => {
    const sb = sandbox('info-errors');
    const drv = makePkg(join(sb, 'extensions'), 'drvpkg', {
      kind: 'driver',
      driver: 'customdrv',
      probe: { body: '#!/bin/sh\necho "boom"\nexit 7\n' },
    });
    const r = await ctx(sb, 'extension', 'info', 'drvpkg');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('root: extensions/drvpkg');
    expect(r.stdout).toContain('kind: driver');
    expect(r.stdout).toContain('driver: customdrv\nformat: 3\n');
    expect(r.stdout).toContain('parts (under .contexture/extensions/): driver: storage/drivers/customdrv');
    expect(r.stdout).toContain('probe: not run');
    for (const line of r.stdout.split('\n')) expect(leaks(line)).toBe(false);

    const live = await ctx(sb, 'extension', 'info', 'drvpkg', '--probe');
    expect([live.code, live.stderr]).toEqual([0, '']);
    expect(live.stdout).toContain('probe: error (rc 7)\n  boom');
    for (const line of live.stdout.split('\n')) expect(leaks(line)).toBe(false);
    const drvJson = await ctx(sb, 'extension', 'info', 'drvpkg', '--json', '--no-probe');
    expect([drvJson.code, drvJson.stderr]).toEqual([0, '']);
    expect(JSON.parse(drvJson.stdout)).toMatchObject({ kind: 'driver', driver: 'customdrv', format: 3 });

    const multiDir = sandbox('info-multi-ext');
    const multiPkg = makePkg(multiDir, 'multi', {
      extraManifest: ['part: rhythms rhythms'],
    });
    addFile(multiPkg, 'rhythms/work.md', '@rhythm work\n  use when: always\n  activation: auto\n  1. DO: work');
    const multiR = await ctx(sb, 'extension', 'info', multiPkg);
    expect([multiR.code, multiR.stderr]).toEqual([0, '']);
    expect(multiR.stdout).toContain(`root: ${multiPkg}`);
    expect(multiR.stdout).toContain('parts (under .contexture/extensions/): module: modules/m-multi, rhythms: rhythms');
    for (const line of multiR.stdout.split('\n')) expect(leaks(line)).toBe(false);

    const multiJsonR = await ctx(sb, 'extension', 'info', '--json', multiPkg);
    expect([multiJsonR.code, multiJsonR.stderr]).toEqual([0, '']);
    const multiJson = JSON.parse(multiJsonR.stdout);
    expect(multiJson.parts).toEqual([
      { type: 'module', path: 'modules/m-multi' },
      { type: 'rhythms', path: 'rhythms' },
    ]);
    expect(Object.prototype.hasOwnProperty.call(multiJson, 'root')).toBe(false);

    const prefixWrap = sandbox('info-prefix-wrap');
    const wsFoo = join(prefixWrap, 'foo');
    cpSync(sb, wsFoo, { recursive: true });
    const sibPkg = makePkg(join(prefixWrap, 'foobar'), 'sibpkg');
    const sibR = await ctx(wsFoo, 'extension', 'info', sibPkg, '--no-probe');
    expect([sibR.code, sibR.stderr]).toEqual([0, '']);
    expect(sibR.stdout).toContain(`root: ${sibPkg}`);
    expect(sibR.stdout).not.toContain('root: bar/');
    for (const line of sibR.stdout.split('\n')) expect(leaks(line)).toBe(false);

    makePkg(join(wsFoo, 'extensions'), 'slashpkg');
    const slashR = await ctx(wsFoo, 'extension', 'info', './extensions/slashpkg/', '--no-probe');
    expect([slashR.code, slashR.stderr]).toEqual([0, '']);
    expect(slashR.stdout).toContain('root: extensions/slashpkg');
    for (const line of slashR.stdout.split('\n')) expect(leaks(line)).toBe(false);

    put(join(sb, '.contexture/config'), 'catalog.official: none\n');
    expect((await ctx(sb, 'extension', 'info')).code).toBe(1);
    expect((await ctx(sb, 'extension', 'info', '--bad')).code).toBe(1);
    expect((await ctx(sb, 'extension', 'info', 'drvpkg', 'extra')).code).toBe(1);
    expect((await ctx(sb, 'extension', 'info', 'absent')).code).toBe(1);
    expect((await ctx(sb, 'extension', 'info', './extensions/absent')).code).toBe(1);

    const bad = newPkg(sb, 'badinfo');
    put(join(bad, 'manifest'), '# summary: s\n# requires: nope\n');
    const badR = await ctx(sb, 'extension', 'info', bad);
    expect(badR.code).toBe(1);
    expect(badR.stderr).toContain('malformed extension manifest');
    expect(drv).toBeTruthy();
  });

  it.skipIf(ROOT_USER)('[the-engine-r22] unreadable install record refuses rc 2 on info', async ({ onTestFinished }) => {
    const sb = sandbox('info-unreadable');
    const p = makePkg(join(sb, 'extensions'), 'p-info');
    expect((await install(sb, p)).code).toBe(0);
    chmodPlant(recordPath(sb, 'p-info'), 0o000, 0o644, onTestFinished);
    const r = await ctx(sb, 'extension', 'info', 'p-info');
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toContain("the install record of 'p-info' cannot be read");
  });
});
