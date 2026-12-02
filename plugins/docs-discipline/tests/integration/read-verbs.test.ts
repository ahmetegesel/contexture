import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { dataFile } from '@support/data-file';
import { FALLBACK_ROOT, RECORD_ROOT } from '@support/drawer';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { fresh } from '@support/snapshot';
import { unit } from '@support/unit';
import { CONVENTIONS_LINE, docs, ENGINE_FIXTURES, putDocs, SAMPLE, stageSeed, TESTS } from '../support/corpus';

const fixtureDocs = (): Record<string, string> => {
  const out: Record<string, string> = {};
  for (const repo of ['etest', 'ebad']) {
    for (const f of readdirSync(join(ENGINE_FIXTURES, 'docs', repo))) out[`${repo}/${f.replace(/\.md$/, '')}`] = readFileSync(join(ENGINE_FIXTURES, 'docs', repo, f), 'utf8');
  }
  return out;
};

let staged: string;
let corpus: string;
beforeAll(async () => {
  staged = await stageSeed('posix', 'staged');
  corpus = await stageSeed('posix', 'read', async (sb) => {
    await putDocs(sb, 'posix', fixtureDocs());
    for (const args of [
      ['bootstrap', 'nudge-demo', 'the sample nudge task'],
      ['task', 'add', 'nudge-demo', 'install-and-run-local', '--objective=Install the local toolchain and run the demo-orders service before the pricing change lands', '--refs=docs#demo-orders/operational/header', '--desc=Set up the environment, run the build, and test the checkout path on demo-orders.', '--criteria=- the suite is green'],
      ['task', 'start', 'nudge-demo', 'install-and-run-local'],
    ]) {
      const r = await unit(sb, ...args);
      if (r.code !== 0) throw new Error(`unit ${args.join(' ')}: ${r.stderr}`);
    }
  });
});

describe('the read verbs through ctx on posix', { concurrent: true }, () => {
  it('RS5a [docs-module-r7] audit over the staged corpus is silent, rc 0', async () => {
    const r = await docs(fresh(staged), ['audit', 'docs/*/*.md']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, '', '']);
  });

  it('[docs-module-r4, docs-module-r15] ctx docs help check holds the pushed range form for both corpus halves, and the nudge help names its backlog file by a placeholder', async () => {
    const sb = fresh(staged);
    const check = await docs(sb, ['help', 'check']);
    expect(check.code).toBe(0);
    for (const part of ['--no-renames', 'one M line per doc of <repo> the reconciliation updated, at its logical address']) expect(check.stdout).toContain(part);
    for (const gone of ['ctx docs changes', 'git status --porcelain docs/']) expect(check.stdout).not.toContain(gone);
    const nudge = await docs(sb, ['help', 'nudge']);
    expect(nudge.stdout).toMatch(/^ {2}ctx docs nudge <backlog-file> <repo>\.\.\.$/m);
    expect(nudge.stdout).not.toContain('backlog.md');
  });

  it('[docs-module-r1] query prints the engine answer unchanged', async () => {
    const r = await docs(fresh(corpus), ['query', 'demo-orders', 'order-flow']);
    expect(r.code).toBe(0);
    expect(r.stdout).toBe(readFileSync(join(TESTS, 'unit/expected/query/projection.txt'), 'utf8'));
  });

  it.each([
    ['a repo', ['demo-orders']],
    ['an address', ['docs/demo-orders/order-flow.md']],
    ['a literal repo pattern', ['docs/demo-orders/*.md']],
    ['a prefixed address', ['/elsewhere/docs/demo-web/cart-ui.md']],
  ])('[docs-module-r2] audit takes %s', async (_, args) => {
    const r = await docs(fresh(corpus), ['audit', ...args]);
    expect([r.code, r.stderr]).toEqual([0, '']);
  });

  it.each([
    ['a doc the corpus lacks', ['docs/nosuch/missing.md'], 'no such doc: nosuch/missing'],
    ['a repo the corpus lacks', ['nosuchrepo'], 'no such repo: nosuchrepo'],
    ['a path outside the corpus forms', ['notes/README.txt'], 'not a corpus doc: notes/README.txt'],
  ])('[docs-module-r7] audit refuses %s rc 1', async (_, args, message) => {
    const r = await docs(fresh(corpus), ['audit', ...args]);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain(message);
  });

  it.each([
    ['rules', ['etest', '--rules', 'nosuchcategory'], "no rules match in category 'nosuchcategory'"],
    ['pitfalls', ['etest', '--pitfalls', '--severity', 'critical'], "no pitfalls match at severity 'critical'"],
    ['edge', ['etest', '--edge', 'nosuchchannel'], "no edges match channel 'nosuchchannel'"],
    ['file', ['etest', '--file', 'no/such/path'], "no doc owns 'no/such/path'"],
    ['section', ['etest', 'idone', '--section', 'nosuchsection'], "no 'nosuchsection' section in etest/idone"],
  ])('EC5 [docs-module-r5] a %s miss refuses rc 1', async (_, args, message) => {
    const r = await docs(fresh(corpus), ['query', ...args]);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain(message);
  });

  it('EC4 [docs-module-r-yyfxd] the search verb passes a backslash term through the environment, literal', async () => {
    const r = await docs(fresh(corpus), ['search', 'zz\\tqq', '--repo=etest']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('The marker reads zz\\tqq on disk');
  });

  it('[docs-module-r5] the retired query --search form refuses rc 1 naming ctx docs search', async () => {
    const r = await docs(fresh(corpus), ['query', 'etest', '--search', 'checkout']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', 'ctx docs query: --search is retired: use ctx docs search "<term>" [--repo=<repo>]\n']);
  });

  it('EC6 [docs-module-r2] a draft path reads the stored doc by its address, never the file', async () => {
    const sb = fresh(corpus);
    mkdirSync(join(sb, 'draft/docs/etest'), { recursive: true });
    const draft = join(sb, 'draft/docs/etest/esc.md');
    writeFileSync(draft, readFileSync(join(ENGINE_FIXTURES, 'docs/etest/esc.md'), 'utf8').replace('@doc structural esc', '@doc bogus esc'));
    const audit = await docs(sb, ['audit', draft]);
    expect([audit.code, audit.stdout, audit.stderr]).toEqual([0, '', '']);
    const check = await docs(sb, ['check', draft]);
    expect(check.code).toBe(0);
    expect(check.stdout + check.stderr).not.toContain('not the corpus doc');
    const nofile = await docs(sb, ['audit', join(sb, 'nofile/docs/etest/esc.md')]);
    expect([nofile.code, nofile.stdout, nofile.stderr]).toEqual([0, '', '']);
  });

  it.each([
    ['check', 'Usage: git diff --name-status | ctx docs check <repo>...'],
    ['nudge', 'Usage: ctx docs nudge <unit> [--task=<slug>]... [<repo>...]'],
  ])('[docs-module-r4] a bare %s refuses rc 1 with its usage', async (verb, usage) => {
    const r = await docs(fresh(corpus), [verb]);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain(usage);
  });
});

describe('the check verb governs a shebang script by its first line, read under the workspace root', { concurrent: true }, () => {
  it('[docs-module-r10] from a working folder elsewhere: the script reads UNCOVERED, a plain file and a folder stay out', async () => {
    const sb = fresh(staged);
    const away = join(sb, 'tools/sub');
    mkdirSync(away, { recursive: true });
    writeFileSync(join(sb, 'tools/run'), '#!/bin/sh\necho run\n');
    writeFileSync(join(sb, 'tools/notes'), 'plain notes\n');
    const r = await exec(join(sb, '.contexture/ctx'), ['docs', 'check', 'workspace'], {
      cwd: away,
      input: 'A\ttools/run\nA\ttools/notes\nA\ttools/sub/\nM\ttools/sub\n',
      env: { GIT_CEILING_DIRECTORIES: dirname(sb) },
    });
    expect(r.code, r.stdout + r.stderr).toBe(1);
    expect(r.stdout.match(/^UNCOVERED: .*$/gm)).toEqual(['UNCOVERED: tools/run']);
  });
  it('[docs-module-r11] a symbolic link is no shebang script, whether its target lies inside the workspace root or outside it', async () => {
    const sb = fresh(staged);
    const outside = join(sandbox('check-link-target'), 'run');
    writeFileSync(outside, '#!/bin/sh\necho outside\n');
    mkdirSync(join(sb, 'tools'), { recursive: true });
    writeFileSync(join(sb, 'tools/run'), '#!/bin/sh\necho run\n');
    symlinkSync(outside, join(sb, 'tools/out-link'));
    symlinkSync('run', join(sb, 'tools/in-link'));
    const r = await docs(sb, ['check', 'workspace'], { input: 'A\ttools/out-link\nA\ttools/in-link\n' });
    expect(r.code, r.stdout + r.stderr).toBe(0);
    expect(r.stdout).not.toContain('UNCOVERED:');
  });
});

describe('the check verb reads a path git quotes in a plain git delta', { concurrent: true }, () => {
  it('[docs-module-r8] a non-ASCII path and a path with a quote and a backslash read byte for byte, as their plain twin', async () => {
    const r = await docs(fresh(staged), ['check', 'workspace'], { input: 'A\t"tools/caf\\303\\251.sh"\nA\t"tools/q\\"b\\\\c.sh"\nA\ttools/plain.sh\n' });
    expect(r.code, r.stdout + r.stderr).toBe(1);
    expect(r.stdout.match(/^UNCOVERED: .*$/gm)?.sort()).toEqual(['UNCOVERED: tools/café.sh', 'UNCOVERED: tools/plain.sh', 'UNCOVERED: tools/q"b\\c.sh']);
  });

  it('[docs-module-r8] a path with a control character is named in a notice, never dropped silently, and a rename keeps its readable side', async () => {
    const r = await docs(fresh(staged), ['check', 'workspace'], { input: 'A\t"tools/t\\tb.sh"\nR100\t"tools/n\\nl.sh"\ttools/renamed.sh\n' });
    expect(r.code, r.stdout + r.stderr).toBe(1);
    expect(r.stdout.match(/^UNCOVERED: .*$/gm)).toEqual(['UNCOVERED: tools/renamed.sh']);
    expect(r.stderr).toMatch(/^\[CHECK NOTICE\] 2 delta path\(s\) hold a control character \(a tab, a newline\) that a status line cannot carry; the check does not read them: "tools\/t\\tb\.sh", "tools\/n\\nl\.sh"$/m);
  });
});

describe('the nudge through its unit', { concurrent: true }, () => {
  it('RS5b [docs-module-r26] the task entered through the unit verbs reads through get as the sample block byte for byte', async () => {
    const r = await unit(fresh(corpus), 'get', 'nudge-demo/task/install-and-run-local');
    expect(r.code).toBe(0);
    expect(r.stdout).toBe(readFileSync(join(SAMPLE, 'backlog.md'), 'utf8'));
  });

  it('RS5b [docs-module-r26] the unit form equals the backlog-file form behind the one conventions line, the top pitfall first', async () => {
    const sb = fresh(corpus);
    const byUnit = await docs(sb, ['nudge', 'nudge-demo']);
    const byFile = await docs(sb, ['nudge', 'backlog.md', 'demo-orders', 'demo-web', 'workspace']);
    expect([byUnit.code, byFile.code]).toEqual([0, 0]);
    expect(byUnit.stdout).toMatch(/^Pitfalls: order-flow-p1/m);
    expect(byUnit.stdout).toBe(`${CONVENTIONS_LINE}\n${byFile.stdout}`);
  });

  it('RS5b [docs-module-r26] the nudge help states the backlog-file form rule, a first argument holding a / or ending in .md, and a bare name names a unit, refusing rc 1 when the store holds none', async () => {
    const sb = fresh(corpus);
    const help = await docs(sb, ['help', 'nudge']);
    expect(help.code).toBe(0);
    expect(help.stdout).toContain('the backlog-file form (a first argument holding a / or ending in .md; any other value names a unit) reads a backlog outside the record');
    const bare = await docs(sb, ['nudge', 'mybacklog', 'workspace']);
    expect([bare.code, bare.stdout]).toEqual([1, '']);
    expect(bare.stderr).toContain("unit 'mybacklog' not found");
  });

  it('RS5b [docs-module-r26] the nudge help names the refused roots by the module declarations the storage library lists them from, never by an internal function name', async () => {
    const help = await docs(fresh(corpus), ['help', 'nudge']);
    expect(help.code).toBe(0);
    expect(help.stdout).toContain("a path inside another module's storage root (every root the storage library lists from the module declarations) refuses");
    expect(help.stdout).toContain('when the storage core refuses the list (a module data file it cannot read refuses the whole list, never a partial one)');
    expect(help.stdout).not.toContain('store_roots');
  });

  it.each([RECORD_ROOT, FALLBACK_ROOT])('RS5b [docs-module-r26] a path inside another module\'s storage root (%s, its root or its fallback root) refuses rc 1: a record artifact is read through its unit', async (root) => {
    const r = await docs(fresh(corpus), ['nudge', `${root}/nudge-demo/backlog.md`, 'demo-orders']);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toBe("ctx docs nudge: a path inside another module's storage root is read through that module, never as a file; a record artifact through its unit: ctx docs nudge <unit> [--task=<slug>]... [<repo>...]\n");
  });

  it('RS5b [docs-module-r26] on a base whose library has no store_roots the backlog-file form refuses rc 2 naming the storage core, and reads no file', async () => {
    const sb = fresh(corpus);
    const lib = join(sb, '.contexture/storage/scripts/library');
    renameSync(lib, `${lib}.real`);
    writeFileSync(lib, `. "${lib}.real"\nunset -f store_roots\n`);
    const r = await docs(sb, ['nudge', 'backlog.md', 'demo-orders']);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toBe("ctx docs nudge: no storage core lists the storage layer's roots, so the file is not read (need: the storage core) (ERR_DRIVER_NOT_FOUND)\n");
    renameSync(`${lib}.real`, lib);
    const served = await docs(sb, ['nudge', 'backlog.md', 'demo-orders']);
    expect(served.code, served.stderr).toBe(0);
    expect(served.stdout).not.toBe('');
  });

  it('RS5b [docs-module-r26] on a storage core whose data reader is not installed the backlog-file form refuses rc 2 naming the storage core, never the storage core\'s refusal, and reads no file', async () => {
    const sb = fresh(corpus);
    const reader = join(sb, '.contexture/storage/scripts/store-data');
    renameSync(reader, `${reader}.aside`);
    const r = await docs(sb, ['nudge', 'backlog.md', 'demo-orders']);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toBe("ctx docs nudge: no storage core lists the storage layer's roots, so the file is not read (need: the storage core) (ERR_DRIVER_NOT_FOUND)\n");
    renameSync(`${reader}.aside`, reader);
    const served = await docs(sb, ['nudge', 'backlog.md', 'demo-orders']);
    expect(served.code, served.stderr).toBe(0);
    expect(served.stdout).not.toBe('');
  });

  it('RS5b [docs-module-r26] a module data file the storage core cannot read refuses the whole root list, so the backlog-file form refuses rc 2 naming that refusal, never the missing storage core, and reads no file', async () => {
    const sb = fresh(corpus);
    const broken = dataFile(sb, 'modules', 'broken', 'key: <a>\nbogus: x\n');
    const r = await docs(sb, ['nudge', 'backlog.md', 'demo-orders']);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toBe("ctx docs nudge: the storage core cannot list every module's storage roots (a module data file it cannot read refuses the whole list, never a partial one) or cannot name this module's own namespace, so the file is not read (ERR_STORAGE_READ)\n");
    rmSync(dirname(broken), { recursive: true });
    const served = await docs(sb, ['nudge', 'backlog.md', 'demo-orders']);
    expect(served.code, served.stderr).toBe(0);
    expect(served.stdout).not.toBe('');
  });
});

describe('the nudge tasks through its unit', { concurrent: true }, () => {
  let multi: string;
  beforeAll(async () => {
    multi = await stageSeed('posix', 'nudge-multi', async (sb) => {
      await putDocs(sb, 'posix', fixtureDocs());
      for (const args of [
        ['bootstrap', 'nudge-multi', 'the multi-task nudge'],
        ['task', 'add', 'nudge-multi', 'alpha', '--objective=Install the local toolchain and run the demo-orders service', '--desc=Set up the environment and run the build.'],
        ['task', 'add', 'nudge-multi', 'beta', '--objective=Run the checkout integration test for demo-web'],
        ['task', 'add', 'nudge-multi', 'gamma', '--objective=Tidy the meeting notes'],
        ['task', 'start', 'nudge-multi', 'alpha'],
        ['task', 'start', 'nudge-multi', 'beta'],
        ['task', 'complete', 'nudge-multi', 'gamma', '--evidence=the notes are tidy'],
        ['bootstrap', 'nudge-idle', 'the idle nudge'],
        ['task', 'add', 'nudge-idle', 'later', '--objective=Tidy the meeting notes'],
      ]) {
        const r = await unit(sb, ...args);
        if (r.code !== 0) throw new Error(`unit ${args.join(' ')}: ${r.stderr}`);
      }
    });
  });

  it('RS5c [docs-module-r26] with no task the unit form nudges every IN_PROGRESS task in backlog order', async () => {
    const r = await docs(fresh(multi), ['nudge', 'nudge-multi']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout.split('\n').filter((l) => l === CONVENTIONS_LINE)).toHaveLength(1);
    expect(r.stdout.split('\n').filter((l) => l.startsWith('[CONTEXT NUDGE: Task '))).toEqual(["[CONTEXT NUDGE: Task 'alpha']", "[CONTEXT NUDGE: Task 'beta']"]);
  });

  it('RS5c [docs-module-r26] --task names the tasks, repeatable', async () => {
    const one = await docs(fresh(multi), ['nudge', 'nudge-multi', '--task=alpha']);
    expect([one.code, one.stderr]).toEqual([0, '']);
    expect(one.stdout).toContain("[CONTEXT NUDGE: Task 'alpha']");
    expect(one.stdout).not.toContain("Task 'beta'");
    const two = await docs(fresh(multi), ['nudge', 'nudge-multi', '--task=alpha', '--task=beta']);
    expect(two.code, two.stderr).toBe(0);
    expect(two.stdout.match(/^\[CONTEXT NUDGE: Task '/gm)).toHaveLength(2);
  });

  it('RS5c [docs-module-r26] a named task nudges whatever its status (the force)', async () => {
    const r = await docs(fresh(multi), ['nudge', 'nudge-multi', '--task=gamma']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain("[CONTEXT NUDGE: Task 'gamma']");
  });

  it('RS5c [docs-module-r26] no named task and none in progress prints nothing rc 0; a named one still nudges', async () => {
    const none = await docs(fresh(multi), ['nudge', 'nudge-idle']);
    expect([none.code, none.stdout, none.stderr]).toEqual([0, '', '']);
    const named = await docs(fresh(multi), ['nudge', 'nudge-idle', '--task=later']);
    expect([named.code, named.stderr]).toEqual([0, '']);
    expect(named.stdout).toContain("[CONTEXT NUDGE: Task 'later']");
  });

  it('RS5c [docs-module-r26] a named task the unit lacks refuses rc 1, and a missing or empty value refuses rc 1', async () => {
    const missing = await docs(fresh(multi), ['nudge', 'nudge-multi', '--task=nosuch-task']);
    expect([missing.code, missing.stdout]).toEqual([1, '']);
    expect(missing.stderr).toContain('nudge-multi/task/nosuch-task');
    const empty = await docs(fresh(multi), ['nudge', 'nudge-multi', '--task=']);
    expect([empty.code, empty.stdout]).toEqual([1, '']);
    expect(empty.stderr).toContain('--task=<slug> needs a task slug');
    const bare = await docs(fresh(multi), ['nudge', 'nudge-multi', '--task']);
    expect([bare.code, bare.stdout]).toEqual([1, '']);
    expect(bare.stderr).toContain('--task=<slug> needs a task slug');
  });

  it('RS5c [docs-module-r26] the backlog-file form refuses --task', async () => {
    const r = await docs(fresh(multi), ['nudge', 'backlog.md', 'demo-orders', '--task=alpha']);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain('--task is the unit form');
  });
});
