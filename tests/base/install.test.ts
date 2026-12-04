import { createHash } from 'node:crypto';
import { accessSync, constants, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { NATIVE_BINARY } from '../support/native';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put, treeState } from '../support/tree';

const INSTALL_SH = join(ROOT, 'install.sh');
const TRIPLES = [
  'aarch64-apple-darwin',
  'x86_64-apple-darwin',
  'x86_64-unknown-linux-musl',
  'aarch64-unknown-linux-musl',
  'x86_64-pc-windows-msvc',
  'aarch64-pc-windows-msvc',
];

// this machine's release platform, the bare asset install.sh picks here
const HOST = (
  {
    'darwin/arm64': 'aarch64-apple-darwin',
    'darwin/x64': 'x86_64-apple-darwin',
    'linux/x64': 'x86_64-unknown-linux-musl',
    'linux/arm64': 'aarch64-unknown-linux-musl',
  } as Record<string, string>
)[`${process.platform}/${process.arch}`];

const assetName = (triple: string): string => `contexture-${triple}${triple.endsWith('-pc-windows-msvc') ? '.exe' : ''}`;

function executable(path: string): boolean {
  try {
    accessSync(path, constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function cargoVersion(): string {
  return readFileSync(join(ROOT, 'base/Cargo.toml'), 'utf8').match(/^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m)?.[1] ?? '';
}

// a local assets folder as install.sh --from reads it: each platform's bare asset and one
// SHA256SUMS over them all, the names the release ships version free
function assets(label: string, entries: readonly { triple: string; body: string | Buffer; mode?: number }[]): string {
  const dir = sandbox(label);
  const sums: string[] = [];
  for (const entry of entries) {
    const name = assetName(entry.triple);
    put(join(dir, name), entry.body, entry.mode ?? 0o755);
    const digest = createHash('sha256').update(readFileSync(join(dir, name))).digest('hex');
    sums.push(`${digest}  ${name}`);
  }
  writeFileSync(join(dir, 'SHA256SUMS'), `${sums.sort((a, b) => a.slice(66).localeCompare(b.slice(66))).join('\n')}\n`);
  return dir;
}

// a stub ctx that records its arguments and exits with STUB_EXIT, so the installer's init
// forward is provable before phase B builds the real ctx init
function initStub(): string {
  return [
    '#!/bin/sh',
    'if [ "${1:-}" = "--version" ]; then printf "ctx 9.9.9\\n"; exit 0; fi',
    'printf "%s\\n" "$*" >> "${STUB_LOG:-/dev/null}"',
    'exit "${STUB_EXIT:-0}"',
    '',
  ].join('\n');
}

// a folder holding a uname that answers the given system and machine, put first on PATH; given
// translated, a sysctl answering sysctl.proc_translated with it, or refusing the key when null
function unameShim(os: string, arch: string, translated?: string | null): Record<string, string> {
  const bin = sandbox('uname-shim');
  put(join(bin, 'uname'), `#!/bin/sh\ncase "$1" in -m) echo ${arch} ;; *) echo ${os} ;; esac\n`, 0o755);
  if (translated !== undefined) {
    const answer = translated === null ? `echo "sysctl: unknown oid '$2'" >&2; exit 1` : `echo ${translated}`;
    put(join(bin, 'sysctl'), `#!/bin/sh\n[ "$1 $2" = "-n sysctl.proc_translated" ] || exit 1\n${answer}\n`, 0o755);
  }
  return { PATH: `${bin}:${process.env.PATH ?? ''}` };
}

const hostIt = HOST ? it : it.skip;

describe.concurrent('the machine installer install.sh', () => {
  hostIt('places the release bare binary for this host at --bin-dir, answers ctx --version, prints the PATH hint, and writes no workspace file', async () => {
    const src = assets('installer-native-assets', [{ triple: HOST!, body: readFileSync(NATIVE_BINARY) }]);
    const bin = sandbox('installer-native-bin');
    const ws = sandbox('installer-native-ws');
    const caller = sandbox('installer-native-caller');
    const home = sandbox('installer-native-home');
    const before = treeState(ws);

    const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`], { cwd: caller, env: { HOME: home } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain(`Installed ctx for ${HOST}`);
    expect(r.stdout).toContain(`Add ${bin} to your PATH`);
    expect(r.stdout).toContain('run ctx init in a workspace');
    expect(executable(join(bin, 'ctx'))).toBe(true);

    const version = await exec(join(bin, 'ctx'), ['--version'], { cwd: caller, env: { HOME: home } });
    expect(version.code, version.stderr).toBe(0);
    expect(version.stdout).toBe(`ctx ${cargoVersion()}\n`);
    expect(treeState(ws)).toBe(before);
  });

  it('defaults to $HOME/.local/bin, creates it, and names it in the PATH hint, while --bin-dir overrides it', async () => {
    const src = assets('installer-default-assets', [{ triple: 'aarch64-apple-darwin', body: initStub() }]);
    const home = sandbox('installer-default-home');
    const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${join(home, 'elsewhere')}`, '--non-interactive'], {
      cwd: sandbox('installer-default-ws'),
      env: { HOME: home, ...unameShim('Darwin', 'arm64') },
    });
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(home, 'elsewhere/ctx'))).toBe(true);
    expect(existsSync(join(home, '.local/bin/ctx'))).toBe(false);

    const dflt = await exec('sh', [INSTALL_SH, `--from=${src}`], {
      cwd: sandbox('installer-default-ws-2'),
      env: { HOME: home, ...unameShim('Darwin', 'arm64') },
    });
    expect(dflt.code, dflt.stderr).toBe(0);
    expect(existsSync(join(home, '.local/bin/ctx'))).toBe(true);
    expect(dflt.stdout).toContain(`Add ${join(home, '.local/bin')} to your PATH`);
  });

  it('a bin folder holding a space is quoted through the placement and the init forward', async () => {
    const src = assets('installer-space-assets', [{ triple: 'x86_64-unknown-linux-musl', body: initStub() }]);
    const parent = sandbox('installer-space-parent');
    const bin = join(parent, 'my bin');
    const ws = join(parent, 'my workspace');
    mkdirSync(ws, { recursive: true });
    const log = join(parent, 'init.log');
    const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`, `--dir=${ws}`, '--non-interactive'], {
      cwd: parent,
      env: { HOME: parent, STUB_LOG: log, ...unameShim('Linux', 'x86_64') },
    });
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(log, 'utf8')).toBe(`init --non-interactive --dir=${ws}\n`);
  });

  it('a bad checksum refuses rc 2 naming the asset, places no ctx, and leaves no staged file', async () => {
    const src = assets('installer-bad-sum-assets', [{ triple: 'x86_64-unknown-linux-musl', body: initStub() }]);
    const sums = join(src, 'SHA256SUMS');
    writeFileSync(sums, readFileSync(sums, 'utf8').replace(/^[0-9a-f]{64}/m, '0'.repeat(64)));
    const bin = sandbox('installer-bad-sum-bin');
    const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`], { cwd: sandbox('installer-bad-sum-ws'), env: { HOME: bin, ...unameShim('Linux', 'x86_64') } });
    expect(r.code, r.stderr).toBe(2);
    expect(r.stderr).toContain('checksum mismatch for contexture-x86_64-unknown-linux-musl');
    expect(existsSync(join(bin, 'ctx'))).toBe(false);
    expect(readdirSync(bin)).toEqual([]);
  });

  it('a missing asset and a missing SHA256SUMS each refuse rc 2 before any write, naming the file', async () => {
    const bare = sandbox('installer-missing-asset');
    writeFileSync(join(bare, 'SHA256SUMS'), `${'1'.repeat(64)}  contexture-other.tar.gz\n`);
    const bin = sandbox('installer-missing-bin');
    const missing = await exec('sh', [INSTALL_SH, `--from=${bare}`, `--bin-dir=${bin}`], { cwd: sandbox('installer-missing-ws'), env: { HOME: bin, ...unameShim('Linux', 'x86_64') } });
    expect(missing.code, missing.stderr).toBe(2);
    expect(missing.stderr).toContain('has no contexture-x86_64-unknown-linux-musl for x86_64-unknown-linux-musl');
    expect(readdirSync(bin)).toEqual([]);

    const noSums = sandbox('installer-no-sums');
    put(join(noSums, 'contexture-x86_64-unknown-linux-musl'), '#!/bin/sh\n');
    const noSumsBin = sandbox('installer-no-sums-bin');
    const r = await exec('sh', [INSTALL_SH, `--from=${noSums}`, `--bin-dir=${noSumsBin}`], { cwd: sandbox('installer-no-sums-ws'), env: { HOME: noSumsBin, ...unameShim('Linux', 'x86_64') } });
    expect(r.code, r.stderr).toBe(2);
    expect(r.stderr).toContain('has no SHA256SUMS');
    expect(readdirSync(noSumsBin)).toEqual([]);
  });

  it('an unsupported platform refuses rc 1 naming the machine, every shipped triple, and the build path, before any write', async () => {
    const bin = sandbox('installer-unsupported-bin');
    const r = await exec('sh', [INSTALL_SH, `--bin-dir=${bin}`], { cwd: sandbox('installer-unsupported-ws'), env: { HOME: bin, ...unameShim('FreeBSD', 'amd64') } });
    expect(r.code, r.stderr).toBe(1);
    expect(r.stderr).toContain('FreeBSD amd64');
    for (const t of TRIPLES) expect(r.stderr).toContain(t);
    expect(existsSync(join(bin, 'ctx'))).toBe(false);
  });

  it('picks each of the six triples from uname and copies exactly that asset, with .exe on Windows', async () => {
    const entries = TRIPLES.map((triple) => ({ triple, body: `# ${triple}\n` }));
    const src = assets('installer-pick-assets', entries);
    const cases = [
      ['Darwin', 'arm64', undefined, 'aarch64-apple-darwin'],
      ['Darwin', 'x86_64', null, 'x86_64-apple-darwin'],
      ['Linux', 'x86_64', undefined, 'x86_64-unknown-linux-musl'],
      ['Linux', 'aarch64', undefined, 'aarch64-unknown-linux-musl'],
      ['MINGW64_NT-10.0-19045', 'x86_64', undefined, 'x86_64-pc-windows-msvc'],
      ['MSYS_NT-10.0-26100', 'arm64', undefined, 'aarch64-pc-windows-msvc'],
    ] as const;
    for (const [os, arch, translated, triple] of cases) {
      const bin = sandbox('installer-pick-bin');
      const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`], {
        cwd: sandbox('installer-pick-ws'),
        env: { HOME: bin, ...unameShim(os, arch, translated) },
      });
      expect(r.code, `${os} ${arch}: ${r.stderr}`).toBe(0);
      expect(r.stdout).toContain(`Installed ctx for ${triple}`);
      const placed = join(bin, triple.endsWith('-pc-windows-msvc') ? 'ctx.exe' : 'ctx');
      expect(readFileSync(placed, 'utf8')).toBe(`# ${triple}\n`);
    }
  });

  it('a shell under Rosetta picks the native aarch64 asset while an untranslated shell keeps x86_64', async () => {
    const src = assets('installer-rosetta-assets', [
      { triple: 'aarch64-apple-darwin', body: '# arm\n' },
      { triple: 'x86_64-apple-darwin', body: '# intel\n' },
    ]);
    for (const [translated, want] of [
      ['1', '# arm\n'],
      ['0', '# intel\n'],
      [null, '# intel\n'],
    ] as const) {
      const bin = sandbox('installer-rosetta-bin');
      const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`], {
        cwd: sandbox('installer-rosetta-ws'),
        env: { HOME: bin, ...unameShim('Darwin', 'x86_64', translated) },
      });
      expect(r.code, `translated ${translated}: ${r.stderr}`).toBe(0);
      expect(readFileSync(join(bin, 'ctx'), 'utf8')).toBe(want);
    }
  });

  it('forwards the old workspace flags to ctx init after placement, with the old --plugins spelling and a spaced --dir', async () => {
    const src = assets('installer-forward-assets', [{ triple: 'x86_64-unknown-linux-musl', body: initStub() }]);
    const parent = sandbox('installer-forward-parent');
    const bin = join(parent, 'bin');
    const ws = join(parent, 'work space');
    mkdirSync(ws, { recursive: true });
    const log = join(parent, 'init.log');
    const run = (args: string[], file = log) =>
      exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`, ...args], {
        cwd: parent,
        env: { HOME: parent, STUB_LOG: file, ...unameShim('Linux', 'x86_64') },
      });

    const full = await run(['--non-interactive', '--extensions=git', `--dir=${ws}`, '--dry-run']);
    expect(full.code, full.stderr).toBe(0);
    expect(readFileSync(log, 'utf8')).toBe(`init --non-interactive --extensions=git --dir=${ws} --dry-run\n`);

    const old = await run(['--plugins=git']);
    expect(old.code, old.stderr).toBe(0);
    expect(readFileSync(log, 'utf8')).toContain('init --plugins=git\n');

    const noFlagLog = join(parent, 'no-flag.log');
    const bare = await run([], noFlagLog);
    expect(bare.code, bare.stderr).toBe(0);
    expect(existsSync(noFlagLog)).toBe(false);
    expect(bare.stdout).toContain('run ctx init in a workspace');
  });

  it('a failing ctx init keeps the machine install and returns its exit code', async () => {
    const src = assets('installer-init-fail-assets', [{ triple: 'x86_64-unknown-linux-musl', body: initStub() }]);
    const bin = sandbox('installer-init-fail-bin');
    const r = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`, '--non-interactive'], {
      cwd: sandbox('installer-init-fail-ws'),
      env: { HOME: bin, STUB_EXIT: '7', ...unameShim('Linux', 'x86_64') },
    });
    expect(r.code).toBe(7);
    expect(r.stderr).toContain('the machine install stands');
    expect(executable(join(bin, 'ctx'))).toBe(true);
  });

  it('says ctx is on the PATH when the bin folder is already in PATH, and only hints otherwise', async () => {
    const src = assets('installer-path-assets', [{ triple: 'x86_64-unknown-linux-musl', body: initStub() }]);
    const bin = sandbox('installer-path-bin');
    const shim = unameShim('Linux', 'x86_64');
    const onPath = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`], {
      cwd: sandbox('installer-path-ws'),
      env: { HOME: bin, ...shim, PATH: `${bin}:${shim.PATH}` },
    });
    expect(onPath.code, onPath.stderr).toBe(0);
    expect(onPath.stdout).toContain('ctx is on your PATH.');
    expect(onPath.stdout).not.toContain('Add ');

    const offPath = await exec('sh', [INSTALL_SH, `--from=${src}`, `--bin-dir=${bin}`], {
      cwd: sandbox('installer-path-ws-2'),
      env: { HOME: bin, ...unameShim('Linux', 'x86_64') },
    });
    expect(offPath.code, offPath.stderr).toBe(0);
    expect(offPath.stdout).toContain(`Add ${bin} to your PATH`);
  });

  it('downloads the version free asset and SHA256SUMS from releases/latest/download, checks the sum, and names a missing asset', async () => {
    const repo = sandbox('installer-release-repo');
    const latest = join(repo, 'releases/latest/download');
    mkdirSync(latest, { recursive: true });
    const name = assetName('x86_64-unknown-linux-musl');
    put(join(latest, name), '#!/bin/sh\nprintf "ctx 9.9.9\\n"\n', 0o755);
    const digest = createHash('sha256').update(readFileSync(join(latest, name))).digest('hex');
    writeFileSync(join(latest, 'SHA256SUMS'), `${digest}  ${name}\n`);

    const bin = sandbox('installer-release-bin');
    const r = await exec('sh', [INSTALL_SH, `--bin-dir=${bin}`], {
      cwd: sandbox('installer-release-ws'),
      env: { HOME: bin, CTX_INSTALL_REPO_URL: `file://${repo}`, ...unameShim('Linux', 'x86_64') },
    });
    expect(r.code, r.stderr).toBe(0);
    expect(executable(join(bin, 'ctx'))).toBe(true);
    expect(r.stdout).toContain(`Installed ctx for x86_64-unknown-linux-musl`);

    const empty = sandbox('installer-release-empty');
    mkdirSync(join(empty, 'releases/latest/download'), { recursive: true });
    writeFileSync(join(empty, 'releases/latest/download/SHA256SUMS'), `${'1'.repeat(64)}  ${name}\n`);
    const missingBin = sandbox('installer-release-missing-bin');
    const missing = await exec('sh', [INSTALL_SH, `--bin-dir=${missingBin}`], {
      cwd: sandbox('installer-release-missing-ws'),
      env: { HOME: missingBin, CTX_INSTALL_REPO_URL: `file://${empty}`, ...unameShim('Linux', 'x86_64') },
    });
    expect(missing.code, missing.stderr).toBe(2);
    expect(missing.stderr).toContain(`failed to download ${name}`);
    expect(missing.stderr).toContain('releases/latest/download');
    expect(readdirSync(missingBin)).toEqual([]);
  });

  it('is valid POSIX sh and answers --help with the install and init options, while an unknown flag refuses rc 1', async () => {
    const syntax = await exec('sh', ['-n', INSTALL_SH], { cwd: sandbox('installer-syntax') });
    expect(syntax.code, syntax.stderr).toBe(0);

    const help = await exec('sh', [INSTALL_SH, '--help'], { cwd: sandbox('installer-help') });
    expect(help.code, help.stderr).toBe(0);
    expect(help.stdout).toContain('usage: install.sh');
    for (const flag of ['--bin-dir', '--from', '--non-interactive', '--extensions', '--plugins', '--dir', '--dry-run']) {
      expect(help.stdout).toContain(flag);
    }
    for (const t of TRIPLES) expect(help.stdout).toContain(t);

    const unknown = await exec('sh', [INSTALL_SH, '--no-such-flag'], { cwd: sandbox('installer-unknown') });
    expect(unknown.code).toBe(1);
    expect(unknown.stderr).toContain('unknown option');
  });
});
