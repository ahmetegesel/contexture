import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { unit } from '../support/unit';
import { plantUnitDeclarations, readUnitRecord } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `hur-${label}`);
  plantUnitDeclarations(sb);
  return sb;
};

const ok = async (sb: string, ...args: string[]) => {
  const r = await unit(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
};

const USAGE_LINES = `  ctx unit begin <unit> --objective="..." [--note="..."] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm="<name> <N> <GATE>"]
  ctx unit check <unit> [<container>]
  ctx unit close <unit> --outcome="..." [--rhythm="<name> <N> <GATE>"]
  ctx unit diagnose [--leftovers] [--json]
  ctx unit events <unit>
  ctx unit finding <subcommand> <unit> [args...]
  ctx unit finding settle <unit> <NAME> --statement="..." [--reason="<why>"] [--digests=<note|address>...] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
  ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement="..." [--reason="<why>"] [--digests=<note|address>...] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
  ctx unit finding withdraw <unit> <NAME> --why="..." [--rhythm="<name> <N> <GATE>"]
  ctx unit finding update <unit> <NAME> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: settled_in, digests) [--rhythm="<name> <N> <GATE>"]
  ctx unit get <address>... [--json]
  ctx unit history <address>
  ctx unit lane <subcommand> <unit> <lane> [args...]
  ctx unit lane delegate <unit> <lane> --goal="..." --branch="..." --writes="..." --scope="..."... --report="..."... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/scope/<slug>>]... [--decision=<address>]... [--rhythm="<name> <N> <GATE>"] [--fact="..."]... [--substrate="..."] [--replace]
  ctx unit lane record <unit> <lane> --what="..." [--slug=<slug>] [--thread="<what it awaits>"] [--ref=<address>]...
  ctx unit lane report <unit> <lane> < report.txt
  ctx unit list [--active|--all] [--repo=<repo>]
  ctx unit load <unit> [<page>] [--lane=<lane>] [--json]
  ctx unit load refs <ref_1> ... <ref_N> [<page>]
  ctx unit migrate --sweep [--dry-run] [--delete] <unit> [<unit>...]
  ctx unit migrate --sweep [--dry-run] [--delete] --all
  ctx unit note <subcommand> <unit> [args...]
  ctx unit note add <unit> --what="..." [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<unit#<unit>/note/<note>>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
  ctx unit note let-go <unit> <note|address> --why="..." [--rhythm="<name> <N> <GATE>"]
  ctx unit note update <unit> <note|address> --part=about --set=<scope>[,<scope>...]|none (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: about) [--rhythm="<name> <N> <GATE>"]
  ctx unit plan <subcommand> <unit> [args...]
  ctx unit plan add <unit> [<scope>] --line="..."... [--rhythm="<name> <N> <GATE>"]
  ctx unit plan tick <unit> [<scope>] --line=<N>[,<N>...] [--rhythm="<name> <N> <GATE>"]
  ctx unit refers <address> [--all] [--json]
  ctx unit reopen <unit> [--changed="<why>" | --wrong="<why>"] [--rhythm="<name> <N> <GATE>"]
  ctx unit scope <subcommand> <unit> [args...]
  ctx unit scope begin <unit> <scope> --objective="..." [--criteria="..."] [--description="..."] [--details="..."] [--plan="..."]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
  ctx unit scope turn-to <unit> <scope> [--rhythm="<name> <N> <GATE>"]
  ctx unit scope park <unit> [<scope>] [--rhythm="<name> <N> <GATE>"]
  ctx unit scope conclude <unit> [<scope>] --outcome="..." [--met="..."] [--digests=<address>...] [--rhythm="<name> <N> <GATE>"]
  ctx unit scope drop <unit> [<scope>] --why="..." [--rhythm="<name> <N> <GATE>"]
  ctx unit scope reopen <unit> [<scope>] (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
  ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: part_of) [--rhythm="<name> <N> <GATE>"]
  ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]
  ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: repos, part_of, ref_units) [--rhythm="<name> <N> <GATE>"]
  ctx unit wait <subcommand> <unit> [args...]
  ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none [--child=<lane>] [--rhythm="<name> <N> <GATE>"]
  ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--rhythm="<name> <N> <GATE>"]
  ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--rhythm="<name> <N> <GATE>"] + finding settle <unit> <NAME> --statement="..." [--reason="<why>"] [--digests=<note|address>...] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
  ctx unit wait let-go <unit> <wait> --why="..." [--rhythm="<name> <N> <GATE>"]
  ctx unit wait update <unit> <wait> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: on, about, read_at, finding) [--rhythm="<name> <N> <GATE>"]`;

describe.concurrent('round three help usage, subcommand help, and refs updates', () => {
  it('ctx unit help --usage lists the 37 new commands usage lines and no old alias in table order and argv order', async () => {
    const sb = fresh('usage');
    const table = await ok(sb, 'help', '--usage');
    expect(table).toBe(`usage:\n${USAGE_LINES}\n`);
    const aliases = ['audit', 'board', 'bootstrap', 'entry', 'objective', 'record', 'refresh', 'refs', 'refs-to', 'stamp', 'task', 'transfer'];
    for (const alias of aliases) {
      expect(table).not.toMatch(new RegExp(`^ {2}ctx unit ${alias}(?: |$)`, 'm'));
    }
    for (const pair of ['finding add', 'finding show', 'finding supersede', 'finding drop', 'finding list']) {
      expect(table).not.toContain(`ctx unit ${pair} `);
    }
    const argv = [
      'begin', 'close', 'reopen', 'update', 'scope', 'plan', 'note', 'wait', 'finding', 'lane',
      'load', 'get', 'history', 'refers', 'events', 'search', 'check', 'list', 'diagnose', 'migrate',
    ];
    const ordered = await ok(sb, 'help', '--usage', ...argv);
    expect(ordered.split('\n')[0]).toBe('usage:');
    expect(ordered.split('\n').slice(1).sort()).toEqual(table.split('\n').slice(1).sort());
    expect(await ok(sb, 'help', '--usage', 'task')).toBe(
      'usage:\n' +
        '  ctx unit scope begin <unit> <scope> --objective="..." [--criteria="..."] [--description="..."] [--details="..."] [--plan="..."]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: part_of) [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit scope turn-to <unit> <scope> [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit scope conclude <unit> [<scope>] --outcome="..." [--met="..."] [--digests=<address>...] [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit scope park <unit> [<scope>] [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit scope reopen <unit> [<scope>] (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit scope drop <unit> [<scope>] --why="..." [--rhythm="<name> <N> <GATE>"]\n' +
        '  ctx unit load <unit> [<page>] [--lane=<lane>] [--json]\n' +
        '  ctx unit load refs <ref_1> ... <ref_N> [<page>]\n' +
        '  ctx unit get <address>... [--json]\n',
    );
    expect(await ok(sb, 'help', '--usage', 'audit', 'finding')).toContain(
      '  ctx unit audit: gone (the old unit audit; ctx unit check <unit>)\n',
    );
    expect(await ok(sb, 'help', '--usage', 'audit', 'finding')).not.toContain('ctx unit finding add ');
    const top = await ok(sb, 'help');
    expect(top).toMatch(/^ {2}audit +gone: /m);
    expect(top).toMatch(/^ {2}task +quiet old alias of /m);
  });

  it('each subcommand of scope, plan, note, wait, and finding answers its help with body, usage, and exit codes', async () => {
    const sb = fresh('subhelp');
    const pairs = [
      ['scope', 'begin'], ['scope', 'turn-to'], ['scope', 'park'], ['scope', 'conclude'],
      ['scope', 'drop'], ['scope', 'reopen'], ['scope', 'update'],
      ['plan', 'add'], ['plan', 'tick'],
      ['note', 'add'], ['note', 'let-go'], ['note', 'update'],
      ['wait', 'on'], ['wait', 'arrived'], ['wait', 'let-go'], ['wait', 'update'],
      ['finding', 'settle'], ['finding', 'replace'], ['finding', 'withdraw'], ['finding', 'update'],
      ['finding', 'add'], ['finding', 'show'], ['finding', 'supersede'], ['finding', 'drop'],
      ['finding', 'list'],
    ];
    for (const [verb, sub] of pairs) {
      const out = await ok(sb, 'help', verb, sub);
      expect(out, `${verb} ${sub}`).toMatch(new RegExp(`^ctx unit ${verb} ${sub}: \\S`));
      expect(out, `${verb} ${sub}`).toContain(`\nusage:\n  ctx unit ${verb} ${sub} `);
      expect(out, `${verb} ${sub}`).toContain('\nhelp:\n  ');
      expect(out, `${verb} ${sub}`).toMatch(/\n  exit codes: 0 /);
    }
  });

  it('scope update and finding update with --part=refs take --add and --replace with --with, each reference checked', async () => {
    const sb = fresh('refs');
    const a = 'file#.contexture/config';
    const b = 'file#.contexture/laws/core.md';
    const c = 'file#.contexture/storage/README.md';
    const d = 'file#.contexture/modules/unit/laws';
    await ok(sb, 'begin', 'u', '--objective=U');
    await ok(sb, 'scope', 'begin', 'u', 's', '--objective=S', `--ref=${a}`, `--ref=${b}`);
    await ok(sb, 'finding', 'settle', 'u', 'F1', '--statement=The fact', '--reason=the human said so');
    const added = await ok(
      sb, 'scope', 'update', 'u', 's', '--part=refs', '--add=unit#u/finding/F1', '--changed=probe',
    );
    expect(added).toContain(`  before: ${a}, ${b}\n  now: ${a}, ${b}, unit#u/finding/F1\n`);
    expect(readUnitRecord(sb, 'u/scope/s')).toContain(
      `ref: "${a}"\nref: "${b}"\nref: "unit#u/finding/F1"\n`,
    );
    const replaced = await ok(
      sb, 'scope', 'update', 'u', 's', '--part=refs', `--replace=${b}`, `--with=${d}`, '--wrong=the wrong file',
    );
    expect(replaced).toContain(
      `  before: ${a}, ${b}, unit#u/finding/F1\n  now: ${a}, ${d}, unit#u/finding/F1\n`,
    );
    expect(readUnitRecord(sb, 'u/scope/s')).toContain(`ref: "${a}"\nref: "${d}"\nref: "unit#u/finding/F1"\n`);
    const bad = await unit(sb, 'scope', 'update', 'u', 's', '--part=refs', '--add=file#.contexture/nope', '--changed=probe');
    expect([bad.code, bad.stdout, bad.stderr]).toEqual([
      1,
      '',
      'refused: scope update: file#.contexture/nope names nothing; check the address or drop the flag (--add)\n',
    ]);
    const missing = await unit(sb, 'scope', 'update', 'u', 's', '--part=refs', `--replace=${b}`, `--with=${c}`, '--changed=probe');
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([
      1,
      '',
      'refused: scope update: the text to replace is not in refs of unit#u/scope/s; read it whole (ctx unit get unit#u/scope/s)\n',
    ]);

    await ok(sb, 'finding', 'update', 'u', 'F1', '--part=refs', `--set=${a},${b}`, '--changed=grounding');
    const fadd = await ok(sb, 'finding', 'update', 'u', 'F1', '--part=refs', `--add=${c}`, '--changed=grounding');
    expect(fadd).toContain(`  before: ${a}, ${b}\n  now: ${a}, ${b}, ${c}\n`);
    expect(readUnitRecord(sb, 'u/finding/F1')).toContain(`ref: "${a}"\nref: "${b}"\nref: "${c}"\n`);
    const freplace = await ok(
      sb, 'finding', 'update', 'u', 'F1', '--part=refs', `--replace=${b}`, `--with=${d}`, '--wrong=the wrong file',
    );
    expect(freplace).toContain(`  before: ${a}, ${b}, ${c}\n  now: ${a}, ${d}, ${c}\n`);
    expect(readUnitRecord(sb, 'u/finding/F1')).toContain(`ref: "${a}"\nref: "${d}"\nref: "${c}"\n`);
    const fbad = await unit(sb, 'finding', 'update', 'u', 'F1', '--part=refs', '--add=file#.contexture/nope', '--changed=grounding');
    expect([fbad.code, fbad.stdout, fbad.stderr]).toEqual([
      1,
      '',
      'refused: finding update: file#.contexture/nope names nothing; check the address or drop the flag (--add)\n',
    ]);
  });
});
