import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { fresh } from '@support/snapshot';
import { unit } from '@support/unit';
import { docs, stageSeed } from '../support/corpus';
import { git, gitCommit, gitInit } from '../support/git';
import { CTX } from '@support/ctx';

// The change-aware verbs against the shell wrappers that serve them until phase F: the same
// arguments on two copies of one workspace must answer the same bytes, the same exit code, and
// leave the same corpus.
const MODULE_REL = '.contexture/extensions/modules/docs';
const ALL = ['demo-orders', 'demo-web', 'workspace'];

const MATRIX: string[] = [
  '',
  'M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/widgets.md\n',
  'A\tprojects/demo/src/loose/Unknown.cs\n',
  'M\tprojects/demo/src/widgets/Widget.cs\n',
  'M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/platform.md\n',
  'D\tprojects/demo/src/widgets/OldWidget.cs\ndocs/demo/widgets.md\n',
  'D\tprojects/demo/src/widgets/Widget.cs\n',
  'A\tprojects/demo/src/tools/report.py\n',
];

const CAPTURES: string[] = [
  'M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/widgets.md\n',
  'A\tprojects/demo/src/loose/Unknown.cs\n',
  'M\tprojects/demo/src/widgets/Widget.cs\n',
  'M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/platform.md\n',
  'D\tprojects/demo/src/widgets/OldWidget.cs\ndocs/demo/widgets.md\n',
  'D\tprojects/demo/src/widgets/Widget.cs\n',
  'A\tprojects/demo/src/tools/report.py\n',
  'M\tprojects/demo-orders/src/order/validate.ts\ndocs/demo-orders/order-flow.md\n',
  'M\tprojects/demo-orders/src/order/validate.ts\n',
  'A\tprojects/demo-orders/src/tools/report.ts\n',
  'M\tprojects/demo-orders/src/order/validate.ts\ndocs/workspace/system-map.md\n',
  'M\ttests/run.sh\n',
  // the glob rule's POSIX class family: the letters doc claims an alpha-named file only
  'M\tprojects/demo-orders/src/letters/alpha.ts\n',
  'A\tprojects/demo-orders/src/letters/9.ts\n',
];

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

function shell(sb: string, args: string[], input = '', env: Record<string, string> = {}): Promise<Run> {
  return exec(join(sb, MODULE_REL, 'scripts', args[0] ?? ''), args.slice(1), {
    cwd: sb,
    input,
    env: {
      CTX_MODULE: 'docs',
      CTX_MODULE_DIR: join(sb, MODULE_REL),
      CTX_BIN: CTX,
      CTX_ROOT: sb,
      GIT_CEILING_DIRECTORIES: dirname(sb),
      ...env,
    },
  });
}

const norm = (r: Run): { code: number; stdout: string; stderr: string } => ({ code: r.code, stdout: r.stdout, stderr: r.stderr });

describe('the check answers what the shell check answers over the sample and the matrix deltas', { concurrent: true }, () => {
  it.each([...MATRIX, ...CAPTURES])('delta %#', async (delta) => {
    const oracle = fresh(base);
    const native = fresh(base);
    const want = await shell(oracle, ['check', ...ALL], delta);
    const got = await docs(native, ['check', ...ALL], { input: delta });
    expect(norm(got)).toEqual(norm(want));
  });
});

describe('the gate answers what the shell gate answers in every form', { concurrent: true }, () => {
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
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    expect(norm(await docs(native, ['gate']))).toEqual(norm(await shell(oracle, ['gate'])));
  });

  it('the default form reads a code change STALE', async () => {
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    changed(oracle);
    changed(native);
    expect(norm(await docs(native, ['gate']))).toEqual(norm(await shell(oracle, ['gate'])));
  });

  it('the default form reads a riding doc FRESH', async () => {
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    changed(oracle);
    changed(native);
    const a = await docs(oracle, ['header', 'demo-orders', 'order-flow', '--add-keyword=fresh']);
    const b = await docs(native, ['header', 'demo-orders', 'order-flow', '--add-keyword=fresh']);
    expect([a.code, b.code]).toEqual([0, 0]);
    expect(norm(await docs(native, ['gate']))).toEqual(norm(await shell(oracle, ['gate'])));
  });

  it('--stdin takes the caller delta at the logical address', async () => {
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    const input = 'M\tprojects/demo-orders/src/order/validate.ts\nM\tdocs/demo-orders/order-flow.md\n';
    expect(norm(await docs(native, ['gate', '--stdin'], { input }))).toEqual(norm(await shell(oracle, ['gate', '--stdin'], input)));
  });

  it('--since reads a committed range', async () => {
    const [oracle, h1] = await committed(base);
    const native = fresh(oracle);
    changed(oracle);
    changed(native);
    expect((await gitCommit(oracle, 'h2', '-a')).length).toBeGreaterThan(0);
    expect((await gitCommit(native, 'h2', '-a')).length).toBeGreaterThan(0);
    expect(norm(await docs(native, ['gate', `--since=${h1}`]))).toEqual(norm(await shell(oracle, ['gate', `--since=${h1}`])));
  });

  it('--since names the caller revision, never the resolved commit, in its notice', async () => {
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    const want = await shell(oracle, ['gate', '--since=HEAD']);
    const got = await docs(native, ['gate', '--since=HEAD']);
    expect(norm(got)).toEqual(norm(want));
    expect(got.stderr).toContain('[GATE NOTICE] the delta since HEAD is empty');
  });

  it('--drift reads an incoming remote change in a child repository', async () => {
    // the workspace holds a projects folder, so docs_children root lists the child repositories
    // and not the flat root: the incoming change must sit in a child to be read at all
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    for (const [sb, label] of [[oracle, 'oracle'], [native, 'native']] as const) {
      const child = join(sb, 'projects/demo-orders');
      await gitInit(child);
      await git(child, 'add', '-A');
      await gitCommit(child, 'child h0');
      const remote = sandbox(`change-diff-child-remote-${label}`);
      await git(remote, 'init', '-q', '--bare', '-b', 'main');
      await git(child, 'remote', 'add', 'origin', remote);
      await git(child, 'push', '-q', 'origin', 'main');
      const clone = join(sandbox(`change-diff-child-clone-${label}`), 'clone');
      await git(dirname(clone), 'clone', '-q', remote, 'clone');
      writeFileSync(join(clone, 'src/order/validate.ts'), 'export const validate = 3;\n');
      await gitCommit(clone, 'incoming', '-a');
      await git(clone, 'push', '-q', 'origin', 'main');
      await git(child, 'fetch', '-q', 'origin');
    }
    const want = await shell(oracle, ['gate', '--drift']);
    const got = await docs(native, ['gate', '--drift']);
    expect(norm(got)).toEqual(norm(want));
    expect(got.code, got.stdout + got.stderr).toBe(1);
    expect(got.stdout).toContain('STALE DOC: demo-orders/order-flow');
  });

  it('an untracked path git quotes reads once, as the shell reads it', async () => {
    const [oracle] = await committed(base);
    const native = fresh(oracle);
    // a name that starts and ends with a quote: git spells it quoted, and a second decode
    // would strip the inner quotes the first one kept
    const quoted = '"x.ts"';
    for (const sb of [oracle, native]) writeFileSync(join(sb, quoted), 'export const x = 1;\n');
    const want = await shell(oracle, ['gate']);
    const got = await docs(native, ['gate']);
    expect(norm(got)).toEqual(norm(want));
    // the second decode would strip the quotes and read the name as a governed .ts file
    expect(got.stdout).not.toContain('UNCOVERED: x.ts');
  });

  it('--test-matrix passes all eight scenarios in both', async () => {
    const oracle = fresh(base);
    const native = fresh(base);
    const want = await shell(oracle, ['gate', '--test-matrix']);
    const got = await docs(native, ['gate', '--test-matrix']);
    // the named departure: the shell's awk buffers stdout behind the case's stderr, so its
    // per-case block interleaves differently; the eight verdicts and the final line match
    expect(got.code).toBe(want.code);
    expect(want.stdout.match(/^--> RESULT: PASS .*$/gm)).toHaveLength(8);
    expect(got.stdout.match(/^--> RESULT: PASS .*$/gm)).toHaveLength(8);
    expect(want.stdout).toContain('TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED');
    expect(got.stdout).toContain('TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED');
  });
});

describe('the nudge answers what the shell nudge answers in both forms', { concurrent: true }, () => {
  it('the unit form nudges the in-progress task behind the conventions line', async () => {
    const oracle = fresh(base);
    const native = fresh(base);
    expect(norm(await docs(native, ['nudge', 'diff-demo']))).toEqual(norm(await shell(oracle, ['nudge', 'diff-demo'])));
  });

  it('a named task nudges whatever its status', async () => {
    const oracle = fresh(base);
    const native = fresh(base);
    expect(norm(await docs(native, ['nudge', 'diff-demo', '--task=alpha']))).toEqual(
      norm(await shell(oracle, ['nudge', 'diff-demo', '--task=alpha'])),
    );
  });

  it('the backlog-file form reads a backlog outside the record', async () => {
    const oracle = fresh(base);
    const native = fresh(base);
    const args = ['nudge', 'backlog.md', ...ALL];
    expect(norm(await docs(native, args))).toEqual(norm(await shell(oracle, args)));
  });

  it('the unit form refuses an absent named task as the shell does', async () => {
    const oracle = fresh(base);
    const native = fresh(base);
    const args = ['nudge', 'diff-demo', '--task=nosuch-task'];
    expect(norm(await docs(native, args))).toEqual(norm(await shell(oracle, args)));
  });
});
