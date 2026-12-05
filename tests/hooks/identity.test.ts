import { existsSync, readdirSync, readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { filterFile, hookFile, writeModule } from '../support/modules';
import { addFile, addModule, declareHook, newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run, unit } from '../support/unit';
import { CTX } from '../support/ctx';
import { NATIVE_BINARY } from '../support/native';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// Each point hook runs with its own identity, overwriting what the caller exported: its
// module's installed name as CTX_MODULE (the alias under --as) and its module's folder as
// CTX_MODULE_DIR, the root, the engine, and the C locale; a fired hook keeps the firing verb's
// scratch root, a direct run gets one of its own, removed after; no variable of another hook kind
// reaches it.

// the caller's own identity and the other hook kinds' variables, none of which a hook keeps
const CALLER = {
  CTX_MODULE: 'caller',
  CTX_MODULE_DIR: '/nowhere/caller',
  CTX_ROOT: '/nowhere',
  CTX_BIN: '/nowhere/ctx',
  LC_ALL: 'en_US.UTF-8',
  CTX_DIR: '/nowhere/.contexture',
  CTX_EXTENSION_NAME: 'caller-pkg',
  CTX_EXTENSION_ROOT: '/nowhere/pkg',
  CTX_EXTENSION_VERSION: '9.9.9',
  CTX_PACKAGE_AS: 'x=y',
  CTX_PACKAGE_DATA: 'keep',
  CTX_PACKAGE_OLD: 'backup',
  CTX_PACKAGE_DRIVER_CONFIG: 'k=v',
  CTX_DRIVER: 'twin',
  CTX_DRIVER_DIRECTION: 'in',
  CTX_DRIVER_OLD_COPY: 'backup',
  CTX_DRIVER_BACKUP: '/nowhere/backup',
};

// a hook noting its whole CTX_ and LC_ALL environment and whether its scratch root exists
const noting = (point: string, name: string) =>
  hookFile(point, `hooks/${name}.sh`, `env | grep -E '^(CTX_|LC_ALL=)' | LC_ALL=C sort > "$(pwd)/${name}.env"\n[ -n "\${CTX_SCRATCH_ROOT:-}" ] && mkdir -p "$CTX_SCRATCH_ROOT" && : > "$CTX_SCRATCH_ROOT/${name}.mark"\nexit 0`);

function noted(sb: string, name: string): Record<string, string> {
  const file = join(sb, `${name}.env`);
  expect(existsSync(file), `${name} ran`).toBe(true);
  return Object.fromEntries(readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]));
}

const GONE = ['CTX_DIR', 'CTX_EXTENSION_NAME', 'CTX_EXTENSION_ROOT', 'CTX_EXTENSION_VERSION', 'CTX_PACKAGE_AS', 'CTX_PACKAGE_DATA', 'CTX_PACKAGE_OLD', 'CTX_PACKAGE_DRIVER_CONFIG', 'CTX_DRIVER', 'CTX_DRIVER_DIRECTION', 'CTX_DRIVER_OLD_COPY', 'CTX_DRIVER_BACKUP'];

const caller = (sb: string): Record<string, string> => ({ ...CALLER, CTX_DIR: join(sb, '.contexture') });
const ctx = (sb: string, args: readonly string[], env: Record<string, string> = caller(sb)): Promise<Run> => exec(CTX, args, { cwd: sb, env, timeout: 600_000 });

describe.concurrent('hook identity: each point hook its own module, never the caller\'s', () => {
  it('[the-engine-r12, modules-r5] a second module\'s load-end hook fired by ctx unit load sees its own tag and folder, the root, the engine, the C locale, and the load verb\'s scratch root, whatever the caller exported', async () => {
    const sb = stage('posix', 'hook-id-load');
    const root = realpathSync(sb);
    writeModule(sb, 'modules', 'second', { hooks: [noting('load-end', 'second-load-end')] });
    expect((await unit(sb, 'bootstrap', 'demo', 'a unit to load')).code).toBe(0);
    const first = await unit(sb, 'load', 'demo');
    const last = 1 + Number(/\((\d+) pages? remain\)/.exec(first.stdout)?.[1] ?? 0);
    const r = await ctx(sb, ['unit', 'load', 'demo', String(last)]);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('LOAD COMPLETE');
    const env = noted(sb, 'second-load-end');
    expect(env).toMatchObject({
      CTX_MODULE: 'second',
      CTX_MODULE_DIR: join(root, '.contexture/modules/second'),
      CTX_ROOT: root,
      CTX_BIN: realpathSync(NATIVE_BINARY),
      LC_ALL: 'C',
      CTX_HOOK_POINT: 'load-end',
      CTX_UNIT: 'demo',
    });
    expect(env.CTX_SCRATCH_ROOT).toMatch(new RegExp(`^${root.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&')}/\\.contexture/tmp/verb\\.\\d+\\.\\d+$`));
    for (const k of GONE) expect(env[k], k).toBeUndefined();
  });

  it('[the-engine-r12] a direct ctx _hooks run sees the root and the bin, its own tag and folder, and a scratch root of its own, removed after the run', async () => {
    const sb = stage('posix', 'hook-id-direct');
    const root = realpathSync(sb);
    writeModule(sb, 'modules', 'direct', { hooks: [noting('load-pre', 'direct-pt')] });
    const r = await ctx(sb, ['_hooks', 'load-pre', 'CTX_UNIT', 'u'], { ...caller(sb), CTX_SCRATCH_ROOT: '' });
    expect([r.code, r.stderr]).toEqual([0, '']);
    const env = noted(sb, 'direct-pt');
    expect(env).toMatchObject({ CTX_MODULE: 'direct', CTX_MODULE_DIR: join(root, '.contexture/modules/direct'), CTX_ROOT: root, CTX_BIN: realpathSync(NATIVE_BINARY), LC_ALL: 'C', CTX_HOOK_POINT: 'load-pre', CTX_UNIT: 'u' });
    expect(env.CTX_SCRATCH_ROOT).toMatch(/\/\.contexture\/tmp\/verb\.\d+\.\d+$/);
    expect(existsSync(env.CTX_SCRATCH_ROOT!)).toBe(false);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('verb.'))).toEqual([]);
    for (const k of GONE) expect(env[k], k).toBeUndefined();
  });

  it('[the-engine-r12] a direct ctx _hooks run under a caller exporting a scratch root that names no verb root of this drawer gets a root of its own, removed after', async () => {
    const sb = stage('posix', 'hook-id-lie');
    const root = realpathSync(sb);
    writeModule(sb, 'modules', 'lied', { hooks: [noting('load-pre', 'lied-pt')] });
    for (const lie of ['/nowhere/scratch', join(root, '.contexture/tmp/not-a-verb'), join(root, 'verb.1.1')]) {
      const r = await ctx(sb, ['_hooks', 'load-pre'], { ...caller(sb), CTX_SCRATCH_ROOT: lie });
      expect([r.code, r.stderr]).toEqual([0, '']);
      const own = noted(sb, 'lied-pt').CTX_SCRATCH_ROOT!;
      expect(own, lie).toMatch(new RegExp(`^${root.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&')}/\\.contexture/tmp/verb\\.\\d+\\.\\d+$`));
      expect(existsSync(own)).toBe(false);
      expect(existsSync(lie)).toBe(false);
    }
  });

  it('[the-engine-r12] a hook fired inside a verb keeps the verb\'s scratch root, the firing verb removing it as its own', async () => {
    const sb = stage('posix', 'hook-id-fired');
    writeModule(sb, 'modules', 'fired', { hooks: [noting('load-pre', 'fired-pt')] });
    const scratch = join(realpathSync(sb), '.contexture/tmp/verb.1.1');
    const r = await ctx(sb, ['_hooks', 'load-pre'], { ...caller(sb), CTX_SCRATCH_ROOT: scratch });
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(noted(sb, 'fired-pt').CTX_SCRATCH_ROOT).toBe(scratch);
    expect(existsSync(join(scratch, 'fired-pt.mark'))).toBe(true);
  });

  it('[the-engine-r12, modules-r5] a module installed under an alias sees the alias as its tag and its aliased folder, its hooks fired by the unit verbs', async () => {
    const sb = stage('posix', 'hook-id-alias');
    const root = realpathSync(sb);
    const p = newPkg(sb, 'pkg-hooked');
    addModule(p, 'hooked');
    addFile(p, 'modules/hooked/hooks/10-note.sh', noting('task-landing', 'aliased-landing').files['hooks/aliased-landing.sh']!, 0o755);
    declareHook(p, 'hooked', 'task-landing', 'hooks/10-note.sh');
    writeManifest(p);
    const inst = await run(sb, ['extension', 'install', p, '--as=hooked=renamed']);
    expect(inst.code, inst.stderr).toBe(0);
    expect((await unit(sb, 'bootstrap', 'demo', 'a unit')).code).toBe(0);
    const r = await ctx(sb, ['unit', 'task', 'add', 'demo', 'one', '--objective=o', '--desc=d', '--criteria=c', '--details=i']);
    expect(r.code, r.stderr).toBe(0);
    expect(noted(sb, 'aliased-landing')).toMatchObject({ CTX_MODULE: 'renamed', CTX_MODULE_DIR: join(root, '.contexture/extensions/modules/renamed'), CTX_ACT: 'add' });
  });
});

describe.concurrent('hook identity: the other hook kinds hold no point hook variable', () => {
  it('[the-engine-r12, modules-r5] an extension hook, a module part hook, and the readiness probe run with no CTX_DIR, no point, no scratch root, no driver hook variable, and none of ctx extension\'s private answers', async () => {
    const sb = stage('posix', 'hook-id-pkg');
    const p = newPkg(sb, 'pkg-kinds');
    addModule(p, 'kinds');
    const note = (name: string): string => `#!/bin/sh\nenv | grep -E '^(CTX_|LC_ALL=)' | LC_ALL=C sort > "$(pwd)/${name}.env"\n`;
    addFile(p, 'modules/kinds/install', note('part'), 0o755);
    declareHook(p, 'kinds', 'install', 'sh {module}/install');
    put(join(p, 'hooks/install'), note('pkg'), 0o755);
    writeManifest(p, '1.0.0', ['sh']);
    const r = await ctx(sb, ['extension', 'install', p], { ...caller(sb), CTX_HOOK_POINT: 'load-end', CTX_SCRATCH_ROOT: '/nowhere/scratch' });
    expect(r.code, r.stderr).toBe(0);
    for (const name of ['part', 'pkg']) {
      const env = noted(sb, name);
      expect(env.CTX_EXTENSION_NAME).toBe('pkg-kinds');
      for (const k of ['CTX_DIR', 'CTX_HOOK_POINT', 'CTX_SCRATCH_ROOT', 'CTX_DRIVER', 'CTX_DRIVER_DIRECTION', 'CTX_DRIVER_OLD_COPY', 'CTX_DRIVER_BACKUP', 'CTX_PACKAGE_AS', 'CTX_PACKAGE_DATA', 'CTX_PACKAGE_OLD', 'CTX_PACKAGE_DRIVER_CONFIG']) expect(env[k], `${name} ${k}`).toBeUndefined();
    }
    expect(noted(sb, 'part').CTX_MODULE).toBe('kinds');
    expect(noted(sb, 'pkg').CTX_MODULE).toBeUndefined();
  });

  it('[the-engine-r6] a filter runs with no module tag or folder, whatever the caller of ctx run exported', async () => {
    const sb = stage('posix', 'hook-id-filter');
    writeModule(sb, 'modules', 'tagged', {
      filters: [filterFile('tag', { command: '^printf( |$)', 'format-only': 'the environment' }, '{ next }\nEND { print "... (MODULE=" ENVIRON["CTX_MODULE"] " DIR=" ENVIRON["CTX_MODULE_DIR"] ")" }')],
    });
    const r = await ctx(sb, ['run', 'printf', 'a\\nb\\n'], caller(sb));
    expect([r.code, r.stdout]).toEqual([0, '... (MODULE= DIR=)\n']);
  });
});
