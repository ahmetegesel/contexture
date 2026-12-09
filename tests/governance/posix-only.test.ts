import { mkdirSync, readFileSync, symlinkSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fileKey, KINDS, scan } from './posix-scan';
import { POSIX_REASONS } from '../support/posix';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';

// the retired shell fixtures and the ideas worker retired marked files: the floor holds the
// scan to the code at this HEAD with room for the retirements' neighbours
const FLOOR = 85;
const KIND_FLOOR: Record<string, number> = { sh: 30, modes: 70, signals: 20, exits: 14 };
// built from parts so the census's own source does not carry the exit marker it plants
const EXIT = 140 + 1;
const WINDOWS = process.platform === 'win32';

const plants = (dir: string): string => {
  const fixtures = join(ROOT, 'tests/governance/posix-plants');
  for (const name of ['no-helper', 'missing-kind', 'unknown-kind', 'no-marker', 'still-imports', 'double-quote', 'namespace', 'comment-call']) {
    put(join(dir, `tests/planted/${name}.test.ts`), readFileSync(join(fixtures, `${name}.txt`)));
  }
  put(join(dir, 'tests/planted/clean.test.ts'), readFileSync(join(fixtures, 'clean.txt')));
  return dir;
};

// the widened markers' own plants: a shell driver card, a staged Rust fixture, a pipe signal and
// its exit each read red with no covering reason; the clean twins cover them whole-file and per case
const widenedPlants = (dir: string): string => {
  const fixtures = join(ROOT, 'tests/governance/posix-plants');
  for (const name of ['sh-card', 'sh-card-clean', 'fixture-stage', 'fixture-stage-clean', 'case-skip-clean', 'case-skip-wrong', 'case-skip-only', 'raw-skip', 'raw-skip-nameless', 'sigpipe', 'sigpipe-clean', `exit-${EXIT}`, `exit-${EXIT}-clean`, 'helper-mediated', 'helper-mediated-clean']) {
    put(join(dir, `tests/planted/${name}.test.ts`), readFileSync(join(fixtures, `${name}.txt`)));
  }
  return dir;
};

describe.concurrent('the POSIX-only census: every POSIX-only test source names its skip reason', () => {
  const live = scan(ROOT);
  const byFile = new Map(live.marked.map((row) => [row.file, row]));

  it('every marker-bearing test source names a covering reason for its kinds, and no other source names one', () => {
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
    // the two formerly invisible forms: the caseSkip-only file and the raw win32 skip now read
    // as marked files with their reasons, so a deleted caseSkip call or a lost skip reason reads
    // red in the census rather than vanishing
    expect(byFile.get('tests/base/init.test.ts')?.kinds).toEqual(['sh']);
    expect(byFile.get('tests/base/init.test.ts')?.reasons).toEqual(['sh']);
    expect(byFile.get('tests/engine/migrate.test.ts')?.kinds).toContain('sh');
    expect(byFile.get('tests/engine/migrate.test.ts')?.reasons).toContain('sh');
  });

  it('a marker-bearing file with no helper, a missing kind, an unknown kind, a bare reason, and a vitest import each read red, and their clean twin reads green', () => {
    const dir = plants(sandbox('posix-census-plant'));
    const found = scan(dir);
    const said = found.problems.map((p) => `${p.file}: ${p.problem}`).sort();
    expect(said).toEqual([
      'tests/planted/comment-call.test.ts: POSIX-only (modes) without a covering reason',
      'tests/planted/double-quote.test.ts: imports describe and it from vitest beside the helper, so the helper cannot skip the file',
      'tests/planted/missing-kind.test.ts: POSIX-only (modes, signals) names no reason for signals',
      'tests/planted/namespace.test.ts: imports vitest as a namespace beside the helper, so the helper cannot skip the file',
      'tests/planted/no-helper.test.ts: POSIX-only (modes) without a covering reason',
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

  it('the widened markers read red without a covering reason, and a whole-file, per-case or fixture-clean twin reads green', () => {
    const dir = widenedPlants(sandbox('posix-widened-plant'));
    const found = scan(dir);
    expect(found.problems.map((p) => `${p.file}: ${p.problem}`).sort()).toEqual([
      'tests/planted/case-skip-wrong.test.ts: POSIX-only (sh, signals) names no reason for sh',
      `tests/planted/exit-${EXIT}.test.ts: POSIX-only (exits) without a covering reason`,
      'tests/planted/fixture-stage.test.ts: POSIX-only (modes, signals) without a covering reason',
      'tests/planted/helper-mediated.test.ts: POSIX-only (modes) without a covering reason',
      'tests/planted/raw-skip-nameless.test.ts: a raw win32 skip does not name its POSIX reason: a nameless platform case',
      'tests/planted/sh-card.test.ts: POSIX-only (sh) without a covering reason',
      'tests/planted/sigpipe.test.ts: POSIX-only (signals) without a covering reason',
    ].sort());
    const row = (name: string) => found.marked.find((r) => r.file === `tests/planted/${name}.test.ts`);
    for (const [name, kinds] of [
      ['sh-card-clean', ['sh']],
      ['fixture-stage-clean', ['modes', 'signals']],
      ['case-skip-clean', ['sh']],
      ['case-skip-only', ['sh']],
      ['raw-skip', ['sh']],
      ['sigpipe-clean', ['signals']],
      [`exit-${EXIT}-clean`, ['exits']],
      ['helper-mediated-clean', ['modes']],
    ] as const) {
      expect(row(name)?.kinds, name).toEqual(kinds);
      expect(row(name)?.reasons, name).toEqual(kinds);
      expect(found.problems.filter((p) => p.file === `tests/planted/${name}.test.ts`), name).toEqual([]);
    }
  });

  it('the walk skips node_modules and a symbolic link cycle instead of failing collection', () => {
    const dir = sandbox('posix-census-walk');
    const tests = join(dir, 'tests');
    mkdirSync(join(tests, 'planted'), { recursive: true });
    put(join(tests, 'planted/clean.test.ts'), readFileSync(join(ROOT, 'tests/governance/posix-plants/clean.txt')));
    // an installed artifact under the scan root: a marker-bearing file with no reason, which
    // would read red if the walk followed it
    put(join(tests, 'node_modules/pkg/no-helper.test.ts'), readFileSync(join(ROOT, 'tests/governance/posix-plants/no-helper.txt')));
    // a planted cycle: one level up and back through itself
    symlinkSync(WINDOWS ? tests : '..', join(tests, 'planted/loop'), WINDOWS ? 'junction' : 'dir');
    const found = scan(dir);
    expect(found.problems).toEqual([]);
    expect(found.marked.map((r) => r.file)).toEqual(['tests/planted/clean.test.ts']);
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
