import { mkdirSync, renameSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { fresh, seed } from '../support/snapshot';
import { must, unit } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh');


const WARNING = 'WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx unit migrate --all moves the rest when the human chooses\n';

function toFallback(sb: string, slug: string): void {
  mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
  renameSync(join(sb, RECORD_ROOT, slug), join(sb, FALLBACK_ROOT, slug));
}

describe.concurrent('ctx unit list: the forms, the repo filter, the refusals, and the retired verbs', () => {
  let snap: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await must(unit(sb, 'bootstrap', 'l-a', 'the active unit touching r', 'r, l-other'));
      await must(unit(sb, 'task', 'add', 'l-a', 'l-a-task', '--objective=the l-a task'));
      await must(unit(sb, 'bootstrap', 'l-b', 'the active unit elsewhere', 'l-other'));
      await must(unit(sb, 'bootstrap', 'l-c', 'the closed unit touching r', 'r'));
      await must(unit(sb, 'close', 'l-c'));
    }, 'posix', 'list-forms');
  });

  it('[the-record-r-lst33, the-record-r-4gj4k] over a unit in the deprecated root a refusing run prints its refusal alone, and a rc 0 run its one warning after the answer', async () => {
    const sb = fresh(snap);
    toFallback(sb, 'l-b');
    const miss = await unit(sb, 'list', '--repo=nosuch');
    expect([miss.code, miss.stdout, miss.stderr]).toEqual([1, '', 'ERROR: no unit touches repo: nosuch (known: l-other, r)\n']);
    for (const args of [[], ['--all'], ['--all', '--repo=l-other']]) {
      const r = await unit(sb, 'list', ...args);
      expect([r.code, r.stderr], args.join(' ')).toEqual([0, WARNING]);
      expect(r.stdout).toMatch(/^l-b/m);
      const merged = await exec('sh', ['-c', `${CTX} unit list ${args.join(' ')} 2>&1`], { cwd: sb });
      expect(merged.stdout, args.join(' ')).toBe(r.stdout + WARNING);
    }
  });
});
