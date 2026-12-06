import { expect, it } from 'vitest';
import { caseSkip, CASE_SKIP_REASONS } from '../../support/posix';

// the mixed shape: a cross-platform case runs on every host, and only the case caseSkip wraps
// skips on Windows, its title naming the reason
it('a cross-platform case', () => {
  expect(1 + 1).toBe(2);
});

const mixed = caseSkip(CASE_SKIP_REASONS.sh);
mixed.it('a POSIX case', () => {
  expect(1 + 1).toBe(2);
});
