import { copyFileSync, mkdirSync, renameSync } from 'node:fs';
import { join } from 'node:path';
import { exeName } from './native';

// the fixture driver's part: the thin second driver, a small Rust binary that runs the product
// file driver under the fixture's name and place. The driver carries the host suffix the
// resolver's placed() appends (driver.exe on Windows); every hook is a copy of it under the
// exact module-relative name the engine starts (hooks/<hook>), so the hooks stay
// extensionless: the engine names that path, and sys::program reads the PE's MZ head and starts
// it directly. The tracked part holds its config alone, so a fresh worktree or clone has no
// hooks folder; the placement creates it before the first copy. This is the one place the shape
// lives, so a fresh-tree plant and the global setup cannot drift.
export const fixtureNames = (platform: NodeJS.Platform = process.platform): readonly string[] =>
  [exeName('driver', platform), 'hooks/prepare', 'hooks/finish', 'hooks/cleanup'];
export const FIXTURE_NAMES = fixtureNames();
export const FIXTURE_DRIVER_NAME = exeName('driver');

export function placeFixture(part: string, file: string): void {
  mkdirSync(join(part, 'hooks'), { recursive: true });
  for (const name of FIXTURE_NAMES) {
    const dest = join(part, name);
    const tmp = `${dest}.placing-${process.pid}`;
    copyFileSync(file, tmp);
    renameSync(tmp, dest);
  }
}
