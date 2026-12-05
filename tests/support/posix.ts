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
  exits: 'the 129, 130, and 143 signal exits',
} as const;

export type PosixKind = keyof typeof POSIX_REASONS;

const WINDOWS = process.platform === 'win32';

const suffix = (kinds: readonly PosixKind[]): string => ` (POSIX only: ${kinds.map((k) => POSIX_REASONS[k]).join('; ')})`;

const mark = (title: unknown, kinds: readonly PosixKind[]): unknown => (WINDOWS && typeof title === 'string' ? `${title}${suffix(kinds)}` : title);

type Collector = (...args: never[]) => unknown;
type Chain = Record<string, Collector>;

// the skipped twin of a collector: a plain call skips its title with the reasons named, a
// condition skips on Windows whatever its condition says, and each, for, concurrent and the
// rest chain through the skipped form so a generated title still names the reasons
function skipped<T extends object>(target: T, skippedTarget: T, kinds: readonly PosixKind[]): T {
  const why = suffix(kinds);
  const chainOf = (base: Collector, name: 'each' | 'for', cases: unknown): Collector => {
    const run = (base as unknown as Record<string, (c: unknown) => Collector>)[name]!(cases);
    return (title: unknown, ...rest: unknown[]) => {
      const titled = typeof title === 'function' ? (arg: unknown) => `${(title as (a: unknown) => string)(arg)}${why}` : mark(title, kinds);
      return run(titled as never, ...(rest as never[]));
    };
  };
  return new Proxy(target, {
    apply: (_target, _thisArg, args: unknown[]) => {
      const [title, ...rest] = args;
      const call = (WINDOWS ? skippedTarget : target) as unknown as Collector;
      return call(mark(title, kinds) as never, ...(rest as never[]));
    },
    get: (plain, prop, receiver) => {
      if (!WINDOWS) return Reflect.get(plain, prop, receiver);
      if (prop === 'skipIf' || prop === 'runIf') {
        return () => (title: unknown, ...rest: unknown[]) => (skippedTarget as unknown as Collector)(mark(title, kinds) as never, ...(rest as never[]));
      }
      if (prop === 'each' || prop === 'for') {
        return (cases: unknown) => {
          const chained = (skippedTarget as unknown as Chain)[String(prop)](cases as never) as unknown as Collector;
          return (title: unknown, ...rest: unknown[]) => {
            const titled = typeof title === 'function' ? (arg: unknown) => `${(title as (a: unknown) => string)(arg)}${why}` : mark(title, kinds);
            return chained(titled as never, ...(rest as never[]));
          };
        };
      }
      if (prop === 'concurrent' || prop === 'sequential' || prop === 'fails') {
        const target = (skippedTarget as unknown as Record<string, unknown>)[String(prop)];
        if (typeof target !== 'function') return Reflect.get(skippedTarget as object, prop, receiver);
        const marked = (title: unknown, ...rest: unknown[]) => (target as Collector).call(skippedTarget, mark(title, kinds) as never, ...(rest as never[]));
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

// posixOnly: the named skip helper, a condition plus its reasons, usable by describe and it.
export function posixOnly(...kinds: PosixKind[]): { describe: typeof describe; it: typeof it } {
  if (kinds.length === 0) throw new Error('posixOnly names at least one POSIX reason: sh, modes, signals, exits');
  return {
    describe: skipped(describe, describe.skip as unknown as typeof describe, kinds),
    it: skipped(it, it.skip as unknown as typeof it, kinds),
  };
}
