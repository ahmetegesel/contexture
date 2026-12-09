import { expect } from 'vitest';
import { fixtureOnly } from '../../support/posix';

// the selection is the test's own, so both runs prove the helper without a platform mock
const { describe, it } = fixtureOnly(process.env.FIXTURE_SELECTED === '1', 'the fixture driver is a Rust binary that needs POSIX file modes and signals');

describe('a fixture suite', () => {
  it('a fixture case', () => {
    expect(1 + 1).toBe(2);
  });
});
