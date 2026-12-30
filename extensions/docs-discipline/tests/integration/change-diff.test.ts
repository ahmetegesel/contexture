import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { fresh } from '@support/snapshot';
import { unit } from '@support/unit';
import { docs, stageSeed } from '../support/corpus';
import { git, gitCommit, gitInit } from '../support/git';

// The change-aware verbs run native: the shell differential that proved the port retired with
// the shell in phase F. The byte parity lives in the crate's goldens (check_cases, the twelve
// capture deltas and the eight matrix verdicts); these cases prove the verb wiring, the gate
// forms, the notices and the nudge forms end to end.
const ALL = ['demo-orders', 'demo-web', 'workspace'];
const MODULE_REL = '.contexture/extensions/modules/docs';
const CLEAN_LINE = 'docs-check: CLEAN: all touched code files are covered and fresh.';

let base: string;
beforeAll(async () => {
  base = await stageSeed('posix', 'change-diff', async (sb) => {
    await gitInit(sb);
    await git(sb, 'add', '-A');
    await gitCommit(sb, 'h0');
    for (const args of [
      ['bootstrap', 'diff-demo', 'the change-aware cases'],
      ['task', 'add', 'diff-demo', 'alpha', '--objective=Install the local toolchain and run the demo-orders service', '--desc=Set up the environment and run the build.'],
      ['task', 'start', 'diff-demo', 'alpha'],
    ]) {
      const r = await unit(sb, ...args);
      if (r.code !== 0) throw new Error(`unit ${args.join(' ')}: ${r.stderr}`);
    }
    const letters = await docs(sb, ['new', 'demo-orders', 'letters', '--kind=capability', '--description=the letter glob unit', '--sources=src/letters/[[:alpha:]]*.ts', '--keywords=letters']);
    if (letters.code !== 0) throw new Error(`letters doc: ${letters.stderr}`);
    await git(sb, 'add', '-A');
    await gitCommit(sb, 'letters', '--allow-empty');
  });
  if (!existsSync(join(base, MODULE_REL, 'bin/docs'))) {
    throw new Error('the native docs program is not placed at the module: build extensions/docs-discipline/rust and copy it to bin/docs');
  }
});

const CASES: readonly { name: string; delta: string; code: number; lines: readonly string[] }[] = [
  {
    name: 'an empty delta reads the check whole with nothing to prove',
    delta: '',
    code: 0,
    lines: ['docs-check: 0 modified files provided on stdin.'],
  },
  {
    name: 'code and its riding doc read fresh',
    delta: 'M\tprojects/demo-orders/src/order/validate.ts\ndocs/demo-orders/order-flow.md\n',
    code: 0,
    lines: ['FRESH: demo-orders > order-flow (doc updated in change delta)', CLEAN_LINE],
  },
  {
    name: 'the code alone reads its doc stale',
    delta: 'M\tprojects/demo-orders/src/order/validate.ts\n',
    code: 1,
    lines: ['STALE DOC: demo-orders/order-flow (code modified without doc update)'],
  },
  {
    name: 'a new file no doc claims reads uncovered',
    delta: 'A\tprojects/demo-orders/src/tools/report.ts\n',
    code: 1,
    lines: ['UNCOVERED: projects/demo-orders/src/tools/report.ts'],
  },
  {
    name: 'a deletion whose doc rides reads clean',
    delta: 'D\tprojects/demo/src/widgets/OldWidget.cs\ndocs/demo/widgets.md\n',
    code: 0,
    lines: [CLEAN_LINE],
  },
  {
    name: 'the POSIX class glob claims the alpha file (stale, never uncovered)',
    delta: 'M\tprojects/demo-orders/src/letters/alpha.ts\n',
    code: 1,
    lines: ['AFFECTED: letters [demo-orders] -> docs/demo-orders/letters.md', 'STALE DOC: demo-orders/letters'],
  },
  {
    name: 'a digit-led file the class does not claim reads uncovered',
    delta: 'A\tprojects/demo-orders/src/letters/9.ts\n',
    code: 1,
    lines: ['UNCOVERED: projects/demo-orders/src/letters/9.ts'],
  },
  {
    name: 'an extensionless shebang script is governed',
    delta: 'M\ttests/run.sh\n',
    code: 1,
    lines: ['UNCOVERED: tests/run.sh'],
  },
];

describe('the check reads the sample and the matrix deltas', { concurrent: true }, () => {
  it.each(CASES)('$name', async ({ delta, code, lines }) => {
    const sb = fresh(base);
    const got = await docs(sb, ['check', ...ALL], { input: delta });
    expect(got.code, got.stdout + got.stderr).toBe(code);
    for (const line of lines) expect(got.stdout).toContain(line);
    if (code === 0 && delta !== '') expect(got.stderr).toBe('');
  });
});

describe('the gate runs every form', { concurrent: true }, () => {
  const writeCode = (sb: string, body: string): void => {
    mkdirSync(join(sb, 'projects/demo-orders/src/order'), { recursive: true });
    writeFileSync(join(sb, 'projects/demo-orders/src/order/validate.ts'), body);
  };
  const changed = (sb: string): void => writeCode(sb, 'export const validate = 2;\n');
  const committed = async (snap: string): Promise<[string, string]> => {
    const sb = fresh(snap);
    await git(sb, 'add', '-A');
    return [sb, await gitCommit(sb, 'h1', '--allow-empty')];
  };
  const seedCode = (sb: string): void => writeCode(sb, 'export const validate = 1;\n');

  beforeAll(() => {
    seedCode(base);
    writeFileSync(join(base, '.gitignore'), '.contexture/tmp/\n');
  });

  it('the default form over a clean tree names the empty delta', async () => {
    const [sb] = await committed(base);
    const got = await docs(sb, ['gate']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).toBe('docs-check: 0 modified files provided on stdin.\n');
    expect(got.stderr).toContain('[GATE NOTICE] the delta is empty (a clean tree)');
  });

  it('the default form reads a code change STALE', async () => {
    const [sb] = await committed(base);
    changed(sb);
    const got = await docs(sb, ['gate']);
    expect(got.code, got.stdout + got.stderr).toBe(1);
    expect(got.stdout).toContain('STALE DOC: demo-orders/order-flow (code modified without doc update)');
    expect(got.stderr).toContain('docs-check: FAILED: 1 file(s) are stale');
  });

  it('the default form reads a riding doc FRESH', async () => {
    const [sb] = await committed(base);
    changed(sb);
    const wrote = await docs(sb, ['header', 'demo-orders', 'order-flow', '--add-keyword=fresh']);
    expect(wrote.code, wrote.stderr).toBe(0);
    const got = await docs(sb, ['gate']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).toContain('FRESH: demo-orders > order-flow (doc updated in change delta)');
    expect(got.stdout).toContain(CLEAN_LINE);
  });

  it('--stdin takes the caller delta at the logical address', async () => {
    const [sb] = await committed(base);
    const input = 'M\tprojects/demo-orders/src/order/validate.ts\nM\tdocs/demo-orders/order-flow.md\n';
    const got = await docs(sb, ['gate', '--stdin'], { input });
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).toContain('FRESH: demo-orders > order-flow (doc updated in change delta)');
    expect(got.stdout).toContain(CLEAN_LINE);
  });

  it('--since reads a committed range', async () => {
    const [sb, h1] = await committed(base);
    changed(sb);
    expect((await gitCommit(sb, 'h2', '-a')).length).toBeGreaterThan(0);
    const got = await docs(sb, ['gate', `--since=${h1}`]);
    expect(got.code, got.stdout + got.stderr).toBe(1);
    expect(got.stdout).toContain('STALE DOC: demo-orders/order-flow (code modified without doc update)');
  });

  it('--since names the caller revision, never the resolved commit, in its notice', async () => {
    const [sb] = await committed(base);
    const got = await docs(sb, ['gate', '--since=HEAD']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stderr).toContain('[GATE NOTICE] the delta since HEAD is empty: the check has nothing to prove');
  });

  it('--drift reads an incoming remote change in a child repository', async () => {
    const [sb] = await committed(base);
    const child = join(sb, 'projects/demo-orders');
    await gitInit(child);
    await git(child, 'add', '-A');
    await gitCommit(child, 'child h0');
    const remote = sandbox('change-diff-child-remote');
    await git(remote, 'init', '-q', '--bare', '-b', 'main');
    await git(child, 'remote', 'add', 'origin', remote);
    await git(child, 'push', '-q', 'origin', 'main');
    const parent = sandbox('change-diff-child-clone');
    const clone = join(parent, 'clone');
    await git(parent, 'clone', '-q', remote, 'clone');
    writeFileSync(join(clone, 'src/order/validate.ts'), 'export const validate = 3;\n');
    await gitCommit(clone, 'incoming', '-a');
    await git(clone, 'push', '-q', 'origin', 'main');
    await git(child, 'fetch', '-q', 'origin');
    const got = await docs(sb, ['gate', '--drift']);
    expect(got.code, got.stdout + got.stderr).toBe(1);
    expect(got.stdout).toContain('STALE DOC: demo-orders/order-flow');
  });

  it('an untracked path git quotes reads once', async () => {
    const [sb] = await committed(base);
    writeFileSync(join(sb, '"x.ts"'), 'export const x = 1;\n');
    const got = await docs(sb, ['gate']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).not.toContain('UNCOVERED: x.ts');
    expect(got.stdout).toContain(CLEAN_LINE);
  });

  it('--test-matrix passes all eight scenarios', async () => {
    const sb = fresh(base);
    const got = await docs(sb, ['gate', '--test-matrix']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout.match(/^--> RESULT: PASS .*$/gm)).toHaveLength(8);
    expect(got.stdout).toContain('TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED');
  });
});

describe('the nudge runs both forms', { concurrent: true }, () => {
  const NUDGE = [
    'The workspace conventions bind: read them with ctx docs query workspace conventions; the summary of the rules is there.',
    "[CONTEXT NUDGE: Scope 'alpha']",
    'Matched Docs: demo-orders/operational, demo-orders/order-flow',
    'Setup (demo-orders/operational):',
    '  run: Install dependencies; Start the dev server',
    '  build: Compile the service; Package the container',
    '  test: Run the checkout integration test; Run the unit suite',
    '  toolchain: Run `npm install` at the repository root. `.nvmrc` pins Node 20, so switch to it before installing.',
    'Pitfalls: order-flow-p1: A retried checkout can persist the same cart twice; order-flow-p2: A price edited between validation and persistence is applied inconsistently',
    '',
  ].join('\n');

  it('the unit form nudges the in-progress task behind the conventions line', async () => {
    const sb = fresh(base);
    const got = await docs(sb, ['nudge', 'diff-demo']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).toBe(NUDGE);
    expect(got.stderr).toBe('');
  });

  it('a named task nudges whatever its status', async () => {
    const sb = fresh(base);
    const got = await docs(sb, ['nudge', 'diff-demo', '--task=alpha']);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).toBe(NUDGE);
  });

  it('the backlog-file form reads a backlog outside the record', async () => {
    const sb = fresh(base);
    const got = await docs(sb, ['nudge', 'backlog.md', ...ALL]);
    expect(got.code, got.stdout + got.stderr).toBe(0);
    expect(got.stdout).toContain("[CONTEXT NUDGE: Scope 'install-and-run-local']");
    expect(got.stdout).toContain('Matched Docs: demo-orders/operational, demo-orders/order-flow, demo-web/cart-ui');
    expect(got.stdout).not.toContain('The workspace conventions bind');
  });

  it('the unit form refuses an absent named task through the record', async () => {
    const sb = fresh(base);
    const got = await docs(sb, ['nudge', 'diff-demo', '--task=nosuch-task']);
    expect(got.code, got.stdout + got.stderr).toBe(1);
    expect(got.stderr).toContain("get: error: 'diff-demo/task/nosuch-task' not found (ERR_ENTITY_NOT_FOUND)");
  });
});
