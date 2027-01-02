import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fileKey } from '../support/keys';
import { ROOT } from '../support/root';
import { text, walk } from './walk';

// The extension vocabulary census: the installable unit is an extension, the command is ctx
// extension, the declaration key is extension.<name>, and the repository folder is extensions/.
// The old words survive only where they are another meaning: the private reader and its answers,
// the install record, the ctx migrate message, the TypeScript package meaning, the CHANGELOG
// history, the pre-v0.60 plugin home, the Updating mapping, and the plugin-versions check name.

interface Rule {
  reason: string;
  re: RegExp;
}

const FORBID: readonly Rule[] = [
  { reason: 'ctx package', re: /\bctx package\b/ },
  { reason: 'a concrete package.<name> key', re: /\bpackage\.[a-z0-9][a-z0-9-]*\s*:/ },
  { reason: 'a plugins/ path', re: /(^|[^\w.-])plugins\// },
  { reason: 'the word plugin', re: /\bplugins?\b/i },
  { reason: 'the retired CTX_PACKAGE_ROOT, NAME, or VERSION variable', re: /\bCTX_PACKAGE_(?:ROOT|NAME|VERSION)\b/ },
];

// the two tokens whose name is kept: the old installer flag and the governance check's name
const MASK: readonly [RegExp, string][] = [
  [/--plugins\b/g, '--old-flag'],
  [/plugin-versions\b/g, 'old-check'],
];

interface Allow {
  key: RegExp;
  line: RegExp;
  reason: string;
}

const ALLOW: readonly Allow[] = [
  { key: /^CHANGELOG\.md$/, line: /.*/, reason: 'the CHANGELOG history' },
  { key: /^docs\/adoption\.md$/, line: /^\*\*Updating past the extension rename \(v0\.89\.0\)\.\*\*/, reason: 'the Updating pre-v0.89.0 mapping' },
  { key: /^docs\/adoption\.md$/, line: /plugins\/\*\/\.contexture/, reason: 'the pre-v0.60 plugin home' },
  { key: /^docs\/adoption\.md$/, line: /\.contexture\/plugins\/` in earlier workspaces/, reason: 'the earlier in-drawer catalog home' },
  { key: /help\/header$/, line: /workspace plugins/, reason: 'the corpus doc slug, moving at the release sweep' },
  { key: /^install\.ps1$/, line: /^\s*'plugins' \{/, reason: 'the PowerShell installer parser keeps the old -plugins flag' },
  { key: /^base\/crates\/engine\/src\/ctx\.rs$/, line: /ctx package retired: use ctx extension/, reason: "the retired command's own message" },
  { key: /^tests\/README\.md$/, line: /harness-plugins/, reason: 'the OpenCode plugin suite, outside the contexture extension vocabulary' },
  { key: /^docs\/testing\.md$/, line: /the `harness-plugins` bun suite/, reason: 'the OpenCode plugin suite, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.93\.0 is a minor release of the OpenCode plugin/, reason: 'the OpenCode plugin release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.93\.1 is a patch release of the OpenCode plugin/, reason: 'the OpenCode plugin patch release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.94\.0 is a minor release of the OpenCode plugin/, reason: 'the OpenCode plugin release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.94\.1 is a patch release of the OpenCode plugin/, reason: 'the OpenCode plugin patch release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.94\.2 is a patch release of the OpenCode plugin/, reason: 'the OpenCode plugin patch release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.94\.3 is a patch release of the OpenCode plugin/, reason: 'the OpenCode plugin patch release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.94\.4 is a patch release of the OpenCode plugin/, reason: 'the OpenCode plugin patch release note, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.96\.0 is a minor release of the base engine/, reason: 'the v0.96.0 release note naming the OpenCode plugin card and deployment, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.97\.0 is a minor release that moves the record/, reason: 'the v0.97.0 release note naming the OpenCode plugin inert on the new record, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /v0\.98\.0 is a minor release/, reason: 'the v0.98.0 release note naming the OpenCode plugin default and deployment, outside the contexture extension vocabulary' },
  { key: /^docs\/adoption\.md$/, line: /The plugin and the Windows tags/, reason: 'the v0.97.0 release note naming the OpenCode plugin deployment and the Windows tags, outside the contexture extension vocabulary' },
];

// The other meanings the allow list names, each proved present in the file that owns it.
const MEANINGS: readonly { name: string; file: string; re: RegExp }[] = [
  { name: 'ctx _package', file: 'docs/modules.md', re: /ctx _package/ },
  { name: 'the private hook answers', file: 'docs/modules.md', re: /CTX_PACKAGE_AS/ },
  { name: 'package-file', file: 'base/crates/engine/src/package/manifest.rs', re: /package-file: error/ },
  { name: 'package-stage', file: 'base/crates/engine/src/package/settle.rs', re: /package-stage 1/ },
  { name: 'the install record line', file: 'base/crates/engine/src/package/install.rs', re: /b"package ",\s*&self\.pkg/ },
  { name: 'the kept origin', file: 'base/crates/engine/src/package/uninstall.rs', re: /b"package ",\s*&self\.pkg/ },
  { name: 'the composer hash', file: 'base/crates/engine/src/compose.rs', re: /b"package ", pkg, b" ", ver/ },
  { name: 'the ctx migrate message', file: 'base/crates/engine/src/package/verbs.rs', re: /rewrite package\.<name> lines as extension\.<name>/ },
  { name: 'the CHANGELOG history', file: 'CHANGELOG.md', re: /\bplugin\b/ },
  { name: 'the pre-v0.60 path', file: 'docs/adoption.md', re: /plugins\/\*\/\.contexture/ },
  { name: 'the TypeScript package meaning', file: 'base/.contexture/ONBOARDING.md', re: /package\.json/ },
  { name: 'the plugin-versions check name', file: 'docs/extensions.md', re: /plugin-versions/ },
  { name: 'the corpus doc slug', file: 'extensions/docs-discipline/.contexture/extensions/modules/docs/help/header', re: /workspace plugins/ },
  { name: 'the earlier catalog home', file: 'docs/adoption.md', re: /\.contexture\/plugins\/` in earlier workspaces/ },
];

interface Hit {
  key: string;
  line: string;
  reason: string;
}

const masked = (line: string): string => MASK.reduce((s, [re, out]) => s.replace(re, out), line);

function hits(key: string, body: string): Hit[] {
  return body
    .split('\n')
    .flatMap((line) => {
      const m = masked(line);
      const hit = FORBID.find((r) => r.re.test(m));
      return hit ? [{ key, line, reason: hit.reason }] : [];
    });
}

const allowed = (h: Hit): boolean => ALLOW.some((a) => a.key.test(h.key) && a.line.test(h.line));
const remainder = (list: readonly Hit[]): Hit[] => list.filter((h) => !allowed(h));

function surfaceFiles(): string[] {
  const fixed = [
    'README.md',
    'AGENTS.workspace.md',
    'install.sh',
    'install.ps1',
    'tests/README.md',
    'base/AGENTS.md',
    'base/.contexture/ONBOARDING.md',
    'base/.contexture/storage/README.md',
    'base/.contexture/laws/core.md',
    'CHANGELOG.md',
    'base/crates/engine/src/ctx.rs',
    'extensions/toolchain-filters/tests/README.md',
  ].map((rel) => join(ROOT, rel));
  const docs = walk(join(ROOT, 'docs')).filter((f) => f.endsWith('.md'));
  const moduleText = walk(join(ROOT, 'base/.contexture/modules')).filter((f) => /\/(laws|module|README\.md)$/.test(fileKey(f)));
  const extensionText = walk(join(ROOT, 'extensions'), (p) => fileKey(p).includes('/tests') || fileKey(p).includes('/node_modules')).filter(
    (f) => /(README\.md|spec\.md|\/help\/[^/]+|\/laws|\/module|\/manifest)$/.test(fileKey(f)),
  );
  return [...new Set([...fixed, ...docs, ...moduleText, ...extensionText])].sort();
}

describe.concurrent('the extension vocabulary census: the installable unit is an extension', () => {
  it('forbids the retired command, the concrete key, a plugins path, the word plugin, and the retired hook variables', () => {
    const planted = [
      'run ctx package install x',
      'package.pkg: source',
      'see plugins/demo/manifest',
      'the Plugin installs here',
      'CTX_PACKAGE_ROOT is set',
    ].join('\n');
    expect(hits('plant.md', planted).map((h) => h.reason)).toEqual([
      'ctx package',
      'a concrete package.<name> key',
      'a plugins/ path',
      'the word plugin',
      'the retired CTX_PACKAGE_ROOT, NAME, or VERSION variable',
    ]);
  });

  it('passes the other meanings exactly, the old flag and the check name masked', () => {
    const meanings = [
      'ctx _package x validate',
      'CTX_PACKAGE_AS=x CTX_PACKAGE_DATA=d CTX_PACKAGE_OLD=o CTX_PACKAGE_DRIVER_CONFIG=k CTX_PACKAGE_TTY=t',
      'package-file: error: line 1',
      'package-stage 1 install',
      'the install record line package <name>',
      'the kept origin package <name>',
      'the composer hash package <pkg> <ver>',
      'ctx migrate rewrites package.<name> lines',
      '--plugins=git',
      'plugin-versions',
      'package.json and createSourceFile',
    ].join('\n');
    expect(hits('meanings.md', meanings)).toEqual([]);
    // the pre-v0.60 path and the retirement message are hits only on their own allowed lines
    const pre = hits('docs/adoption.md', 'the pre-v0.60 home plugins/*/.contexture/modules/<name>/*');
    expect(pre).toHaveLength(1);
    expect(remainder(pre)).toEqual([]);
    const retired = hits('base/crates/engine/src/ctx.rs', 'ctx package retired: use ctx extension');
    expect(retired).toHaveLength(1);
    expect(remainder(retired)).toEqual([]);
  });

  it('reads the guides, the overlays, the installer, the laws, every module text, and every extension README, above its floor', () => {
    const files = surfaceFiles().map((f) => fileKey(relative(ROOT, f)));
    expect(files.length).toBeGreaterThanOrEqual(40);
    for (const must of [
      'README.md',
      'docs/extensions.md',
      'docs/adoption.md',
      'base/.contexture/ONBOARDING.md',
      'tests/README.md',
      'install.sh',
      'install.ps1',
      'AGENTS.workspace.md',
      'base/.contexture/laws/core.md',
      'extensions/docs-discipline/README.md',
      'extensions/docs-discipline/.contexture/extensions/modules/docs/help/header',
      'extensions/toolchain-filters/tests/README.md',
      'CHANGELOG.md',
    ]) expect(files).toContain(must);
  });

  it('every flagged line stands on the exact allow list, the allow list live and the remainder empty', () => {
    const flagged = surfaceFiles().flatMap((f) => hits(fileKey(relative(ROOT, f)), text(f)));
    expect(remainder(flagged)).toEqual([]);
    for (const a of ALLOW) expect(flagged.some((h) => a.key.test(h.key) && a.line.test(h.line))).toBe(true);
  });

  it('every other meaning the allow list names is present in the file that owns it', () => {
    for (const m of MEANINGS) expect(text(join(ROOT, m.file)), m.name).toMatch(m.re);
  });
});
