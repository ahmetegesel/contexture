import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Run } from '../support/exec';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { must, plantRhythms, rhythm, run, seedUnit, unit } from '../support/unit';

const D = '2026-09-27';
const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";
const PROBE = 'probe | workspace | use when: the suite needs an index line | activation: propose';
const EXTPROBE = 'extprobe | extension | use when: the suite needs an extension index line | activation: propose';
const AUTHORING = 'authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose';
const NONE = (u: string): string => `rhythm none in force in ${u}: the design loop runs until the human confirms a rhythm (ctx rhythm list)`;
const STAMP = (n: string): string => `stamp: ctx unit record <unit> --rhythm="${n} <N> <GATE>" on each entry that advances this rhythm`;
const lines = (out: string): string[] => out.replace(/\n$/, '').split('\n');
const rh = (sb: string, ...args: string[]): Promise<Run> => run(sb, ['rhythm', ...args]);
const ws = (sb: string, name: string, body: string): void => {
  mkdirSync(join(sb, '.contexture/rhythms'), { recursive: true });
  writeFileSync(join(sb, '.contexture/rhythms', `${name}.md`), body);
};
const three = (): string => rhythm('probe', 'the suite needs an index line', [['OPEN', 'the workspace probe gate'], ['CLOSE', 'the workspace probe close gate'], ['LAND', 'the workspace probe land gate']]);

function rhythmStage(label: string): string {
  const sb = stage('posix', label);
  plantRhythms(sb);
  return sb;
}

describe.concurrent('ctx rhythm list: the rhythms over both roots', () => {
  it('V-d [modules-r20]: list prints the workspace rhythm, then the extension rhythm, then the select line', async () => {
    const r = await rh(rhythmStage('rhythm-list'), 'list');
    expect([r.code, lines(r.stdout), r.stderr]).toEqual([0, [PROBE, EXTPROBE, AUTHORING, SELECT], '']);
  });
});

describe.concurrent('ctx rhythm show: one rhythm whole', () => {
  it('[modules-r-w86c2] show prints the effective copy byte for byte, the workspace copy for a shadowed name, then the stamp line, rc 0', async () => {
    const sb = rhythmStage('rhythm-show');
    const shadow = rhythm('extprobe', 'the suite needs a shadow copy', [['SHADOW', 'the workspace shadow gate']]);
    ws(sb, 'extprobe', shadow);
    const r = await rh(sb, 'show', 'extprobe');
    expect([r.code, r.stdout, r.stderr]).toEqual([0, `${shadow}${STAMP('extprobe')}\n`, '']);
    const bare = await rh(sb, 'show', 'probe');
    expect(bare.stdout).toBe(`${readFileSync(join(sb, '.contexture/rhythms/probe.md'), 'utf8')}${STAMP('probe')}\n`);
    ws(sb, 'tail', '@rhythm tail\n  use when: u\n  1. GO: the gate');
    expect((await rh(sb, 'show', 'tail')).stdout).toBe(`@rhythm tail\n  use when: u\n  1. GO: the gate\n${STAMP('tail')}\n`);
  });
});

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

  it('[modules-r-zv4ny] current reads none in force, in force with the next gate and its outcome past an unstamped entry and a WHAT holding rhythm:, and completed at the last gate, one stdout line each', async () => {
    const sb = fresh(cur);
    for (const [u, line] of [['none-u', NONE('none-u')], ['force-u', IN_FORCE], ['done-u', `rhythm completed: probe at its last gate 3 LAND (entry ${D}-done-3)`]]) {
      const r = await rh(sb, 'current', u!);
      expect([r.code, r.stdout, r.stderr], u).toEqual([0, `${line}\n`, '']);
    }
  });
});
