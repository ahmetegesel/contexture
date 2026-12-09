import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { CASE_SKIP_REASONS, caseSkip, fixtureOnly, POSIX_REASONS } from '../support/posix';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';

const VITEST = join(ROOT, 'tests/node_modules/vitest/vitest.mjs');
const CONFIG = join(ROOT, 'tests/harness/fixtures/posix.config.mts');
const CASE_CONFIG = join(ROOT, 'tests/harness/fixtures/posix-case-skip.config.mts');
const FIXTURE_CONFIG = join(ROOT, 'tests/harness/fixtures/posix-fixture-only.config.mts');
const REASON = '(POSIX only: a POSIX sh fixture; POSIX signals)';
const CASE_REASON = '(a POSIX sh fixture)';
const FIXTURE_REASON = '(the fixture driver is a Rust binary that needs POSIX file modes and signals)';

interface Assertion {
  status: string;
  title: string;
  ancestorTitles: string[];
}

async function inner(label: string, windows: boolean, config = CONFIG, env: Record<string, string> = {}): Promise<{ r: Run; cases: Assertion[] }> {
  const dir = sandbox(label);
  const r = await exec(process.execPath, [VITEST, 'run', '--config', config, '--reporter=json', `--outputFile=${join(dir, 'report.json')}`], { cwd: dir, env: { RUNNER_DIR: dir, ...(windows ? { POSIX_MOCK: 'win32' } : {}), ...env } });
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

describe.concurrent('caseSkip skips only the cases it wraps on Windows and follows the host elsewhere', () => {
  it('a mocked win32 host skips the wrapped case, its title naming the reason, while the cross-platform case runs', async () => {
    const { r, cases } = await inner('case-skip-win32', true, CASE_CONFIG);
    expect(r.code, r.stderr).toBe(0);
    expect(rows(cases)).toEqual([
      ['passed', 'a cross-platform case', []],
      ['skipped', `a POSIX case ${CASE_REASON}`, []],
    ].sort((a, b) => String(a[1]).localeCompare(String(b[1]))) as (string | string[])[][]);
  });

  it('the same fixture follows the host: both cases pass on POSIX, the wrapped one skips on Windows', async () => {
    const { r, cases } = await inner('case-skip-host', false, CASE_CONFIG);
    expect(r.code, r.stderr).toBe(0);
    const win = process.platform === 'win32';
    expect(rows(cases)).toEqual((win ? [
      ['passed', 'a cross-platform case', []],
      ['skipped', `a POSIX case ${CASE_REASON}`, []],
    ] : [
      ['passed', 'a cross-platform case', []],
      ['passed', 'a POSIX case', []],
    ]).sort((a, b) => String(a[1]).localeCompare(String(b[1]))) as (string | string[])[][]);
  });

  it('a blank reason refuses, and every POSIX kind has its per-case reason', () => {
    for (const kind of ['sh', 'modes', 'signals', 'exits'] as const) expect(CASE_SKIP_REASONS[kind], kind).toBe(POSIX_REASONS[kind]);
    expect(() => caseSkip('' as never)).toThrow('caseSkip names the reason');
  });
});

describe.concurrent('fixtureOnly runs a selected fixture and skips an unselected one by name', () => {
  it('a selected fixture runs its declarations with unchanged titles', async () => {
    const { r, cases } = await inner('fixture-selected', false, FIXTURE_CONFIG, { FIXTURE_SELECTED: '1' });
    expect(r.code, r.stderr).toBe(0);
    expect(rows(cases)).toEqual([['passed', 'a fixture case', ['a fixture suite']]]);
  });

  it('an unselected fixture skips every declaration, its title and suite naming the reason', async () => {
    const { r, cases } = await inner('fixture-unselected', false, FIXTURE_CONFIG, { FIXTURE_SELECTED: '0' });
    expect(r.code, r.stderr).toBe(0);
    expect(rows(cases)).toEqual([['skipped', `a fixture case ${FIXTURE_REASON}`, [`a fixture suite ${FIXTURE_REASON}`]]]);
  });

  it('a blank reason refuses', () => {
    expect(() => fixtureOnly(false, '')).toThrow('fixtureOnly names the fixture driver reason');
  });
});
