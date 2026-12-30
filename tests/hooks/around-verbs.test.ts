import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { hookFile, writeModule } from '../support/modules';
import { plantRhythms, run, unit } from '../support/unit';
import { plantUnitDeclarations } from '../unit-verbs/records-inputs';
import { clearMarker, ctxLine, hookSandbox, marker } from './fixture';

const FAIL = { env: { FORCE_FAIL: '1' } };

const fresh = (label: string): string => {
  const sb = hookSandbox(`rec-hooks-${label}`);
  plantUnitDeclarations(sb);
  return sb;
};

const ok = async (sb: string, ...args: string[]): Promise<string> => {
  const r = await unit(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
};

const beginUnit = (sb: string, unitName = 'zz-unit'): Promise<string> =>
  ok(sb, 'begin', unitName, '--objective=Hooks fixture unit');

const inHand = (unitName: string, scope: string): string[] => [
  ctxLine('az-in-hand-a', 'scope-in-hand', { unit: unitName, scope }),
  ctxLine('az-in-hand-b', 'scope-in-hand', { unit: unitName, scope }),
  'zc-warn-fail point=scope-in-hand',
  ctxLine('zc-after', 'scope-in-hand', { unit: unitName, scope }),
  ctxLine('zz-in-hand', 'scope-in-hand', { unit: unitName, scope }),
];

const laneFlags = [
  '--goal=Write the export CSV',
  '--branch=the workspace checkout on main',
  '--writes=cmd/export_orders.go',
  '--scope=write the export and its test',
  '--report=CHANGED :: what changed',
];

describe.concurrent('the hook points around the record commands', () => {
  it('HK-R1: scope-in-hand fires after a scope begins in hand, in module then manifest order, handing unit and scope', async () => {
    const sb = fresh('begin');
    await beginUnit(sb);
    clearMarker(sb);
    const out = await ok(sb, 'scope', 'begin', 'zz-unit', 's1', '--objective=One');
    expect(out).toContain('begun scope s1, in hand: One');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's1'));
    const lines = out.trimEnd().split('\n');
    expect(lines[0]).toContain('begun scope s1, in hand: One');
    expect(lines.at(-1)).toBe(`HOOK ${ctxLine('zz-in-hand', 'scope-in-hand', { scope: 's1' })}`);
  });

  it('HK-R2: scope-in-hand fires on turn-to, plan add, plan tick, the unticked scope update, and a part begun in a waiting parent, and not on begin for later, park, or an already ticked tick', async () => {
    const sb = fresh('in-hand-ways');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One', '--later', '--part-of=none');
    expect(marker(sb)).toEqual([]);

    clearMarker(sb);
    await ok(sb, 'scope', 'turn-to', 'zz-unit', 's');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's'));

    clearMarker(sb);
    await ok(sb, 'scope', 'park', 'zz-unit', 's');
    expect(marker(sb)).toEqual([]);

    clearMarker(sb);
    await ok(sb, 'plan', 'add', 'zz-unit', 's', '--line=Step one');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's'));

    clearMarker(sb);
    await ok(sb, 'scope', 'park', 'zz-unit', 's');
    expect(marker(sb)).toEqual([]);

    clearMarker(sb);
    await ok(sb, 'plan', 'tick', 'zz-unit', 's', '--line=1');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's'));

    clearMarker(sb);
    await ok(sb, 'scope', 'park', 'zz-unit', 's');
    expect(marker(sb)).toEqual([]);

    clearMarker(sb);
    await ok(sb, 'plan', 'tick', 'zz-unit', 's', '--line=1');
    expect(marker(sb)).toEqual([]);

    clearMarker(sb);
    await ok(sb, 'scope', 'update', 'zz-unit', 's', '--part=plan', '--line=1', '--set=unticked', '--changed=not done yet');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's'));

    await ok(sb, 'scope', 'begin', 'zz-unit', 'p', '--objective=Parent', '--later', '--part-of=none');
    clearMarker(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 'c', '--objective=Child', '--part-of=unit#zz-unit/scope/p');
    expect(marker(sb)).toEqual([...inHand('zz-unit', 'c'), ...inHand('zz-unit', 'p')]);
  });

  it('HK-R3: scope-concluded, scope-dropped, and scope-reopened fire on their acts; a waiting scope concluded fires scope-concluded alone and a reopened scope lands waiting until work lands in it', async () => {
    const sb = fresh('conclude-drop-reopen');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One');
    clearMarker(sb);
    await ok(sb, 'scope', 'conclude', 'zz-unit', 's', '--outcome=Done');
    expect(marker(sb)).toEqual([
      ctxLine('az-scope-concluded', 'scope-concluded', { scope: 's' }),
      ctxLine('zz-scope-concluded', 'scope-concluded', { scope: 's' }),
    ]);

    await ok(sb, 'scope', 'begin', 'zz-unit', 'd', '--objective=Drop me');
    clearMarker(sb);
    await ok(sb, 'scope', 'drop', 'zz-unit', 'd', '--why=not needed');
    expect(marker(sb)).toEqual([
      ctxLine('az-scope-dropped', 'scope-dropped', { scope: 'd' }),
      ctxLine('zz-scope-dropped', 'scope-dropped', { scope: 'd' }),
    ]);

    clearMarker(sb);
    await ok(sb, 'scope', 'reopen', 'zz-unit', 's', '--changed=one more pass');
    expect(marker(sb)).toEqual([ctxLine('zc-reopen', 'scope-reopened', { scope: 's' })]);
    const got = await unit(sb, 'get', 'unit#zz-unit/scope/s', '--json');
    expect([got.code, got.stdout]).toEqual([0, expect.stringContaining('"status":"waiting"')]);
    clearMarker(sb);
    await ok(sb, 'plan', 'add', 'zz-unit', 's', '--line=one more step');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's'));

    await ok(sb, 'scope', 'begin', 'zz-unit', 'w', '--objective=Waiting', '--later', '--part-of=none');
    clearMarker(sb);
    await ok(sb, 'scope', 'conclude', 'zz-unit', 'w', '--outcome=Done');
    expect(marker(sb)).toEqual([
      ctxLine('az-scope-concluded', 'scope-concluded', { scope: 'w' }),
      ctxLine('zz-scope-concluded', 'scope-concluded', { scope: 'w' }),
    ]);
  });

  it('HK-R4: close fires the close hooks after the answer, and a block hook at close keeps the answer and ends rc 1', async () => {
    const sb = fresh('close');
    await beginUnit(sb);
    clearMarker(sb);
    const out = await ok(sb, 'close', 'zz-unit', '--outcome=Done');
    expect(marker(sb)).toEqual([ctxLine('az-close', 'close'), ctxLine('zz-close', 'close')]);
    const lines = out.trimEnd().split('\n');
    expect(lines[0]).toContain('closed unit zz-unit: Done');
    expect(lines.indexOf(`HOOK ${ctxLine('az-close', 'close')}`)).toBeGreaterThan(0);

    const blocked = fresh('close-block');
    await beginUnit(blocked);
    writeModule(blocked, 'modules', 'aa-block-close', {
      hooks: [hookFile('close', 'hooks/90-close-block.sh', 'echo "FAIL close block" >> marker.log\nexit 3', true)],
    });
    clearMarker(blocked);
    const r = await unit(blocked, 'close', 'zz-unit', '--outcome=Blocked done');
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('closed unit zz-unit: Blocked done');
    expect(r.stderr).toContain('hook blocked the point at close: aa-block-close: hooks/90-close-block.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: close point failed (block hook)');
    expect(marker(blocked)).toContain('FAIL close block');
  });

  it('HK-R5: scope-in-hand is a voice and no veto: a failing hook warns, the point goes on, and the verb stays rc 0', async () => {
    const sb = fresh('voice');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One', '--later', '--part-of=none');
    clearMarker(sb);
    const r = await exec(CTX, ['unit', 'scope', 'turn-to', 'zz-unit', 's'], { cwd: sb, ...FAIL });
    expect([r.code, r.stderr]).toEqual([0, expect.stringContaining('hook failed at scope-in-hand: zc-warn-test: hooks/10-stamp-fail.sh (rc=3); continuing')]);
    expect(marker(sb)).toEqual([
      ctxLine('az-in-hand-a', 'scope-in-hand', { scope: 's' }),
      ctxLine('az-in-hand-b', 'scope-in-hand', { scope: 's' }),
      'FAIL zc-warn-fail point=scope-in-hand',
      ctxLine('zc-after', 'scope-in-hand', { scope: 's' }),
      ctxLine('zz-in-hand', 'scope-in-hand', { scope: 's' }),
    ]);
  });

  it('HK-R6: a block hook at scope-concluded keeps the answer and ends rc 1 with its ERROR line, and the write stands', async () => {
    const sb = fresh('concluded-block');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One');
    clearMarker(sb);
    const r = await exec(CTX, ['unit', 'scope', 'conclude', 'zz-unit', 's', '--outcome=Done'], { cwd: sb, ...FAIL });
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('concluded s: Done');
    expect(r.stderr).toContain('hook blocked the point at scope-concluded: zzz-block-refresh: hooks/10-fail.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: scope-concluded point failed (block hook)');
    expect(marker(sb)).toContain('FAIL zzz-block-fail point=scope-concluded');
    const got = await unit(sb, 'get', 'unit#zz-unit/scope/s', '--json');
    expect([got.code, got.stdout]).toEqual([0, expect.stringContaining('"status":"concluded"')]);
  });

  it('HK-R7: a lane report landing and a --rhythm stamp fire no hook, and a delegate from a waiting scope fires scope-in-hand', async () => {
    const sb = fresh('lane-rhythm');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One');
    plantRhythms(sb);
    await ok(sb, 'lane', 'delegate', 'zz-unit', 'w', ...laneFlags);
    clearMarker(sb);
    const report = await run(sb, ['unit', 'lane', 'report', 'zz-unit', 'w'], { input: 'CHANGED :: ok\nLEFT_ON_DISK :: none\n' });
    expect([report.code, report.stderr]).toEqual([0, '']);
    expect(marker(sb)).toEqual([]);

    clearMarker(sb);
    await ok(sb, 'note', 'add', 'zz-unit', '--what=a plain note', '--about=none', '--rhythm=probe 1 OPEN');
    expect(marker(sb)).toEqual([]);

    await ok(sb, 'scope', 'begin', 'zz-unit', 'w2', '--objective=Waiting', '--later', '--part-of=none');
    clearMarker(sb);
    await ok(sb, 'lane', 'delegate', 'zz-unit', 'w3', ...laneFlags, '--part-of=w2');
    expect(marker(sb)).toEqual(inHand('zz-unit', 'w2'));
  });

  it('HK-R8: finding settle in a waiting scope fires scope-in-hand', async () => {
    const sb = fresh('settle');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One', '--later', '--part-of=none');
    clearMarker(sb);
    await ok(sb, 'finding', 'settle', 'zz-unit', 'F1', '--statement=The form posts city', '--reason=checked', '--in=s');
    expect(marker(sb)).toEqual(inHand('zz-unit', 's'));
  });

  it('HK-S3: load fires load-pre before the LOAD banner and load-post after it, with the main form and page 1', async () => {
    const sb = fresh('load');
    await beginUnit(sb);
    clearMarker(sb);
    const r = await unit(sb, 'load', 'zz-unit');
    expect(r.code).toBe(0);
    const out = r.stdout.split('\n');
    expect(out[0]).toBe(`HOOK ${ctxLine('zb-second', 'load-pre', { form: 'main', page: '1' })}`);
    const banner = out.findIndex((l) => /^LOAD (COMPLETE|INCOMPLETE)/.test(l));
    const pre = out.findIndex((l) => l.startsWith('HOOK zb-second'));
    const post = out.findIndex((l) => l.startsWith('HOOK az-load-post'));
    expect(pre).toBeGreaterThanOrEqual(0);
    expect(pre).toBeLessThan(banner);
    expect(banner).toBeLessThan(post);
    expect(marker(sb).filter((l) => l.includes('point=load-pre'))).toHaveLength(4);
    const posts = marker(sb).filter((l) => l.includes('point=load-post'));
    expect(posts).toEqual([
      ctxLine('az-load-post', 'load-post', { form: 'main', page: '1' }),
      ctxLine('zz-load-post', 'load-post', { form: 'main', page: '1' }),
    ]);
  });

  it('HK-S9: load-end fires once, on the last page, after the page body and the load-complete line, never on page 1, while load-pre and load-post fire on both pages', async () => {
    const sb = fresh('paged');
    await beginUnit(sb);
    for (let chunk = 1; chunk <= 6; chunk += 1) {
      const what = Array.from({ length: 600 }, (_, i) => `paged-${chunk}-word-${i} `).join('');
      const args = ['note', 'add', 'zz-unit', `--what=${what}`, '--about=none'];
      expect([CTX, 'unit', ...args].join(' ').length).toBeLessThan(32_767 - 4_096);
      expect((await unit(sb, ...args)).code).toBe(0);
    }
    clearMarker(sb);
    const first = await unit(sb, 'load', 'zz-unit', '1');
    expect(first.code).toBe(0);
    const pages = Number(/^\[load zz-unit \| [^|]* \| page 1\/(\d+) \| /m.exec(first.stdout)?.[1] ?? 0);
    expect(pages).toBeGreaterThan(1);
    expect(first.stdout).not.toMatch(/point=load-end/);
    expect(first.stdout).toMatch(/^keep reading: ctx unit load zz-unit 2 \(/m);
    expect(marker(sb).filter((l) => l.includes('point=load-end'))).toEqual([]);
    expect(marker(sb).filter((l) => l.includes('point=load-pre'))).toHaveLength(4);
    expect(marker(sb).filter((l) => l.includes('point=load-post'))).toHaveLength(2);
    clearMarker(sb);
    const last = await unit(sb, 'load', 'zz-unit', String(pages));
    expect(last.code).toBe(0);
    const end = (label: string): string => ctxLine(label, 'load-end', { form: 'main', page: String(pages) });
    expect(marker(sb).filter((l) => l.includes('point=load-end'))).toEqual([end('az-load-end'), end('zz-load-end')]);
    const out = last.stdout.split('\n');
    const complete = out.findIndex((l) => /^load complete: pages \d+\/\d+$/.test(l));
    const az = out.indexOf(`HOOK ${end('az-load-end')}`);
    const zz = out.indexOf(`HOOK ${end('zz-load-end')}`);
    expect(complete).toBeGreaterThanOrEqual(0);
    expect(az).toBeGreaterThan(complete);
    expect(zz).toBeGreaterThan(az);
    expect(marker(sb).filter((l) => l.includes('point=load-pre'))).toHaveLength(4);
    expect(marker(sb).filter((l) => l.includes('point=load-post'))).toHaveLength(2);
  });

  it('HK-S10: a failing block hook at load-end fails the load rc 1 with the record already printed', async () => {
    const sb = fresh('load-end-block');
    await beginUnit(sb);
    for (let chunk = 1; chunk <= 6; chunk += 1) {
      const what = Array.from({ length: 600 }, (_, i) => `paged-${chunk}-word-${i} `).join('');
      expect((await unit(sb, 'note', 'add', 'zz-unit', `--what=${what}`, '--about=none')).code).toBe(0);
    }
    const first = await unit(sb, 'load', 'zz-unit', '1');
    const pages = Number(/^\[load zz-unit \| [^|]* \| page 1\/(\d+) \| /m.exec(first.stdout)?.[1] ?? 0);
    expect(pages).toBeGreaterThan(1);
    clearMarker(sb);
    writeModule(sb, 'modules', 'aa-block-end', {
      hooks: [hookFile('load-end', 'hooks/90-load-end-fail.sh', 'echo "FAIL aa-load-end-block point=$CTX_HOOK_POINT" >> marker.log\nexit 3', true)],
    });
    const r = await unit(sb, 'load', 'zz-unit', String(pages));
    expect(r.code).toBe(1);
    expect(r.stdout).toContain(`load complete: pages ${pages}/${pages}`);
    expect(r.stdout).toContain('[load zz-unit |');
    expect(r.stderr).toContain('hook blocked the point at load-end: aa-block-end: hooks/90-load-end-fail.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: load-end point failed (block hook)');
    expect(marker(sb).filter((l) => l.includes('point=load-end'))).toEqual(['FAIL aa-load-end-block point=load-end']);
  });

  it('HK-S12: a failing block hook at load-post fails the load rc 1 with the banner printed and no map or body', async () => {
    const sb = fresh('load-post-block');
    await beginUnit(sb);
    clearMarker(sb);
    writeModule(sb, 'modules', 'aa-block-post', {
      hooks: [hookFile('load-post', 'hooks/90-load-post-fail.sh', 'echo "FAIL aa-load-post-block point=$CTX_HOOK_POINT" >> marker.log\nexit 3', true)],
    });
    const r = await unit(sb, 'load', 'zz-unit');
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('LOAD COMPLETE');
    expect(r.stdout).not.toContain('unit-load zz-unit:');
    expect(r.stdout).not.toContain('[load zz-unit |');
    expect(r.stdout).not.toContain('load complete: pages');
    expect(r.stderr).toContain('hook blocked the point at load-post: aa-block-post: hooks/90-load-post-fail.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: load-post point failed (block hook)');
    expect(marker(sb).filter((l) => l.includes('point=load-post'))).toEqual(['FAIL aa-load-post-block point=load-post']);
  });

  it('HK-S4: load refs fires neither load point', async () => {
    const sb = hookSandbox('rec-hooks-load-refs');
    expect((await unit(sb, 'bootstrap', 'zz-unit', 'a unit')).code).toBe(0);
    clearMarker(sb);
    const r = await unit(sb, 'load', 'refs', 'zz-unit');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(marker(sb)).toEqual([]);
    expect(r.stdout).not.toMatch(/^HOOK /m);
  });

  it('HK-S8: a failing block hook at load-pre stops the point rc 1: no banner, no later hook', async () => {
    const sb = fresh('load-pre-block');
    await beginUnit(sb);
    clearMarker(sb);
    const r = await exec(CTX, ['unit', 'load', 'zz-unit'], { cwd: sb, ...FAIL });
    expect(r.code).toBe(1);
    expect(r.stdout).not.toContain('LOAD COMPLETE');
    expect(r.stderr).toContain('hook blocked the point at load-pre: zb-block-test: hooks/10-fail.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: load-pre point failed (block hook)');
    expect(marker(sb)).toEqual(['FAIL zb-block-fail point=load-pre']);
  });

  it('HK-R9: a lane load fires load-pre, load-post, and load-end with the unit and page pairs', async () => {
    const sb = fresh('lane-load');
    await beginUnit(sb);
    await ok(sb, 'scope', 'begin', 'zz-unit', 's', '--objective=One');
    await ok(sb, 'lane', 'delegate', 'zz-unit', 'w', ...laneFlags);
    clearMarker(sb);
    const r = await unit(sb, 'load', 'zz-unit', '--lane=w');
    expect([r.code, r.stderr]).toEqual([0, '']);
    const m = marker(sb);
    expect(m).toContain(ctxLine('zz-load-pre', 'load-pre', { form: 'main', page: '1' }));
    expect(m).toContain(ctxLine('zz-load-post', 'load-post', { form: 'main', page: '1' }));
    expect(m).toContain(ctxLine('zz-load-end', 'load-end', { form: 'main', page: '1' }));
  });
});
