import { cpSync, existsSync, readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, declareHook, extPath, newPkg, writeManifest } from '../support/packages';
import { stage, stageFormatOne } from '../support/stage';
import { put } from '../support/tree';
import { hookEnv, twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// Each module part hook runs with its own module's tag and folder, whatever the caller
// exported; an extension hook, the readiness probe, and a driver hook run with no tag at all.

const sandbox = () => stage('posix', 'pkg-identity');
// the caller's own tag and folder, which no hook may inherit
const CALLER = { CTX_MODULE: 'caller', CTX_MODULE_DIR: '/nowhere/caller', CTX_ROOT: '/nowhere', CTX_BIN: '/nowhere/ctx', LC_ALL: 'en_US.UTF-8', CTX_EXTENSION_INSTALL: 'caller' };
const pkg = (sb: string, args: readonly string[]): Promise<Run> =>
  exec(CTX, ['extension', ...args], { cwd: sb, env: CALLER, timeout: 600_000 });

// a hook that notes its whole CTX_ and LC_ALL environment under the workspace's scratch
const noting = (name: string): string =>
  `#!/bin/sh\nenv | grep -E '^(CTX_|LC_ALL=)' | LC_ALL=C sort > "$(pwd)/.contexture/tmp/${name}.env"\n`;

function noted(sb: string, name: string): Record<string, string> {
  const file = join(sb, '.contexture/tmp', `${name}.env`);
  expect(existsSync(file), `${name} ran`).toBe(true);
  return Object.fromEntries(readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]));
}

function hooked(sb: string, name: string, modules: readonly string[]): string {
  const p = newPkg(sb, name);
  for (const m of modules) {
    addModule(p, m);
    put(join(p, '.contexture/extensions/modules', m, 'install'), noting(`part-install-${m}`), 0o755);
    put(join(p, '.contexture/extensions/modules', m, 'uninstall'), noting(`part-uninstall-${m}`), 0o755);
    declareHook(p, m, 'install', 'sh {module}/install');
    declareHook(p, m, 'uninstall', 'sh {module}/uninstall');
  }
  put(join(p, 'hooks/install'), noting('pkg-install'), 0o755);
  put(join(p, 'hooks/uninstall'), noting('pkg-uninstall'), 0o755);
  writeManifest(p, '1.0.0', ['sh']);
  return p;
}

// PENDING RULING (unit#one-wave-records-and-commands/entry/2026-12-26-event-1798307815):
// the case below is marked it.skip pending the human's and master's ruling on the format 1 gate
// vs the contract 6 mover conflict: at format 1 the gate refuses extension uninstall and
// unit/_store commands, while at format 2 the mover refuses the driver record move. Restore it(
// to re-enable once the ruling names option A, B, or C.
describe.concurrent('hook identity: each part hook its own module, every other hook none', () => {
  it('[the-engine-r12, modules-r5] each module part hook runs with its own installed name as CTX_MODULE and its own folder as CTX_MODULE_DIR, the roots, the engine, the C locale, and the extension variables, overwriting what the caller exported', async () => {
    const sb = sandbox();
    const root = realpathSync(sb);
    const p = hooked(sb, 'pkg-two', ['alpha', 'beta']);
    const r = await pkg(sb, ['install', p]);
    expect(r.code, r.stderr).toBe(0);
    for (const m of ['alpha', 'beta']) {
      const env = noted(sb, `part-install-${m}`);
      expect(env.CTX_EXTENSION_INSTALL).toBeUndefined();
      expect(env).toMatchObject({
        CTX_MODULE: m,
        CTX_MODULE_DIR: join(root, '.contexture/extensions/modules', m),
        CTX_ROOT: root,
        CTX_BIN: realpathSync(CTX),
        LC_ALL: 'C',
        CTX_EXTENSION_NAME: 'pkg-two',
        CTX_EXTENSION_ROOT: realpathSync(p),
        CTX_EXTENSION_VERSION: '1.0.0',
      });
    }
    const u = await pkg(sb, ['uninstall', 'pkg-two']);
    expect(u.code, u.stderr).toBe(0);
    for (const m of ['alpha', 'beta']) {
      expect(noted(sb, `part-uninstall-${m}`)).toMatchObject({ CTX_MODULE: m, CTX_MODULE_DIR: join(root, '.contexture/extensions/modules', m), CTX_ROOT: root, LC_ALL: 'C' });
    }
  });

  it('[the-engine-r12, modules-r15] a module installed under an alias sees the alias as its tag and the alias folder as its folder, at install and at uninstall', async () => {
    const sb = sandbox();
    const root = realpathSync(sb);
    const p = hooked(sb, 'pkg-alias', ['alpha']);
    const r = await pkg(sb, ['install', p, '--as=alpha=renamed']);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'modules/renamed/module'))).toBe(true);
    expect(noted(sb, 'part-install-alpha')).toMatchObject({ CTX_MODULE: 'renamed', CTX_MODULE_DIR: join(root, '.contexture/extensions/modules/renamed') });
    expect((await pkg(sb, ['uninstall', 'pkg-alias'])).code).toBe(0);
    expect(noted(sb, 'part-uninstall-alpha')).toMatchObject({ CTX_MODULE: 'renamed', CTX_MODULE_DIR: join(root, '.contexture/extensions/modules/renamed') });
  });

  it('[the-engine-r12, modules-r13] the extension install hook and the stashed extension uninstall hook carry no tag and no module folder, whatever the caller exported', async () => {
    const sb = sandbox();
    const root = realpathSync(sb);
    const p = hooked(sb, 'pkg-plain', ['alpha']);
    expect((await pkg(sb, ['install', p])).code).toBe(0);
    const inst = noted(sb, 'pkg-install');
    expect(inst.CTX_MODULE).toBeUndefined();
    expect(inst.CTX_MODULE_DIR).toBeUndefined();
    expect(inst.CTX_EXTENSION_INSTALL).toBeUndefined();
    expect(inst).toMatchObject({ CTX_ROOT: root, CTX_EXTENSION_NAME: 'pkg-plain', LC_ALL: 'C' });
    expect((await pkg(sb, ['uninstall', 'pkg-plain'])).code).toBe(0);
    const uninst = noted(sb, 'pkg-uninstall');
    expect(uninst.CTX_MODULE).toBeUndefined();
    expect(uninst.CTX_MODULE_DIR).toBeUndefined();
    expect(uninst.CTX_EXTENSION_INSTALL).toBeUndefined();
    expect(uninst).toMatchObject({ CTX_ROOT: root, CTX_EXTENSION_NAME: 'pkg-plain' });
  });

  // PENDING RULING: event-1798307815 (format 1 gate vs format 2 mover); re-enable with it(.
  it.skip('[the-engine-r12, the-engine-r22] a driver extension\'s readiness probe and its driver hooks carry no tag and no module folder, whatever the caller exported', async () => {
    const sb = stageFormatOne('posix', 'pkg-identity-driver');
    const p = twinPkg(sb, { probe: `env | grep -E '^CTX_' | LC_ALL=C sort > "$(pwd)/.contexture/tmp/probe.env"; exit 0` });
    const r = await pkg(sb, ['install', p, '--delete-old']);
    expect(r.code, r.stderr).toBe(0);
    expect(noted(sb, 'probe').CTX_MODULE).toBeUndefined();
    expect(noted(sb, 'probe').CTX_MODULE_DIR).toBeUndefined();
    expect(noted(sb, 'probe').CTX_EXTENSION_INSTALL).toBeUndefined();
    expect(noted(sb, 'probe').CTX_EXTENSION_NAME).toBe('twin-pkg');
    const prepare = hookEnv(sb, 'twin-prepare.env');
    expect(prepare.CTX_DRIVER).toBe('twin');
    expect(prepare.CTX_MODULE).toBeUndefined();
    expect(prepare.CTX_MODULE_DIR).toBeUndefined();
    expect(prepare.CTX_EXTENSION_INSTALL).toBeUndefined();
    expect(hookEnv(sb, 'twin-finish.env.in').CTX_MODULE).toBeUndefined();
    expect(hookEnv(sb, 'twin-finish.env.in').CTX_MODULE_DIR).toBeUndefined();
    const u = await pkg(sb, ['uninstall', 'twin-pkg', '--delete-old']);
    expect(u.code, u.stderr).toBe(0);
    const out = hookEnv(sb, 'twin-finish.env.out');
    expect(out.CTX_DRIVER_DIRECTION).toBe('out');
    expect(out.CTX_MODULE).toBeUndefined();
    expect(out.CTX_MODULE_DIR).toBeUndefined();
    expect(out.CTX_EXTENSION_INSTALL).toBeUndefined();
  });

  it('[the-engine-r12, modules-r13] the readiness probe ctx extension catalog and info run carries no tag and no module folder, whatever the caller exported', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkg-probe');
    addModule(p, 'probed');
    writeManifest(p);
    put(join(p, 'manifest'), `${readFileSync(join(p, 'manifest'), 'utf8')}# probe: hooks/probe\n`);
    put(join(p, 'hooks/probe'), `${noting('probe-catalog')}exit 0\n`, 0o755);
    cpSync(p, join(sb, 'extensions/pkg-probe'), { recursive: true });
    for (const args of [['catalog', '--probe'], ['info', 'pkg-probe', '--probe']]) {
      const r = await pkg(sb, args);
      expect(r.code, r.stderr).toBe(0);
      const env = noted(sb, 'probe-catalog');
      expect(env.CTX_MODULE).toBeUndefined();
      expect(env.CTX_MODULE_DIR).toBeUndefined();
      expect(env.CTX_EXTENSION_INSTALL).toBeUndefined();
      expect(env).toMatchObject({ CTX_EXTENSION_NAME: 'pkg-probe', LC_ALL: 'C' });
    }
  });
});
