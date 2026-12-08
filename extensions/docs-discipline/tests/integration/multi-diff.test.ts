import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { fresh } from '@support/snapshot';
import { store } from '@support/store';
import { docs, putDocs, stageSeed } from '../support/corpus';
import { fixture, ID_SEED } from '../support/edit';

// The multi-doc verbs' whole-corpus reaches and count checks, which the retired shell could not
// answer whole: its docs_multi ran its batch encoder with the repo list still on stdin, and awk
// in batch mode drained it, so a whole-corpus sweep stopped after its first changed repo. The
// port follows the map's contract (edit every doc of the scope, check the count before the one
// batch) and these cases pin it. The per-scope parity cases retired with the shell programs.
const MODULE_REL = '.contexture/extensions/modules/docs';

const read = (name: string): string => readFileSync(fixture(name), 'utf8');
const CORPUS = (): Record<string, string> => ({
  'wtest/unit': read('unit.md'),
  'wtest/conv': read('conv.md'),
  'wtest/map': read('map.md'),
});

let base: string;
beforeAll(async () => {
  base = await stageSeed('posix', 'multi-diff', (sb) => putDocs(sb, 'posix', CORPUS()));
  if (!existsSync(join(base, MODULE_REL, 'bin/docs'))) {
    throw new Error('the native docs program is not placed at the module: build extensions/docs-discipline/rust and copy it to bin/docs');
  }
});

describe('the multi-doc verbs reach the whole corpus the shell could not', { concurrent: true }, () => {
  it('a whole-corpus ids reaches every repo', async () => {
    const sb = fresh(base);
    const r = await docs(sb, ['ids', '--dry-run'], { env: { DOCS_ID_SEED: ID_SEED } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('docs ids: demo-orders/order-flow keyed 4');
    expect(r.stdout).toContain('docs ids: demo-web/cart-ui keyed 4');
    expect(r.stdout).toContain('docs ids: wtest/unit keyed 4');
    expect(r.stdout).toContain('ctx docs ids: dry run: 12 in 3 docs, nothing written');
  });

  it('a whole-corpus replace counts and rewrites every repo, not only the first changed one', async () => {
    const sb = fresh(base);
    const created = await docs(sb, ['new', 'otest', 'second', '--kind=structural', '--description=invariant holds here', '--sources=src/second/**', '--keywords=second']);
    expect(created.code, created.stderr).toBe(0);
    const r = await docs(sb, ['replace', '--old=invariant holds', '--new=invariant stands', '--count=3']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('3 replaced in 2 docs');
    const one = await store(sb, 'posix').get('docs', 'wtest/unit');
    const two = await store(sb, 'posix').get('docs', 'otest/second');
    expect(one.stdout).not.toContain('invariant holds');
    expect(two.stdout).not.toContain('invariant holds');
    expect(two.stdout).toContain('invariant stands');
  });

  // The shell's `test` could not compare a count past its integer range: `[ total -ne count ]`
  // errors and reads false, so the wrapper skipped its own exact-count check and wrote. The port
  // follows the contract (a mismatch writes nothing) and refuses; the phase F changelog names
  // the departure beside the whole-corpus sweep.
  it('a count past the shell integer range refuses and writes nothing', async () => {
    const sb = fresh(base);
    const before = await store(sb, 'posix').get('docs', 'wtest/unit');
    const r = await docs(sb, ['replace', 'wtest', 'unit', '--old=Delegate the rest', '--new=Delegate the others', '--count=99999999999999999999999']);
    expect(r.code, r.stderr).toBe(1);
    expect(r.stderr).toContain('1 occurrences in scope, --count says 99999999999999999999999; nothing written (ERR_INVALID_ARGUMENT)');
    const after = await store(sb, 'posix').get('docs', 'wtest/unit');
    expect(after.stdout).toBe(before.stdout);
  });

  // The cross-repo count check: a stale count refuses before the one batch and leaves every
  // touched repo as it was.
  it('a whole-corpus count mismatch across repos writes nothing and names every changed doc', async () => {
    const sb = fresh(base);
    const created = await docs(sb, ['new', 'otest', 'second', '--kind=structural', '--description=invariant holds here', '--sources=src/second/**', '--keywords=second']);
    expect(created.code, created.stderr).toBe(0);
    const beforeUnit = await store(sb, 'posix').get('docs', 'wtest/unit');
    const beforeSecond = await store(sb, 'posix').get('docs', 'otest/second');
    const r = await docs(sb, ['replace', '--old=invariant holds', '--new=invariant stands', '--count=5']);
    expect(r.code, r.stderr).toBe(1);
    expect(r.stderr).toContain('  otest/second: 1');
    expect(r.stderr).toContain('  wtest/unit: 2');
    expect(r.stderr).toContain('3 occurrences in scope, --count says 5; nothing written (ERR_INVALID_ARGUMENT)');
    const afterUnit = await store(sb, 'posix').get('docs', 'wtest/unit');
    const afterSecond = await store(sb, 'posix').get('docs', 'otest/second');
    expect(afterUnit.stdout).toBe(beforeUnit.stdout);
    expect(afterSecond.stdout).toBe(beforeSecond.stdout);
  });
});
