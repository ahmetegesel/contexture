// The one tracked manifest of the test sets: the fast local set, the heavy minimum, and the
// platform sets. The scripts read it: test:fast runs the local cargo, the three extension crates,
// and the fast vitest set; test:heavy runs the named heavy entries one at a time; test:prerelease
// chains test:harness-plugins, the base format check once, the local cargo, test:extensions, the
// logged fast set with its ceiling check, the logged heavy set with its ceiling check, and the
// rule coverage report over the collected runs, with no full vitest run after them because the
// two sets cover every case once. A heavy entry with cases names full-title fragments inside a
// mixed file; an entry without cases is wholly heavy. The audit's split
// (unit#portable-runtime/lane/audit-synthesis/report/SPLIT) is the source of the named minimum;
// no case is cut to reach a wall, and time is printed and never gated.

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
    why: 'the four batch kill cases at 78.9 to 113.0 s each in the measured run, with the live-writer stage case and the two store-move kills at 53 to 79 s',
  },
  {
    file: 'packages/driver-lifecycle.test.ts',
    project: 'packages',
    why: 'the freeze refusal is fast now (a pre-planted marker-file refusal instead of a read-only locks folder); the slow concurrent install, reinstall and recovery cases read about 13 to 49.5 s each (49.5 s slowest reinstall in the 2026-12-21 after reading; about 11 to 42 s in the reviewer\'s fresh reading), wall set by the reinstall case, each paying the behavior test plus the freeze drain; the probe, flag and unreadable-configuration refusals read about 2 to 3 s and fail before the behavior test or freeze drain',
  },
  {
    file: 'drivers/storage-freeze.test.ts',
    project: 'drivers',
    why: 'the move freeze over a recording driver and both driver pairs, its drain and signal cases (the full-wait take bound case retired; the drain keeps its 20 product quiet rounds at 100 ms, now handed in by the caller and asked once a round for all declared namespaces through storage.healths)',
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
    why: 'the installer crash windows; the live-note case launches with the plan stop hold, which ends at 120 s by the wall clock',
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
    why: 'the driver behavior test, 27 cases, 15.7 s single run',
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
    why: 'the plan and the format 0 shell-era step: 20 format 0 cases plus 3 plan cases; format 0 about 162 s, under 29 real migrate runs each paying the freeze drain\'s 20 quiet rounds (nominal 1.9 s, measured about 4.4 s on this stretched host) plus 28 shellEra fixture builds (about 22 s); the LF-block case\'s two full format 0 migrate calls take a named 300 s call bound and 720 s case bound after the fifth hosted rerun\'s x64-2 Windows row hit the 180 s child bound under spawn-cost variance (same product passed at 118.2 s and 11.0 s); the architectural limit stays handed back to rework-the-storage-move and the cases stay on the closed list because no staying test proves the migrate door',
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
  hostedUnix: 'the hosted Linux row: every project, the 91 POSIX-marked files and the POSIX facilities',
  windowsRelease: 'the Windows release row: cargo plus the smoke',
} as const;

// the fast run excludes the wholly heavy files by path and filters the mixed files' heavy cases by
// full-title fragment; the heavy run selects each entry the other way
export const heavyFiles = (): readonly string[] => HEAVY.filter((e) => e.cases === undefined).map((e) => e.file);

export const heavyCasePatterns = (): readonly string[] => HEAVY.flatMap((e) => e.cases ?? []);
