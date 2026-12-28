import { appendFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Run } from '../support/exec';
import { blockClauses, compose, CORE_SRC, count, GOLDEN, layer, layerBytes, layerPath, lineOf, moduleBlock, synth, SYNTH, versionOf } from '../support/laws';
import { fresh, seed } from '../support/snapshot';
import { firstByteDifference } from '../support/tree';

const HEADER = /^# contexture v\d+\.\d+\.\d+: generated law layer; core cksum \d+-\d+; sources \d+-\d+; never edit$/;

describe.concurrent('the base-only composition (unit, lane, and rhythm, no docs)', () => {
  let base: string;
  let first: Run;
  beforeAll(async () => {
    base = await seed(async (sb) => {
      first = await compose(sb);
    }, 'posix', 'laws-base', 'copy');
  });

  it('[modules-r19] composes rc0 and writes a layer byte-equal to the golden', () => {
    expect(first.code).toBe(0);
    const bytes = layerBytes(base);
    expect(bytes).toBeDefined();
    expect(firstByteDifference(bytes!, readFileSync(GOLDEN))).toBe(-1);
  });

  it('[modules-r19] heads the layer with the core version and both checksums, and the golden carries the current core version', () => {
    expect(layer(base).split('\n')[0]).toMatch(HEADER);
    expect(versionOf(readFileSync(GOLDEN, 'utf8'))).toBe(versionOf(readFileSync(CORE_SRC, 'utf8')));
  });

  it('[modules-r19] composes the unit, lane, rhythm, and store preambles alone, with no docs law', () => {
    const g = layer(base);
    expect(g).not.toContain('docs-first');
    expect(count(g, /^@module docs$/)).toBe(0);
    expect(count(g, /^@module /)).toBe(4);
    expect(count(g, /^@module unit$/)).toBe(1);
    expect(count(g, /^ {2}help: ctx unit help$/)).toBe(1);
    expect(count(g, /^@module lane$/)).toBe(1);
    expect(moduleBlock(g, 'lane')).toContain('The lane module is the subagent dispatch surface');
    expect(count(g, /^@module rhythm$/)).toBe(1);
    expect(moduleBlock(g, 'rhythm')).toContain('The rhythm module is the process surface');
    expect(moduleBlock(g, 'rhythm')).toContain("workspace's copies keyed <name>");
    expect(moduleBlock(g, 'rhythm')).toContain('help: ctx rhythm help');
    expect(count(g, /^@module store$/)).toBe(1);
    expect(moduleBlock(g, 'store')).toContain('The store module is the free container module');
    expect(count(g, /^ {2}store-data: a store container is declared/)).toBe(1);
    expect(count(g, /^ {2}store-no-promise: the store stores and finds data and promises no freshness, accuracy, or injection/)).toBe(1);
  });

  it('[modules-r19] composes the one extension authoring law line into @laws', () => {
    const g = layer(base);
    const laws = blockClauses(g, 'laws');
    expect(laws).toContain('extension-authoring');
    expect(count(g, /^ {2}extension-authoring: /)).toBe(1);
    expect(g).toContain('ctx extension guide');
    expect(g).toContain('ctx rhythm show authoring');
  });

  it('[modules-r12, modules-r19] composes the unit module\'s sweep consent law once into @laws, after the store\'s laws, ahead of every unit record clause', () => {
    const g = layer(base);
    expect(count(g, /^ {2}sweep-consent: the agent never runs a sweep /)).toBe(1);
    const laws = blockClauses(g, 'laws');
    expect(laws.at(-1)).toBe('sweep-consent');
    expect(laws.indexOf('sweep-consent')).toBeGreaterThan(laws.indexOf('store-no-promise'));
    expect(lineOf(g, /^ {2}sweep-consent: /)).toBeLessThan(lineOf(g, /^@record$/));
  });

  it('[modules-r19] seats the module preambles in the workspace order: lane, rhythm, store, unit', () => {
    const g = layer(base);
    expect(lineOf(g, /^@module lane$/)).toBeLessThan(lineOf(g, /^@module rhythm$/));
    expect(lineOf(g, /^@module rhythm$/)).toBeLessThan(lineOf(g, /^@module store$/));
    expect(lineOf(g, /^@module store$/)).toBeLessThan(lineOf(g, /^@module unit$/));
  });

  it('[modules-r12, modules-r19] composes the unit record clause and the lane subagent and boundary-warning clauses, and no git section', () => {
    const g = layer(base);
    expect(count(g, /^ {2}unit of work = the unit/)).toBe(1);
    expect(count(g, /^ {2}branch\/worktree: the brief names/)).toBe(1);
    expect(count(g, /^ {2}boundary-warning: every lane brief/)).toBe(1);
    expect(count(g, /^@git$/)).toBe(0);
    expect(count(g, /^ {2}branch\/worktree on demand/)).toBe(0);
  });

  it("[modules-r19] composes the search delegation bullet bounded against unbounded: an unbounded lookup runs in a lane, a bounded one (the docs map, a default ctx search) is the dispatcher's own read, and no corpus search sits among the delegated lookups", () => {
    const bullets = layer(base).split('\n').filter((l) => l.startsWith('  - search delegation: '));
    expect(bullets).toHaveLength(1);
    expect(bullets[0]).toContain('the dispatcher never runs raw exploration: a lookup with unbounded output whose target it does not already hold (grep, find, a read to locate, an unbounded record sweep such as a search over every unit or with a high limit, a census, an earlier brief read to learn a lane) runs in a lane');
    expect(bullets[0]).toContain("a bounded lookup is the dispatcher's own read, never delegated, since it gives the whole picture compactly: the docs map (the index, an owning doc, a ranked ctx docs query) and a default ctx search");
    expect(bullets[0]).not.toContain('corpus search');
  });

  it('[modules-r19] composes @boot 9 with the record\'s derived move and a start gate for a newly confirmed rhythm: the next gate ctx rhythm current names when that rhythm is in force, else its first step', () => {
    const g = layer(base);
    const nine = g.split('\n').filter((l) => l.startsWith('  9. continue from the record'));
    expect(nine).toHaveLength(1);
    expect(count(g, /else at its first step \(ctx rhythm show <name>\)/)).toBe(1);
    expect(nine[0]).toContain('the innermost scope in hand, else the first waiting scope');
    expect(nine[0]).toContain('ctx unit list prints each unit\'s next move');
    expect(nine[0]).toContain('in the confirmed rhythm: at the next gate ctx rhythm current names when that rhythm is the one in force, else at its first step (ctx rhythm show <name>); or in the default design loop when no rhythm is confirmed (@rhythms)');
  });

  it('[modules-r19] composes @laws#cli-doorway naming the record reached through ctx unit and ctx rhythm, and no ctx lane doorway', () => {
    const doorway = layer(base).split('\n').filter((l) => l.startsWith('  cli-doorway: '));
    expect(doorway).toHaveLength(1);
    expect(doorway[0]).toContain('interact with the record strictly through its ctx verbs (ctx unit, ctx rhythm);');
    expect(doorway[0]).not.toContain('ctx lane');
  });

  it('[modules-r19] composes @layout with ctx lane off the runtime verbs and no rhythm storage path, and the retired refresh clause once from the unit module', () => {
    const g = layer(base);
    const runtime = g.split('\n').find((l) => l.startsWith('  ctx '));
    expect(runtime).toBeDefined();
    expect(runtime).toContain('ctx unit <verb>, ctx rhythm <verb>, ctx store <verb>, ctx docs <verb>');
    expect(runtime).not.toContain('ctx lane');
    expect(g).not.toContain('.contexture/rhythms/');
    expect(g.split('\n').filter((l) => l.startsWith('  rhythm records = '))).toHaveLength(1);
    expect(count(g, /^  no refresh sweep: /)).toBe(1);
  });

  it('[modules-r19] opens no custom section and seats the preambles between @layout and @record', () => {
    const g = layer(base);
    expect(count(g, /^@custom$/)).toBe(0);
    const mod = lineOf(g, /^@module unit$/);
    expect(lineOf(g, /^@layout$/)).toBeLessThan(mod);
    expect(mod).toBeLessThan(lineOf(g, /^@record$/));
  });

  it('[modules-r19] composes byte-identically a second time from scratch, and --check verifies the current layer rc0', async () => {
    const sb = fresh(base);
    rmSync(layerPath(sb));
    expect((await compose(sb)).code).toBe(0);
    expect(firstByteDifference(layerBytes(sb)!, layerBytes(base)!)).toBe(-1);
    expect((await compose(sb, '--check')).code).toBe(0);
  });

  it('[modules-r12, modules-r19] reads a changed unit law as stale: --check refuses rc1 writing nothing, and the compose recomposes with the clause', async () => {
    const sb = fresh(base);
    const before = layerBytes(sb)!;
    appendFileSync(join(sb, '.contexture/modules/unit/laws'), '\n@append @record\n  unit-extra: a later unit clause\n');
    expect((await compose(sb, '--check')).code).toBe(1);
    expect(firstByteDifference(layerBytes(sb)!, before)).toBe(-1);
    expect((await compose(sb)).code).toBe(0);
    expect(count(layer(sb), /^ {2}unit-extra: a later unit clause$/)).toBe(1);
    expect(firstByteDifference(layerBytes(sb)!, before)).not.toBe(-1);
  });
});

describe.concurrent('the sources hash and the determinism comparator (synthetic tree)', () => {
  let composed: string;
  beforeAll(async () => {
    composed = synth();
    expect((await compose(composed)).code).toBe(0);
  });

  it('[modules-r19] moves the sources hash with a package version change: --check refuses rc1, the compose rewrites the header', async () => {
    const sb = fresh(composed);
    const before = layer(sb);
    const record = readFileSync(join(SYNTH, 'extensions/.state/alpha.files'), 'utf8').replace(/^version 1\.0\.0$/m, 'version 1.0.1');
    writeFileSync(join(sb, '.contexture/extensions/.state/alpha.files'), record);
    expect((await compose(sb, '--check')).code).toBe(1);
    expect((await compose(sb)).code).toBe(0);
    expect(layer(sb)).not.toBe(before);
    expect(layer(sb).split('\n')[0]).not.toBe(before.split('\n')[0]);
  });

  it('reads DIFF for a changing input, so the byte comparator discriminates', async () => {
    const sb = fresh(composed);
    const law = join(sb, '.contexture/extensions/laws/clock-extra');
    writeFileSync(law, '@append @record\n  clock-law: 1\n');
    expect((await compose(sb)).code).toBe(0);
    const one = layerBytes(sb)!;
    writeFileSync(law, '@append @record\n  clock-law: 2\n');
    expect((await compose(sb)).code).toBe(0);
    expect(firstByteDifference(layerBytes(sb)!, one)).not.toBe(-1);
  });
});
