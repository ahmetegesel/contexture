// the native core's projects: the Windows vitest leg runs these and no extension project. The
// shipped extensions are their own POSIX surfaces and their fate is windows-support's; phase B
// names the POSIX-only cases these projects still carry. A harness shape case pins the list
// against the config's declared projects and the test:windows script, so the selection cannot
// drift from either.
export const NATIVE_CORE_PROJECTS: readonly string[] = [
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
];

// the selection itself: what a Windows run keeps from the declared projects
export function windowsSelection(projects: readonly string[]): string[] {
  return projects.filter((p) => NATIVE_CORE_PROJECTS.includes(p));
}
