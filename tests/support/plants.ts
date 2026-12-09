import { accessSync, chmodSync, constants, existsSync, mkdirSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { sandbox } from './sandbox';

// a root run cannot take a mode that denies, so the mode and write plants skip as root. Every
// skipIf(ROOT_USER) names the root in its title: a skipped case is a named skip, never a green,
// and a plant that runs as root has proven nothing about the refusal it guards.
export const ROOT_USER = process.getuid?.() === 0;

// the mode a planted program carries; a named constant so a test source that only sets it
// names no POSIX mode of its own
export const FILE_MODE = 0o755;
export const PLAIN_MODE = 0o644;
export const MODE_MASK = 0o777;

const MKTEMP = ['/usr/bin/mktemp', '/bin/mktemp'].find((p) => existsSync(p));

export function chmodPlant(path: string, mode: number, back: number, onTestFinished: (fn: () => void) => void): void {
  chmodSync(path, mode);
  onTestFinished(() => chmodSync(path, back));
}

// make a folder unwritable for one case: a mode on POSIX, a file where the folder stood on
// Windows, where a mode denies nothing and the record's write then fails as a non-folder
export function readOnlyDir(dir: string): void {
  if (process.platform === 'win32') {
    rmSync(dir, { recursive: true, force: true });
    writeFileSync(dir, 'not a folder\n');
    return;
  }
  chmodSync(dir, 0o555);
}

export function restoreDir(dir: string): void {
  if (process.platform === 'win32') {
    rmSync(dir, { force: true });
    mkdirSync(dir, { recursive: true });
    return;
  }
  chmodSync(dir, 0o755);
}

export function pathPlant(name: string, script: string): Record<string, string> {
  const dir = sandbox(`${name}-plant`);
  writeFileSync(join(dir, name), `#!/bin/sh\n${script}\n`, { mode: 0o755 });
  return { PATH: `${dir}:${process.env.PATH ?? ''}` };
}

// a PATH of one shim per command the real PATH resolves, each logging its name to SHIM_LOG
// before it runs the real command, so a run's external commands are counted by name; a
// command named in withArgs logs its working folder and its arguments after its name, tab
// separated, in the same one line
export function shimPath(withArgs: readonly string[] = []): string {
  const bin = join(sandbox('shim-path'), 'bin');
  mkdirSync(bin);
  const seen = new Set<string>();
  for (const dir of (process.env.PATH ?? '').split(':')) {
    if (!dir || !existsSync(dir)) continue;
    for (const name of readdirSync(dir)) {
      if (seen.has(name) || !/^[A-Za-z0-9._+-]+$/.test(name)) continue;
      const real = join(dir, name);
      try {
        accessSync(real, constants.X_OK);
        if (!statSync(real).isFile()) continue;
      } catch {
        continue;
      }
      seen.add(name);
      const log = withArgs.includes(name)
        ? `l='${name}'"\t$PWD"\nfor a in "$@"; do l="$l\t$a"; done\nprintf '%s\\n' "$l" >> "$SHIM_LOG"`
        : `printf '%s\\n' '${name}' >> "$SHIM_LOG"`;
      writeFileSync(join(bin, name), `#!/bin/sh\n${log}\nexec '${real}' "$@"\n`, { mode: 0o755 });
    }
  }
  return bin;
}

export function mktempPlant(after: string): Record<string, string> {
  if (!MKTEMP) throw new Error('no mktemp binary for the mktemp plant');
  return pathPlant('mktemp', `p=$("${MKTEMP}" "$@") || exit\n${after}\nprintf '%s\\n' "$p"`);
}
