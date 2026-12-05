import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';

const VITEST = join(ROOT, 'tests/node_modules/vitest/vitest.mjs');
const CONFIG = join(ROOT, 'tests/harness/fixtures/posix.config.mts');
const REASON = '(POSIX only: a POSIX sh fixture; POSIX signals)';

interface Assertion {
  status: string;
  title: string;
  ancestorTitles: string[];
}

async function inner(label: string, windows: boolean): Promise<{ r: Run; cases: Assertion[] }> {
  const dir = sandbox(label);
  const r = await exec(process.execPath, [VITEST, 'run', '--config', CONFIG, '--reporter=json', `--outputFile=${join(dir, 'report.json')}`], { cwd: dir, env: { RUNNER_DIR: dir, ...(windows ? { POSIX_MOCK: 'win32' } : {}) } });
  const report = JSON.parse(readFileSync(join(dir, 'report.json'), 'utf8')) as { testResults: { assertionResults: Assertion[] }[] };
  return { r, cases: report.testResults.flatMap((file) => file.assertionResults) };
}

const rows = (cases: Assertion[]): (string | string[])[][] =>
  cases.map((c) => [c.status, c.title, c.ancestorTitles]).sort((a, b) => String(a[1]).localeCompare(String(b[1])));

describe.concurrent('the POSIX-only helper skips on Windows and follows the host elsewhere', () => {
  it('a mocked win32 host skips every marked case and its titles name the reasons', async () => {
    const { r, cases } = await inner('posix-skip-win32', true);
    expect(r.code, r.stderr).toBe(0);
    expect(rows(cases)).toEqual([
      ['skipped', `a POSIX sh and signal case ${REASON}`, [`a marked suite ${REASON}`]],
      ['skipped', `a concurrent POSIX case ${REASON}`, [`a concurrent marked suite ${REASON}`]],
      ['skipped', `a marked failing case ${REASON}`, []],
    ].sort((a, b) => String(a[1]).localeCompare(String(b[1]))) as (string | string[])[][]);
  });

  it('the same fixture follows the host: passed with unchanged titles on POSIX, skipped with the reasons on Windows', async () => {
    const { r, cases } = await inner('posix-skip-host', false);
    expect(r.code, r.stderr).toBe(0);
    const win = process.platform === 'win32';
    expect(rows(cases)).toEqual((win ? [
      ['skipped', `a POSIX sh and signal case ${REASON}`, [`a marked suite ${REASON}`]],
      ['skipped', `a concurrent POSIX case ${REASON}`, [`a concurrent marked suite ${REASON}`]],
      ['skipped', `a marked failing case ${REASON}`, []],
    ] : [
      ['passed', 'a POSIX sh and signal case', ['a marked suite']],
      ['passed', 'a concurrent POSIX case', ['a concurrent marked suite']],
      ['passed', 'a marked failing case', []],
    ]).sort((a, b) => String(a[1]).localeCompare(String(b[1]))) as (string | string[])[][]);
  });
});
