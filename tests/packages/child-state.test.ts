import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { addModule, declareHook, newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes', 'signals');


// A package module's part hook runs through program::run, so it starts in the state the
// caller left the binary in, as every other child does: the caller's blocked signal mask and
// an ignored SIGPIPE that stays ignored. The part hook reads its own state through the same
// POSIX calls tests/drivers/native-start.test.ts uses, and writes it under the root.
const CALLER = 'sigprocmask(SIG_BLOCK, POSIX::SigSet->new(SIGTERM)) or die; $SIG{PIPE} = "IGNORE"; exec @ARGV or die';

const HOOK = [
  '#!/usr/bin/perl',
  'use POSIX qw(:signal_h);',
  'my $o = POSIX::SigSet->new;',
  'sigprocmask(SIG_BLOCK, undef, $o);',
  'open(my $f, ">", $ENV{CTX_ROOT} . "/part-hook-state") or die $!;',
  'printf $f "pipe=%s term=%d\\n", (defined $SIG{PIPE} ? $SIG{PIPE} : "default"), ($o->ismember(SIGTERM) ? 1 : 0);',
  'close $f;',
  '',
].join('\n');

describe.concurrent("an extension module part hook starts in the caller's signal state", () => {
  it('[modules-r13] an ignored SIGPIPE reaches the install hook and the blocked mask matches the caller', async () => {
    const sb = stage('posix', 'pkg-child-state');
    const p = newPkg(sb, 'childstate');
    addModule(p, 'cs');
    put(join(p, '.contexture/extensions/modules/cs/install'), HOOK, 0o755);
    declareHook(p, 'cs', 'install', 'perl {module}/install');
    writeManifest(p, '1.0.0', ['perl']);
    const r = await exec('perl', ['-MPOSIX=:signal_h', '-e', CALLER, CTX, 'extension', 'install', p], { cwd: sb, timeout: 600_000 });
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, 'part-hook-state'), 'utf8')).toBe('pipe=IGNORE term=1\n');
  });
});
