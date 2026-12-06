import { existsSync, mkdirSync, readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, extPath, newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = (label: string) => stage('posix', `programs-${label}`);

// pkgWith: one package holding one module whose manifest carries the given declaration lines
function pkgWith(sb: string, name: string, lines: readonly string[], files: Record<string, string> = {}, needs: readonly string[] = []): string {
  const p = newPkg(sb, name);
  const dir = join(p, '.contexture/extensions/modules', name);
  put(join(dir, 'module'), [`# summary: the ${name} fixture`, '# version: 1.0.0', ...lines, '# description:', '# A fixture for the declared program check.', ''].join('\n'));
  for (const [rel, text] of Object.entries(files)) put(join(dir, rel), text, 0o755);
  writeManifest(p, '1.0.0', needs);
  return p;
}

const install = (sb: string, pkg: string, path?: string): Promise<Run> => exec(CTX, ['extension', 'install', pkg], { cwd: sb, env: path ? { PATH: path } : {}, timeout: 600_000 });

describe.concurrent('the declared program check at install', () => {






























  it('[modules-r16] a bare word a declared need backs still refuses when the PATH lacks it, naming the PATH', async () => {
    const sb = sandbox('declared-missing');
    const p = pkgWith(sb, 'ctxneed', ['# command: run ctx'], {}, ['ctx']);
    const empty = join(sb, 'emptybin');
    mkdirSync(empty, { recursive: true });
    const r = await install(sb, p, empty);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the command 'run' runs 'ctx', which is not on the PATH");
    expect(r.stderr).not.toContain('needs do not declare');
    expect(existsSync(extPath(sb, 'modules/ctxneed/module'))).toBe(false);

    // the green twin: a ctx program on the PATH satisfies the word, the ctx need staying met by
    // the running binary
    const bin = join(sb, 'bin');
    mkdirSync(bin, { recursive: true });
    put(join(bin, 'ctx'), '#!/bin/sh\nexit 0\n', 0o755);
    const ok = await install(sb, p, `${bin}:${process.env.PATH ?? ''}`);
    expect(ok.code, ok.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'modules/ctxneed/module'))).toBe(true);
  });

  it('[modules-r16] a hook line whose declared need the machine lacks refuses through the host needs check', async () => {
    const sb = sandbox('need');
    const p = pkgWith(sb, 'needy', ['# hook: install sh {module}/install'], { install: '#!/bin/sh\nexit 0\n' }, ['sh']);
    const empty = join(sb, 'emptybin');
    mkdirSync(empty, { recursive: true });
    const r = await install(sb, p, empty);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("unmet need 'sh': not found on the PATH");
    expect(existsSync(extPath(sb, 'modules/needy/module'))).toBe(false);

    const ok = await install(sb, p);
    expect(ok.code, ok.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'modules/needy/module'))).toBe(true);
  });

























  it('[modules-r16, modules-r13] an extension hook in a non shell language is presence found and runs directly', async () => {
    const sb = sandbox('node-package');
    const p = newPkg(sb, 'nodepkg');
    addModule(p, 'np');
    put(
      join(p, 'hooks/install'),
      [
        '#!/usr/bin/env node',
        'import { writeFileSync } from "node:fs";',
        'writeFileSync(process.env.CTX_ROOT + "/package-hook.json", JSON.stringify({',
        '  name: process.env.CTX_EXTENSION_NAME,',
        '  module: process.env.CTX_MODULE ?? null,',
        '  point: process.env.CTX_HOOK_POINT ?? null,',
        '}));',
        '',
      ].join('\n'),
      0o755,
    );
    writeManifest(p, '1.0.0');
    const r = await install(sb, p);
    expect(r.code, r.stderr).toBe(0);
    const built = JSON.parse(readFileSync(join(sb, 'package-hook.json'), 'utf8')) as Record<string, string | null>;
    expect(built).toEqual({ name: 'nodepkg', module: null, point: null });
  });
});
