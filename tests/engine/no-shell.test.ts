import { cpSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { hookFile, scriptText, verb, writeModule } from '../support/modules';
import { failingShells } from '../support/no-shell';
import { addFile, addModule, declareHook, newPkg, writeManifest } from '../support/packages';
import { ROOT } from '../support/root';
import { stage, stageFormatOne } from '../support/stage';
import { put } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// The engine's own work starts no sh or awk: discovery, help, dispatch, the hook runner, the run
// selection, compose, config, the private readers, the search checks, and extension install,
// list, catalog, info, and uninstall answer under a PATH whose sh, bash, and awk fail and log
// their names. The fixture's own parts are executables with a #!/bin/sh line that use only the
// shell's builtins, so they reach no PATH shell either; what the engine starts by sh or awk is
// an extension's part in today's launch forms alone, which the instrument case meets.
//
// The shims see a start by name only. A start of /bin/sh by its path is out of their sight: the
// C library's execvp reading a verb of no executable format as a script (the last case shows
// it runs under the failing PATH), and any launch naming /bin/sh. The launch census holds those
// (tests/governance/native-census.test.ts): every launch is listed with its reason, the
// resolver's driver script fallback the one naming /bin/sh, and every literal naming a shell or
// awk stands on a listed extension part or that fallback.

const POSIX_PART = join(ROOT, 'base/.contexture/storage/drivers/posix');
const RUN_MS = 300_000;
const ANSWER = '{"query":"needle","mode":"exact","total":1,"rows":[{"module":"probe","container":"probe/c","type":"item","id":"a","address":"probe#c/a","snippet":"a needle","read":"ctx probe get c/a"}]}';

const ok = (r: Run, what: string): void => expect([r.code, r.stderr], what).toEqual([0, '']);

// a feature extension whose module, verb, laws, data, and package hooks are all executables run
// directly, placed in the workspace catalog so catalog and info read it by name
function featurePackage(sb: string): string {
  const p = newPkg(sb, 'pkg-probe');
  addModule(p, 'probed', true);
  for (const h of ['probe', 'install', 'uninstall']) put(join(p, 'hooks', h), `#!/bin/sh\nprintf '%s\\n' '${h === 'probe' ? 'ready' : `${h} ran`}'\n`, 0o755);
  writeManifest(p);
  cpSync(p, join(sb, 'extensions/pkg-probe'), { recursive: true });
  return 'pkg-probe';
}

// a driver extension whose driver is the native posix binary under another name, so its move
// runs the storage core's native tools alone
function driverPackage(sb: string): string {
  const p = newPkg(sb, 'natdrv');
  cpSync(POSIX_PART, join(p, '.contexture/extensions/storage/drivers/natdrv'), { recursive: true });
  writeManifest(p);
  cpSync(p, join(sb, 'extensions/natdrv'), { recursive: true });
  return 'natdrv';
}

describe('the engine starts no sh or awk for its own work', { concurrent: true }, () => {
  it('every engine path answers under a PATH whose sh, bash, and awk fail, and none of the three runs', { timeout: RUN_MS }, async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'engine-no-shell', 'copy');
    writeModule(sb, 'modules', 'probe', {
      manifest: '# summary: the no shell probe\n# version: 1.0.0\n',
      verbs: [
        verb('hello', 'say hello', 'printf "hello %s %s\\n" "$CTX_MODULE" "$1"', '# usage: ctx probe hello <name>'),
        verb('diagnose', 'diagnose the probe', 'printf "diagnose %s\\n" "$CTX_MODULE"'),
        verb('search', 'search the probe', `printf '%s\\n' '${ANSWER}'`),
      ],
      hooks: [hookFile('load-end', 'hooks/on-load', 'printf "hook %s %s\\n" "$CTX_MODULE" "$UNIT"')],
      files: { laws: '@append @laws\n  probe-law: the probe module\'s law\n' },
    });
    const c = (args: readonly string[], extra: Record<string, string> = {}): Promise<Run> => exec(CTX, args, { cwd: sb, env: { ...env, ...extra }, timeout: RUN_MS });
    const has = async (args: readonly string[], text: string): Promise<void> => {
      const r = await c(args);
      ok(r, args.join(' '));
      expect(r.stdout, args.join(' ')).toContain(text);
    };

    // discovery and help, the builtins' tables read from their headers
    await has([], 'probe');
    await has(['--help'], 'ctx run <cmd>');
    await has(['help', '--all'], 'module probe:');
    await has(['unit', 'help'], 'record');
    await has(['unit', 'help', 'load'], 'ctx unit load');
    await has(['probe'], 'hello');
    await has(['probe', 'help', 'hello'], 'ctx probe hello <name>');
    await has(['probe', 'hello', '--help'], 'ctx probe hello <name>');

    // dispatch, --diagnose, and the hook runner over the probe's executables
    await has(['probe', 'hello', 'there'], 'hello probe there\n');
    await has(['probe', '--diagnose'], 'diagnose probe\n');
    await has(['_hooks', 'load-end', 'UNIT', 'u1'], 'hook probe u1\n');

    // the run selection: a command's own pattern and the default both selected, neither run
    // since the command writes nothing on stdout, and a stream passed whole when compaction is off
    const listed = await c(['run', 'ls', join(sb, 'no-such-entry')], { COMPACT_DEBUG: '1' });
    expect(listed.code).not.toBe(0);
    expect(listed.stderr).toContain('selected list.awk');
    const quiet = await c(['run', 'perl', '-e', 'print STDERR "a warning\\n"; exit 3'], { COMPACT_DEBUG: '1' });
    expect(quiet.code).toBe(3);
    expect(quiet.stderr).toContain('selected log.awk (default)');
    const raw = await c(['run', 'printf', 'one\\ntwo\\n'], { COMPACT_DISABLE: '1' });
    expect([raw.code, raw.stdout]).toEqual([0, 'one\ntwo\n']);

    // compose and its check
    const composed = await c(['compose']);
    expect([composed.code, composed.stderr]).toEqual([0, 'compose: composed AGENTS.generated.md\n']);
    ok(await c(['compose', '--check']), 'compose --check');
    expect(existsSync(join(sb, 'AGENTS.generated.md'))).toBe(true);

    // config: the assembly, a key, the schemas, and an owner verb's writes
    await has(['config', 'load'], 'storage.driver');
    await has(['config', 'get', 'storage.driver'], 'posix\n');
    await has(['config', 'schema'], 'search');
    ok(await c(['search', 'config', 'set', 'timeout', '9']), 'search config set');
    await has(['search', 'config', 'get', 'timeout'], '9\n');
    ok(await c(['search', 'config', 'unset', 'timeout']), 'search config unset');
    await has(['search', 'config', 'schema'], 'timeout');

    // the private readers
    await has(['_module', '.contexture/modules/probe/module', 'summary'], 'the no shell probe\n');
    ok(await c(['_reserved', 'record']), '_reserved');
    ok(await c(['_builtin', 'unit']), '_builtin');

    // the search checks: the mode registry, a refused flag, and the fan out to the probe
    await has(['search', '--modes'], 'exact');
    const refused = await c(['search', 'needle', '--limit=none']);
    expect(refused.code).toBe(1);
    await has(['search', 'needle', '--module=probe', '--json'], '"status":"ok"');

    // a feature extension: catalog, info, install, its verb, list, uninstall
    const feature = featurePackage(sb);
    await has(['extension', 'catalog', '--json'], '"pkg-probe"');
    await has(['extension', 'info', feature], 'pkg-probe');
    await has(['_package', join(sb, 'extensions', feature, 'manifest'), 'kind'], 'feature\n');
    const installed = await c(['extension', 'install', feature]);
    expect(installed.code, installed.stderr).toBe(0);
    expect(installed.stdout).toContain('install ran');
    await has(['probed', 'hello'], 'hello from probed');
    await has(['extension', 'list'], 'pkg-probe');
    const removed = await c(['extension', 'uninstall', feature, '--delete-data']);
    expect(removed.code, removed.stderr).toBe(0);
    expect(removed.stdout).toContain('uninstall ran');

    // a driver extension is off until the storage move is reworked: its install refuses up front
    // at format 1 under the same failing shells, before any file lands and without starting sh
    const one = stageFormatOne('posix', 'engine-no-shell-driver', 'copy');
    const driver = driverPackage(one);
    const moved = await exec(CTX, ['extension', 'install', driver], { cwd: one, env, timeout: RUN_MS });
    expect(moved.code).toBe(1);
    expect(moved.stderr).toBe('extension-install: driver extensions are off until the storage move is reworked; nothing installed (ERR_INVALID_TRANSITION)\n');
    expect(readFileSync(join(one, '.contexture/config'), 'utf8')).not.toContain('storage.driver');
    const listedDriver = await exec(CTX, ['extension', 'list'], { cwd: one, env, timeout: RUN_MS });
    expect(listedDriver.code, listedDriver.stderr).toBe(0);
    expect(listedDriver.stdout).not.toContain('natdrv');

    expect(ran()).toEqual([]);
  });

  it('the instrument: a declared part runs its program directly, so no sh or awk starts from PATH, and an extension part hook still runs directly', { timeout: RUN_MS }, async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'engine-no-shell-instrument');
    writeModule(sb, 'modules', 'plain', {
      manifest: '# summary: the plain probe\n',
      verbs: [verb('search', 'search the plain probe', 'printf x')],
      hooks: [hookFile('load-pre', 'hooks/on-point', 'printf x')],
    });
    const c = (args: readonly string[]): Promise<Run> => exec(CTX, args, { cwd: sb, env, timeout: RUN_MS });

    // a filter selected by its command answers in process, so the failing awk never starts
    const listing = await c(['run', 'ls', join(ROOT, 'base')]);
    expect([listing.code, listing.stdout]).toEqual([0, expect.stringContaining('crates')]);
    expect(ran()).toEqual([]);

    // a declared hook runs its program directly, a plain answer over an empty path set
    const hooked = await c(['_hooks', 'load-pre']);
    expect([hooked.code, hooked.stderr]).toEqual([0, '']);
    expect(ran()).toEqual([]);

    // a declared search verb runs its program directly; it prints no JSON, so its answer reads failed
    const searched = await c(['search', 'needle', '--module=plain', '--json']);
    expect(searched.stdout).toContain('"status":"failed"');
    expect(ran()).toEqual([]);

    // a module part hook runs its declared program directly; the failing shim answers 97 and
    // the install stops naming it
    const p = newPkg(sb, 'pkg-part');
    addModule(p, 'parted');
    addFile(p, 'modules/parted/install', 'exit 97', 0o755);
    declareHook(p, 'parted', 'install', 'sh {module}/install');
    writeManifest(p, '1.0.0', ['sh']);
    const r = await c(['extension', 'install', p]);
    expect([r.code, r.stderr]).toEqual([2, expect.stringContaining("the 'parted' module's install hook failed (rc 97)")]);
    expect(ran()).toEqual(['sh']);
  });
  it('out of the shims\' sight: a verb of no executable format runs by /bin/sh, which the C library\'s execvp starts by its path, so the launch census holds that start', async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'engine-no-shell-execvp');
    writeModule(sb, 'modules', 'bare', { manifest: '# summary: the bare probe\n', verbs: [verb('hi', 'a verb of no #! line', 'printf "hi %s\\n" "$CTX_MODULE"')] });
    put(join(sb, '.contexture/modules/bare/scripts/hi'), 'printf "hi %s\\n" "$CTX_MODULE"\n');
    const r = await exec(CTX, ['bare', 'hi'], { cwd: sb, env });
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'hi bare\n', '']);
    expect(ran()).toEqual([]);
    writeFileSync(join(sb, '.contexture/modules/bare/scripts/hi'), '#!/bin/sh\nexec sh -c true\n', { mode: 0o755 });
    expect((await exec(CTX, ['bare', 'hi'], { cwd: sb, env })).code).toBe(97);
    expect(ran()).toEqual(['sh']);
  });
});
