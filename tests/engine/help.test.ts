import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { launch } from '../support/exec';
import { verb, verbWith, writeModule } from '../support/modules';
import { alive } from '../support/procs';
import { fresh, seed } from '../support/snapshot';
import { run } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('signals', 'exits');
const HOOK = (name: string, summary: string, guard: string, body = 'printf "RAN %s\\n" "$*"') =>
  verb(name, summary, [`if [ "\${CTX_HELP:-}" = 1 ]; then`, guard, 'fi', body].join('\n'), '# usage: ctx hk <verb>', '# help: the fixed line', '# help-from: code');

describe.concurrent('the help hook: a verb declaring # help-from: code appends its help mode output below the header table', () => {
  let sandbox: () => string;
  const table = (verb: string, summary: string): string => `ctx hk ${verb}: ${summary}\n\nusage:\n  ctx hk <verb>\n\nhelp:\n  the fixed line\n`;
  const gone = (sb: string, scratch: string): boolean => !existsSync(join(sb, '.contexture/tmp', scratch)) && !existsSync(join(sb, '.contexture/tmp', `${scratch}.io`));
  const traced = (sb: string, verb: string): string[] => {
    const file = join(sb, '.contexture/tmp', `${verb}.trace`);
    return existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean) : [];
  };
  // the fixture is staged once and each case runs on its own copy, so a case's staging is done
  // before its calls start and no sibling case's hook write can land inside its tree window
  beforeAll(async () => {
    const snap = await seed(async (sb) => {
      writeModule(sb, 'modules', 'hk', {
      manifest: '# summary: the help hook fixture\n',
      verbs: [
        HOOK(
          'sh1',
          'a shell hook',
          [
            '  if read -r l; then in=read; else in=empty; fi',
            '  printf "module=%s verb=%s sub=[%s] argc=%s stdin=%s\\n" "$CTX_HELP_MODULE" "$CTX_HELP_VERB" "$CTX_HELP_SUB" "$#" "$in"',
            '  printf "pwd=%s scratch=%s\\n" "$PWD" "${CTX_SCRATCH_ROOT##*/}"',
            '  printf "  indented\\n\\n  after a blank line\\n"',
            '  exit 0',
          ].join('\n'),
        ),
        verbWith('awk1', 'an awk hook', '#!/usr/bin/awk -f', [
          'BEGIN { if (ENVIRON["CTX_HELP"] == "1") { print "awk help for " ENVIRON["CTX_HELP_VERB"] " argc " ARGC - 1; help = 1; exit 0 } }',
          '{ print "BODY " $0 }',
          'END { if (help) exit 0; print "AWK RAN" }',
        ].join('\n'), '# usage: ctx hk <verb>', '# help: the fixed line', '# help-from: code'),
        HOOK('fail1', 'a failing hook', '  printf "partial\\n"; printf "boom\\n" >&2; exit 3'),
        HOOK('err1', 'a hook writing stderr', '  printf "out line\\n"; printf "noise\\n" >&2; exit 0'),
        HOOK('empty1', 'an empty hook', '  exit 0'),
        verb('badval', 'an unknown value', 'printf "RAN\\n"', '# usage: ctx hk <verb>', '# help: the fixed line', '# help-from: file'),
        HOOK('slow1', 'a hook past the bound', '  sleep 60 & printf "%s\\n%s\\n%s\\n" "$!" "$$" "${CTX_SCRATCH_ROOT##*/}" > "$CTX_ROOT/.contexture/tmp/slow1.trace"; sleep 60; exit 0'),
        HOOK('term1', 'a hook stopped by a signal', '  sleep 90 & printf "%s\\n%s\\n%s\\n" "$!" "$$" "${CTX_SCRATCH_ROOT##*/}" > "$CTX_ROOT/.contexture/tmp/term1.trace"; sleep 90; exit 0'),
        HOOK(
          'plant',
          'a red plant writing through ctx store put',
          '  out=$("$CTX_BIN" store put containers/hookplant --description=planted --minting=given 2>&1); rc=$?; if [ "$rc" -eq 0 ]; then printf "wrote: %s\\n" "$out"; else printf "rc=%s\\n%s\\n" "$rc" "$out"; fi\n  exit 0',
        ),
        HOOK('mark', 'a hook leaving a mark', '  printf "x\\n" >> "$CTX_ROOT/mark.log"; exit 0'),
      ],
    });
    }, 'posix', 'help-hook');
    sandbox = () => fresh(snap);
  });

  it('[the-engine-r7, the-engine-r4]: a shell hook runs once with no argument, empty stdin, the workspace root, its own scratch, and the four variables; its stdout follows the table and one empty line byte for byte', async () => {
    const sb = sandbox();
    const r = await run(sb, ['hk', 'sh1', '-h'], { input: 'never read\n' });
    expect([r.code, r.stderr]).toEqual([0, '']);
    const scratch = /scratch=(\S+)/.exec(r.stdout)?.[1] ?? '';
    expect(scratch).toMatch(/^verb\.\d+\.help$/);
    expect(r.stdout).toBe(`${table('sh1', 'a shell hook')}\nmodule=hk verb=sh1 sub=[] argc=0 stdin=empty\npwd=${realpathSync(sb)} scratch=${scratch}\n  indented\n\n  after a blank line\n`);
    expect(gone(sb, scratch)).toBe(true);
  });

  it('[the-engine-r7, modules-r2]: an awk hook guards in BEGIN and END, gets no argument, and its output is appended', async () => {
    const sb = sandbox();
    const r = await run(sb, ['hk', 'awk1', '--help']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe(`${table('awk1', 'an awk hook')}\nawk help for awk1 argc 0\n`);
    expect((await run(sb, ['hk', 'awk1'], { input: 'l1\n' })).stdout).toBe('BODY l1\nAWK RAN\n');
  });

  it.for(['sh1', 'awk1', 'fail1', 'err1', 'empty1', 'badval'])('[the-engine-r4]: ctx hk <verb> -h, ctx hk <verb> --help, and ctx hk help <verb> print the same bytes, rc 0: %s', async (v) => {
    const sb = sandbox();
    const [a, b, c] = await Promise.all([run(sb, ['hk', v, '-h']), run(sb, ['hk', v, '--help']), run(sb, ['hk', 'help', v])]);
    expect([a.code, b.code, c.code]).toEqual([0, 0, 0]);
    const same = (s: string): string => s.replace(/verb\.\d+\.help/g, 'verb.N.help');
    expect(same(b.stdout)).toBe(same(a.stdout));
    expect(same(c.stdout)).toBe(same(a.stdout));
  });

  it('[the-engine-r7]: a failing hook keeps the table alone with one stderr warning, its partial output dropped, rc 0', async () => {
    const sb = sandbox();
    const r = await run(sb, ['hk', 'fail1', '-h']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, table('fail1', 'a failing hook'), 'ctx: hk fail1: the help hook exited 3; the header table stands\n']);
  });

  it('[the-engine-r7]: a hook writing stderr and exiting 0 appends its stdout, its stderr discarded', async () => {
    const sb = sandbox();
    const r = await run(sb, ['hk', 'err1', '-h']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, `${table('err1', 'a hook writing stderr')}\nout line\n`, '']);
  });

  it('[the-engine-r7]: a hook exiting 0 with empty stdout adds nothing and warns nothing', async () => {
    const sb = sandbox();
    const r = await run(sb, ['hk', 'empty1', '-h']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, table('empty1', 'an empty hook'), '']);
  });


  it('[the-engine-r7]: a hook past its 20 s wall clock bound is stopped with its process group well before its own 60 s sleep, the table stands with one warning, and no folder is left', async () => {
    const sb = sandbox();
    const { result } = launch(CTX, ['hk', 'slow1', '-h'], { cwd: sb, timeout: 60_000 });
    const started = Date.now();
    while (traced(sb, 'slow1').length < 3 && Date.now() - started < 30_000) await new Promise((done) => setTimeout(done, 20));
    const hooked = Date.now();
    const r = await result;
    const ended = Date.now();
    expect(ended - started).toBeGreaterThanOrEqual(20_000);
    // a load safe ceiling: the native child stops the group 0.2 s past the bound, so only a
    // stop that never fired reaches the hook's own 60 s sleep
    expect(ended - hooked).toBeLessThan(25_000);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, table('slow1', 'a hook past the bound'), 'ctx: hk slow1: the help hook passed its 20 s bound; the header table stands\n']);
    const [bg, sh, scratch] = traced(sb, 'slow1');
    expect([bg, sh].filter((p) => p && alive(Number(p)))).toEqual([]);
    expect(scratch).toMatch(/^verb\.\d+\.help$/);
    expect(gone(sb, scratch!)).toBe(true);
  });

  it('[the-engine-r7]: a TERM to the engine mid hook stops the hook with its descendants and removes its folders, rc 143', async () => {
    const sb = sandbox();
    const { result, signal } = launch(CTX, ['hk', 'term1', '-h'], { cwd: sb, timeout: 90_000 });
    const started = Date.now();
    while (traced(sb, 'term1').length < 3 && Date.now() - started < 30_000) await new Promise((done) => setTimeout(done, 50));
    const [bg, sh, scratch] = traced(sb, 'term1');
    expect(scratch).toMatch(/^verb\.\d+\.help$/);
    signal('SIGTERM');
    const r = await result;
    expect(r.code).toBe(143);
    expect([bg, sh].filter((p) => alive(Number(p)))).toEqual([]);
    expect(gone(sb, scratch!)).toBe(true);
  });

  it('[the-engine-r-helpm]: a red plant hook writing through ctx store put is refused by the storage core in help mode, and nothing lands', async () => {
    const sb = sandbox();
    const r = await run(sb, ['hk', 'plant', '-h']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('driver-resolver: ERROR: record.batch refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)');
    expect(r.stdout).not.toContain('wrote');
    const listing = await run(sb, ['store', 'list', 'containers']);
    expect(listing.code).toBe(0);
    expect(listing.stdout).not.toContain('hookplant');
  });

  it('[the-engine-r4]: the hook never runs for ctx help, ctx help --all, ctx <module>, or ctx <module> help; null check: ctx hk help mark runs it once', async () => {
    const sb = sandbox();
    const mark = join(sb, 'mark.log');
    for (const args of [['help'], ['help', '--all'], ['hk'], ['hk', 'help'], ['hk', 'help', '--usage', 'mark']]) expect((await run(sb, args)).code).toBe(0);
    expect(existsSync(mark)).toBe(false);
    expect((await run(sb, ['hk', 'help', 'mark'])).code).toBe(0);
    expect(readFileSync(mark, 'utf8')).toBe('x\n');
  });
});
