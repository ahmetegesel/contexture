import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { pairsOf, viaFilter } from '@support/pairs';
import { ROOT } from '@support/root';
import { stage } from '@support/stage';
import { firstByteDifference } from '@support/tree';
import { staged } from './staged';

const FILTERS = ['cargo-test', 'compiler-errors', 'go-test', 'pytest', 'vitest'] as const;
const PAIRS = join(ROOT, 'extensions/toolchain-filters/tests');

describe.concurrent("the plugin's own filters byte for byte through the staged ctx run --filter", () => {
  it('[modules-r7] the filters and their pairs exist', () => {
    expect(FILTERS).toEqual(['cargo-test', 'compiler-errors', 'go-test', 'pytest', 'vitest']);
    expect(pairsOf(FILTERS, PAIRS).length).toBe(11);
  });

  it.each(pairsOf(FILTERS, PAIRS).map((p) => [p.name, p] as const))('[modules-r7] %s', async (_name, pair) => {
    const r = await viaFilter(staged('pair'), pair.filter, pair.input);
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('');
    expect(firstByteDifference(r.bytes, readFileSync(pair.expected))).toBe(-1);
  });

  it.each(FILTERS)('[modules-r7] the %s filter carries a pair with its expected bytes', (filter) => {
    const owned = pairsOf(FILTERS, PAIRS).filter((p) => p.filter === filter);
    expect(owned.length).toBeGreaterThan(0);
    expect(owned.filter((p) => !existsSync(p.expected))).toEqual([]);
  });

  it('[modules-r7, plugins-r4] a pair reads red when its filter is not staged', async () => {
    const r = await viaFilter(stage('posix', 'unstaged'), 'vitest', join(PAIRS, 'vitest-smoke.in'));
    expect(r.code === 0 && firstByteDifference(r.bytes, readFileSync(join(PAIRS, 'vitest-smoke.expected'))) === -1).toBe(false);
  });
});
