import { chmodSync, existsSync, lstatSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { isExec } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';

const sandbox = (label: string) => stage('posix', `authoring-${label}`);
const verb = (sb: string, cwd: string, args: string[]): Promise<Run> =>
  exec(join(sb, '.contexture/ctx'), ['extension', ...args], { cwd });

const created = (lang: string): string =>
  `extension new: created ./notes (${lang}), ${lang === 'none' ? 4 : 6} files\nextension new: next: ctx extension check ./notes\n`;

const PASS = 'pass manifest grammar\npass declared files\npass data file grammar\npass command without help\n';

async function make(sb: string, lang = 'sh'): Promise<string> {
  const work = join(sb, 'work');
  mkdirSync(work, { recursive: true });
  const r = await verb(sb, work, ['new', 'notes', `--lang=${lang}`]);
  expect(r.code).toBe(0);
  return join(work, 'notes');
}

describe.concurrent('ctx extension new: the four skeletons and the existing folder refusal', () => {
  it.each(['none', 'sh', 'python', 'go'])('[the-engine-r22] new --lang=%s writes ./notes under the caller folder, not the workspace root, and the skeleton passes check unchanged', async (lang) => {
    const sb = sandbox(`lang-${lang}`);
    const work = join(sb, 'work');
    mkdirSync(work);
    const r = await verb(sb, work, ['new', 'notes', `--lang=${lang}`]);
    expect(r.stderr).toBe('');
    expect(r.stdout).toBe(created(lang));
    expect(existsSync(join(sb, 'notes'))).toBe(false);
    expect(existsSync(join(work, 'notes', 'manifest'))).toBe(true);
    const check = await verb(sb, work, ['check', './notes']);
    expect([check.code, check.stderr]).toEqual([0, '']);
    expect(check.stdout).toBe(`${PASS}extension check: ./notes: pass (4 checks)\n`);
  });

  it('[the-engine-r22] the none skeleton is declarations only: a standalone law fragment, a rhythm, and a generated container', async () => {
    const sb = sandbox('none-shape');
    const dir = await make(sb, 'none');
    expect(readFileSync(join(dir, 'manifest'), 'utf8')).toBe(
      ['# summary: notes: a declarations-only extension skeleton', '# version: 0.1.0', '# kind: feature', '# part: laws laws/notes', '# part: rhythms rhythms', '# container: notes containers/notes', ''].join('\n'),
    );
    expect(readFileSync(join(dir, '.contexture/extensions/laws/notes'), 'utf8')).toContain('notes-one-home');
    expect(existsSync(join(dir, '.contexture/extensions/rhythms/notes-flow.md'))).toBe(true);
    expect(readFileSync(join(dir, 'containers/notes'), 'utf8')).toBe('description: "notes records"\nminting: "generated"\nfields: "title: required line"\nfields: "body: optional block"\n');
  });

  it('[the-engine-r22] the sh and python skeletons carry a working command, its help, a data declaration, and a law; the script is executable', async () => {
    const sb = sandbox('code-shape');
    const sh = await make(sb);
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/module'), 'utf8')).toContain('# command: hello scripts/hello');
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/data'), 'utf8')).toBe('# the notes module\'s data declaration: one key per topic, no fields\nkey: <topic>\n');
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/help/hello'), 'utf8')).toContain('usage: ctx notes hello [<topic>]');
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/laws'), 'utf8')).toContain('notes-own-data');
    expect(isExec(join(sh, '.contexture/extensions/modules/notes/scripts/hello'))).toBe(true);
    const py = await make(sandbox('code-python'), 'python');
    expect(readFileSync(join(py, '.contexture/extensions/modules/notes/module'), 'utf8')).toContain('# command: hello scripts/hello.py');
    expect(isExec(join(py, '.contexture/extensions/modules/notes/scripts/hello.py'))).toBe(true);
  });

  it('[the-engine-r22] the go skeleton ships its source and declares the go need, and its command runs the source', async () => {
    const sb = sandbox('go-shape');
    const dir = await make(sb, 'go');
    expect(readFileSync(join(dir, 'manifest'), 'utf8')).toContain('# needs: go >=1.21 (version)');
    expect(readFileSync(join(dir, '.contexture/extensions/modules/notes/module'), 'utf8')).toContain('# command: hello go run {module}/main.go');
    expect(readFileSync(join(dir, '.contexture/extensions/modules/notes/main.go'), 'utf8')).toContain('package main');
  });

  it('[the-engine-r22] new with no --lang writes the none skeleton, and an existing folder or file refuses before any write', async () => {
    const sb = sandbox('refuse');
    const work = join(sb, 'work');
    mkdirSync(work);
    expect((await verb(sb, work, ['new', 'notes'])).stdout).toBe(created('none'));
    rmSync(join(work, 'notes'), { recursive: true });
    mkdirSync(join(work, 'notes'));
    const before = treeState(work);
    const dir = await verb(sb, work, ['new', 'notes']);
    expect([dir.code, dir.stdout, dir.stderr]).toEqual([1, '', 'ctx: extension new: ./notes already exists; name a new folder\n']);
    expect(treeState(work)).toBe(before);
    rmSync(join(work, 'notes'), { recursive: true });
    writeFileSync(join(work, 'notes'), 'a file\n');
    const beforeFile = treeState(work);
    const file = await verb(sb, work, ['new', 'notes']);
    expect([file.code, file.stdout, file.stderr]).toEqual([1, '', 'ctx: extension new: ./notes already exists; name a new folder\n']);
    expect(treeState(work)).toBe(beforeFile);
    rmSync(join(work, 'notes'));
    symlinkSync('missing-target', join(work, 'notes'));
    const link = await verb(sb, work, ['new', 'notes']);
    expect([link.code, link.stdout, link.stderr]).toEqual([1, '', 'ctx: extension new: ./notes already exists; name a new folder\n']);
    expect(lstatSync(join(work, 'notes')).isSymbolicLink()).toBe(true);
    expect(existsSync(join(work, 'missing-target'))).toBe(false);
  });

  it('[the-engine-r22] new refuses a usage error, a malformed name, an unknown language, and an undeclared flag', async () => {
    const sb = sandbox('new-refusals');
    const work = join(sb, 'work');
    mkdirSync(work);
    const usage = await verb(sb, work, ['new']);
    expect([usage.code, usage.stdout, usage.stderr]).toEqual([1, '', 'ctx: extension new: usage: ctx extension new <name> [--lang=none|sh|python|go]\n']);
    const extra = await verb(sb, work, ['new', 'notes', 'two']);
    expect([extra.code, extra.stderr]).toEqual([1, 'ctx: extension new: usage: ctx extension new <name> [--lang=none|sh|python|go]\n']);
    const name = await verb(sb, work, ['new', 'Notes']);
    expect([name.code, name.stderr]).toEqual([1, "ctx: extension new: malformed name 'Notes' (a module name is lowercase letters, digits, dot, underscore, and hyphen, starting with a letter or digit)\n"]);
    const lang = await verb(sb, work, ['new', 'notes', '--lang=rust']);
    expect([lang.code, lang.stderr]).toEqual([1, "ctx: extension new: unknown language 'rust' (none, sh, python, or go)\n"]);
    const flag = await verb(sb, work, ['new', 'notes', '--lang']);
    expect([flag.code, flag.stderr]).toEqual([1, "ctx: extension new: unexpected argument '--lang' (ctx extension new <name> [--lang=none|sh|python|go])\n"]);
    expect(existsSync(join(work, 'notes'))).toBe(false);
    const help = await verb(sb, work, ['new', '--help']);
    expect([help.code, help.stderr]).toEqual([0, '']);
    expect(help.stdout).toContain('refusing any existing entry there');
    const locked = join(sb, 'locked');
    mkdirSync(join(locked, '.contexture', 'tmp'), { recursive: true });
    chmodSync(locked, 0o555);
    const write = await verb(sb, locked, ['new', 'notes']);
    expect(write.code).toBe(2);
    expect(write.stderr).toContain('cannot write ./notes/');
    expect(existsSync(join(locked, 'notes'))).toBe(false);
    chmodSync(locked, 0o755);
  });

  it('[the-engine-r22] two none skeletons install beside each other, each keeping its own law fragment', async () => {
    const sb = sandbox('none-two');
    const work = join(sb, 'work');
    mkdirSync(work);
    for (const name of ['notes', 'logs']) {
      expect((await verb(sb, work, ['new', name, '--lang=none'])).code).toBe(0);
    }
    for (const name of ['notes', 'logs']) {
      const install = await verb(sb, sb, ['install', `./work/${name}`]);
      expect([install.code, install.stderr]).toEqual([0, 'compose: composed AGENTS.generated.md\n']);
    }
    expect(readFileSync(join(sb, '.contexture/extensions/laws/notes'), 'utf8')).toContain('notes-one-home');
    expect(readFileSync(join(sb, '.contexture/extensions/laws/logs'), 'utf8')).toContain('logs-one-home');
    const compose = await exec(join(sb, '.contexture/ctx'), ['compose', '--check'], { cwd: sb });
    expect([compose.code, compose.stderr]).toEqual([0, '']);
  });

  it.each(['sh', 'python', 'go'])('[the-engine-r22] the %s skeleton installs and its hello command reaches the module store through ctx _data', async (lang) => {
    const sb = sandbox(`run-${lang}`);
    const work = join(sb, 'work');
    mkdirSync(work);
    expect((await verb(sb, work, ['new', 'notes', `--lang=${lang}`])).code).toBe(0);
    const install = await verb(sb, sb, ['install', './work/notes']);
    expect([install.code, install.stderr]).toEqual([0, 'compose: composed AGENTS.generated.md\n']);
    const run = await exec(join(sb, '.contexture/ctx'), ['notes', 'hello', 'world'], { cwd: sb });
    expect([run.code, run.stderr]).toEqual([0, '']);
    expect(run.stdout).toBe('hello, world\n');
    expect(readFileSync(join(sb, 'notes/world'), 'utf8')).toBe('hello, world\n');
  });
});

describe.concurrent('ctx extension check: a pass and the four basic failures', () => {
  it('[the-engine-r22] check reads and writes nothing, and refuses a folder that is absent or an argument it cannot use', async () => {
    const sb = sandbox('check-read');
    const dir = await make(sb);
    const before = treeState(sb);
    expect((await verb(sb, join(sb, 'work'), ['check', './notes'])).code).toBe(0);
    expect(treeState(sb)).toBe(before);
    const absent = await verb(sb, join(sb, 'work'), ['check', './absent']);
    expect([absent.code, absent.stdout, absent.stderr]).toEqual([1, '', 'ctx: extension check: no extension folder at ./absent\n']);
    mkdirSync(join(sb, 'empty'));
    const bare = await verb(sb, join(sb, 'work'), ['check', '../empty']);
    expect([bare.code, bare.stderr]).toEqual([1, '']);
    expect(bare.stdout).toContain('fail manifest grammar: the folder holds no manifest');
    expect(bare.stdout).toContain('extension check: ../empty: fail (1 of 4 checks)');
    const usage = await verb(sb, join(sb, 'work'), ['check']);
    expect([usage.code, usage.stderr]).toEqual([1, 'ctx: extension check: usage: ctx extension check <folder>\n']);
    expect(existsSync(dir)).toBe(true);
  });

  it.each([
    ['the manifest grammar', 'manifest', '# summary: notes\n# kind: feature\n# part: module modules/notes\n', 'manifest grammar', 'the extension manifest carries no # version: line'],
    ['a declared file', '.contexture/extensions/modules/notes/scripts/hello', '', 'declared files', "the command 'hello' names 'scripts/hello', which is absent"],
    ['the data file grammar', '.contexture/extensions/modules/notes/data', 'key: a\n', 'data file grammar', "malformed key pattern 'a' (a <name> placeholder per slash-separated segment, the last optionally <name...>)"],
    ['a command without help', '.contexture/extensions/modules/notes/help/hello', '', 'command without help', "the command 'hello' has no help file (help/hello)"],
  ])('[the-engine-r22] a broken %s fails its own row, rc 1', async (_label, rel, body, check, reason) => {
    const sb = sandbox(`fail-${check.replace(/ /g, '-')}`);
    const dir = await make(sb);
    if (body === '') rmSync(join(dir, rel));
    else put(join(dir, rel), body);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe('');
    const rows = r.stdout.split('\n');
    expect(rows).toContain(`fail ${check}: ${reason}`);
    expect(rows.at(-2)).toBe('extension check: ./notes: fail (1 of 4 checks)');
    expect(rows.filter((l) => l.startsWith('pass ')).length).toBe(check === 'manifest grammar' ? 0 : 3);
  });
});
