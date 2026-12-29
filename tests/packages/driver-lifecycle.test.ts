import { chmodSync, existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { lockPath, moveMarker, RECORD_ROOT } from '../support/drawer';
import { expect } from 'vitest';
import { exec, launch, type Run } from '../support/exec';
import { holdMove } from '../support/locks';
import { addFile, newPkg, recordText, writeManifest } from '../support/packages';
import { alive } from '../support/procs';
import { sandbox as scratch } from '../support/sandbox';
import { stage, stageFormatOne } from '../support/stage';
import { put, treeState } from '../support/tree';
import { hookEnv, seam, twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes', 'signals', 'exits');


const SLOW = { timeout: 1_200_000 };
const sandbox = (label = 'drv') => stageFormatOne('posix', label);
const ctx = (sb: string, args: readonly string[], env: Record<string, string> = {}, input = ''): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, input, timeout: 600_000 });
const install = (sb: string, pkg: string, ...flags: string[]) => ctx(sb, ['extension', 'install', pkg, ...flags]);
const uninstall = (sb: string, pkg: string, ...flags: string[]) => ctx(sb, ['extension', 'uninstall', pkg, ...flags]);
const resolver = (sb: string, args: readonly string[], input = '') =>
  exec('./.contexture/storage/scripts/driver-resolver', args, { cwd: sb, input, env: { CTX_ROOT: sb } });
const keys = async (sb: string, driver: string, ns: string): Promise<string[]> =>
  JSON.parse((await resolver(sb, [`--driver=${driver}`, 'store.list', ns])).stdout).keys;
const scan = async (sb: string, driver: string, ns: string): Promise<string> => (await resolver(sb, [`--driver=${driver}`, 'store.scan', ns])).stdout;
const moveState = async (sb: string): Promise<string> => (await resolver(sb, ['move-state'])).stdout.trim();
const conf = (sb: string): string => (existsSync(join(sb, '.contexture/config')) ? readFileSync(join(sb, '.contexture/config'), 'utf8') : '');
// tree: the workspace's fingerprint, the drawer's scratch and the fixture catalog aside
const tree = (sb: string): string => treeState(sb).split('\n').filter((l) => !l.startsWith('.contexture/tmp') && !l.startsWith('catalog/')).join('\n');
// unconfigure: storage.driver removed as a crash between a move's switch and its record leaves
// it, written to the configuration directly, since ctx store config refuses a hand switch
const unconfigure = (sb: string): void =>
  writeFileSync(join(sb, '.contexture/config'), conf(sb).split('\n').filter((l) => !l.startsWith('storage.driver:')).join('\n'));
// putInto: a put into a driver other than the configured one, the configuration naming it for
// the call alone, since a one off override reads only
async function putInto(sb: string, driver: string, ns: string, key: string, value: string): Promise<Run> {
  const saved = conf(sb);
  writeFileSync(join(sb, '.contexture/config'), `${saved.split('\n').filter((l) => l !== '' && !l.startsWith('storage.driver:')).map((l) => `${l}\n`).join('')}storage.driver: ${driver}\n`);
  try {
    return await resolver(sb, ['store.put', ns, key], value);
  } finally {
    writeFileSync(join(sb, '.contexture/config'), saved);
  }
}
const runs = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('driver-run.'));
const ANSWER = "this needs the human's answer, backup (--backup-old) or delete (--delete-old): relay the question and run it again with the flag the human chooses (the answer is the human's, never a default)";

async function seed(sb: string): Promise<void> {
  for (const key of ['demo/state', 'demo/backlog', 'demo/knowledge', 'demo/journal']) {
    const r = await resolver(sb, ['store.put', 'unit', key], `${key} seeded\n`);
    expect(r.code, r.stderr).toBe(0);
  }
}

async function waitFor(path: string, ms = 240_000): Promise<number> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (existsSync(path)) {
      const pid = Number(readFileSync(path, 'utf8').trim());
      if (pid > 0) return pid;
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`waitFor: ${path} never appeared`);
}

// unchanged: the run that failed left the workspace as it found it: the fingerprint, no
// freeze, no run folder
async function unchanged(sb: string, before: string): Promise<void> {
  expect(tree(sb)).toBe(before);
  expect(await moveState(sb)).toBe('free');
  expect(runs(sb)).toEqual([]);
}

// OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off
// until the storage move is reworked; the driver lifecycle cases below stay skipped and wait with
// that rework. Their installs refuse up front at either record format and a format 2 uninstall
// refuses before the freeze; restore it( once the storage move's rework lands. The install
// refusal itself is proven by its direct test and the outside case at each record format; the one
// live case here is the drawer gate's unreadable configuration.
describe.concurrent('a driver extension install: the answers up front', () => {









































  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] with posix holding records and no answer, no terminal refuses rc 1 with one line naming the extension, what the answer decides, both flags, and that the answer is the human\'s; nothing is written', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    const before = tree(sb);
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('extension install: preview of twin-pkg');
    expect(r.stderr).toBe(`extension-install: installing 'twin-pkg' moves the record from posix into the 'twin' driver and leaves its old posix copy: unit (4 keys); back it up or delete it; ${ANSWER}\n`);
    await unchanged(sb, before);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r22] the flags refuse rc 1 before anything is written: both answers, a driver setting on an uninstall, on a bare install, on a feature extension, an undeclared key, a bad value, a storage variable, and a required setting with no default left unanswered', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb, { config: 'limit: optional integer min 1 default 5\n  A test setting.\n' });
    const f = newPkg(sb, 'pkg-feature');
    addFile(f, 'rhythms/r.md', '@rhythm r\n  use when: never\n  activation: propose\n  1. STEP: r');
    writeManifest(f);
    const req = twinPkg(sb, { name: 'twin-req', driver: 'twinreq', config: 'token: required string\n  A required setting with no default.\n' });
    const before = tree(sb);
    const cases: [Promise<Run>, string][] = [
      [install(sb, p, '--backup-old', '--delete-old'), 'ctx: extension install: --backup-old and --delete-old together; give the one answer the human chose\n'],
      [ctx(sb, ['extension', 'install', '--driver-config=limit=2']), 'ctx: extension install: --driver-config sets one driver extension\'s setting; name that extension\n'],
      [install(sb, f, '--driver-config=limit=2'), "extension-install: --driver-config sets a driver extension's setting, and 'pkg-feature' is a feature extension\n"],
      [install(sb, p, '--backup-old', '--driver-config=size=2'), "extension-install: --driver-config=size=2: the 'twin' driver's config schema declares no key 'size'\n"],
      [install(sb, p, '--backup-old', '--driver-config=limit=zero'), "extension-install: --driver-config=limit=zero: key 'limit': takes an integer, not 'zero' (ERR_SCHEMA_VIOLATION)\n"],
      [ctx(sb, ['extension', 'install', p, '--backup-old'], { CTX_STORAGE_DRIVER: 'posix' }), 'extension-install: the environment sets CTX_STORAGE_DRIVER; a storage variable can point a driver elsewhere, so unset it and run again\n'],
      [install(sb, req, '--backup-old'), "extension-install: installing 'twin-req' needs the 'twinreq' driver's setting 'token', which has no default; this needs the human's answer, a value given as --driver-config=token=<value>: relay the question and run it again with the value the human chooses (the answer is the human's, never a default)\n"],
    ];
    for (const [run, line] of cases) {
      const r = await run;
      expect(r.code).toBe(1);
      expect(r.stderr).toBe(line);
      // a flag the verb refuses prints no preview; an installer refusal prints it first
      expect(r.stdout === '' || r.stdout.startsWith('extension install: preview of')).toBe(true);
    }
    await unchanged(sb, before);
    // the uninstall flag refusal runs on a format 2 drawer: format 1's gate refuses uninstall first
    const flagSb = stage('posix', 'drv-flags-uninstall');
    const beforeFlag = tree(flagSb);
    const flagR = await uninstall(flagSb, 'twin-pkg', '--driver-config=limit=2');
    expect(flagR.code).toBe(1);
    expect(flagR.stderr).toBe('ctx: extension uninstall: --driver-config sets a driver extension\'s setting at its install; an uninstall takes none\n');
    expect(flagR.stdout).toBe('');
    await unchanged(flagSb, beforeFlag);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r22] the question goes through the CTX_PACKAGE_TTY seam once, re-asks an unknown answer, and backs the old copy up; end of input refuses rc 1 writing nothing', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    const before = tree(sb);
    const ended = await ctx(sb, ['extension', 'install', p], { CTX_PACKAGE_TTY: put(join(scratch('seam'), 'none'), '') });
    expect(ended.code).toBe(1);
    expect(ended.stderr).toContain('extension-install: no answer was read; answer backup or delete, or run it again with --backup-old or --delete-old as the human chooses');
    await unchanged(sb, before);
    const posixScan = await scan(sb, 'posix', 'unit');
    const r = await ctx(sb, ['extension', 'install', p], { CTX_PACKAGE_TTY: put(join(scratch('seam'), 'answers'), 'maybe\nbackup\n') });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain("answer backup or delete: extension-install: 'maybe' is no answer; answer backup or delete: ");
    const stamp = /^retired 4 keys in \d+ namespaces, backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+)$/m.exec(r.stdout)?.[1];
    expect(stamp, r.stdout).toBeDefined();
    expect(readFileSync(join(sb, `.contexture/backups/move-${stamp}/unit/scan`), 'utf8')).toBe(posixScan);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    expect(await scan(sb, 'twin', 'unit')).toBe(posixScan);
    expect(conf(sb)).toMatch(/^storage\.driver: twin$/m);
    expect(recordText(sb, 'twin-pkg')).toMatch(/^driver twin\nformat 1\n/m);
    expect(runs(sb)).toEqual([]);
    expect(await moveState(sb)).toBe('free');
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] --delete-old deletes the old posix copy with no backup, a second driver extension is refused while one is installed, and a source listing no key needs no answer, a configured driver line that resolves nothing taking the install from posix', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const posixScan = await scan(sb, 'posix', 'unit');
    const r = await install(sb, twinPkg(sb), '--delete-old');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('unit: 4 keys copied, dumps equal\n');
    expect(r.stdout).toMatch(/^retired 4 keys in \d+ namespaces, no backup kept$/m);
    expect(r.stdout).toMatch(/; the record reads from the 'twin' driver\n$/);
    expect(existsSync(join(sb, '.contexture/backups'))).toBe(false);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    expect(await scan(sb, 'twin', 'unit')).toBe(posixScan);
    const before = tree(sb);
    const second = await install(sb, twinPkg(sb, { name: 'twin2-pkg', driver: 'twin2', root: 'twin2' }), '--delete-old');
    expect(second.code).toBe(1);
    expect(second.stdout).toContain('extension install: preview of twin2-pkg');
    expect(second.stderr).toBe("extension-install: the driver extension 'twin-pkg' is installed, and one driver extension is installed at a time: uninstall it first (ctx extension uninstall twin-pkg)\n");
    await unchanged(sb, before);
    const empty = sandbox();
    writeFileSync(join(empty, '.contexture/config'), 'record.format: 1\nstorage.driver: twin\n');
    const e = await install(empty, twinPkg(empty));
    expect(e.code, e.stderr).toBe(0);
    expect(e.stdout).toMatch(/^retired 0 keys in \d+ namespaces, nothing to back up$/m);
    expect(conf(empty).match(/^storage\.driver: /gm)).toEqual(['storage.driver: ']);
    expect(conf(empty)).toMatch(/^storage\.driver: twin$/m);
  });
});

describe.concurrent('a driver extension install: a failure at each step unwinds to the workspace it found', () => {
  const cases: [string, (sb: string) => string, RegExp, number][] = [
    ['the probe refusing', (sb) => twinPkg(sb, { probe: 'echo "no twin here"; exit 1' }), /^extension-install: the extension's readiness probe answers that this host cannot run it: no twin here\n$/, 1],
    ['the probe failing', (sb) => twinPkg(sb, { probe: 'echo "broken"; exit 7' }), /^extension-install: the extension's readiness probe failed \(rc 7\): broken\n$/, 2],
    ['the behavior test', (sb) => twinPkg(sb, { scanFlip: 'flat' }), /^extension-install: the install failed at the behavior test \(driver behavior: differs at step c01 \(scan of the flat namespace\): stdout differs, 1041 bytes on posix, 1105 on twin\); the install is undone\n$/, 2],
    ['the prepare hook', (sb) => { seam(sb, 'prepare-refuse'); return twinPkg(sb); }, /^extension-install: the install failed at the driver's prepare \(it refused: the twin refuses to prepare\); the install is undone\n$/, 2],
    ['the preflight', (sb) => { put(join(sb, '.contexture/twin', RECORD_ROOT, 'old/state.md'), 'x\n'); return twinPkg(sb, { hooks: false }); }, /^extension-install: the install failed at the preflight \(store-move preflight: error: the target already holds keys and a move never merges, counted below \(ERR_ENTITY_EXISTS\)\); the install is undone\n$/, 2],
    ['the copy', (sb) => { seam(sb, 'fail-batch'); return twinPkg(sb); }, /^extension-install: the install failed at the copy \(store-move copy: error: copying namespace 'unit' stopped after 0 of 4 keys were written: the twin refuses this batch \(ERR_STORAGE_WRITE\)\); unwound: unit 4 written, 0 deleted; the install is undone\n$/, 2],
    ['the unreadable configuration at the gate', (sb) => { writeFileSync(join(sb, '.contexture/config'), Buffer.from('# \xff a note\n', 'latin1')); return twinPkg(sb); }, /^ctx: cannot read the workspace configuration at .*; fix its permissions or contents \(ERR_STORAGE_READ\)\n$/, 2],
    ['the check', (sb) => { seam(sb, 'flip-scan'); return twinPkg(sb); }, /^extension-install: the install failed at the check \(store-move check: error: the check of namespace '[a-z]+' fails: the dumps differ \(ERR_STORAGE_WRITE\)\); unwound: unit 4 written, 4 deleted; the install is undone\n$/, 2],
  ];
  it.each(cases.filter(([label]) => label === 'the unreadable configuration at the gate'))('[the-engine-r17, the-engine-r22] %s', SLOW, async (_label, make, line, rc) => {
    const sb = sandbox();
    await seed(sb);
    const p = make(sb);
    const before = tree(sb);
    const r = await install(sb, p, '--backup-old');
    expect(r.code).toBe(rc);
    if (_label === 'the unreadable configuration at the gate') expect(r.stdout).toBe('');
    else expect(r.stdout).toContain('extension install: preview of twin-pkg');
    expect(r.stderr.split('\n').filter((l) => !l.startsWith('compose:')).join('\n')).toMatch(line);
    await unchanged(sb, before);
    expect(existsSync(join(sb, '.contexture/extensions/.state/twin-pkg.files'))).toBe(false);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip.each(cases.filter(([label]) => label !== 'the unreadable configuration at the gate'))('[the-engine-r17, the-engine-r22] %s', SLOW, async (_label, make, line, rc) => {
    const sb = sandbox();
    await seed(sb);
    const p = make(sb);
    const before = tree(sb);
    const r = await install(sb, p, '--backup-old');
    expect(r.code).toBe(rc);
    if (_label === 'the unreadable configuration at the gate') expect(r.stdout).toBe('');
    else expect(r.stdout).toContain('extension install: preview of twin-pkg');
    expect(r.stderr.split('\n').filter((l) => !l.startsWith('compose:')).join('\n')).toMatch(line);
    await unchanged(sb, before);
    expect(existsSync(join(sb, '.contexture/extensions/.state/twin-pkg.files'))).toBe(false);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] the freeze refusing (a drawer lock folder that cannot hold the marker) unwinds the prepare through the cleanup hook', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    put(lockPath(sb, moveMarker()), 'not a folder\n');
    const before = tree(sb);
    const r = await install(sb, p, '--backup-old');
    expect(r.code).toBe(2);
    expect(r.stdout).toContain('extension install: preview of twin-pkg');
    expect(r.stderr).toMatch(/^(extension-install: the workspace configuration cannot be put back\n)?extension-install: the install failed at the freeze \(driver-resolver: ERROR: the drawer's lock folder cannot hold the storage moving marker \(ERR_STORAGE_WRITE\)\); the install is undone\n$/);
    expect(hookEnv(sb, 'twin-cleanup.env').CTX_DRIVER_DIRECTION).toBe('in');
    await unchanged(sb, before);
  });
});

describe.concurrent('a driver extension install: a hangup or termination during a held step', () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it.each( once the storage move's rework lands.
  it.skip.each([
    ['SIGTERM', 'slow-prepare', 143, 'twin-prepare.pid'],
    ['SIGHUP', 'slow-batch', 129, 'twin-batch.pid'],
    ['SIGTERM', 'slow-prepare-child', 143, 'twin-prepare-child.pid'],
  ] as const)('[the-engine-r17] %s while the %s seam holds stops the held step with every process under it, unwinds, exits %i, and leaves no process', SLOW, async (sig, slow, rc, pidFile) => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    seam(sb, slow);
    const before = tree(sb);
    const run = launch(CTX, ['extension', 'install', p, '--backup-old'], { cwd: sb, input: null, timeout: 600_000 });
    const held = await waitFor(join(sb, '.contexture/tmp', pidFile));
    run.signal(sig);
    const r = await run.result;
    expect(r.code, r.stderr).toBe(rc);
    expect(r.stderr).toMatch(/stopped by a signal during the (driver's prepare|copy)/);
    expect(alive(held)).toBe(false);
    await unchanged(sb, before);
    expect(existsSync(join(sb, '.contexture/twin'))).toBe(false);
  });
});

describe.concurrent('a driver extension install past its check, and under the engine', () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] past the check a failing extension install hook only warns: rc 0, the extension line written, and ctx extension list reads no drift', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    put(join(p, 'hooks/install'), '#!/bin/sh\necho "the twin extension install hook fails" >&2\nexit 1\n', 0o755);
    const r = await install(sb, p, '--delete-old');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain("extension-install: warning: the 'twin-pkg' extension's install hook failed (rc 1); the record already reads from the 'twin' driver, so the install stands: install twin-pkg again to run the hook\n");
    expect(r.stdout).toMatch(/; the record reads from the 'twin' driver\n$/);
    expect(conf(sb)).toMatch(/^extension\.twin-pkg: /m);
    const list = await ctx(sb, ['extension', 'list']);
    expect(list.stdout).toMatch(/^extension list: 1 declared, 1 installed, 0 drift$/m);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] a termination sent to the engine alone reaches the installer, which unwinds before the engine exits 143, leaving no process', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    seam(sb, 'slow-batch');
    const before = tree(sb);
    const run = launch(CTX, ['extension', 'install', p, '--backup-old'], { cwd: sb, input: null, timeout: 600_000 });
    const held = await waitFor(join(sb, '.contexture/tmp/twin-batch.pid'));
    run.signal('SIGTERM');
    const r = await run.result;
    expect(r.code, r.stderr).toBe(143);
    expect(r.stderr).toContain('extension-install: stopped by a signal during the copy');
    expect(alive(held)).toBe(false);
    await unchanged(sb, before);
  });
});

describe.concurrent('a driver extension uninstall moves the record back into posix', () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] the configured driver\'s record moves back byte equal, its storage backed up by the finish hook into the run\'s backup, its setting and driver line gone', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb, { config: 'limit: optional integer min 1 default 5\n  A test setting.\n' });
    expect((await install(sb, p, '--delete-old', '--driver-config=limit=3')).code).toBe(0);
    expect(conf(sb)).toMatch(/^storage\.limit: 3$/m);
    expect((await ctx(sb, ['unit', 'record', 'demo', '--what=written through the twin'])).code).toBe(0);
    const twinScan = await scan(sb, 'twin', 'unit');
    const asked = await uninstall(sb, 'twin-pkg');
    expect([asked.code, asked.stderr]).toEqual([1, `extension-uninstall: uninstalling 'twin-pkg' moves the record back into posix and leaves the 'twin' driver's own storage, the old copy: unit (4 keys); back it up or delete it; ${ANSWER}\n`]);
    const r = await uninstall(sb, 'twin-pkg', '--backup-old');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('unit: 4 keys copied, dumps equal\n');
    const stamp = /the 'twin' driver's own storage, the old copy, moved into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+)\n/.exec(r.stdout)?.[1];
    expect(stamp, r.stdout).toBeDefined();
    expect(r.stdout).toMatch(/; the record reads from posix\n$/);
    expect(await scan(sb, 'posix', 'unit')).toBe(twinScan);
    expect(existsSync(join(sb, `.contexture/backups/move-${stamp}/@twin/store/${RECORD_ROOT}/demo/journal.md`))).toBe(true);
    expect(existsSync(join(sb, '.contexture/twin'))).toBe(false);
    expect(conf(sb)).not.toMatch(/storage\.(driver|limit)/);
    expect(existsSync(join(sb, '.contexture/extensions/storage/drivers/twin'))).toBe(false);
    const env = hookEnv(sb, 'twin-finish.env.out');
    expect(env).toMatchObject({ CTX_DRIVER: 'twin', CTX_DRIVER_DIRECTION: 'out', CTX_DRIVER_OLD_COPY: 'backup', CTX_EXTENSION_NAME: 'twin-pkg' });
    expect(env.CTX_DRIVER_BACKUP).toMatch(new RegExp(`/backups/move-${stamp}/@twin$`));
    expect(Object.keys(env).filter((k) => k.startsWith('CTX_STORAGE_'))).toEqual([]);
    expect(runs(sb)).toEqual([]);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17] a failure through the check unwinds: the posix target holding a key refuses the copy, and the driver stays installed and configured with nothing removed', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--delete-old')).code).toBe(0);
    expect((await putInto(sb, 'posix', 'unit', 'stray/state', 'a stray\n')).code).toBe(0);
    const before = tree(sb);
    const r = await uninstall(sb, 'twin-pkg', '--delete-old');
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toBe("extension-uninstall: the move back into posix failed at the copy into posix (store-move copy: error: the target already holds keys and a move never merges, counted below (ERR_ENTITY_EXISTS)); nothing removed, so twin-pkg stays installed and configured\n");
    await unchanged(sb, before);
    expect(conf(sb)).toMatch(/^storage\.driver: twin$/m);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17] a driver extension installed and not configured moves nothing: its finish out runs when its storage lists a key, then its files go', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--delete-old')).code).toBe(0);
    unconfigure(sb);
    const r = await uninstall(sb, 'twin-pkg', '--delete-old');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).not.toContain('copied');
    expect(r.stdout).toContain("extension-uninstall: the 'twin' driver's own storage, the old copy, deleted\n");
    expect(existsSync(join(sb, '.contexture/twin'))).toBe(false);
    expect(hookEnv(sb, 'twin-finish.env.out').CTX_DRIVER_OLD_COPY).toBe('delete');
  });
});

describe.concurrent('a driver extension reinstall', () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] at the same format a plain update lands when every namespace dumps the same, and a forgotten format bump, a scan defect, or a changed setting is refused with the files rolled back', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const cfg = 'limit: optional integer min 1 default 5\n  A test setting.\n';
    expect((await install(sb, twinPkg(sb, { config: cfg }), '--delete-old')).code).toBe(0);
    const twinScan = await scan(sb, 'twin', 'unit');
    const ok = await install(sb, twinPkg(sb, { config: cfg, version: '1.0.1' }));
    expect(ok.code, ok.stderr).toBe(0);
    expect(ok.stdout).toMatch(/; the record reads as before\n$/);
    expect(recordText(sb, 'twin-pkg')).toContain('version 1.0.1');
    const before = tree(sb);
    const changed = await install(sb, twinPkg(sb, { config: cfg, version: '1.0.2' }), '--driver-config=limit=9');
    expect([changed.code, changed.stderr]).toEqual([1, "extension-install: --driver-config=limit=9 changes a setting of the configured driver 'twin', which holds the record: uninstall twin-pkg, then install it with --driver-config=limit=9\n"]);
    for (const o of [{ root: 'twin2' }, { scanFlip: 'unit' }]) {
      const r = await install(sb, twinPkg(sb, { config: cfg, version: '1.1.0', ...o }));
      expect(r.code).toBe(2);
      expect(r.stdout).toContain('extension install: preview of twin-pkg');
      expect(r.stderr).toBe("extension-install: the update failed at the compare (namespace 'unit' reads differently through the new version, so a format change went unmarked or its reads changed); its files are rolled back and the record reads as before\n");
      await unchanged(sb, before);
      expect(recordText(sb, 'twin-pkg')).toContain('version 1.0.1');
      expect(await scan(sb, 'twin', 'unit')).toBe(twinScan);
    }
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] at another format the record moves out through posix and back in; a failing move in leaves it verified in posix with the old version installed and not configured, and the next install moves it in', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--delete-old')).code).toBe(0);
    const twinScan = await scan(sb, 'twin', 'unit');
    seam(sb, 'fail-batch');
    const failed = await install(sb, twinPkg(sb, { version: '2.0.0', format: 2 }), '--delete-old');
    expect([failed.code]).toEqual([2]);
    expect(failed.stdout).toContain('unit: 4 keys copied, dumps equal\n');
    expect(failed.stdout).toContain("extension-install: the 'twin' driver's old storage deleted\n");
    expect(failed.stderr).toMatch(/^extension-install: the update's move in failed at the copy \(.*\); unwound: unit 4 written, 0 deleted; the record reads from posix, verified, and twin-pkg stays installed at 1\.0\.0, not configured\n$/m);
    expect(await scan(sb, 'posix', 'unit')).toBe(twinScan);
    expect(conf(sb)).not.toMatch(/storage\.driver/);
    expect(recordText(sb, 'twin-pkg')).toMatch(/version 1\.0\.0\n[^]*format 1\n/);
    rmSync(join(sb, '.contexture/twin-seams'), { recursive: true });
    const again = await install(sb, twinPkg(sb, { version: '2.0.0', format: 2 }), '--backup-old');
    expect(again.code, again.stderr).toBe(0);
    expect(recordText(sb, 'twin-pkg')).toContain('format 2');
    expect(await scan(sb, 'twin', 'unit')).toBe(twinScan);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    const up = await install(sb, twinPkg(sb, { version: '3.0.0', format: 3 }), '--backup-old');
    expect(up.code, up.stderr).toBe(0);
    const stamp = /the 'twin' driver's old storage moved into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+)\n/.exec(up.stdout)?.[1];
    expect(stamp, up.stdout).toBeDefined();
    expect(up.stdout).toContain(`backup stamped ${stamp}\nextension-install: installed`);
    expect(existsSync(join(sb, `.contexture/backups/move-${stamp}/@twin/store`))).toBe(true);
    expect(existsSync(join(sb, `.contexture/backups/move-${stamp}/unit/scan`))).toBe(true);
    expect(await scan(sb, 'twin', 'unit')).toBe(twinScan);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] at another format a move in failing at its behavior test, after the move out passed, keeps posix configured: the record reads from posix with the old version installed, and the next install moves it in', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--delete-old')).code).toBe(0);
    const twinScan = await scan(sb, 'twin', 'unit');
    seam(sb, 'fail-behavior');
    const failed = await install(sb, twinPkg(sb, { version: '2.0.0', format: 2 }), '--delete-old');
    expect(failed.code).toBe(2);
    expect(failed.stderr).toMatch(/^extension-install: the update's move in failed at the behavior test \(.*\); the record reads from posix, verified, and twin-pkg stays installed at 1\.0\.0, not configured\n$/m);
    expect(conf(sb)).not.toMatch(/storage\.driver/);
    expect(await scan(sb, 'posix', 'unit')).toBe(twinScan);
    const read = await resolver(sb, ['store.get', 'unit', 'demo/state']);
    expect([read.code, read.stdout, read.stderr]).toEqual([0, 'demo/state seeded\n', '']);
    rmSync(join(sb, '.contexture/twin-seams'), { recursive: true });
    const again = await install(sb, twinPkg(sb, { version: '2.0.0', format: 2 }), '--delete-old');
    expect(again.code, again.stderr).toBe(0);
    expect(await scan(sb, 'twin', 'unit')).toBe(twinScan);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r22] at another format a termination during the move in\'s behavior test, after the move out passed, keeps posix configured and says so', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--backup-old')).code).toBe(0);
    const twinScan = await scan(sb, 'twin', 'unit');
    seam(sb, 'slow-behavior');
    const p = twinPkg(sb, { version: '2.0.0', format: 2 });
    const run = launch(CTX, ['extension', 'install', p, '--backup-old'], { cwd: sb, input: null, timeout: 600_000 });
    const held = await waitFor(join(sb, '.contexture/tmp/twin-behavior.pid'));
    run.signal('SIGTERM');
    const r = await run.result;
    expect(r.code, r.stderr).toBe(143);
    expect(r.stderr).toMatch(/^extension-install: stopped by a signal during the update's move in, at the behavior test; the record reads from posix, verified, and twin-pkg stays installed at 1\.0\.0, not configured\n$/m);
    expect(alive(held)).toBe(false);
    expect(conf(sb)).not.toMatch(/storage\.driver/);
    expect(await scan(sb, 'posix', 'unit')).toBe(twinScan);
    expect(recordText(sb, 'twin-pkg')).toMatch(/version 1\.0\.0\n[^]*format 1\n/);
    expect(await moveState(sb)).toBe('free');
  });
});

describe.concurrent('crash recovery from the move state', () => {
  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] a move into a driver stopped before its switch: the driver\'s cleanup removes what the move made and it stays installed, not configured', SLOW, async () => {
    const sb = sandbox();
    expect((await install(sb, twinPkg(sb))).code).toBe(0);
    unconfigure(sb);
    put(join(sb, '.contexture/twin', RECORD_ROOT, 'half/state.md'), 'half a copy\n');
    holdMove(sb, 'twin', 'dead');
    const r = await uninstall(sb, 'twin-pkg');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain("extension-uninstall: recovered a move into 'twin' stopped before its switch: the record reads from 'posix'; the driver's cleanup removed what the move made; twin-pkg stays installed, not configured\n");
    expect(existsSync(join(sb, '.contexture/twin'))).toBe(false);
    expect(await moveState(sb)).toBe('free');
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] a move back into posix stopped before its switch: the partial posix copy is deleted under a freeze naming posix, then the run proceeds', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--delete-old')).code).toBe(0);
    expect((await putInto(sb, 'posix', 'unit', 'half/state', 'half a copy\n')).code).toBe(0);
    holdMove(sb, 'posix', 'dead', 'twin');
    const r = await uninstall(sb, 'twin-pkg', '--delete-old');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain("extension-uninstall: recovered a move back into posix stopped before its switch: deleted the 1 keys of its partial posix copy; the record reads from 'twin'\n");
    expect(await keys(sb, 'posix', 'unit')).toEqual(['demo/backlog', 'demo/journal', 'demo/knowledge', 'demo/state']);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] a move back into posix stopped after its switch: the driver\'s finish out takes its old storage as answered', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    expect((await install(sb, twinPkg(sb), '--delete-old')).code).toBe(0);
    unconfigure(sb);
    holdMove(sb, 'posix', 'dead', 'twin');
    const r = await uninstall(sb, 'twin-pkg', '--backup-old');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toMatch(/^extension-uninstall: recovered a move back into posix stopped after its switch: the record reads from posix; the 'twin' driver's own storage moved into the backup stamped [0-9-]+; twin-pkg stays installed, not configured\n/m);
    expect(existsSync(join(sb, '.contexture/twin'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/storage/drivers/twin'))).toBe(false);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] past the check a failed old copy step warns rc 0 and keeps its run, and a move into the configured driver stopped after its switch is rolled forward by the next install, finishing that step under the stopped run\'s stamp', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const units = join(sb, RECORD_ROOT, 'demo');
    chmodSync(units, 0o555);
    let first: Run;
    try {
      first = await install(sb, twinPkg(sb), '--backup-old');
    } finally {
      chmodSync(units, 0o755);
    }
    expect(first.code, first.stderr).toBe(0);
    expect(first.stderr).toContain('extension-install: warning: the old copy step did not run: posix still holds the moved records; install twin-pkg again to finish it\n');
    expect(runs(sb)).toHaveLength(1);
    expect(await keys(sb, 'posix', 'unit')).toHaveLength(4);
    holdMove(sb, 'twin', 'dead');
    const again = await install(sb, twinPkg(sb), '--backup-old');
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toMatch(/^extension-install: finished what a stopped run of 'twin-pkg' left after its verify: retired 4 keys in \d+ namespaces, backup stamped [0-9-]+\n/m);
    expect(again.stdout).toMatch(/; the record reads as before\n$/);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    expect(runs(sb)).toEqual([]);
    expect(await moveState(sb)).toBe('free');
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] a stopped run whose old copy step retired every posix key before the run could note it is finished by the next install with no second retire', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const units = join(sb, RECORD_ROOT, 'demo');
    chmodSync(units, 0o555);
    let first: Run;
    try {
      first = await install(sb, twinPkg(sb), '--backup-old');
    } finally {
      chmodSync(units, 0o755);
    }
    expect(first.code, first.stderr).toBe(0);
    const [run] = runs(sb);
    const dir = join(sb, '.contexture/tmp', run);
    // the stopped run's retire run to its end under a freeze, as a run killed before it noted
    // the step leaves it
    const me = String(process.pid);
    expect((await resolver(sb, ['--driver=posix', 'move-freeze', me, 'twin'])).code).toBe(0);
    const retire = await exec('./.contexture/storage/scripts/store-move', ['retire', 'posix', 'backup', readFileSync(join(dir, 'stamp'), 'utf8').trim()], {
      cwd: sb,
      env: { CTX_ROOT: sb, CTX_SCRATCH_ROOT: join(dir, 'in'), CTX_STORAGE_MOVE: me },
    });
    expect(retire.code, retire.stderr).toBe(0);
    expect((await resolver(sb, ['move-release', me])).code).toBe(0);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    const again = await install(sb, twinPkg(sb), '--backup-old');
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toMatch(/^extension-install: finished what a stopped run of 'twin-pkg' left after its verify: its old copy step had already run\n/m);
    expect(runs(sb)).toEqual([]);
    expect(await moveState(sb)).toBe('free');
    const out = await uninstall(sb, 'twin-pkg', '--delete-old');
    expect(out.code, out.stderr).toBe(0);
    expect(await keys(sb, 'posix', 'unit')).toHaveLength(4);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] a crash during the check, after the switch, is rolled forward by the next install: the check run again in the stopped run\'s folder, then its old copy step under its stamp', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    seam(sb, 'slow-check');
    const run = launch(CTX, ['extension', 'install', p, '--backup-old'], { cwd: sb, input: null, group: true, timeout: 600_000 });
    await waitFor(join(sb, '.contexture/tmp/twin-scan.pid'));
    run.signal('SIGKILL');
    await run.result;
    rmSync(join(sb, '.contexture/twin-seams'), { recursive: true });
    expect(conf(sb)).toMatch(/^storage\.driver: twin$/m);
    expect(await keys(sb, 'posix', 'unit')).toHaveLength(4);
    const again = await install(sb, p, '--backup-old');
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toMatch(/^extension-install: finished what a stopped run of 'twin-pkg' left after its verify: its check passed again; retired 4 keys in \d+ namespaces, backup stamped [0-9-]+; the driver's finish ran\n/m);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    expect(runs(sb)).toEqual([]);
    expect(await moveState(sb)).toBe('free');
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[the-engine-r17, the-engine-r-mvf01] a crash during the check whose check no longer passes at the next run, the driver having taken a write, is rolled forward from a fresh posix scan into the stopped run\'s backup, kept whatever the answer, and the uninstall then moves the record back', SLOW, async () => {
    const sb = sandbox();
    await seed(sb);
    const p = twinPkg(sb);
    seam(sb, 'slow-check');
    const run = launch(CTX, ['extension', 'install', p, '--delete-old'], { cwd: sb, input: null, group: true, timeout: 600_000 });
    await waitFor(join(sb, '.contexture/tmp/twin-scan.pid'));
    run.signal('SIGKILL');
    await run.result;
    rmSync(join(sb, '.contexture/twin-seams'), { recursive: true });
    const oldCopy = await scan(sb, 'posix', 'unit');
    expect((await ctx(sb, ['unit', 'record', 'demo', '--what=written after the crash'])).code).toBe(0);
    const again = await install(sb, p, '--delete-old');
    expect(again.code, again.stderr).toBe(0);
    const stamp = /^extension-install: warning: a run of 'twin-pkg' stopped after its switch, and its check run again no longer passes \(.*\), so the 'twin' driver took writes after the stop: the old posix copy was saved from a fresh scan of posix into the backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+), kept whatever the answer, then retired$/m.exec(again.stderr)?.[1];
    expect(stamp, again.stderr).toBeDefined();
    expect(again.stdout).toMatch(/^extension-install: finished what a stopped run of 'twin-pkg' left after its verify: retired 4 keys in \d+ namespaces, backup stamped [0-9-]+; the driver's finish ran\n/m);
    expect(readFileSync(join(sb, `.contexture/backups/move-${stamp}/unit/scan`), 'utf8')).toBe(oldCopy);
    expect(await keys(sb, 'posix', 'unit')).toEqual([]);
    expect(runs(sb)).toEqual([]);
    expect(await moveState(sb)).toBe('free');
    const twinScan = await scan(sb, 'twin', 'unit');
    const back = await uninstall(sb, 'twin-pkg', '--delete-old');
    expect(back.code, back.stderr).toBe(0);
    expect(await scan(sb, 'posix', 'unit')).toBe(twinScan);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it.each( once the storage move's rework lands.
  it.skip.each([
    ['SIGTERM', 'install', 143],
    ['SIGHUP', 'uninstall', 129],
  ] as const)('[the-engine-r17, the-engine-r-mvf01] %s while the %s run recovers a stale move stops the held hook and leaves no process, the freeze kept for the next run', SLOW, async (sig, verb, rc) => {
    const sb = sandbox();
    const p = twinPkg(sb);
    expect((await install(sb, p)).code).toBe(0);
    unconfigure(sb);
    holdMove(sb, 'twin', 'dead');
    seam(sb, 'slow-cleanup');
    const script = verb === 'install' ? ['extension', 'install', p] : ['extension', 'uninstall', 'twin-pkg'];
    const run = launch(CTX, script, { cwd: sb, input: null, timeout: 600_000 });
    const held = await waitFor(join(sb, '.contexture/tmp/twin-cleanup.pid'));
    run.signal(sig);
    const r = await run.result;
    expect(r.code, r.stderr).toBe(rc);
    expect(alive(held)).toBe(false);
    expect(await moveState(sb)).toBe('stale twin');
    rmSync(join(sb, '.contexture/twin-seams'), { recursive: true });
    const again = await uninstall(sb, 'twin-pkg');
    expect(again.code, again.stderr).toBe(0);
    expect(again.stdout).toContain("extension-uninstall: recovered a move into 'twin' stopped before its switch");
    expect(await moveState(sb)).toBe('free');
  });
});












