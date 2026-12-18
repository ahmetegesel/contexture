import { existsSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));

// On Windows every project runs one test per file at a time: many cases copy the 31 MB placed
// payload and start their own children, and the 2-vCPU x64 runner's spawn cost swings far enough
// between runs that a 16-way in-file pool leaves no headroom. At 06e7898e group B crossed on 16
// tests in 10 files, 2,961 s against d65b9664's 754.94 s on the same 1,492 cases, every failure a
// timeout at the 180 s child or 240 s test bound; unit-record and unit-verbs had crossed the same
// way. The POSIX suite keeps its 16, where each test is a few independent processes.
// The case census reads vitest's current test title for each launch call, which is accurate only
// one case at a time in a file; CTX_TEST_CASE_CENSUS=1 therefore sets every project to one case
// at a time per file. The normal suite keeps its measured concurrency.
const MAX_CONCURRENCY = process.env.CTX_TEST_CASE_CENSUS === '1' ? 1 : process.platform === 'win32' ? 1 : 16;

const area = (name: string, include = [`${name}/**/*.test.ts`], test: Record<string, unknown> = {}) => ({
  extends: true,
  test: { name, include, maxConcurrency: MAX_CONCURRENCY, ...test },
});

const holdsTests = (dir: string): boolean =>
  existsSync(dir) && readdirSync(dir, { recursive: true }).some((f) => String(f).endsWith('.test.ts'));

const pluginProjects = readdirSync(here('../extensions'), { withFileTypes: true })
  .filter((d) => d.isDirectory() && holdsTests(here(`../extensions/${d.name}/tests`)))
  .map((d) => d.name)
  .sort()
  .map((name) => ({
    extends: true,
    resolve: { alias: { '@support': here('./support') } },
    test: { name, root: here(`../extensions/${name}`), include: ['tests/**/*.test.ts'], maxConcurrency: MAX_CONCURRENCY },
  }));

const projects = [
  area('harness'),
  area('drivers'),
  area('unit-record'),
  area('unit-verbs'),
  area('governance'),
  area('filters'),
  area('engine'),
  area('hooks'),
  area('laws'),
  area('packages', ['packages/**/*.test.ts', 'fixtures/worked-package/tests/**/*.test.ts']),
  area('base'),
  area('store-module'),
  area('integration'),
  area('driver-smoke'),
  ...pluginProjects,
];

const rules = {
  projects: projects.map((p) => p.test.name),
  outputFile: here('./.reports/rules.json'),
  reasons: here('./support/rule-reasons.txt'),
};

export default defineConfig({
  test: {
    // macOS AppleSystemPolicy intermittently denies an exec when the shared binary's inode has
    // its link count or timestamps changed by a concurrent hard-link operation, so on macOS the
    // suite's default sandboxes use copy mode; explicit link-mode stage/fresh calls still prove
    // the hard-link shape without unlinking target links, and other hosts keep the linked default.
    env: process.platform === 'darwin' ? { CTX_TEST_PLACE_MODE: 'copy' } : {},
    pool: 'forks',
    maxWorkers: '50%',
    globalSetup: [here('./support/global-setup.ts')],
    setupFiles: [here('./support/setup.ts')],
    testTimeout: 240_000,
    // the suite hooks: 120 s about four times the longest beforeAll seed (30 s) on POSIX; on the
    // x64 Windows runner 20 hooks met the 120 s bound at 0734b5be, so Windows gets 240 s while the
    // POSIX default stays 120
    hookTimeout: process.platform === 'win32' ? 240_000 : 120_000,
    reporters: [
      'default',
      ['json', { outputFile: here('./.reports/last.json') }],
      here('./support/timing.ts'),
      ...(process.env.VITEST_PRERELEASE === '1' ? [[here('./support/rules.ts'), rules] as [string, typeof rules]] : []),
    ],
    projects,
  },
});
