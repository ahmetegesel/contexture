import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import type { Run } from '../support/exec';
import { exec } from '../support/exec';
import { fresh, seed } from '../support/snapshot';
import { must, plantRhythms, rhythm, run, seedUnit, unit } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh');


const D = '2026-09-27';
const WARNING = 'WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx unit migrate --all moves the rest when the human chooses\n';
const lines = (out: string): string[] => out.replace(/\n$/, '').split('\n');
const last = (out: string): string => lines(out).at(-1) ?? '';
const rh = (sb: string, ...args: string[]): Promise<Run> => run(sb, ['rhythm', ...args]);
const ws = (sb: string, name: string, body: string): void => {
  mkdirSync(join(sb, '.contexture/rhythms'), { recursive: true });
  writeFileSync(join(sb, '.contexture/rhythms', `${name}.md`), body);
};
const three = (): string => rhythm('probe', 'the suite needs an index line', [['OPEN', 'the workspace probe gate'], ['CLOSE', 'the workspace probe close gate'], ['LAND', 'the workspace probe land gate']]);

describe.concurrent('ctx rhythm current, the board line, and the stamped record', () => {
  let cur: string;
  beforeAll(async () => {
    cur = await seed(async (sb) => {
      plantRhythms(sb);
      ws(sb, 'probe', three());
      await seedUnit(sb, 'none-u');
      await seedUnit(sb, 'force-u');
      await must(unit(sb, 'record', 'force-u', '--what=opens the probe', '--rhythm=probe 1 OPEN', `--slug=${D}-force-1`));
      await must(unit(sb, 'record', 'force-u', '--what=closes it, rhythm: probe 9 X', '--rhythm=probe 2 CLOSE', `--slug=${D}-force-2`));
      await must(unit(sb, 'record', 'force-u', '--what=an unstamped entry after the stamp', `--slug=${D}-force-3`));
      await seedUnit(sb, 'done-u');
      for (const [n, g] of [['1', 'OPEN'], ['2', 'CLOSE'], ['3', 'LAND']]) await must(unit(sb, 'record', 'done-u', `--what=gate ${g}`, `--rhythm=probe ${n} ${g}`, `--slug=${D}-done-${n}`));
    }, 'posix', 'rhythm-current');
  });

  const IN_FORCE = `rhythm in force: probe at 2 CLOSE (entry ${D}-force-2); next gate: 3 LAND: the workspace probe land gate`;

  it('[modules-r-zv4ny, the-record-r-4gj4k, the-record-r-njns2] current and the board of a unit served from the deprecated root print their line and the warning once, current its warning after its line', async () => {
    const sb = fresh(cur);
    mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
    renameSync(join(sb, RECORD_ROOT, 'force-u'), join(sb, FALLBACK_ROOT, 'force-u'));
    expect(await rh(sb, 'current', 'force-u')).toMatchObject({ code: 0, stdout: `${IN_FORCE}\n`, stderr: WARNING });
    const merged = await exec('sh', ['-c', `${CTX} rhythm current force-u 2>&1`], { cwd: sb });
    expect(merged.stdout).toBe(`${IN_FORCE}\n${WARNING}`);
    const missing = await exec('sh', ['-c', `${CTX} rhythm current no-such-u 2>&1`], { cwd: sb });
    expect([missing.code, missing.stdout]).toEqual([1, "entry.list: error: unit 'no-such-u' not found (ERR_ENTITY_NOT_FOUND)\n"]);
    const board = await unit(sb, 'board', 'force-u');
    expect([board.code, last(board.stdout), board.stderr]).toEqual([0, IN_FORCE, WARNING]);
  });
});
