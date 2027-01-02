import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { plantRhythms, run, unit } from '../support/unit';
import { plantUnitDeclarations, plantUnitRecord, readUnitRecord } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `recf3-${label}`);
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

describe.concurrent('ctx unit note on a record drawer', () => {
  it('note add, puts-right, let-go, and update answer pinned and keep note standing', async () => {
    const sb = fresh('note');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=Find the city');
    expect(
      await ok(
        sb,
        'note',
        'add',
        'signup-city',
        '--what=The form posts city to the handler',
        '--about=find-the-drop',
      ),
    ).toBe(
      'noted n1, about find-the-drop\n  it leaves the front when find-the-drop concludes\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n',
    );
    expect(readUnitRecord(sb, 'signup-city/note/n1')).toContain('status: "in_front"\n');
    expect(await ok(sb, 'note', 'add', 'signup-city', '--what=a second note')).toBe(
      'noted n2, about no scope\n  about no scope it stays in front until a finding digests it or you let it go\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n',
    );
    expect(
      await ok(
        sb,
        'note',
        'add',
        'signup-city',
        '--what=the form posts only name and email',
        '--puts-right=unit#signup-city/note/n1',
      ),
    ).toContain('noted n3, about find-the-drop\n  it leaves the front when find-the-drop concludes\n  it puts right n1, which leaves the front marked put right\n');
    const old = readUnitRecord(sb, 'signup-city/note/n1');
    expect(old).toContain('status: "put_right"\nleft_why: "put right by n3"\n');
    expect(
      await ok(
        sb,
        'note',
        'let-go',
        'signup-city',
        'n3',
        '--why=the form handler now reads city',
      ),
    ).toBe('let go n3: the form handler now reads city\n  it leaves the front; its address still answers\nnext: carry on\n');
    expect(readUnitRecord(sb, 'signup-city/note/n3')).toContain('status: "let_go"\n');
    await ok(
      sb,
      'note',
      'add',
      'signup-city',
      '--what=grounded in the note',
      '--ref=unit#signup-city/note/n2',
    );
    expect(
      await ok(
        sb,
        'note',
        'update',
        'signup-city',
        'n2',
        '--part=about',
        '--set=find-the-drop',
        '--changed=it is about the form now',
      ),
    ).toContain(
      'updated unit#signup-city/note/n2, part about: changed: it is about the form now\n  before: no scope\n  now: find-the-drop\n  the trace keeps the whole piece as it stood\n  what refers to it: unit#signup-city/note/n4\n  note n2 is now about find-the-drop; it leaves the front when find-the-drop concludes\nnext: carry on\n',
    );
    await refused(
      sb,
      ['note', 'update', 'signup-city', 'n2', '--part=text', '--set=new', '--wrong=misread'],
      'refused: note update: a note\'s text never changes; put a new note right in its place (ctx unit note add --puts-right=n2)\n',
    );
    await refused(
      sb,
      ['note', 'add', 'signup-city'],
      'refused: note add: what was said or seen is required (--what="...")\n',
    );
    await refused(
      sb,
      ['note', 'add', 'signup-city', '--what=x', '--about=gone'],
      'refused: note add: gone names nothing in unit signup-city; a scope address is unit#signup-city/scope/<slug>, or none (--about=none), with ctx unit load signup-city listing the scopes that exist\n',
    );
  });
});

describe.concurrent('ctx unit wait on a record drawer', () => {
  it('wait on, arrived with a joined finding settle, let-go, and update answer pinned and show new until an act', async () => {
    const sb = fresh('wait');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=Find the city');
    await ok(
      sb,
      'note',
      'add',
      'signup-city',
      '--what=The form posts city to the handler',
      '--about=find-the-drop',
    );
    expect(
      await ok(
        sb,
        'wait',
        'on',
        'signup-city',
        '--on=human',
        '--for=whether city becomes a required field on the form',
        '--about=find-the-drop',
      ),
    ).toBe(
      'waiting w1 on human, for whether city becomes a required field on the form\n  about find-the-drop\n  it blocks concluding find-the-drop until it arrives or is let go\nnext: when it comes, ctx unit wait arrived signup-city w1 --what=... (or with the finding it rules, in the same command)\n',
    );
    const joined = await ok(
      sb,
      'wait',
      'arrived',
      'signup-city',
      'w1',
      '+',
      'finding',
      'settle',
      'signup-city',
      'CITY_OPTIONAL',
      '--statement=City stays optional on the signup form',
      '--reason=the human: many readers skip it',
      '--said-by=human',
    );
    expect(joined).toContain(
      'arrived on w1 (on human): the ruling, read at the finding CITY_OPTIONAL\n  closed for every scope it was about: find-the-drop\nnext: carry on\nsettled CITY_OPTIONAL: City stays optional on the signup form\n  settled in find-the-drop (filled in: the scope in hand)\n  why: the human: many readers skip it\n  there are also these, live notes about find-the-drop; they stay unless you judge they are carried:\n    n1: The form posts city to the handler\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n2 acts landed as one write\n',
    );
    const arrivedHelp = await ok(sb, 'help', 'wait', 'arrived');
    expect(arrivedHelp).toContain(
      'usage:\n  ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--rhythm="<name> <N> <GATE>"]\n  ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--rhythm="<name> <N> <GATE>"] + finding settle <unit> <NAME> --statement="..." [--reason="<why>"] [--digests=<note|address>...] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]\n\nhelp:\n  the joined form lands the arrival and the finding settle as one write, or refuses and lands nothing; without + it says what came with --what; --read-at names the address that came, checked through its owner\'s get when it is a reference; --rhythm stamps the unit checked against the rhythm copy in effect\n  exit codes: 0 arrival recorded (and the finding settled in the joined form); 1 a refusal or bad argument; 2 a storage failure\n',
    );
    const wait = readUnitRecord(sb, 'signup-city/wait/w1');
    expect(wait).toContain('status: "arrived"\n');
    expect(wait).toContain('read_at: "unit#signup-city/finding/CITY_OPTIONAL"\n');
    expect(wait).toContain('finding: "unit#signup-city/finding/CITY_OPTIONAL"\n');
    const load = await ok(sb, 'load', 'signup-city');
    expect(load).not.toContain('NEW FROM OUTSIDE');
    const events = await ok(sb, 'events', 'signup-city');
    expect(events).toMatch(/\n {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC wait w1 arrived: the ruling, read at the finding CITY_OPTIONAL\n/);
    await ok(
      sb,
      'scope',
      'update',
      'signup-city',
      'find-the-drop',
      '--part=objective',
      '--add=, acted on',
      '--changed=acted there',
    );
    expect(await ok(sb, 'load', 'signup-city')).not.toContain('NEW FROM OUTSIDE');

    await ok(sb, 'wait', 'on', 'signup-city', '--on=human', '--for=second ruling', '--about=find-the-drop');
    const explicit = await ok(
      sb,
      'wait',
      'arrived',
      'signup-city',
      'w2',
      '--read-at=unit#signup-city/note/n1',
      '+',
      'finding',
      'settle',
      'signup-city',
      'CITY_REQUIRED',
      '--statement=City becomes required',
      '--reason=the human changed their mind',
    );
    expect(explicit).toContain(
      'arrived on w2 (on human): the ruling\n  closed for every scope it was about: find-the-drop\n  read at unit#signup-city/note/n1\n',
    );
    expect(explicit).not.toContain('the ruling, read at the finding');
    expect(readUnitRecord(sb, 'signup-city/wait/w2')).toContain('read_at: "unit#signup-city/note/n1"\n');
    await ok(sb, 'wait', 'on', 'signup-city', '--on=human', '--for=third ruling', '--about=find-the-drop');
    const withWhat = await ok(
      sb,
      'wait',
      'arrived',
      'signup-city',
      'w3',
      '--what=the human ruled on it',
      '+',
      'finding',
      'settle',
      'signup-city',
      'CITY_THIRD',
      '--statement=City stays optional',
      '--reason=the human confirmed it',
    );
    expect(withWhat).toContain(
      'arrived on w3 (on human): the human ruled on it\n  closed for every scope it was about: find-the-drop\n  read at unit#signup-city/finding/CITY_THIRD\n',
    );
    expect(readUnitRecord(sb, 'signup-city/wait/w3')).toContain('read_at: "unit#signup-city/finding/CITY_THIRD"\n');
    await ok(sb, 'wait', 'on', 'signup-city', '--on=Okan', '--for=a date in January', '--about=none');
    expect(
      await ok(sb, 'wait', 'update', 'signup-city', 'w4', '--part=for', '--replace=January', '--with=February', '--changed=the month moved'),
    ).toContain(
      'updated unit#signup-city/wait/w4, part for: changed: the month moved\n  before: a date in January\n  now: a date in February\n  the trace keeps the whole piece as it stood\nnext: carry on\n',
    );
    expect(await ok(sb, 'wait', 'let-go', 'signup-city', 'w4', '--why=Okan is away')).toBe(
      'let go w4 (on Okan): Okan is away\n  closed for every scope it was about: no scope\nnext: carry on\n',
    );
    await ok(sb, 'wait', 'update', 'signup-city', 'w4', '--part=for', '--set=a date in March', '--wrong=the month was misread');
    expect(readUnitRecord(sb, 'signup-city/wait/w4')).toContain('status: "let_go"\n');
    await refused(
      sb,
      ['wait', 'on', 'signup-city', '--on=human', '--for=x'],
      'refused: wait on: what it is about is required; name one scope, several, or none (--about=<scope>|none)\n',
    );
    await refused(
      sb,
      ['wait', 'arrived', 'signup-city', 'w1', '--what=again'],
      'refused: wait arrived: w1 is not an open wait of unit signup-city; nothing to arrive on, read it at unit#signup-city/wait/w1 (ctx unit load signup-city lists the open waits), and to await something new open one with ctx unit wait on signup-city --on=human|<name> --for="<what>" --about=<scope>|none (a closed wait never reopens)\n',
    );
  });
});

describe.concurrent('ctx unit finding on a record drawer', () => {
  it('settle, replace, withdraw, and update answer pinned with digests, successors, and referrers', async () => {
    const sb = fresh('finding');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(sb, 'scope', 'begin', 'signup-city', 'numbering-scheme', '--objective=How numbers are formed');
    await ok(sb, 'scope', 'begin', 'signup-city', 'old-invoices', '--objective=Old invoices', '--later', '--part-of=none');
    await ok(sb, 'note', 'add', 'signup-city', '--what=The number should show the year', '--about=numbering-scheme');
    await ok(sb, 'note', 'add', 'signup-city', '--what=Today a draft takes the next number', '--about=numbering-scheme');
    expect(
      await ok(
        sb,
        'finding',
        'settle',
        'signup-city',
        'YEAR_PREFIX',
        '--statement=The number is YEAR-NNNN and the counter restarts at 1 each January',
        '--digests=n1',
      ),
    ).toContain(
      'settled YEAR_PREFIX: The number is YEAR-NNNN and the counter restarts at 1 each January\n  settled in numbering-scheme (filled in: the scope in hand)\n  digests, which leave the front: n1\n  there are also these, live notes about numbering-scheme; they stay unless you judge they are carried:\n    n2: Today a draft takes the next number\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n',
    );
    expect(readUnitRecord(sb, 'signup-city/note/n1')).toContain('status: "digested"\nleft_why: "digested by finding YEAR_PREFIX"\n');
    await ok(
      sb,
      'finding',
      'settle',
      'signup-city',
      'NUMBER_AT_SENDING',
      '--statement=A draft has no number',
      '--reason=the human said so',
      '--said-by=human',
    );
    expect(
      await ok(
        sb,
        'finding',
        'replace',
        'signup-city',
        'INVOICE_NUMBER',
        '--replaces=YEAR_PREFIX,NUMBER_AT_SENDING',
        '--statement=An invoice takes its number when it is sent',
        '--reason=the human: the bank import reads a slash',
        '--said-by=human',
      ),
    ).toBe(
      'settled INVOICE_NUMBER, replacing YEAR_PREFIX, NUMBER_AT_SENDING: An invoice takes its number when it is sent\n  settled in numbering-scheme (filled in: the scope in hand)\n  the replaced ones are reachable at their addresses and no longer loaded\nnext: carry on\n',
    );
    expect(readUnitRecord(sb, 'signup-city/finding/YEAR_PREFIX')).toContain('status: "replaced"\nsuccessor: "unit#signup-city/finding/INVOICE_NUMBER"\n');
    await ok(sb, 'note', 'add', 'signup-city', '--what=grounded in the finding', '--ref=unit#signup-city/finding/INVOICE_NUMBER');
    expect(
      await ok(
        sb,
        'finding',
        'update',
        'signup-city',
        'INVOICE_NUMBER',
        '--part=statement',
        '--replace=sent',
        '--with=filed',
        '--wrong=the contract says filed',
      ),
    ).toContain(
      'updated unit#signup-city/finding/INVOICE_NUMBER, part statement: it was wrong: the contract says filed\n  before: An invoice takes its number when it is sent\n  now: An invoice takes its number when it is filed\n  the trace keeps the whole piece as it stood\n  what refers to it: unit#signup-city/finding/NUMBER_AT_SENDING, unit#signup-city/finding/YEAR_PREFIX, unit#signup-city/note/n3\nnext: carry on\n',
    );
    await refused(
      sb,
      ['finding', 'update', 'signup-city', 'INVOICE_NUMBER', '--part=said_by', '--set=human', '--wrong=x'],
      'refused: finding update: said_by of unit#signup-city/finding/INVOICE_NUMBER changes only by its own acts (ctx unit finding settle); use that act\n',
    );
    await refused(
      sb,
      ['finding', 'settle', 'signup-city', 'TITLED', '--statement=x', '--reason=y', '--title=A title'],
      "refused: finding settle: unknown option '--title=A title'; check the flags (ctx unit help finding)\n",
    );
    await refused(
      sb,
      ['finding', 'update', 'signup-city', 'INVOICE_NUMBER', '--part=title', '--set=A title', '--wrong=x'],
      'refused: finding update: unknown part title; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong\n',
    );
    await ok(sb, 'finding', 'settle', 'signup-city', 'TEMP_RULE', '--statement=a temporary rule', '--reason=just in case', '--in=numbering-scheme');
    expect(
      await ok(sb, 'finding', 'withdraw', 'signup-city', 'TEMP_RULE', '--why=settled too early'),
    ).toContain('withdrew TEMP_RULE: settled too early\n  its address still answers, withdrawn and why');
    const waitingSettle = await ok(
      sb,
      'finding',
      'settle',
      'signup-city',
      'WAIT_SETTLE',
      '--statement=Work landed in a waiting scope',
      '--reason=the human said so',
      '--in=old-invoices',
    );
    expect(waitingSettle).toContain(
      '  settled in old-invoices\n  old-invoices is in hand now (ctx turned to it: work landed in it)\n',
    );
    await ok(sb, 'scope', 'begin', 'signup-city', 'later-replace', '--objective=Waiting for a replace', '--later', '--part-of=none');
    await ok(sb, 'finding', 'settle', 'signup-city', 'OLD_TO_REPLACE', '--statement=Old ruling', '--reason=the first reason', '--in=numbering-scheme');
    const waitingReplace = await ok(
      sb,
      'finding',
      'replace',
      'signup-city',
      'NEW_REPLACING',
      '--replaces=OLD_TO_REPLACE',
      '--statement=New ruling',
      '--reason=the better reason',
      '--in=later-replace',
    );
    expect(waitingReplace).toContain(
      '  settled in later-replace\n  later-replace is in hand now (ctx turned to it: work landed in it)\n',
    );
    await refused(
      sb,
      ['finding', 'settle', 'signup-city', 'NO_REASON', '--statement=x'],
      'refused: finding settle: a finding needs its reason or the notes that carry it; give one (--reason="..." or --digests=...)\n',
    );
  });

  it('settle, get, update, replace, withdraw, history, and refers take a finding name as given', async () => {
    const sb = fresh('finding-name');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    expect(
      await ok(
        sb,
        'finding',
        'settle',
        'signup-city',
        'my-finding',
        '--statement=Folder names follow the rule',
        '--reason=the contract says so',
      ),
    ).toBe(
      'settled MY_FINDING: Folder names follow the rule\n' +
        '  given as my-finding\n' +
        '  settled in no scope, at the unit\n' +
        '  why: the contract says so\n' +
        'next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n',
    );
    const settled = readUnitRecord(sb, 'signup-city/finding/MY_FINDING');
    expect(settled).toContain('statement: "Folder names follow the rule"\n');
    expect(settled).toContain('status: "stands"\n');
    expect(await ok(sb, 'get', 'unit#signup-city/finding/my_finding')).toBe(
      'unit#signup-city/finding/MY_FINDING: Folder names follow the rule\n  status: stands\n  why: the contract says so\n  settled in: no scope\n',
    );
    expect(
      await ok(
        sb,
        'finding',
        'update',
        'signup-city',
        'My-Finding',
        '--part=statement',
        '--set=The folder rule',
        '--changed=clearer wording',
      ),
    ).toBe(
      'updated unit#signup-city/finding/MY_FINDING, part statement: changed: clearer wording\n' +
        '  given as My-Finding\n' +
        '  before: Folder names follow the rule\n' +
        '  now: The folder rule\n' +
        '  the trace keeps the whole piece as it stood\n' +
        'next: carry on\n',
    );
    expect(
      await ok(
        sb,
        'finding',
        'replace',
        'signup-city',
        'the-new-rule',
        '--replaces=my-finding',
        '--statement=A new ruling',
        '--reason=the ruling refined',
      ),
    ).toBe(
      'settled THE_NEW_RULE, replacing MY_FINDING: A new ruling\n' +
        '  given as the-new-rule\n' +
        '  settled in no scope, at the unit\n' +
        '  the replaced ones are reachable at their addresses and no longer loaded\n' +
        'next: carry on\n',
    );
    expect(readUnitRecord(sb, 'signup-city/finding/MY_FINDING')).toContain(
      'status: "replaced"\nsuccessor: "unit#signup-city/finding/THE_NEW_RULE"\n',
    );
    expect(
      await ok(
        sb,
        'finding',
        'withdraw',
        'signup-city',
        'the_new_rule',
        '--why=settled too early',
      ),
    ).toBe(
      'withdrew THE_NEW_RULE: settled too early\n' +
        '  given as the_new_rule\n' +
        '  its address still answers, withdrawn and why\n' +
        'next: carry on\n',
    );
    const history = await ok(sb, 'history', 'unit#signup-city/finding/the-new-rule');
    expect(history).toMatch(/^history of unit#signup-city\/finding\/THE_NEW_RULE\n/);
    expect(history).toContain('part status, withdrawn: settled too early; before: stands\n');
    await ok(
      sb,
      'note',
      'add',
      'signup-city',
      '--what=The ruling is grounded',
      '--ref=unit#signup-city/finding/the-new-rule',
    );
    const note = readUnitRecord(sb, 'signup-city/note/n1');
    expect(note).toContain('ref: "unit#signup-city/finding/THE_NEW_RULE"\n');
    expect(note).not.toContain('unit#signup-city/finding/the-new-rule');
    expect(await ok(sb, 'refers', 'unit#signup-city/finding/the_new_rule')).toBe(
      'what refers to unit#signup-city/finding/THE_NEW_RULE:\n  unit#signup-city/finding/MY_FINDING\n  unit#signup-city/note/n1\n',
    );
    for (const args of [
      ['refers', 'unit#signup-city/finding/the new rule'],
      ['refers', 'unit#signup-city/finding/the\u00a0new rule'],
      ['refs-to', 'unit#signup-city/finding/the new rule'],
    ]) {
      expect(await ok(sb, ...args)).toBe(
        'what refers to unit#signup-city/finding/THE_NEW_RULE:\n  unit#signup-city/finding/MY_FINDING\n  unit#signup-city/note/n1\n',
      );
    }
    plantUnitRecord(
      sb,
      'signup-city/finding/old-name',
      'statement: "Legacy statement"\nreason: "the legacy reason"\nstatus: "stands"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    plantUnitRecord(
      sb,
      'signup-city/finding/A__B',
      'statement: "Repeated underscore"\nreason: "the repeated reason"\nstatus: "stands"\n_born: "2026-12-25T08:00:00.000000Z"\n_changed: "2026-12-25T08:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n',
    );
    await ok(
      sb,
      'note',
      'add',
      'signup-city',
      '--what=References both stored finding names',
      '--ref=unit#signup-city/finding/old-name',
      '--ref=unit#signup-city/finding/A__B',
    );
    const storedRefs = readUnitRecord(sb, 'signup-city/note/n2');
    expect(storedRefs).toContain('ref: "unit#signup-city/finding/old-name"\n');
    expect(storedRefs).toContain('ref: "unit#signup-city/finding/A__B"\n');
    expect(storedRefs).not.toContain('OLD_NAME');
    expect(storedRefs).not.toContain('unit#signup-city/finding/A_B');
    await refused(
      sb,
      ['finding', 'settle', 'signup-city', 'My Finding', '--statement=Another', '--reason=duplicate'],
      'refused: finding settle: MY_FINDING already exists in unit signup-city; replace it (ctx unit finding replace) or pick another name\n',
    );
    await refused(
      sb,
      ['finding', 'settle', 'signup-city', '!!!', '--statement=x', '--reason=y'],
      'refused: finding settle: !!! is not a finding name; give a name with at least one letter or digit\n',
    );
  });

  it('finding bad-name refusal for a name with no letter or digit reads the new advice on every path', async () => {
    const sb = fresh('finding-bad-name');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(
      sb,
      'wait',
      'on',
      'signup-city',
      '--on=human',
      '--for=the ruling',
      '--about=none',
    );
    const bad = (act: string): string =>
      `refused: ${act}: !!! is not a finding name; give a name with at least one letter or digit\n`;
    const cases: ReadonlyArray<{ args: string[]; act: string; stderr?: string }> = [
      {
        args: ['finding', 'settle', 'signup-city', '!!!', '--statement=x', '--reason=y'],
        act: 'finding settle',
      },
      {
        args: [
          'finding',
          'replace',
          'signup-city',
          '!!!',
          '--replaces=OLD_RULE',
          '--statement=x',
          '--reason=y',
        ],
        act: 'finding replace',
      },
      {
        args: [
          'finding',
          'replace',
          'signup-city',
          'NEW_RULE',
          '--replaces=!!!',
          '--statement=x',
          '--reason=y',
        ],
        act: 'finding replace',
      },
      {
        args: [
          'finding',
          'update',
          'signup-city',
          '!!!',
          '--part=statement',
          '--set=x',
          '--changed=y',
        ],
        act: 'finding update',
      },
      {
        args: ['finding', 'update', 'signup-city', '!!!', '--summary=x'],
        act: 'finding update',
      },
      {
        args: [
          'finding',
          'update',
          'signup-city',
          '!!!',
          '--summary=x',
          '--part=statement',
          '--set=y',
          '--changed=z',
        ],
        act: 'finding update',
        stderr:
          'refused, nothing landed: !!! is not a finding name; give a name with at least one letter or digit\n',
      },
      {
        args: ['finding', 'withdraw', 'signup-city', '!!!', '--why=x'],
        act: 'finding withdraw',
      },
      {
        args: [
          'wait',
          'arrived',
          'signup-city',
          'w1',
          '+',
          'finding',
          'settle',
          'signup-city',
          '!!!',
          '--statement=x',
          '--reason=y',
        ],
        act: 'finding settle',
      },
      {
        args: ['finding', 'add', 'signup-city', '!!!', '--summary=x'],
        act: 'finding settle',
      },
      {
        args: ['finding', 'add', 'signup-city', 'NEW_RULE', '--supersedes=!!!', '--summary=x'],
        act: 'finding replace',
      },
      {
        args: ['finding', 'supersede', 'signup-city', '!!!', 'NEW_RULE', '--summary=x'],
        act: 'finding replace',
      },
      {
        args: ['finding', 'supersede', 'signup-city', 'OLD_RULE', '!!!', '--summary=x'],
        act: 'finding replace',
      },
      {
        args: ['finding', 'drop', 'signup-city', '!!!'],
        act: 'finding withdraw',
      },
      {
        args: ['note', 'add', 'signup-city', '--what=x', '--ref=unit#signup-city/finding/!!!'],
        act: 'note add',
      },
    ];
    const readings = [];
    for (const c of cases) {
      const r = await unit(sb, ...c.args);
      readings.push({
        args: c.args.join(' '),
        code: r.code,
        stdout: r.stdout,
        stderr: r.stderr,
      });
    }
    expect(readings).toEqual(
      cases.map((c) => ({
        args: c.args.join(' '),
        code: 1,
        stdout: '',
        stderr: c.stderr ?? bad(c.act),
      })),
    );
  });

  it('finding update tells old flags from new and --rhythm passes through the old alias stamping the unit', async () => {
    const sb = fresh('finding-alias');
    plantRhythms(sb);
    await ok(sb, 'begin', 'team-handbook', '--objective=Handbook', '--rhythm=probe 1 OPEN');
    await ok(sb, 'finding', 'settle', 'team-handbook', 'HOLIDAY_DAYS', '--statement=Each person has 25 days of paid leave a year', '--reason=first reason');
    expect(
      await ok(
        sb,
        'finding',
        'update',
        'team-handbook',
        'HOLIDAY_DAYS',
        '--summary=Each person has 26 days of paid leave a year',
        '--rhythm=probe 2 CLOSE',
      ),
    ).toContain(
      'updated unit#team-handbook/finding/HOLIDAY_DAYS, part statement: not said\n  before: Each person has 25 days of paid leave a year\n  now: Each person has 26 days of paid leave a year\n  the trace keeps the whole piece as it stood\nnext: carry on\nnext gate: none; probe ends at 2 CLOSE\n',
    );
    expect(readUnitRecord(sb, 'team-handbook')).toContain('rhythm_stamp ::\n  name: "probe"\n  step: "2"\n  gate: "CLOSE"\n');
    await refused(
      sb,
      ['finding', 'update', 'team-handbook', 'HOLIDAY_DAYS', '--part=statement', '--set=x'],
      'refused: finding update: say whether it changed or was wrong, with why; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong\n',
    );
  });

  it('finding update --changed lands the change with a changed trace and answer', async () => {
    const sb = fresh('finding-changed');
    await ok(sb, 'begin', 'team-handbook', '--objective=Handbook');
    await ok(
      sb,
      'finding',
      'settle',
      'team-handbook',
      'LEAVE_DAYS',
      '--statement=Each person has 25 days of paid leave a year',
      '--reason=the contract says so',
    );
    expect(
      await ok(
        sb,
        'finding',
        'update',
        'team-handbook',
        'LEAVE_DAYS',
        '--part=statement',
        '--replace=25 days',
        '--with=26 days',
        '--changed=the contract now allows 26 days',
      ),
    ).toBe(
      'updated unit#team-handbook/finding/LEAVE_DAYS, part statement: changed: the contract now allows 26 days\n' +
        '  before: Each person has 25 days of paid leave a year\n' +
        '  now: Each person has 26 days of paid leave a year\n' +
        '  the trace keeps the whole piece as it stood\n' +
        'next: carry on\n',
    );
    const stored = readUnitRecord(sb, 'team-handbook/finding/LEAVE_DAYS');
    expect(stored).toContain('statement: "Each person has 26 days of paid leave a year"\n');
    expect(stored).toContain('_change: "changed"\n');
    expect(stored).toContain('_version: "2"\n');
    const trace = readUnitRecord(sb, '_trace/team-handbook/finding/LEAVE_DAYS/1');
    expect(trace).toContain('change: "changed"\nwhy: "the contract now allows 26 days"\npart: "statement (exact stretch)"\n');
    expect(trace).toContain('statement: "Each person has 25 days of paid leave a year"\n');
    const history = await ok(sb, 'history', 'unit#team-handbook/finding/LEAVE_DAYS');
    expect(history.replace(/^  \d{4}-\d{2}-\d{2} \d{2}:\d{2}(?: UTC)? /gm, '  ')).toBe(
      'history of unit#team-handbook/finding/LEAVE_DAYS\n' +
        '  part statement (exact stretch), changed: the contract now allows 26 days; before: Each person has 25 days of paid leave a year\n',
    );
  });
});

describe.concurrent('ctx unit reads on a record drawer', () => {
  it('get reads several addresses, the old path alias, --json, lane views, and refusals', async () => {
    const sb = fresh('get');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=Find the city');
    await ok(sb, 'note', 'add', 'signup-city', '--what=a note about nothing');
    await ok(sb, 'note', 'let-go', 'signup-city', 'n1', '--why=it was a bad day');
    expect(await ok(sb, 'get', 'signup-city/task/find-the-drop')).toBe(
      'unit#signup-city/scope/find-the-drop: Find the city\n  status: in_hand\n  part of: unit#signup-city\n  title: find-the-drop\n',
    );
    expect(await ok(sb, 'get', 'unit#signup-city/note/n1')).toContain(
      'unit#signup-city/note/n1: a note about nothing\n  status: let_go\n  left why: let go: it was a bad day\n',
    );
    expect(await ok(sb, 'get', 'unit#signup-city/scope/find-the-drop')).toBe(
      'unit#signup-city/scope/find-the-drop: Find the city\n  status: in_hand\n  part of: unit#signup-city\n  title: find-the-drop\n',
    );
    expect(await ok(sb, 'get', 'unit#signup-city')).toContain('unit#signup-city: Ship the form\n');
    await refused(
      sb,
      ['get', 'unit#signup-city/finding/NO_SUCH'],
      'refused: get: unit#signup-city/finding/NO_SUCH names nothing; check the address\n',
    );
    const two = await ok(sb, 'get', 'unit#signup-city/scope/find-the-drop', 'unit#signup-city/note/n1');
    expect(two).toContain('unit#signup-city/scope/find-the-drop: Find the city\n');
    expect(two).toContain('unit#signup-city/note/n1: a note about nothing\n');
    const json = await ok(sb, 'get', 'signup-city/task/find-the-drop', '--json');
    expect(JSON.parse(json)).toMatchObject({
      address: 'unit#signup-city/scope/find-the-drop',
      container: 'scope',
      name: 'find-the-drop',
      objective: 'Find the city',
      status: 'in_hand',
    });
    plantUnitRecord(
      sb,
      'signup-city/lane/write-export',
      'brief ::\n  goal: Write the export\n  report: CHANGED :: what changed\nreport ::\n  CHANGED ::\n    wrote the export\nhanded_from: "unit#signup-city/scope/find-the-drop"\n_born: "2026-12-25T09:02:00.000003Z"\n_changed: "2026-12-25T09:02:00.000003Z"\n_change: "not_said"\n_version: "1"\n',
    );
    const brief = await ok(sb, 'get', 'unit#signup-city/lane/write-export/brief');
    expect(brief).toContain('Write the export');
    const report = await ok(sb, 'get', 'unit#signup-city/lane/write-export/report');
    expect(report).toContain('CHANGED');
    expect(report).toContain('wrote the export');
    expect(await ok(sb, 'get', 'unit#signup-city/task/find-the-drop')).toBe(
      'unit#signup-city/scope/find-the-drop: Find the city\n  status: in_hand\n  part of: unit#signup-city\n  title: find-the-drop\n',
    );
    expect(await ok(sb, 'get', 'unit#signup-city/lane/write-export/recipe')).toContain('Write the export');
    expect(await ok(sb, 'history', 'unit#signup-city/task/find-the-drop')).toMatch(
      /^history of unit#signup-city\/scope\/find-the-drop\n/,
    );

    // A store record live and one removed with a standing removal record; a docs entry removed
    // with its removal record; mixed owners read in order in text and JSON.
    expect((await run(sb, ['store', 'put', 'containers/notes', '--description=the notes', '--minting=given', '--add-fields=text: optional line'])).code).toBe(0);
    expect((await run(sb, ['store', 'put', 'notes/n1', '--text=one'])).code).toBe(0);
    expect((await run(sb, ['store', 'put', 'notes/n2', '--text=two'])).code).toBe(0);
    rmSync(join(sb, '.contexture/store/notes/n2'));
    mkdirSync(join(sb, '.contexture/store/_trace/notes/n2'), { recursive: true });
    writeFileSync(
      join(sb, '.contexture/store/_trace/notes/n2/removed'),
      'removed: "true"\nwhy: "the memo was let go"\nat: "2026-12-25T09:40:03.120544Z"\n',
    );
    mkdirSync(join(sb, '.contexture/extensions/modules/docs'), { recursive: true });
    writeFileSync(
      join(sb, '.contexture/extensions/modules/docs/data'),
      'root: .contexture/docs\nsuffix: .md\nkey: <repo>/<path...>\n',
    );
    mkdirSync(join(sb, '.contexture/docs/_trace/workspace/handbook/pitfalls/P1'), { recursive: true });
    writeFileSync(
      join(sb, '.contexture/docs/_trace/workspace/handbook/pitfalls/P1/removed.md'),
      'removed: "true"\nwhy: "the pitfall was retracted"\nat: "2026-12-25T09:41:03.120544Z"\n',
    );
    expect(await ok(sb, 'get', 'store#notes/n2')).toBe(
      'store#notes/n2: removed\n  why: the memo was let go\n  at: 2026-12-25T09:40:03.120544Z\n',
    );
    expect(await ok(sb, 'get', 'docs#workspace/handbook/pitfalls/P1')).toBe(
      'docs#workspace/handbook/pitfalls/P1: removed\n  why: the pitfall was retracted\n  at: 2026-12-25T09:41:03.120544Z\n',
    );
    const mixed = await ok(sb, 'get', 'unit#signup-city/scope/find-the-drop', 'store#notes/n1');
    expect(mixed).toContain('unit#signup-city/scope/find-the-drop: Find the city\n');
    expect(mixed).toContain('text: "one"\n');
    const mixedJson = JSON.parse(await ok(sb, 'get', 'unit#signup-city/scope/find-the-drop', 'store#notes/n1', '--json'));
    expect(mixedJson).toHaveLength(2);
    expect(mixedJson[0]).toMatchObject({ address: 'unit#signup-city/scope/find-the-drop' });
    expect(mixedJson[1]).toMatchObject({ address: 'store#notes/n1' });
    const removedJson = JSON.parse(await ok(sb, 'get', 'store#notes/n2', '--json'));
    expect(removedJson).toMatchObject({
      address: 'store#notes/n2',
      status: 'removed',
      why: 'the memo was let go',
      at: '2026-12-25T09:40:03.120544Z',
    });
  });

  it('history and events answer their usage lines at the door', async () => {
    const sb = fresh('trace-usage');
    const h = await unit(sb, 'history');
    expect([h.code, h.stdout, h.stderr]).toEqual([
      1,
      '',
      'Usage: ctx unit history <address>\nhelp: ctx unit help\n',
    ]);
    const e = await unit(sb, 'events');
    expect([e.code, e.stdout, e.stderr]).toEqual([
      1,
      '',
      'Usage: ctx unit events <unit>\nhelp: ctx unit help\n',
    ]);
  });

  it('history and events read traces through the record path and answer pinned lines', async () => {
    const sb = fresh('trace');
    await ok(sb, 'begin', 'signup-city', '--objective=Ship the form');
    await ok(
      sb,
      'finding',
      'settle',
      'signup-city',
      'NUMBER_RULE',
      '--statement=Numbers restart each January',
      '--reason=the contract says so',
    );
    await ok(
      sb,
      'finding',
      'update',
      'signup-city',
      'NUMBER_RULE',
      '--part=statement',
      '--set=Numbers restart each month',
      '--wrong=the contract says month',
    );
    const noTime = (s: string) => s.replace(/^  \d{4}-\d{2}-\d{2} \d{2}:\d{2}(?: UTC)? /gm, '  ');
    const history = await ok(sb, 'history', 'unit#signup-city/finding/NUMBER_RULE');
    expect(history).toMatch(/^history of unit#signup-city\/finding\/NUMBER_RULE\n {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} /);
    expect(noTime(history)).toBe(
      'history of unit#signup-city/finding/NUMBER_RULE\n' +
        '  part statement, it was wrong: the contract says month; before: Numbers restart each January\n',
    );
    const events = await ok(sb, 'events', 'signup-city');
    expect(events).toMatch(/^events of signup-city in order of time:\n {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC /);
    expect(noTime(events)).toBe(
      'events of signup-city in order of time:\n' +
        '  unit begun: Ship the form\n' +
        '  finding NUMBER_RULE settled: Numbers restart each January\n' +
        '  updated unit#signup-city/finding/NUMBER_RULE, part statement, it was wrong: the contract says month\n',
    );
    await ok(sb, 'scope', 'begin', 'signup-city', 'find-the-drop', '--objective=Find the city');
    await ok(
      sb,
      'scope',
      'update',
      'signup-city',
      'find-the-drop',
      '--part=objective',
      '--set=Find where the city is lost',
      '--changed=clearer',
    );
    const scopeHistory = await ok(sb, 'history', 'unit#signup-city/scope/find-the-drop');
    expect(scopeHistory).toMatch(/^history of unit#signup-city\/scope\/find-the-drop\n {2}\d{4}-\d{2}-\d{2} \d{2}:\d{2} /);
    expect(noTime(scopeHistory)).toBe(
      'history of unit#signup-city/scope/find-the-drop\n' +
        '  part objective, changed: clearer; before: Find the city\n',
    );
    await ok(
      sb,
      'update',
      'unit#signup-city',
      '--part=objective',
      '--set=Ship the signup form',
      '--changed=clearer',
    );
    const unitHistory = await ok(sb, 'history', 'unit#signup-city');
    expect(noTime(unitHistory)).toBe(
      'history of unit#signup-city\n' +
        '  part objective, changed: clearer; before: Ship the form\n',
    );
    await ok(sb, 'scope', 'park', 'signup-city', 'find-the-drop');
    const parkedHistory = await ok(sb, 'history', 'unit#signup-city/scope/find-the-drop');
    expect(noTime(parkedHistory)).toContain('  part status, not said; before: in_hand\n');
    expect(await ok(sb, 'events', 'unit#signup-city')).toMatch(/^events of signup-city in order of time:\n/);
  });

  it('refers, search, and check answer pinned and refuse as their rows say', async () => {
    const sb = fresh('reads');
    await ok(sb, 'begin', 'team-handbook', '--objective=Handbook');
    await ok(sb, 'scope', 'begin', 'team-handbook', 'leave-policy', '--objective=Write the leave section');
    await ok(sb, 'finding', 'settle', 'team-handbook', 'HOLIDAY_DAYS', '--statement=Each person has 25 days of paid leave', '--reason=the contract says so', '--in=leave-policy');
    await ok(sb, 'scope', 'begin', 'team-handbook', 'unreferenced', '--objective=Nothing refers here', '--later', '--part-of=none');
    await ok(sb, 'note', 'add', 'team-handbook', '--what=The calendar shows leave', '--ref=unit#team-handbook/finding/HOLIDAY_DAYS');
    expect(await ok(sb, 'refers', 'unit#team-handbook/finding/HOLIDAY_DAYS')).toBe(
      'what refers to unit#team-handbook/finding/HOLIDAY_DAYS:\n  unit#team-handbook/note/n1\n',
    );
    expect(JSON.parse(await ok(sb, 'refers', 'unit#team-handbook/finding/HOLIDAY_DAYS', '--json'))).toMatchObject({
      unit: 'unit#team-handbook/finding/HOLIDAY_DAYS',
    });
    await refused(
      sb,
      ['refers', 'unit#team-handbook/scope/unreferenced'],
      'refused: refers: nothing refers to unit#team-handbook/scope/unreferenced; check the address or read it whole (ctx unit get unit#team-handbook/scope/unreferenced)\n',
    );
    await ok(sb, 'note', 'add', 'team-handbook', '--what=The policy names the manager', '--ref=unit#team-handbook/scope/leave-policy');
    expect(await ok(sb, 'refers', 'unit#team-handbook/task/leave-policy')).toBe(
      'what refers to unit#team-handbook/scope/leave-policy:\n  unit#team-handbook/finding/HOLIDAY_DAYS\n  unit#team-handbook/note/n2\n',
    );
    expect(await ok(sb, 'search', 'calendar', '--unit=team-handbook')).toBe(
      "search team-handbook for 'calendar':\n  unit#team-handbook/note/n1 [in front]: The calendar shows leave\n",
    );
    expect(await ok(sb, 'search', 'absent-word', '--unit=team-handbook')).toBe(
      "search team-handbook for 'absent-word':\n",
    );
    await refused(
      sb,
      ['search', 'calendar', '--tree'],
      'refused: search: unknown flag --tree; read the shared search syntax in ctx unit help search\n',
    );
    expect(await ok(sb, 'check', 'team-handbook')).toBe(
      'checked unit team-handbook against the declarations: 6 records, every one as declared\n',
    );
    await refused(
      sb,
      ['check', 'team-handbook', 'notes'],
      'refused: check: notes is not a declared container; see the declarations (ctx unit check team-handbook)\n',
    );
    plantUnitRecord(
      sb,
      'team-handbook/scope/leave-policy',
      'objective: "Write the leave section"\nstatus: "weird"\npart_of: "unit#team-handbook"\ntitle: "leave-policy"\n_born: "2026-12-25T09:02:00.000003Z"\n_changed: "2026-12-25T09:02:00.000003Z"\n_change: "not_said"\n_version: "1"\n',
    );
    await refused(
      sb,
      ['check', 'team-handbook'],
      'unit team-handbook: 1 records break their declarations\nrefused: check: unit#team-handbook/scope/leave-policy: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)\n',
    );
    plantUnitRecord(
      sb,
      'team-handbook/scope/second-broken',
      'objective: "Another broken scope"\nstatus: "weird"\npart_of: "unit#team-handbook"\ntitle: "second-broken"\n_born: "2026-12-25T09:03:00.000004Z"\n_changed: "2026-12-25T09:03:00.000004Z"\n_change: "not_said"\n_version: "1"\n',
    );
    await refused(
      sb,
      ['check', 'team-handbook'],
      'unit team-handbook: 2 records break their declarations\nrefused: check: unit#team-handbook/scope/leave-policy: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)\nrefused: check: unit#team-handbook/scope/second-broken: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)\n',
    );
  });
});
