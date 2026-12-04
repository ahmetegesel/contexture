import { cpSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { stage } from '@support/stage';
import { graphQuery, PLUGIN, seededDb, sqliteFts5 } from '../support/graph';
import { CTX } from '@support/ctx';

const ranks = (out: string): string[] => out.split('\n').filter((l) => /^ {2}\[\d+\] /.test(l)).map((l) => l.trim().replace(/ \(.*\)$/, ''));

describe.skipIf(!sqliteFts5)('graph-query over the seeded database', { concurrent: true }, () => {
  let db: string;
  let cwd: string;
  beforeAll(() => {
    db = seededDb('query-cli');
    cwd = dirname(db);
  });
  const q = (...args: string[]) => graphQuery(cwd, db, ...args, '--no-sync');

  it('[ast-doc-graph-r15] symbol shows the location, the callers and callees, the governing doc, rule, and pitfall', async () => {
    const r = await q('symbol', 'OrderCore.startOrder');
    expect([r.code, r.stderr]).toEqual([0, '']);
    for (const line of [
      '@symbol OrderCore.startOrder',
      '  LOCATION: backend/core/orderCore.ts:35-78',
      '  [1] OrderService.startOrder (backend/services/orderService.ts:55)',
      '  [2] runCheckout (simulation/checkoutRun.ts:36)',
      '  doc: doc:order-protocol (protocol, repo: demo-shop)',
      '  rule: rule:phase-tracking (doc: doc:order-protocol)',
      '  pitfall: pitfall:rounding-threshold [severity: high, type: gotcha] (doc: doc:order-protocol)',
    ]) expect(r.stdout.split('\n')).toContain(line);
  });

  it('TD5 [ast-doc-graph-r15] callers walks up a call cycle once: three callers, then it stops', async () => {
    const r = await q('callers', 'getNextPhase', '--depth', '5');
    expect(r.code).toBe(0);
    expect(ranks(r.stdout)).toEqual(['[1] OrderCore.startOrder', '[2] OrderService.startOrder', '[3] runCheckout']);
  });

  it('TD6 [ast-doc-graph-r15] callees walks down through the cycle once: three callees, then it stops', async () => {
    const r = await q('callees', 'runCheckout', '--depth', '5');
    expect(r.code).toBe(0);
    expect(ranks(r.stdout)).toEqual(['[1] OrderService.startOrder', '[2] OrderCore.startOrder', '[3] OrderCore.getNextPhase']);
  });

  it('[ast-doc-graph-r15] callers honours --depth', async () => {
    expect(ranks((await q('callers', 'getNextPhase', '--depth', '1')).stdout)).toEqual(['[1] OrderCore.startOrder']);
  });

  it('[ast-doc-graph-r15] search finds the doc and the linked symbol', async () => {
    const r = await q('search', 'cascade');
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('[doc] doc:order-protocol');
    expect(r.stdout).toContain('GOVERNED_BY: rule:phase-tracking, pitfall:rounding-threshold');
  });

  it('[ast-doc-graph-r15] search ranks a rule match and names its linked symbol', async () => {
    const r = await q('search', 'phase count');
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('[rule] rule:phase-tracking');
    expect(r.stdout).toContain('LINKED_SYMBOLS: OrderCore.startOrder');
  });

  it('[ast-doc-graph-r15] search takes a hyphenated term as text, never an FTS operator', async () => {
    const r = await q('search', 'check-out');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('[rule] rule:phase-tracking');
  });

  it('[ast-doc-graph-r15] rules and pitfalls answer for a symbol and refuse without one', async () => {
    const rules = await q('rules', 'startOrder');
    expect(rules.code).toBe(0);
    expect(rules.stdout).toContain('rule:phase-tracking');
    const pitfalls = await q('pitfalls', 'startOrder');
    expect(pitfalls.code).toBe(0);
    expect(pitfalls.stdout).toContain('pitfall:rounding-threshold');
    const bare = await q('rules');
    expect(bare.code).toBe(1);
    expect(bare.stderr).toContain('rules requires a target symbol name or qname');
  });

  it('[ast-doc-graph-r14] an unknown subcommand refuses rc 1 naming the known ones, help among the unknown, while --help, -h, and no arguments print the usage rc 0', async () => {
    const r = await q('symbols', 'OrderCore.startOrder');
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toBe('Error: unknown subcommand: symbols (known: symbol, search, callers, callees, rules, pitfalls, stats)\n');
    const word = await graphQuery(cwd, db, 'help');
    expect([word.code, word.stdout, word.stderr]).toEqual([1, '', 'Error: unknown subcommand: help (known: symbol, search, callers, callees, rules, pitfalls, stats)\n']);
    for (const args of [['--help'], ['-h'], []]) {
      const usage = await graphQuery(cwd, db, ...args);
      expect([usage.code, usage.stderr], args.join(' ')).toEqual([0, '']);
      expect(usage.stdout).toContain('Usage:');
      expect(usage.stdout).toContain('  --help, -h     Display this usage manual');
      expect(usage.stdout).not.toMatch(/^ {2}(graph-query )?help\b/m);
    }
  });

  it('[ast-doc-graph-r15] stats counts every table and edge kind', async () => {
    const r = await q('stats');
    expect(r.code).toBe(0);
    for (const line of ['  SYMBOLS: 4', '  EDGES: 7', '    CALLS: 4', '    COVERS: 1', '    GOVERNS: 1', '    WARNS: 1', '  DOCS: 1', '  RULES: 1', '  PITFALLS: 1']) expect(r.stdout.split('\n')).toContain(line);
  });
});

describe.skipIf(!sqliteFts5)('ctx ast-doc-graph query: the subcommand sections the engine reads', { concurrent: true }, () => {
  let ws: string;
  let db: string;
  const ctx = (...args: string[]) => exec(CTX, args, { cwd: ws, input: '' });
  beforeAll(() => {
    ws = stage('posix', 'query-sections');
    cpSync(join(PLUGIN, '.contexture'), join(ws, '.contexture'), { recursive: true });
    db = seededDb('query-sections-db');
  });

  it.for(['-h', '--help'])('[ast-doc-graph-r14, the-engine-r7] ctx ast-doc-graph query symbol %s prints the symbol section, the bytes ctx ast-doc-graph help query symbol prints, and the query never runs; null check: the query with a name runs', async (flag) => {
    const section = await ctx('ast-doc-graph', 'help', 'query', 'symbol');
    expect([section.code, section.stderr]).toEqual([0, '']);
    expect(section.stdout).toMatch(/^ctx ast-doc-graph query symbol: display a symbol's definition/);
    expect(section.stdout).toMatch(/^ {2}ctx ast-doc-graph query symbol <name> \[--depth N\] \[--db <path>\] \[--no-sync\]$/m);
    expect(await ctx('ast-doc-graph', 'query', 'symbol', flag).then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, section.stdout, '']);
    const ran = await ctx('ast-doc-graph', 'query', 'symbol', 'OrderCore.startOrder', '--db', db, '--no-sync');
    expect([ran.code, ran.stdout.split('\n')[0]]).toEqual([0, '@symbol OrderCore.startOrder']);
  });

  it('[ast-doc-graph-r14, the-engine-r5] under ctx the engine refuses an unknown subcommand, help among them, before graph-query runs, with the verb table on stderr; a flag before the subcommand reaches graph-query', async () => {
    const table = (await ctx('ast-doc-graph', 'help', 'query')).stdout;
    expect(table.split(/^subcommands:$/m)[1]?.split('\n\n')[0]?.trim().split('\n').map((l) => l.trim().split(/ +/)[0])).toEqual(['symbol', 'search', 'callers', 'callees', 'rules', 'pitfalls', 'stats']);
    for (const word of ['symbols', 'help']) {
      const r = await ctx('ast-doc-graph', 'query', word, 'OrderCore.startOrder', '--db', db);
      expect([r.code, r.stdout, r.stderr]).toEqual([1, '', `ctx: ast-doc-graph query: unknown subcommand: ${word}\n${table}`]);
    }
    const flagFirst = await ctx('ast-doc-graph', 'query', '--db', db, 'stats', '--no-sync');
    expect([flagFirst.code, flagFirst.stderr]).toEqual([0, '']);
    expect(flagFirst.stdout.split('\n')).toContain('  SYMBOLS: 4');
  });
});
