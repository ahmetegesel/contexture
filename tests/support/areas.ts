export const EVERY = '*';
export const PLUGIN = 'harness-plugins';

const CORE = ['harness', 'drivers', 'unit-record', 'unit-verbs', 'governance', 'filters', 'engine', 'hooks', 'laws', 'packages', 'base', 'store-module', 'integration', 'driver-smoke'];

// the projects that read the native ctx's Rust build: its manifest and lock, its sources, and the
// clippy configuration beside them
const NATIVE = ['drivers', 'unit-record', 'unit-verbs', 'engine', 'filters', 'hooks', 'laws', 'base', 'store-module', 'integration', 'driver-smoke', 'toolchain-filters', 'docs-discipline', 'ast-doc-graph', 'packages', 'governance'];

export const AREAS: ReadonlyArray<readonly [string, readonly string[]]> = [
  ['tests/support/**', [EVERY]],
  ['tests/sets.ts', [EVERY]],
  ['tests/vitest.config.mts', [EVERY]],
  ['tests/package.json', [EVERY]],
  ['tests/bun.lock', [EVERY]],
  ['tests/tsconfig.json', [EVERY]],
  ['tests/README.md', ['governance']],
  ['tests/ledger/**', ['governance']],
  ...CORE.map((p): readonly [string, readonly string[]] => [`tests/${p}/**`, [p]]),
  ['tests/fixtures/compliance/**', ['unit-record']],
  ['tests/fixtures/worked-package/**', ['packages', 'driver-smoke', 'governance']],
  ['tests/fixtures/storage-fixture/**', ['drivers', 'harness', 'packages', 'base', 'engine', 'unit-verbs', 'store-module', 'driver-smoke', 'docs-discipline', 'ast-doc-graph', 'governance']],
  ['tests/fixtures/migrate-upgrader/**', ['engine']],
  ['tests/fixtures/shell-era-five/**', ['engine']],
  ['base/AGENTS.md', ['laws', 'governance', PLUGIN]],
  ['base/.contexture/ONBOARDING.md', ['governance']],
  ['base/.contexture/laws/**', ['laws', 'governance', PLUGIN]],
  ['base/.contexture/modules/unit/**', ['unit-record', 'unit-verbs', 'hooks', 'base', 'integration', 'driver-smoke', 'governance', PLUGIN]],
  ['base/.contexture/modules/lane/**', ['unit-verbs', 'base', 'integration', 'governance']],
  ['base/.contexture/modules/store/**', ['store-module', 'base', 'engine', 'laws', 'governance']],
  ['base/.contexture/modules/rhythm/**', ['unit-verbs', 'base', 'packages', 'laws', 'engine', 'integration', 'governance']],
  ['base/.contexture/storage/**', ['drivers', 'unit-record', 'unit-verbs', 'engine', 'base', 'store-module', 'integration', 'driver-smoke', 'docs-discipline', 'packages', 'governance']],
  // the native ctx's Rust sources: the binary they build is the machine ctx, its composer
  // included, and the dev tree places it at the engine entry and the seven storage and data
  // paths; the clippy configuration beside the manifest holds the same build's lint levels
  ['base/Cargo.toml', NATIVE],
  ['base/Cargo.lock', NATIVE],
  ['base/crates/**', NATIVE],
  ['base/clippy.toml', NATIVE],
  // a bun suite outside the vitest projects: changed.ts removes it from the vitest selection and runs it with bun
  ['harness-plugins/**', [PLUGIN]],
  // the workspace's own ideas module, tracked in the live drawer and never shipped: its suite is the engine project's, and the governance split census reads it
  ['.contexture/modules/ideas/**', ['engine', 'governance']],
  ['extensions/*/manifest', ['packages', 'governance']],
  ['extensions/catalog', ['governance']],
  ['extensions/*/.contexture/**', ['governance']],
  ['extensions/*/hooks/**', ['packages', 'governance']],
  // every extension crate's Rust sources: the fast set runs the three crates through
  // test:extensions, and the governance ship-gate census holds that invocation and its floors;
  // the owning extension's line above selects its own project
  ['extensions/*/rust/**', ['governance']],
  ['extensions/*/README.md', ['governance']],
  ['extensions/docs-discipline/**', ['docs-discipline', 'packages', 'governance']],
  ['extensions/ast-doc-graph/**', ['ast-doc-graph', 'governance']],
  ['extensions/git/**', ['packages', 'laws', 'governance']],
  ['extensions/toolchain-filters/**', ['toolchain-filters']],
  ['extensions/starter-rhythms/**', ['packages']],
  ['docs/**', ['governance']],
  ['README.md', ['governance']],
  ['install.sh', ['base', 'governance']],
  ['install.ps1', ['base', 'governance']],
  ['AGENTS.workspace.md', ['governance']],
  // the root LF setting and the deny-by-default ignore file: the governance LF line endings cases pin the one and read the other's whitelist
  ['.gitattributes', ['governance']],
  ['.gitignore', ['governance']],
  // the Rust toolchain pin: the governance workflow census reads it and the gate's Windows check runs under it
  ['rust-toolchain.toml', ['governance']],
  // the hosted workflows: the governance workflow census reads them
  ['.github/workflows/*', ['governance']],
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
