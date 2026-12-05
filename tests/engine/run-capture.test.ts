import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, onTestFinished } from 'vitest';
import { exec, launch, type Run } from '../support/exec';
import { filterFile, writeModule } from '../support/modules';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { alive } from '../support/procs';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { run } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals', 'exits');


const until = async (test: () => boolean, ms = 30_000): Promise<void> => {
  const end = Date.now() + ms;
  while (!test() && Date.now() < end) await new Promise((r) => setTimeout(r, 20));
  expect(test()).toBe(true);
};

// a process this case started that the fixed runner should have stopped: its group id when it
// leads one, else its own pid (the old runner left it in the caller's group)
function stopOne(pid: number): void {
  try {
    process.kill(-pid, 'SIGKILL');
  } catch {
    try {
      process.kill(pid, 'SIGKILL');
    } catch {
      // already gone
    }
  }
}

describe.concurrent('ctx run capture', () => {
  it('CT-RD [the-engine-r14]: run --diagnose reports the temp directory, the anonymous capture, and the builtin filters by name, never their folder, rc 0', async () => {
    const sb = stage('posix', 'run-capture');
    const r = await run(sb, ['run', '--diagnose']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('runner compaction diagnostics');
    expect(r.stdout).toContain(`temp directory:  ${join(sb, '.contexture/tmp')} (writable)`);
    expect(r.stdout).toContain('capture mode:    anonymous');
    expect(r.stdout).toContain('  builtin filters: diff list log');
    expect(r.stdout).not.toContain(join('modules', 'run', 'filters'));
  });

  it('CT-RD [the-engine-r14]: the wrapped command never sees the runner capture files, while it sees its own', async () => {
    const sb = stage('posix', 'run-capture');
    const r = await run(sb, ['run', 'sh', '-c', ': > .contexture/tmp/own-probe-file; find .contexture/tmp -type f -print']);
    expect(r.stdout).toContain('own-probe-file');
    expect(r.stdout).not.toContain('compact-stdout');
    expect(r.stdout).not.toContain('compact-stderr');
  });

  it('CT-RD [the-engine-r14]: the capture carries stdin, keeps stderr out of stdout and visible, and keeps the exit code', async () => {
    const sb = stage('posix', 'run-capture');
    const r = await run(sb, ['run', 'sh', '-c', 'cat; echo "err line" >&2'], { input: 'stdin line\n' });
    expect(r.stdout).toContain('stdin line');
    expect(r.stdout).not.toContain('err line');
    expect(r.stderr).toContain('err line');
    expect((await run(sb, ['run', 'sh', '-c', 'exit 7'])).code).toBe(7);
  });
});

describe.concurrent('a reader that stops early', () => {
  // the ctx run's status and stderr after its stdout reader closed the pipe at the first line
  const early = (sb: string, script: string, head = 'head -n 1'): Promise<Run> => exec('sh', ['-c', `{ ${script}; echo "rc=$?" >&2; } | ${head}`], { cwd: sb });
  const tail12 = 'i=0; while [ $i -lt 12 ]; do echo e$i >&2; i=$((i+1)); done';

  it('[the-engine-r14] a raw passthrough stops writing and the run keeps the command\'s exit code and stderr, as the shell runner\'s cat did', async () => {
    const sb = stage('posix', 'run-early');
    const raw = await early(sb, `${CTX} run sh -c 'seq 1 200000; ${tail12}; exit 3'`);
    expect(raw.stdout).toBe('1\n');
    expect(raw.stderr).toBe(`${Array.from({ length: 12 }, (_, i) => `e${i}`).join('\n')}\nrc=3\n`);
    const piped = await early(sb, `seq 1 200000 | ${CTX} run`);
    expect([piped.stdout, piped.stderr]).toEqual(['1\n', 'rc=0\n']);
    const binary = await early(sb, `${CTX} run sh -c 'head -c 300000 /dev/zero; echo e >&2; exit 4'`, 'head -c 2');
    expect([binary.stdout, binary.stderr]).toEqual(['\0\0', 'e\nrc=4\n']);
  });

  it('[the-engine-r14] null check: a filtered output into the closed pipe ends the run by SIGPIPE, as the shell runner\'s printf did', async () => {
    const sb = stage('posix', 'run-early');
    writeModule(sb, 'modules', 'half', { filters: [filterFile('half', { command: '^halfme' }, '{ if (NR % 2) print }\nEND { print "... (halved)" }')] });
    const r = await early(sb, `${CTX} run --filter=half seq 1 400000`);
    expect([r.stdout, r.stderr]).toEqual(['1\n', 'rc=141\n']);
  });
});

describe('the capture scratch fallback', () => {
  it.skipIf(ROOT_USER)('N9 [the-engine-r14]: with the drawer read-only the capture falls back to TMPDIR and still captures (skipped as root, where the plant cannot take)', async () => {
    const sb = stage('posix', 'run-fallback');
    const alt = sandbox('run-fallback-tmpdir');
    const drawer = join(sb, '.contexture/tmp');
    expect((await run(sb, ['run', '--diagnose'], { env: { TMPDIR: alt } })).stdout).toContain(`temp directory:  ${drawer} (writable)`);
    chmodPlant(drawer, 0o555, 0o755, onTestFinished);
    const diag = await run(sb, ['run', '--diagnose'], { env: { TMPDIR: alt } });
    expect(diag.stdout).toContain(`temp directory:  ${alt} (writable)`);
    const r = await run(sb, ['run', 'sh', '-c', 'echo captured; exit 4'], { env: { TMPDIR: alt } });
    expect(r.code).toBe(4);
    expect(r.stdout).toBe('captured\n');
  });
});

describe.concurrent('the runner signalled alone', () => {
  it('CT-RS [the-engine-r14]: SIGTERM to the ctx run pid alone exits 143 and leaves no wrapped child', async () => {
    const sb = stage('posix', 'run-signal');
    const pidFile = join(sb, 'wrapped.pid');
    const launched = launch(CTX, ['run', 'sh', '-c', 'printf "%s\\n" "$$" > wrapped.pid; exec sleep 60'], { cwd: sb });
    try {
      await until(() => existsSync(pidFile));
      const pid = Number(readFileSync(pidFile, 'utf8'));
      expect(alive(pid)).toBe(true);
      launched.signal('SIGTERM');
      launched.signal('SIGTERM');
      const r = await launched.result;
      expect(r.code).toBe(143);
      await until(() => !alive(pid), 5_000);
      expect(existsSync(join(sb, '.contexture/tmp', `verb.${launched.child.pid}.run`))).toBe(false);
    } finally {
      if (existsSync(pidFile)) stopOne(Number(readFileSync(pidFile, 'utf8')));
    }
  });

  it('CT-RS [the-engine-r14]: SIGTERM to the ctx run pid alone stops a hanging filter child too', async () => {
    const sb = stage('posix', 'run-signal-filter');
    writeModule(sb, 'modules', 'holder', {
      filters: [
        {
          line: '# filter: holder sh {module}/filters/holder.sh',
          files: { 'filters/holder.sh': '#!/bin/sh\nprintf "%s\\n" "$$" > holder.pid\nsleep 60\n' },
        },
      ],
    });
    const pidFile = join(sb, 'holder.pid');
    const launched = launch(CTX, ['run', '--filter=holder', 'sh', '-c', 'printf "hello\\n"'], { cwd: sb });
    try {
      await until(() => existsSync(pidFile));
      const pid = Number(readFileSync(pidFile, 'utf8'));
      expect(alive(pid)).toBe(true);
      launched.signal('SIGTERM');
      const r = await launched.result;
      expect(r.code).toBe(143);
      await until(() => !alive(pid), 5_000);
    } finally {
      if (existsSync(pidFile)) stopOne(Number(readFileSync(pidFile, 'utf8')));
    }
  });

  it('CT-RS [the-engine-r14]: a normal run keeps its output, its filter capture and its exit status', async () => {
    const sb = stage('posix', 'run-signal-normal');
    writeModule(sb, 'modules', 'fixed', {
      filters: [
        {
          line: '# filter: fixed sh {module}/filters/fixed.sh',
          files: { 'filters/fixed.sh': '#!/bin/sh\ncat >/dev/null\nprintf "%s\\n" "FIXED"\n', 'filter-rules/fixed': 'format-only: true\n' },
        },
      ],
    });
    const r = await run(sb, ['run', '--filter=fixed', 'sh', '-c', 'printf "one\\ntwo\\n"; exit 3']);
    expect([r.code, r.stdout, r.stderr]).toEqual([3, 'FIXED\n', '']);
  });
});

// a run the caller holds the terminal for: its command must read the terminal as it did before
// the wrapped child got a group of its own (a group of its own is not the foreground group, so a
// read there stops on SIGTTIN)
describe('a run holding the terminal', () => {
  it.skipIf(process.platform !== 'darwin')(
    'CT-RT [the-engine-r14]: the wrapped command reads the terminal, as the shell run did (the BSD script pty case; the Linux pty form is unproven here)',
    { timeout: 15_000 },
    async () => {
      const sb = stage('posix', 'run-terminal');
      const line = `{ printf 'hello\\n'; sleep 1; } | script -q /dev/null ${CTX} run sh -c 'read x; printf "got:%s\\n" "$x"'`;
      const r = await exec('sh', ['-c', line], { cwd: sb, timeout: 12_000 });
      expect([r.code, r.stdout.includes('got:hello')]).toEqual([0, true]);
    },
  );
});
