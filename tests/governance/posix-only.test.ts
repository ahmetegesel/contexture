import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fileKey, KINDS, scan } from './posix-scan';
import { POSIX_REASONS } from '../support/posix';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';

const FLOOR = 90;
const KIND_FLOOR: Record<string, number> = { sh: 20, modes: 70, signals: 20, exits: 14 };

const plants = (dir: string): string => {
  const fixtures = join(ROOT, 'tests/governance/posix-plants');
  for (const name of ['no-helper', 'missing-kind', 'unknown-kind', 'no-marker', 'still-imports', 'double-quote', 'namespace', 'comment-call']) {
    put(join(dir, `tests/planted/${name}.test.ts`), readFileSync(join(fixtures, `${name}.txt`)));
  }
  put(join(dir, 'tests/planted/clean.test.ts'), readFileSync(join(fixtures, 'clean.txt')));
  return dir;
};

describe.concurrent('the POSIX-only census: every POSIX-only test source names its skip reason', () => {
  const live = scan(ROOT);
  const byFile = new Map(live.marked.map((row) => [row.file, row]));

  it('every marker-bearing test source carries one posixOnly call whose named reasons cover its kinds, and no other source names one', () => {
    expect(live.problems).toEqual([]);
    // the reason registry is the four named kinds, each a sentence not a token
    expect(Object.keys(POSIX_REASONS).sort()).toEqual([...KINDS].sort());
    expect(KINDS).toEqual(['sh', 'modes', 'signals', 'exits']);
    for (const kind of KINDS) expect(POSIX_REASONS[kind].length).toBeGreaterThan(10);
  });

  it('the list holds a floor of files and of every kind, so a scan that walks nothing reads red', () => {
    expect(live.marked.length).toBeGreaterThanOrEqual(FLOOR);
    const counts: Record<string, number> = {};
    for (const row of live.marked) for (const kind of row.kinds) counts[kind] = (counts[kind] ?? 0) + 1;
    for (const kind of KINDS) expect(counts[kind] ?? 0, kind).toBeGreaterThanOrEqual(KIND_FLOOR[kind]!);
    // a spot check ties the list to the code at both edges: the four-kind file names all four,
    // the env-only harness file is absent so its cross-platform case still runs on Windows
    expect(byFile.get('tests/drivers/key-gate.test.ts')?.kinds).toEqual(['sh', 'modes', 'signals', 'exits']);
    expect(byFile.get('tests/drivers/key-gate.test.ts')?.reasons).toEqual(['sh', 'modes', 'signals', 'exits']);
    expect(byFile.get('tests/harness/exec-tree.test.ts')?.reasons).toEqual(['sh', 'signals']);
    expect(byFile.has('tests/harness/exec.test.ts')).toBe(false);
  });

  it('a marker-bearing file with no helper, a missing kind, an unknown kind, a bare reason, and a vitest import each read red, and their clean twin reads green', () => {
    const dir = plants(sandbox('posix-census-plant'));
    const found = scan(dir);
    const said = found.problems.map((p) => `${p.file}: ${p.problem}`).sort();
    expect(said).toEqual([
      'tests/planted/comment-call.test.ts: POSIX-only (modes) without a posixOnly reason',
      'tests/planted/double-quote.test.ts: imports describe and it from vitest beside the helper, so the helper cannot skip the file',
      'tests/planted/missing-kind.test.ts: POSIX-only (modes, signals) names no reason for signals',
      'tests/planted/namespace.test.ts: imports vitest as a namespace beside the helper, so the helper cannot skip the file',
      'tests/planted/no-helper.test.ts: POSIX-only (modes) without a posixOnly reason',
      'tests/planted/no-marker.test.ts: names a POSIX reason (modes) its source does not carry',
      'tests/planted/still-imports.test.ts: imports describe and it from vitest beside the helper, so the helper cannot skip the file',
      'tests/planted/unknown-kind.test.ts: names unknown POSIX reason network',
    ].sort());
    // the clean twin is in the same tree and adds no problem
    expect(found.problems.filter((p) => p.file === 'tests/planted/clean.test.ts')).toEqual([]);
    expect(found.marked.map((r) => r.file).sort()).toEqual([
      'tests/planted/clean.test.ts',
      'tests/planted/comment-call.test.ts',
      'tests/planted/double-quote.test.ts',
      'tests/planted/missing-kind.test.ts',
      'tests/planted/namespace.test.ts',
      'tests/planted/no-helper.test.ts',
      'tests/planted/still-imports.test.ts',
      'tests/planted/unknown-kind.test.ts',
    ]);
  });

  it('a path from relative() reads with forward slashes on a Windows host too', () => {
    expect(fileKey('tests\\drivers\\key-gate.test.ts')).toBe('tests/drivers/key-gate.test.ts');
    expect(fileKey('tests/drivers/key-gate.test.ts')).toBe('tests/drivers/key-gate.test.ts');
  });

  it('null check: the floor is not a scan that reads green on an empty tree', () => {
    const dir = plants(sandbox('posix-census-floor'));
    const one = scan(dir);
    expect(one.marked.length).toBeLessThan(FLOOR);
  });
});
