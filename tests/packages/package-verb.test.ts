import { existsSync, mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, extPath, newPkg, recordPath, recordText, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';


const sandbox = (label: string) => stage('posix', `pkg-verb-${label}`);
const verb = (sb: string, args: string[], opts: { cwd?: string; env?: Record<string, string> } = {}): Promise<Run> =>
  exec(CTX, ['extension', ...args], { cwd: opts.cwd ?? sb, env: opts.env });
const fixture = (sb: string, name: string, root = join(sb, 'catalog')): string => {
  const p = join(root, name);
  mkdirSync(join(p, '.contexture/extensions'), { recursive: true });
  put(join(p, 'README.md'), '# fixture package\n');
  addModule(p, name.replace(/^pkg/, 'm'));
  writeManifest(p);
  return p;
};
const lines = (r: Run) => ({ code: r.code, stdout: r.stdout, stderr: r.stderr });
// the workspace fingerprint, the drawer's scratch and the fixture catalog aside
const clean = (sb: string): string => treeState(sb).split('\n').filter((l) => !l.startsWith('.contexture/tmp') && !l.startsWith('catalog/')).join('\n');
const GO = /on the human's explicit go at the act$/;
const EXIT_TIERS = [0x81, 0x82, 0x8f].join(', ');

describe.concurrent('ctx extension: the group and its help', () => {
  it('[the-engine-r22] the retired ctx package refuses rc 1 naming ctx extension in every form', async () => {
    const sb = sandbox('retired');
    for (const args of [[], ['--help'], ['-h'], ['install'], ['uninstall', 'x'], ['catalog', '--names'], ['info', 'x']]) {
      const r = await exec(CTX, ['package', ...args], { cwd: sb });
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', 'ctx package retired: use ctx extension\n']);
    }
  });

  it('[the-engine-r22] ctx extension bare, help, --help, and -h each list the ten sub-verbs, install, uninstall, and update with the go clause, list, search, catalog, info, guide, new, and check', async () => {
    const sb = sandbox('group');
    for (const args of [[], ['help'], ['--help'], ['-h']]) {
      const r = await verb(sb, args);
      expect(r.code, args.join(' ')).toBe(0);
      expect(r.stderr).toBe('');
      expect(r.stdout).toMatch(/^ {2}ctx extension install \[<extension>\] +\S.*on the human's explicit go at the act$/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension uninstall <extension> +\S.*on the human's explicit go at the act$/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension update <extension>\.\.\. +\S.*on the human's explicit go at the act$/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension list +\S.*read only$/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension search .*read only except --fetch and --probe/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension catalog .*manage the configured catalogs \(add, list, remove, update\)/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension info <extension> .*read only except --fetch and --probe/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension guide \[<topic>\] .*read only$/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension new <name> .*refusing an existing one/m);
      expect(r.stdout).toMatch(/^ {2}ctx extension check <folder> .*pass or fail per check.*writes nothing outside that scratch$/m);
    }
  });

  it('[the-engine-r22] the detail helps state the verb scratch and the unqualified info fetch, and a held tree with no needs proves the scratch row', async () => {
    const sb = sandbox('help-truth');
    const search = await verb(sb, ['search', '--help']);
    expect([search.code, search.stderr]).toEqual([0, '']);
    expect(search.stdout).toContain("reading a held tree's needs uses the verb's scratch folder under the workspace's scratch drawer");
    const info = await verb(sb, ['info', '--help']);
    expect([info.code, info.stderr]).toEqual([0, '']);
    expect(info.stdout).toContain("reading a held tree's needs uses the verb's scratch folder under the workspace's scratch drawer");
    expect(info.stdout).toContain('a named catalog fetches that catalog\'s list alone, while an unqualified name reads every configured list');
    expect(info.stdout).not.toContain('fetch the catalog list and the extension\'s tree');
    const catalog = await verb(sb, ['catalog', '--help']);
    expect([catalog.code, catalog.stderr]).toEqual([0, '']);
    expect(catalog.stdout).toContain("the bare listing's need check uses the verb's scratch folder under the workspace's scratch drawer");
    fixture(sb, 'plainpkg', join(sb, '.contexture', 'catalog'));
    put(join(sb, '.contexture', 'config'), 'catalog.official: none\n');
    rmSync(join(sb, '.contexture', 'tmp'), { recursive: true, force: true });
    const read = await verb(sb, ['info', 'plainpkg']);
    expect([read.code, read.stderr]).toEqual([0, '']);
    expect(existsSync(join(sb, '.contexture', 'tmp'))).toBe(true);
    rmSync(join(sb, '.contexture', 'tmp'), { recursive: true, force: true });
    const list = await verb(sb, ['search']);
    expect([list.code, list.stderr]).toEqual([0, '']);
    expect(existsSync(join(sb, '.contexture', 'tmp'))).toBe(true);
  });

  it('[the-engine-r22] an unknown sub-verb refuses rc 1 with one line naming the ten', async () => {
    const r = await verb(sandbox('unknown'), ['nosuch']);
    expect(r.code).toBe(1);
    expect(r.stdout).toBe('');
    expect(r.stderr).toBe('ctx: extension: unknown sub-verb: nosuch (ctx extension install, ctx extension uninstall, ctx extension update, ctx extension list, ctx extension search, ctx extension catalog, ctx extension info, ctx extension guide, ctx extension new, or ctx extension check)\n');
  });

  it('[the-engine-r22] ctx help prints one usage line per sub-verb, install, uninstall, and update carrying the go clause, list, search, catalog, info, guide, new, and check as they read', async () => {
    const r = await exec(CTX, ['help'], { cwd: sandbox('tophelp') });
    expect(r.code).toBe(0);
    for (const prefix of ['  ctx extension install [<extension>] ', '  ctx extension uninstall <extension> ', '  ctx extension update <extension>... ']) {
      const hits = r.stdout.split('\n').filter((l) => l.startsWith(prefix));
      expect(hits).toHaveLength(1);
      expect(hits[0]).toMatch(GO);
    }
    for (const prefix of ['  ctx extension list ']) {
      const hits = r.stdout.split('\n').filter((l) => l.startsWith(prefix));
      expect(hits).toHaveLength(1);
      expect(hits[0]).toMatch(/read only$/);
    }
    for (const prefix of ['  ctx extension search ', '  ctx extension info ']) {
      const hits = r.stdout.split('\n').filter((l) => l.startsWith(prefix));
      expect(hits).toHaveLength(1);
      expect(hits[0]).toMatch(/read only except --fetch and --probe/);
    }
    const catalog = r.stdout.split('\n').filter((l) => l.startsWith('  ctx extension catalog '));
    expect(catalog).toHaveLength(1);
    expect(catalog[0]).toMatch(/manage the configured catalogs \(add, list, remove, update\)/);
    expect(catalog[0]).toMatch(/read only except add, remove and update$/);
    const guide = r.stdout.split('\n').filter((l) => l.startsWith('  ctx extension guide '));
    expect(guide).toHaveLength(1);
    expect(guide[0]).toMatch(/read the built-in authoring guide in layers/);
    expect(guide[0]).toMatch(/read only$/);
    const created = r.stdout.split('\n').filter((l) => l.startsWith('  ctx extension new '));
    expect(created).toHaveLength(1);
    expect(created[0]).toMatch(/refusing an existing one/);
    expect(created[0]).toMatch(/a working module with a command, help, data, and laws$/);
    const checked = r.stdout.split('\n').filter((l) => l.startsWith('  ctx extension check '));
    expect(checked).toHaveLength(1);
    expect(checked[0]).toMatch(/pass or fail per check/);
    expect(checked[0]).toMatch(/writes nothing outside that scratch$/);
  });

  it.each([
    ['install', '--help'],
    ['install', '-h'],
    ['uninstall', '--help'],
    ['uninstall', '-h'],
  ])('[the-engine-r22] ctx extension %s %s prints the usage, the naming forms, the go line, and the exit codes rc 0', async (sub, flag) => {
    const sb = sandbox('subhelp');
    const r = await verb(sb, [sub, flag]);
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('');
    expect(r.stdout.split('\n')[0]).toBe(sub === 'install' ? 'usage: ctx extension install [<extension>] [--as=<module>=<alias>|--as=container:<name>=<alias>]... [--keep-data|--delete-data] [--backup-old|--delete-old] [--driver-config=<key>=<value>]...' : 'usage: ctx extension uninstall <extension> [--keep-data|--delete-data] [--backup-old|--delete-old]');
    expect(r.stdout).toContain(sub === 'install' ? 'a leading dot or slash (a Windows drive letter too) is a folder path' : "the installed extension's name");
    if (sub === 'install') {
      expect(r.stdout).toContain('an http or https URL ending .tar.gz, .tgz, or .zip is an archive');
      expect(r.stdout).toContain('pin=<sha256 or commit>');
      expect(r.stdout).toContain("the installed name is the subfolder's, else the repository's or the archive's top folder's");
      expect(r.stdout).toContain('a value holding :// or the scp host:path form is a git URL');
      expect(r.stdout).toContain('no git refuses naming the need');
      expect(r.stdout).toContain('a GitHub owner/repo[/subfolder] with its ref after the last @');
    }
    expect(r.stdout).toMatch(sub === 'install' ? /a catalog name .*\.contexture\/catalog\/<name>.*extensions\/<name>/ : /the installed extension's name/);
    expect(r.stdout).toMatch(/^an (un)?install runs only on the human's explicit go at the act; this verb checks no go/m);
    expect(r.stdout).toMatch(/^exit codes: 0 /m);
    // a hook or a recompose under way when the signal comes runs to its end; the uninstaller's
    // recompose follows its removal with no stop between them
    expect(r.stdout).toMatch(
      sub === 'install'
        ? new RegExp(`; ${EXIT_TIERS} a run stopped by a hangup, interrupt, or termination ctx receives: a driver run unwound; a feature run stopped at its next step, nothing changed before its overlay, and once its record lands the extension installed but its extension line unwritten, its hooks and recompose not yet started left unrun, which running the install again finishes$`, 'm')
        : new RegExp(`; ${EXIT_TIERS} a run stopped by a hangup, interrupt, or termination ctx receives: a driver's move back unwound; a feature run stopped at its next step, and once its files are removed its extension line is kept and its data deletes and the recompose wait for the next run, which ctx extension list names as drift$`, 'm'),
    );
  });

  it.each(['--help', '-h'])('[the-engine-r22] ctx extension update %s prints its usage, what it moves, what it refuses, the preview, and the go line rc 0', async (flag) => {
    const r = await verb(sandbox('updatehelp'), ['update', flag]);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n')[0]).toBe('usage: ctx extension update <extension>... [--keep-data|--delete-data]');
    expect(r.stdout).toContain("fetches each named extension's declared source again: a git URL or GitHub source resolves its ref to an exact commit, and an archive URL is re-fetched and its sha256 computed");
    expect(r.stdout).toContain('a folder source has no ref to follow and refuses naming ctx extension install ./<path>');
    expect(r.stdout).toContain('an unchanged archive writes nothing, since only changed content installs');
    expect(r.stdout).toContain('the preview prints first: commands, hooked events, filtered commands, needs, binaries, and containers with each declaration\'s content');
    expect(r.stdout).toMatch(/^update runs only on the human's explicit go at the act; this verb checks no go$/m);
    expect(r.stdout).toMatch(/^exit codes: 0 /m);
  });
});

describe.concurrent('ctx extension list: its help and its argument refusal', () => {
  it.each(['--help', '-h'])('[the-engine-r22] ctx extension list %s prints its usage, the drift classes, and the read only line rc 0 on stdout', async (flag) => {
    const r = await verb(sandbox('listhelp'), ['list', flag]);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n')[0]).toBe('usage: ctx extension list');
    expect(r.stdout).toMatch(/^drift: an extension declared but not installed, installed but not declared, or installed at a version other than its declared source's/m);
    expect(r.stdout).toMatch(/^read only: it writes nothing and installs nothing/m);
  });

  it('[the-engine-r22] ctx extension list with an argument refuses rc 1 with one line, writing nothing', async () => {
    const sb = sandbox('listarg');
    const before = treeState(sb);
    const r = await verb(sb, ['list', 'extra']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', 'ctx: extension list: takes no argument (ctx extension list --help prints its detail)\n']);
    expect(treeState(sb)).toBe(before);
  });
});

describe.concurrent('ctx extension: the refusals before the exec', () => {
  it.each([
    ['install', ['--as=m=n'], 1, 'ctx: extension install: usage: ctx extension install <extension>'],
    ['install', ['a', 'b'], 1, 'ctx: extension install: usage: ctx extension install <extension>'],
    ['uninstall', [], 1, 'ctx: extension uninstall: usage: ctx extension uninstall <extension>'],
    ['install', ['.hidden'], 1, 'ctx: extension install: no extension folder at .hidden'],
    ['uninstall', ['bad name'], 1, "ctx: extension uninstall: malformed extension name 'bad name' (letters, digits, dot, underscore, hyphen; not starting with a dot)"],
    ['install', ['nosuch'], 1, "ctx: extension install: no extension named 'nosuch' in the catalog (name an extension folder path, a value holding a slash, instead)"],
    ['install', ['./catalog/absent'], 1, 'ctx: extension install: no extension folder at ./catalog/absent'],
  ] as const)('[the-engine-r22] ctx extension %s %j refuses rc %i with one line, writing nothing', async (sub, args, rc, line) => {
    const sb = sandbox('refuse');
    put(join(sb, '.contexture/config'), 'catalog.official: none\n');
    const before = treeState(sb);
    const r = await verb(sb, [sub, ...args]);
    expect(r.code).toBe(rc);
    expect(r.stdout).toBe('');
    expect(r.stderr).toBe(`${line}\n`);
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] the group answers before discovery: a broken module adds no warning to its refusal or its help, while ctx help on the same sandbox warns', async () => {
    const sb = sandbox('nodiscovery');
    put(join(sb, '.contexture/config'), 'catalog.official: none\n');
    mkdirSync(join(sb, '.contexture/modules/orphan/scripts'), { recursive: true });
    const refusal = await verb(sb, ['install', 'nosuch']);
    expect(refusal.code).toBe(1);
    expect(refusal.stderr).toBe("ctx: extension install: no extension named 'nosuch' in the catalog (name an extension folder path, a value holding a slash, instead)\n");
    const help = await verb(sb, ['--help']);
    expect(help.code).toBe(0);
    expect(help.stderr).toBe('');
    const top = await exec(CTX, ['help'], { cwd: sb });
    expect(top.code).toBe(0);
    expect(top.stderr).toContain('skipping module orphan: scripts/ without a module file');
  });
});

describe.concurrent('ctx extension: the live verb refusals the driver lifecycle left behind', () => {
  it('[the-engine-r22] --backup-old and --delete-old together refuses rc 1 naming both answers before the preview, writing nothing', async () => {
    const sb = sandbox('both-old');
    const p = fixture(sb, 'pkg-both');
    const before = clean(sb);
    const r = await verb(sb, ['install', p, '--backup-old', '--delete-old']);
    expect([r.code, r.stdout, r.stderr]).toEqual([
      1,
      '',
      'ctx: extension install: --backup-old and --delete-old together; give the one answer the human chose\n',
    ]);
    expect(clean(sb)).toBe(before);
  });

  it('[the-engine-r22] --driver-config with no extension refuses rc 1 naming the extension to name, writing nothing', async () => {
    const sb = sandbox('dcfg-bare');
    const before = clean(sb);
    const r = await verb(sb, ['install', '--driver-config=limit=2']);
    expect([r.code, r.stdout, r.stderr]).toEqual([
      1,
      '',
      "ctx: extension install: --driver-config sets one driver extension's setting; name that extension\n",
    ]);
    expect(clean(sb)).toBe(before);
  });

  it('[the-engine-r22] --driver-config on a feature extension refuses rc 1 naming the extension a feature extension, writing nothing', async () => {
    const sb = sandbox('dcfg-feature');
    const p = fixture(sb, 'pkg-feature');
    const before = clean(sb);
    const r = await verb(sb, ['install', p, '--driver-config=limit=2']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('extension install: preview of pkg-feature');
    expect(r.stderr).toBe("extension-install: --driver-config sets a driver extension's setting, and 'pkg-feature' is a feature extension\n");
    expect(clean(sb)).toBe(before);
  });
});

describe.concurrent('ctx extension: the installer and uninstaller runs', () => {
  it('[the-engine-r22] install by path and uninstall by name answer the run\'s own lines and exit code, the record landed and then removed', async () => {
    const a = sandbox('twin-verb');
    const viaVerb = await verb(a, ['install', fixture(a, 'pkgtwin')]);
    expect(lines(viaVerb)).toEqual({ code: 0, stdout: expect.stringMatching(/^extension-install: installed pkgtwin /m), stderr: 'compose: composed AGENTS.generated.md\n' });
    expect(recordText(a, 'pkgtwin')).toMatch(/^version 1\.0\.0$/m);
    expect(existsSync(extPath(a, 'modules/mtwin/module'))).toBe(true);
    const outVerb = await verb(a, ['uninstall', 'pkgtwin']);
    expect(lines(outVerb)).toEqual({ code: 0, stdout: expect.stringMatching(/^extension-uninstall: removed pkgtwin/m), stderr: 'compose: composed AGENTS.generated.md\n' });
    expect(existsSync(recordPath(a, 'pkgtwin'))).toBe(false);
    expect(existsSync(extPath(a, 'modules/mtwin'))).toBe(false);
  });

  it('[the-engine-r22] a catalog name installs extensions/<name> at the workspace root, and uninstalls by that name', async () => {
    const sb = sandbox('catalog');
    fixture(sb, 'pkgcat', join(sb, 'extensions'));
    const r = await verb(sb, ['install', 'pkgcat']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('extension-install: installed pkgcat');
    expect(existsSync(extPath(sb, 'modules/mcat/module'))).toBe(true);
    const u = await verb(sb, ['uninstall', 'pkgcat']);
    expect(u.code).toBe(0);
    expect(u.stdout).toContain('extension-uninstall: removed pkgcat');
    expect(existsSync(recordPath(sb, 'pkgcat'))).toBe(false);
  });

  it('[the-engine-r22] an extension folder path is read from the working folder, then the extension lands in the workspace root', async () => {
    const sb = sandbox('relpath');
    fixture(sb, 'pkgrel');
    mkdirSync(join(sb, 'sub'), { recursive: true });
    const r = await verb(sb, ['install', '../catalog/pkgrel'], { cwd: join(sb, 'sub') });
    expect(r.code).toBe(0);
    expect(existsSync(recordPath(sb, 'pkgrel'))).toBe(true);
    expect(existsSync(join(sb, 'sub/.contexture/extensions'))).toBe(false);
  });

  it("[the-engine-r22] an inherited CTX_ROOT is overridden: the extension lands in the engine's own workspace", async () => {
    const sb = sandbox('ctxroot');
    const other = sandbox('ctxroot-other');
    const before = treeState(other);
    const r = await verb(sb, ['install', fixture(sb, 'pkgenv')], { env: { CTX_ROOT: other } });
    expect(r.code).toBe(0);
    expect(existsSync(recordPath(sb, 'pkgenv'))).toBe(true);
    expect(treeState(other)).toBe(before);
  });

  it("[the-engine-r22] an extension folder outside the workspace installs into the engine's workspace", async () => {
    const sb = sandbox('outside');
    const other = sandbox('outside-other');
    const p = fixture(other, 'pkgout');
    const r = await verb(sb, ['install', p]);
    expect(r.code).toBe(0);
    expect(existsSync(recordPath(sb, 'pkgout'))).toBe(true);
    expect(existsSync(recordPath(other, 'pkgout'))).toBe(false);
  });

  it('[the-engine-r22] .contexture/plugins/<name> resolves ahead of ./extensions/<name> on install and uninstall', async () => {
    const sb = sandbox('ctxplugins-precedence');
    fixture(sb, 'pkgprec', join(sb, 'extensions'));
    const shadow = join(sb, '.contexture/plugins/pkgprec');
    mkdirSync(join(shadow, '.contexture/extensions'), { recursive: true });
    addModule(shadow, 'mprec-shadow');
    writeManifest(shadow, '2.0.0');
    const r = await verb(sb, ['install', 'pkgprec']);
    expect(r.code).toBe(0);
    expect(recordText(sb, 'pkgprec')).toContain('version 2.0.0');
    expect(existsSync(extPath(sb, 'modules/mprec-shadow/module'))).toBe(true);
    expect(existsSync(extPath(sb, 'modules/mprec/module'))).toBe(false);
    expect((await verb(sb, ['uninstall', 'pkgprec'])).code).toBe(0);
    expect(existsSync(recordPath(sb, 'pkgprec'))).toBe(false);
  });
});
