import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { text, walk } from './walk';

const read = (rel: string): string => text(join(ROOT, rel));
const RELEASE = 'bun run test:prerelease';
const RETIRED = /tests\/(run|fast)\.sh/;

const guides = (): string[] => [
  'README.md',
  'AGENTS.workspace.md',
  'tests/README.md',
  ...readdirSync(join(ROOT, 'docs')).filter((f) => f.endsWith('.md')).map((f) => `docs/${f}`),
  ...readdirSync(join(ROOT, 'extensions')).flatMap((p) => ['README.md', 'tests/README.md'].map((f) => `extensions/${p}/${f}`)).filter((f) => existsSync(join(ROOT, f))),
];

const naming = (files: readonly string[], body: (f: string) => string): string[] => files.filter((f) => RETIRED.test(body(f)));

// the three extension crates are their own Cargo workspaces, outside the base workspace the release
// gate's first cargo test builds: test:extensions is their one routine invocation and
// test:prerelease chains it, so a silent drop of a crate, a weakened flag or a moved chain reads red
const EXTENSION_CRATES = ['ast-doc-graph', 'docs-discipline', 'toolchain-filters'] as const;
const BASE_COMMAND = 'cargo test --locked --manifest-path ../base/Cargo.toml';
const VITEST_COMMAND = 'VITEST_PRERELEASE=1 vitest run';
const extensionCommand = (name: string): string =>
  `cargo test --locked --manifest-path ../extensions/${name}/rust/Cargo.toml`;
const scripts = (): Record<string, string> => JSON.parse(read('tests/package.json')).scripts;
const extensionScript = (): string => scripts()['test:extensions'] ?? '';
const commands = (script: string): string[] => script.split('&&').map((c) => c.trim());
// the exact commands in exact order: a --no-run, a --list, an added flag, a fallback or a missing
// crate changes a segment and reads a problem, so the pin accepts no form but the one measured
const extensionProblems = (script: string): string[] => {
  const got = commands(script);
  const want = EXTENSION_CRATES.map(extensionCommand);
  const problems: string[] = [];
  if (script.includes('||')) problems.push('a fallback joins the chain');
  if (got.length !== want.length) problems.push(`read ${got.length} commands, want ${want.length}`);
  want.forEach((c, i) => {
    if (got[i] !== c) problems.push(`command ${i + 1} reads: ${got[i] ?? 'missing'}`);
  });
  return problems;
};
const chainProblems = (script: string): string[] => {
  const got = commands(script);
  const want = [BASE_COMMAND, 'bun run test:extensions', VITEST_COMMAND];
  const problems: string[] = [];
  if (script.includes('||')) problems.push('a fallback joins the chain');
  if (got.length !== want.length) problems.push(`read ${got.length} commands, want ${want.length}`);
  want.forEach((c, i) => {
    if (got[i] !== c) problems.push(`command ${i + 1} reads: ${got[i] ?? 'missing'}`);
  });
  return problems;
};
const unaccountedCrates = (script: string): string[] =>
  EXTENSION_CRATES.filter((n) => !script.includes(`extensions/${n}/rust/Cargo.toml`));
// the floor reads the crate's sources alone: a build output under target/ or dist/ never counts,
// and an #[ignore] site never counts as a run test
const BUILD = /(^|[\\/])(target|dist)([\\/]|$)/;
const buildOutput = (p: string): boolean => BUILD.test(p);
const testSites = (body: string): number => (body.match(/#\[test\]/g) ?? []).length;
const ignoredSites = (body: string): number => (body.match(/#\[ignore\b/g) ?? []).length;
const runTestSites = (body: string): number => Math.max(0, testSites(body) - ignoredSites(body));
const crateTestSites = (name: string): number =>
  walk(join(ROOT, `extensions/${name}/rust`), buildOutput)
    .filter((p) => p.endsWith('.rs'))
    .reduce((n, p) => n + runTestSites(text(p)), 0);

describe.concurrent('the ship-gate lines live on their declared surfaces', () => {
  it('tests/README.md carries the release command as the ship gate', () => {
    expect(read('tests/README.md')).toContain('ship gate');
    expect(read('tests/README.md')).toContain(RELEASE);
  });

  it('[plugins-r7] docs/extensions.md carries the extension project convention and the release command', () => {
    expect(read('docs/extensions.md')).toContain('extensions/<name>/tests/');
    expect(read('docs/extensions.md')).toContain(RELEASE);
  });

  it('the AGENTS.workspace.md ship breath names the run green on the release command and onboarding/installer checks', () => {
    const ws = read('AGENTS.workspace.md');
    expect(ws).toContain(`the run green (${RELEASE} from tests/)`);
    expect(ws).toContain('base/.contexture/ONBOARDING.md');
    expect(ws).toContain('install.sh');
  });

  it('the ship breath builds ctx from the staged tree before the release gate, and its tag starts the release workflow, which publishes the Release once every asset is attached', () => {
    const breath = read('AGENTS.workspace.md').split('\n').find((l) => l.startsWith('  ship breath: ')) ?? '';
    const build = breath.indexOf('build ctx from the staged tree (bun run build:native from tests/');
    expect(build).toBeGreaterThan(breath.indexOf('stage the payload'));
    expect(breath.indexOf('stage the payload')).toBeGreaterThan(-1);
    expect(build).toBeLessThan(breath.indexOf(`the run green (${RELEASE} from tests/)`));
    expect(breath).toContain('the build rewrites base/Cargo.lock to that version, staged again since both workflows build --locked');
    expect(breath).toContain('the tag starts the release workflow (.github/workflows/release.yml)');
    expect(breath).toContain('once every archive and SHA256SUMS are attached to its draft');
    expect(existsSync(join(ROOT, '.github/workflows/release.yml'))).toBe(true);
  });

  it('the release gate runs the three extension crates Rust tests in order with no weakened flag', () => {
    expect(extensionProblems(extensionScript())).toEqual([]);
    expect(chainProblems(scripts()['test:prerelease'] ?? '')).toEqual([]);
  });

  it('the three extension crates keep their run test floors, 165 and 117 and 1', () => {
    expect(crateTestSites('ast-doc-graph')).toBeGreaterThanOrEqual(165);
    expect(crateTestSites('docs-discipline')).toBeGreaterThanOrEqual(117);
    expect(crateTestSites('toolchain-filters')).toBeGreaterThanOrEqual(1);
  });

  it('null check: a missing crate, a weakened command, a build output or an ignored test never lifts the floor', () => {
    expect(unaccountedCrates('cargo test --manifest-path ../extensions/ast-doc-graph/rust/Cargo.toml')).toEqual(['docs-discipline', 'toolchain-filters']);
    expect(testSites('#[cfg(test)]\nmod tests {}')).toBe(0);
    const want = EXTENSION_CRATES.map(extensionCommand);
    expect(extensionProblems(want.join(' && '))).toEqual([]);
    expect(extensionProblems(`${want[0]} --no-run && ${want.slice(1).join(' && ')}`)).not.toEqual([]);
    expect(extensionProblems(`${want[0]} --list && ${want.slice(1).join(' && ')}`)).not.toEqual([]);
    expect(extensionProblems(`${want.join(' && ')} || true`)).not.toEqual([]);
    expect(extensionProblems([...want].reverse().join(' && '))).not.toEqual([]);
    const chain = [BASE_COMMAND, 'bun run test:extensions', VITEST_COMMAND];
    expect(chainProblems(chain.join(' && '))).toEqual([]);
    expect(chainProblems([VITEST_COMMAND, 'bun run test:extensions', BASE_COMMAND].join(' && '))).not.toEqual([]);
    expect(buildOutput(join(ROOT, 'extensions/toolchain-filters/rust/target/debug/planted.rs'))).toBe(true);
    expect(buildOutput(join(ROOT, 'extensions/toolchain-filters/rust/tests/pairs.rs'))).toBe(false);
    expect(runTestSites('#[test]\nfn run() {}\n#[test]\n#[ignore]\nfn ignored() {}')).toBe(1);
  });

  it('the test-scope law names the hosted test legs as its one exception, informing and never a gate', () => {
    const scope = read('AGENTS.workspace.md').split('\n').find((l) => l.startsWith('  test-scope: ')) ?? '';
    expect(scope).toContain('the one exception is the hosted test workflow (.github/workflows/test.yml)');
    expect(scope).toContain('informing and never a gate');
    expect(existsSync(join(ROOT, '.github/workflows/test.yml'))).toBe(true);
  });

  it('no guide names a retired shell runner, and the runners are gone', () => {
    expect(guides().length).toBeGreaterThan(10);
    expect(naming(guides(), read)).toEqual([]);
    expect(existsSync(join(ROOT, 'tests/run.sh'))).toBe(false);
    expect(existsSync(join(ROOT, 'tests/fast.sh'))).toBe(false);
  });

  it('null check: a guide planted with a retired runner name reads as naming it', () => {
    expect(naming(['planted.md'], () => 'run `tests/run.sh` before a release')).toEqual(['planted.md']);
  });

  it('[plugins-r9] the lane-isolation package folder is retired into the lane laws', () => {
    expect(existsSync(join(ROOT, 'extensions/lane-isolation'))).toBe(false);
  });
});
