import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import type { TestProject } from 'vitest/node';
import { buildNative } from './native';
import { PRERELEASE, probeFts5 } from './probe';
import { ROOT } from './root';

declare module 'vitest' {
  export interface ProvidedContext {
    sandboxRoot: string;
  }
}

let built = false;

export default function setup(project: TestProject): () => void {
  if (PRERELEASE && !probeFts5()) {
    throw new Error('the pre-release set needs sqlite3 with FTS5 on PATH: a skipped code graph case proves nothing');
  }
  if (!built) {
    buildNative();
    built = true;
  }
  const scratch = join(ROOT, '.contexture', 'tmp');
  mkdirSync(scratch, { recursive: true });
  const root = mkdtempSync(join(scratch, 'vitest-'));
  project.provide('sandboxRoot', root);
  return () => rmSync(root, { recursive: true, force: true });
}
