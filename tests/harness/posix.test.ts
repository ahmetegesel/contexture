import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';

const VITEST = join(ROOT, 'tests/node_modules/.bin/vitest');
const CONFIG = join(ROOT, 'tests/harness/fixtures/posix.config.mts');
const REASON = '(POSIX only: a POSIX sh fixture; POSIX signals)';

interface Assertion {
  status: string;
  title: string;
}

async function inner(label: string, windows: boolean): Promise<{ r: Run; cases: Assertion[] }> {
  const dir = sandbox(label);
  const r = await exec(VITEST, ['run', '--config', CONFIG, '--reporter=json', `--outputFile=${join(dir, 'report.json')}`], { cwd: dir, env: { RUNNER_DIR: dir, ...(windows ? { POSIX_MOCK: 'win32' } : {}) } });
  const report = JSON.parse(readFileSync(join(dir, 'report.json'), 'utf8')) as { testResults: { assertionResults: Assertion[] }[] };
  return { r, cases: report.testResults.flatMap((file) => file.assertionResults) };
}

describe.concurrent('the POSIX-only helper skips on Windows and passes through elsewhere', () => {
  it('a win32 host skips the marked case and its title names both reasons', async () => {
    const { r, cases } = await inner('posix-skip-win32', true);
    expect(r.code, r.stderr).toBe(0);
    expect(cases.map((c) => [c.status, c.title])).toEqual([['skipped', `a POSIX sh and signal case ${REASON}`]]);
  });

  it('null check: the same fixture on the real host runs the case with its title unchanged', async () => {
    const { r, cases } = await inner('posix-skip-host', false);
    expect(r.code, r.stderr).toBe(0);
    expect(cases.map((c) => [c.status, c.title])).toEqual([['passed', 'a POSIX sh and signal case']]);
  });
});
