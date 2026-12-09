import { copyFileSync, mkdirSync, renameSync } from 'node:fs';
import { join } from 'node:path';

// the fixture driver's part: the storage core carried as a Rust binary, every hook a copy of it
// under the name the hook is invoked by. The tracked part holds its config alone, so a fresh
// worktree or clone has no hooks folder; the placement creates it before the first copy. This
// is the one place the shape lives, so a fresh-tree plant and the global setup cannot drift.
export const FIXTURE_NAMES: readonly string[] = ['driver', 'hooks/prepare', 'hooks/finish', 'hooks/cleanup'];

export function placeFixture(part: string, file: string): void {
  mkdirSync(join(part, 'hooks'), { recursive: true });
  for (const name of FIXTURE_NAMES) {
    const dest = join(part, name);
    const tmp = `${dest}.placing-${process.pid}`;
    copyFileSync(file, tmp);
    renameSync(tmp, dest);
  }
}
