import { expect } from 'vitest';
import { posixOnly } from '../../support/posix';

const { describe, it } = posixOnly('sh', 'signals');

describe('a marked suite', () => {
  it('a POSIX sh and signal case', () => {
    expect(1 + 1).toBe(2);
  });
});

describe.concurrent('a concurrent marked suite', () => {
  it('a concurrent POSIX case', () => {
    expect(1 + 1).toBe(2);
  });
});

it.fails('a marked failing case', () => {
  expect(1 + 1).toBe(3);
});
