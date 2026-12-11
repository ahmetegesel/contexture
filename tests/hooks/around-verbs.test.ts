import { mkdirSync, readFileSync, renameSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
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
  let paged: { snap: string; bootstrap: number };
  let tasked: string;
  beforeAll(async () => {
    plain = await seeded('hooks-seed');
    // a unit whose journal passes the page budget, so load-end has a last page to fire on
    paged = await seeded('hooks-seed-paged', async (sb) => {
      // a journal passing the load page budget, so load-end has a last page to fire on: six
      // records of 600 words each total about 58,000 characters against the 40,960-byte budget.
      // The chunks keep every --what far under the Windows 32,767-character command line; the
      // one-argument seed this replaced passed about 62,000 characters and failed the Windows
      // rows with spawn ENAMETOOLONG before the suite ran.
      for (let chunk = 1; chunk <= 6; chunk += 1) {
        const what = Array.from({ length: 600 }, (_, i) => `paged-${chunk}-word-${i} `).join('');
        const args = ['record', 'zz-unit', `--what=${what}`, `--slug=2026-09-27-paged-${chunk}`];
        // CreateProcess caps the whole command line; 4,096 of headroom covers the binary path
        // and the quoting. Red on the one-argument seed, so a future widening cannot slip back.
        expect([CTX, 'unit', ...args].join(' ').length).toBeLessThan(32_767 - 4_096);
        expect((await unit(sb, ...args)).code).toBe(0);
      }
    });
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
  const copyPaged = (): string => {
    const sb = fresh(paged.snap);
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

  it('HK-S1-b [the-engine-r13, modules-r5]: a block hook at stamp ends rc 1 with no transition line, its ERROR line, and the landing standing', async () => {
    const sb = copy();
    writeModule(sb, 'modules', 'aa-stamp-block', {
      hooks: [hookFile('stamp', 'hooks/10-stamp-block.sh', 'echo "FAIL aa-stamp-block point=$CTX_HOOK_POINT anchor=$CTX_ANCHOR" >> marker.log\nexit 3', true)],
    });
    clearMarker(sb);
    const r = await unit(sb, 'stamp', 'zz-unit');
    expect(r.code).toBe(1);
    expect(r.stdout).not.toContain('transition:');
    expect(r.stderr).toContain('hook blocked the point at stamp: aa-stamp-block: hooks/10-stamp-block.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: stamp point failed (block hook)');
    // the hook was told the landed anchor and the block ran before the later stamp hooks
    expect(marker(sb)).toEqual(['FAIL aa-stamp-block point=stamp anchor=A2']);
    const state = await unit(sb, 'load', 'zz-unit');
    expect(state.code).toBe(0);
    expect(state.stdout).toContain('current_anchor: A2');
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
    const sb = copyPaged();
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
    const sb = copyPaged();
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

  it('HK-S12 [the-engine-r13, modules-r5]: a failing block hook at load-post fails the load rc 1 with the banner printed and no map or body', async () => {
    const sb = copy();
    writeModule(sb, 'modules', 'aa-block-post', {
      hooks: [hookFile('load-post', 'hooks/90-load-post-fail.sh', 'echo "FAIL aa-load-post-block point=$CTX_HOOK_POINT" >> marker.log\nexit 3', true)],
    });
    clearMarker(sb);
    const r = await unit(sb, 'load', 'zz-unit');
    expect(r.code).toBe(1);
    // the banner between the pre and post points is out; the map, the page header, and the body
    // after the blocked point are not, today's order for a block hook
    expect(r.stdout).toContain('LOAD COMPLETE');
    expect(r.stdout).not.toContain('unit-load zz-unit:');
    expect(r.stdout).not.toContain('[load zz-unit |');
    expect(r.stdout).not.toMatch(/^  state: lines /m);
    expect(r.stdout).not.toContain('status: ACTIVE');
    expect(r.stdout).not.toContain('load complete: pages');
    expect(r.stderr).toContain('hook blocked the point at load-post: aa-block-post: hooks/90-load-post-fail.sh (rc=3)');
    expect(r.stderr).toContain('ERROR: load-post point failed (block hook)');
    expect(marker(sb).filter((l) => l.includes('point=load-post'))).toEqual(['FAIL aa-load-post-block point=load-post']);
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

  it('HK-S6 [modules-r5, the-engine-r13]: a block hook at task-landing ends each landing verb rc 1 with its answer printed, and the write stands', async () => {
    const block = { hooks: [hookFile('task-landing', 'hooks/10-stop.sh', 'echo BLOCK >> marker.log\nexit 3', true)] };
    const acts: [string, string[], string][] = [
      ['add', ['task', 'add', 'zz-unit', 'hk-block-add', '--objective=blocked add'], 'task added: hk-block-add (TODO)'],
      ['start', ['task', 'start', 'zz-unit', 'fix-1'], 'task started: fix-1 (IN_PROGRESS)'],
      ['complete', ['task', 'complete', 'zz-unit', 'fix-1', '--evidence=blocked complete'], 'task completed: fix-1 (DONE)'],
      ['reopen', ['task', 'reopen', 'zz-unit', 'fix-1'], 'task reopened: fix-1 (TODO)'],
      ['drop', ['task', 'drop', 'zz-unit', 'fix-1', '--reason=blocked drop'], 'task dropped: fix-1'],
    ];
    for (const [act, args, line] of acts) {
      const sb = copy(tasked);
      // reopen moves from IN_PROGRESS or DONE, so the task takes the start first, unhooked
      if (act === 'reopen') expect((await unit(sb, 'task', 'start', 'zz-unit', 'fix-1')).code).toBe(0);
      writeModule(sb, 'modules', 'zz-block-task', block);
      clearMarker(sb);
      const r = await unit(sb, ...args);
      expect([r.code, r.stdout], act).toEqual([1, expect.stringContaining(line)]);
      expect(marker(sb)).toContain('BLOCK');
      expect(r.stderr).toContain('hook blocked the point at task-landing');
      expect(r.stderr).toContain('ERROR: task-landing point failed (block hook)');
      // the record already landed: the write stands after the blocked hook
      if (act === 'drop') {
        expect((await unit(sb, 'task', 'list', 'zz-unit', '--status=all')).stdout, act).not.toContain('fix-1');
        expect((await unit(sb, 'board', 'zz-unit')).stdout, act).toContain('backlog/fix-1: DROPPED (blocked drop)');
      } else {
        expect((await unit(sb, 'task', 'show', 'zz-unit', args[3])).code, act).toBe(0);
      }
    }
  });

  it('HK-S6 [the-engine-r13]: a blocked task-landing hook drops the notice the landing would relay', async () => {
    const sb = copy(tasked);
    writeModule(sb, 'modules', 'zz-block-task', { hooks: [hookFile('task-landing', 'hooks/10-stop.sh', 'exit 3', true)] });
    // the unit read from the deprecated root would relay its warning after the answer, and a
    // blocked hook keeps today's rule: the ERROR line, rc 1, and the notice not relayed
    mkdirSync(join(sb, FALLBACK_ROOT), { recursive: true });
    renameSync(join(sb, RECORD_ROOT, 'zz-unit'), join(sb, FALLBACK_ROOT, 'zz-unit'));
    const r = await unit(sb, 'task', 'start', 'zz-unit', 'fix-1');
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('task started: fix-1 (IN_PROGRESS)');
    expect(r.stderr).toContain('ERROR: task-landing point failed (block hook)');
    expect(r.stderr).not.toContain('WARNING: the record was read from its deprecated root');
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

  it('HK-S7-b [the-engine-r12, the-record-r21]: close prints its CLOSED line before the close hooks\' stdout', async () => {
    const sb = copy();
    writeModule(sb, 'modules', 'zz-close-print', {
      hooks: [hookFile('close', 'hooks/50-close-print.sh', 'echo "HOOK close point=close"')],
    });
    const r = await unit(sb, 'close', 'zz-unit');
    expect(r.code).toBe(0);
    const out = r.stdout.split('\n');
    const line = out.indexOf('CLOSED: zz-unit');
    const hook = out.indexOf('HOOK close point=close');
    expect(line).toBeGreaterThanOrEqual(0);
    expect(hook).toBeGreaterThan(line);
  });

  it('HK-S7-c [the-engine-r13, the-record-r21]: a block hook at close keeps the CLOSED line and ends rc 1 with its ERROR line', async () => {
    const sb = copy();
    writeModule(sb, 'modules', 'zz-close-block', {
      hooks: [hookFile('close', 'hooks/90-close-block.sh', 'echo "FAIL close block" >> marker.log\nexit 3', true)],
    });
    const r = await unit(sb, 'close', 'zz-unit');
    expect(r.code).toBe(1);
    expect(r.stdout).toMatch(/^CLOSED: zz-unit$/m);
    expect(r.stderr).toContain('ERROR: close point failed (block hook)');
    expect(marker(sb)).toContain('FAIL close block');
  });

  it('HK-S8 [the-engine-r13]: a failing block hook at load-pre stops the point rc 1: no banner, no later hook', async () => {
    const sb = copy();
    const r = await exec(CTX, ['unit', 'load', 'zz-unit'], { cwd: sb, ...FAIL });
    expect(r.code).toBe(1);
    expect(r.stdout).not.toContain('LOAD COMPLETE');
    expect(r.stderr).toContain('hook blocked the point at load-pre: zb-block-test: hooks/10-fail.sh (rc=3)');
    expect(marker(sb)).toEqual(['FAIL zb-block-fail point=load-pre']);
  });

  it('HK-S11 [modules-r5, the-engine-r12]: a task-landing hook that reads the record at its telling sees the landed write', async () => {
    const sb = copy(tasked);
    const read = '"$CTX_BIN" unit task show "$CTX_UNIT" "$CTX_SLUGS" | grep STATUS: >> "$CTX_ROOT/hook-reads.log"';
    writeModule(sb, 'modules', 'zz-hook-read', { hooks: [hookFile('task-landing', 'hooks/10-read.sh', read)] });
    const r = await unit(sb, 'task', 'start', 'zz-unit', 'fix-1');
    expect(r.code).toBe(0);
    // the hook read the record while it was told, and the write it was told about had landed
    expect(readFileSync(join(sb, 'hook-reads.log'), 'utf8')).toBe('  STATUS: IN_PROGRESS\n');
  });
});
