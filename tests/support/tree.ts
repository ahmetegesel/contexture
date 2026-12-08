import { createHash } from 'node:crypto';
import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

export function put(path: string, text: string | Buffer, mode = 0o644): string {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text, { mode });
  return path;
}

// a fixture script the engine starts through its interpreter: the executable bit is the unix
// fixture's own detail (Windows ignores it and runs the shebang), so the mode lives here with
// the other host-specific fixture setup rather than in each case that writes one
export function putExec(path: string, text: string): string {
  return put(path, text, 0o755);
}

export function treeState(dir: string): string {
  if (!existsSync(dir)) return '';
  const lines: string[] = [];
  const walk = (d: string): void => {
    for (const name of readdirSync(d).sort()) {
      const p = join(d, name);
      const st = lstatSync(p);
      const rel = relative(dir, p);
      const isDir = st.isDirectory();
      // Windows carries no POSIX mode: the mode reads as the entry's type, so a before and after
      // comparison is stable there and a case that only proves "writes nothing" still runs. Every
      // other host keeps the POSIX mode byte for byte.
      const mode = process.platform === 'win32' ? (isDir ? 'd' : 'f') : (st.mode & 0o777).toString(8);
      if (isDir) {
        lines.push(`${rel}/ ${mode}`);
        walk(p);
      } else {
        lines.push(`${rel} ${mode} ${createHash('sha1').update(readFileSync(p)).digest('hex')}`);
      }
    }
  };
  walk(dir);
  return lines.join('\n');
}

export function firstByteDifference(actual: Buffer, expected: Buffer): number {
  const n = Math.min(actual.length, expected.length);
  for (let i = 0; i < n; i++) if (actual[i] !== expected[i]) return i;
  return actual.length === expected.length ? -1 : n;
}
