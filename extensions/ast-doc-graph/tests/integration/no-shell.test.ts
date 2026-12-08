import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { binary, miniRepo, readStore, STORE } from '../support/graph';

/**
 * The shipped claim: index and query need no bash and no sqlite3. The shims come first on
 * PATH, fail loudly, and record each call, so a start of either would be named here.
 */
describe('the binary needs no bash and no sqlite3', () => {
  it('[ast-doc-graph-r4, ast-doc-graph-r5] an index and a query answer with failing bash and sqlite3 shims first on the PATH, and neither is ever started', async () => {
    const bin = sandbox('no-shell-bin');
    const mark = join(sandbox('no-shell-mark'), 'called');
    mkdirSync(bin, { recursive: true });
    for (const name of ['bash', 'sqlite3']) {
      const shim = join(bin, name);
      writeFileSync(shim, `#!/bin/sh\nprintf '%s\\n' "${name}" >> "${mark}"\nexit 127\n`);
      chmodSync(shim, 0o755);
    }
    const repo = miniRepo('no-shell-repo');
    const env = { PATH: `${bin}:${process.env.PATH ?? ''}` };
    const indexed = await exec(binary(), ['index', '--repo-root', repo, '--clean'], { cwd: repo, env });
    expect(indexed.code, indexed.stderr).toBe(0);
    expect(readStore(repo).symbols.some((s) => s.qname === 'validateCart')).toBe(true);
    const queried = await exec(binary(), ['query', 'symbol', 'validateCart', '--db', STORE(repo), '--no-sync'], { cwd: repo, env });
    expect(queried.code, queried.stderr).toBe(0);
    expect(queried.stdout).toContain('@symbol validateCart');
    expect(existsSync(mark)).toBe(false);
    if (existsSync(mark)) throw new Error(`the binary started: ${readFileSync(mark, 'utf8')}`);
  });
});
