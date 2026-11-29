import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { kids, text, walk } from './walk';

const FORBID = /session\.sh|compact\.sh|session-[a-z]+\.awk|\.contexture\/scripts\/|laws\/compose(?![\w.-])|\.contexture\/engine(?![\w.-])|\.contexture\/package-(un)?install\b|plugins\/[^\s\/`'"]+\/(un)?install(?![\w.-])/;

const SURFACES = [
  'install.sh',
  'base/AGENTS.md',
  'base/.contexture/ONBOARDING.md',
  'AGENTS.workspace.md',
  'README.md',
  'docs/the-engine.md',
  'docs/units-and-lanes.md',
  'docs/the-record.md',
  'docs/adoption.md',
  'docs/rhythms.md',
  'docs/overlays.md',
  'docs/modules.md',
  'docs/plugins.md',
  'plugins/starter-rhythms/README.md',
  'plugins/toolchain-filters/README.md',
  'plugins/toolchain-filters/tests/README.md',
  'plugins/docs-discipline/README.md',
  'plugins/ast-doc-graph/README.md',
  'plugins/git/README.md',
  'tests/README.md',
];

const hits = (body: string): string[] => body.split('\n').filter((l) => FORBID.test(l));

// the law sources, every module manifest and laws file, and every shipped rhythm: the text the
// composed layer, the listing, and ctx rhythm show the agent
function lawFiles(root: string): string[] {
  const drawers = [join(root, 'base/.contexture'), ...kids(join(root, 'plugins')).map((p) => join(p, '.contexture'))];
  const named = drawers.flatMap((dir) => walk(dir)).filter((f) => /\/(laws|module)$/.test(f) || /\/rhythms\/[^/]+\.md$/.test(f));
  return [join(root, 'base/.contexture/laws/core.md'), ...named];
}
const LAWS = lawFiles(ROOT).map((f) => relative(ROOT, f));

describe.concurrent('the main-surface forbid grep: no invocable raw tool path', () => {
  it('the instrument reads a planted raw tool path and passes the ctx form', () => {
    expect(hits('run .contexture/scripts/session.sh now\nrun ctx unit load\n')).toEqual(['run .contexture/scripts/session.sh now']);
    expect(hits('compact.sh\nsession-board.awk\n')).toHaveLength(2);
  });

  it('[modules-r19] the instrument reads the composer path and passes ctx compose and a test file name that only starts with it', () => {
    expect(hits('sh .contexture/laws/compose --check\nthe laws/compose-merge test\n.contexture/ctx compose\n')).toEqual(['sh .contexture/laws/compose --check']);
  });

  it('the instrument reads the private engine entry path and passes the public config verbs and other words', () => {
    expect(hits('.contexture/engine config get search.timeout\nctx config get search.timeout\nthe engine config owner\n.contexture/engines/x\n')).toEqual(['.contexture/engine config get search.timeout']);
  });

  it('[the-engine-r22] the instrument reads the private installer paths and a plugin install script, and passes ctx package and the payload declaration', () => {
    const body = [
      'run .contexture/package-install plugins/x',
      'sh .contexture/package-uninstall x',
      'sh plugins/docs-discipline/install',
      '`sh plugins/<name>/uninstall`',
      '.contexture/ctx package install docs-discipline',
      'base/.contexture/{ctx,package-install,package-uninstall,storage}',
      'plugins/docs-discipline/installer-notes.md',
      'the install part hook at .contexture/extensions/modules/docs/install',
    ].join('\n');
    expect(hits(body)).toEqual(body.split('\n').slice(0, 4));
  });

  it('[plugins-r1] the plugin tree lists no package root install or uninstall entry', () => {
    const rootScript = /^ {2}(un)?install +/m;
    const tree = text(join(ROOT, 'docs/plugins.md')).match(/^plugins\/<name>\/\n(?: .*\n)+/m)?.[0] ?? '';
    expect(tree).toMatch(/^ {2}manifest +/m);
    expect('plugins/<name>/\n  manifest   the declaration\n  install    the installer\n').toMatch(rootScript);
    expect(tree).not.toMatch(rootScript);
  });

  it.each(SURFACES)('%s carries no raw tool path', (rel) => {
    expect(hits(text(join(ROOT, rel)))).toEqual([]);
  });

  it('the law walk reads the core law source, the builtin and plugin laws and manifests, and the shipped rhythms, above its floor', () => {
    for (const must of ['base/.contexture/laws/core.md', 'base/.contexture/modules/store/laws', 'base/.contexture/modules/unit/module', 'plugins/docs-discipline/.contexture/extensions/modules/docs/laws', 'plugins/docs-discipline/.contexture/extensions/rhythms/docs-drift.md']) {
      expect(LAWS).toContain(must);
    }
    expect(LAWS.length).toBeGreaterThanOrEqual(16);
  });

  it('a law line naming the private engine entry reads one hit', () => {
    const law = '@append @laws\n  store-data: a law\n  planted: read a setting with .contexture/engine config get search.timeout\n';
    expect(hits(law)).toEqual(['  planted: read a setting with .contexture/engine config get search.timeout']);
  });

  it.each(LAWS)('%s carries no raw tool path', (rel) => {
    expect(hits(text(join(ROOT, rel)))).toEqual([]);
  });

  it.each([
    ['help', ['help']],
    ['help --all', ['help', '--all']],
    ['unit help', ['unit', 'help']],
    ['unit help load', ['unit', 'help', 'load']],
  ])('ctx %s teaches only ctx forms', async (_form, args) => {
    const r = await ctx(stage('posix', 'forbid'), ...args);
    expect(r.code).toBe(0);
    expect(r.stdout.length).toBeGreaterThan(0);
    expect(hits(r.stdout + r.stderr)).toEqual([]);
  });
});
