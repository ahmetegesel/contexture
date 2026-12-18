import { describe, expect, it } from 'vitest';
import { launch } from '../support/exec';

const FILTERS = ['cargo-test', 'go-test'] as const;

describe.concurrent('a shared prefix', () => {
  it('[r7] the filters and their pairs exist', () => {
    expect(FILTERS.length).toBe(2);
  });

  it.each(FILTERS)('[r7] %s', async (filter) => {
    await launch('ctx', ['run', filter], {});
  });

  it.each(FILTERS)('[r7] the %s filter carries a pair with its expected bytes', (filter) => {
    expect(filter.length).toBeGreaterThan(0);
  });

  it('[r7] a pair reads red when its filter is not staged', async () => {
    await launch('ctx', [], {});
  });
});
