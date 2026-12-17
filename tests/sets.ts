// The one tracked manifest of the test sets: the fast local set, the heavy minimum, and the
// platform sets. The scripts read it: test:fast runs the local cargo, the three extension crates,
// and the fast vitest set; test:heavy runs the named heavy entries one at a time; test:prerelease
// chains test:fast, test:heavy, and the full vitest run on the staged payload. A heavy entry with
// cases names full-title fragments inside a mixed file; an entry without cases is wholly heavy.
// The audit's split (unit#portable-runtime/lane/audit-synthesis/report/SPLIT) is the source of the
// named minimum; no case is cut to reach a wall, and the fast wall is reported, never gated.

export type SetCase = {
  readonly file: string;
  readonly project: string;
  readonly cases?: readonly string[];
  readonly why: string;
};

export const PROJECTS = [
  'harness',
  'drivers',
  'unit-record',
  'unit-verbs',
  'governance',
  'filters',
  'engine',
  'hooks',
  'laws',
  'packages',
  'base',
  'store-module',
  'integration',
  'driver-smoke',
  'ast-doc-graph',
  'docs-discipline',
  'toolchain-filters',
] as const;

// the three extension Cargo workspaces outside the base workspace's cargo test: test:extensions
// runs each, and the governance ship-gate census holds their exact commands and floors
export const EXTENSION_CRATES = ['ast-doc-graph', 'docs-discipline', 'toolchain-filters'] as const;

// driver-smoke is the release set alone: test:fast leaves it out, test:heavy carries its files
export const FAST_PROJECTS = PROJECTS.filter((p) => p !== 'driver-smoke');

export const FAST_CLASSES = [
  'the local cargo: the base workspace, 302 run tests over 17 binaries',
  'the extension crates: 283 run tests over the three Cargo workspaces',
  'the core cross-platform logic and contract: every vitest project but driver-smoke, the heavy files and the heavy cases below left out',
] as const;

// the named minimum, one entry at a time below load 8: the kill, lock, freeze, move, large fixture,
// install and driver lifecycle class. Whole-file entries carry the audit's measured wall in the why.
export const HEAVY: readonly SetCase[] = [
  {
    file: 'drivers/batch-crash.test.ts',
    project: 'drivers',
    why: 'the four batch kill cases at 310 to 318 s each, with the live-writer stage case and the two store-move kills at 53 to 79 s',
  },
  {
    file: 'packages/driver-lifecycle.test.ts',
    project: 'packages',
    why: 'the six driver-lifecycle cases at 505.3, 477.1, 279.8, 274.4, 267.1 and 244.7 s, and the file\'s crash and reinstall cases',
  },
  {
    file: 'drivers/storage-freeze.test.ts',
    project: 'drivers',
    why: 'the move freeze over a recording driver and both driver pairs, 278.4 s at the take bound',
  },
  {
    file: 'drivers/storage-freeze-native.test.ts',
    project: 'drivers',
    why: 'the native drain over another workspace\'s namespaces, 118.3 s',
  },
  {
    file: 'packages/driver-fixture.test.ts',
    project: 'packages',
    why: 'the fixture driver\'s lifecycle and container moves, 234.7 s at the prepare case',
  },
  {
    file: 'packages/part-hooks.test.ts',
    project: 'packages',
    why: 'the package part hooks through a driver install, 158.1 s',
  },
  {
    file: 'packages/hook-identity.test.ts',
    project: 'packages',
    why: 'the part hook identity through a driver install, 155.8 s',
  },
  {
    file: 'packages/into-discovery.test.ts',
    project: 'packages',
    why: 'the install into discovery through the engine, resolver and rhythm list, 147.5 s',
  },
  {
    file: 'packages/install-refusals.test.ts',
    project: 'packages',
    why: 'the driver name and collision refusals, 112.5 s',
  },
  {
    file: 'packages/install-overlay.test.ts',
    project: 'packages',
    why: 'the six package shapes and the driver record, 93.6 s',
  },
  {
    file: 'packages/held-groups.test.ts',
    project: 'packages',
    why: 'the held process groups, 85.0 s',
  },
  {
    file: 'packages/installer-crash.test.ts',
    project: 'packages',
    why: 'the installer crash windows',
  },
  {
    file: 'packages/installer-settle.test.ts',
    project: 'packages',
    why: 'the installer settle and its left stage',
  },
  {
    file: 'packages/installer-signals.test.ts',
    project: 'packages',
    why: 'the installer signals and their cleanup',
  },
  {
    file: 'drivers/store-move.test.ts',
    project: 'drivers',
    why: 'the store move between posix and the fixture driver, 203.9 s',
  },
  {
    file: 'drivers/store-contract-posix.test.ts',
    project: 'drivers',
    cases: ['[the-engine-r24] finds the lock by the one folder rule'],
    why: 'the lock found by the one folder rule, the full 60 s lock wait',
  },
  {
    file: 'drivers/store-posix-native.test.ts',
    project: 'drivers',
    why: 'the posix store on disk and the one-pass scan, 300 s bounds',
  },
  {
    file: 'drivers/store-sweep-native.test.ts',
    project: 'drivers',
    why: 'the sweep on posix and its planted content, 180 s bounds',
  },
  {
    file: 'drivers/driver-behavior.test.ts',
    project: 'drivers',
    why: 'the driver behavior test, 60.3 s',
  },
  {
    file: 'drivers/lock-wait.test.ts',
    project: 'drivers',
    why: 'the namespace and unit lock waits, 115.3 s',
  },
  {
    file: 'engine/data-lock-race.test.ts',
    project: 'engine',
    why: 'the configuration and namespace lock races, 71.6 and 69.2 s',
  },
  {
    file: 'engine/migrate.test.ts',
    project: 'engine',
    cases: ['ctx migrate: the plan and the dry run', 'ctx migrate: the format 0 shell-era step'],
    why: 'the plan and the format 0 shell-era step, 14 cases over 10 s and the whole step at 63.5 s',
  },
  {
    file: 'unit-verbs/migrate-sweep.test.ts',
    project: 'unit-verbs',
    cases: ['a termination, an interrupt, or a hangup stops the sweep'],
    why: 'the 4,500-file sweep signal case, 65.1 s',
  },
  {
    file: 'unit-verbs/list-nudge.test.ts',
    project: 'unit-verbs',
    cases: ['a sweep stopped by a signal removes its mark'],
    why: 'the 4,500-file sweep mark case, 13.9 s under load',
  },
  {
    file: 'unit-verbs/storage-faults-native.test.ts',
    project: 'unit-verbs',
    cases: ['KR-b [the-engine-r18]'],
    why: 'KR-b, the full 60 s unit lock wait',
  },
  {
    file: 'unit-verbs/search-identity.test.ts',
    project: 'unit-verbs',
    why: 'the nine query matrices at 59 to 62 s each and their null check',
  },
  {
    file: 'unit-verbs/verb-output-native.test.ts',
    project: 'unit-verbs',
    why: 'the verb output census, its beforeAll 187.0 s loaded and 191.6 s alone',
  },
  {
    file: 'unit-record/transfer-native.test.ts',
    project: 'unit-record',
    cases: ['a unit lock held past the wait refuses rc 2 naming it'],
    why: 'the transfer-native held lock, 67.0 s',
  },
  {
    file: 'engine/config-owner.test.ts',
    project: 'engine',
    cases: ['does not spin when a stale lock cannot be removed'],
    why: 'the stale configuration lock wait, 119.1 s',
  },
  {
    file: 'engine/config-owner-native.test.ts',
    project: 'engine',
    cases: ['a live holder refuses the writer rc 2 ERR_STORAGE_LOCKED'],
    why: 'the live configuration lock wait, 117.3 s',
  },
  {
    file: 'engine/config.test.ts',
    project: 'engine',
    cases: ['install/uninstall preserves comments and unrelated keys byte-exact'],
    why: 'the config.lock writer integration and its stage race, 118.7 s',
  },
  {
    file: 'driver-smoke/families.test.ts',
    project: 'driver-smoke',
    why: 'the release smoke families, 9 cases',
  },
  {
    file: 'driver-smoke/planted-bypass.test.ts',
    project: 'driver-smoke',
    why: 'the release smoke bypass plant',
  },
];

export const PLATFORM = {
  local: 'macOS and Linux: the fast set and the heavy set, one heavy entry at a time below load 8',
  hostedWindows:
    'the hosted Windows rows: the native core\'s 14 projects, 3,211 declared cases per triple, 975 skips, the Windows-only paths and the 51 cfg(windows) cargo tests; the extension projects stay out of scope',
  hostedUnix: 'the hosted macOS and Linux rows: every project, the 91 POSIX-marked files and the POSIX facilities',
  windowsRelease: 'the Windows release row: cargo plus the smoke',
} as const;

// the fast run excludes the wholly heavy files by path and filters the mixed files' heavy cases by
// full-title fragment; the heavy run selects each entry the other way
export const heavyFiles = (): readonly string[] => HEAVY.filter((e) => e.cases === undefined).map((e) => e.file);

export const heavyCasePatterns = (): readonly string[] => HEAVY.flatMap((e) => e.cases ?? []);
