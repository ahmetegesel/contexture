import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { CTX_FILE, NATIVE_BINARY } from '../support/native';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { CTX } from '../support/ctx';

// the version the Cargo workspace declares for every crate, the one ctx --version answers
const cargoVersion = (): string => readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8').match(/^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m)?.[1] ?? '';

describe.concurrent('ctx --version', () => {
  let sb: string;
  let lone: string;
  beforeAll(() => {
    sb = stage('posix', 'version');
    lone = sandbox('version-lone');
    mkdirSync(join(lone, 'bin'));
    copyFileSync(NATIVE_BINARY, join(lone, 'bin', CTX_FILE));
  });

  it('the instrument reads the workspace version from base/Cargo.toml', () => {
    expect(cargoVersion()).toMatch(/^\d+\.\d+\.\d+$/);
  });

  it('answers one line naming the Cargo version, rc 0, in a workspace', async () => {
    const r = await exec(CTX, ['--version'], { cwd: sb });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toBe(`ctx ${cargoVersion()}\n`);
    expect(r.stderr).toBe('');
  });

  it('answers the same outside any workspace, the binary in a folder no drawer holds, before any drawer read', async () => {
    const r = await exec(join(lone, 'bin', CTX_FILE), ['--version'], { cwd: lone });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toBe(`ctx ${cargoVersion()}\n`);
    expect(r.stderr).toBe('');
  });
});
