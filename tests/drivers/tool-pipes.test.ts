import { cpSync, existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';

// The storage core's private tools answer on stdout last; a reader gone before that answer ends
// the tool by SIGPIPE (rc 141) as the shell tool's write ended it, and only after the tool has
// removed the scratch it holds, as the shell tool's exit trap removed it.

const SCRIPTS = '.contexture/storage/scripts';
const POSIX_PART = join(ROOT, 'base/.contexture/storage/drivers/posix');
const RUN_MS = 180_000;
const BROKEN_STDOUT = 'pipe(R, W) or die; close R; open(STDOUT, ">&", \\*W) or die; close W; $SIG{PIPE} = "DEFAULT"; exec @ARGV or die';
// the same broken stdout under a caller that blocks SIGPIPE, which a shell's write then meets
// as a write error
const BLOCKED_BROKEN_STDOUT = `use POSIX qw(:signal_h); sigprocmask(SIG_BLOCK, POSIX::SigSet->new(SIGPIPE)) or die; ${BROKEN_STDOUT.replace('$SIG{PIPE} = "DEFAULT"; ', '')}`;

const intoBrokenStdout = (sb: string, tool: string, args: readonly string[], env: Record<string, string> = {}, wrap = BROKEN_STDOUT): Promise<Run> =>
  exec('perl', ['-e', wrap, join(sb, SCRIPTS, tool), ...args], { cwd: sb, env: { CTX_ROOT: sb, ...env }, timeout: RUN_MS });

const left = (dir: string, lead: string): string[] => (existsSync(dir) ? readdirSync(dir).filter((n) => n.startsWith(lead)) : []);

describe('a storage tool whose stdout reader is gone ends by SIGPIPE, its scratch removed first', { concurrent: true }, () => {
  it('store-clear count', async () => {
    const sb = stage('posix', 'pipe-clear');
    const r = await intoBrokenStdout(sb, 'store-clear', ['count', 'store']);
    expect([r.code, r.stderr]).toEqual([141, '']);
    expect(left(join(sb, '.contexture/tmp'), 'store-clear.')).toEqual([]);
  });

  it('store-move preflight', async () => {
    const sb = stage('posix', 'pipe-move');
    cpSync(POSIX_PART, join(sb, '.contexture/extensions/storage/drivers/nat'), { recursive: true });
    const release = holdMove(sb, 'nat', 'live', 'posix');
    const r = await intoBrokenStdout(sb, 'store-move', ['preflight', 'posix', 'nat'], moveToken()).finally(release);
    expect([r.code, r.stderr]).toEqual([141, '']);
    expect(left(join(sb, '.contexture/tmp/store-move'), 'work.')).toEqual([]);
  });

  it('driver-behavior', async () => {
    const sb = stage('posix', 'pipe-behavior');
    const candidate = join(sandbox('pipe-part'), 'posix-copy');
    cpSync(POSIX_PART, candidate, { recursive: true });
    const r = await intoBrokenStdout(sb, 'driver-behavior', [candidate]);
    expect([r.code, r.stderr]).toEqual([141, '']);
    expect(left(join(sb, '.contexture/tmp'), 'bt.')).toEqual([]);
  });

  // Windows has no SIGPIPE to block: the blocked caller there dies at 141 like the default
  // case, so the write-error answer is a POSIX signal limit and the case skips by name
  const { it: signalIt } = caseSkip(CASE_SKIP_REASONS.signals);
  signalIt('store-clear count under a caller that blocks SIGPIPE: the signal stays blocked, the answer fails as a write, rc 0, its scratch removed', async () => {
    const sb = stage('posix', 'pipe-clear-blocked');
    const r = await intoBrokenStdout(sb, 'store-clear', ['count', 'store'], {}, BLOCKED_BROKEN_STDOUT);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(left(join(sb, '.contexture/tmp'), 'store-clear.')).toEqual([]);
  });
});
