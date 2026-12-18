import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { ROOT } from './root';

const WINDOWS = process.platform === 'win32';

// the host's executable name: Windows runs a placed entry by its .exe name, a unix host by the
// bare one; the rule is pure so the shape case pins both sides on one machine
export const exeName = (name: string, platform: NodeJS.Platform = process.platform): string =>
  platform === 'win32' && !name.toLowerCase().endsWith('.exe') ? `${name}.exe` : name;
export const CTX_FILE = exeName('ctx');
export const placedName = (rel: string, exe: boolean = WINDOWS): string =>
  exe && !rel.toLowerCase().endsWith('.exe') ? `${rel}.exe` : rel;

// the native ctx: one multi call binary built from base/Cargo.toml into target/ at the
// repository root. The dev source tree places it as the engine entry; a staged drawer is the
// machine shape, its seven storage and data paths only, and the tests run this binary.
// DEFAULT_BINARY is the built product; the suite runs NATIVE_BINARY, which is DEFAULT_BINARY
// unless the support code's own value names another build. A comparison of two builds runs one
// suite against two products: the value (a path, absolute or from the repository root) makes the
// suite run, place, and log the named binary, and with the value unset nothing changes.
export const DEFAULT_BINARY = join(ROOT, 'target', 'release', CTX_FILE);
export const TEST_BINARY_VAR = 'CTX_TEST_BINARY';
const namedBinary = process.env[TEST_BINARY_VAR] ?? '';
export const NATIVE_BINARY = namedBinary === '' ? DEFAULT_BINARY : resolve(ROOT, namedBinary);
// the product's commit: the launch log's header names the commit the binary was built at, and a
// comparison of two products built at two commits must name each. The support code's own second
// value names it, a companion to the binary's; unset, the header reads the suite's HEAD, which is
// the commit the default build stands at, so a run without the value changes nothing. The value
// never reaches a child (cleanEnv's allow list is PATH, HOME, USER, TZ), and exec.ts refuses a
// value that is not a commit
export const PRODUCT_COMMIT_VAR = 'CTX_TEST_PRODUCT_COMMIT';
const namedCommit = (process.env[PRODUCT_COMMIT_VAR] ?? '').trim();
export const PRODUCT_COMMIT = namedCommit === '' ? null : namedCommit;
export const NATIVE_REL = 'base/.contexture/ctx';
// the drawer's runtime anchor, the one absolute link a machine drawer carries; a dev tree or a
// staged payload holds no anchor (its seven entries are the built binary's hard links, or copies
// where a link cannot be made), and a tracked anchor is never a payload path: it names one
// machine's binary
export const ANCHOR_REL = 'base/.contexture/runtime';
export const PLACED: readonly string[] = [
  'base/.contexture/storage/scripts/store-data',
  'base/.contexture/storage/drivers/posix/driver',
  'base/.contexture/storage/scripts/driver-resolver',
  'base/.contexture/storage/scripts/store-clear',
  'base/.contexture/storage/scripts/store-move',
  'base/.contexture/storage/scripts/driver-behavior',
  'base/.contexture/modules/unit/scripts/data',
];
// the drawer-relative tails of the dev engine entry and the seven placed tools, the paths a
// staged sandbox holds; a spawn of one of them carries the host suffix on Windows
const PLACED_SUFFIXES: readonly string[] = [NATIVE_REL, ...PLACED].map((rel) => rel.replace(/^base/, ''));

// the one spawn naming rule every child passes through: a placed tool's path gets the host
// suffix, and nothing else changes, so a unix command stays byte for byte as written
export function hostCommand(command: string, platform: NodeJS.Platform = process.platform): string {
  if (platform !== 'win32' || /\.exe$/i.test(command)) return command;
  const path = command.replace(/\\/g, '/');
  // the drawer-relative tails match a path that carries a slash before .contexture (absolute,
  // ./, or a parent folder) and the bare drawer-relative form the native-core cases spawn
  const placed = PLACED_SUFFIXES.some((suffix) => path.endsWith(suffix) || path === suffix.replace(/^\//, ''));
  return placed ? `${command}.exe` : command;
}

// the Rust sources under base/, and cargo's output when it runs inside base/ without
// CARGO_TARGET_DIR, never shipped: the stage, the payload censuses, and install.sh's payload
// copy leave them out
export const CARGO_FILES: readonly string[] = ['base/Cargo.toml', 'base/Cargo.lock', 'base/crates', 'base/target'];
export const BUILD_COMMAND = 'CARGO_TARGET_DIR=target cargo build --release --manifest-path base/Cargo.toml';
// a plant that edits production source and runs cargo must name its own CARGO_TARGET_DIR: a
// shared target once served a planted test binary to the real tree (the move-record review's
// lesson), so a plant's target is scratch and the suite's target is this one.

export const isPlaced = (rel: string): boolean => {
  const bare = rel.replace(/\.exe$/i, '');
  return PLACED.includes(bare) || bare === NATIVE_REL || bare === ANCHOR_REL;
};
export const isCargoFile = (rel: string): boolean => CARGO_FILES.some((c) => rel === c || rel.startsWith(`${c}/`));

// builds the binary (a no-op when it is current) and places it; a missing cargo or a failed
// build refuses naming the command
export function buildNative(): void {
  const r = spawnSync('cargo', ['build', '--release', '--quiet', '--manifest-path', join(ROOT, 'base/Cargo.toml')], {
    cwd: ROOT,
    env: { ...process.env, CARGO_TARGET_DIR: join(ROOT, 'target') },
    encoding: 'utf8',
  });
  if (r.error || r.status !== 0) {
    throw new Error(`the native ctx is not built: run ${BUILD_COMMAND} from the repository root\n${r.error ?? r.stderr}`);
  }
  placeNative();
}

const alive = (pid: number): boolean => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === 'EPERM';
  }
};

// removes a placement's copy a process left when it ended between the copy and the rename
// (<dest>.placing-<pid>, its pid gone); a live placement's copy stays
function sweepPlacing(dest: string): void {
  const dir = dirname(dest);
  const lead = `${basename(dest)}.placing-`;
  for (const name of existsSync(dir) ? readdirSync(dir) : []) {
    const pid = name.startsWith(lead) ? name.slice(lead.length) : '';
    if (/^[1-9][0-9]*$/.test(pid) && !alive(Number(pid))) rmSync(join(dir, name), { force: true });
  }
}

// copies the binary to each replaced path through a rename, so a process running the old
// copy keeps its file, and leaves an equal copy untouched; live dev placement and the shipped
// archive stay copies while a staged sandbox links its seven placed paths to the one built
// binary. A Windows archive and a Windows dev tree name each placed path with .exe, the suffix
// Windows runs
export function placeNative(root: string = ROOT, binary: string = NATIVE_BINARY, exe: boolean = WINDOWS): void {
  const bin = readFileSync(binary);
  for (const rel of [NATIVE_REL, ...PLACED]) {
    const dest = join(root, placedName(rel, exe));
    sweepPlacing(dest);
    if (existsSync(dest) && readFileSync(dest).equals(bin)) continue;
    mkdirSync(dirname(dest), { recursive: true });
    const tmp = `${dest}.placing-${process.pid}`;
    copyFileSync(binary, tmp);
    chmodSync(tmp, 0o755);
    renameSync(tmp, dest);
  }
}
