import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, onTestFinished } from 'vitest';
import { exec, type Run } from '../support/exec';
import { writeModule } from '../support/modules';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { run } from '../support/unit';

describe.concurrent('ctx run capture', () => {
  it('CT-RD [the-engine-r14]: run --diagnose reports the temp directory, the anonymous capture, and the builtin filters by name, never their folder, rc 0', async () => {
    const sb = stage('posix', 'run-capture');
    const r = await run(sb, ['run', '--diagnose']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('runner compaction diagnostics');
    expect(r.stdout).toContain(`temp directory:  ${join(sb, '.contexture/tmp')} (writable)`);
    expect(r.stdout).toContain('capture mode:    anonymous');
    const names = readdirSync(join(sb, '.contexture/modules/run/filters'), { withFileTypes: true })
      .filter((d) => d.isFile())
      .map((d) => d.name.replace(/\.awk$/, ''))
      .sort();
    expect(names.length).toBeGreaterThan(0);
    expect(r.stdout.split('\n')).toContain(`  builtin filters: ${names.join(' ')}`);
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
    const raw = await early(sb, `./.contexture/ctx run sh -c 'seq 1 200000; ${tail12}; exit 3'`);
    expect(raw.stdout).toBe('1\n');
    expect(raw.stderr).toBe(`${Array.from({ length: 12 }, (_, i) => `e${i}`).join('\n')}\nrc=3\n`);
    const piped = await early(sb, 'seq 1 200000 | ./.contexture/ctx run');
    expect([piped.stdout, piped.stderr]).toEqual(['1\n', 'rc=0\n']);
    const binary = await early(sb, `./.contexture/ctx run sh -c 'head -c 300000 /dev/zero; echo e >&2; exit 4'`, 'head -c 2');
    expect([binary.stdout, binary.stderr]).toEqual(['\0\0', 'e\nrc=4\n']);
  });

  it('[the-engine-r14] null check: a filtered output into the closed pipe ends the run by SIGPIPE, as the shell runner\'s printf did', async () => {
    const sb = stage('posix', 'run-early');
    writeModule(sb, 'modules', 'half', { files: { 'filters/half.awk': '# command: ^halfme\n{ if (NR % 2) print }\nEND { print "... (halved)" }\n' } });
    const r = await early(sb, './.contexture/ctx run --filter=half seq 1 400000');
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
