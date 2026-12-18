// The wrapper shapes the scanner recognizes: a destructured it/describe or a wrapper object
// whose call sites are cases and describes like any other.
import { describe, it } from 'vitest';

export { describe, it };

export const CASE_SKIP_REASONS = { modes: 'POSIX file modes' } as const;

export function posixOnly(..._kinds: string[]): { describe: typeof describe; it: typeof it } {
  return { describe, it };
}

export function fixtureOnly(_selected: boolean, _reason: string): { describe: typeof describe; it: typeof it } {
  return { describe, it };
}

export function caseSkip(_reason: string): { describe: typeof describe; it: typeof it } {
  return { describe, it };
}
