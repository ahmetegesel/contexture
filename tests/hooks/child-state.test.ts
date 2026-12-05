import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('signals');


// A point hook runs through program::run, so it starts in the state the caller left the
// binary in, as every other child does: the caller's blocked signal mask and an ignored
// SIGPIPE that stays ignored. The hook is a perl program reading its own state through the
// same POSIX calls tests/drivers/native-start.test.ts uses, and writing it under the root.
const CALLER = 'sigprocmask(SIG_BLOCK, POSIX::SigSet->new(SIGTERM)) or die; $SIG{PIPE} = "IGNORE"; exec @ARGV or die';

const HOOK = [
  '#!/usr/bin/perl',
  'use POSIX qw(:signal_h);',
  'my $o = POSIX::SigSet->new;',
  'sigprocmask(SIG_BLOCK, undef, $o);',
  'open(my $f, ">", $ENV{CTX_ROOT} . "/hook-state") or die $!;',
  'printf $f "pipe=%s term=%d\\n", (defined $SIG{PIPE} ? $SIG{PIPE} : "default"), ($o->ismember(SIGTERM) ? 1 : 0);',
  'close $f;',
  '',
].join('\n');

describe.concurrent("a point hook starts in the caller's signal state", () => {
  it('[the-engine-r12] an ignored SIGPIPE reaches the hook and the blocked mask matches the caller', async () => {
    const sb = stage('posix', 'hooks-child-state');
    writeModule(sb, 'modules', 'cs', { hooks: [{ line: '# hook: load-end perl {module}/hooks/state.pl', files: { 'hooks/state.pl': HOOK } }] });
    const r = await exec('perl', ['-MPOSIX=:signal_h', '-e', CALLER, CTX, '_hooks', 'load-end'], { cwd: sb });
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
    expect(readFileSync(join(sb, 'hook-state'), 'utf8')).toBe('pipe=IGNORE term=1\n');
  });
});
