import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { text } from './walk';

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
