import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { type Driver, stage } from '../support/stage';

// The native binary's start owns the state its caller left it in, as the shell files it replaced
// did: a closed descriptor stays closed to the entry and to the driver it starts, an ignored
// SIGPIPE stays ignored, and the caller's blocked signals reach the driver.

const RESOLVER = '.contexture/storage/scripts/driver-resolver';
const NO_STDOUT = ['sh', '-c', 'exec "$@" >&-', 'sh'];
const NO_STDIN = ['sh', '-c', 'exec "$@" <&-', 'sh'];
const BLOCKED = ['perl', '-MPOSIX=:signal_h', '-e', 'sigprocmask(SIG_BLOCK, POSIX::SigSet->new(SIGTERM)) or die; $SIG{PIPE} = "IGNORE"; exec @ARGV or die'];
const BROKEN_PIPE = ['perl', '-e', 'pipe(R, W) or die; close R; open(STDOUT, ">&", \\*W) or die; close W; $SIG{PIPE} = "IGNORE"; exec @ARGV or die'];

// the resolver run by a caller: the caller's wrapper first, when one is named
const resolver = (sb: string, args: readonly string[], input = '', caller: readonly string[] = []): Promise<Run> => {
  const [cmd, ...rest] = [...caller, join(sb, RESOLVER), ...args];
  return exec(cmd!, rest, { cwd: sb, input, env: { CTX_ROOT: sb } });
};

const refused = (r: Run, line: string): void => expect([r.code, r.stderr]).toEqual([2, `${line}\n`]);

// the fixture driver wrapped to log, per call, its SIGPIPE action and whether TERM is blocked
function logged(sb: string): string {
  const dir = join(sb, '.contexture/extensions/storage/drivers/fixture');
  const log = join(sb, 'driver-state');
  renameSync(join(dir, 'driver'), join(dir, 'driver.real'));
  const probe = `$o = POSIX::SigSet->new; sigprocmask(SIG_BLOCK, undef, $o); printf "%s pipe=%s term=%d\\n", $ARGV[0], (defined $SIG{PIPE} ? $SIG{PIPE} : "default"), ($o->ismember(SIGTERM) ? 1 : 0)`;
  writeFileSync(join(dir, 'driver'), `#!/bin/sh\nperl -MPOSIX=:signal_h -e '${probe}' "\${1:-none}" >> '${log}'\nexec "\${0%/*}/driver.real" "$@"\n`, { mode: 0o755 });
  return log;
}

describe('the native start keeps the caller state', { concurrent: true }, () => {
  it.for(['posix', 'fixture'] as Driver[])('a closed stdout refuses the read rc 2 and a closed stdin refuses the payload rc 2 writing nothing, through the %s driver', async (driver) => {
    const sb = stage(driver, `start-closed-${driver}`);
    expect((await resolver(sb, ['store.put', 'store', 'containers/c1'], 'one\n')).code).toBe(0);
    refused(await resolver(sb, ['store.get', 'store', 'containers/c1'], '', NO_STDOUT), "store.get: error: cannot read key 'containers/c1' in namespace 'store' (ERR_STORAGE_READ)");
    refused(await resolver(sb, ['store.put', 'store', 'containers/c2'], '', NO_STDIN), 'store.put: error: cannot stage the payload (ERR_STORAGE_WRITE)');
    refused(await resolver(sb, ['store.batch', 'store'], '', NO_STDIN), 'store.batch: error: cannot stage the payload (ERR_STORAGE_WRITE)');
    expect((await resolver(sb, ['store.get', 'store', 'containers/c2'])).code).toBe(1);
  });

  it('an ignored SIGPIPE turns a read into a broken pipe into the refusal rc 2, never a death by the signal', async () => {
    const sb = stage('posix', 'start-pipe');
    expect((await resolver(sb, ['store.put', 'store', 'containers/c1'], 'one\n')).code).toBe(0);
    refused(await resolver(sb, ['store.get', 'store', 'containers/c1'], '', BROKEN_PIPE), "store.get: error: cannot read key 'containers/c1' in namespace 'store' (ERR_STORAGE_READ)");
  });

  it("the caller's ignored SIGPIPE and blocked TERM reach the driver the resolver starts, in the handshake and in the exec", async () => {
    const sb = stage('fixture', 'start-signals');
    const log = logged(sb);
    expect((await resolver(sb, ['store.put', 'store', 'containers/c3'], 'three\n', BLOCKED)).code).toBe(0);
    const got = await resolver(sb, ['store.get', 'store', 'containers/c3'], '', BLOCKED);
    expect([got.code, got.stdout]).toEqual([0, 'three\n']);
    const calls = existsSync(log) ? readFileSync(log, 'utf8').split('\n').filter(Boolean) : [];
    expect(calls.map((l) => l.split(' ')[0])).toEqual(expect.arrayContaining(['capability', 'store.put', 'store.get']));
    expect(calls.filter((l) => !l.endsWith(' pipe=IGNORE term=1'))).toEqual([]);
  });
});
