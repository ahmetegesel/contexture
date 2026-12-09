import { spawnSync } from 'node:child_process';
import { describe, expect, it } from 'vitest';
import config from '../vitest.config.mjs';
import { AREAS, EVERY, PLUGIN, projectsOf } from '../support/areas';
import { ROOT } from '../support/root';

type Project = { test?: { name?: string } };
const projects = ((config.test?.projects ?? []) as Project[]).map((p) => p.test?.name ?? '');

const tracked = (): string[] => {
  const r = spawnSync('git', ['ls-files', 'base', 'extensions', 'tests'], { cwd: ROOT, encoding: 'utf8' });
  expect(r.status, r.stderr).toBe(0);
  return r.stdout.split('\n').filter(Boolean);
};

describe.concurrent('the changed-files map selects a project for every tracked path', () => {
  it('every tracked path under base/, extensions/, and tests/ selects at least one project', () => {
    const paths = tracked();
    expect(paths.length).toBeGreaterThan(300);
    expect(paths.filter((p) => projectsOf(p).length === 0)).toEqual([]);
  });

  it('null check: a planted path outside every glob selects nothing', () => {
    expect(projectsOf('base/.contexture/zz-unmapped')).toEqual([]);
    expect(projectsOf('base/.contexture/modules/unit/scripts/zz-verb')).toContain('unit-verbs');
  });

  it('a plugin manifest or payload change selects governance, which holds the plugin version check; plugin tests do not', () => {
    expect(projectsOf('extensions/git/manifest')).toContain('governance');
    expect(projectsOf('extensions/toolchain-filters/.contexture/extensions/modules/toolchain-filters/filters/x')).toContain('governance');
    expect(projectsOf('extensions/starter-rhythms/.contexture/extensions/rhythms/x.md')).toContain('governance');
    expect(projectsOf('extensions/toolchain-filters/tests/x.test.ts')).not.toContain('governance');
    expect(projectsOf('extensions/zz-unmapped')).toEqual([]);
    expect(projectsOf('extensions/catalog')).toEqual(['governance']);
  });

  it('a fixture driver package change selects the drivers project, which runs it as the second driver, and governance, whose drawer literal census reads its owner lines', () => {
    const fixture = 'tests/fixtures/storage-fixture/.contexture/extensions/storage/drivers/fixture';
    for (const path of [`${fixture}/config`, 'tests/fixtures/storage-fixture/rust/src/driver/mod.rs']) expect(projectsOf(path), path).toEqual(expect.arrayContaining(['drivers', 'governance']));
  });

  it('an engine change, the native ctx\'s sources, selects the engine, hooks, filters, laws, and packages projects, which reach the dispatch, the hook runner, the run engine, the composer, and the installers through it', () => {
    expect(projectsOf('base/crates/engine/src/ctx.rs')).toEqual(expect.arrayContaining(['engine', 'hooks', 'filters', 'toolchain-filters', 'laws', 'packages']));
  });

  it('a change to the workspace\'s own ideas module, tracked in the live drawer, selects the engine project, which holds its suite, and governance, whose split census reads it', () => {
    expect(projectsOf('.contexture/modules/ideas/rust/src/cli.rs')).toEqual(['engine', 'governance']);
    expect(projectsOf('.contexture/modules/ideas/data')).toEqual(['engine', 'governance']);
    expect(projectsOf('.contexture/modules/unit/scripts/data')).toEqual([]);
  });

  it('a composer change, a native source, selects the engine project, whose builtin cases pin the composer usage, and the laws project', () => {
    expect(projectsOf('base/crates/engine/src/compose.rs')).toEqual(expect.arrayContaining(['engine', 'laws', 'governance']));
  });

  it('the map names only declared projects, and every declared project is reachable from it', () => {
    const named = new Set(AREAS.flatMap(([, ps]) => ps));
    expect([...named].filter((p) => p !== EVERY && p !== PLUGIN && !projects.includes(p))).toEqual([]);
    expect(projects.filter((p) => !named.has(p))).toEqual([]);
  });

  it('the held-text sources and harness-plugins select the plugin suite', () => {
    for (const p of [
      'base/AGENTS.md',
      'base/.contexture/laws/core.md',
      'base/.contexture/modules/unit/laws',
      'harness-plugins/opencode/test/held-texts.test.ts',
    ]) {
      expect(projectsOf(p), p).toContain(PLUGIN);
    }
  });

  it('the root installer maps to base and governance', () => {
    expect(projectsOf('install.sh')).toEqual(['base', 'governance']);
  });

  it('the root .gitattributes and .gitignore map to governance, whose LF line endings cases read both; a nested one maps to nothing', () => {
    expect(projectsOf('.gitattributes')).toEqual(['governance']);
    expect(projectsOf('.gitignore')).toEqual(['governance']);
    expect(projectsOf('zz/.gitattributes')).toEqual([]);
  });
});
