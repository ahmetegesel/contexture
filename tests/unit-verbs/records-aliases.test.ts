import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { lane, plantRhythms, run, unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord, readUnitRecord } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `recalias-${label}`);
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

const okLane = async (sb: string, ...args: string[]) => {
  const r = await lane(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
};

async function base(label: string): Promise<string> {
  const sb = fresh(label);
  await ok(sb, 'begin', 'welcome-city', '--objective=Ship the welcome mail');
  await ok(sb, 'scope', 'begin', 'welcome-city', 'find-the-drop', '--objective=Find the city');
  return sb;
}

describe.concurrent('today verbs as quiet aliases over the record commands', () => {
  it('bootstrap fills repos at birth, objective and refs map to unit update parts with not_said, and stamp, audit, refresh answer one line', async () => {
    const sb = fresh('unit');
    expect(await ok(sb, 'bootstrap', 'welcome-city', 'Ship the welcome mail', 'repo-a,repo-b')).toBe(
      'begun unit welcome-city: Ship the welcome mail\nnext: begin a scope (ctx unit scope begin welcome-city <name> --objective=...)\n',
    );
    const born = readUnitRecord(sb, 'welcome-city');
    expect(born).toContain('repos: "repo-a"\nrepos: "repo-b"\n');
    await ok(sb, 'bootstrap', 'other-unit', 'Other unit');
    expect(await ok(sb, 'objective', 'welcome-city', 'Ship the welcome mail well')).toBe(
      'updated unit#welcome-city, part objective: not said\n  before: Ship the welcome mail\n  now: Ship the welcome mail well\n  the trace keeps the whole piece as it stood\nnext: carry on\n',
    );
    expect(await ok(sb, 'refs', 'welcome-city', 'other-unit')).toBe(
      'updated unit#welcome-city, part ref_units: not said\n  before: none\n  now: unit#other-unit\n  the trace keeps the whole piece as it stood\nnext: carry on\n',
    );
    expect(readUnitRecord(sb, 'welcome-city')).toContain('_change: "not_said"\n');
    expect(await ok(sb, 'refs', 'welcome-city')).toContain('  now: none\n');
    expect(await ok(sb, 'stamp', 'welcome-city')).toBe(
      'ctx unit stamp is gone: the stamp is the --rhythm flag on an act that writes into the unit, and ctx rhythm current welcome-city names where it stands; carry on (ctx rhythm current welcome-city)\n',
    );
    expect(await ok(sb, 'audit', 'welcome-city')).toBe(
      'ctx unit audit is gone: checks live at the command that can put a thing right, and the unit audit is no more; carry on (ctx unit check welcome-city)\n',
    );
    expect(await ok(sb, 'refresh', 'welcome-city')).toBe(
      "ctx unit refresh is gone: no refresh sweep; a conclusion's answer is the last look and the plan is tidied before a context ends; carry on (ctx unit load welcome-city)\n",
    );
  });

  it('task add, update, start, complete, reopen, drop, list, and show map to scope acts with not_said', async () => {
    const sb = await base('task');
    const added = await ok(
      sb,
      'task',
      'add',
      'welcome-city',
      'choose-greeting',
      '--objective=Choose the greeting',
      '--criteria=the mail greets by name',
      '--desc=the description from the old call',
      '--details=the details from the old call',
    );
    expect(added).toContain('begun scope choose-greeting, in hand: Choose the greeting\n');
    expect(added).toContain('updated unit#welcome-city/scope/choose-greeting, part description: not said\n');
    expect(added).toContain('updated unit#welcome-city/scope/choose-greeting, part details: not said\n');
    const stored = readUnitRecord(sb, 'welcome-city/scope/choose-greeting');
    expect(stored).toContain('description: "the description from the old call"\n');
    expect(stored).toContain('details: "the details from the old call"\n');
    expect(stored).toContain('criteria: "the mail greets by name"\n');

    await ok(sb, 'scope', 'begin', 'welcome-city', 'later-one', '--objective=Later one', '--later', '--part-of=none');
    expect(await ok(sb, 'task', 'start', 'welcome-city', 'later-one')).toContain('later-one is in hand: Later one\n');
    const updated = await ok(
      sb,
      'task',
      'update',
      'welcome-city',
      'choose-greeting',
      '--objective=Choose the greeting twice',
      '--desc=a second description',
    );
    expect(updated).toContain('updated unit#welcome-city/scope/choose-greeting, part objective: not said\n');
    expect(updated).toContain('updated unit#welcome-city/scope/choose-greeting, part description: not said\n');
    expect(readUnitRecord(sb, 'welcome-city/scope/choose-greeting')).toContain('objective: "Choose the greeting twice"\n');

    const completed = await ok(sb, 'task', 'complete', 'welcome-city', 'choose-greeting', '--evidence=The greeting is chosen');
    expect(completed).toContain('criteria shown met: not said\n');
    expect(completed).toContain('concluded choose-greeting');
    const done = readUnitRecord(sb, 'welcome-city/scope/choose-greeting');
    expect(done).toContain('status: "concluded"\n');
    expect(done).toContain('outcome: "The greeting is chosen"\n');

    expect(await ok(sb, 'task', 'reopen', 'welcome-city', 'later-one')).toContain(
      'parked later-one: it is waiting again, not finished\n',
    );
    await refused(
      sb,
      ['task', 'reopen', 'welcome-city', 'later-one'],
      'refused: scope reopen: later-one is waiting; only a concluded or dropped scope reopens\n',
    );
    expect(await ok(sb, 'task', 'reopen', 'welcome-city', 'choose-greeting')).toBe(
      'reopened choose-greeting: not said\n  it is in hand; its outcome stays in its history\nnext: work in it\n',
    );

    await ok(sb, 'scope', 'begin', 'welcome-city', 'unsubscribe-name', '--objective=The unsubscribe page', '--later', '--part-of=none');
    expect(await ok(sb, 'task', 'drop', 'welcome-city', 'unsubscribe-name')).toBe(
      'dropped scope unsubscribe-name: not said\n  its address still answers, dropped and why\nnext: carry on in what is in hand\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/scope/unsubscribe-name')).toContain('dropped_why: "not_said"\n');

    const json = JSON.parse(await ok(sb, 'task', 'list', 'welcome-city', '--status=progress', '--json'));
    expect(json.unit).toBe('welcome-city');
    expect(json.scopes.map((s: { slug: string }) => s.slug)).toContain('choose-greeting');
    const plain = await ok(sb, 'task', 'list', 'welcome-city', '--status=progress');
    expect(plain).toContain('IN HAND\n');
    expect(plain).toContain('choose-greeting');

    const shown = await ok(sb, 'task', 'show', 'welcome-city', 'choose-greeting');
    expect(shown).toContain('unit#welcome-city/scope/choose-greeting: Choose the greeting twice');
    const shownJson = JSON.parse(await ok(sb, 'task', 'show', 'welcome-city', 'choose-greeting', '--json'));
    expect(shownJson.slug ?? shownJson.scope?.slug ?? shownJson.name).toBe('choose-greeting');
  });

  it('finding add, supersede, drop, show, list, and update map old flags with not_said and the old/new split', async () => {
    const sb = await base('finding');
    plantRhythms(sb);
    await ok(sb, 'scope', 'begin', 'welcome-city', 'greeting', '--objective=The greeting');
    plantUnitRecord(
      sb,
      'welcome-city/finding/OLD_ONE',
      'statement: "The old statement"\nreason: "the old reason"\nsettled_in: "unit#welcome-city/scope/greeting"\nstatus: "stands"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    expect(await ok(sb, 'finding', 'add', 'welcome-city', 'CITY_OPTIONAL', '--summary=City stays optional')).toBe(
      'settled CITY_OPTIONAL: City stays optional\n  settled in greeting (filled in: the scope in hand)\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/finding/CITY_OPTIONAL')).toContain('reason: "not_said"\n');
    expect(
      await ok(sb, 'finding', 'supersede', 'welcome-city', 'OLD_ONE', 'NEW_ONE', '--summary=A new statement'),
    ).toContain('settled NEW_ONE, replacing OLD_ONE: A new statement\n');
    expect(readUnitRecord(sb, 'welcome-city/finding/NEW_ONE')).toContain('reason: "not_said"\n');
    expect(await ok(sb, 'finding', 'drop', 'welcome-city', 'CITY_OPTIONAL')).toContain(
      'withdrew CITY_OPTIONAL: not said\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/finding/CITY_OPTIONAL')).toContain('withdrawn_why: "not_said"\n');
    expect(await ok(sb, 'finding', 'show', 'welcome-city', 'NEW_ONE')).toContain(
      'unit#welcome-city/finding/NEW_ONE: A new statement',
    );
    expect(await ok(sb, 'finding', 'list', 'welcome-city')).toContain('FINDINGS\n');
    const flist = JSON.parse(await ok(sb, 'finding', 'list', 'welcome-city', '--json'));
    expect(flist.findings.length).toBeGreaterThan(0);

    expect(
      await ok(sb, 'finding', 'update', 'welcome-city', 'NEW_ONE', '--summary=A new statement twice', '--rhythm=probe 1 OPEN'),
    ).toBe(
      'updated unit#welcome-city/finding/NEW_ONE, part statement: not said\n  before: A new statement\n  now: A new statement twice\n  the trace keeps the whole piece as it stood\n  what refers to it: unit#welcome-city/finding/OLD_ONE\nnext: carry on\nnext gate: 2 CLOSE: the workspace probe close gate\n',
    );
    expect(readUnitRecord(sb, 'welcome-city')).toContain('rhythm_stamp ::\n  name: "probe"\n  step: "1"\n  gate: "OPEN"\n');
    const joined = await ok(
      sb,
      'finding',
      'update',
      'welcome-city',
      'NEW_ONE',
      '--summary=A new statement joined',
      '--part=reason',
      '--set=a joined reason',
      '--changed=the reason is now known',
    );
    expect(joined).toContain('updated unit#welcome-city/finding/NEW_ONE, part statement: not said\n');
    expect(joined).toContain('updated unit#welcome-city/finding/NEW_ONE, part reason: changed: the reason is now known\n');
    expect(readUnitRecord(sb, 'welcome-city/finding/NEW_ONE')).toContain('reason: "a joined reason"\n');
    await refused(
      sb,
      ['finding', 'update', 'welcome-city', 'NEW_ONE', '--part=statement', '--set=x'],
      'refused: finding update: say whether it changed or was wrong, with why; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong\n',
    );
  });

  it('entry show, list, and closure read entries; record becomes note add with old-flag refusals', async () => {
    const sb = await base('entry');
    plantUnitRecord(
      sb,
      'welcome-city/entry/2026-10-02-boot-a1',
      'what: "Boot at A1: unit begun"\ndate: "2026-10-02"\nperiod: "A1"\ngroup: "boot"\nknowledge: "false"\nstanding: "in_front"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    expect(await ok(sb, 'entry', 'show', 'welcome-city', '2026-10-02-boot-a1')).toContain(
      'unit#welcome-city/entry/2026-10-02-boot-a1: Boot at A1: unit begun',
    );
    expect(await ok(sb, 'entry', 'closure', 'welcome-city', '2026-10-02-boot-a1')).toContain(
      'unit#welcome-city/entry/2026-10-02-boot-a1',
    );
    expect(await ok(sb, 'entry', 'list', 'welcome-city', '--anchor=A1')).toBe(
      '2026-10-02-boot-a1 [boot]: Boot at A1: unit begun\n',
    );
    const listJson = JSON.parse(await ok(sb, 'entry', 'list', 'welcome-city', '--group=boot', '--json'));
    expect(listJson.entries.map((e: { slug: string }) => e.slug)).toEqual(['2026-10-02-boot-a1']);

    expect(await ok(sb, 'record', 'welcome-city', '--what=The form posts city')).toBe(
      'noted n1, about no scope\n  about no scope it stays in front until a finding digests it or you let it go\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n',
    );
    await refused(
      sb,
      ['record', 'welcome-city', '--what=x', '--thread=the human'],
      'refused: record: --thread is gone; open a wait instead (ctx unit wait on welcome-city --on=<whom> --for=<what> --about=<scope>)\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/note/n1')).toContain('standing: "in_front"\n');
  });

  it('board answers as load page 1, transfer refuses, refs-to aliases refers, and get accepts the old task path', async () => {
    const sb = await base('reads');
    await ok(sb, 'scope', 'begin', 'welcome-city', 'other-scope', '--objective=Other scope', '--later', '--part-of=none');
    const board = await ok(sb, 'board', 'welcome-city');
    const load = await ok(sb, 'load', 'welcome-city');
    expect(board).toBe(load);
    await refused(
      sb,
      ['transfer', 'welcome-city', 'other-unit', '--task=find-the-drop'],
      'refused: transfer is retired; let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop) and write it in the right one (ctx unit note add, ctx unit scope begin, ctx unit finding settle) in one command (+), or leave it where it is\n',
    );
    expect(await ok(sb, 'refs-to', 'welcome-city')).toBe(
      'what refers to unit#welcome-city:\n  unit#welcome-city/scope/find-the-drop\n',
    );
    const old = await ok(sb, 'get', 'welcome-city/task/find-the-drop');
    const address = await ok(sb, 'get', 'unit#welcome-city/scope/find-the-drop');
    expect(old).toBe(address);
  });

  it('ctx lane create, record, report, and show answer the new lane acts', async () => {
    const sb = await base('lane');
    const laneFlags = [
      '--goal=Write the welcome mail',
      '--branch=the workspace checkout on the current branch',
      '--writes=mail/welcome.txt',
      '--scope=write the welcome mail; done when it greets by name',
      '--report=CHANGED :: what changed',
      '--report=TESTS :: what passed',
    ];
    const created = await okLane(sb, 'create', 'welcome-city', 'write-mail', ...laneFlags);
    expect(created).toContain('delegated lane write-mail, part of find-the-drop (filled in: the scope in hand)\n');
    expect(created).toContain('You are a dispatched subagent working lane write-mail of unit welcome-city.');
    expect(readUnitRecord(sb, 'welcome-city/lane/write-mail')).toContain('handed_from: "unit#welcome-city/scope/find-the-drop"\n');

    const recordOut = await okLane(sb, 'record', 'welcome-city', 'write-mail', '--what=Read the mail template', '--slug=first-entry');
    expect(recordOut).toBe(
      'recorded lane write-mail journal entry first-entry\n  journal address: unit#welcome-city/lane/write-mail/journal/first-entry\nnext: carry on\n',
    );

    const shownRecipe = await okLane(sb, 'show', 'welcome-city', 'write-mail', 'recipe');
    expect(shownRecipe).toContain('unit#welcome-city/lane/write-mail');
    const shownDefault = await okLane(sb, 'show', 'welcome-city', 'write-mail');
    expect(shownDefault).toContain('unit#welcome-city/lane/write-mail');

    const body = 'CHANGED :: wrote the welcome mail\n  mail/welcome.txt greets by name\nTESTS :: make test passed\n';
    const write = await run(sb, ['lane', 'report', 'welcome-city', 'write-mail'], { input: body });
    expect([write.code, write.stderr]).toEqual([0, '']);
    expect(write.stdout).toContain('unit#welcome-city/lane/write-mail/report');
    const view = await okLane(sb, 'report', 'welcome-city', 'write-mail');
    expect(view).toContain('CHANGED');
    const viewJson = JSON.parse(await okLane(sb, 'report', 'welcome-city', 'write-mail', '--json'));
    expect(viewJson.report ?? viewJson.sections ?? viewJson).toBeTruthy();
  });
});
