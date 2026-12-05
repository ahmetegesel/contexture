import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// A module's files read alike in LF and CRLF (LINE_ENDINGS_BOTH): its manifest (the listing,
// its help, the private manifest reader), its commands' help files (the summary, usage, help,
// and subcommand sections), its hook lines (the point and the block word), and its filters'
// rules files (the command pattern). Twin workspaces hold the same module, one with every file
// of it LF, one CRLF, and every engine answer over it is compared.

const CRLF = (s: string): string => s.replace(/\r?\n/g, '\r\n');

const MANIFEST = [
  '# summary: the twin module',
  '# version: 1.2.3',
  '# command: greet scripts/greet',
  '# hook: load-pre hooks/10-note',
  '# hook: load-pre block hooks/20-stop',
  '# hook: load-pre hooks/30-never',
  '# filter: twin awk -f {module}/filters/twin.awk',
  '# description:',
  '# A module read alike in LF and CRLF.',
  '#',
  '# Its second paragraph.',
  '',
].join('\n');

const HELP = [
  'summary: greet someone',
  'usage: ctx twin greet <name>',
  'help: prints a greeting',
  'subcommand: loud the greeting in capitals',
  'usage: ctx twin greet loud <name>',
  '',
].join('\n');

// a hook carries no #! line, so the engine runs it by /bin/sh and a CR in a line matters only
// where it is read: each command line ends in a comment, so its carriage return is harmless
const HOOKS = {
  'hooks/10-note': ['printf "noted %s\\n" "$CTX_MODULE" #', ''].join('\n'),
  'hooks/20-stop': ['exit 3 #', ''].join('\n'),
  'hooks/30-never': ['printf never #', ''].join('\n'),
};

const RULES = ['command: ^perl( |$)', ''].join('\n');
const FILTER = ['#!/usr/bin/awk -f', '{ print }', ''].join('\n');

function twin(crlf: boolean): string {
  const sb = stage('posix', crlf ? 'crlf-module' : 'lf-module');
  const dir = writeModule(sb, 'modules', 'twin', { manifest: MANIFEST });
  put(join(dir, 'help/greet'), HELP);
  put(join(dir, 'scripts/greet'), ['#!/bin/sh', 'printf hi', ''].join('\n'), 0o755);
  for (const [rel, text] of Object.entries(HOOKS)) put(join(dir, rel), text, 0o755);
  put(join(dir, 'filters/twin.awk'), FILTER, 0o644);
  put(join(dir, 'filter-rules/twin'), RULES);
  if (crlf) {
    const walk = (d: string): string[] => readdirSync(d).flatMap((n) => (statSync(join(d, n)).isDirectory() ? walk(join(d, n)) : [join(d, n)]));
    for (const f of walk(dir)) {
      writeFileSync(f, CRLF(readFileSync(f, 'utf8')));
      expect(readFileSync(f, 'utf8'), f).toContain('\r\n');
    }
  }
  return sb;
}

const ctx = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> => exec(CTX, args, { cwd: sb, env });
const view = (r: Run) => [r.code, r.stdout, r.stderr];

describe.concurrent('a module\'s manifest, help files, hook lines, and rules files read alike in LF and CRLF', () => {
  it('[the-engine-r1, modules-r6] the manifest: the listing, the module help, and the private reader\'s summary, version, and description', async () => {
    const [lf, crlf] = [twin(false), twin(true)];
    const forms: string[][] = [[], ['twin'], ...['validate', 'summary', 'version', 'description'].map((f) => ['_module', '.contexture/modules/twin/module', f])];
    for (const args of forms) expect(view(await ctx(crlf, args)), args.join(' ')).toEqual(view(await ctx(lf, args)));
    expect((await ctx(lf, ['_module', '.contexture/modules/twin/module', 'description'])).stdout).toBe('A module read alike in LF and CRLF.\n\nIts second paragraph.\n');
    expect((await ctx(lf, [])).stdout).toMatch(/^ {2}twin +the twin module$/m);
  });

  it('[the-engine-r4] a command\'s help file: its summary, usage, help, and a subcommand section', async () => {
    const [lf, crlf] = [twin(false), twin(true)];
    for (const args of [['twin', 'help'], ['twin', 'help', 'greet'], ['twin', 'help', 'greet', 'loud'], ['twin', 'greet', '--help'], ['twin', 'greet', 'loud', '--help'], ['twin', 'greet', 'quiet'], ['help', '--all']]) {
      expect(view(await ctx(crlf, args)), args.join(' ')).toEqual(view(await ctx(lf, args)));
    }
    expect((await ctx(lf, ['twin', 'help', 'greet'])).stdout).toContain('loud       the greeting in capitals');
  });

  it('[the-engine-r6, the-engine-r12] a hook line: the point it runs at and its block word', async () => {
    const [lf, crlf] = [twin(false), twin(true)];
    const a = await ctx(lf, ['_hooks', 'load-pre']);
    expect(view(a)).toEqual([1, 'noted twin\n', 'ctx: hook blocked the point at load-pre: twin: hooks/20-stop (rc=3)\n']);
    expect(view(await ctx(crlf, ['_hooks', 'load-pre']))).toEqual(view(a));
  });

  it('[the-engine-r10] a filter\'s rules file: its command pattern selects it', async () => {
    const [lf, crlf] = [twin(false), twin(true)];
    const args = ['run', 'perl', '-e', 'print STDERR "a warning\\n"; exit 3'];
    const a = await ctx(lf, args, { COMPACT_DEBUG: '1' });
    expect(a.stderr).toContain('selected twin/twin (command match: perl -e');
    expect(view(await ctx(crlf, args, { COMPACT_DEBUG: '1' }))).toEqual(view(a));
  });
});
