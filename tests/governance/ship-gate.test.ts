import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import config from '../vitest.config.mjs';
import { FAST_PROJECTS, HEAVY } from '../sets';
import type { SetCase } from '../sets';
import { ROOT } from '../support/root';
import { text, walk } from './walk';

const read = (rel: string): string => text(join(ROOT, rel));
const RELEASE = 'bun run test:prerelease';
const FAST = 'bun run test:fast';
const HEAVY_RUN = 'bun run test:heavy';
const PLUGIN_RUN = 'bun run test:harness-plugins';
const FAST_RUNNER = 'bun support/run-set.ts fast';
const HEAVY_RUNNER = 'bun support/run-set.ts heavy';
const FORMAT_CHECK = 'cargo fmt --all --check --manifest-path ../base/Cargo.toml';
const FAST_GATE_RUNNER = 'VITEST_PRERELEASE=1 bun support/run-set.ts fast --ceiling';
const HEAVY_GATE_RUNNER = 'VITEST_PRERELEASE=1 bun support/run-set.ts heavy --ceiling';
const RULES_REPORT = 'bun support/rules.ts --report';
const OLD_FULL_RUN = 'VITEST_PRERELEASE=1 vitest run';
const RETIRED = /tests\/(run|fast)\.sh/;

const guides = (): string[] => [
  'README.md',
  'AGENTS.workspace.md',
  'tests/README.md',
  ...readdirSync(join(ROOT, 'docs')).filter((f) => f.endsWith('.md')).map((f) => `docs/${f}`),
  ...readdirSync(join(ROOT, 'extensions')).flatMap((p) => ['README.md', 'tests/README.md'].map((f) => `extensions/${p}/${f}`)).filter((f) => existsSync(join(ROOT, f))),
];

const naming = (files: readonly string[], body: (f: string) => string): string[] => files.filter((f) => RETIRED.test(body(f)));

// the three extension crates are their own Cargo workspaces, outside the base workspace the fast
// set's first cargo test builds: test:extensions is their one routine invocation and test:fast
// chains it, so a silent drop of a crate, a weakened flag or a moved chain reads red
const EXTENSION_CRATES = ['ast-doc-graph', 'docs-discipline', 'toolchain-filters'] as const;
const BASE_COMMAND = 'cargo test --locked --manifest-path ../base/Cargo.toml';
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
const chain = (script: string, want: readonly string[], label: string): string[] => {
  const got = commands(script);
  const problems: string[] = [];
  if (script.includes('||')) problems.push('a fallback joins the chain');
  if (got.length !== want.length) problems.push(`${label}: read ${got.length} commands, want ${want.length}`);
  want.forEach((c, i) => {
    if (got[i] !== c) problems.push(`${label}: command ${i + 1} reads: ${got[i] ?? 'missing'}`);
  });
  return problems;
};
// the base cargo, the extension crates and the fast runner are the fast set's exact chain; the
// release gate chains the plugin suite, the base format check once, the base cargo, the extension
// crates, the logged fast set with its ceiling check, the logged heavy set with its ceiling check,
// and the rule coverage report over the collected runs; the old trailing full vitest run is gone
// because the two sets cover every case once, so test:fast keeps its unlogged chain and
// test:prerelease carries the logged gate's own order
const GATE_CHAIN: readonly string[] = [
  PLUGIN_RUN,
  FORMAT_CHECK,
  BASE_COMMAND,
  'bun run test:extensions',
  FAST_GATE_RUNNER,
  HEAVY_GATE_RUNNER,
  RULES_REPORT,
];
const fastChainProblems = (script: string): string[] =>
  chain(script, [BASE_COMMAND, 'bun run test:extensions', FAST_RUNNER], 'test:fast');
const gateChainProblems = (script: string): string[] => chain(script, GATE_CHAIN, 'test:prerelease');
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

type Project = { test?: { name?: string } };
const projects = ((config.test?.projects ?? []) as Project[]).map((p) => p.test?.name ?? '');
// every heavy entry must name a declared project and a file that exists; a mixed file's case
// fragments must appear in the file, so a renamed or dropped case reads red instead of skipping
const heavyProblems = (entries: readonly SetCase[]): string[] => {
  const problems: string[] = [];
  for (const entry of entries) {
    if (!projects.includes(entry.project)) problems.push(`${entry.file}: project ${entry.project} is not declared`);
    if (!existsSync(join(ROOT, 'tests', entry.file))) {
      problems.push(`${entry.file}: the file is absent`);
      continue;
    }
    const body = read(`tests/${entry.file}`);
    for (const c of entry.cases ?? []) if (!body.includes(c)) problems.push(`${entry.file}: no case carries ${c}`);
  }
  return problems;
};

describe.concurrent('the ship-gate lines live on their declared surfaces', () => {
  it('tests/README.md carries the release command as the ship gate', () => {
    expect(read('tests/README.md')).toContain('ship gate');
    expect(read('tests/README.md')).toContain(RELEASE);
  });

  it('[plugins-r7] docs/extensions.md carries the extension project convention and the release command', () => {
    expect(read('docs/extensions.md')).toContain('extensions/<name>/tests/');
    expect(read('docs/extensions.md')).toContain(RELEASE);
  });

  it('the AGENTS.workspace.md ship breath names the run green once on the release command and onboarding/installer checks', () => {
    const ws = read('AGENTS.workspace.md');
    expect(ws).toContain(`run green once (${RELEASE} from tests/)`);
    expect(ws).toContain('base/.contexture/ONBOARDING.md');
    expect(ws).toContain('install.sh');
  });

  it('the ship breath builds ctx from the tree after the onboarding audit and before the release gate, and its tags start the release workflow, which publishes the Release once every asset is attached', () => {
    const breath = read('AGENTS.workspace.md').split('\n').find((l) => l.startsWith('  ship breath: ')) ?? '';
    const audit = breath.indexOf('audit onboarding and installation (base/.contexture/ONBOARDING.md, install.sh, and docs/adoption.md) alongside docs-sync');
    const build = breath.indexOf('build ctx from the tree (bun run build:native from tests/)');
    expect(audit).toBeGreaterThan(-1);
    expect(build).toBeGreaterThan(audit);
    expect(build).toBeLessThan(breath.indexOf(`run green once (${RELEASE} from tests/)`));
    expect(breath).toContain('base/Cargo.lock as the build rewrites it');
    expect(breath).toContain('the tags start the release workflow (.github/workflows/release.yml)');
    expect(breath).toContain('once every archive and SHA256SUMS are attached to its draft');
    expect(existsSync(join(ROOT, '.github/workflows/release.yml'))).toBe(true);
  });

  it('the release gate runs the plugin suite, the base format check once, the base cargo, the extension crates, the logged fast and heavy sets with their ceiling checks, and the rule coverage report, with no full vitest run after them', () => {
    expect(extensionProblems(extensionScript())).toEqual([]);
    expect(gateChainProblems(scripts()['test:prerelease'] ?? '')).toEqual([]);
  });

  it('the fast set covers every declared project but driver-smoke, and its chain is the local cargo, the extension crates and the fast runner', () => {
    expect([...FAST_PROJECTS].sort()).toEqual(projects.filter((p) => p !== 'driver-smoke').sort());
    expect(fastChainProblems(scripts()['test:fast'] ?? '')).toEqual([]);
    expect(scripts()['test:heavy']).toBe(HEAVY_RUNNER);
  });

  it('the heavy manifest names every entry, every project declared and every mixed file case present', () => {
    expect(HEAVY.length).toBeGreaterThan(20);
    expect(heavyProblems(HEAVY)).toEqual([]);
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
    const fastChain = [BASE_COMMAND, 'bun run test:extensions', FAST_RUNNER];
    expect(fastChainProblems(fastChain.join(' && '))).toEqual([]);
    expect(fastChainProblems([FAST_RUNNER, 'bun run test:extensions', BASE_COMMAND].join(' && '))).not.toEqual([]);
    const gate = [...GATE_CHAIN];
    expect(gateChainProblems(gate.join(' && '))).toEqual([]);
    expect(gateChainProblems([...gate].reverse().join(' && '))).not.toEqual([]);
    expect(gateChainProblems(`${gate.join(' && ')} || true`)).not.toEqual([]);
    // the old trailing full vitest run brought back reads red
    expect(gateChainProblems([...gate, OLD_FULL_RUN].join(' && '))).not.toEqual([]);
    // a stage dropped reads red, the format check among them
    gate.forEach((c, i) => {
      const dropped = gate.filter((_, j) => j !== i);
      expect(gateChainProblems(dropped.join(' && ')), `dropped stage ${i}: ${c}`).not.toEqual([]);
    });
    expect(gateChainProblems(gate.filter((c) => c !== FORMAT_CHECK).join(' && '))).not.toEqual([]);
    // the format check doubled reads red
    expect(gateChainProblems([...gate, FORMAT_CHECK].join(' && '))).not.toEqual([]);
    expect(gateChainProblems([gate[0]!, FORMAT_CHECK, FORMAT_CHECK, ...gate.slice(2)].join(' && '))).not.toEqual([]);
    // the ceiling checks changed reads red
    expect(gateChainProblems(gate.map((c) => (c === FAST_GATE_RUNNER ? FAST_RUNNER : c)).join(' && '))).not.toEqual([]);
    expect(gateChainProblems(gate.map((c) => (c === HEAVY_GATE_RUNNER ? HEAVY_RUNNER : c)).join(' && '))).not.toEqual([]);
    expect(gateChainProblems(gate.map((c) => (c === FAST_GATE_RUNNER ? 'VITEST_PRERELEASE=1 bun support/run-set.ts fast' : c)).join(' && '))).not.toEqual([]);
    expect(gateChainProblems(gate.map((c) => (c === HEAVY_GATE_RUNNER ? 'VITEST_PRERELEASE=1 bun support/run-set.ts heavy' : c)).join(' && '))).not.toEqual([]);
    expect(gateChainProblems(gate.map((c) => (c === FAST_GATE_RUNNER ? 'VITEST_PRERELEASE=1 bun support/run-set.ts fast --ceiling=x' : c)).join(' && '))).not.toEqual([]);
    // the unlogged chain, the ceiling-less logged runners and the old chain no longer pass the release pin
    expect(gateChainProblems([PLUGIN_RUN, FAST, HEAVY_RUN, OLD_FULL_RUN].join(' && '))).not.toEqual([]);
    expect(gateChainProblems([PLUGIN_RUN, FORMAT_CHECK, BASE_COMMAND, 'bun run test:extensions', FAST_RUNNER, HEAVY_RUNNER, RULES_REPORT].join(' && '))).not.toEqual([]);
    expect(gateChainProblems([PLUGIN_RUN, BASE_COMMAND, 'bun run test:extensions', FAST_GATE_RUNNER, HEAVY_GATE_RUNNER, OLD_FULL_RUN].join(' && '))).not.toEqual([]);
    expect(heavyProblems([{ file: 'drivers/no-such.test.ts', project: 'drivers', why: 'planted' }])).not.toEqual([]);
    expect(heavyProblems([{ ...HEAVY[0]!, cases: ['no case carries this fragment'] }])).not.toEqual([]);
    expect(buildOutput(join(ROOT, 'extensions/toolchain-filters/rust/target/debug/planted.rs'))).toBe(true);
    expect(buildOutput(join(ROOT, 'extensions/toolchain-filters/rust/tests/pairs.rs'))).toBe(false);
    expect(runTestSites('#[test]\nfn run() {}\n#[test]\n#[ignore]\nfn ignored() {}')).toBe(1);
  });

  it('the test-scope law names the hosted test workflow on a pull request alone, a red hosted row the work\'s own holding its merge, and nothing running after a merge', () => {
    const scope = read('AGENTS.workspace.md').split('\n').find((l) => l.startsWith('  test-scope: ')) ?? '';
    expect(scope).toContain('the hosted test workflow (.github/workflows/test.yml) runs on a pull request alone');
    expect(scope).toContain("a red hosted row is the work's own and holds its merge");
    expect(scope).toContain('nothing runs after a merge');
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
