import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { fileKey } from '../support/keys';
import { writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { CTX } from '../support/ctx';

// A point hook in a non shell language: node is the declared program, the .mjs file its fixed
// argument, and the hook writes what it sees so the environment and stream contract is read
// back from its own words.
const NODE_HOOK = [
  '#!/usr/bin/env node',
  'import { readFileSync, writeFileSync } from "node:fs";',
  'let input = "";',
  'try { input = readFileSync(0, "utf8"); } catch { input = ""; }',
  'writeFileSync(process.env.CTX_ROOT + "/node-hook.json", JSON.stringify({',
  '  point: process.env.CTX_HOOK_POINT,',
  '  module: process.env.CTX_MODULE,',
  '  dir: process.env.CTX_MODULE_DIR,',
  '  root: process.env.CTX_ROOT,',
  '  input,',
  '}));',
  'process.stdout.write("node-hook-out\\n");',
  'process.stderr.write("node-hook-err\\n");',
  'process.exit(Number(process.env.NODE_HOOK_RC ?? 0));',
  '',
].join('\n');

describe.concurrent('a point hook in a non shell language', () => {
  it('[the-engine-r12] a node hook runs directly with the point, its own module identity, and the caller\'s streams', async () => {
    const sb = stage('posix', 'hooks-node');
    writeModule(sb, 'modules', 'np', { hooks: [{ line: '# hook: load-end node {module}/hooks/end.mjs', files: { 'hooks/end.mjs': NODE_HOOK } }] });
    const r = await exec(CTX, ['_hooks', 'load-end'], { cwd: sb, input: '' });
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'node-hook-out\n', 'node-hook-err\n']);
    const seen = JSON.parse(readFileSync(join(sb, 'node-hook.json'), 'utf8')) as Record<string, string>;
    expect(seen.point).toBe('load-end');
    expect(seen.module).toBe('np');
    expect(fileKey(seen.dir!)).toBe(fileKey(join(realpathSync(sb), '.contexture/modules/np')));
    expect(fileKey(seen.root!)).toBe(fileKey(realpathSync(sb)));
    expect(seen.input).toBe('');
  });

  it('[the-engine-r12] a failing node block hook stops the point rc 1 naming the program, as a shell hook does', async () => {
    const sb = stage('posix', 'hooks-node-block');
    const after = ['#!/usr/bin/env node', 'import { writeFileSync } from "node:fs";', 'writeFileSync(process.env.CTX_ROOT + "/after-ran", "yes");', ''].join('\n');
    writeModule(sb, 'modules', 'np', {
      hooks: [
        { line: '# hook: load-pre block node {module}/hooks/stop.mjs', files: { 'hooks/stop.mjs': NODE_HOOK } },
        { line: '# hook: load-pre hooks/after.mjs', files: { 'hooks/after.mjs': after } },
      ],
    });
    const r = await exec(CTX, ['_hooks', 'load-pre'], { cwd: sb, input: '', env: { NODE_HOOK_RC: '3' } });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('hook blocked the point at load-pre: np: node (rc=3)');
    expect(existsSync(join(sb, 'after-ran'))).toBe(false);
  });
});
