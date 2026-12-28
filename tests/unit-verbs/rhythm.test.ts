import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { stage } from '../support/stage';
import { must, plantRhythms, rhythm, run } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh');

const WARNING = 'WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx migrate moves the rest when the human chooses\n';
const three = (): string => rhythm('probe', 'the suite needs an index line', [['OPEN', 'the workspace probe gate'], ['CLOSE', 'the workspace probe close gate'], ['LAND', 'the workspace probe land gate']]);
const IN_FORCE = 'rhythm in force: probe at 2 CLOSE; next gate: 3 LAND: the workspace probe land gate';
const unitRecord = (unit: string, stamp: readonly [string, string, string]): string =>
  [
    `title: "${unit}"`,
    `objective: "${unit} objective"`,
    'status: "active"',
    'rhythm_stamp ::',
    `  name: "${stamp[0]}"`,
    `  step: "${stamp[1]}"`,
    `  gate: "${stamp[2]}"`,
    '_born: "2026-12-25T08:00:00.000000Z"',
    '_changed: "2026-12-25T08:00:00.000000Z"',
    '_change: "not_said"',
    '_version: "1"',
    '',
  ].join('\n');

describe.concurrent('ctx rhythm current of a unit served from the deprecated root', () => {
  it('[modules-r-zv4ny, the-record-r-4gj4k, the-record-r-njns2] current prints its line and the warning once, its warning after its line, and a missing unit refuses as pinned', async () => {
    const sb = stage('posix', 'rhythm-current-deprecated');
    plantRhythms(sb);
    await must(run(sb, ['rhythm', 'write', 'probe'], { input: three() }));
    mkdirSync(join(sb, RECORD_ROOT), { recursive: true });
    writeFileSync(join(sb, RECORD_ROOT, 'force-u.md'), unitRecord('force-u', ['probe', '2', 'CLOSE']));
    mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
    renameSync(join(sb, RECORD_ROOT, 'force-u.md'), join(sb, FALLBACK_ROOT, 'force-u.md'));
    expect(await run(sb, ['rhythm', 'current', 'force-u'])).toMatchObject({ code: 0, stdout: `${IN_FORCE}\n`, stderr: WARNING });
    const merged = await exec('sh', ['-c', `${CTX} rhythm current force-u 2>&1`], { cwd: sb });
    expect(merged.stdout).toBe(`${IN_FORCE}\n${WARNING}`);
    const missing = await exec('sh', ['-c', `${CTX} rhythm current no-such-u 2>&1`], { cwd: sb });
    expect([missing.code, missing.stdout]).toEqual([1, 'refused: current: unit no-such-u names nothing; check the name (ctx unit list)\n']);
  });
});
