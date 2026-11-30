import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { filter, writeModule } from '../support/modules';
import { owner, pairsOf, viaFilter } from '../support/pairs';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { firstByteDifference } from '../support/tree';

// the three filters the binary carries, the fixed list the pairs are judged against
const FILTERS = ['diff', 'list', 'log'] as const;
const PAIRS = join(ROOT, 'tests/filters/pairs');

describe.concurrent('the builtin run filters byte for byte through the staged ctx run --filter', () => {
  it('[modules-r7] the fixed list is the three native filters, each owning a pair', () => {
    expect([...FILTERS]).toEqual(['diff', 'list', 'log']);
    expect(new Set(pairsOf(FILTERS, PAIRS).map((p) => p.filter))).toEqual(new Set(FILTERS));
  });

  it.each(pairsOf(FILTERS, PAIRS).map((p) => [p.name, p] as const))('[modules-r7] %s', async (_name, pair) => {
    const r = await viaFilter(stage('posix', 'pair'), pair.filter, pair.input);
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('');
    expect(firstByteDifference(r.bytes, readFileSync(pair.expected))).toBe(-1);
  });

  it.each(FILTERS)('[modules-r7] the %s filter carries a pair with its expected bytes', (filter) => {
    const owned = pairsOf(FILTERS, PAIRS).filter((p) => p.filter === filter);
    expect(owned.length).toBeGreaterThan(0);
    expect(owned.filter((p) => !existsSync(p.expected))).toEqual([]);
  });

  it('[modules-r7] a filter that answers nothing reads red against a pair', async () => {
    const sb = stage('posix', 'pair-empty');
    writeModule(sb, 'modules', 'empty', { files: { 'filters/empty.awk': filter({ filter: 'empty' }, '{ }') } });
    const pair = pairsOf(FILTERS, PAIRS).find((p) => p.filter === 'log')!;
    const r = await viaFilter(sb, 'empty', pair.input);
    expect(r.code).toBe(0);
    expect(firstByteDifference(r.bytes, readFileSync(pair.expected))).not.toBe(-1);
  });

  it('[modules-r7] a planted byte in a filter answer reads red, and the unplanted answer reads green', async () => {
    const pair = pairsOf(FILTERS, PAIRS).find((p) => p.filter === 'log')!;
    const r = await viaFilter(stage('posix', 'pair-plant'), pair.filter, pair.input);
    const expected = readFileSync(pair.expected);
    expect(firstByteDifference(r.bytes, expected)).toBe(-1);
    const planted = Buffer.from(r.bytes);
    planted[3] ^= 1;
    expect(firstByteDifference(planted, expected)).not.toBe(-1);
  });

  it('a case belongs to the filter with the longest prefix of its name', () => {
    expect(owner('foo-bar-case', ['foo', 'foo-bar'])).toBe('foo-bar');
    expect(owner('foo-case', ['foo', 'foo-bar'])).toBe('foo');
    expect(owner('other-case', ['foo'])).toBe('');
  });

  it('[modules-r7] the byte compare names the first differing offset', () => {
    const expected = readFileSync(join(PAIRS, 'log-repeat.expected'));
    const planted = Buffer.from(expected);
    planted[3] ^= 1;
    expect(firstByteDifference(planted, expected)).toBe(3);
    expect(firstByteDifference(expected.subarray(0, 5), expected)).toBe(5);
  });
});
