import { mkdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { engineSandbox } from '../engine/fixture';
import { exec } from '../support/exec';
import { hookFile, scriptText, writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run } from '../support/unit';
import { ctxLine, hookSandbox, marker } from './fixture';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const record = (label: string) => `echo "${label} point=$CTX_HOOK_POINT x=\${X:-none} pwd=$PWD" >> marker.log`;

describe.concurrent('the hook runner, called directly through ctx _hooks', () => {
  it('CT-XR3 [the-engine-r12]: the workspace module hooks run before the extension module hooks, whatever the names', async () => {
    const sb = engineSandbox('hooks-roots');
    const r = await run(sb, ['_hooks', 'load-pre']);
    expect(r.code).toBe(0);
    expect(marker(sb)).toEqual(['HOOK hookonly', 'HOOK ext']);
  });

  it('[the-engine-r12, modules-r5]: hooks run in module-name then manifest-line order with the point and the context exported, at the workspace root', async () => {
    const sb = stage('posix', 'hooks-order');
    writeModule(sb, 'modules', 'mb', { hooks: [hookFile('load-pre', 'hooks/10-c.sh', record('mb-c'))] });
    writeModule(sb, 'modules', 'ma', {
      hooks: [hookFile('load-pre', 'hooks/20-b.sh', record('ma-b')), hookFile('load-pre', 'hooks/10-a.sh', record('ma-a')), hookFile('load-post', 'hooks/30-other.sh', record('ma-other'))],
    });
    put(join(sb, '.contexture/modules/ma/hooks/40-plain.sh'), scriptText(record('ma-plain')), 0o644);
    put(join(sb, '.contexture/modules/ma/hooks/.hidden.sh'), scriptText(record('ma-hidden')), 0o755);
    put(join(sb, '.contexture/modules/ma/hooks/50-undeclared.sh'), `#!/bin/sh\n${record('ma-undeclared')}\n`, 0o755);
    const nested = join(sb, 'deep/er');
    mkdirSync(nested, { recursive: true });
    const r = await exec(CTX, ['_hooks', 'load-pre', 'X', 'val'], { cwd: nested });
    expect(r.code).toBe(0);
    const root = realpathSync(sb);
    expect(marker(sb)).toEqual(['ma-b', 'ma-a', 'mb-c'].map((l) => `${l} point=load-pre x=val pwd=${root}`));
  });

  it('[the-engine-r12, modules-r5]: a hook file with no manifest line never runs, and a manifest line runs its script whatever the file name says', async () => {
    const sb = stage('posix', 'hooks-lines');
    writeModule(sb, 'modules', 'ma', {
      hooks: [hookFile('load-pre', 'hooks/20-first.sh', record('ma-first')), hookFile('load-pre', 'hooks/10-second.sh', record('ma-second'))],
      files: { 'hooks/30-undeclared.sh': scriptText(record('ma-undeclared')) },
    });
    const r = await run(sb, ['_hooks', 'load-pre']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    const root = realpathSync(sb);
    expect(marker(sb)).toEqual([`ma-first point=load-pre x=none pwd=${root}`, `ma-second point=load-pre x=none pwd=${root}`]);
  });
  it('[the-engine-r12]: a point no hook declares runs nothing, silent rc 0', async () => {
    const sb = hookSandbox('hooks-zero');
    const r = await run(sb, ['_hooks', 'no-such-point', 'CTX_UNIT', 'u']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
    expect(marker(sb)).toEqual([]);
  });

  it('[the-engine-r12]: an empty point runs nothing, a hooks folder of undeclared files and a manifest line for another point included, silent rc 0', async () => {
    const sb = stage('posix', 'hooks-empty-point');
    writeModule(sb, 'modules', 'ma', {
      hooks: [hookFile('load-pre', 'hooks/30-pt.sh', record('ma-pt'))],
      files: {
        'hooks/10-helper.sh': `#!/bin/sh\n${record('ma-helper')}\n`,
        'hooks/20-blank.sh': scriptText(record('ma-blank')),
      },
    });
    const r = await run(sb, ['_hooks', '']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
    expect(marker(sb)).toEqual([]);
  });

  it('HK-S2 [the-engine-r13]: a failing default-mode hook at scope-in-hand warns and the remaining hooks still run, the point rc 0', async () => {
    const sb = hookSandbox('hooks-warn');
    const r = await run(sb, ['_hooks', 'scope-in-hand', 'CTX_UNIT', 'zz-unit', 'CTX_SCOPE', 's1'], { env: { FORCE_FAIL: '1' } });
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('hook failed at scope-in-hand: zc-warn-test: hooks/10-stamp-fail.sh (rc=3); continuing');
    expect(marker(sb)).toEqual([
      ctxLine('az-in-hand-a', 'scope-in-hand', { scope: 's1' }),
      ctxLine('az-in-hand-b', 'scope-in-hand', { scope: 's1' }),
      'FAIL zc-warn-fail point=scope-in-hand',
      ctxLine('zc-after', 'scope-in-hand', { scope: 's1' }),
      ctxLine('zz-in-hand', 'scope-in-hand', { scope: 's1' }),
    ]);
  });

  it('HK-S8 [the-engine-r13]: a failing block-mode hook stops the point rc 1, no later hook runs', async () => {
    const sb = hookSandbox('hooks-block');
    const r = await run(sb, ['_hooks', 'load-pre', 'CTX_UNIT', 'zz-unit'], { env: { FORCE_FAIL: '1' } });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('hook blocked the point at load-pre: zb-block-test: hooks/10-fail.sh (rc=3)');
    expect(marker(sb)).toEqual(['FAIL zb-block-fail point=load-pre']);
  });

  it('HK-S8 [the-engine-r13]: null check: without FORCE_FAIL the block hook passes and every load-pre hook runs', async () => {
    const sb = hookSandbox('hooks-block-null');
    expect((await run(sb, ['_hooks', 'load-pre', 'CTX_UNIT', 'zz-unit'])).code).toBe(0);
    expect(marker(sb)).toHaveLength(4);
  });

  it.for([
    [[], '_hooks: missing point'],
    [['load-pre', 'NAME'], '_hooks: context name without value: NAME'],
    [['load-pre', '1BAD', 'v'], '_hooks: malformed context name: 1BAD'],
    [['load-pre', 'BAD-NAME', 'v'], '_hooks: malformed context name: BAD-NAME'],
    [['load-pre', 'GOOD', 'v', 'LAST'], '_hooks: context name without value: LAST'],
  ] as const)('N13 [the-engine-r12]: ctx _hooks %j refuses rc 1 naming the defect, before any hook runs', async ([args, message]) => {
    const sb = stage('posix', 'hooks-args');
    writeModule(sb, 'modules', 'ma', { hooks: [hookFile('load-pre', 'hooks/10-a.sh', record('ma-a'))] });
    const r = await run(sb, ['_hooks', ...args]);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe(`ctx: ${message}\n`);
    expect(marker(sb)).toEqual([]);
  });

  it('N13 [the-engine-r12]: null check: well-formed context names run the hook rc 0', async () => {
    const sb = stage('posix', 'hooks-args-ok');
    writeModule(sb, 'modules', 'ma', { hooks: [hookFile('load-pre', 'hooks/10-a.sh', record('ma-a'))] });
    expect((await run(sb, ['_hooks', 'load-pre', '_GOOD1', 'v', 'X', 'y'])).code).toBe(0);
    expect(marker(sb)).toEqual([`ma-a point=load-pre x=y pwd=${realpathSync(sb)}`]);
  });
});
