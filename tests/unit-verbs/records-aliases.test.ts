import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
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
      'reopened choose-greeting: not said\n  it is waiting; its outcome stays in its history\nnext: it comes in hand when work lands in it, or by ctx unit scope turn-to\n',
    );

    await ok(sb, 'scope', 'begin', 'welcome-city', 'unsubscribe-name', '--objective=The unsubscribe page', '--later', '--part-of=none');
    expect(await ok(sb, 'task', 'drop', 'welcome-city', 'unsubscribe-name')).toBe(
      'dropped scope unsubscribe-name: not said\n  its address still answers, dropped and why\nnext: carry on in what is in hand\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/scope/unsubscribe-name')).toContain('dropped_why: "not_said"\n');

    expect(readUnitRecord(sb, 'welcome-city/scope/choose-greeting')).toContain('status: "waiting"\n');
    const json = JSON.parse(await ok(sb, 'task', 'list', 'welcome-city', '--status=progress', '--json'));
    expect(json.unit).toBe('welcome-city');
    expect(json.scopes.map((s: { slug: string }) => s.slug)).toContain('find-the-drop');
    expect(json.scopes.map((s: { slug: string }) => s.slug)).not.toContain('choose-greeting');
    const plain = await ok(sb, 'task', 'list', 'welcome-city', '--status=progress');
    expect(plain).toContain('IN HAND\n');
    expect(plain).toContain('find-the-drop');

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
    const showOne = await ok(sb, 'finding', 'show', 'welcome-city', 'NEW_ONE');
    expect(showOne).toContain('unit#welcome-city/finding/NEW_ONE: A new statement');
    expect(showOne).toContain('why: not said\n');
    expect(showOne).not.toContain('not_said');
    const showJson = await ok(sb, 'finding', 'show', 'welcome-city', 'NEW_ONE', '--json');
    expect(showJson).not.toContain('"reason":"not_said"');
    expect(JSON.parse(showJson).reason).toBe('not said');
    const listText = await ok(sb, 'finding', 'list', 'welcome-city');
    expect(listText).toContain('FINDINGS\n');
    expect(listText).toContain('why: not said\n');
    expect(listText).not.toContain('not_said');
    const listJsonText = await ok(sb, 'finding', 'list', 'welcome-city', '--json');
    expect(listJsonText).not.toContain('"reason":"not_said"');
    const flist = JSON.parse(listJsonText);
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

  it('entry show, list, and closure read entries; record becomes note add with old-flag refusals, accepted uncarried flags, and ref and rhythm pass-through', async () => {
    const sb = await base('entry');
    plantRhythms(sb);
    plantUnitRecord(
      sb,
      'welcome-city/entry/2026-10-02-boot-a1',
      'what: "Boot at A1: unit begun"\ndate: "2026-10-02"\nperiod: "A1"\ngroup: "boot"\nknowledge: "false"\nstatus: "in_front"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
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
    await refused(
      sb,
      ['record', 'welcome-city', '--what=x', '--thread=true'],
      'refused: record: --thread is gone; open a wait instead (ctx unit wait on welcome-city --on=<whom> --for=<what> --about=<scope>)\n',
    );
    await refused(
      sb,
      ['record', 'welcome-city', '--what=x', '--closes=2026-10-02-boot-a1 (done: closes it)'],
      'refused: record: --closes is gone; let a note go or settle a finding that digests it (ctx unit note let-go, ctx unit finding settle --digests=<note|address>)\n',
    );
    await refused(
      sb,
      ['record', 'welcome-city', '--what=x', '--supersedes=2026-10-02-boot-a1 (done: supersedes it)'],
      'refused: record: --supersedes is gone; replace the finding (ctx unit finding replace)\n',
    );
    await refused(
      sb,
      ['record', 'welcome-city', '--what=x', '--knowledge'],
      'refused: record: --knowledge is gone; settle a finding (ctx unit finding settle)\n',
    );
    expect(await ok(sb, 'record', 'welcome-city', '--what=thread none note', '--thread=none')).toBe(
      'noted n2, about no scope\n  about no scope it stays in front until a finding digests it or you let it go\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\naccepted and not carried: --thread=none\n',
    );
    expect(await ok(sb, 'record', 'welcome-city', '--what=group note', '--group=boot')).toBe(
      'noted n3, about no scope\n  about no scope it stays in front until a finding digests it or you let it go\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\naccepted and not carried: --group\n',
    );
    expect(await ok(sb, 'record', 'welcome-city', '--what=slug note', '--slug=old-slug')).toBe(
      'noted n4, about no scope\n  about no scope it stays in front until a finding digests it or you let it go\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\naccepted and not carried: --slug\n',
    );
    expect(
      await ok(sb, 'record', 'welcome-city', '--what=all three', '--thread=none', '--group=boot', '--slug=all-three'),
    ).toBe(
      'noted n5, about no scope\n  about no scope it stays in front until a finding digests it or you let it go\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\naccepted and not carried: --thread=none, --group, --slug\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/note/n1')).toContain('status: "in_front"\n');
    for (const n of ['n2', 'n3', 'n4', 'n5']) {
      const note = readUnitRecord(sb, `welcome-city/note/${n}`);
      expect(note).not.toContain('group:');
      expect(note).not.toContain('thread:');
      expect(note).not.toContain('slug:');
    }
    const passed = await ok(
      sb,
      'record',
      'welcome-city',
      '--what=ref and rhythm pass',
      '--ref=file#.contexture/config',
      '--rhythm=probe 1 OPEN',
    );
    expect(passed).toContain('noted n6, about no scope\n');
    expect(passed).toContain('next gate: 2 CLOSE: the workspace probe close gate\n');
    expect(readUnitRecord(sb, 'welcome-city/note/n6')).toContain('ref: "file#.contexture/config"\n');
    expect(readUnitRecord(sb, 'welcome-city')).toContain('rhythm_stamp ::\n  name: "probe"\n  step: "1"\n  gate: "OPEN"\n');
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
      'refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command\n',
    );
    await ok(sb, 'begin', 'other-unit', '--objective=Other unit');
    await ok(sb, 'note', 'add', 'welcome-city', '--what=a thing in the wrong unit');
    await ok(sb, 'note', 'let-go', 'welcome-city', 'n1', '--why=it belongs in other-unit');
    expect(await ok(sb, 'note', 'add', 'other-unit', '--what=a thing in the right unit')).toContain('noted n1');
    expect(await unit(sb, 'transfer', 'welcome-city', 'other-unit', '--task=find-the-drop')).toMatchObject({
      code: 1,
      stdout: '',
    });
    expect(await ok(sb, 'refs-to', 'welcome-city')).toBe(
      'what refers to unit#welcome-city:\n  unit#welcome-city/scope/find-the-drop\n',
    );
    const old = await ok(sb, 'get', 'welcome-city/task/find-the-drop');
    const address = await ok(sb, 'get', 'unit#welcome-city/scope/find-the-drop');
    expect(old).toBe(address);
  });

  it('transfer refusal teaches the write first and both commands land in that order without losing the thing', async () => {
    const sb = await base('xfer-order');
    await ok(sb, 'scope', 'begin', 'welcome-city', 'about-scope', '--objective=About scope');
    await ok(sb, 'begin', 'other-unit', '--objective=Other unit');
    await ok(sb, 'note', 'add', 'welcome-city', '--what=a thing to move', '--about=about-scope');
    const refusal = await unit(sb, 'transfer', 'welcome-city', 'other-unit', '--task=find-the-drop');
    expect(refusal.code).toBe(1);
    const text = refusal.stderr;
    expect(text).toBe(
      'refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command\n',
    );
    expect(text.indexOf('ctx unit note add')).toBeLessThan(text.indexOf('ctx unit note let-go'));
    expect(text).toContain('two writes, each its own command');
    // the write runs first: when it refuses, the note stays in front in its own unit, never lost
    const failedWrite = await unit(sb, 'note', 'add', 'other-unit', '--what=a thing to move', '--about=about-scope');
    expect(failedWrite.code).toBe(1);
    expect(failedWrite.stderr).toContain('about-scope names nothing in unit other-unit');
    expect(await ok(sb, 'load', 'welcome-city')).toContain('n1: a thing to move');
    // both commands the refusal teaches parse and land, in that order
    expect(await ok(sb, 'note', 'add', 'other-unit', '--what=a thing to move')).toContain('noted n1');
    expect(await ok(sb, 'note', 'let-go', 'welcome-city', 'n1', '--why=it belongs in other-unit')).toContain('let go n1');
    expect(await ok(sb, 'load', 'welcome-city')).not.toContain('a thing to move');
    expect(await ok(sb, 'load', 'other-unit')).toContain('n1: a thing to move');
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
    const shownDefault = await run(sb, ['lane', 'show', 'welcome-city', 'write-mail']);
    expect([shownDefault.code, shownDefault.stdout, shownDefault.stderr]).toEqual([
      1,
      '',
      'refused: get: lane report unit#welcome-city/lane/write-mail/report is not written yet; write it (ctx unit lane report welcome-city write-mail)\n',
    ]);

    const body = 'CHANGED :: wrote the welcome mail\n  mail/welcome.txt greets by name\nTESTS :: make test passed\nLEFT_ON_DISK :: none\n';
    const write = await run(sb, ['lane', 'report', 'welcome-city', 'write-mail'], { input: body });
    expect([write.code, write.stderr]).toEqual([0, '']);
    expect(write.stdout).toContain('unit#welcome-city/lane/write-mail/report');
    const view = await okLane(sb, 'report', 'welcome-city', 'write-mail');
    expect(view).toContain('CHANGED');
    const viewJson = JSON.parse(await okLane(sb, 'report', 'welcome-city', 'write-mail', '--json'));
    expect(viewJson.report ?? viewJson.sections ?? viewJson).toBeTruthy();
  });

  it('ctx lane create fills the unit over two side-by-side scopes and says so, while ctx unit lane delegate refuses them', async () => {
    const sb = await base('alias-fill');
    await ok(sb, 'scope', 'begin', 'welcome-city', 'second-scope', '--objective=Second scope', '--part-of=none');
    const laneFlags = [
      '--goal=Write the welcome mail',
      '--branch=the workspace checkout on the current branch',
      '--writes=mail/welcome.txt',
      '--scope=write the welcome mail; done when it greets by name',
      '--report=CHANGED :: what changed',
      '--report=TESTS :: what passed',
    ];
    const created = await okLane(sb, 'create', 'welcome-city', 'fill-lane', ...laneFlags);
    expect(created).toContain(
      'delegated lane fill-lane, part of the unit (filled in: the unit, since two scopes were in hand side by side)\n',
    );
    expect(readUnitRecord(sb, 'welcome-city/lane/fill-lane')).toContain('handed_from: "unit#welcome-city"\n');

    const direct = await unit(sb, 'lane', 'delegate', 'welcome-city', 'direct-lane', ...laneFlags);
    expect([direct.code, direct.stdout]).toEqual([1, '']);
    expect(direct.stderr).toBe(
      'refused: lane delegate: 2 scopes are in hand side by side (find-the-drop, second-scope); name the scope it is part of (--part-of=<scope>)\n',
    );
  });

  it('joined task add and task update land one write all or nothing with joined refusal and one version and trace', async () => {
    const sb = await base('join-task');
    const added = await ok(
      sb,
      'task',
      'add',
      'welcome-city',
      'joined-scope',
      '--objective=Joined objective',
      '--desc=the joined description',
      '--details=the joined details',
    );
    expect(added).toContain('3 acts landed as one write\n');
    const born = readUnitRecord(sb, 'welcome-city/scope/joined-scope');
    expect(born).toContain('description: "the joined description"\n');
    expect(born).toContain('details: "the joined details"\n');
    expect(born).toContain('_version: "1"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/scope/joined-scope/1.md'))).toBe(false);

    const addFail = await unit(
      sb,
      'task',
      'add',
      'welcome-city',
      'failed-scope',
      '--objective=Should not land',
      '--desc=no description lands',
      '--refs=file#missing',
    );
    expect([addFail.code, addFail.stdout]).toEqual([1, '']);
    expect(addFail.stderr.startsWith('refused, nothing landed: ')).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'welcome-city/scope/failed-scope.md'))).toBe(false);

    const before = readUnitRecord(sb, 'welcome-city/scope/joined-scope');
    const updateFail = await unit(
      sb,
      'task',
      'update',
      'welcome-city',
      'joined-scope',
      '--objective=Should not change',
      '--refs=file#missing',
    );
    expect([updateFail.code, updateFail.stdout]).toEqual([1, '']);
    expect(updateFail.stderr.startsWith('refused, nothing landed: ')).toBe(true);
    expect(readUnitRecord(sb, 'welcome-city/scope/joined-scope')).toBe(before);
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/scope/joined-scope/1.md'))).toBe(false);

    const updated = await ok(
      sb,
      'task',
      'update',
      'welcome-city',
      'joined-scope',
      '--objective=Changed objective',
      '--desc=changed description',
      '--details=changed details',
    );
    expect(updated).toContain('3 acts landed as one write\n');
    const after = readUnitRecord(sb, 'welcome-city/scope/joined-scope');
    expect(after).toContain('objective: "Changed objective"\n');
    expect(after).toContain('description: "changed description"\n');
    expect(after).toContain('details: "changed details"\n');
    expect(after).toContain('_version: "2"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/scope/joined-scope/1.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/scope/joined-scope/2.md'))).toBe(false);
  });

  it('joined finding update lands one write all or nothing, stamps once, and keeps one version and trace', async () => {
    const sb = await base('join-finding');
    plantRhythms(sb);
    await ok(sb, 'scope', 'begin', 'welcome-city', 'greeting', '--objective=The greeting');
    await ok(sb, 'finding', 'add', 'welcome-city', 'F1', '--summary=First statement');
    const first = readUnitRecord(sb, 'welcome-city/finding/F1');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/finding/F1/1.md'))).toBe(false);

    const oldBadRef = await unit(
      sb,
      'finding',
      'update',
      'welcome-city',
      'F1',
      '--summary=Second statement',
      '--ref=file#missing',
    );
    expect([oldBadRef.code, oldBadRef.stdout]).toEqual([1, '']);
    expect(oldBadRef.stderr.startsWith('refused, nothing landed: ')).toBe(true);
    expect(readUnitRecord(sb, 'welcome-city/finding/F1')).toBe(first);
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/finding/F1/1.md'))).toBe(false);

    const oldJoined = await ok(
      sb,
      'finding',
      'update',
      'welcome-city',
      'F1',
      '--summary=Second statement',
      '--ref=unit#welcome-city/scope/find-the-drop',
      '--rhythm=probe 1 OPEN',
    );
    expect(oldJoined).toContain('2 acts landed as one write\n');
    expect(oldJoined.split('next gate:').length - 1).toBe(1);
    const second = readUnitRecord(sb, 'welcome-city/finding/F1');
    expect(second).toContain('statement: "Second statement"\n');
    expect(second).toContain('_version: "2"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/finding/F1/1.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/finding/F1/2.md'))).toBe(false);
    expect(readUnitRecord(sb, 'welcome-city')).toContain('rhythm_stamp ::\n  name: "probe"\n  step: "1"\n  gate: "OPEN"\n');

    const mixedBad = await unit(
      sb,
      'finding',
      'update',
      'welcome-city',
      'F1',
      '--summary=Third statement',
      '--part=reason',
      '--set=a reason without changed',
    );
    expect([mixedBad.code, mixedBad.stdout]).toEqual([1, '']);
    expect(mixedBad.stderr.startsWith('refused, nothing landed: ')).toBe(true);
    expect(readUnitRecord(sb, 'welcome-city/finding/F1')).toBe(second);

    const mixed = await ok(
      sb,
      'finding',
      'update',
      'welcome-city',
      'F1',
      '--summary=Fourth statement',
      '--part=reason',
      '--set=the reason set with changed',
      '--changed=the reason is now known',
    );
    expect(mixed).toContain('updated unit#welcome-city/finding/F1, part statement: not said\n');
    expect(mixed).toContain('updated unit#welcome-city/finding/F1, part reason: changed: the reason is now known\n');
    expect(mixed).toContain('2 acts landed as one write\n');
    const third = readUnitRecord(sb, 'welcome-city/finding/F1');
    expect(third).toContain('statement: "Fourth statement"\n');
    expect(third).toContain('reason: "the reason set with changed"\n');
    expect(third).toContain('_version: "3"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/finding/F1/2.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/welcome-city/finding/F1/3.md'))).toBe(false);
  });

  it('task write aliases keep today --json shapes on record drawers', async () => {
    const sb = await base('json-task');
    const added = JSON.parse(
      await ok(sb, 'task', 'add', 'welcome-city', 'json-scope', '--objective=JSON objective', '--json'),
    );
    expect(Object.keys(added).sort()).toEqual(['task', 'unit']);
    expect(added.unit).toBe('welcome-city');
    expect(added.task.slug).toBe('json-scope');
    expect(added.task.status).toBe('IN_PROGRESS');
    const updated = JSON.parse(
      await ok(sb, 'task', 'update', 'welcome-city', 'json-scope', '--objective=JSON objective two', '--desc=JSON desc', '--json'),
    );
    expect(Object.keys(updated).sort()).toEqual(['task', 'unit']);
    expect(updated.task.objective).toBe('JSON objective two');
    expect(updated.task.description).toBe('JSON desc');
    await ok(sb, 'scope', 'begin', 'welcome-city', 'json-late', '--objective=JSON late', '--later', '--part-of=none');
    const started = JSON.parse(await ok(sb, 'task', 'start', 'welcome-city', 'json-late', '--json'));
    expect(Object.keys(started).sort()).toEqual(['task', 'unit']);
    expect(started.task.slug).toBe('json-late');
    expect(started.task.status).toBe('IN_PROGRESS');
    const completed = JSON.parse(
      await ok(sb, 'task', 'complete', 'welcome-city', 'json-scope', '--evidence=the evidence', '--json'),
    );
    expect(Object.keys(completed).sort()).toEqual(['receipt', 'task', 'unit']);
    expect(completed.task.status).toBe('DONE');
    expect(completed.receipt.kind).toBe('entry');
    const reopened = JSON.parse(await ok(sb, 'task', 'reopen', 'welcome-city', 'json-scope', '--json'));
    expect(Object.keys(reopened).sort()).toEqual(['task', 'unit']);
    expect(reopened.task.slug).toBe('json-scope');
    const dropped = JSON.parse(await ok(sb, 'task', 'drop', 'welcome-city', 'json-late', '--json'));
    expect(Object.keys(dropped).sort()).toEqual(['receipt', 'slug', 'unit']);
    expect(dropped.slug).toBe('json-late');
    expect(dropped.receipt.kind).toBe('entry');
  });

  it('finding write aliases keep today --json shapes including finding update old and new calls', async () => {
    const sb = await base('json-finding');
    const added = JSON.parse(
      await ok(sb, 'finding', 'add', 'welcome-city', 'J1', '--summary=JSON statement', '--json'),
    );
    expect(Object.keys(added).sort()).toEqual(['finding', 'unit']);
    expect(added.finding.name).toBe('J1');
    expect(added.finding.summary).toBe('JSON statement');
    expect('given_as' in added.finding).toBe(false);
    const oldUpdated = JSON.parse(
      await ok(sb, 'finding', 'update', 'welcome-city', 'J1', '--summary=JSON statement two', '--json'),
    );
    expect(Object.keys(oldUpdated).sort()).toEqual(['finding', 'unit']);
    expect(oldUpdated.finding.summary).toBe('JSON statement two');
    expect('given_as' in oldUpdated.finding).toBe(false);
    const newUpdated = JSON.parse(
      await ok(sb, 'finding', 'update', 'welcome-city', 'J1', '--part=reason', '--set=JSON reason', '--changed=reason known', '--json'),
    );
    expect(Object.keys(newUpdated).sort()).toEqual(['finding', 'unit']);
    expect(newUpdated.finding.name).toBe('J1');
    expect('given_as' in newUpdated.finding).toBe(false);
    const superseded = JSON.parse(
      await ok(sb, 'finding', 'supersede', 'welcome-city', 'J1', 'J2', '--summary=JSON replacement', '--json'),
    );
    expect(Object.keys(superseded).sort()).toEqual(['finding', 'superseded', 'unit']);
    expect(superseded.superseded).toBe('J1');
    expect(superseded.finding.name).toBe('J2');
    expect('given_as' in superseded.finding).toBe(false);
    const dropped = JSON.parse(await ok(sb, 'finding', 'drop', 'welcome-city', 'J2', '--json'));
    expect(Object.keys(dropped).sort()).toEqual(['name', 'unit']);
    expect(dropped.name).toBe('J2');
    expect('given_as' in dropped).toBe(false);
  });

  it('finding supersede --json names a resolved non-rule stored old name', async () => {
    const sb = fresh('json-legacy-supersede');
    plantUnitRecord(
      sb,
      'welcome-city',
      'title: "welcome-city"\nobjective: "Ship the welcome mail"\nstatus: "active"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    plantUnitRecord(
      sb,
      'welcome-city/finding/old-name',
      'statement: "Legacy statement"\nreason: "the legacy reason"\nstatus: "stands"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    const legacySuperseded = JSON.parse(
      await ok(
        sb,
        'finding',
        'supersede',
        'welcome-city',
        'old-name',
        'NEW_NAME',
        '--summary=JSON legacy replacement',
        '--json',
      ),
    );
    expect(legacySuperseded.superseded).toBe('old-name');
    expect(legacySuperseded.finding.name).toBe('NEW_NAME');
    expect('given_as' in legacySuperseded.finding).toBe(false);
  });

  it('finding write aliases emit given_as in --json only when the given spelling differs', async () => {
    const sb = fresh('json-given-as');
    plantUnitRecord(
      sb,
      'welcome-city',
      'title: "welcome-city"\nobjective: "Ship the welcome mail"\nstatus: "active"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    const added = JSON.parse(
      await ok(
        sb,
        'finding',
        'add',
        'welcome-city',
        'my-json-name',
        '--summary=JSON lower statement',
        '--json',
      ),
    );
    expect(added.finding.name).toBe('MY_JSON_NAME');
    expect(added.finding.given_as).toBe('my-json-name');
    expect(Object.keys(added.finding)).toEqual([
      'name',
      'ordinal',
      'supersedes',
      'refs',
      'summary',
      'extra_fields',
      'head_text',
      'extra_lines',
      'superseded_by',
      'active',
      'next',
      'given_as',
    ]);
    const updated = JSON.parse(
      await ok(
        sb,
        'finding',
        'update',
        'welcome-city',
        'my-json-name',
        '--summary=JSON lower statement two',
        '--json',
      ),
    );
    expect(updated.finding.name).toBe('MY_JSON_NAME');
    expect(updated.finding.given_as).toBe('my-json-name');
    const superseded = JSON.parse(
      await ok(
        sb,
        'finding',
        'supersede',
        'welcome-city',
        'my-json-name',
        'New-Name',
        '--summary=JSON replacement',
        '--json',
      ),
    );
    expect(superseded.superseded).toBe('MY_JSON_NAME');
    expect(superseded.finding.name).toBe('NEW_NAME');
    expect(superseded.finding.given_as).toBe('New-Name');
    const dropped = JSON.parse(
      await ok(sb, 'finding', 'drop', 'welcome-city', 'new-name', '--json'),
    );
    expect(dropped.name).toBe('NEW_NAME');
    expect(dropped.given_as).toBe('new-name');
  });

  it('lane record short flags and lane report write keep today --json shapes', async () => {
    const sb = await base('json-lane');
    const laneFlags = [
      '--goal=Write the welcome mail',
      '--branch=the workspace checkout on the current branch',
      '--writes=mail/welcome.txt',
      '--scope=write the welcome mail; done when it greets by name',
      '--report=CHANGED :: what changed',
      '--report=TESTS :: what passed',
    ];
    await okLane(sb, 'create', 'welcome-city', 'write-mail', ...laneFlags);
    const recorded = JSON.parse(
      await okLane(
        sb,
        'record',
        'welcome-city',
        'write-mail',
        '-w',
        'short entry',
        '-s',
        'short-1',
        '-t',
        'none',
        '-r',
        'file#.contexture/config',
        '--json',
      ),
    );
    expect(Object.keys(recorded).sort()).toEqual(['entry', 'lane', 'unit']);
    expect(recorded.entry.slug).toBe('short-1');
    expect(recorded.entry.what).toBe('short entry');
    const longJson = JSON.parse(
      await okLane(sb, 'record', 'welcome-city', 'write-mail', '--what=long json entry', '--slug=long-1', '--json'),
    );
    expect(Object.keys(longJson).sort()).toEqual(['entry', 'lane', 'unit']);
    expect(longJson.entry.slug).toBe('long-1');
    const reportJson = JSON.parse(
      await okLane(
        sb,
        'report',
        'welcome-city',
        'write-mail',
        '--body=CHANGED :: what changed\nTESTS :: what passed\nLEFT_ON_DISK :: none',
        '--json',
      ),
    );
    expect(Object.keys(reportJson).sort()).toEqual(['bytes', 'lane', 'unit']);
    expect(reportJson.lane).toBe('write-mail');
    expect(typeof reportJson.bytes).toBe('number');
  });
});
