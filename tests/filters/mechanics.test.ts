import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { viaFilter } from '../support/pairs';
import { pathPlant } from '../support/plants';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { firstByteDifference } from '../support/tree';
import { CTX } from '../support/ctx';

const PAIRS = join(ROOT, 'tests/filters/pairs');
const MECHANICS = join(ROOT, 'tests/filters/mechanics');
const shCase = caseSkip(CASE_SKIP_REASONS.sh);

// the recovery probe's module: one filter line and its rules, so the selection is declared
function recovery(sb: string): void {
  writeModule(sb, 'modules', 'recovery', {
    filters: [
      {
        line: '# filter: compact-recovery awk -f {module}/filters/compact-recovery.awk',
        files: {
          'filters/compact-recovery.awk': readFileSync(join(MECHANICS, 'compact-recovery.awk'), 'utf8'),
          'filter-rules/compact-recovery': '',
        },
      },
    ],
  });
}

describe.concurrent('the run mechanics through the staged ctx run', () => {
  shCase.it('[the-engine-r10] a git shim selects diff.awk by command identity', async () => {
    const input = join(PAIRS, 'diff-show-trimmed.in');
    const env = { ...pathPlant('git', 'cat "$FILTER_TESTS_IN"'), FILTER_TESTS_IN: input, COMPACT_DEBUG: '1' };
    const r = await exec(CTX, ['run', '--stats', 'git', 'show', 'HEAD'], { cwd: stage('posix', 'identity'), env });
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('selected diff.awk (command match: git show HEAD)');
    expect(firstByteDifference(r.bytes, readFileSync(join(PAIRS, 'diff-show-trimmed.expected')))).toBe(-1);
  });

  it('[the-engine-r11] a filter shrinking the stream without a notice falls back to raw', async () => {
    const sb = stage('posix', 'recovery');
    recovery(sb);
    const r = await exec(CTX, ['run', '--stats', '--filter=compact-recovery'], { cwd: sb, input: readFileSync(join(MECHANICS, 'compact-recovery.in')) });
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('recovery fallback');
    expect(firstByteDifference(r.bytes, readFileSync(join(MECHANICS, 'compact-recovery.expected')))).toBe(-1);
  });

  it('[the-engine-r11] the probe filter alone does shrink the stream, so the fallback is what restores it', async () => {
    const sb = stage('posix', 'recovery-probe');
    recovery(sb);
    const input = readFileSync(join(MECHANICS, 'compact-recovery.in'));
    const probe = await exec('awk', ['-f', join(MECHANICS, 'compact-recovery.awk')], { cwd: sb, input });
    expect(probe.bytes.length).toBeLessThan(input.length);
    const through = await viaFilter(sb, 'compact-recovery', join(MECHANICS, 'compact-recovery.in'));
    expect(through.code).toBe(0);
    expect(firstByteDifference(through.bytes, probe.bytes)).not.toBe(-1);
  });
});
