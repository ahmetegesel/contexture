import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { CTX } from '@support/ctx';
import { exec } from '@support/exec';
import { stage } from '@support/stage';
import { placeDist, PLUGIN } from '../support/corpus';

// The retired manifest probe line's three answers, read from the binary's own lifecycle mode:
// ready in a git work tree, partial without git or outside a repository. The line could not
// name this mode (a probe takes one program with no arguments), so the mode is maintained and
// proved here, and the install part hook reports the partial answer the way the installer's
// feature probe printed it.
let ws: string;
let plain: string;
let bin: string;
beforeAll(async () => {
  bin = placeDist();
  ws = stage('posix', 'probe');
  plain = stage('posix', 'probe-install');
  const i = await exec(CTX, ['extension', 'install', PLUGIN], { cwd: plain, env: { GIT_CEILING_DIRECTORIES: dirname(plain) } });
  if (i.code !== 0) throw new Error(`the probe workspace install: rc ${i.code}: ${i.stdout}${i.stderr}`);
});

describe('the readiness probe answers its three ways', { concurrent: false }, () => {
  it('ready in a git work tree', async () => {
    const r = await exec(bin, ['lifecycle', 'probe'], { cwd: ws, env: { CTX_ROOT: ws } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout + r.stderr).toContain('git available in repository; full docs audit, check, and gate ready');
  });

  it('partial outside a repository, naming the check and gate', async () => {
    const plain = join(ws, 'plain');
    mkdirSync(plain, { recursive: true });
    const r = await exec(bin, ['lifecycle', 'probe'], { cwd: plain, env: { CTX_ROOT: plain, GIT_CEILING_DIRECTORIES: ws } });
    expect(r.code).toBe(3);
    expect(r.stdout + r.stderr).toContain('git installed, workspace is not a git repository; audit, query, and writes work, while change-aware check and gate require git');
  });

  it('partial without git on the PATH', async () => {
    const empty = join(ws, 'empty-bin');
    mkdirSync(empty, { recursive: true });
    const r = await exec(bin, ['lifecycle', 'probe'], { cwd: ws, env: { CTX_ROOT: ws, PATH: empty } });
    expect(r.code).toBe(3);
    expect(r.stdout + r.stderr).toContain('git not found on PATH; audit, query, and writes work, while change-aware check and gate require git');
  });

  it('the install part hook reports the partial answer and still installs', async () => {
    const hook = join(plain, '.contexture/extensions/modules/docs/bin/docs');
    const r = await exec(hook, ['lifecycle', 'install'], {
      cwd: plain,
      env: { CTX_ROOT: plain, CTX_BIN: CTX, GIT_CEILING_DIRECTORIES: dirname(plain) },
    });
    expect(r.code, r.stdout + r.stderr).toBe(0);
    expect(r.stderr).toContain(
      "warning: the extension's readiness probe answers partial: git installed, workspace is not a git repository; audit, query, and writes work, while change-aware check and gate require git (installing)",
    );
  });
});
