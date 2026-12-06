import { createHash } from 'node:crypto';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { hookFile, writeModule } from '../support/modules';
import { fresh } from '../support/snapshot';
import { unit } from '../support/unit';
import { clearMarker, ctxLine, hookSandbox, marker } from './fixture';
import { CTX } from '../support/ctx';

const FAIL = { env: { FORCE_FAIL: '1' } };

async function seeded(label: string, build: (sb: string) => Promise<void> = async () => undefined): Promise<{ snap: string; bootstrap: number }> {
  const snap = hookSandbox(label);
  const r = await unit(snap, 'bootstrap', 'zz-unit', 'hooks fixture unit');
  await build(snap);
  return { snap, bootstrap: r.code };
}

describe.concurrent('the hook points around the unit verbs', () => {
  let plain: { snap: string; bootstrap: number };
  let tasked: string;
  beforeAll(async () => {
    plain = await seeded('hooks-seed');
    tasked = (
      await seeded('hooks-seed-task', async (sb) => {
        await unit(sb, 'task', 'add', 'zz-unit', 'fix-1', '--objective=fixture task', '--desc=fixture body', '--criteria=fixture criterion', '--details=fixture detail');
      })
    ).snap;
  });
  const copy = (snap = plain.snap): string => {
    const sb = fresh(snap);
    clearMarker(sb);
    return sb;
  };

  it('HK-S0: the seed unit bootstraps rc 0', () => {
    expect(plain.bootstrap).toBe(0);
  });

  it('HK-S1 [the-engine-r12, modules-r5]: stamp runs its five hooks in module then file order with CTX_ANCHOR the new anchor, the hook stdout before the transition line', async () => {
    const sb = copy();
    const r = await unit(sb, 'stamp', 'zz-unit');
    expect(r.code).toBe(0);
    expect(marker(sb)).toEqual([
      ctxLine('az-stamp-a', 'stamp', { anchor: 'A2' }),
      ctxLine('az-stamp-b', 'stamp', { anchor: 'A2' }),
      'zc-warn-fail point=stamp',
      ctxLine('zc-after', 'stamp', { anchor: 'A2' }),
      ctxLine('zz-stamp', 'stamp', { anchor: 'A2' }),
    ]);
    const out = r.stdout.trimEnd().split('\n');
    expect(out[0]).toBe(`HOOK ${ctxLine('az-stamp-a', 'stamp', { anchor: 'A2' })}`);
    expect(out.at(-1)).toBe('transition: A1 -> A2');
  });

  it('HK-S2 [the-engine-r13]: at stamp a failing hook warns and the rest still run, the verb rc 0', async () => {
    const sb = copy();
    const r = await exec(CTX, ['unit', 'stamp', 'zz-unit'], { cwd: sb, ...FAIL });
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('hook failed at stamp: zc-warn-test: hooks/10-stamp-fail.sh (rc=3); continuing');
    const lines = marker(sb);
    expect(lines).toHaveLength(5);
    expect(lines[2]).toBe('FAIL zc-warn-fail point=stamp');
    expect(lines[3]).toBe(ctxLine('zc-after', 'stamp', { anchor: 'A2' }));
    expect(lines[4]).toBe(ctxLine('zz-stamp', 'stamp', { anchor: 'A2' }));
  });

  it('HK-S3 [modules-r5]: load fires load-pre before the LOAD banner and load-post after it, with the main form and page 1', async () => {
    const sb = copy();
    const r = await unit(sb, 'load', 'zz-unit');
    expect(r.code).toBe(0);
    const out = r.stdout.split('\n');
    expect(out[0]).toBe(`HOOK ${ctxLine('zb-second', 'load-pre', { form: 'main', page: '1' })}`);
    const banner = out.findIndex((l) => /^LOAD (COMPLETE|INCOMPLETE)/.test(l));
    const pre = out.findIndex((l) => l.startsWith('HOOK zz-load-pre'));
    const post = out.findIndex((l) => l.startsWith('HOOK az-load-post'));
    expect(pre).toBeGreaterThanOrEqual(0);
    expect(pre).toBeLessThan(banner);
    expect(banner).toBeLessThan(post);
    expect(marker(sb).filter((l) => l.includes('point=load-pre'))).toHaveLength(4);
    const posts = marker(sb).filter((l) => l.includes('point=load-post'));
    expect(posts).toEqual([ctxLine('az-load-post', 'load-post', { form: 'main', page: '1' }), ctxLine('zz-load-post', 'load-post', { form: 'main', page: '1' })]);
  });

  it('HK-S9 [modules-r5]: load-end fires once, on the last page, after the page body and the load-complete line, never on page 1, while load-pre and load-post fire on both pages', async () => {
    const sb = copy();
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

  it('HK-S10 [the-engine-r13, modules-r5]: a failing block hook at load-end fails the load rc 1 with the record already printed', async () => {
    const sb = copy();
    const first = await unit(sb, 'load', 'zz-unit', '1');
    const pages = Number(/^\[load zz-unit \| [^|]* \| page 1\/(\d+) \| /m.exec(first.stdout)?.[1] ?? 0);
    expect(pages).toBeGreaterThan(1);
    clearMarker(sb);
    writeModule(sb, 'modules', 'aa-block-end', { hooks: [hookFile('load-end', 'hooks/90-load-end-fail.sh', 'echo "FAIL aa-load-end-block point=$CTX_HOOK_POINT" >> marker.log\nexit 3', true)] });
    const r = await unit(sb, 'load', 'zz-unit', String(pages));
    expect(r.code).toBe(1);
    expect(r.stdout).toContain(`load complete: pages ${pages}/${pages}`);
    expect(r.stdout).toContain('[load zz-unit | journal |');
    expect(r.stderr).toContain('hook blocked the point at load-end: aa-block-end: hooks/90-load-end-fail.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: load-end point failed (block hook)');
    expect(marker(sb).filter((l) => l.includes('point=load-end'))).toEqual(['FAIL aa-load-end-block point=load-end']);
  });

  it('HK-S4 [modules-r5]: load refs fires neither load point', async () => {
    const sb = copy();
    const r = await unit(sb, 'load', 'refs', 'zz-unit');
    expect(r.code).toBe(0);
    expect(marker(sb)).toEqual([]);
    expect(r.stdout).not.toMatch(/^HOOK /m);
  });

  it('HK-S5 [modules-r5]: refresh runs the board and the audit, then exactly the refresh hooks, their stdout through the verb', async () => {
    const sb = copy();
    const r = await unit(sb, 'refresh', 'zz-unit');
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('anchor');
    expect(r.stdout).toMatch(/^HOOK az-refresh point=refresh/m);
    expect(marker(sb)).toEqual([ctxLine('az-refresh', 'refresh'), ctxLine('zz-refresh', 'refresh')]);
  });

  it('HK-S5b [the-engine-r13]: a failing block hook at refresh fails the verb rc 1 though the audit was clean', async () => {
    const sb = copy();
    const r = await exec(CTX, ['unit', 'refresh', 'zz-unit'], { cwd: sb, ...FAIL });
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('hook blocked the point at refresh: zzz-block-refresh: hooks/10-fail.sh (rc=3)');
    const lines = marker(sb);
    expect(lines).toHaveLength(3);
    expect(lines[2]).toBe('FAIL zzz-refresh-block-fail point=refresh');
  });

  it('HK-S6 [modules-r5]: task add fires task-landing with the act and the slug, module order', async () => {
    const sb = copy();
    expect((await unit(sb, 'task', 'add', 'zz-unit', 'fix-2', '--objective=o', '--desc=d', '--criteria=c', '--details=i')).code).toBe(0);
    expect(marker(sb)).toEqual([ctxLine('az-task', 'task-landing', { act: 'add', slugs: 'fix-2' }), ctxLine('zz-task', 'task-landing', { act: 'add', slugs: 'fix-2' })]);
  });

  it('HK-S6 [modules-r5]: start, complete, reopen, and drop each fire task-landing with their act', async () => {
    const sb = copy(tasked);
    const acts: [string, string[]][] = [
      ['start', ['task', 'start', 'zz-unit', 'fix-1']],
      ['complete', ['task', 'complete', 'zz-unit', 'fix-1', '--evidence=fixture evidence']],
      ['reopen', ['task', 'reopen', 'zz-unit', 'fix-1']],
      ['drop', ['task', 'drop', 'zz-unit', 'fix-1', '--reason=fixture drop']],
    ];
    for (const [act, args] of acts) {
      clearMarker(sb);
      expect((await unit(sb, ...args)).code).toBe(0);
      expect(marker(sb)[0]).toBe(ctxLine('az-task', 'task-landing', { act, slugs: 'fix-1' }));
    }
  });

  it('HK-S6 [modules-r5, the-engine-r2]: the retired next refuses rc 1 naming list, and fires no hook', async () => {
    const sb = copy(tasked);
    const r = await unit(sb, 'next', 'zz-unit', 'fix-1 is next');
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('ctx unit next retired: use list');
    expect(marker(sb)).toEqual([]);
  });

  it('HK-S6 [modules-r5]: refs, task update, and a refused task write fire no task-landing', async () => {
    const sb = copy(tasked);
    expect((await unit(sb, 'refs', 'zz-unit')).code).toBe(0);
    expect((await unit(sb, 'task', 'update', 'zz-unit', 'fix-1', '--objective=fixture task amended')).code).toBe(0);
    expect((await unit(sb, 'task', 'start', 'zz-unit', 'no-such-task')).code).not.toBe(0);
    expect(marker(sb)).toEqual([]);
  });

  it('HK-S7 [modules-r5, the-record-r21]: close fires the close hooks only, never the refresh hooks, and prints CLOSED', async () => {
    const sb = copy();
    const r = await unit(sb, 'close', 'zz-unit');
    expect(r.code).toBe(0);
    expect(r.stdout).toMatch(/^CLOSED: zz-unit$/m);
    expect(marker(sb)).toEqual([ctxLine('az-close', 'close'), ctxLine('zz-close', 'close')]);
  });

  it('HK-S8 [the-engine-r13]: a failing block hook at load-pre stops the point rc 1: no banner, no later hook', async () => {
    const sb = copy();
    const r = await exec(CTX, ['unit', 'load', 'zz-unit'], { cwd: sb, ...FAIL });
    expect(r.code).toBe(1);
    expect(r.stdout).not.toContain('LOAD COMPLETE');
    expect(r.stderr).toContain('hook blocked the point at load-pre: zb-block-test: hooks/10-fail.sh (rc=3)');
    expect(marker(sb)).toEqual(['FAIL zb-block-fail point=load-pre']);
  });

  it('HK-S11 [the-engine-r12, modules-r5]: the whole form fires no load point, carries no marker, and its size and hash cover a hook-free body', async () => {
    const sb = copy();
    const paged = await unit(sb, 'load', 'zz-unit', '1');
    expect(paged.code).toBe(0);
    expect(paged.stdout).toMatch(/^HOOK .*point=load-pre/m);
    clearMarker(sb);
    const blocked = await exec(CTX, ['unit', 'load', 'zz-unit', '1'], { cwd: sb, ...FAIL });
    expect(blocked.code).toBe(1);
    expect(marker(sb)).toContain('FAIL zb-block-fail point=load-pre');
    clearMarker(sb);
    const r = await unit(sb, 'load', 'zz-unit', '--whole');
    expect(r.code).toBe(0);
    expect(r.stdout).not.toMatch(/^HOOK /m);
    expect(marker(sb)).toEqual([]);
    const m = /^unit-load zz-unit whole: (\d+) lines, (\d+) bytes, sha256 ([0-9a-f]{64})\n/.exec(r.stdout)!;
    const body = r.stdout.slice(r.stdout.indexOf('\n\n') + 2);
    expect(Buffer.byteLength(body)).toBe(Number(m[2]));
    expect(createHash('sha256').update(body).digest('hex')).toBe(m[3]);
    expect(body).toContain('board zz-unit:');
  });
});
