import { cpSync, mkdirSync, writeFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { CARGO_FILES } from './native';
import { PRERELEASE, probeFts5 } from './probe';
import { ROOT } from './root';
import { sandbox } from './sandbox';

export { probeFts5 };

// the second driver, the fixture package's renamed posix copy, runs every contract case on an
// external driver through the resolver
export type Driver = 'posix' | 'fixture';
const ALL: readonly Driver[] = ['posix', 'fixture'];
const SELECTED = PRERELEASE ? ALL.join(',') : (process.env.VITEST_DRIVERS ?? ALL.join(','));
export const DRIVERS: readonly Driver[] = ALL.filter((d) => SELECTED.split(',').includes(d));

const BASE = join(ROOT, 'base');
export const FIXTURE_PACKAGE = join(ROOT, 'tests/fixtures/storage-fixture');
const FIXTURE_DRIVER = join(FIXTURE_PACKAGE, '.contexture/extensions/storage/drivers/fixture');
// the legacy layer path stays unshipped until the idea legacy-sunset retires the composer's
// cleanup; the native ctx's Rust sources never ship, its placed binary does
const UNSHIPPED = [
  join('.contexture', 'tmp'),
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
  if (driver === 'fixture') {
    cpSync(FIXTURE_DRIVER, join(sb, '.contexture/extensions/storage/drivers/fixture'), { recursive: true });
    writeFileSync(join(sb, '.contexture', 'config'), 'storage.driver: fixture\n');
  }
  return sb;
}
