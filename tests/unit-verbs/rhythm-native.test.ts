import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { Run } from '../support/exec';
import { RECORD_ROOT } from '../support/drawer';
import { stage } from '../support/stage';
import { must, plantRhythms, rhythm, rhythmRecord, run } from '../support/unit';

const SELECT = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";
const PROBE = 'probe | workspace | use when: the suite needs an index line | activation: propose';
const EXTPROBE = 'extprobe | extension | use when: the suite needs an extension index line | activation: propose';
const AUTHORING = 'authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose';
const NONE = (u: string): string => `rhythm none in force in ${u}: the design loop runs until the human confirms a rhythm (ctx rhythm list)`;
const HINT = (n: string): string => `stamp: pass --rhythm="${n} <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)`;
const lines = (out: string): string[] => out.replace(/\n$/, '').split('\n');
const rh = (sb: string, ...args: string[]): Promise<Run> => run(sb, ['rhythm', ...args]);
const writeRhythm = (sb: string, name: string, body: string): Promise<Run> => run(sb, ['rhythm', 'write', name], { input: body });
const three = (name = 'probe'): string => rhythm(name, 'the suite needs an index line', [['OPEN', 'the workspace probe gate'], ['CLOSE', 'the workspace probe close gate'], ['LAND', 'the workspace probe land gate']]);
const showText = (name: string, use: string, gates: readonly [string, string][], standing: readonly [string, string][] = []): string =>
  [`@rhythm ${name}`, `  use when: ${use}`, '  activation: propose', ...gates.map(([g, t], i) => `  ${i + 1}. ${g}: ${t}`), ...standing.map(([n, t]) => `  ${n}: ${t}`), HINT(name), ''].join('\n');

function plantRecord(sb: string, root: string, key: string, body: string): void {
  const path = join(sb, root, `${key}.md`);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, body);
}

function unitRecord(unit: string, stamp?: readonly [string, string, string]): string {
  const rows = [`title: "${unit}"`, `objective: "${unit} objective"`, 'status: "active"'];
  if (stamp) rows.push('rhythm_stamp ::', `  name: "${stamp[0]}"`, `  step: "${stamp[1]}"`, `  gate: "${stamp[2]}"`);
  rows.push('_born: "2026-12-25T08:00:00.000000Z"', '_changed: "2026-12-25T08:00:00.000000Z"', '_change: "not_said"', '_version: "1"');
  return `${rows.join('\n')}\n`;
}

describe.concurrent('ctx rhythm list: effective records in shadow order', () => {
  it('V-d [modules-r20]: list prints the workspace rhythm, then the extension rhythm, then the select line', async () => {
    const sb = stage('posix', 'rhythm-list');
    plantRhythms(sb);
    const r = await rh(sb, 'list');
    expect([r.code, lines(r.stdout), r.stderr]).toEqual([0, [PROBE, EXTPROBE, AUTHORING, SELECT], '']);
  });
});

describe.concurrent('ctx rhythm show: the copy in effect from its fields', () => {
  it('[modules-r-w86c2] show prints the effective copy in the show layout with the generated stamp hint line, workspace copy over extension and builtin', async () => {
    const sb = stage('posix', 'rhythm-show');
    plantRhythms(sb);
    const probe = await rh(sb, 'show', 'probe');
    expect([probe.code, probe.stderr]).toEqual([0, '']);
    expect(probe.stdout).toBe(showText('probe', 'the suite needs an index line', [['OPEN', 'the workspace probe gate'], ['CLOSE', 'the workspace probe close gate']]));
    const shadow = rhythm('extprobe', 'the suite needs a shadow copy', [['SHADOW', 'the workspace shadow gate']]);
    await must(writeRhythm(sb, 'extprobe', shadow));
    const shown = await rh(sb, 'show', 'extprobe');
    expect([shown.code, shown.stderr]).toEqual([0, '']);
    expect(shown.stdout).toBe(showText('extprobe', 'the suite needs a shadow copy', [['SHADOW', 'the workspace shadow gate']]));
    const authoring = await rh(sb, 'show', 'authoring');
    expect(authoring.code).toBe(0);
    expect(authoring.stdout.startsWith('@rhythm authoring\n')).toBe(true);
    expect(authoring.stdout).toContain(`\n${HINT('authoring')}\n`);
    expect(authoring.stdout).not.toContain('ctx unit record');
    const malformed = await rh(sb, 'show', 'bad.name');
    expect([malformed.code, malformed.stdout, malformed.stderr]).toEqual([1, '', 'refused: rhythm show: bad.name names no rhythm; see the rhythms (ctx rhythm list)\n']);
  });
});

describe.concurrent('ctx rhythm current: the unit record rhythm_stamp field', () => {
  it('[modules-r-zv4ny] current reads none, in force with next gate, last step, and no copy in effect, one stdout line each', async () => {
    const sb = stage('posix', 'rhythm-current');
    plantRhythms(sb);
    await must(writeRhythm(sb, 'probe', three()));
    plantRecord(sb, RECORD_ROOT, 'force-u', unitRecord('force-u', ['probe', '2', 'CLOSE']));
    plantRecord(sb, RECORD_ROOT, 'done-u', unitRecord('done-u', ['probe', '3', 'LAND']));
    plantRecord(sb, RECORD_ROOT, 'none-u', unitRecord('none-u'));
    plantRecord(sb, RECORD_ROOT, 'piano-at-forty', unitRecord('piano-at-forty', ['tidepool-own', '2', 'BUILD']));
    plantRecord(sb, RECORD_ROOT, 'stale-u', unitRecord('stale-u', ['probe', '2', 'SHUT']));
    const cases: [string, string][] = [
      ['none-u', NONE('none-u')],
      ['force-u', 'rhythm in force: probe at 2 CLOSE; next gate: 3 LAND: the workspace probe land gate'],
      ['done-u', 'rhythm completed: probe at its last gate 3 LAND'],
      ['piano-at-forty', 'rhythm stale: tidepool-own 2 BUILD matches no step of the effective rhythm; no copy of tidepool-own is in effect now: write it again (ctx rhythm write tidepool-own)'],
      ['stale-u', 'rhythm stale: probe 2 SHUT matches no step of the effective rhythm; read it: ctx rhythm show probe'],
    ];
    for (const [unit, line] of cases) {
      const r = await rh(sb, 'current', unit);
      expect([r.code, r.stdout, r.stderr], unit).toEqual([0, `${line}\n`, '']);
    }
    const missing = await rh(sb, 'current', 'no-such-u');
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([1, '', 'refused: current: unit no-such-u names nothing; check the name (ctx unit list)\n']);
    const malformed = await rh(sb, 'current', 'bad.unit');
    expect([malformed.code, malformed.stdout, malformed.stderr]).toEqual([1, '', 'refused: current: unit bad.unit names nothing; check the name (ctx unit list)\n']);
  });
});

describe.concurrent('ctx rhythm write: the workspace copy whole on standard input', () => {
  it('writes version 1, replaces at version 2, and brings an out-of-use record back at version 4 with it is back in use', async () => {
    const sb = stage('posix', 'rhythm-write');
    const work = showText('work', 'a work request arrives', [['GATHER', 'the facts'], ['LAND', 'the landing']], [['ground', 'the rules']]);
    const first = await writeRhythm(sb, 'work', work);
    expect([first.code, first.stdout, first.stderr]).toEqual([
      0,
      'wrote rhythm work (workspace), version 1: 2 steps\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm="work <N> <GATE>")\n',
      '',
    ]);
    expect((await rh(sb, 'show', 'work')).stdout).toBe(work);
    const changed = showText('work', 'a work request arrives changed', [['ONE', 'one'], ['TWO', 'two'], ['THREE', 'three']]);
    const second = await writeRhythm(sb, 'work', changed);
    expect([second.code, second.stdout, second.stderr]).toEqual([
      0,
      'wrote rhythm work (workspace), version 2: 3 steps\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm="work <N> <GATE>")\n',
      '',
    ]);
    expect((await rh(sb, 'show', 'work')).stdout).toBe(changed);
    const removed = await rh(sb, 'remove', 'work');
    expect([removed.code, removed.stdout, removed.stderr]).toEqual([
      0,
      'took rhythm work out of use; a copy under it, if one exists, shows again\nnext: carry on; ctx rhythm write work brings it back\n',
      '',
    ]);
    expect((await rh(sb, 'show', 'work')).code).toBe(1);
    expect((await rh(sb, 'list')).stdout).not.toMatch(/^work /m);
    const back = await writeRhythm(sb, 'work', work);
    expect([back.code, back.stdout, back.stderr]).toEqual([
      0,
      'wrote rhythm work (workspace), version 4: 2 steps\nit is back in use\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm="work <N> <GATE>")\n',
      '',
    ]);
    expect((await rh(sb, 'show', 'work')).stdout).toBe(work);
  });

  it('refuses text that is no rhythm, a foreign header, and a bad name, and writes nothing', async () => {
    const sb = stage('posix', 'rhythm-write-refusals');
    const cases: [string, string, string][] = [
      [
        'broken',
        'not a rhythm\n',
        'refused: rhythm write: the text is no rhythm, line 1: the first line is not @rhythm <name>; write @rhythm broken at column 0 with use when, activation, and numbered steps (stdin)\n',
      ],
      [
        'work',
        '@rhythm other\n  use when: x\n  activation: propose\n  1. GO: go\n',
        'refused: rhythm write: the header names other, not work; write one rhythm under its own name (stdin)\n',
      ],
      [
        'docs/work',
        showText('work', 'a work request arrives', [['GO', 'go']]),
        'refused: rhythm write: docs/work is not a rhythm name; a letter or digit, then letters, digits, underscore, or dash\n',
      ],
    ];
    for (const [name, input, err] of cases) {
      const r = await writeRhythm(sb, name, input);
      expect([r.code, r.stdout, r.stderr], name).toEqual([1, '', err]);
    }
    expect((await rh(sb, 'list')).stdout).not.toMatch(/^(broken|work) /m);
  });

  it('repairs a malformed workspace record with one trace holding the old raw bytes at version 1', async () => {
    const sb = stage('posix', 'rhythm-write-repair');
    plantRecord(sb, '.contexture/rhythms', 'work', 'not a rhythm record\n');
    const work = showText('work', 'a work request arrives', [['GATHER', 'the facts'], ['LAND', 'the landing']]);
    const repaired = await writeRhythm(sb, 'work', work);
    expect([repaired.code, repaired.stdout, repaired.stderr]).toEqual([
      0,
      'wrote rhythm work (workspace), version 1: 2 steps\nnext: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm="work <N> <GATE>")\n',
      '',
    ]);
    expect(readFileSync(join(sb, '.contexture/rhythms/work.md'), 'utf8')).toContain('_version: "1"\n');
    const trace = join(sb, '.contexture/rhythms/_trace/work/1.md');
    expect(existsSync(trace)).toBe(true);
    expect(readFileSync(trace, 'utf8')).toContain('whole ::\n  not a rhythm record\n');
    expect((await rh(sb, 'show', 'work')).stdout).toBe(work);
  });
});

describe.concurrent('ctx rhythm remove: the workspace copy out of use and the shipped copy below', () => {
  it('marks the workspace copy out of use with rc 0, shows the extension copy below again, answers already out of use rc 0, and refuses no workspace copy', async () => {
    const sb = stage('posix', 'rhythm-remove');
    plantRecord(
      sb,
      '.contexture/rhythms',
      'docs-discipline/work',
      rhythmRecord('work', 'the extension copy trigger', [['EXT', 'the extension gate']]),
    );
    const workspace = showText('work', 'the workspace copy trigger', [['WS', 'the workspace gate']]);
    await must(writeRhythm(sb, 'work', workspace));
    expect((await rh(sb, 'list')).stdout).toContain('work | workspace, shadows the extension copy | use when: the workspace copy trigger | activation: propose');
    const removed = await rh(sb, 'remove', 'work');
    expect([removed.code, removed.stdout, removed.stderr]).toEqual([
      0,
      'took rhythm work out of use; a copy under it, if one exists, shows again\nnext: carry on; ctx rhythm write work brings it back\n',
      '',
    ]);
    expect((await rh(sb, 'list')).stdout).toContain('work | extension | use when: the extension copy trigger | activation: propose');
    expect((await rh(sb, 'show', 'work')).stdout).toBe(showText('work', 'the extension copy trigger', [['EXT', 'the extension gate']]));
    const again = await rh(sb, 'remove', 'work');
    expect([again.code, again.stdout, again.stderr]).toEqual([0, 'rhythm work is out of use already; nothing changes\n', '']);
    const missing = await rh(sb, 'remove', 'nosuch');
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([
      1,
      '',
      "refused: rhythm remove: nosuch names no workspace rhythm; only the workspace's own copy is taken out of use (ctx rhythm list shows the copies), write one with ctx rhythm write nosuch < rhythm.txt, and ctx rhythm show nosuch reads any copy\n",
    ]);
  });
});
