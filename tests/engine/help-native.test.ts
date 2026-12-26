import { cpSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { verb, verbWith, writeModule } from '../support/modules';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { run } from '../support/unit';
import { engineSandbox } from './fixture';
// the engine sandbox warns its broken fixture shapes on every dispatch; a row reads its own lines
const own = (stderr: string): string =>
  stderr
    .split('\n')
    .filter((l) => l && !/^ctx: (skipping|reserved name refused|help is engine-owned)/.test(l))
    .map((l) => `${l}\n`)
    .join('');
describe.concurrent('the engine-owned help', () => {
  let sb: string;
  beforeAll(() => {
    sb = engineSandbox('help');
    writeModule(sb, 'modules', 'awkmod', {
      manifest: '# summary: an awk verb fixture\n',
      verbs: [verbWith('show', 'an awk verb', '#!/usr/bin/awk -f', 'BEGIN { print "RAN" }', '# usage: ctx awkmod show', '# help: prints the awk verb table')],
    });
  });

  it('CT-D2 [the-engine-r4]: bare ctx prints the summary rc 0; help with an extra argument refuses rc 1', async () => {
    const bare = await run(sb, []);
    expect(bare.code).toBe(0);
    expect(bare.stdout).toContain('ctx: the workspace command binder');
    const extra = await run(sb, ['help', 'extra']);
    expect(extra.code).toBe(1);
    expect(extra.stderr).toContain('help accepts only --all as an extra argument');
  });

  it('CT-D3 [the-engine-r4, general/cli-help]: ctx --help with an extra argument names the argument and the help form rc 1', async () => {
    const extra = await run(sb, ['--help', 'extra']);
    expect([extra.code, extra.stdout]).toEqual([1, '']);
    expect(extra.stderr).toBe("ctx: unexpected argument 'extra' after --help (ctx --help prints the summary)\n");
    const short = await run(sb, ['-h', 'extra']);
    expect([short.code, short.stdout]).toEqual([1, '']);
    expect(short.stderr).toBe("ctx: unexpected argument 'extra' after -h (ctx --help prints the summary)\n");
  });

  it('CT-D2 [the-engine-r4]: help --all renders every module block with its verb summaries', async () => {
    const r = await run(sb, ['help', '--all']);
    expect(r.code).toBe(0);
    for (const s of ['module good:', 'module unit:', 'say hi']) expect(r.stdout).toContain(s);
  });

  it('CT-A1 [the-engine-r4, modules-r2]: bare ctx <module> prints its verb table rc 0', async () => {
    const r = await run(sb, ['good']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('ctx good: a good fixture module');
    expect(r.stdout).toMatch(/^ {2}hi +say hi$/m);
  });

  it('CT-A1 [the-engine-r4, modules-r2]: ctx <module> help <verb> renders its summary, usage, and help lines', async () => {
    const r = await run(sb, ['good', 'help', 'hi']);
    expect(r.code).toBe(0);
    for (const s of ['say hi', 'ctx good hi [<name>]', 'prints hi, optionally to a name']) expect(r.stdout).toContain(s);
  });

  it('CT-A1 [the-engine-r4]: a private scripts/help file is not a verb; help of an unknown verb refuses rc 1', async () => {
    const r = await run(sb, ['good', 'help']);
    expect(r.stdout).not.toContain('shadow-help');
    expect((await run(sb, ['good', 'help', 'nosuch'])).code).toBe(1);
  });

  it('CT-A1 [the-engine-r4]: ctx good help --usage prints only the declared usage lines in table order or argv order with no summary or help prose', async () => {
    const all = await run(sb, ['good', 'help', '--usage']);
    expect([all.code, all.stdout, own(all.stderr)]).toEqual([0, 'usage:\n  ctx good hi [<name>]\n  ctx good env [args...]\n', '']);
    const ordered = await run(sb, ['good', 'help', '--usage', 'env', 'hi']);
    expect([ordered.code, ordered.stdout, own(ordered.stderr)]).toEqual([0, 'usage:\n  ctx good env [args...]\n  ctx good hi [<name>]\n', '']);
  });

  it.for([
    ['awkmod', 'show', '--help', 'prints the awk verb table'],
    ['awkmod', 'show', '-h', 'prints the awk verb table'],
    ['good', 'hi', '--help', 'prints hi, optionally to a name'],
    ['good', 'hi', '-h', 'prints hi, optionally to a name'],
  ] as const)('N1 [the-engine-r7]: a sole %s %s %s prints the verb table the engine renders on stdout rc 0, and the verb never runs', async ([m, v, flag, line]) => {
    const table = await run(sb, [m, 'help', v]);
    const r = await run(sb, [m, v, flag]);
    expect([r.code, own(r.stderr)]).toEqual([0, '']);
    expect(r.stdout).toBe(table.stdout);
    expect(r.stdout).toContain(line);
    expect(r.stdout).not.toMatch(/RAN|^hi /m);
  });

  it.for(['--help', '-h'])('N1 [the-engine-r7]: %s followed by more refuses rc 1 with one stderr line naming the sole form, and the verb never runs', async (flag) => {
    const r = await run(sb, ['good', 'hi', flag, 'x']);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(own(r.stderr)).toBe(`ctx: good hi: ${flag} takes no further argument; help is ctx good hi ${flag} alone\n`);
  });

  it('N1 [the-engine-r7]: null check: the awk verb runs without the flag, and a help flag after the first argument reaches the verb', async () => {
    expect((await run(sb, ['awkmod', 'show'])).stdout).toBe('RAN\n');
    expect((await run(sb, ['good', 'env', 'x', '--help'])).stdout).toContain('argv=x --help\n');
    expect((await run(sb, ['good', 'hi', 'help'])).stdout).toBe('hi help\n');
  });

  it('N1 [the-engine-r7]: a verb whose header carries only its summary prints that line alone, rc 0, nothing warned', async () => {
    writeModule(sb, 'modules', 'barehelp', { manifest: '# summary: a summary only fixture\n', verbs: [verb('only', 'a verb with only its summary', 'echo RAN')] });
    const r = await run(sb, ['barehelp', 'only', '-h']);
    expect([r.code, r.stdout, own(r.stderr)]).toEqual([0, 'ctx barehelp only: a verb with only its summary\n', '']);
  });
});
describe.concurrent('the subcommand grammar: # subcommand: sections in the leading header block', () => {
  let sb: string;
  const goTable = [
    'ctx sx go: a verb with sections',
    '',
    'usage:',
    '  ctx sx go <subcommand> [args...]',
    '',
    'help:',
    '  the verb line',
    '',
    'subcommands:',
    '  one        the first subcommand',
    '  two        ctx sx go two [--y]',
    '  three',
    '',
    'detail: ctx sx help go <subcommand>',
    '',
    'hook sub=[]',
    '',
  ].join('\n');
  const sections: Record<string, string> = {
    one: 'ctx sx go one: the first subcommand\n\nusage:\n  ctx sx go one <x>\n\nhelp:\n  one\'s help\n\nhook sub=[one]\n',
    two: 'ctx sx go two\n\nusage:\n  ctx sx go two [--y]\n\nhook sub=[two]\n',
    three: 'ctx sx go three\n\nhelp:\n  three\'s help\n\nhook sub=[three]\n',
  };
  const warnings = [
    'ctx: sx bad: duplicate subcommand shadowed: one (the first section wins)',
    'ctx: sx bad: help is never a subcommand; its section is ignored',
    "ctx: sx bad: subcommand 'Bad.name' breaks the slug rule (letters, digits, underscore, and dash, starting with a letter or digit); its section is ignored",
    "ctx: sx bad: help-from in subcommand 'two' is ignored; the verb's declaration serves every section",
    '',
  ].join('\n');
  beforeAll(() => {
    sb = stage('posix', 'help-sections');
    writeModule(sb, 'modules', 'sx', {
      manifest: '# summary: the subcommand grammar fixture\n',
      verbs: [
        verb(
          'go',
          'a verb with sections',
          ['if [ "${CTX_HELP:-}" = 1 ]; then printf "hook sub=[%s]\\n" "$CTX_HELP_SUB"; exit 0; fi', 'printf "RAN %s\\n" "$*"'].join('\n'),
          '# usage: ctx sx go <subcommand> [args...]',
          '# help: the verb line',
          '# help-from: code',
          '# subcommand: one the first subcommand',
          '# usage: ctx sx go one <x>',
          "# help: one's help",
          '# subcommand: two',
          '# usage: ctx sx go two [--y]',
          '# subcommand: three',
          "# help: three's help",
        ),
        verb('plain', 'a flat verb', 'printf "RAN %s\\n" "$*"'),
        verb(
          'bad',
          'a verb with section defects',
          'printf "RAN %s\\n" "$*"',
          '# usage: ctx sx bad <subcommand>',
          '# subcommand: one the first',
          '# usage: ctx sx bad one',
          '# subcommand: one a duplicate',
          '# usage: ctx sx bad one DUP',
          '# subcommand: help a help section',
          '# usage: ctx sx bad help HELP',
          '# subcommand: Bad.name x',
          '# usage: ctx sx bad Bad.name BAD',
          '# subcommand: two',
          '# help-from: code',
          "# help: two's help",
        ),
      ],
      files: {
        'scripts/priv': '#!/bin/sh\nprintf "RAN\\n"\n',
        'scripts/late': '#!/bin/sh\nprintf "RAN %s\\n" "$*"\n',
        'help/late': 'summary: a help file with no command line\nusage: ctx sx late\n',
      },
    });
    writeModule(sb, 'modules', 'sd', {
      manifest: '# summary: the diagnose route fixture\n',
      verbs: [verb('diagnose', 'a diagnose verb with a section', 'printf "RAN %s\\n" "$*"', '# usage: ctx sd diagnose <subcommand>', '# subcommand: one the first', '# usage: ctx sd diagnose one')],
    });
  });

  it('[the-engine-r3, modules-r2]: only a manifest command line declares a verb: a script with a help file but no command line stays unlisted and undispatchable', async () => {
    const listing = await run(sb, ['sx', 'help']);
    expect([listing.code, listing.stderr]).toEqual([0, '']);
    expect(listing.stdout.split(/^verbs:$/m)[1]?.split('\n\n')[0]?.trim().split('\n').map((l) => l.trim().split(/ +/)[0])).toEqual(['go', 'plain', 'bad']);
    expect((await run(sb, ['sx', 'help', 'late'])).code).toBe(1);
    expect((await run(sb, ['sx', 'late', 'latesub', '-h'])).code).toBe(1);
    const priv = await run(sb, ['sx', 'priv']);
    expect([priv.code, priv.stdout, priv.stderr.split('\n')[0]]).toEqual([1, '', 'ctx: unknown verb: priv']);
    expect((await run(sb, ['sx', 'help', 'go'])).stdout).toContain('hook sub=[]');
  });
  it('[the-engine-r4]: the usage lines of ctx help and of the module table name the subcommand form help [<verb> [<sub>]]', async () => {
    expect((await run(sb, ['help'])).stdout).toContain("\n  ctx <module> help [<verb> [<sub>]]  the module's verb table; one verb's detail with <verb>, one subcommand's with <sub>\n");
    expect((await run(sb, ['sx', 'help'])).stdout).toContain('\nusage:\n  ctx sx <verb> [args...]\n  ctx sx help [<verb> [<sub>]]\n');
  });

  it('[the-engine-r4]: ctx <module> help --usage prints the declared section usage lines after the verb, no hook output, and refuses an unknown verb like help <verb>', async () => {
    const sections = await run(sb, ['sx', 'help', '--usage', 'go']);
    expect([sections.code, sections.stdout, sections.stderr]).toEqual([0, 'usage:\n  ctx sx go <subcommand> [args...]\n  ctx sx go one <x>\n  ctx sx go two [--y]\n', '']);
    const unknown = await run(sb, ['sx', 'help', '--usage', 'nosuch']);
    expect([unknown.code, unknown.stdout]).toEqual([1, '']);
    expect(unknown.stderr.startsWith('ctx: unknown verb: nosuch\n')).toBe(true);
    expect(unknown.stderr).toContain('ctx sx: the subcommand grammar fixture');
  });

  it('[the-engine-r4]: ctx <module> help <verb> prints the verb table, then the subcommands table (the section text, else its first usage line, else the name) and the detail line, then the hook output', async () => {
    for (const args of [['sx', 'help', 'go'], ['sx', '-h', 'go'], ['sx', 'go', '-h'], ['sx', 'go', '--help']]) {
      expect(await run(sb, args).then((r) => [r.code, r.stdout, r.stderr]), args.join(' ')).toEqual([0, goTable, '']);
    }
  });

  it.for(['one', 'two', 'three'])('[the-engine-r4, the-engine-r7]: section %s: ctx sx help go <sub>, ctx sx --help go <sub>, and a sole -h or --help after it print the section table, the hook run with CTX_HELP_SUB, rc 0', async (s) => {
    for (const args of [['sx', 'help', 'go', s], ['sx', '--help', 'go', s], ['sx', 'go', s, '-h'], ['sx', 'go', s, '--help']]) {
      expect(await run(sb, args).then((r) => [r.code, r.stdout, r.stderr]), args.join(' ')).toEqual([0, sections[s], '']);
    }
  });

  it('[the-engine-r5]: an unknown word in the subcommand slot, help among them, refuses rc 1 with one stderr line and the verb table on stderr, and the verb never runs', async () => {
    for (const args of [['four'], ['four', '-h'], ['help'], ['help', 'one'], ['Bad.name']]) {
      const r = await run(sb, ['sx', 'go', ...args]);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', `ctx: sx go: unknown subcommand: ${args[0]}\n${goTable}`]);
    }
    expect(await run(sb, ['sx', 'help', 'go', 'four']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([1, '', `ctx: sx go: unknown subcommand: four\n${goTable}`]);
    const late = await run(sb, ['sx', 'help', 'late', 'x']);
    expect([late.code, late.stdout]).toEqual([1, '']);
    expect(late.stderr).toContain('ctx: unknown verb: late');
  });

  it('[the-engine-r5, the-engine-r7]: an absent subcommand, a dash first argument, a declared one with arguments, and a help flag further along reach the verb; a verb without sections takes any first word', async () => {
    const ran = async (...args: string[]): Promise<[number, string, string]> => run(sb, ['sx', 'go', ...args]).then((r) => [r.code, r.stdout, r.stderr]);
    expect(await ran()).toEqual([0, 'RAN \n', '']);
    expect(await ran('--y', 'four')).toEqual([0, 'RAN --y four\n', '']);
    expect(await ran('one', 'a', 'b')).toEqual([0, 'RAN one a b\n', '']);
    expect(await ran('one', 'x', '-h')).toEqual([0, 'RAN one x -h\n', '']);
    expect(await run(sb, ['sx', 'plain', 'anything']).then((r) => [r.code, r.stdout])).toEqual([0, 'RAN anything\n']);
  });

  it('[the-engine-r5, the-engine-r7]: ctx <module> --diagnose checks a declared subcommand as ctx <module> diagnose does: an unknown word refuses with the verb table on stderr, a sole -h after a declared one prints its section, a declared one with arguments runs', async () => {
    const table = (await run(sb, ['sd', 'help', 'diagnose'])).stdout;
    const section = (await run(sb, ['sd', 'help', 'diagnose', 'one'])).stdout;
    expect(section).toMatch(/^ctx sd diagnose one: the first\n/);
    for (const route of [['sd', 'diagnose'], ['sd', '--diagnose']]) {
      expect(await run(sb, [...route, 'bogus']).then((r) => [r.code, r.stdout, r.stderr]), route.join(' ')).toEqual([1, '', `ctx: sd diagnose: unknown subcommand: bogus\n${table}`]);
      expect(await run(sb, [...route, 'one', '-h']).then((r) => [r.code, r.stdout, r.stderr]), route.join(' ')).toEqual([0, section, '']);
      expect(await run(sb, [...route, 'one', 'x']).then((r) => [r.code, r.stdout, r.stderr]), route.join(' ')).toEqual([0, 'RAN one x\n', '']);
    }
  });

  it.for(['-h', '--help'])('[the-engine-r7]: %s after a declared subcommand followed by more refuses rc 1 with one stderr line, and help <verb> <sub> takes no further argument', async (flag) => {
    expect(await run(sb, ['sx', 'go', 'one', flag, 'x']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([1, '', `ctx: sx go one: ${flag} takes no further argument; help is ctx sx go one ${flag} alone\n`]);
    expect(await run(sb, ['sx', flag, 'go', 'one', 'x']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([1, '', 'ctx: sx go one: help takes no further argument; help is ctx sx help go one\n']);
  });

  it('[the-engine-r2, modules-r2]: a duplicate section (the first wins), a section named help, a name breaking the slug rule, and a help-from inside a section are ignored with one stderr line each, once per run, at help render and at validation, never at discovery', async () => {
    const table = 'ctx sx bad: a verb with section defects\n\nusage:\n  ctx sx bad <subcommand>\n\nsubcommands:\n  one        the first\n  two\n\ndetail: ctx sx help bad <subcommand>\n';
    expect(await run(sb, ['sx', 'help', 'bad']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, table, warnings]);
    expect(await run(sb, ['sx', 'bad', 'one', '-h']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'ctx sx bad one: the first\n\nusage:\n  ctx sx bad one\n', warnings]);
    expect(await run(sb, ['sx', 'bad', 'two', '-h']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, "ctx sx bad two\n\nhelp:\n  two's help\n", warnings]);
    expect(await run(sb, ['sx', 'bad', 'one', 'x']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([0, 'RAN one x\n', warnings]);
    expect(await run(sb, ['sx', 'bad', 'help']).then((r) => [r.code, r.stdout, r.stderr])).toEqual([1, '', `${warnings}ctx: sx bad: unknown subcommand: help\n${table}`]);
    for (const args of [['sx'], ['sx', 'help'], ['help', '--all'], ['sx', 'bad']]) expect((await run(sb, args)).stderr, args.join(' ')).toBe('');
  });
});
describe.concurrent('the help surface hides the hook runner', () => {
  let sb: string;
  beforeAll(() => {
    sb = stage('posix', 'help-hooks');
    cpSync(join(ROOT, 'tests/hooks/fixtures/modules'), join(sb, '.contexture/modules'), { recursive: true });
  });

  it('HK-S9 [modules-r5]: ctx help names no hooks verb and no _hooks; the unit table lists close and refresh', async () => {
    const top = (await run(sb, ['help'])).stdout;
    expect(top).not.toContain('_hooks');
    expect(top).not.toContain('hooks');
    const table = (await run(sb, ['unit', 'help'])).stdout;
    expect(table).toMatch(/^ {2}close /m);
    expect(table).toMatch(/^ {2}refresh /m);
  });

  it('HK-S9 [modules-r5]: help --all hides the runner and the hook declarations; no help surface names a boot point', async () => {
    const all = (await run(sb, ['help', '--all'])).stdout;
    expect(all).toContain('module unit:');
    expect(all).not.toContain('_hooks');
    expect(all).not.toContain('ctx-hook');
    const surfaces = [all, (await run(sb, ['help'])).stdout, (await run(sb, ['unit', 'help'])).stdout].join('\n');
    expect(surfaces.match(/(^|[^A-Za-z0-9_])boot([^A-Za-z0-9_]|$)/gm)).toBeNull();
  });

  it('HK-S9: null check: the fixture hook modules are staged with their manifest lines, so the hidden words exist on disk', async () => {
    expect(readFileSync(join(sb, '.contexture/modules/az-hook-test/module'), 'utf8')).toContain('# hook: scope-in-hand hooks/10-stamp-a.sh');
    expect(readFileSync(join(sb, '.contexture/modules/az-hook-test/hooks/10-stamp-a.sh'), 'utf8')).not.toContain('# ctx-hook:');
    expect((await run(sb, ['_hooks', 'scope-in-hand', 'CTX_UNIT', 'u', 'CTX_SCOPE', 's'])).stdout).toContain('HOOK az-in-hand-a point=scope-in-hand');
  });
});

// the help-from value check runs no hook, so it carries no POSIX facility and lives here rather
// than in the marked shell-hook block: the marked file keeps only the cases that start a hook
describe.concurrent('the help hook: a value other than code', () => {
  let sb: string;
  const table = (v: string, summary: string): string => `ctx hk ${v}: ${summary}\n\nusage:\n  ctx hk <verb>\n\nhelp:\n  the fixed line\n`;
  beforeAll(() => {
    sb = stage('posix', 'help-badval');
    writeModule(sb, 'modules', 'hk', {
      manifest: '# summary: the help hook fixture\n',
      verbs: [verb('badval', 'an unknown value', 'printf "RAN\\n"', '# usage: ctx hk <verb>', '# help: the fixed line', '# help-from: file')],
    });
  });

  it('[modules-r2]: any other help-from value is ignored with one stderr warning at help time, the verb never run, and nothing is warned at discovery', async () => {
    const r = await run(sb, ['hk', 'badval', '-h']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, table('badval', 'an unknown value'), "ctx: hk badval: help-from 'file' is not code; the header table stands\n"]);
    const listing = await run(sb, ['hk']);
    expect([listing.code, listing.stderr]).toEqual([0, '']);
    expect(listing.stdout).toMatch(/^ {2}badval +an unknown value$/m);
  });
});
