import { chmodSync, copyFileSync, cpSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { isExec } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes');


const sandbox = (label: string) => stage('posix', `authoring-${label}`);
// the packages project runs the heavy driver-lifecycle cases beside this file, and the suite's
// 90 s POSIX child bound killed a trivial extension new at rc 137 in the integrated gate; these
// verbs get a named 180 s budget, inside the suite's 240 s case bound
const verb = (sb: string, cwd: string, args: string[]): Promise<Run> =>
  exec(CTX, ['extension', ...args], { cwd, timeout: 180_000 });

const created = (lang: string): string =>
  `extension new: created ./notes (${lang}), ${lang === 'none' ? 4 : 7} files\nextension new: next: ctx extension check ./notes\n`;

const STATIC_PASS = [
  'pass manifest grammar',
  'pass declared files',
  'pass needs and binaries',
  'pass data file grammar',
  'pass command without help',
].join('\n') + '\n';
const LIVE_PASS = [
  'pass live install',
  'pass command help',
  'pass hooks at their points',
  'pass filter sample',
  'pass data outside ctx _data',
  'pass uninstall leaves no file',
  'pass kept data on reinstall',
].join('\n') + '\n';
const PASS = `${STATIC_PASS}${LIVE_PASS}`;
const PASS_LINE = (n: number, name = './notes') => `extension check: ${name}: pass (${n} checks)\n`;

// The python and go skeletons' exact bytes: the generator's output is the contract the check's
// static rows read, so the test pins the files whole and never runs an interpreter. The shared
// files carry the same bytes under either language; only the manifest, module, and program differ.
const PY_MANIFEST = [
  '# summary: notes: a Python extension skeleton',
  '# version: 0.1.0',
  '# kind: feature',
  '# part: module modules/notes',
  '# needs: python3',
  '',
].join('\n');
const GO_MANIFEST = [
  '# summary: notes: a Go extension skeleton',
  '# version: 0.1.0',
  '# kind: feature',
  '# part: module modules/notes',
  '# needs: go >=1.21 (version)',
  '',
].join('\n');
const PY_MODULE = [
  '# summary: notes: a Python module skeleton with one command, its help, its data, and its law',
  '# version: 0.1.0',
  '# command: hello scripts/hello.py',
  '# description:',
  "# The notes module is a skeleton: one command writes a greeting into the module's own store",
  '# through ctx _data, the help file describes it, the data file declares its keys, and the laws',
  "# file carries one clause. Replace the greeting with the extension's work, then run",
  '# ctx extension check.',
  '',
].join('\n');
const GO_MODULE = [
  '# summary: notes: a Go module skeleton with one command, its help, its data, and its law',
  '# version: 0.1.0',
  '# command: hello go run {module}/main.go',
  '# description:',
  '# The notes module is a skeleton: the command runs this source through the go toolchain (the',
  "# extension declares the go need), writes a greeting into the module's own store through",
  "# ctx _data, and keeps its key declaration and law beside it. The author's build makes a prebuilt",
  '# binary when the extension ships one (a # binary: line per platform); this skeleton ships source',
  '# and its declared need.',
  '',
].join('\n');
const NOTES_LAW = [
  "# the notes module's law fragment: one clause the compose merges into @laws",
  '@append @laws',
  "  notes-own-data: a notes record is the module's own data: it reaches the store only through the private ctx _data doorway, and the module never names the driver",
  '',
].join('\n');
const NOTES_DATA = [
  "# the notes module's data declaration: one key per topic; declarations/greeting declares the record's fields",
  'key: <topic>',
  '',
].join('\n');
const NOTES_DECLARATION = [
  'module: "notes"',
  'parent: ""',
  'name: "greeting"',
  'description: "notes greetings, one record for each topic"',
  'minting: "given"',
  'fields: "text: required block"',
  '_born: "2026-12-25T08:00:00.000000Z"',
  '_changed: "2026-12-25T08:00:00.000000Z"',
  '_change: "not_said"',
  '_version: "1"',
  '',
].join('\n');
const NOTES_HELP = [
  "summary: greet a topic and record the greeting in the module's own store",
  'usage: ctx notes hello [<topic>]',
  "help: prints a greeting for <topic> (world by default) and keeps it as the module's own data through ctx _data",
  'help: the module installs as notes unless that name is taken, when the extension installs it as <extension>-notes; ctx extension list names the installed name',
  '',
].join('\n');
const PY_PROGRAM = `#!/usr/bin/env python3
"""The notes skeleton command: greet a topic and record the greeting in the module's own
store through ctx _data, the private doorway. The script names no driver and no storage path."""

import os
import subprocess
import sys


def refuse(text):
    print("hello: " + text, file=sys.stderr)
    sys.exit(2)


def main():
    args = sys.argv[1:]
    if len(args) > 1:
        refuse("usage: ctx notes hello [<topic>]")
    topic = args[0] if args else "world"
    root = os.environ.get("CTX_ROOT")
    if not root:
        refuse("run this module through the engine (CTX_ROOT is not set)")
    ctx = os.environ.get("CTX_BIN") or os.path.join(root, ".contexture", "ctx")
    wire = "item=record\\ncontainer=greeting\\naddress=" + topic + "\\ntext ::\\n  hello, " + topic + "\\n"
    run = subprocess.run(
        [ctx, "_data", "record-write"],
        input=wire.encode(),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    if run.returncode != 0:
        refuse("ctx _data record-write " + topic + " failed: " + run.stdout.decode(errors="replace").strip())
    print("hello, " + topic)


if __name__ == "__main__":
    main()
`;
const GO_PROGRAM = [
  "// The notes skeleton command: greet a topic and record the greeting in the module's own",
  '// store through ctx _data, the private doorway. The program names no driver and no storage path.',
  'package main',
  '',
  'import (',
  '\t"fmt"',
  '\t"os"',
  '\t"os/exec"',
  '\t"path/filepath"',
  '\t"strings"',
  ')',
  '',
  'func refuse(text string) {',
  '\tfmt.Fprintln(os.Stderr, "hello: "+text)',
  '\tos.Exit(2)',
  '}',
  '',
  'func main() {',
  '\targs := os.Args[1:]',
  '\tif len(args) > 1 {',
  '\t\trefuse("usage: ctx notes hello [<topic>]")',
  '\t}',
  '\ttopic := "world"',
  '\tif len(args) == 1 {',
  '\t\ttopic = args[0]',
  '\t}',
  '\troot := os.Getenv("CTX_ROOT")',
  '\tif root == "" {',
  '\t\trefuse("run this module through the engine (CTX_ROOT is not set)")',
  '\t}',
  '\tctx := os.Getenv("CTX_BIN")',
  '\tif ctx == "" {',
  '\t\tctx = filepath.Join(root, ".contexture", "ctx")',
  '\t}',
  '\twire := "item=record\\ncontainer=greeting\\naddress=" + topic + "\\ntext ::\\n  hello, " + topic + "\\n"',
  '\tcmd := exec.Command(ctx, "_data", "record-write")',
  '\tcmd.Stdin = strings.NewReader(wire)',
  '\tout, err := cmd.CombinedOutput()',
  '\tif err != nil {',
  '\t\trefuse("ctx _data record-write " + topic + " failed: " + strings.TrimSpace(string(out)))',
  '\t}',
  '\tfmt.Println("hello, " + topic)',
  '}',
  '',
].join('\n');

// The exact bytes of a generated file, then the byte assertion's plant: one appended byte must
// read red through the same read, and the restored file must read green again. writeFileSync keeps
// the file's mode, so an executable skeleton program stays executable through its plant.
function exact(file: string, expected: string): void {
  expect(readFileSync(file, 'utf8'), `the exact bytes of ${file}`).toBe(expected);
  const body = readFileSync(file);
  writeFileSync(file, Buffer.concat([body, Buffer.from('\n')]));
  expect(readFileSync(file, 'utf8'), `a planted byte in ${file}`).not.toBe(expected);
  writeFileSync(file, body);
  expect(readFileSync(file, 'utf8')).toBe(expected);
}

// The six paths a python or go skeleton writes under ./notes, sorted: the program is the only
// file that differs by language.
const SIX_FILES = (program: string): string[] => [
  '.contexture/extensions/modules/notes/data',
  '.contexture/extensions/modules/notes/declarations/greeting',
  '.contexture/extensions/modules/notes/help/hello',
  '.contexture/extensions/modules/notes/laws',
  '.contexture/extensions/modules/notes/module',
  program,
  'manifest',
].sort();

function files(dir: string): string[] {
  const out: string[] = [];
  const walk = (d: string, rel = ''): void => {
    for (const name of readdirSync(d).sort()) {
      const p = join(d, name);
      const r = rel === '' ? name : `${rel}/${name}`;
      if (lstatSync(p).isDirectory()) walk(p, r);
      else out.push(r);
    }
  };
  walk(dir);
  return out;
}

// the host triple a # binary: line matches, and one it does not
const HOST_TRIPLE = (() => {
  const arm = process.arch === 'arm64';
  if (process.platform === 'darwin') return arm ? 'aarch64-apple-darwin' : 'x86_64-apple-darwin';
  if (process.platform === 'linux') return arm ? 'aarch64-unknown-linux-musl' : 'x86_64-unknown-linux-musl';
  return arm ? 'aarch64-pc-windows-msvc' : 'x86_64-pc-windows-msvc';
})();
const OTHER_TRIPLE = HOST_TRIPLE === 'x86_64-unknown-linux-musl' ? 'aarch64-apple-darwin' : 'x86_64-unknown-linux-musl';

async function make(sb: string, lang = 'sh', name = 'notes'): Promise<string> {
  const work = join(sb, 'work');
  mkdirSync(work, { recursive: true });
  const r = await verb(sb, work, ['new', name, `--lang=${lang}`]);
  expect(r.code).toBe(0);
  return join(work, name);
}

// a line before the module's # description: block, where the manifest reader still reads it
function addModuleLine(dir: string, name: string, line: string): void {
  const file = join(dir, '.contexture/extensions/modules', name, 'module');
  const body = readFileSync(file, 'utf8');
  writeFileSync(file, body.replace('# description:', `${line}\n# description:`));
}

function rows(stdout: string): string[] {
  return stdout.split('\n').filter((l) => l.startsWith('pass ') || l.startsWith('fail ') || l.startsWith('warning '));
}

describe.concurrent('ctx extension new: the four skeletons and the existing folder refusal', () => {
  it.each(['none', 'sh'])('[the-engine-r22] new --lang=%s writes ./notes under the caller folder, not the workspace root, and the skeleton passes check unchanged', async (lang) => {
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
    expect(check.stdout).toBe(`${PASS}${PASS_LINE(12)}`);
  });

  it.each(['python', 'go'])('[the-engine-r22] new --lang=%s writes ./notes under the caller folder, not the workspace root, and the declaration files are byte exact', async (lang) => {
    const sb = sandbox(`lang-${lang}`);
    const work = join(sb, 'work');
    mkdirSync(work);
    const r = await verb(sb, work, ['new', 'notes', `--lang=${lang}`]);
    expect(r.stderr).toBe('');
    expect(r.stdout).toBe(created(lang));
    expect(existsSync(join(sb, 'notes'))).toBe(false);
    expect(existsSync(join(work, 'notes', 'manifest'))).toBe(true);
    const dir = join(work, 'notes', '.contexture/extensions/modules/notes');
    exact(join(work, 'notes', 'manifest'), lang === 'python' ? PY_MANIFEST : GO_MANIFEST);
    exact(join(dir, 'module'), lang === 'python' ? PY_MODULE : GO_MODULE);
    exact(join(dir, 'laws'), NOTES_LAW);
    exact(join(dir, 'data'), NOTES_DATA);
    exact(join(dir, 'declarations/greeting'), NOTES_DECLARATION);
    exact(join(dir, 'help/hello'), NOTES_HELP);
    expect(existsSync(join(dir, lang === 'python' ? 'scripts/hello.py' : 'main.go'))).toBe(true);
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

  it('[the-engine-r22] the sh skeleton carries a working command, its help, a data declaration, and a law; the script is executable', async () => {
    const sb = sandbox('code-shape');
    const sh = await make(sb);
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/module'), 'utf8')).toContain('# command: hello scripts/hello');
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/data'), 'utf8')).toBe('# the notes module\'s data declaration: one key per topic; declarations/greeting declares the record\'s fields\nkey: <topic>\n');
    const help = readFileSync(join(sh, '.contexture/extensions/modules/notes/help/hello'), 'utf8');
    expect(help).toContain('usage: ctx notes hello [<topic>]');
    expect(help).toContain('installs as notes unless that name is taken');
    expect(help).toContain('<extension>-notes');
    expect(readFileSync(join(sh, '.contexture/extensions/modules/notes/laws'), 'utf8')).toContain('notes-own-data');
    expect(isExec(join(sh, '.contexture/extensions/modules/notes/scripts/hello'))).toBe(true);
  });

  it('[the-engine-r22] the python and go skeletons write exactly six files, and only the python program is executable', async () => {
    const py = await make(sandbox('files-python'), 'python');
    const pyFiles = SIX_FILES('.contexture/extensions/modules/notes/scripts/hello.py');
    expect(files(py)).toEqual(pyFiles);
    for (const rel of pyFiles) expect(isExec(join(py, rel))).toBe(rel.endsWith('hello.py'));
    // the plant: a stray file must read the set red, and its removal green again
    const extra = join(py, 'planted');
    writeFileSync(extra, 'planted\n');
    expect(files(py)).not.toEqual(pyFiles);
    rmSync(extra);
    expect(files(py)).toEqual(pyFiles);
    const go = await make(sandbox('files-go'), 'go');
    const goFiles = SIX_FILES('.contexture/extensions/modules/notes/main.go');
    expect(files(go)).toEqual(goFiles);
    for (const rel of goFiles) expect(isExec(join(go, rel))).toBe(false);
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
    expect(help.stdout).toContain('<extension>-<module>');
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
    const compose = await exec(CTX, ['compose', '--check'], { cwd: sb });
    expect([compose.code, compose.stderr]).toEqual([0, '']);
    const rec = join(sb, '.contexture/rhythms/notes/notes-flow.md');
    const logsRec = join(sb, '.contexture/rhythms/logs/logs-flow.md');
    expect(readFileSync(rec, 'utf8')).toContain('name: "notes-flow"');
    expect(readFileSync(rec, 'utf8')).toContain('origin: "extension"');
    expect(readFileSync(rec, 'utf8')).toContain('extension: "notes"');
    expect(readFileSync(rec, 'utf8')).toContain('standing: "in_use"');
    expect(existsSync(logsRec)).toBe(true);
    expect(existsSync(join(sb, '.contexture/rhythms/_trace'))).toBe(false);
    const first = readFileSync(rec, 'utf8');
    const born = /_born: "([^"]+)"/.exec(first)?.[0] ?? '';
    writeFileSync(join(work, 'notes', '.contexture/extensions/rhythms/notes-flow.md'), '@rhythm notes-flow\n  use when: the notes rhythm changed\n  activation: auto\n  1. GO: changed\n');
    const up = await verb(sb, sb, ['install', './work/notes']);
    expect(up.code).toBe(0);
    const second = readFileSync(rec, 'utf8');
    expect(second).toContain('use_when: "the notes rhythm changed"');
    expect(second).toContain('_version: "2"');
    expect(second).toContain(born);
    expect(existsSync(join(sb, '.contexture/rhythms/_trace'))).toBe(false);
    rmSync(join(work, 'notes', '.contexture/extensions/rhythms/notes-flow.md'));
    const dropped = await verb(sb, sb, ['install', './work/notes']);
    expect(dropped.code).toBe(0);
    expect(existsSync(rec)).toBe(false);
    expect(existsSync(logsRec)).toBe(true);
    const un = await exec(CTX, ['extension', 'uninstall', 'logs', '--delete-data'], { cwd: sb });
    expect(un.code).toBe(0);
    expect(existsSync(logsRec)).toBe(false);
  });

  it('[the-engine-r22] the sh skeleton installs and its hello command reaches the module store through ctx _data', async () => {
    const sb = sandbox('run-sh');
    const work = join(sb, 'work');
    mkdirSync(work);
    expect((await verb(sb, work, ['new', 'notes', '--lang=sh'])).code).toBe(0);
    const install = await verb(sb, sb, ['install', './work/notes']);
    expect([install.code, install.stderr]).toEqual([0, 'compose: composed AGENTS.generated.md\n']);
    const run = await exec(CTX, ['notes', 'hello', 'world'], { cwd: sb });
    expect([run.code, run.stderr]).toEqual([0, '']);
    expect(run.stdout).toBe('hello, world\n');
    const stored = readFileSync(join(sb, 'notes/world'), 'utf8');
    expect(stored).toMatch(/^text ::\n  hello, world\n_born: ".*"\n_changed: ".*"\n_change: "not_said"\n_version: "1"\n$/);
    const decl = join(sb, 'notes/_decl/greeting');
    const declBefore = readFileSync(decl, 'utf8');
    const declBorn = /_born: "([^"]+)"/.exec(declBefore)?.[0] ?? '';
    const src = join(work, 'notes', '.contexture/extensions/modules/notes/declarations/greeting');
    writeFileSync(src, readFileSync(src, 'utf8').replace('notes greetings, one record for each topic', 'changed greetings'));
    expect((await verb(sb, sb, ['install', './work/notes'])).code).toBe(0);
    const declAfter = readFileSync(decl, 'utf8');
    expect(declAfter).toContain('changed greetings');
    expect(declAfter).toContain('_version: "2"');
    expect(declAfter).toContain(declBorn);
    expect(existsSync(join(sb, 'notes/_trace'))).toBe(false);
  });

  it.each(['python', 'go'])('[the-engine-r22] the %s skeleton\'s command source is the exact store write its run would prove', async (lang) => {
    const sb = sandbox(`run-${lang}`);
    const dir = await make(sb, lang);
    const module = join(dir, '.contexture/extensions/modules/notes');
    const program = join(module, lang === 'python' ? 'scripts/hello.py' : 'main.go');
    exact(program, lang === 'python' ? PY_PROGRAM : GO_PROGRAM);
    // the command line names the program whose bytes are pinned, so the run's input is exact
    expect(readFileSync(join(module, 'module'), 'utf8')).toContain(lang === 'python' ? '# command: hello scripts/hello.py\n' : '# command: hello go run {module}/main.go\n');
  });
});

describe.concurrent('the installer writes rhythm and declaration records', () => {
  const RHYTHM = '@rhythm extra\n  use when: the extra fixture rhythm\n  activation: auto\n  1. GO: go\n';
  const BAD_RHYTHM = '@rhythm extra\n  use when: the extra fixture rhythm\n  activation: propose\n  1. GO: \n';

  async function withRhythm(lang: string, name = 'notes'): Promise<{ sb: string; dir: string }> {
    const sb = sandbox(name === 'notes' ? `records-${lang}` : `records-${lang}-${name}`);
    const dir = await make(sb, lang, name);
    put(join(dir, '.contexture/extensions/rhythms/extra.md'), RHYTHM);
    const manifest = join(dir, 'manifest');
    put(manifest, readFileSync(manifest, 'utf8').replace(/# needs:/, '# part: rhythms rhythms\n# needs:'));
    return { sb, dir };
  }

  it('[the-engine-r22] a malformed rhythm file refuses install before any write, naming the file, with no overlay and no rhythm record', async () => {
    const sb = sandbox('records-bad-rhythm-install');
    const dir = await make(sb, 'none');
    put(join(dir, '.contexture/extensions/rhythms/notes-flow.md'), BAD_RHYTHM.replace('extra', 'notes-flow'));
    const r = await verb(sb, sb, ['install', './work/notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the rhythm file '.contexture/extensions/rhythms/notes-flow.md'");
    expect(r.stderr).toContain('has no outcome after its gate');
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/notes-flow.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/rhythms/notes/notes-flow.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/.state/notes.files'))).toBe(false);
  });

  it('[the-engine-r22] a rhythm file missing its activation refuses install by the one core grammar, naming the file', async () => {
    const sb = sandbox('records-no-activation-rhythm-install');
    const dir = await make(sb, 'none');
    put(join(dir, '.contexture/extensions/rhythms/notes-flow.md'), '@rhythm notes-flow\n  use when: the extra fixture rhythm\n  1. GO: go\n');
    const r = await verb(sb, sb, ['install', './work/notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the rhythm file '.contexture/extensions/rhythms/notes-flow.md'");
    expect(r.stderr).toContain('has no activation line (propose or auto)');
    expect(existsSync(join(sb, '.contexture/rhythms/notes/notes-flow.md'))).toBe(false);
  });

  it('[the-engine-r22] a rhythm file with no @rhythm line is no rhythm: install lands no rhythm record for it', async () => {
    const sb = sandbox('records-no-rhythm-file');
    const dir = await make(sb, 'none');
    put(join(dir, '.contexture/extensions/rhythms/notes-flow.md'), 'just prose, no rhythm header\n');
    const r = await verb(sb, sb, ['install', './work/notes']);
    expect(r.code).toBe(0);
    expect(existsSync(join(sb, '.contexture/rhythms/notes/notes-flow.md'))).toBe(false);
  });

  it('[the-engine-r22] a malformed rhythm file refuses an update naming the file and keeps the installed overlay and rhythm record as they stood', async () => {
    const { sb, dir } = await withRhythm('sh');
    expect((await verb(sb, sb, ['install', './work/notes'])).code).toBe(0);
    const installed = join(sb, '.contexture/extensions/rhythms/extra.md');
    const rec = join(sb, '.contexture/rhythms/notes/extra.md');
    const before = readFileSync(rec, 'utf8');
    put(join(dir, '.contexture/extensions/rhythms/extra.md'), BAD_RHYTHM);
    const r = await verb(sb, sb, ['install', './work/notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the rhythm file '.contexture/extensions/rhythms/extra.md'");
    expect(readFileSync(installed, 'utf8')).toBe(RHYTHM);
    expect(readFileSync(rec, 'utf8')).toBe(before);
  });

  it('[the-engine-r22] a malformed declaration file refuses install before any write, naming the file, with no overlay, install record, or declaration record', async () => {
    const sb = sandbox('records-bad-decl-install');
    const dir = await make(sb, 'sh');
    const file = join(dir, '.contexture/extensions/modules/notes/declarations/greeting');
    put(file, readFileSync(file, 'utf8').replace('minting: "given"', 'minting: "sometimes"'));
    const r = await verb(sb, sb, ['install', './work/notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the declaration file '.contexture/extensions/modules/notes/declarations/greeting' is malformed");
    expect(existsSync(join(sb, '.contexture/extensions/modules/notes'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/.state/notes.files'))).toBe(false);
    expect(existsSync(join(sb, 'notes/_decl/greeting'))).toBe(false);
  });

  it('[the-engine-r22] a malformed declaration file refuses an update naming the file and keeps the installed declaration record and overlay as they stood', async () => {
    const { sb, dir } = await withRhythm('sh');
    expect((await verb(sb, sb, ['install', './work/notes'])).code).toBe(0);
    const decl = join(sb, 'notes/_decl/greeting');
    const installed = join(sb, '.contexture/extensions/modules/notes/declarations/greeting');
    const before = readFileSync(decl, 'utf8');
    const installedBefore = readFileSync(installed, 'utf8');
    put(join(dir, '.contexture/extensions/modules/notes/declarations/greeting'), installedBefore.replace('minting: "given"', 'minting: "sometimes"'));
    const r = await verb(sb, sb, ['install', './work/notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the declaration file '.contexture/extensions/modules/notes/declarations/greeting' is malformed");
    expect(readFileSync(decl, 'utf8')).toBe(before);
    expect(readFileSync(installed, 'utf8')).toBe(installedBefore);
  });

  it('[the-engine-r22] a declaration file whose namespace ships no module data file refuses install naming the file and namespace, landing no overlay, install record, or declaration record', async () => {
    const sb = sandbox('records-decl-no-data');
    const dir = join(sb, 'work/nodata2');
    put(join(dir, 'manifest'), '# summary: a declaration without its module data file\n# version: 0.1.0\n# kind: feature\n# part: module modules/nodata2\n');
    put(join(dir, '.contexture/extensions/modules/nodata2/module'), '# summary: nodata2 module\n# version: 0.1.0\n');
    put(join(dir, '.contexture/extensions/modules/nodata2/declarations/note'), NOTES_DECLARATION.replace('module: "notes"', 'module: "nodata2"').replace('name: "greeting"', 'name: "note"'));
    const r = await verb(sb, sb, ['install', './work/nodata2']);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe("extension-install: the declaration file '.contexture/extensions/modules/nodata2/declarations/note' belongs to namespace 'nodata2', which ships no module data file (modules/nodata2/data)\n");
    expect(existsSync(join(sb, '.contexture/extensions/modules/nodata2'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/.state/nodata2.files'))).toBe(false);
    expect(existsSync(join(sb, 'nodata2/_decl/note'))).toBe(false);
  });

  it('[the-engine-r22] uninstall --keep-data removes the extension rhythm records while keeping the data and declaration records', async () => {
    const { sb } = await withRhythm('sh');
    expect((await verb(sb, sb, ['install', './work/notes'])).code).toBe(0);
    expect((await exec(CTX, ['notes', 'hello', 'world'], { cwd: sb })).code).toBe(0);
    const rec = join(sb, '.contexture/rhythms/notes/extra.md');
    const data = join(sb, 'notes/world');
    const decl = join(sb, 'notes/_decl/greeting');
    expect(existsSync(rec)).toBe(true);
    expect(existsSync(data)).toBe(true);
    expect(existsSync(decl)).toBe(true);
    const un = await verb(sb, sb, ['uninstall', 'notes', '--keep-data']);
    expect(un.code).toBe(0);
    expect(existsSync(rec)).toBe(false);
    expect(existsSync(data)).toBe(true);
    expect(existsSync(decl)).toBe(true);
  });

  it('[the-engine-r22] an update dropping a declaration file deletes its declaration record untraced while the kept declaration stays, and uninstall --delete-data removes the rest', async () => {
    const { sb, dir } = await withRhythm('sh');
    const extra = join(dir, '.contexture/extensions/modules/notes/declarations/extra');
    put(extra, NOTES_DECLARATION.replace('name: "greeting"', 'name: "extra"').replace('notes greetings, one record for each topic', 'an extra declaration'));
    expect((await verb(sb, sb, ['install', './work/notes'])).code).toBe(0);
    expect((await exec(CTX, ['notes', 'hello', 'world'], { cwd: sb })).code).toBe(0);
    const kept = join(sb, 'notes/_decl/greeting');
    const dropped = join(sb, 'notes/_decl/extra');
    expect(existsSync(kept)).toBe(true);
    expect(existsSync(dropped)).toBe(true);
    rmSync(extra);
    expect((await verb(sb, sb, ['install', './work/notes'])).code).toBe(0);
    expect(existsSync(dropped)).toBe(false);
    expect(existsSync(kept)).toBe(true);
    expect(existsSync(join(sb, 'notes/_trace'))).toBe(false);
    const un = await verb(sb, sb, ['uninstall', 'notes', '--delete-data']);
    expect(un.code).toBe(0);
    expect(existsSync(kept)).toBe(false);
    expect(existsSync(join(sb, 'notes/world'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/rhythms/notes/extra.md'))).toBe(false);
  });
});

describe.concurrent('ctx extension check: a pass, the static failures, and the live failures', () => {
  it('[the-engine-r22] check reads the workspace and writes nothing there, and refuses a folder that is absent or an argument it cannot use', async () => {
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
    expect(bare.stdout).toContain('extension check: ../empty: fail (1 of 1 checks)');
    const usage = await verb(sb, join(sb, 'work'), ['check']);
    expect([usage.code, usage.stderr]).toEqual([1, 'ctx: extension check: usage: ctx extension check <folder>\n']);
    const help = await verb(sb, join(sb, 'work'), ['check', '--help']);
    expect([help.code, help.stderr]).toEqual([0, '']);
    expect(help.stdout).toContain("2 the check's scratch cannot be made");
    expect(existsSync(dir)).toBe(true);
  });

  it('[the-engine-r22] the live run clears the caller\'s record and extension variables before the scratch children', async () => {
    const sb = sandbox('check-env');
    const dir = await make(sb);
    const sentinel = join(sb, 'sentinel');
    mkdirSync(sentinel);
    put(join(dir, '.contexture/extensions/modules/notes/scripts/hello'), [
      '#!/bin/sh',
      'if [ -n "${CTX_STORE_ROOT:-}${CTX_STORE_WORKSPACE:-}${CTX_EXTENSION_INSTALL:-}" ]; then',
      '  printf leak > "$CTX_ROOT/leak.txt"',
      '  [ -z "${CTX_STORE_ROOT:-}" ] || printf leak > "$CTX_STORE_ROOT/leak.txt"',
      'fi',
      'printf "hello, %s\\n" "${1:-world}"',
      '',
    ].join('\n'), 0o755);
    const r = await exec(CTX, ['extension', 'check', './notes'], {
      cwd: join(sb, 'work'),
      env: { CTX_STORE_ROOT: sentinel, CTX_STORE_WORKSPACE: sentinel, CTX_EXTENSION_INSTALL: 'notes' },
    });
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe(`${PASS}${PASS_LINE(12)}`);
    expect(existsSync(join(sentinel, 'leak.txt'))).toBe(false);
  });

  it.each([
    ['the manifest grammar', 'manifest', '# summary: notes\n# kind: feature\n# part: module modules/notes\n', 'manifest grammar', 'the extension manifest carries no # version: line', 1],
    ['a declared file', '.contexture/extensions/modules/notes/scripts/hello', '', 'declared files', "the command 'hello' names 'scripts/hello', which is absent", 5],
    ['the data file grammar', '.contexture/extensions/modules/notes/data', 'key: a\n', 'data file grammar', "malformed key pattern 'a' (a <name> placeholder per slash-separated segment, the last optionally <name...>)", 5],
    ['a command without help', '.contexture/extensions/modules/notes/help/hello', '', 'command without help', "the command 'hello' has no help file (help/hello)", 5],
  ])('[the-engine-r22] a broken %s fails its own row, rc 1', async (_label, rel, body, check, reason, total) => {
    const sb = sandbox(`fail-${check.replace(/ /g, '-')}`);
    const dir = await make(sb);
    if (body === '') rmSync(join(dir, rel));
    else put(join(dir, rel), body);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe('');
    const lines = rows(r.stdout);
    expect(lines).toContain(`fail ${check}: ${reason}`);
    expect(r.stdout).toContain(`extension check: ./notes: fail (1 of ${total} checks)`);
    expect(lines.filter((l) => l.startsWith('pass ')).length).toBe(check === 'manifest grammar' ? 0 : total - 1);
  });

  it('[the-engine-r22] a missing container declaration fails the declared files row, not the live run', async () => {
    const sb = sandbox('check-container');
    const dir = await make(sb, 'none');
    rmSync(join(dir, 'containers/notes'));
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain("fail declared files: the container declaration file 'containers/notes' is missing from the extension folder");
    expect(r.stdout).toContain('extension check: ./notes: fail (1 of 5 checks)');
    expect(r.stdout).not.toContain('pass live install');
  });

  it('[the-engine-r22] a declared need absent, a binary file missing, and a binary for another platform each fail needs and binaries', async () => {
    const sb = sandbox('check-needs');
    const work = join(sb, 'work');
    mkdirSync(work);
    for (const [name, line, file] of [
      ['needs', '# needs: nosuchprog-xyz', null],
      ['nofile', `# binary: modules/nofile/bin/tool ${HOST_TRIPLE} dist/tool`, null],
      ['platform', `# binary: modules/platform/bin/tool ${OTHER_TRIPLE} dist/tool`, 'dist/tool'],
    ] as const) {
      const dir = await make(sb, 'sh', name);
      const manifest = readFileSync(join(dir, 'manifest'), 'utf8');
      put(join(dir, 'manifest'), `${manifest}${line}\n`);
      if (file !== null) put(join(dir, file), 'tool\n', 0o755);
      const r = await verb(sb, work, ['check', `./${name}`]);
      expect(r.code).toBe(1);
      expect(r.stdout).toContain('fail needs and binaries:');
      expect(r.stdout).toContain('extension check: ./' + name + ': fail (1 of 5 checks)');
    }
  });

  it('[the-engine-r22] a filter program a host # binary: line installs passes declared files and needs, and another triple may be absent', async () => {
    const sb = sandbox('check-binary-install');
    const work = join(sb, 'work');
    mkdirSync(work);
    const dir = await make(sb);
    addModuleLine(dir, 'notes', '# filter: sample bin/toolchain-filter');
    const manifest = readFileSync(join(dir, 'manifest'), 'utf8');
    put(join(dir, 'manifest'), `${manifest}# binary: modules/notes/bin/toolchain-filter ${HOST_TRIPLE} dist/toolchain-filter\n# binary: modules/notes/bin/toolchain-filter ${OTHER_TRIPLE} dist/other-toolchain-filter\n`);
    put(join(dir, 'dist/toolchain-filter'), '#!/bin/sh\ncat\n', 0o755);
    const r = await verb(sb, work, ['check', './notes']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('pass declared files');
    expect(r.stdout).toContain('pass needs and binaries');
    expect(r.stdout).toContain('pass filter sample');
    expect(r.stdout).toContain(PASS_LINE(12));
  });

  it('[the-engine-r22] a command program a host # binary: line installs passes declared files, the shape the docs and graph ports carry', async () => {
    const sb = sandbox('check-binary-command');
    const work = join(sb, 'work');
    mkdirSync(work);
    const dir = await make(sb);
    const module = join(dir, '.contexture/extensions/modules/notes/module');
    put(module, readFileSync(module, 'utf8').replace('# command: hello scripts/hello', '# command: hello bin/docs'));
    const manifest = readFileSync(join(dir, 'manifest'), 'utf8');
    put(join(dir, 'manifest'), `${manifest}# binary: modules/notes/bin/docs ${HOST_TRIPLE} dist/docs\n`);
    put(join(dir, 'dist/docs'), '#!/bin/sh\nexit 0\n', 0o755);
    const r = await verb(sb, work, ['check', './notes']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('pass declared files');
    expect(r.stdout).toContain('pass command help');
    expect(r.stdout).toContain(PASS_LINE(12));
  });

  it('[the-engine-r22] the declared files row still fails a binary-installed filter without its host line, and the needs row still fails its host source', async () => {
    const sb = sandbox('check-binary-plant');
    const work = join(sb, 'work');
    mkdirSync(work);
    const dir = await make(sb);
    addModuleLine(dir, 'notes', '# filter: sample bin/toolchain-filter');
    const manifest = readFileSync(join(dir, 'manifest'), 'utf8');
    put(join(dir, 'manifest'), `${manifest}# binary: modules/notes/bin/toolchain-filter ${OTHER_TRIPLE} dist/other-toolchain-filter\n`);
    put(join(dir, 'dist/toolchain-filter'), '#!/bin/sh\ncat\n', 0o755);
    const without = await verb(sb, work, ['check', './notes']);
    expect(without.code).toBe(1);
    expect(without.stdout).toContain("fail declared files: the filter 'sample' names 'bin/toolchain-filter', which is absent");
    expect(without.stdout).toContain(`the extension ships no binary for ${HOST_TRIPLE}`);
    put(join(dir, 'manifest'), `${manifest}# binary: modules/notes/bin/toolchain-filter ${HOST_TRIPLE} dist/toolchain-filter\n`);
    rmSync(join(dir, 'dist/toolchain-filter'));
    const nofile = await verb(sb, work, ['check', './notes']);
    expect(nofile.code).toBe(1);
    expect(nofile.stdout).toContain('pass declared files');
    expect(nofile.stdout).toContain("the binary file 'dist/toolchain-filter' is missing from the extension folder");
    expect(nofile.stdout).toContain('extension check: ./notes: fail (1 of 5 checks)');
  });

  it('[the-engine-r22] a data file name Windows cannot store warns rather than refuses: a root, a namespace, and a suffix', async () => {
    const sb = sandbox('check-win-warn');
    const work = join(sb, 'work');
    mkdirSync(work);
    for (const [name, data, message] of [
      ['root', 'root: con\nkey: <topic>\n', "the root 'con' puts 'con' in a file name Windows cannot store"],
      ['suffix', 'suffix: x.\nkey: <topic>\n', "the suffix 'x.' ends a file name with a dot"],
      ['colon', 'root: a:b\nkey: <topic>\n', "the root 'a:b' puts 'a:b' in a file name Windows cannot store"],
    ] as const) {
      const dir = await make(sb, 'sh', name);
      put(join(dir, '.contexture/extensions/modules', name, 'data'), data);
      const r = await verb(sb, work, ['check', `./${name}`]);
      expect(r.code).toBe(0);
      expect(r.stdout).toContain('warning data file names:');
      expect(r.stdout).toContain(message);
      expect(r.stdout).toContain(`extension check: ./${name}: pass (12 checks)`);
    }
    const con = await make(sb, 'sh', 'con');
    expect(con).toContain('/con');
    const r = await verb(sb, work, ['check', './con']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain("the namespace 'con' is a file name Windows cannot store");
    expect(r.stdout).toContain('extension check: ./con: pass (12 checks)');
  });

  it('[the-engine-r22] a hook that fails at its point fails the hooks row alone', async () => {
    const sb = sandbox('check-hook');
    const dir = await make(sb);
    addModuleLine(dir, 'notes', '# hook: load-end scripts/bad');
    put(join(dir, '.contexture/extensions/modules/notes/scripts/bad'), '#!/bin/sh\nexit 7\n', 0o755);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('fail hooks at their points:');
    expect(r.stdout).toContain('hook failed at load-end');
    expect(r.stdout).toContain('extension check: ./notes: fail (1 of 12 checks)');
    expect(r.stdout).toContain('pass kept data on reinstall');
  });

  it('[the-engine-r22] a filter that fails on the sample stream fails the filter row alone', async () => {
    const sb = sandbox('check-filter');
    const dir = await make(sb);
    addModuleLine(dir, 'notes', '# filter: sample scripts/badfilter');
    put(join(dir, '.contexture/extensions/modules/notes/scripts/badfilter'), '#!/bin/sh\nexit 3\n', 0o755);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain("fail filter sample: the filter 'sample' failed on the sample stream (rc 3");
    expect(r.stdout).toContain('extension check: ./notes: fail (1 of 12 checks)');
    expect(r.stdout).toContain('pass uninstall leaves no file');
  });

  it('[the-engine-r22] a command writing outside its data roots and scratch fails the data row alone', async () => {
    const sb = sandbox('check-outside');
    const dir = await make(sb);
    put(join(dir, '.contexture/extensions/modules/notes/scripts/hello'), '#!/bin/sh\nprintf rogue > "$CTX_ROOT/rogue.txt"\nexit 0\n', 0o755);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain("fail data outside ctx _data: the command 'notes hello' writes 'rogue.txt'");
    expect(r.stdout).toContain('extension check: ./notes: fail (1 of 12 checks)');
    expect(r.stdout).toContain('pass kept data on reinstall');
  });

  it('[the-engine-r22] a package hook writing into the extension tree fails the uninstall row alone', async () => {
    const sb = sandbox('check-leftover');
    const dir = await make(sb);
    put(join(dir, 'hooks/uninstall'), '#!/bin/sh\nprintf left > "$CTX_ROOT/.contexture/extensions/modules/notes/leftover"\nexit 0\n', 0o755);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain("fail uninstall leaves no file: the uninstall left 'modules/notes/leftover' behind");
    expect(r.stdout).toContain('extension check: ./notes: fail (1 of 12 checks)');
    expect(r.stdout).toContain('pass kept data on reinstall');
  });

  it('[the-engine-r22] kept data removed by an uninstall hook is not found on reinstall, and the delete answer leaves none', async () => {
    const sb = sandbox('check-kept');
    const dir = await make(sb);
    put(join(dir, 'hooks/uninstall'), '#!/bin/sh\nrm -rf "$CTX_ROOT/notes"\nexit 0\n', 0o755);
    const r = await verb(sb, join(sb, 'work'), ['check', './notes']);
    expect(r.code).toBe(1);
    expect(r.stdout).toContain("fail kept data on reinstall: the kept data did not come back on reinstall: 'notes/_decl/greeting' differs");
    expect(r.stdout).toContain('extension check: ./notes: fail (1 of 12 checks)');
    expect(r.stdout).toContain('pass uninstall leaves no file');
  });

  it('[the-engine-r22] a driver kind extension passes the shipped differential behavior test, and a divergent driver fails it alone', async () => {
    const sb = sandbox('check-driver');
    const good = join(sb, 'good');
    const part = join(good, '.contexture/extensions/storage/drivers/plant');
    mkdirSync(part, { recursive: true });
    copyFileSync(join(sb, '.contexture/storage/drivers/posix/driver'), join(part, 'driver'));
    chmodSync(join(part, 'driver'), 0o755);
    put(join(good, 'manifest'), '# summary: a driver skeleton\n# version: 0.1.0\n# kind: driver\n# driver: plant\n# format: 1\n# part: driver storage/drivers/plant\n');
    const pass = await verb(sb, sb, ['check', './good']);
    expect([pass.code, pass.stderr]).toEqual([0, '']);
    expect(pass.stdout).toContain('pass driver behavior');
    expect(pass.stdout).toContain('extension check: ./good: pass (6 checks)');

    const blind = join(sb, 'blind');
    const blindPart = join(blind, '.contexture/extensions/storage/drivers/plant');
    mkdirSync(blindPart, { recursive: true });
    put(join(blindPart, 'driver'), '#!/bin/sh\nexit 0\n', 0o755);
    put(join(blind, 'manifest'), '# summary: a blind driver\n# version: 0.1.0\n# kind: driver\n# driver: plant\n# format: 1\n# part: driver storage/drivers/plant\n');
    const fail = await verb(sb, sb, ['check', './blind']);
    expect(fail.code).toBe(1);
    expect(fail.stdout).toContain('fail driver behavior: the shipped differential behavior test failed');
    expect(fail.stdout).toContain('extension check: ./blind: fail (1 of 6 checks)');
  });
});
