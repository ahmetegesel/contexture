import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { stage, stageCopy } from '../support/stage';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals');


// The native binary's start owns the state its caller left it in, as the shell files it replaced
// did: a closed descriptor stays closed to the entry and to the driver it starts, an ignored
// SIGPIPE stays ignored, and the caller's blocked signals reach the driver. The entry's own
// answers under the posix driver (a closed stdout or stdin refusing rc 2, an ignored SIGPIPE
// turning a broken pipe into a refusal) are base/crates/ctx/tests/entry_state.rs's; these cases
// hold what reaches a driver the resolver starts.

const RESOLVER = '.contexture/storage/scripts/driver-resolver';
const SHELL = '/bin/sh';
const NO_STDOUT = [SHELL, '-c', 'exec "$@" >&-', 'sh'];
const NO_STDIN = [SHELL, '-c', 'exec "$@" <&-', 'sh'];
const BLOCKED = ['perl', '-MPOSIX=:signal_h', '-e', 'sigprocmask(SIG_BLOCK, POSIX::SigSet->new(SIGTERM)) or die; $SIG{PIPE} = "IGNORE"; exec @ARGV or die'];
const DEFAULTED = ['perl', '-MPOSIX=:signal_h', '-e', '$SIG{PIPE} = "DEFAULT"; sigprocmask(SIG_UNBLOCK, POSIX::SigSet->new(SIGTERM)) or die; exec @ARGV or die'];

// the resolver run by a caller: the caller's wrapper first, when one is named
const resolver = (sb: string, args: readonly string[], input = '', caller: readonly string[] = []): Promise<Run> => {
  const [cmd, ...rest] = [...caller, join(sb, RESOLVER), ...args];
  return exec(cmd!, rest, { cwd: sb, input, env: { CTX_ROOT: sb } });
};

const refused = (r: Run, line: string): void => expect([r.code, r.stderr]).toEqual([2, `${line}\n`]);

// a Perl single-quoted literal for a path embedded in a probe script
const perlString = (s: string): string => `'${s.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`;

// the fixture driver replaced by a direct Perl probe: it logs its inherited SIGPIPE action and
// whether TERM is blocked before execing the real driver. No shell sits in front, since dash on
// Linux resets the blocked mask before it starts another program.
function logged(sb: string): string {
  const dir = join(sb, '.contexture/extensions/storage/drivers/fixture');
  const log = join(sb, 'driver-state');
  const real = join(dir, 'driver.real');
  renameSync(join(dir, 'driver'), real);
  const probe = [
    '#!/usr/bin/perl',
    'use POSIX qw(:signal_h);',
    'my $set = POSIX::SigSet->new;',
    'sigprocmask(SIG_BLOCK, undef, $set);',
    'my $pipe = defined $SIG{PIPE} ? $SIG{PIPE} : "default";',
    `open(my $fh, ">>", ${perlString(log)}) or die "open: $!";`,
    'printf $fh "%s pipe=%s term=%d\\n", (defined $ARGV[0] ? $ARGV[0] : "none"), $pipe, ($set->ismember(SIGTERM) ? 1 : 0);',
    'close $fh;',
    `exec { ${perlString(real)} } ${perlString(real)}, @ARGV or die "exec: $!";`,
    '',
  ].join('\n');
  writeFileSync(join(dir, 'driver'), probe, { mode: 0o755 });
  return log;
}

// the resolver replaced by a direct Perl probe: it logs the state the storage tool's run_files
// gave it, its own SIGPIPE action and whether TERM is blocked, then execs the real resolver
function loggedResolver(sb: string): string {
  const path = join(sb, RESOLVER);
  const log = join(sb, 'resolver-state');
  const real = join(dirname(path), '.real', 'driver-resolver');
  mkdirSync(dirname(real), { recursive: true });
  renameSync(path, real);
  const probe = [
    '#!/usr/bin/perl',
    'use POSIX qw(:signal_h);',
    'my $set = POSIX::SigSet->new;',
    'sigprocmask(SIG_BLOCK, undef, $set);',
    'my $pipe = defined $SIG{PIPE} ? $SIG{PIPE} : "default";',
    `open(my $fh, ">>", ${perlString(log)}) or die "open: $!";`,
    'printf $fh "run-files pipe=%s term=%d\\n", $pipe, ($set->ismember(SIGTERM) ? 1 : 0);',
    'close $fh;',
    `exec { ${perlString(real)} } ${perlString(real)}, @ARGV or die "exec: $!";`,
    '',
  ].join('\n');
  writeFileSync(path, probe, { mode: 0o755 });
  return log;
}

// a storage tool run by a caller: the caller's wrapper first, when one is named
const tool = (sb: string, args: readonly string[], caller: readonly string[] = []): Promise<Run> => {
  const [cmd, ...rest] = [...caller, join(sb, '.contexture/storage/scripts/store-clear'), ...args];
  return exec(cmd!, rest, { cwd: sb, input: '', env: { CTX_ROOT: sb } });
};

describe('the native start keeps the caller state', { concurrent: true }, () => {
  it('a closed stdout refuses the answer rc 2 and a closed stdin refuses the payload rc 2 writing nothing, through the fixture driver the resolver starts', async () => {
    const sb = stage('fixture', 'start-closed-fixture');
    expect((await resolver(sb, ['store.put', 'store', 'containers/c1'], 'one\n')).code).toBe(0);
    // the resolver execs the driver for store.get; the thin fixture driver's entry records the
    // closed descriptor it took from its caller, so a closed stdout refuses the answer rc 2 as
    // the posix entry does (base/crates/ctx/tests/entry_state.rs pins the same line)
    const closedOut = await resolver(sb, ['store.get', 'store', 'containers/c1'], '', NO_STDOUT);
    expect(closedOut.stdout).toBe('');
    refused(closedOut, "store.get: error: cannot read key 'containers/c1' in namespace 'store' (ERR_STORAGE_READ)");
    refused(await resolver(sb, ['store.put', 'store', 'containers/c2'], '', NO_STDIN), 'store.put: error: cannot stage the payload (ERR_STORAGE_WRITE)');
    refused(await resolver(sb, ['store.batch', 'store'], '', NO_STDIN), 'store.batch: error: cannot stage the payload (ERR_STORAGE_WRITE)');
    expect((await resolver(sb, ['store.get', 'store', 'containers/c2'])).code).toBe(1);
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

  it("the storage tools start the resolver through run_files with the caller's state: the blocked mask and an ignored SIGPIPE reach it, and a caller that resets them is seen as it is", async () => {
    const sb = stageCopy('posix', 'start-tool');
    const log = loggedResolver(sb);
    expect((await tool(sb, ['count', 'store'], BLOCKED)).code).toBe(0);
    const blocked = readFileSync(log, 'utf8').split('\n').filter(Boolean);
    expect(blocked.length).toBeGreaterThan(0);
    expect(blocked.filter((l) => !l.endsWith(' pipe=IGNORE term=1'))).toEqual([]);
    renameSync(log, `${log}.blocked`);
    expect((await tool(sb, ['count', 'store'], DEFAULTED)).code).toBe(0);
    const reset = readFileSync(log, 'utf8').split('\n').filter(Boolean);
    expect(reset.length).toBeGreaterThan(0);
    expect(reset.filter((l) => l.endsWith(' pipe=IGNORE term=1'))).toEqual([]);
  });
});
