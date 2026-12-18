import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { writeModule } from '../support/modules';
import { fresh, seed } from '../support/snapshot';
import { must, plantRhythms, seedUnit, unit } from '../support/unit';

const D = '2026-09-27';
const closesLine = async (sb: string, slug: string): Promise<string | undefined> => (await unit(sb, 'entry', 'show', 'cl-unit', slug)).stdout.split('\n').find((l) => l.startsWith('  CLOSES: '));

describe.concurrent('ctx unit record and the entry reads', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      plantRhythms(sb);
      await seedUnit(sb, 'rh-unit', 'rhythm resolution unit');
      await seedUnit(sb, 'cl-unit', 'closer unit');
      for (const t of ['a', 'b', 'c']) await must(unit(sb, 'record', 'cl-unit', `--what=closer target ${t}`, `--slug=${D}-cl-${t}`));
      await seedUnit(sb, 'x-unit', 'defect regression unit');
      await must(unit(sb, 'record', 'x-unit', '--what=Resolvable entry', `--slug=${D}-x-e1`));
      await seedUnit(sb, 'n-unit', 'new verbs unit');
      await must(unit(sb, 'record', 'n-unit', '--what=closure target', `--slug=${D}-n-t`));
      await must(unit(sb, 'record', 'n-unit', '--what=open entry', `--slug=${D}-n-o`));
      await must(unit(sb, 'record', 'n-unit', '--what=closes the target', `--slug=${D}-n-c`, `--closes=${D}-n-t (folded: into the closer)`));
      await seedUnit(sb, 'kv-unit', 'knowledge verdict unit');
      for (const t of ['f1', 'f2']) await must(unit(sb, 'record', 'kv-unit', `--what=flagged ${t}`, '--knowledge', `--slug=${D}-kv-${t}`));
      await must(unit(sb, 'record', 'kv-unit', '--what=plain entry', `--slug=${D}-kv-p`));
      await must(unit(sb, 'finding', 'add', 'kv-unit', 'KV_LANDED', '--summary=the landed harvest'));
    }, 'posix', 'record');
  });

  it('S1-g [the-record-r2]: a plain ref starts no docs index child, a docs path starts one', async () => {
    const sb = fresh(sb0);
    writeModule(sb, 'modules', 'docs', {
      manifest: '# summary: a probe docs module the case installs\n# command: query scripts/query\n',
      files: { 'scripts/query': ['#!/bin/sh', 'printf "%s\\n" "$*" >> "$CTX_ROOT/docslog"', 'printf "index complete: 0 entries\\n"', ''].join('\n') },
    });
    const log = (): string => (existsSync(join(sb, 'docslog')) ? readFileSync(join(sb, 'docslog'), 'utf8') : '');
    const plain = await unit(sb, 'record', 'x-unit', '--what=a plain ref', `--slug=${D}-sf2`, `--ref=unit#x-unit/entry/${D}-x-e1`);
    expect([plain.code, plain.stderr]).toEqual([0, '']);
    expect(log()).toBe('');
    expect((await unit(sb, 'record', 'x-unit', '--what=a docs path', `--slug=${D}-sf3`, '--ref=docs/x/y.md')).code).toBe(1);
    expect(log()).toBe('--index\n');
  });

  it('C [the-record-r3, the-record-r4, the-record-r5]: one closer names two targets with a caller verdict kept verbatim; board drops both, entry show reads the second closed', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'record', 'cl-unit', '--what=closes two', `--slug=${D}-cl-d`, `--closes=${D}-cl-a ${D}-cl-b (folded: two at once)`)).code).toBe(0);
    expect(await closesLine(sb, `${D}-cl-d`)).toBe(`  CLOSES: ${D}-cl-a ${D}-cl-b (folded: two at once)`);
    expect((await unit(sb, 'record', 'cl-unit', '--what=bad', `--closes=${D}-cl-d ${D}-cl-nosuch (done: x)`)).code).toBe(1);
    const board = (await unit(sb, 'board', 'cl-unit')).stdout;
    expect(board).not.toContain(`@entry ${D}-cl-b`);
    expect(board).toContain(`@entry ${D}-cl-d`);
    const shown = (await unit(sb, 'entry', 'show', 'cl-unit', `${D}-cl-b`, '--json')).stdout;
    expect(shown).toContain('"closed":true');
    expect(shown).toContain(`"closed_by":"${D}-cl-d"`);
    expect(shown).toContain('"close_reason":"folded: two at once"');
  });

  it('E-13 and R-f: entry list and entry show read the entries; a missing slug refuses rc 1', async () => {
    const sb = fresh(sb0);
    expect((await unit(sb, 'entry', 'list', 'x-unit')).stdout).toContain('Resolvable entry');
    expect((await unit(sb, 'entry', 'show', 'x-unit', `${D}-x-e1`)).stdout).toContain(`@entry ${D}-x-e1`);
    expect((await unit(sb, 'entry', 'show', 'x-unit', '2026-01-01-no-such-slug')).code).toBe(1);
  });

  it('N-a [the-record-r4]: entry closure prints the verdict and the closer, for a closed, an open, and an absent entry, and as --json', async () => {
    const sb = fresh(sb0);
    const closed = await unit(sb, 'entry', 'closure', 'n-unit', `${D}-n-t`);
    expect(closed.code).toBe(0);
    const lines = closed.stdout.split('\n');
    expect(lines[0]).toBe(`closure n-unit ${D}-n-t: closed (folded)`);
    expect([lines[2], lines[3]]).toEqual([`closer ${D}-n-c (A1)`, `  CLOSES: ${D}-n-t (folded: into the closer)`]);
    const open = await unit(sb, 'entry', 'closure', 'n-unit', `${D}-n-o`);
    expect(open.stdout + open.stderr).toBe(`closure n-unit ${D}-n-o: open\n`);
    expect((await unit(sb, 'entry', 'closure', 'n-unit', `${D}-n-missing`)).code).toBe(1);
    expect((await unit(sb, 'entry', 'closure', 'n-unit', `${D}-n-t`, '--json')).stdout).toContain(`"closed":true,"closers":[{"by":"${D}-n-c","by_anchor":"A1","closer":{"kind":"CLOSES"`);
  });

});

