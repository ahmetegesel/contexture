import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  cacheDir: process.env.RUNNER_DIR,
  test: {
    name: 'posix-fixture-only-fixture',
    root: here('.'),
    include: ['fixture-only.fixture.ts'],
    pool: 'forks',
  },
});
