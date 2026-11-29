import { cpSync, existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { hook, shVerb, writeModule } from '../support/modules';
import { failingShells } from '../support/no-shell';
import { addFile, addModule, newPkg, writeManifest } from '../support/packages';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { put } from '../support/tree';

// The engine's own work starts no sh or awk: discovery, help, dispatch, the hook runner, the run
// selection, compose, config, the private readers, the search checks, and package install,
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

// a feature package whose module, verb, laws, data, and package hooks are all executables run
// directly, placed in the workspace catalog so catalog and info read it by name
function featurePackage(sb: string): string {
  const p = newPkg(sb, 'pkg-probe');
  addModule(p, 'probed', true);
  for (const h of ['probe', 'install', 'uninstall']) put(join(p, 'hooks', h), `#!/bin/sh\nprintf '%s\\n' '${h === 'probe' ? 'ready' : `${h} ran`}'\n`, 0o755);
  writeManifest(p);
  cpSync(p, join(sb, 'plugins/pkg-probe'), { recursive: true });
  return 'pkg-probe';
}

// a driver package whose driver is the native posix binary under another name, so its move
// runs the storage core's native tools alone
function driverPackage(sb: string): string {
  const p = newPkg(sb, 'natdrv');
  cpSync(POSIX_PART, join(p, '.contexture/extensions/storage/drivers/natdrv'), { recursive: true });
  writeManifest(p);
  cpSync(p, join(sb, 'plugins/natdrv'), { recursive: true });
  return 'natdrv';
}

describe('the engine starts no sh or awk for its own work', { concurrent: true }, () => {
  it('every engine path answers under a PATH whose sh, bash, and awk fail, and none of the three runs', { timeout: RUN_MS }, async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'engine-no-shell');
    writeModule(sb, 'modules', 'probe', {
      manifest: '# summary: the no shell probe\n# version: 1.0.0\n',
      files: {
        'scripts/hello': shVerb('say hello', 'printf "hello %s %s\\n" "$CTX_MODULE" "$1"', '# usage: ctx probe hello <name>'),
        'scripts/diagnose': shVerb('diagnose the probe', 'printf "diagnose %s\\n" "$CTX_MODULE"'),
        'scripts/search': shVerb('search the probe', `printf '%s\\n' '${ANSWER}'`),
        'hooks/on-load': hook('load-end', 'printf "hook %s %s\\n" "$CTX_MODULE" "$UNIT"'),
        laws: '@append @laws\n  probe-law: the probe module\'s law\n',
      },
    });
    const c = (args: readonly string[], extra: Record<string, string> = {}): Promise<Run> => exec('./.contexture/ctx', args, { cwd: sb, env: { ...env, ...extra }, timeout: RUN_MS });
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

    // the private readers and the private engine entry's configuration form
    await has(['_module', '.contexture/modules/probe/module', 'summary'], 'the no shell probe\n');
    ok(await c(['_reserved', 'record']), '_reserved');
    ok(await c(['_builtin', 'unit']), '_builtin');
    const engine = await exec('./.contexture/engine', ['config', 'driver'], { cwd: sb, env, timeout: RUN_MS });
    expect([engine.code, engine.stdout, engine.stderr]).toEqual([0, 'posix\n', '']);

    // the search checks: the mode registry, a refused flag, and the fan out to the probe
    await has(['search', '--modes'], 'exact');
    const refused = await c(['search', 'needle', '--limit=none']);
    expect(refused.code).toBe(1);
    await has(['search', 'needle', '--module=probe', '--json'], '"status":"ok"');

    // a feature package: catalog, info, install, its verb, list, uninstall
    const feature = featurePackage(sb);
    await has(['package', 'catalog', '--json'], '"pkg-probe"');
    await has(['package', 'info', feature], 'pkg-probe');
    await has(['_package', join(sb, 'plugins', feature, 'manifest'), 'kind'], 'feature\n');
    const installed = await c(['package', 'install', feature]);
    expect(installed.code, installed.stderr).toBe(0);
    expect(installed.stdout).toContain('install ran');
    await has(['probed', 'hello'], 'hello from probed');
    await has(['package', 'list'], 'pkg-probe');
    const removed = await c(['package', 'uninstall', feature, '--delete-data']);
    expect(removed.code, removed.stderr).toBe(0);
    expect(removed.stdout).toContain('uninstall ran');

    // a driver package: the behavior test, the move into it and back, each a native tool
    const driver = driverPackage(sb);
    const moved = await c(['package', 'install', driver]);
    expect(moved.code, moved.stderr).toBe(0);
    await has(['config', 'get', 'storage.driver'], 'natdrv\n');
    const back = await c(['package', 'uninstall', driver, '--delete-old']);
    expect(back.code, back.stderr).toBe(0);

    expect(ran()).toEqual([]);
  });

  it('the instrument: the engine\'s launches of an extension part by sh or awk meet the failing ones, which log that they ran', { timeout: RUN_MS }, async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'engine-no-shell-instrument');
    writeModule(sb, 'modules', 'plain', { manifest: '# summary: the plain probe\n' });
    put(join(sb, '.contexture/modules/plain/scripts/search'), shVerb('search the plain probe', 'printf x'), 0o644);
    put(join(sb, '.contexture/modules/plain/hooks/on-point'), hook('pt', 'printf x'), 0o644);
    const c = (args: readonly string[]): Promise<Run> => exec('./.contexture/ctx', args, { cwd: sb, env, timeout: RUN_MS });

    // a filter selected by its command runs as awk -f; its failure passes the stream whole
    const listing = await c(['run', 'ls', join(ROOT, 'base')]);
    expect([listing.code, listing.stdout]).toEqual([0, expect.stringContaining('crates')]);
    expect(ran()).toEqual(['awk']);

    // a point hook that is not executable runs by sh; its failure warns and the point goes on
    const hooked = await c(['_hooks', 'pt']);
    expect([hooked.code, hooked.stderr]).toEqual([0, 'ctx: hook failed at pt: plain: on-point (rc=97); continuing\n']);
    expect(ran()).toEqual(['awk', 'sh']);

    // a search verb that is not executable runs by sh
    const searched = await c(['search', 'needle', '--module=plain', '--json']);
    expect(searched.stdout).toContain('"status":"failed"');
    expect(ran()).toEqual(['awk', 'sh', 'sh']);

    // a module part hook always runs by sh
    const p = newPkg(sb, 'pkg-part');
    addModule(p, 'parted');
    addFile(p, 'modules/parted/install', '#!/bin/sh\nprintf x', 0o755);
    writeManifest(p);
    const r = await c(['package', 'install', p]);
    expect([r.code, r.stderr]).toEqual([2, expect.stringContaining("the 'parted' module's install hook failed (rc 97)")]);
    expect(ran()).toEqual(['awk', 'sh', 'sh', 'sh']);
  });

  it('out of the shims\' sight: a verb of no executable format runs by /bin/sh, which the C library\'s execvp starts by its path, so the launch census holds that start', async () => {
    const { env, ran } = failingShells();
    const sb = stage('posix', 'engine-no-shell-execvp');
    writeModule(sb, 'modules', 'bare', { manifest: '# summary: the bare probe\n', files: { 'scripts/hi': '# summary: a verb of no #! line\nprintf "hi %s\\n" "$CTX_MODULE"\n' } });
    const r = await exec('./.contexture/ctx', ['bare', 'hi'], { cwd: sb, env });
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'hi bare\n', '']);
    expect(ran()).toEqual([]);
    writeFileSync(join(sb, '.contexture/modules/bare/scripts/hi'), '#!/bin/sh\n# summary: a verb by its #! line\nexec sh -c true\n', { mode: 0o755 });
    expect((await exec('./.contexture/ctx', ['bare', 'hi'], { cwd: sb, env })).code).toBe(97);
    expect(ran()).toEqual(['sh']);
  });
});
