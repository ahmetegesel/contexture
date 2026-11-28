export const EVERY = '*';

const CORE = ['harness', 'drivers', 'unit-record', 'unit-verbs', 'governance', 'filters', 'engine', 'hooks', 'laws', 'packages', 'base', 'store-module', 'integration', 'driver-smoke'];

export const AREAS: ReadonlyArray<readonly [string, readonly string[]]> = [
  ['tests/support/**', [EVERY]],
  ['tests/vitest.config.mts', [EVERY]],
  ['tests/package.json', [EVERY]],
  ['tests/bun.lock', [EVERY]],
  ['tests/tsconfig.json', [EVERY]],
  ['tests/README.md', ['governance']],
  ...CORE.map((p): readonly [string, readonly string[]] => [`tests/${p}/**`, [p]]),
  ['tests/fixtures/compliance/**', ['unit-record']],
  ['tests/fixtures/worked-package/**', ['packages', 'driver-smoke', 'governance']],
  ['tests/fixtures/storage-fixture/**', ['drivers', 'harness', 'packages', 'base', 'engine', 'unit-verbs', 'store-module', 'driver-smoke', 'docs-discipline', 'ast-doc-graph', 'governance']],
  ['base/AGENTS.md', ['laws', 'governance']],
  ['base/.contexture/ONBOARDING.md', ['governance']],
  ['base/.contexture/ctx', ['engine', 'filters', 'hooks', 'laws', 'packages', 'base', 'integration', 'governance']],
  ['base/.contexture/config-lib', ['engine', 'drivers', 'packages', 'unit-verbs', 'unit-record', 'store-module', 'driver-smoke', 'integration', 'docs-discipline', 'governance', 'base']],
  ['base/.contexture/laws/**', ['laws', 'governance']],
  ['base/.contexture/laws/compose', ['governance', 'engine']],
  ['base/.contexture/package-install', ['packages', 'laws', 'governance']],
  ['base/.contexture/package-uninstall', ['packages', 'laws', 'governance']],
  ['base/.contexture/modules/run/**', ['filters', 'engine', 'toolchain-filters', 'governance']],
  ['base/.contexture/modules/unit/**', ['unit-record', 'unit-verbs', 'hooks', 'base', 'integration', 'driver-smoke', 'governance']],
  ['base/.contexture/modules/lane/**', ['unit-verbs', 'base', 'integration', 'governance']],
  ['base/.contexture/modules/store/**', ['store-module', 'base', 'engine', 'laws', 'governance']],
  ['base/.contexture/modules/rhythm/**', ['unit-verbs', 'base', 'packages', 'laws', 'engine', 'integration', 'governance']],
  ['base/.contexture/storage/**', ['drivers', 'unit-record', 'unit-verbs', 'engine', 'base', 'store-module', 'integration', 'driver-smoke', 'docs-discipline', 'packages', 'governance']],
  // the native ctx's Rust sources: the binary they build is placed at storage core paths
  ['base/Cargo.toml', ['drivers', 'unit-record', 'unit-verbs', 'engine', 'laws', 'base', 'store-module', 'integration', 'driver-smoke', 'docs-discipline', 'ast-doc-graph', 'packages', 'governance']],
  ['base/Cargo.lock', ['drivers', 'unit-record', 'unit-verbs', 'engine', 'laws', 'base', 'store-module', 'integration', 'driver-smoke', 'docs-discipline', 'ast-doc-graph', 'packages', 'governance']],
  ['base/crates/**', ['drivers', 'unit-record', 'unit-verbs', 'engine', 'laws', 'base', 'store-module', 'integration', 'driver-smoke', 'docs-discipline', 'ast-doc-graph', 'packages', 'governance']],
  // the workspace's own ideas module, tracked in the live drawer and never shipped: its suite is the engine project's, and the governance split census reads it
  ['.contexture/modules/ideas/**', ['engine', 'governance']],
  ['plugins/*/manifest', ['packages', 'governance']],
  ['plugins/*/.contexture/**', ['governance']],
  ['plugins/*/hooks/**', ['packages', 'governance']],
  ['plugins/*/README.md', ['governance']],
  ['plugins/docs-discipline/**', ['docs-discipline', 'packages', 'governance']],
  ['plugins/ast-doc-graph/**', ['ast-doc-graph', 'governance']],
  ['plugins/git/**', ['packages', 'laws', 'governance']],
  ['plugins/toolchain-filters/**', ['toolchain-filters']],
  ['plugins/starter-rhythms/**', ['packages']],
  ['docs/**', ['governance']],
  ['README.md', ['governance']],
  ['install.sh', ['base', 'governance']],
  ['AGENTS.workspace.md', ['governance']],
  // the root LF setting and the deny-by-default ignore file: the governance LF line endings cases pin the one and read the other's whitelist
  ['.gitattributes', ['governance']],
  ['.gitignore', ['governance']],
];

function pattern(glob: string): RegExp {
  const body = glob
    .split('**')
    .map((part) => part.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '[^/]*'))
    .join('.*');
  return new RegExp(`^${body}$`);
}

const RULES = AREAS.map(([glob, projects]) => [pattern(glob), projects] as const);

export function projectsOf(path: string): string[] {
  return [...new Set(RULES.filter(([re]) => re.test(path)).flatMap(([, projects]) => projects))];
}
