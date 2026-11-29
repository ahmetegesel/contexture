import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { run } from '../support/unit';

const USAGE = 'compose: error: usage: compose [--check]\n';

describe.concurrent('the compose builtin', () => {
  it.for([['--bogus'], ['help'], ['--check', '--check'], ['--help', '--check']])('[the-engine-r-n791r] refuses %j with the composer\'s usage line rc 1', async (args) => {
    const sb = stage('posix', 'builtin-compose-usage');
    const r = await run(sb, ['compose', ...args]);
    expect(r.code).toBe(1);
    expect(r.stdout).toBe('');
    expect(r.stderr).toBe(USAGE);
  });

  it.for(['--help', '-h'])('[the-engine-r-n791r] answers a sole %s itself: the usage, the purpose, and the exit codes on stdout rc 0, naming no generated file', async (flag) => {
    const sb = stage('posix', 'builtin-compose-help');
    const r = await run(sb, ['compose', flag]);
    expect(r.code).toBe(0);
    expect(r.stderr).toBe('');
    const lines = r.stdout.trimEnd().split('\n');
    expect(lines[0]).toBe('usage: ctx compose [--check]');
    expect(lines[1]).toMatch(/^composes the generated law layer .*--check writes nothing/);
    expect(lines[2]).toBe('exit codes: 0 current or composed; 1 stale under --check, or a content refusal; 2 an I/O refusal');
    expect(lines).toHaveLength(3);
    expect(r.stdout).not.toMatch(/AGENTS|\.md\b|laws\//);
  });

  it('[the-engine-r-n791r] ctx help prints one compose usage line', async () => {
    const r = await run(stage('posix', 'builtin-compose-tophelp'), ['help']);
    expect(r.code).toBe(0);
    expect(r.stdout).toMatch(/^ {2}ctx compose \[--check\] +\S/m);
    expect(r.stdout.match(/^ {2}ctx compose /gm)).toHaveLength(1);
  });
});
