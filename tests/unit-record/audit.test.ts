import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { engineCall } from '../support/engine';
import { appendArtifact, artifactPath, ok } from '../support/record';
import { fresh, seedSteps } from '../support/snapshot';
import { answerLine, payload } from '../support/wire';
import { at } from './chain';

const AUD = 'aud-unit';

// The audit plant matrix moved to the record crate's tests/audit.rs. These two cases stay
// outside because they prove the command's exit tier and the repair through ctx.
const DANGLING = '\n@entry 2026-09-19-plant-dangling\n  ANCHOR: A2\n  WHAT: "planted dangling closer"\n  THREAD: none\n  CLOSES: 2026-01-01-nonexistent (done: nothing)\n';

const audited = seedSteps('audit', [
  { name: 'empty', build: async () => undefined },
  { name: 'unit', build: async (sb) => void (await ok(sb, 'session.create', [AUD], payload().kv('objective', 'audit matrix unit').kv('attention', 'audit matrix'))) },
]);

describe.concurrent('the record audit', () => {
  it('RA-0: the engine audits the clean unit clean, rc 0', async () => {
    const sb = fresh(await audited('unit'));
    const clean = answerLine(await engineCall(sb, 'session.audit', [AUD]), 'session.audit');
    expect(clean).toBe(`{"unit":"${AUD}","clean":true,"findings":[],"open_threads":[]}`);
  });

  it('RA-0 [the-record-p1] through ctx: the audit verb exits 0 with the thread tail, 1 with the named line on a planted defect, 0 again after the repair', async () => {
    const sb = await at('empty');
    expect((await ctx(sb, 'unit', 'bootstrap', AUD, 'audit matrix unit')).code).toBe(0);
    const clean = await ctx(sb, 'unit', 'audit', AUD);
    expect([clean.code, clean.stdout.includes('open threads:')]).toEqual([0, true]);
    const journal = artifactPath(sb, AUD, 'journal');
    const kept = readFileSync(journal);
    appendArtifact(sb, AUD, 'journal', DANGLING);
    const lines = readFileSync(journal, 'utf8').split('\n');
    const at7 = lines.indexOf('  CLOSES: 2026-01-01-nonexistent (done: nothing)') + 1;
    const planted = await ctx(sb, 'unit', 'audit', AUD);
    expect([planted.code, `${planted.stdout}${planted.stderr}`.includes(`DANGLING CLOSER at line ${at7}: 2026-01-01-nonexistent`)]).toEqual([1, true]);
    writeFileSync(journal, kept);
    expect((await ctx(sb, 'unit', 'audit', AUD)).code).toBe(0);
  });
});
