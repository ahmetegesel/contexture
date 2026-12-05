import { mkdirSync, renameSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { fresh, seed } from '../support/snapshot';
import { createLane, must, run, unit } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh');


const D = '2026-09-27';
const WARNING = 'WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx unit migrate --all moves the rest when the human chooses\n';

describe.concurrent('the refusal order over a unit in the deprecated root: a refusing run prints its refusal alone, a rc 0 run its one warning after the answer', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await must(unit(sb, 'bootstrap', 'lg', 'the legacy unit', 'r1'));
      await must(unit(sb, 'task', 'add', 'lg', 'lg-done', '--objective=a done task'));
      await must(unit(sb, 'task', 'complete', 'lg', 'lg-done', '--evidence=done'));
      await must(unit(sb, 'finding', 'add', 'lg', 'F_ONE', '--summary=one'));
      await must(unit(sb, 'record', 'lg', '--what=an entry', `--slug=${D}-lg-e1`));
      await must(createLane(sb, 'lg', 'll'));
      await must(run(sb, ['lane', 'report', 'lg', 'll'], { input: '@report ll\nVERDICT: done\nFINDINGS ::\n  F1\n' }));
      await must(createLane(sb, 'lg', 'le'));
      mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
      renameSync(join(sb, RECORD_ROOT, 'lg'), join(sb, FALLBACK_ROOT, 'lg'));
    }, 'posix', 'refusal-order');
  });

  it.for(
    [
      ['unit', 'load', 'lg'],
      ['unit', 'board', 'lg'],
      ['unit', 'refresh', 'lg'],
      ['unit', 'get', 'lg/lane/ll/report/FINDINGS'],
      ['unit', 'list', '--all', '--repo=r1'],
      ['lane', 'show', 'lg', 'll', 'report'],
    ].map((argv) => [argv.join(' '), argv] as const),
  )('[the-record-r-4gj4k] ctx %s over a unit in the deprecated root answers rc 0 and prints the warning once, after its answer', async ([, argv]) => {
    const sb = fresh(snap);
    const r = await run(sb, argv);
    expect([r.code, r.stderr]).toEqual([0, WARNING]);
    expect(r.stdout.length).toBeGreaterThan(0);
    const merged = await exec('sh', ['-c', `${CTX} "$@" 2>&1`, 'sh', ...argv], { cwd: sb });
    expect(merged.stdout).toBe(r.stdout + WARNING);
  });
});
