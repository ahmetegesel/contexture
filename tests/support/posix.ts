import { describe, it } from 'vitest';

// The one POSIX-only skip helper. A test file whose cases depend on a POSIX facility Windows
// does not carry names its reasons here, once, and takes its describe and it from the result:
//
//   const { describe, it } = posixOnly('sh', 'modes');
//
// On Windows every declaration made through them is skipped and its title names the reasons;
// on every other host they are the declarations they would have been, titles unchanged. The
// governance posix-only census reads the call and its kinds, refuses a marker-bearing file
// without one, and refuses a kind the file's own source does not carry.
export const POSIX_REASONS = {
  sh: 'a POSIX sh fixture',
  modes: 'POSIX file modes',
  signals: 'POSIX signals',
  exits: 'the 129, 130, 141, and 143 signal exits',
} as const;

export type PosixKind = keyof typeof POSIX_REASONS;

const WINDOWS = process.platform === 'win32';

const suffix = (kinds: readonly PosixKind[]): string => ` (POSIX only: ${kinds.map((k) => POSIX_REASONS[k]).join('; ')})`;

type Collector = (...args: never[]) => unknown;
type Chain = Record<string, Collector>;

// the skipped twin of a collector: a plain call skips its title with the reason named, a
// condition skips whatever its condition says, and each, for, concurrent and the rest chain
// through the skipped form so a generated title still names the reason
function titled<T extends object>(target: T, skippedTarget: T, active: boolean, why: string): T {
  const mark = (title: unknown): unknown => (active && typeof title === 'string' ? `${title}${why}` : title);
  const chainOf = (base: Collector, name: 'each' | 'for', cases: unknown): Collector => {
    const run = (base as unknown as Record<string, (c: unknown) => Collector>)[name]!(cases);
    return (title: unknown, ...rest: unknown[]) => {
      const marked = typeof title === 'function' ? (arg: unknown) => `${(title as (a: unknown) => string)(arg)}${why}` : mark(title);
      return run(marked as never, ...(rest as never[]));
    };
  };
  return new Proxy(target, {
    apply: (_target, _thisArg, args: unknown[]) => {
      const [title, ...rest] = args;
      const call = (active ? skippedTarget : target) as unknown as Collector;
      return call(mark(title) as never, ...(rest as never[]));
    },
    get: (plain, prop, receiver) => {
      if (!active) return Reflect.get(plain, prop, receiver);
      if (prop === 'skipIf' || prop === 'runIf') {
        return () => (title: unknown, ...rest: unknown[]) => (skippedTarget as unknown as Collector)(mark(title) as never, ...(rest as never[]));
      }
      if (prop === 'each' || prop === 'for') {
        return (cases: unknown) => {
          const chained = (skippedTarget as unknown as Chain)[String(prop)](cases as never) as unknown as Collector;
          return (title: unknown, ...rest: unknown[]) => {
            const marked = typeof title === 'function' ? (arg: unknown) => `${(title as (a: unknown) => string)(arg)}${why}` : mark(title);
            return chained(marked as never, ...(rest as never[]));
          };
        };
      }
      if (prop === 'concurrent' || prop === 'sequential' || prop === 'fails') {
        const target = (skippedTarget as unknown as Record<string, unknown>)[String(prop)];
        if (typeof target !== 'function') return Reflect.get(skippedTarget as object, prop, receiver);
        const marked = (title: unknown, ...rest: unknown[]) => (target as Collector).call(skippedTarget, mark(title) as never, ...(rest as never[]));
        const chains = marked as unknown as Record<string, unknown>;
        for (const name of ['each', 'for'] as const) {
          const method = (target as unknown as Record<string, unknown>)[name];
          if (typeof method === 'function') chains[name] = (cases: unknown) => chainOf(target as Collector, name, cases);
        }
        return marked;
      }
      if (prop === 'todo') return Reflect.get(plain, prop, receiver);
      return Reflect.get(skippedTarget as object, prop, receiver);
    },
  });
}

// the one POSIX-only skip helper's engine: on Windows every declaration made through it is
// skipped and its title names the reasons; elsewhere it is the declaration it would have been
function skipped<T extends object>(target: T, skippedTarget: T, kinds: readonly PosixKind[]): T {
  return titled(target, skippedTarget, WINDOWS, suffix(kinds));
}

// fixtureOnly: the driver matrix's second driver is the storage core's posix implementation
// carried as the suite's Rust fixture. Its four unmarked cases run on the hosted row; the full
// matrix stays on the local POSIX run by shard cost, so the Windows leg selects posix alone
// (VITEST_DRIVERS=posix). The census counts this marker under the modes and signals classes
// (the matrix it skips), never as a shell: the fixture driver is a Rust binary. A selected
// fixture is the real describe and it with titles unchanged; an unselected one skips every
// declaration and every generated title, naming the reason.
export function fixtureOnly(selected: boolean, reason: string): { describe: typeof describe; it: typeof it } {
  if (reason.trim() === '') throw new Error('fixtureOnly names the fixture driver reason');
  if (selected) return { describe, it };
  const why = ` (${reason})`;
  return {
    describe: titled(describe, describe.skip as unknown as typeof describe, true, why),
    it: titled(it, it.skip as unknown as typeof it, true, why),
  };
}

// posixOnly: the named skip helper, a condition plus its reasons, usable by describe and it.
export function posixOnly(...kinds: PosixKind[]): { describe: typeof describe; it: typeof it } {
  if (kinds.length === 0) throw new Error('posixOnly names at least one POSIX reason: sh, modes, signals, exits');
  return {
    describe: skipped(describe, describe.skip as unknown as typeof describe, kinds),
    it: skipped(it, it.skip as unknown as typeof it, kinds),
  };
}

// The reasons a mixed file's case names when Windows cannot carry its facility: the POSIX
// helper's sh reason, and the three the Windows selection added. caseSkip is the per-case twin
// of posixOnly: the file keeps its cross-platform cases and skips only these.
export const CASE_SKIP_REASONS = {
  sh: POSIX_REASONS.sh,
  modes: POSIX_REASONS.modes,
  signals: POSIX_REASONS.signals,
  exits: POSIX_REASONS.exits,
  awk: 'system awk',
  extensions: 'the shipped extension runtime is out of scope on Windows',
  argv: 'Windows argv is UTF-16; arbitrary bytes need stdin',
  trailingDot: 'NTFS cannot store a trailing-dot name',
  searchFanout: 'the search fan-out needs about 1,300 process starts per case, past the Windows case bound',
} as const;

export type CaseSkipReason = (typeof CASE_SKIP_REASONS)[keyof typeof CASE_SKIP_REASONS];

// caseSkip: a case or a small group in a mixed file whose facility Windows cannot carry. On
// Windows every declaration made through the result is skipped and its title names the reason;
// on every other host it is the declaration it would have been, titles unchanged. A wholly
// POSIX-only file takes posixOnly instead, so the census still reads its four named reasons.
export function caseSkip(reason: CaseSkipReason): { describe: typeof describe; it: typeof it } {
  if (reason.trim() === '') throw new Error('caseSkip names the reason');
  const why = ` (${reason})`;
  return {
    describe: titled(describe, describe.skip as unknown as typeof describe, WINDOWS, why),
    it: titled(it, it.skip as unknown as typeof it, WINDOWS, why),
  };
}
