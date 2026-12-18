import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { launch } from '../support/exec';

beforeAll(async () => {
  await launch('ctx', ['unit', 'list'], {});
});

afterAll(() => {
  expect(1).toBe(1);
});

describe('suite hooks', () => {
  beforeAll(async () => {
    await launch('ctx', ['unit', 'list'], {});
  });

  it('a suite case that starts nothing', () => {
    expect(1).toBe(1);
  });
});
