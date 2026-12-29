import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { stage } from '../support/stage';
import { plantRhythms, unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord, readUnitRecord } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `rec-${label}`);
  plantUnitDeclarations(sb);
  return sb;
};

const ok = async (sb: string, ...args: string[]) => {
  const r = await unit(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
};

const refused = async (sb: string, args: string[], stderr: string) => {
  const r = await unit(sb, ...args);
  expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', stderr]);
};

describe.concurrent('ctx unit begin, close, reopen, and update on a record drawer', () => {
  it('begin writes the unit record, pins its answer, and refuses an existing unit or a missing objective', async () => {
    const sb = fresh('begin');
    expect(await ok(sb, 'begin', 'signup-city', '--objective=Ship the signup form')).toBe(
      'begun unit signup-city: Ship the signup form\nnext: begin a scope (ctx unit scope begin signup-city <name> --objective=...)\n',
    );
    const stored = readUnitRecord(sb, 'signup-city');
    expect(stored).toContain('title: "signup-city"\nobjective: "Ship the signup form"\nstatus: "active"\n');
    expect(stored).toMatch(/_born: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_changed: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_change: "not_said"\n_version: "1"\n$/);
    await refused(
      sb,
      ['begin', 'signup-city', '--objective=Again'],
      'refused: begin: unit signup-city already exists; pick another name\n',
    );
    await refused(
      sb,
      ['begin', 'other'],
      'refused: begin: objective is required; say what the unit is for (--objective="...")\n',
    );
  });

  it('begin with a note, a part-of handback wait, and a rhythm stamp writes the wait, the stamp, and the next gate line', async () => {
    const sb = fresh('begin-stamp');
    plantRhythms(sb);
    await ok(sb, 'begin', 'corner-shop', '--objective=Run the corner shop');
    await ok(sb, 'scope', 'begin', 'corner-shop', 'orders-export', '--objective=Export the orders');
    const out = await ok(
      sb,
      'begin',
      'orders-csv',
      '--objective=Write the CSV',
      '--note=the first note',
      '--part-of=unit#corner-shop/scope/orders-export',
      '--rhythm=probe 1 OPEN',
    );
    expect(out).toBe(
      'begun unit orders-csv: Write the CSV\n  part of unit#corner-shop/scope/orders-export; a wait now stands in corner-shop: w1 on unit orders-csv, about orders-export\n  noted n1, about no scope\nnext: begin a scope (ctx unit scope begin orders-csv <name> --objective=...)\nnext gate: 2 CLOSE: the workspace probe close gate\n',
    );
    const stored = readUnitRecord(sb, 'orders-csv');
    expect(stored).toContain('part_of: "unit#corner-shop/scope/orders-export"\n');
    expect(stored).toContain('rhythm_stamp ::\n  name: "probe"\n  step: "1"\n  gate: "OPEN"\n');
    expect(stored).toContain('_version: "1"\n');
    expect(readUnitRecord(sb, 'corner-shop/wait/w1')).toContain('child: "unit#orders-csv"\n');
    expect(readUnitRecord(sb, 'orders-csv/note/n1')).toContain('status: "in_front"\n');
    await refused(
      sb,
      ['begin', 'bad-stamp', '--objective=O', '--rhythm=probe 9 NOPE'],
      'refused: begin: the stamp probe 9 NOPE names no step of rhythm probe; see its gates (ctx rhythm show probe)\n',
    );
  });

  it('update carries changed or wrong with why, one trace, lists referrers, and a closed unit accepts only wrong', async () => {
    const sb = fresh('unit-update');
    await ok(sb, 'begin', 'team-handbook', '--objective=A team handbook the studio can hand every new person');
    expect(
      await ok(
        sb,
        'update',
        'unit#team-handbook',
        '--part=objective',
        '--add=, freelancers included',
        '--changed=the human: freelancers get the handbook too',
      ),
    ).toBe(
      'updated unit#team-handbook, part objective: changed: the human: freelancers get the handbook too\n  before: A team handbook the studio can hand every new person\n  now: A team handbook the studio can hand every new person, freelancers included\n  the trace keeps the whole piece as it stood\nnext: carry on\n',
    );
    expect(readUnitRecord(sb, 'team-handbook')).toContain('_change: "changed"\n_version: "2"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/team-handbook/1.md'))).toBe(true);
    await ok(sb, 'begin', 'closed-one', '--objective=Old');
    await ok(sb, 'close', 'closed-one', '--outcome=Done');
    await refused(
      sb,
      ['update', 'closed-one', '--part=objective', '--set=New', '--changed=now different'],
      'refused: update: unit closed-one is closed; only it was wrong may be said (--wrong="...")\n',
    );
    expect(
      await ok(sb, 'update', 'closed-one', '--part=objective', '--set=Corrected', '--wrong=it was misread'),
    ).toContain('updated unit#closed-one, part objective: it was wrong: it was misread\n');
    await refused(
      sb,
      ['update', 'closed-one', '--part=refs', '--set=file#./README.md', '--wrong=grounding'],
      'refused: update: unknown part refs; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong\n',
    );
  });

  it('close requires its outcome, a closed unit reopens with optional reason not said, both reasons refuse, and a new reopen keeps changed', async () => {
    const sb = fresh('unit-close');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(sb, 'scope', 'begin', 'signup-city', 'unsubscribe-name', '--objective=Unsubscribe page');
    await refused(
      sb,
      ['close', 'signup-city', '--outcome=Done'],
      'refused: unit signup-city has open scopes unsubscribe-name; conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first\n',
    );
    await ok(sb, 'scope', 'conclude', 'signup-city', 'unsubscribe-name', '--outcome=Page greets by name');
    expect(await ok(sb, 'close', 'signup-city', '--outcome=The welcome mail greets readers; city stays optional')).toBe(
      'closed unit signup-city: The welcome mail greets readers; city stays optional\n  findings that stand: none\n  close gates: none\nnext: nothing; a later turn on this unit starts with ctx unit reopen signup-city\n',
    );
    expect(readUnitRecord(sb, 'signup-city')).toContain('status: "closed"\noutcome: "The welcome mail greets readers; city stays optional"\n');
    await refused(
      sb,
      ['reopen', 'signup-city', '--changed=a', '--wrong=b'],
      'refused: reopen: say whether it changed or was wrong, with why (--changed="..." or --wrong="...")\n',
    );
    expect(await ok(sb, 'reopen', 'signup-city')).toBe(
      'reopened unit signup-city: not said\n  its close stays in its history\nnext: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen\n',
    );
    const stored = readUnitRecord(sb, 'signup-city');
    expect(stored).toContain('status: "active"\n');
    expect(stored).toContain('outcome: "The welcome mail greets readers; city stays optional"\n');
    expect(stored).toContain('_change: "not_said"\n_version: "3"\n');
    mkdirSync(join(sb, '.contexture/extensions/modules/docs'), { recursive: true });
    writeFileSync(
      join(sb, '.contexture/extensions/modules/docs/module'),
      '# summary: the docs module\n# version: 1.0.0\n# command: gate bin/docs gate\n',
    );
    expect(await ok(sb, 'close', 'signup-city', '--outcome=Done again')).toBe(
      'closed unit signup-city: Done again\n  findings that stand: none\n  close gates: ctx docs gate\nnext: nothing; a later turn on this unit starts with ctx unit reopen signup-city\n',
    );
    expect(await ok(sb, 'reopen', 'signup-city', '--changed=the human: one more reader')).toBe(
      'reopened unit signup-city, changed: the human: one more reader\n  its close stays in its history\nnext: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen\n',
    );
    expect(readUnitRecord(sb, 'signup-city')).toContain('_change: "changed"\n_version: "5"\n');
    await ok(sb, 'begin', 'old-close', '--objective=Old close');
    await refused(
      sb,
      ['close', 'old-close'],
      'refused: close: unit old-close has no outcome; say what the unit ended with (--outcome="...")\n',
    );
    expect(readUnitRecord(sb, 'old-close')).toContain('status: "active"\n');
  });
});

describe.concurrent('ctx unit scope and plan on a record drawer', () => {
  it('scope begin, plan add, plan tick, a line ticked twice, and scope update taking the tick back answer pinned and store the plan block', async () => {
    const sb = fresh('scope-plan');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    expect(
      await ok(
        sb,
        'scope',
        'begin',
        'signup-city',
        'find-the-drop',
        '--objective=Find where the city is lost between the form and the welcome mail',
        '--plan=find where the city is dropped',
        '--plan=copy city into the contact',
      ),
    ).toBe(
      'begun scope find-the-drop, in hand: Find where the city is lost between the form and the welcome mail\n  part of: the unit (filled in: no scope is in hand)\n  plan: 2 lines\n  chain: the unit > find-the-drop\nnext: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)\n',
    );
    expect(await ok(sb, 'plan', 'add', 'signup-city', 'find-the-drop', '--line=test the welcome mail')).toBe(
      'plan of find-the-drop: 1 line added\n  1. [ ] find where the city is dropped\n  2. [ ] copy city into the contact\n  3. [ ] test the welcome mail\nnext: tick a line when its step is done (ctx unit plan tick signup-city --line=N)\n',
    );
    expect(await ok(sb, 'plan', 'tick', 'signup-city', 'find-the-drop', '--line=1,2')).toBe(
      'plan of find-the-drop: ticked 1, 2\n  1. [x] find where the city is dropped\n  2. [x] copy city into the contact\n  3. [ ] test the welcome mail\nnext: the next line: test the welcome mail\n',
    );
    expect(await ok(sb, 'plan', 'tick', 'signup-city', 'find-the-drop', '--line=1')).toBe(
      'line 1 of find-the-drop is ticked already; nothing changes\n',
    );
    expect(
      await ok(
        sb,
        'scope',
        'update',
        'unit#signup-city/scope/find-the-drop',
        '--part=plan',
        '--line=2',
        '--set=unticked',
        '--wrong=the line was ticked by mistake',
      ),
    ).toBe(
      'updated unit#signup-city/scope/find-the-drop, part plan: it was wrong: the line was ticked by mistake\n  before: [x] copy city into the contact\n  now: [ ] copy city into the contact\n  the trace keeps the whole piece as it stood\nnext: carry on\n',
    );
    const stored = readUnitRecord(sb, 'signup-city/scope/find-the-drop');
    expect(stored).toContain(
      'plan ::\n  [x] find where the city is dropped\n  [ ] copy city into the contact\n  [ ] test the welcome mail\n',
    );
    expect(stored).toContain('status: "in_hand"\npart_of: "unit#signup-city"\ntitle: "find-the-drop"\n');
    expect(stored).toContain('_change: "wrong"\n_version: "4"\n');
  });

  it('scope turn-to, park, drop, reopen, and conclude answer as pinned and leave old state in history', async () => {
    const sb = fresh('scope-acts');
    await ok(sb, 'begin', 'garden-sensors', '--objective=Sensors');
    await ok(sb, 'scope', 'begin', 'garden-sensors', 'solar-power', '--objective=Run the board on a small solar panel', '--later', '--part-of=none');
    await ok(sb, 'scope', 'begin', 'garden-sensors', 'wire-sensors', '--objective=Wire the sensors');
    expect(await ok(sb, 'scope', 'turn-to', 'garden-sensors', 'solar-power')).toBe(
      'solar-power is in hand: Run the board on a small solar panel\n  chain: nothing > solar-power\n  also in hand: wire-sensors; park one when you leave it for a while (ctx unit scope park)\nnext: work in it\n',
    );
    expect(await ok(sb, 'scope', 'park', 'garden-sensors', 'wire-sensors')).toBe(
      'parked wire-sensors: it is waiting again, not finished\n  its line will read: Wire the sensors\nnext: carry on in what is in hand\n',
    );
    expect(await ok(sb, 'scope', 'drop', 'garden-sensors', 'wire-sensors', '--why=the human files it later')).toBe(
      'dropped scope wire-sensors: the human files it later\n  its address still answers, dropped and why\nnext: carry on in what is in hand\n',
    );
    expect(await ok(sb, 'scope', 'reopen', 'garden-sensors', 'wire-sensors', '--changed=the human picks it up now')).toBe(
      'reopened wire-sensors, changed: the human picks it up now\n  it is waiting; its drop stays in its history\nnext: it comes in hand when work lands in it, or by ctx unit scope turn-to\n',
    );
    expect(await ok(sb, 'scope', 'conclude', 'garden-sensors', 'solar-power', '--outcome=Run the board on a small solar panel')).toBe(
      'concluded solar-power: Run the board on a small solar panel\nnext: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)\n',
    );
    const stored = readUnitRecord(sb, 'garden-sensors/scope/wire-sensors');
    expect(stored).toContain('status: "waiting"\n');
    expect(stored).toContain('dropped_why: "the human files it later"\n');
    expect(stored).toContain('_change: "changed"\n');

    await ok(sb, 'begin', 'pocket-unit', '--objective=Pocket work');
    await ok(sb, 'scope', 'begin', 'pocket-unit', 'solo', '--objective=Solo work');
    expect(await ok(sb, 'scope', 'park', 'pocket-unit')).toBe(
      'parked solo: it is waiting again, not finished\n  its line will read: Solo work\nnext: carry on in what is in hand\n',
    );
    await ok(sb, 'scope', 'turn-to', 'pocket-unit', 'solo');
    expect(await ok(sb, 'scope', 'drop', 'pocket-unit', '--why=not needed')).toBe(
      'dropped scope solo (filled in: the scope in hand): not needed\n  its address still answers, dropped and why\nnext: carry on in what is in hand\n',
    );
  });

  it('scope update answers before and now, lists what refers to it when a finding names it, and accepts a concluded scope', async () => {
    const sb = fresh('scope-update');
    await ok(sb, 'begin', 'team-handbook', '--objective=Handbook');
    await ok(sb, 'scope', 'begin', 'team-handbook', 'leave-policy', '--objective=Write the leave section');
    plantUnitRecord(
      sb,
      'team-handbook/finding/LEAVE_RULE',
      'statement: "leave is written for freelancers too"\nsettled_in: "unit#team-handbook/scope/leave-policy"\nstatus: "stands"\n_born: "2026-12-25T09:02:00.000003Z"\n_changed: "2026-12-25T09:02:00.000003Z"\n_change: "not_said"\n_version: "1"\n',
    );
    expect(
      await ok(
        sb,
        'scope',
        'update',
        'team-handbook',
        'leave-policy',
        '--part=objective',
        '--set=Write the leave section for freelancers too',
        '--changed=the human: freelancers get leave too',
      ),
    ).toBe(
      'updated unit#team-handbook/scope/leave-policy, part objective: changed: the human: freelancers get leave too\n  before: Write the leave section\n  now: Write the leave section for freelancers too\n  the trace keeps the whole piece as it stood\n  what refers to it: unit#team-handbook/finding/LEAVE_RULE\nnext: carry on\n',
    );
    expect(
      await ok(
        sb,
        'scope',
        'update',
        'team-handbook',
        'leave-policy',
        '--part=objective',
        '--set=Write the leave section for freelancers too',
        '--changed=the human: freelancers get leave too',
      ),
    ).toBe(
      'unchanged unit#team-handbook/scope/leave-policy, part objective: nothing changes\n  before: Write the leave section for freelancers too\n  now: Write the leave section for freelancers too\n  what refers to it: unit#team-handbook/finding/LEAVE_RULE\nnext: carry on\n',
    );
    await ok(sb, 'scope', 'conclude', 'team-handbook', 'leave-policy', '--outcome=Written');
    expect(
      await ok(
        sb,
        'scope',
        'update',
        'team-handbook',
        'leave-policy',
        '--part=objective',
        '--set=More',
        '--changed=now different',
      ),
    ).toContain('updated unit#team-handbook/scope/leave-policy, part objective: changed: now different\n');
    expect(readUnitRecord(sb, 'team-handbook/scope/leave-policy')).toContain('status: "concluded"\n');
  });
});

describe.concurrent('ctx unit load on a record drawer', () => {
  it('load prints the record sections in order with the one rhythm line and no RHYTHM block, and answers JSON data', async () => {
    const sb = fresh('load-main');
    plantRhythms(sb);
    await ok(sb, 'begin', 'signup-city', '--objective=The welcome mail greets a reader with the city typed on the signup form', '--note=The form posts city, but the subscribe handler copies only name and email', '--rhythm=probe 1 OPEN');
    await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=Find where the city is lost', '--plan=find where the city is dropped');
    await ok(sb, 'scope', 'begin', 'signup-city', 'unsubscribe-name', '--objective=The unsubscribe page greets the reader by name', '--later', '--part-of=none');
    const out = await ok(sb, 'load', 'signup-city');
    expect(out).toContain('LOAD COMPLETE: pages 1/1\n');
    expect(out).toContain(
      '[load signup-city | state | page 1/1 | from state]\nunit signup-city: The welcome mail greets a reader with the city typed on the signup form\n  status: active; part of: nothing\nnext: the unit > find-the-drop\nIN HAND\n  find-the-drop (part of the unit): Find where the city is lost\n    plan:\n      1. [ ] find where the city is dropped\nWAITING (one line each)\n  unsubscribe-name (part of nothing): The unsubscribe page greets the reader by name\nABOUT NO SCOPE\n  note n1: The form posts city, but the subscribe handler copies only name and email\nFINDINGS\n  none\nrhythm: rhythm in force: probe at 1 OPEN; next gate: 2 CLOSE: the workspace probe close gate\nload complete: pages 1/1\n',
    );
    expect(out).not.toContain('RHYTHM');
    expect(out).not.toContain('CORRECTED SINCE');
    const json = await ok(sb, 'load', 'signup-city', '--json');
    expect(json.endsWith('\n')).toBe(true);
    const data = JSON.parse(json);
    expect(data.unit).toBe('signup-city');
    expect(data.status).toBe('active');
    expect(data.next).toBe('the unit > find-the-drop');
    expect(data.in_hand.map((s: { slug: string }) => s.slug)).toEqual(['find-the-drop']);
    expect(data.in_hand[0].plan).toEqual([{ text: 'find where the city is dropped', ticked: false }]);
    expect(data.waiting.map((s: { slug: string }) => s.slug)).toEqual(['unsubscribe-name']);
    expect(data.rhythm).toBe('rhythm in force: probe at 1 OPEN; next gate: 2 CLOSE: the workspace probe close gate');
  });

  it('load pages on the block budget, reads a lane brief and handed from, and refuses missing unit, page, and lane as pinned', async () => {
    const sb = fresh('load-pages');
    await ok(sb, 'begin', 'signup-city', '--objective=Big unit');
    const lines = Array.from({ length: 300 }, (_, i) => `--plan=first line ${i + 1}`);
    const more = Array.from({ length: 300 }, (_, i) => `--plan=second line ${i + 1}`);
    await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=First big scope', ...lines);
    await ok(sb, 'scope', 'begin', 'signup-city', 'second-scope', '--later', '--part-of=none', '--objective=Second big scope', ...more);
    await ok(sb, 'scope', 'turn-to', 'signup-city', 'second-scope');
    const first = await ok(sb, 'load', 'signup-city', '1');
    expect(first).toContain('LOAD INCOMPLETE (page 1 of 2): keep calling until a page reads complete');
    expect(first).toContain('keep reading: ctx unit load signup-city 2 (1 pages remain)\n');
    const second = await ok(sb, 'load', 'signup-city', '2');
    expect(second).toContain('LOAD COMPLETE: pages 2/2\n');
    expect(second).toContain('load complete: pages 2/2\n');
    plantUnitRecord(
      sb,
      'signup-city/lane/write-export',
      'brief ::\n  goal: Do the thing\n  report: CHANGED :: what changed\n  report: TESTS :: what was run\nhanded_from: "unit#signup-city/scope/find-the-drop"\n_born: "2026-12-25T09:02:00.000003Z"\n_changed: "2026-12-25T09:02:00.000003Z"\n_change: "not_said"\n_version: "1"\n',
    );
    expect(await ok(sb, 'load', 'signup-city', '--lane=write-export')).toContain(
      'lane write-export of unit signup-city: Do the thing\n  report sections: CHANGED, TESTS\nHANDED FROM find-the-drop: First big scope\nFINDINGS\n  none\n',
    );
    await refused(
      sb,
      ['load', 'ghost'],
      'refused: load: unit ghost names nothing; check the name (ctx unit list)\n',
    );
    await refused(
      sb,
      ['load', 'signup-city', '0'],
      'refused: load: page 0 is not a page of unit signup-city; read from 1 (ctx unit load signup-city 1)\n',
    );
    await refused(
      sb,
      ['load', 'signup-city', '--lane=absent'],
      'refused: load: lane absent names nothing in unit signup-city\n',
    );
  });
});

describe.concurrent('round two reads and load fixes on a record drawer', () => {
  it('load rides a referenced unit in as scope lines and finding first lines', async () => {
    const sb = fresh('load-ref-units');
    await ok(sb, 'begin', 'main-unit', '--objective=Main unit');
    await ok(sb, 'begin', 'team-handbook', '--objective=House handbook');
    await ok(sb, 'scope', 'begin', 'team-handbook', 'style-guide', '--objective=Follow the house style', '--later', '--part-of=none');
    await ok(sb, 'finding', 'settle', 'team-handbook', 'STYLE', '--statement=The style guide is settled', '--reason=the human said so', '--in=style-guide');
    await ok(sb, 'update', 'main-unit', '--part=ref_units', '--set=unit#team-handbook', '--changed=linked the handbook');
    const out = await ok(sb, 'load', 'main-unit');
    expect(out).toContain('WRITE SCOPE: unit main-unit + repos: []; referenced units: team-handbook (READ-ONLY)\n');
    expect(out).toContain(
      'REFERENCED team-handbook (read only)\n  unit#team-handbook/scope/style-guide: Follow the house style\n  unit#team-handbook/finding/STYLE: The style guide is settled\n',
    );
    const json = JSON.parse(await ok(sb, 'load', 'main-unit', '--json'));
    expect(json.ref_units).toHaveLength(1);
    expect(json.ref_units[0].unit).toBe('team-handbook');
    const plain = await ok(sb, 'begin', 'solo-unit', '--objective=Solo unit');
    expect(plain).toContain('begun unit solo-unit');
    const solo = await ok(sb, 'load', 'solo-unit');
    expect(solo).toContain('WRITE SCOPE: unit solo-unit + repos: []; referenced units: none\n');
  });

  it('a handback wait from another unit shows in NEW FROM OUTSIDE until the owner acts', async () => {
    const sb = fresh('load-handback');
    await ok(sb, 'begin', 'parent-unit', '--objective=Parent unit');
    await ok(sb, 'scope', 'begin', 'parent-unit', 'order-work', '--objective=Order work');
    await ok(sb, 'begin', 'child-unit', '--objective=Child unit', '--part-of=unit#parent-unit/scope/order-work');
    await ok(sb, 'close', 'child-unit', '--outcome=done');
    const out = await ok(sb, 'load', 'parent-unit');
    expect(out).toContain('NEW FROM OUTSIDE (shown until you act there)\n  order-work: handback on w1 (on unit child-unit), ');
    expect(out).toContain('read at unit#child-unit');
    await ok(sb, 'scope', 'update', 'parent-unit', 'order-work', '--part=objective', '--add=, acted on', '--changed=acted there');
    expect(await ok(sb, 'load', 'parent-unit')).not.toContain('NEW FROM OUTSIDE');
  });

  it('events of one minute order by full time before key', async () => {
    const sb = fresh('events-order');
    plantUnitRecord(
      sb,
      'u',
      'title: "u"\nobjective: "Unit"\nstatus: "active"\n_born: "2026-12-15T10:00:00.000000Z"\n_changed: "2026-12-15T10:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    plantUnitRecord(
      sb,
      'u/scope/s',
      'objective: "Scope"\nstatus: "in_hand"\npart_of: "unit#u"\ntitle: "s"\n_born: "2026-12-15T10:00:01.000001Z"\n_changed: "2026-12-15T10:00:01.000001Z"\n_change: "not_said"\n_version: "1"\n',
    );
    plantUnitRecord(
      sb,
      'u/note/n',
      'text: "A note"\nstatus: "in_front"\n_born: "2026-12-15T10:00:01.000002Z"\n_changed: "2026-12-15T10:00:01.000002Z"\n_change: "not_said"\n_version: "1"\n',
    );
    expect(await ok(sb, 'events', 'u')).toBe(
      'events of u in order of time:\n  2026-12-15 10:00 UTC unit begun: Unit\n  2026-12-15 10:00 UTC scope s begun: Scope\n  2026-12-15 10:00 UTC note n: A note\n',
    );
  });

  it('a withdrawn finding leaves the load FINDINGS front while its address answers status and why', async () => {
    const sb = fresh('withdrawn-load');
    await ok(sb, 'begin', 'u', '--objective=U');
    await ok(sb, 'scope', 'begin', 'u', 's', '--objective=S');
    await ok(sb, 'finding', 'settle', 'u', 'KEEP', '--statement=Kept rule', '--reason=because', '--in=s');
    await ok(sb, 'finding', 'settle', 'u', 'GONE', '--statement=Gone rule', '--reason=because', '--in=s');
    await ok(sb, 'finding', 'withdraw', 'u', 'GONE', '--why=settled too early');
    const out = await ok(sb, 'load', 'u');
    expect(out).toContain('FINDINGS\n  KEEP: Kept rule\n');
    expect(out).not.toContain('Gone rule');
    expect(out).not.toContain('GONE');
    const got = await ok(sb, 'get', 'unit#u/finding/GONE');
    expect(got).toContain('status: withdrawn: settled too early');
    const listed = await ok(sb, 'finding', 'list', 'u');
    expect(listed).toContain('KEEP: Kept rule');
    expect(listed).toContain('GONE: Gone rule');
    expect(listed).toContain('status: withdrawn: settled too early');
    const activeList = await ok(sb, 'finding', 'list', 'u', '--active-only');
    expect(activeList).toContain('KEEP: Kept rule');
    expect(activeList).not.toContain('GONE');
  });

  it('scope update refuses outcome and dropped_why unless the scope status matches', async () => {
    const sb = fresh('scope-update-gate');
    await ok(sb, 'begin', 'u', '--objective=U');
    await ok(sb, 'scope', 'begin', 'u', 'waiting-one', '--objective=Waiting', '--later', '--part-of=none');
    await refused(
      sb,
      ['scope', 'update', 'u', 'waiting-one', '--part=outcome', '--set=Done', '--changed=why'],
      'refused: scope update: an outcome is set only when a scope is concluded; conclude the scope (ctx unit scope conclude u waiting-one --outcome="...")\n',
    );
    await refused(
      sb,
      ['scope', 'update', 'u', 'waiting-one', '--part=dropped_why', '--set=why', '--changed=why'],
      'refused: scope update: a drop reason is set only when a scope is dropped; drop the scope (ctx unit scope drop u waiting-one --why="...")\n',
    );
    await ok(sb, 'scope', 'begin', 'u', 'done-one', '--objective=Done');
    await ok(sb, 'scope', 'conclude', 'u', 'done-one', '--outcome=Outcome');
    expect(
      await ok(sb, 'scope', 'update', 'u', 'done-one', '--part=outcome', '--set=Better outcome', '--wrong=misread'),
    ).toContain('updated unit#u/scope/done-one, part outcome: it was wrong: misread\n');
    await ok(sb, 'scope', 'begin', 'u', 'drop-one', '--objective=Drop', '--later', '--part-of=none');
    await ok(sb, 'scope', 'drop', 'u', 'drop-one', '--why=not needed');
    expect(
      await ok(sb, 'scope', 'update', 'u', 'drop-one', '--part=dropped_why', '--set=better why', '--changed=clearer'),
    ).toContain('updated unit#u/scope/drop-one, part dropped_why: changed: clearer\n');
    await refused(
      sb,
      ['scope', 'update', 'u', 'drop-one', '--part=outcome', '--set=Done', '--changed=why'],
      'refused: scope update: an outcome is set only when a scope is concluded; conclude the scope (ctx unit scope conclude u drop-one --outcome="...")\n',
    );
  });
});
