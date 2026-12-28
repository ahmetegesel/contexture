import { cpSync, mkdirSync, writeFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { CARGO_FILES, NATIVE_BINARY } from './native';
import { copyPlaced, defaultPlaceMode, linkPlaced, PLACED_ENTRIES, type PlaceMode } from './placed';
import { PRERELEASE } from './probe';
import { ROOT } from './root';
import { sandbox } from './sandbox';


// the second driver, the fixture package's thin Rust program that runs the product file driver
// under another name at another place, runs every contract case on an external driver through
// the resolver
export type Driver = 'posix' | 'fixture';
const ALL: readonly Driver[] = ['posix', 'fixture'];
// a Windows host selects posix alone even without the leg's env: the full two-driver matrix's 553
// executions across projects (542 in the drivers project, 383 skips plus 159 parameter rows, and
// 11 helper skips outside it; an audit estimate, not a measured Windows run) do not fit the
// Windows shard cost, so the hosted rows prove the store contract on the native posix driver and
// the fixture's own binary through its small case. An explicit VITEST_DRIVERS wins, and
// PRERELEASE keeps every driver as the release gate does. The thin fixture crate's own cargo
// tests are a manual run, not a routine gate: the local two-driver matrix and the hosted case
// are the suite's proof.
const DEFAULT = process.platform === 'win32' ? 'posix' : ALL.join(',');
const SELECTED = PRERELEASE ? ALL.join(',') : (process.env.VITEST_DRIVERS ?? DEFAULT);
export const DRIVERS: readonly Driver[] = ALL.filter((d) => SELECTED.split(',').includes(d));
// the fixture driver is the suite's thin second driver, a Rust binary that runs the product file
// driver under another name at another place, so the matrix is cross-platform; it stays on the
// local POSIX run by cost, and the Windows selection's skips name that reason through fixtureOnly.
export const ALL_DRIVERS: readonly Driver[] = ALL;
export const FIXTURE_DRIVER_REASON = 'the full fixture matrix stays on the local POSIX run: its Windows executions do not fit the shard cost';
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

const PLACED_SET = new Set(PLACED_ENTRIES);

function shipped(src: string): boolean {
  const rel = relative(BASE, src);
  if (PLACED_SET.has(rel)) return false;
  return !UNSHIPPED.some((u) => rel === u || rel.startsWith(u + sep));
}

export type RecordFormat = 1 | 2;

function stageWithFormat(format: RecordFormat, driver: Driver = 'posix', label = 'stage', mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY): string {
  const sb = sandbox(`${label}-${driver}`);
  cpSync(BASE, sb, { recursive: true, filter: shipped });
  // the seven placed tools are hard links to the one built binary (copies where the host refuses
  // a link), so a sandbox runs the binary the system has already assessed; a test that removes,
  // renames, replaces, or retimes one of the seven must stage in copy mode instead, where the
  // seven are plain private copies and no mutation touches a link to the shared binary; source
  // names the link source explicitly so a test can prove link shape against a scratch copy
  // without changing the built binary's inode while other workers execute it
  if (mode === 'copy') copyPlaced(sb, source);
  else linkPlaced(sb, source);
  mkdirSync(join(sb, '.contexture', 'tmp'), { recursive: true });
  // the machine-shaped fixture: a current record format, no engine entry, and the seven placed
  // paths as links to this build (or copy-mode copies). A product drawer written by ctx init or
  // ctx migrate instead holds one absolute anchor and the seven as links relative to it; the
  // migrate cases that read that shape build it through ctx init, and a copy runtime is left
  // alone by migrate.
  const config = driver === 'fixture' ? `record.format: ${format}\nstorage.driver: fixture\n` : `record.format: ${format}\n`;
  writeFileSync(join(sb, '.contexture', 'config'), config);
  if (driver === 'fixture') {
    cpSync(FIXTURE_DRIVER, join(sb, '.contexture/extensions/storage/drivers/fixture'), { recursive: true });
  }
  return sb;
}

// stage: a stage at the current record format, 2, for fresh fixtures and the record path
export function stage(driver: Driver = 'posix', label = 'stage', mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY): string {
  return stageWithFormat(2, driver, label, mode, source);
}

// stageFormatOne: an explicit format 1 stage for old-document migration and storage-move cases,
// which need the format 1 workspace those paths work over
export function stageFormatOne(driver: Driver = 'posix', label = 'stage', mode: PlaceMode = defaultPlaceMode(), source: string = NATIVE_BINARY): string {
  return stageWithFormat(1, driver, label, mode, source);
}

// stageCopy: a copy-mode stage for a test that removes, renames, replaces, or retimes a placed
// tool path, so its mutation touches only the sandbox's private copies and never a link to the
// one built binary; the default stage stays linked
export const stageCopy = (driver: Driver = 'posix', label = 'stage', source: string = NATIVE_BINARY): string => stage(driver, label, 'copy', source);

// stageFixture: the fixture driver's stage under a named helper, so the unmarked hosted-row
// case does not read as the two-driver matrix's modes and signals marker (the census maps a direct
// stage('fixture') call and fixtureOnly to those kinds). The fixture is a Rust binary now; the
// hosted-row case stages it here.
export const stageFixture = (label = 'stage'): string => stage('fixture', label);
