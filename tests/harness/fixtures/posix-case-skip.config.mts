import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  cacheDir: process.env.RUNNER_DIR,
  test: {
    name: 'posix-case-skip-fixture',
    root: here('.'),
    include: ['case-skip.fixture.ts'],
    pool: 'forks',
    setupFiles: [here('posix-win32.setup.ts')],
  },
});
