import { mkdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { fileKey } from '../support/keys';
import { NATIVE_BINARY } from '../support/native';
import { scriptText, verb, writeModule } from '../support/modules';
import { run } from '../support/unit';
import { engineSandbox } from './fixture';

const vars = (out: string): Record<string, string> =>
  Object.fromEntries(out.trim().split('\n').map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]));

describe.concurrent('dispatch', () => {
  let sb: string;
  let real: string;
  let realKey: string;
  beforeAll(() => {
    sb = engineSandbox('dispatch');
    real = realpathSync(sb);
    realKey = fileKey(real);
    writeModule(sb, 'modules', 'io', {
      manifest: '# summary: the stream and exit code fixture\n',
      verbs: [verb('pipe', 'echo stdin, write stderr, exit with the first argument', 'cat\necho "to stderr" >&2\nexit "$1"')],
    });
    const tag = 'printf "%s|%s|%s\\n" "${CTX_MODULE-unset}" "${CTX_SCRATCH_ROOT-unset}" "$*"';
    writeModule(sb, 'modules', 'tagged', {
      manifest: '# summary: the module tag fixture\n',
      verbs: [verb('tag', 'print the tag', tag), verb('diagnose', 'diagnose the tag', tag), verb('plain', 'a verb with no shebang line', 'echo "plain $*"')],
    });
    writeModule(sb, 'extensions', 'tagext', { manifest: '# summary: an extension tag fixture\n', verbs: [verb('tag', 'print the tag', tag)] });
  });

  it('CT-D3 [the-engine-r5]: an unknown top name refuses rc 1 naming the command, with no help', async () => {
    const r = await run(sb, ['nosuch']);
    expect(r.code).toBe(1);
    expect(r.stderr).toMatch(/^ctx: unknown command: nosuch\n$/m);
    expect(r.stderr).not.toContain('ctx good');
    expect(r.stdout).toBe('');
  });

  it('CT-A2 [the-engine-r5]: an unknown verb refuses rc 1 naming the verb, the module table on stderr', async () => {
    const r = await run(sb, ['good', 'nosuch']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('unknown verb: nosuch');
    expect(r.stderr).toContain('ctx good: a good fixture module');
    expect(r.stdout).toBe('');
  });

  it('CT-X [the-engine-r6]: argv passes through, quoted words intact', async () => {
    expect((await run(sb, ['good', 'hi', 'ada'])).stdout).toBe('hi ada\n');
    expect(vars((await run(sb, ['good', 'env', 'a b', 'c'])).stdout).argv).toBe('a b c');
  });

  it('CT-X, N2 [the-engine-r6]: the verb runs at the workspace root with CTX_ROOT, CTX_MODULE_DIR, CTX_BIN, CTX_SCRATCH_ROOT, and LC_ALL=C exported', async () => {
    const v = vars((await run(sb, ['good', 'env'])).stdout);
    expect(fileKey(v.pwd!)).toBe(realKey);
    expect(fileKey(v.CTX_ROOT!)).toBe(realKey);
    expect(fileKey(v.CTX_MODULE_DIR!)).toBe(`${realKey}/.contexture/modules/good`);
    expect(fileKey(v.CTX_BIN!)).toBe(fileKey(realpathSync(NATIVE_BINARY)));
    expect(v.LC_ALL).toBe('C');
    const scratch = fileKey(v.CTX_SCRATCH_ROOT!);
    const head = `${realKey}/.contexture/tmp/verb.`;
    expect(scratch.startsWith(head)).toBe(true);
    expect(scratch.slice(head.length)).toMatch(/^[0-9]+\.[0-9]+$/);
  });

  it('N2 [the-engine-r6, the-engine-r20]: each dispatch names a scratch root of its own pid', async () => {
    const a = vars((await run(sb, ['good', 'env'])).stdout).CTX_SCRATCH_ROOT!;
    const b = vars((await run(sb, ['good', 'env'])).stdout).CTX_SCRATCH_ROOT!;
    expect(a.split('.').at(-2)).not.toBe(b.split('.').at(-2));
  });

  it('CT-X [the-engine-r6]: a dispatch from a nested folder chdirs to the workspace root', async () => {
    const nested = join(sb, 'nested/deeper');
    mkdirSync(nested, { recursive: true });
    expect((await exec(CTX, ['good', 'hi'], { cwd: nested })).stdout).toBe('hi world\n');
    expect(fileKey(vars((await exec(CTX, ['good', 'env'], { cwd: nested })).stdout).pwd!)).toBe(realKey);
  });

  it('[the-engine-r6]: stdin, stderr, and the verb exit code pass through', async () => {
    const r = await run(sb, ['io', 'pipe', '7'], { input: 'piped line\n' });
    expect(r.code).toBe(7);
    expect(r.stdout).toBe('piped line\n');
    expect(r.stderr.endsWith('\nto stderr\n')).toBe(true);
    expect((await run(sb, ['io', 'pipe', '0'])).code).toBe(0);
  });

  it('CT-X [the-engine-r2]: a reserved module name is not dispatchable', async () => {
    const r = await run(sb, ['load']);
    expect(r.code).toBe(1);
    expect(r.stdout).not.toContain('shadow');
  });

  it('CT-XR2 [the-engine-r1, the-engine-r6]: an extension module dispatches with CTX_MODULE_DIR in the extension root and renders its own help', async () => {
    const r = await run(sb, ['aaaext', 'hi']);
    expect(fileKey(r.stdout)).toBe(`ext hi\nmodule-dir=${realKey}/.contexture/extensions/modules/aaaext\n`);
    expect((await run(sb, ['aaaext', 'help'])).stdout).toContain('say hi from the extension root');
    expect((await run(sb, ['help', '--all'])).stdout).toContain('module aaaext:');
  });

  it('[the-engine-r6]: the verb gets its module\'s installed name as CTX_MODULE, overwriting a caller\'s tag, in both roots and under --diagnose, which names no scratch root', async () => {
    const caller = { CTX_MODULE: 'liar', CTX_SCRATCH_ROOT: '/inherited' };
    const tagged = fileKey((await run(sb, ['tagged', 'tag', 'a b'], { env: caller })).stdout);
    const head = `tagged|${realKey}/.contexture/tmp/verb.`;
    expect(tagged.startsWith(head)).toBe(true);
    expect(tagged.slice(head.length)).toMatch(/^[0-9]+\.[0-9]+\|a b\n$/);
    expect((await run(sb, ['tagext', 'tag'], { env: caller })).stdout).toMatch(/^tagext\|.*\/verb\.[0-9]+\.[0-9]+\|\n$/);
    expect((await run(sb, ['tagged', '--diagnose', 'x'], { env: caller })).stdout).toBe('tagged|/inherited|x\n');
  });

  // a parity guard: the C library's execvp reads such a script by the system shell, as the shell engine's exec did
  it('[the-engine-r6]: a verb script of no executable format runs by sh, as a shell\'s exec ran it', async () => {
    const r = await run(sb, ['tagged', 'plain', 'x', 'y']);
    expect([r.code, r.stdout]).toEqual([0, 'plain x y\n']);
  });

  it('CT-XR2 [the-engine-r1]: the workspace module wins a name the extension root also holds', async () => {
    expect((await run(sb, ['good', 'hi'])).stdout).toBe('hi world\n');
  });
});
