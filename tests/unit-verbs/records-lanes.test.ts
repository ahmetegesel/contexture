import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { stage } from '../support/stage';
import { plantRhythms, run, unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord, readUnitRecord } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `reclane-${label}`);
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

const reportRun = (sb: string, args: string[], body: string) =>
  run(sb, ['unit', 'lane', 'report', ...args], { input: body });

const laneFlags = [
  '--goal=Write the export CSV',
  '--branch=the workspace checkout on main at 0d456bb2',
  '--writes=cmd/export_orders.go, store/orders.go',
  '--scope=write the export and its test',
  '--report=CHANGED :: what changed',
  '--report=TESTS :: what passed',
];

const PROMPT =
  "You are a dispatched subagent working lane write-export of unit signup-city. Your full brief is the lane's brief: read it first and follow it exactly: ctx unit load signup-city --lane=write-export (brief: unit#signup-city/lane/write-export/brief)\n" +
  "Hard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/signup-city/write-export/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the brief's write scope adds.\n" +
  'Return a short summary only; the report carries the substance.\n';

async function seeded(label: string): Promise<string> {
  const sb = fresh(label);
  await ok(sb, 'begin', 'signup-city', '--objective=Ship the signup form');
  await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=Find the city');
  return sb;
}

describe.concurrent('ctx unit lane on a record drawer', () => {
  it('delegate writes the lane and parent wait, prints the answer and dispatch prompt, and refuses existing, missing, and bad shapes', async () => {
    const sb = await seeded('delegate');
    expect(
      await ok(
        sb,
        'lane',
        'delegate',
        'signup-city',
        'write-export',
        ...laneFlags,
        '--task=unit#signup-city/scope/find-the-drop',
        '--task=unit#signup-city/task/find-the-drop',
      ),
    ).toBe(
      'delegated lane write-export, part of find-the-drop (filled in: the scope in hand)\n' +
        '  brief: Write the export CSV\n' +
        '  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n' +
        '  a wait now stands: w1 on lane write-export, about find-the-drop\n' +
        'next: the child loads its lane (ctx unit load signup-city --lane=write-export)\n\n' +
        PROMPT,
    );
    const lane = readUnitRecord(sb, 'signup-city/lane/write-export');
    expect(lane).toContain('brief ::\n  goal: Write the export CSV\n  branch: the workspace checkout on main at 0d456bb2\n  writes: cmd/export_orders.go, store/orders.go\n  task: unit#signup-city/scope/find-the-drop\n  task: unit#signup-city/task/find-the-drop\n  scope: write the export and its test\n  boundary: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/signup-city/write-export/;');
    expect(lane).toContain('; a decision within this brief is yours: decide it and journal it;');
    expect(lane).toContain('  boot: read only, before any work: the loader\'s law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); your lane\'s load (ctx unit load signup-city --lane=write-export); your brief (unit#signup-city/lane/write-export/brief);');
    expect(lane).toContain('  journal: ctx unit lane record signup-city write-export --what="..." [--slug=<slug>] [--thread="<what it awaits>"] [--ref=<address>]... at action granularity as things happen:');
    expect(lane).toContain('  report: ctx unit lane report signup-city write-export on standard input, the whole report; a self-sufficient report opens each section at column 0 as <NAME> :: with its text on that line or its body indented two spaces below, and gives every section the brief names; one fixed section is LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed;');
    expect(lane).toContain('  report: CHANGED :: what changed\n  report: TESTS :: what passed\n  report: LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed\n');
    expect(lane).toContain('handed_from: "unit#signup-city/scope/find-the-drop"\n');
    expect(lane).toMatch(/_version: "1"\n$/);
    const wait = readUnitRecord(sb, 'signup-city/wait/w1');
    expect(wait).toContain('on: "lane"\nfor: "Write the export CSV"\nabout: "unit#signup-city/scope/find-the-drop"\nstatus: "open"\nchild: "unit#signup-city/lane/write-export"\n');

    await refused(
      sb,
      ['lane', 'delegate', 'signup-city', 'write-export', ...laneFlags],
      'refused: lane delegate: lane write-export already exists in unit signup-city; pick another name or replace an unstarted lane (--replace)\n',
    );
    await refused(
      sb,
      ['lane', 'delegate', 'signup-city', 'gone', ...laneFlags, '--replace'],
      'refused: lane delegate: lane gone names nothing in unit signup-city; check the lane (ctx unit load signup-city)\n',
    );
    await refused(
      sb,
      ['lane', 'delegate', 'signup-city', 'missing', '--branch=b', '--writes=w', '--scope=s', '--report=R :: r'],
      'refused: lane delegate: --goal is required; give the deliverable or decision the lane feeds, and where it stops\n',
    );
    await refused(
      sb,
      ['lane', 'delegate', 'signup-city', 'bad-section', ...laneFlags, '--report=BAD NAME :: carries'],
      "refused: lane delegate: report section 'BAD NAME' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write 'BAD-NAME :: what it carries' (--report)\n",
    );
  });

  it('delegate --replace rewrites an unstarted brief with a trace and refuses a started lane', async () => {
    const sb = await seeded('replace');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    const replaced = await ok(
      sb,
      'lane',
      'delegate',
      'signup-city',
      'write-export',
      '--goal=Write the export CSV, twice',
      ...laneFlags.slice(1),
      '--replace',
    );
    expect(replaced).toContain('delegated lane write-export, part of find-the-drop\n  brief: Write the export CSV, twice\n');
    expect(replaced).toContain('  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n  a wait now stands: w1 on lane write-export, about find-the-drop\n');
    const lane = readUnitRecord(sb, 'signup-city/lane/write-export');
    expect(lane).toContain('  goal: Write the export CSV, twice\n');
    expect(lane).toContain('handed_from: "unit#signup-city/scope/find-the-drop"\n');
    expect(lane).toContain('_version: "2"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/signup-city/lane/write-export/1.md'))).toBe(true);
    expect(readUnitRecord(sb, 'signup-city/wait/w1')).toContain('status: "open"\n');

    await ok(sb, 'lane', 'record', 'signup-city', 'write-export', '--what=read the order schema', '--slug=first');
    await refused(
      sb,
      ['lane', 'delegate', 'signup-city', 'write-export', ...laneFlags, '--replace'],
      'refused: lane delegate: lane write-export is started; --replace moves only an unstarted lane, a started lane takes a new lane\n',
    );
  });

  it('record writes one journal entry in the lane, mints its slug, and refuses a missing lane or entry', async () => {
    const sb = await seeded('record');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    expect(
      await ok(
        sb,
        'lane',
        'record',
        'signup-city',
        'write-export',
        '--what=Order totals are stored in cents as integers',
        '--slug=cents',
        '--ref=unit#signup-city/scope/find-the-drop',
      ),
    ).toBe(
      'recorded lane write-export journal entry cents\n' +
        '  journal address: unit#signup-city/lane/write-export/journal/cents\n' +
        'next: carry on\n',
    );
    const entry = readUnitRecord(sb, 'signup-city/lane/write-export/journal/cents');
    expect(entry).toContain('what: "Order totals are stored in cents as integers"\ndate: "');
    expect(entry).toContain('ref: "unit#signup-city/scope/find-the-drop"\n');
    expect(entry).toMatch(/_change: "not_said"\n_version: "1"\n$/);

    const minted = await ok(sb, 'lane', 'record', 'unit#signup-city/lane/write-export', '--what=read the schema');
    const slug = /^recorded lane write-export journal entry (\S+)\n  journal address: unit#signup-city\/lane\/write-export\/journal\/(\S+)\nnext: carry on\n$/.exec(minted);
    expect(slug?.[1]).toMatch(/^\d{4}-\d{2}-\d{2}-event-\d+$/);
    expect(slug?.[2]).toBe(slug?.[1]);
    expect(readUnitRecord(sb, `signup-city/lane/write-export/journal/${slug?.[1] ?? ''}`)).toContain('what: "read the schema"\n');

    await refused(
      sb,
      ['lane', 'record', 'signup-city', 'write-export'],
      'refused: lane record: what was done or seen is required (--what="...")\n',
    );
    await refused(
      sb,
      ['lane', 'record', 'signup-city', 'write-export', '--what=x', '--slug=cents'],
      'refused: lane record: journal entry cents already exists in lane write-export; pick another slug\n',
    );
    await refused(
      sb,
      ['lane', 'record', 'signup-city', 'gone', '--what=x'],
      'refused: lane record: lane gone names nothing in unit signup-city; check the lane (ctx unit load signup-city)\n',
    );
  });

  it('report lands on the parent wait, shows new at the load until the parent acts, and a second report replaces with a trace without reopening the wait', async () => {
    const sb = await seeded('report');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    const body = 'CHANGED ::\n  cmd/export_orders.go, store/orders.go\nTESTS ::\n  make test: 208 passed\nLEFT_ON_DISK ::\n  nothing left; removed none\n';
    const first = await reportRun(sb, ['signup-city', 'write-export'], body);
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(first.stdout).toBe(
      `wrote the report of lane write-export: CHANGED, TESTS, LEFT_ON_DISK (${Buffer.byteLength(body)} bytes)\n` +
        "  arrived on the parent's wait w1 on lane write-export: read at unit#signup-city/lane/write-export/report\n" +
        "  shown as new at the parent's load until the parent acts there\n" +
        'next: the parent reads the report (ctx unit get unit#signup-city/lane/write-export/report); to send the lane out again, open a new wait (ctx unit wait on signup-city --on=lane --for="..." --about=find-the-drop --child=write-export)\n',
    );
    const wait = readUnitRecord(sb, 'signup-city/wait/w1');
    expect(wait).toContain('status: "arrived"\n');
    expect(wait).toContain('what: "the report of lane write-export (CHANGED, TESTS, LEFT_ON_DISK)"\n');
    expect(wait).toContain('read_at: "unit#signup-city/lane/write-export/report"\n');
    expect(wait).toContain('_version: "2"\n');
    const lane = readUnitRecord(sb, 'signup-city/lane/write-export');
    expect(lane).toContain('report ::\n  CHANGED ::\n    cmd/export_orders.go, store/orders.go\n  TESTS ::\n    make test: 208 passed\n  LEFT_ON_DISK ::\n    nothing left; removed none\n');
    expect(lane).toContain('_version: "2"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/signup-city/lane/write-export/1.md'))).toBe(true);

    const loaded = await ok(sb, 'load', 'signup-city');
    expect(loaded).toContain('NEW FROM OUTSIDE (shown until you act there)\n  find-the-drop: lane return on w1 (on lane write-export), ');
    expect(loaded).toContain('the report of lane write-export (CHANGED, TESTS, LEFT_ON_DISK)\n    read at ~/lane/write-export/report\n');

    await ok(sb, 'scope', 'update', 'signup-city', 'find-the-drop', '--part=objective', '--add=, acted on', '--changed=acted there');
    expect(await ok(sb, 'load', 'signup-city')).not.toContain('NEW FROM OUTSIDE');

    const body2 = 'CHANGED ::\n  cmd/export_orders.go\nTESTS ::\n  make test: 209 passed\nLEFT_ON_DISK ::\n  nothing left; removed none\n';
    const second = await reportRun(sb, ['signup-city', 'write-export'], body2);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toBe(
      `wrote the report of lane write-export: CHANGED, TESTS, LEFT_ON_DISK (${Buffer.byteLength(body2)} bytes)\n` +
        '  replaced the earlier report, with a trace; the wait is not reopened\n' +
        'next: the parent reads the report (ctx unit get unit#signup-city/lane/write-export/report); to send the lane out again, open a new wait (ctx unit wait on signup-city --on=lane --for="..." --about=find-the-drop --child=write-export)\n',
    );
    expect(readUnitRecord(sb, 'signup-city/lane/write-export')).toContain('_version: "3"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/signup-city/lane/write-export/2.md'))).toBe(true);
    const waitAfter = readUnitRecord(sb, 'signup-city/wait/w1');
    expect(waitAfter).toContain('status: "arrived"\n');
    expect(waitAfter).toContain('_version: "2"\n');
  });

  it('report judges a repeated section by its last head and answers an identical second report unchanged with no trace', async () => {
    const sb = await seeded('report-repeat');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    const body = 'CHANGED :: first\nCHANGED ::\n  second\nTESTS :: done\nLEFT_ON_DISK :: nothing left; removed none\n';
    const first = await reportRun(sb, ['signup-city', 'write-export'], body);
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(first.stdout).toBe(
      `wrote the report of lane write-export: CHANGED, TESTS, LEFT_ON_DISK (${Buffer.byteLength(body)} bytes)\n` +
        "  arrived on the parent's wait w1 on lane write-export: read at unit#signup-city/lane/write-export/report\n" +
        "  shown as new at the parent's load until the parent acts there\n" +
        'next: the parent reads the report (ctx unit get unit#signup-city/lane/write-export/report); to send the lane out again, open a new wait (ctx unit wait on signup-city --on=lane --for="..." --about=find-the-drop --child=write-export)\n',
    );
    const lane = readUnitRecord(sb, 'signup-city/lane/write-export');
    expect(lane).toContain('report ::\n  CHANGED ::\n    second\n  TESTS ::\n    done\n  LEFT_ON_DISK ::\n    nothing left; removed none\n');
    expect(lane).not.toContain('CHANGED ::\n    first');
    expect(lane).toContain('_version: "2"\n');
    const again = await reportRun(sb, ['signup-city', 'write-export'], body);
    expect([again.code, again.stderr]).toEqual([0, '']);
    expect(again.stdout).toBe(
      `wrote the report of lane write-export: CHANGED, TESTS, LEFT_ON_DISK (${Buffer.byteLength(body)} bytes)\n` +
        '  the report is unchanged; no trace is written\n' +
        'next: the parent reads the report (ctx unit get unit#signup-city/lane/write-export/report); to send the lane out again, open a new wait (ctx unit wait on signup-city --on=lane --for="..." --about=find-the-drop --child=write-export)\n',
    );
    expect(readUnitRecord(sb, 'signup-city/lane/write-export')).toContain('_version: "2"\n');
    expect(existsSync(join(sb, RECORD_ROOT, '_trace/signup-city/lane/write-export/2.md'))).toBe(false);
  });

  it('report refuses an empty body, a missing or empty brief section, and a missing lane; accepts sections beyond the brief and a non-section first line', async () => {
    const sb = await seeded('report-refusals');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    const reportOf = async (body: string, args: string[], stderr: string) => {
      const r = await reportRun(sb, args, body);
      expect([r.code, r.stdout, r.stderr], body).toEqual([1, '', stderr]);
    };
    await reportOf('', ['signup-city', 'write-export'], 'refused: lane report: the report is empty; write it whole on stdin with ctx unit lane report signup-city write-export < report.txt, one nonempty NAME :: section for each section the brief names (ctx unit get unit#signup-city/lane/write-export/brief lists them)\n');
    await reportOf('  \n\t\n', ['signup-city', 'write-export'], 'refused: lane report: the report is empty; write it whole on stdin with ctx unit lane report signup-city write-export < report.txt, one nonempty NAME :: section for each section the brief names (ctx unit get unit#signup-city/lane/write-export/brief lists them)\n');
    await reportOf(
      'CHANGED :: x\nTESTS ::   \nLEFT_ON_DISK :: none\n',
      ['signup-city', 'write-export'],
      'refused: lane report: the report lacks sections TESTS; a lane\'s report carries the sections its brief names (CHANGED, TESTS, LEFT_ON_DISK); write it (ctx unit lane report signup-city write-export)\n',
    );
    await reportOf(
      'X :: y\n',
      ['signup-city', 'gone'],
      'refused: lane report: lane gone names nothing in unit signup-city; check the lane (ctx unit load signup-city)\n',
    );
    const body = '## not a head\nCHANGED :: x\nTESTS :: y\nVERDICT :: done\nLEFT_ON_DISK :: none\n';
    const accepted = await reportRun(sb, ['signup-city', 'write-export'], body);
    expect([accepted.code, accepted.stderr]).toEqual([0, '']);
    expect(accepted.stdout).toContain(`wrote the report of lane write-export: REPORT, CHANGED, TESTS, VERDICT, LEFT_ON_DISK (${Buffer.byteLength(body)} bytes)\n`);
    const lane = readUnitRecord(sb, 'signup-city/lane/write-export');
    expect(lane).toContain('report ::\n  REPORT ::\n    ## not a head\n  CHANGED ::\n    x\n  TESTS ::\n    y\n  VERDICT ::\n    done\n  LEFT_ON_DISK ::\n    none\n');
  });

  it('report refuses a new lane report missing LEFT_ON_DISK and accepts an old brief without it', async () => {
    const sb = await seeded('left-on-disk');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    const missing = await reportRun(sb, ['signup-city', 'write-export'], 'CHANGED :: x\nTESTS :: y\n');
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([
      1,
      '',
      'refused: lane report: the report lacks sections LEFT_ON_DISK; a lane\'s report carries the sections its brief names (CHANGED, TESTS, LEFT_ON_DISK); write it (ctx unit lane report signup-city write-export)\n',
    ]);
    plantUnitRecord(
      sb,
      'signup-city/lane/old-lane',
      'brief ::\n  goal: Old goal\n  report: CHANGED :: what changed\n  report: TESTS :: what passed\nhanded_from: "unit#signup-city/scope/find-the-drop"\n_born: "2026-12-25T09:02:00.000003Z"\n_changed: "2026-12-25T09:02:00.000003Z"\n_change: "not_said"\n_version: "1"\n',
    );
    const oldReport = await reportRun(sb, ['signup-city', 'old-lane'], 'CHANGED :: x\nTESTS :: y\n');
    expect([oldReport.code, oldReport.stderr]).toEqual([0, '']);
    expect(oldReport.stdout).toContain('wrote the report of lane old-lane: CHANGED, TESTS (');
  });

  it('wait on --child names a lane, refuses an absent lane, and a resent lane report lands on the parent\'s new wait', async () => {
    const sb = await seeded('resend');
    await ok(sb, 'lane', 'delegate', 'signup-city', 'write-export', ...laneFlags);
    const body = 'CHANGED ::\n  cmd/export_orders.go, store/orders.go\nTESTS ::\n  make test: 208 passed\nLEFT_ON_DISK ::\n  nothing left; removed none\n';
    const first = await reportRun(sb, ['signup-city', 'write-export'], body);
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(readUnitRecord(sb, 'signup-city/wait/w1')).toContain('status: "arrived"\n');
    await ok(sb, 'scope', 'update', 'signup-city', 'find-the-drop', '--part=objective', '--add=, acted on', '--changed=read the report');

    await refused(
      sb,
      ['wait', 'on', 'signup-city', '--on=human', '--for=Send the lane out again', '--about=find-the-drop', '--child=gone'],
      'refused: wait on: lane gone names nothing in unit signup-city; check the lane (ctx unit load signup-city)\n',
    );
    expect(
      await ok(
        sb,
        'wait',
        'on',
        'signup-city',
        '--on=lane',
        '--for=Send the lane out again',
        '--about=find-the-drop',
        '--child=write-export',
      ),
    ).toBe(
      'waiting w2 on lane, for Send the lane out again\n' +
        '  about find-the-drop\n' +
        '  it blocks concluding find-the-drop until it arrives or is let go\n' +
        'next: when it comes, ctx unit wait arrived signup-city w2 --what=... (or with the finding it rules, in the same command)\n',
    );
    const waitOpen = readUnitRecord(sb, 'signup-city/wait/w2');
    expect(waitOpen).toContain(
      'on: "lane"\nfor: "Send the lane out again"\nabout: "unit#signup-city/scope/find-the-drop"\nstatus: "open"\nchild: "unit#signup-city/lane/write-export"\n',
    );

    const body2 = 'CHANGED ::\n  cmd/export_orders.go\nTESTS ::\n  make test: 209 passed\nLEFT_ON_DISK ::\n  nothing left; removed none\n';
    const second = await reportRun(sb, ['signup-city', 'write-export'], body2);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toBe(
      `wrote the report of lane write-export: CHANGED, TESTS, LEFT_ON_DISK (${Buffer.byteLength(body2)} bytes)\n` +
        "  arrived on the parent's wait w2 on lane write-export: read at unit#signup-city/lane/write-export/report\n" +
        "  shown as new at the parent's load until the parent acts there\n" +
        'next: the parent reads the report (ctx unit get unit#signup-city/lane/write-export/report); to send the lane out again, open a new wait (ctx unit wait on signup-city --on=lane --for="..." --about=find-the-drop --child=write-export)\n',
    );
    const waitArrived = readUnitRecord(sb, 'signup-city/wait/w2');
    expect(waitArrived).toContain('status: "arrived"\n');
    expect(waitArrived).toContain('what: "the report of lane write-export (CHANGED, TESTS, LEFT_ON_DISK)"\n');
    expect(waitArrived).toContain('read_at: "unit#signup-city/lane/write-export/report"\n');
    expect(waitArrived).toContain('child: "unit#signup-city/lane/write-export"\n');
    const loaded = await ok(sb, 'load', 'signup-city');
    expect(loaded).toContain('NEW FROM OUTSIDE (shown until you act there)\n  find-the-drop: lane return on w2 (on lane write-export), ');
    expect(loaded).toContain(
      'the report of lane write-export (CHANGED, TESTS, LEFT_ON_DISK)\n    read at ~/lane/write-export/report\n',
    );
    await ok(sb, 'scope', 'update', 'signup-city', 'find-the-drop', '--part=objective', '--add=, sent out', '--changed=sent the lane out again');
    expect(await ok(sb, 'load', 'signup-city')).not.toContain('NEW FROM OUTSIDE');
  });

  it('delegate --rhythm stamps the unit, records the rhythm line in the brief, and prints the next gate', async () => {
    const sb = await seeded('stamp');
    plantRhythms(sb);
    const out = await ok(
      sb,
      'lane',
      'delegate',
      'signup-city',
      'write-export',
      ...laneFlags,
      '--rhythm=probe 1 OPEN',
    );
    expect(out).toContain(
      'next: the child loads its lane (ctx unit load signup-city --lane=write-export)\nnext gate: 2 CLOSE: the workspace probe close gate\n\nYou are a dispatched subagent',
    );
    expect(readUnitRecord(sb, 'signup-city')).toContain('rhythm_stamp ::\n  name: "probe"\n  step: "1"\n  gate: "OPEN"\n');
    expect(readUnitRecord(sb, 'signup-city/lane/write-export')).toContain('  writes: cmd/export_orders.go, store/orders.go\n  rhythm: probe 1 OPEN\n  scope: write the export and its test\n');
    const current = await run(sb, ['rhythm', 'current', 'signup-city']);
    expect([current.code, current.stderr]).toEqual([0, '']);
    expect(current.stdout).toBe('rhythm in force: probe at 1 OPEN; next gate: 2 CLOSE: the workspace probe close gate\n');
    await refused(
      sb,
      ['lane', 'delegate', 'signup-city', 'other', ...laneFlags, '--rhythm=ghost 1 OPEN'],
      'refused: lane delegate: ghost names no rhythm; see the rhythms (ctx rhythm list)\n',
    );
  });
});
