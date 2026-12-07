import { existsSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));

const area = (name: string, include = [`${name}/**/*.test.ts`], test: Record<string, unknown> = {}) => ({
  extends: true,
  test: { name, include, maxConcurrency: 16, ...test },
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
    test: { name, root: here(`../extensions/${name}`), include: ['tests/**/*.test.ts'], maxConcurrency: 16 },
  }));

const projects = [
  area('harness'),
  area('drivers'),
  // the x64 runner runs the suite on two workers and cannot serve the unit-record files' 16-way
  // concurrent describes: each test copies the 31 MB placed payload and starts its binaries, and
  // under the storm a single child ran past its 180 s bound (run 47823855161: 67 failed of 162,
  // 23 tests at the 240 s test bound and 28 children at the 180 s child bound, every failure a
  // bound and none an assertion). One test per worker keeps the copies and starts serial on
  // Windows; the POSIX suite keeps its pool.
  area('unit-record', undefined, process.platform === 'win32' ? { maxConcurrency: 1 } : {}),
  // unit-verbs copies the same 31 MB payload and starts the same children from 16-way concurrent
  // describes: on the x64 runner the wave at 7651ceca killed 37 tests at the 180 s child bound
  // (ctx unit bootstrap, get, diagnose, list) and left nine more files at their beforeAll, 3,405 s
  // against the same project's 1,123 s at aa12e3f9 with no unit-verbs config change between them;
  // one test per file keeps the copies and starts serial on Windows while the POSIX pool stays 16.
  area('unit-verbs', undefined, process.platform === 'win32' ? { maxConcurrency: 1 } : {}),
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
