import { cpSync, mkdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { CARGO_FILES, NATIVE_BINARY, PLACED } from './native';
import { PRERELEASE, probeFts5 } from './probe';
import { ROOT } from './root';
import { sandbox } from './sandbox';

export { probeFts5 };

// the second driver, the fixture package's renamed posix copy, runs every contract case on an
// external driver through the resolver
export type Driver = 'posix' | 'fixture';
const ALL: readonly Driver[] = ['posix', 'fixture'];
// a Windows host selects posix alone even without the leg's env: the suite's driver helpers
// spawn the driver file directly and node does not execute a shebang script there. An explicit
// VITEST_DRIVERS wins, and PRERELEASE keeps every driver as the release gate does.
const DEFAULT = process.platform === 'win32' ? 'posix' : ALL.join(',');
const SELECTED = PRERELEASE ? ALL.join(',') : (process.env.VITEST_DRIVERS ?? DEFAULT);
export const DRIVERS: readonly Driver[] = ALL.filter((d) => SELECTED.split(',').includes(d));
// the fixture driver is the POSIX shell driver copied into the suite, so the Windows leg selects
// posix alone (its step sets VITEST_DRIVERS=posix). The matrix keeps both drivers in its walk and
// the fixture half declares its skip by name through fixtureOnly.
export const ALL_DRIVERS: readonly Driver[] = ALL;
export const FIXTURE_DRIVER_REASON = 'the fixture driver is a POSIX shell driver';
export const FIXTURE_SELECTED = DRIVERS.includes('fixture');

const BASE = join(ROOT, 'base');
export const FIXTURE_PACKAGE = join(ROOT, 'tests/fixtures/storage-fixture');
const FIXTURE_DRIVER = join(FIXTURE_PACKAGE, '.contexture/extensions/storage/drivers/fixture');
// the legacy layer path stays unshipped until the idea legacy-sunset retires the composer's
// cleanup; the native ctx's Rust sources never ship, its placed binary does
const UNSHIPPED = [
  join('.contexture', 'tmp'),
  join('.contexture', 'ctx'),
  join('.contexture', 'ctx.exe'),
  join('.contexture', 'runtime'),
  'AGENTS.generated.md',
  join('.contexture', 'laws', 'AGENTS.generated.md'),
  ...CARGO_FILES.map((c) => relative('base', c)),
];

function shipped(src: string): boolean {
  const rel = relative(BASE, src);
  return !UNSHIPPED.some((u) => rel === u || rel.startsWith(u + sep));
}

export function stage(driver: Driver = 'posix', label = 'stage'): string {
  const sb = sandbox(`${label}-${driver}`);
  cpSync(BASE, sb, { recursive: true, filter: shipped });
  mkdirSync(join(sb, '.contexture', 'tmp'), { recursive: true });
  // the machine drawer: a current record format and no engine entry, the seven placed paths
  // being the runtime's storage and data tools
  const config = driver === 'fixture' ? 'record.format: 1\nstorage.driver: fixture\n' : 'record.format: 1\n';
  writeFileSync(join(sb, '.contexture', 'config'), config);
  if (driver === 'fixture') {
    cpSync(FIXTURE_DRIVER, join(sb, '.contexture/extensions/storage/drivers/fixture'), { recursive: true });
  }
  // a unix drawer takes the product's anchor shape: one absolute link to the built binary and the
  // seven entries relative to it, as ctx init and ctx migrate write them. Windows keeps the copies
  // the suite runs (a symlink there needs a privilege the runner lacks, and ctx init and ctx
  // migrate write the anchor shape on Windows from v0.91.0's task).
  if (process.platform !== 'win32') {
    const anchor = join(sb, '.contexture', 'runtime');
    symlinkSync(NATIVE_BINARY, anchor);
    for (const rel of PLACED) {
      const at = join(sb, rel.replace(/^base\//, ''));
      rmSync(at, { force: true });
      mkdirSync(dirname(at), { recursive: true });
      symlinkSync(relative(dirname(at), anchor), at);
    }
  }
  return sb;
}
