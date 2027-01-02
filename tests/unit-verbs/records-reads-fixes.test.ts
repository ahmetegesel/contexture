import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { hookFile, writeModule } from '../support/modules';
import { run, unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `rrf-${label}`);
  plantUnitDeclarations(sb);
  return sb;
};

const ok = async (sb: string, ...args: string[]) => {
  const r = await unit(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
};

const marker = (sb: string): string[] => {
  const path = join(sb, 'marker.log');
  return existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter((l) => l !== '') : [];
};

describe.concurrent('round three reads fixes on a record drawer', () => {
  it('load fixes: referenced heading, write scope names the referenced units or none, and an open wait shows once under OPEN WAITS naming its scope by id', async () => {
    const sb = fresh('load');
    await ok(sb, 'begin', 'main-unit', '--objective=Main unit');
    await ok(sb, 'begin', 'solo-unit', '--objective=Solo unit');
    await ok(sb, 'begin', 'team-handbook', '--objective=House handbook');
    await ok(sb, 'scope', 'begin', 'team-handbook', 'style-guide', '--objective=Follow the house style', '--later', '--part-of=none');
    await ok(sb, 'finding', 'settle', 'team-handbook', 'STYLE', '--statement=The style guide is settled', '--reason=the human said so', '--in=style-guide');
    await ok(sb, 'update', 'main-unit', '--part=ref_units', '--set=unit#team-handbook', '--changed=linked the handbook');
    await ok(sb, 'scope', 'begin', 'main-unit', 'find-drop', '--objective=Find the drop');
    await ok(sb, 'wait', 'on', 'main-unit', '--on=human', '--for=the copy', '--about=find-drop');
    const out = await ok(sb, 'load', 'main-unit');
    expect(out).toContain('WRITE SCOPE: unit main-unit + repos: []; referenced units: team-handbook (READ-ONLY)\n');
    expect(out).toContain('REFERENCED team-handbook (read only)\n  unit#team-handbook/scope/style-guide: Follow the house style\n  unit#team-handbook/finding/STYLE: The style guide is settled\n');
    expect(out).not.toContain('PART OF team-handbook');
    const waitLines = out.split('\n').filter((l) => l.includes('w1'));
    expect(waitLines).toEqual(['  w1 on human, for the copy (about find-drop)']);
    const solo = await ok(sb, 'load', 'solo-unit');
    expect(solo).toContain('WRITE SCOPE: unit solo-unit + repos: []; referenced units: none\n');
  });

  it('the kept refs form answers named units read only at format 2 and fires no load hook', async () => {
    const sb = fresh('refs');
    writeModule(sb, 'modules', 'probe', {
      hooks: [hookFile('load-end', 'hooks/mark.sh', 'echo load-end >> marker.log')],
    });
    await ok(sb, 'begin', 'ref-one', '--objective=Reference one');
    await ok(sb, 'scope', 'begin', 'ref-one', 's1', '--objective=Do the work');
    await ok(sb, 'load', 'ref-one');
    expect(marker(sb)).toEqual(['load-end']);
    writeFileSync(join(sb, 'marker.log'), '');
    const out = await ok(sb, 'load', 'refs', 'ref-one');
    expect(out).toContain('REF LOAD COMPLETE: pages 1/1');
    expect(out).toContain('# === REF UNIT: ref-one (READ-ONLY) ===');
    expect(out).toContain('unit ref-one: Reference one');
    expect(out).toContain('WRITE SCOPE: none; ref units READ-ONLY');
    expect(marker(sb)).toEqual([]);
    const missing = await unit(sb, 'load', 'refs', 'no-such-unit');
    expect([missing.code, missing.stderr]).toEqual([1, 'ERROR: no such unit: no-such-unit\n']);
  });

  it('history reads a store records traces and its removed when and why, and refuses another owners address', async () => {
    const sb = fresh('history');
    expect((await run(sb, ['store', 'put', 'containers/memo', '--description=the memo container', '--minting=given', '--add-fields=title: optional line'])).code).toBe(0);
    expect((await run(sb, ['store', 'put', 'memo/m1', '--title=Old title'])).code).toBe(0);
    expect((await run(sb, ['store', 'set', 'memo/m1', '--title=New title'])).code).toBe(0);
    const live = await ok(sb, 'history', 'store#memo/m1');
    expect(live).toMatch(/^history of store#memo\/m1\n {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} /);
    expect(live).toContain('before: Old title');
    expect((await run(sb, ['store', 'delete', 'memo/m1', '--why=no longer needed'])).code).toBe(0);
    const gone = await ok(sb, 'history', 'store#memo/m1');
    expect(gone).toContain('before: Old title');
    expect(gone).toMatch(/  removed at \d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z: no longer needed\n$/);
    const other = await unit(sb, 'history', 'ideas#an-idea');
    expect([other.code, other.stdout, other.stderr]).toEqual([
      1,
      '',
      'refused: history: ideas#an-idea belongs to ideas; history reads unit records and store records only; check the address\n',
    ]);
  });

  it('a missing report section and every other kind of miss refuse rc 1, the section naming its address in text and json', async () => {
    const sb = fresh('misses');
    await ok(sb, 'begin', 'u', '--objective=U');
    await ok(sb, 'scope', 'begin', 'u', 's', '--objective=S');
    await ok(sb, 'lane', 'delegate', 'u', 'l1', '--goal=Check', '--branch=main', '--writes=read only', '--scope=check', '--report=VERDICT :: what it carries');
    expect((await run(sb, ['store', 'put', 'containers/memo', '--description=the memo container', '--minting=given', '--add-fields=title: optional line'])).code).toBe(0);
    const section = 'unit#u/lane/l1/report/NO_SUCH';
    for (const args of [['get', section], ['get', section, '--json']]) {
      const r = await unit(sb, ...args);
      expect([r.code, r.stdout, r.stderr]).toEqual([
        1,
        '',
        `refused: get: ${section} names nothing; a lane report section address is unit#u/lane/l1/report/<SECTION>, a head the written report holds, and ctx unit get unit#u/lane/l1 shows the brief, journal, and the report's sections (ctx unit lane report u l1 writes the report)\n`,
      ]);
    }
    for (const addr of [
      'unit#u/scope/no-such-scope',
      'unit#u/finding/NO_SUCH',
      'unit#u/entry/no-such-entry',
      'unit#u/lane/no-such-lane',
      'store#memo/no-such-record',
      'ideas#no-such-idea',
      'docs#workspace/no-such-doc',
    ]) {
      const r = await unit(sb, 'get', addr);
      expect([addr, r.code, r.stdout], addr).toEqual([addr, 1, '']);
      expect(r.stderr, addr).not.toBe('');
    }
  });

  it('unit get and load machine forms carry the four mechanical fields for every record, null where unknown', async () => {
    const sb = fresh('mechanical');
    await ok(sb, 'begin', 'u', '--objective=U');
    await ok(sb, 'note', 'add', 'u', '--what=A note');
    plantUnitRecord(
      sb,
      'u/note/migrated',
      'text: "A migrated note"\nstatus: "in_front"\n_change: "not_said"\n_version: "1"\n',
    );
    const got = JSON.parse(await ok(sb, 'get', 'unit#u/note/migrated', '--json'));
    expect(got._born).toBeNull();
    expect(got._changed).toBeNull();
    expect(got._change).toBe('not_said');
    expect(got._version).toBe('1');
    const note = JSON.parse(await ok(sb, 'get', 'unit#u/note/n1', '--json'));
    expect(note._born).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z$/);
    expect(note._changed).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z$/);
    expect(note._change).toBe('not_said');
    expect(note._version).toBe('1');
    const loaded = JSON.parse(await ok(sb, 'load', 'u', '--json'));
    expect(loaded._born).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z$/);
    expect(loaded._changed).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z$/);
    expect(loaded._change).toBe('not_said');
    expect(loaded._version).toBe('1');
    const migrated = loaded.about_no_scope.find((n: { id: string }) => n.id === 'migrated');
    expect(migrated._born).toBeNull();
    expect(migrated._changed).toBeNull();
    expect(migrated._change).toBe('not_said');
    expect(migrated._version).toBe('1');
  });

  it('the guides name the referenced heading and the waiting fall of the next move', () => {
    const lanes = readFileSync(join(ROOT, 'docs/units-and-lanes.md'), 'utf8');
    expect(lanes).toContain('`REFERENCED <unit> (read only)` for a referenced unit');
    expect(lanes).toContain(
      '`OPEN WAITS` each open wait once, one whose child is a lane naming the lane as `on lane <lane>` and one whose child is a unit as `on unit <unit>`, naming each scope it is about by its id',
    );
    const record = readFileSync(join(ROOT, 'docs/the-record.md'), 'utf8');
    expect(record).toContain("the innermost scope in hand's chain, else the first waiting scope's chain, else `no open scope`");
    expect(record).toContain('the referenced units under `REFERENCED <unit> (read only)`');
  });
});
