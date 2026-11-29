import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { sandbox } from './sandbox';

// a PATH whose sh, bash, and awk fail (exit 97), each logging its name, ahead of the real PATH;
// a program that starts one of them by its name meets the failing one, and ran() names it
export function failingShells(): { env: Record<string, string>; ran: () => string[] } {
  const dir = sandbox('no-shell');
  const bin = join(dir, 'bin');
  mkdirSync(bin);
  const log = join(dir, 'ran');
  for (const name of ['sh', 'bash', 'awk']) writeFileSync(join(bin, name), `#!/bin/sh\nprintf '%s\\n' '${name}' >> '${log}'\nexit 97\n`, { mode: 0o755 });
  return { env: { PATH: `${bin}:${process.env.PATH ?? ''}` }, ran: () => (existsSync(log) ? readFileSync(log, 'utf8').split('\n').filter(Boolean) : []) };
}
