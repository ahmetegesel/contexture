import { beforeAll, describe, expect, it } from 'vitest';
import { filterFile, writeModule } from '../support/modules';
import { caseSkip, CASE_SKIP_REASONS } from '../support/posix';
import { run } from '../support/unit';
import { engineSandbox, withBin } from './fixture';

const DEBUG = { COMPACT_DEBUG: '1' };
const awkCase = caseSkip(CASE_SKIP_REASONS.awk);

describe.concurrent('ctx run selection over the fixture sandbox', () => {
  let sb: string;
  beforeAll(() => {
    sb = engineSandbox('run-selection');
  });

  it('CT-R1 [the-engine-r10, modules-r4]: an explicit filter resolves in a filter-only module, and the stream signature selects it too', async () => {
    expect((await run(sb, ['run', '--filter=probe'], { input: 'ZZMARK hello\n' })).stdout).toBe('P\n');
    expect((await run(sb, ['run'], { input: 'ZZMARK hello\n' })).stdout).toBe('P\n');
  });

  it('CT-R1 [the-engine-r10]: an unmatched stream passes through raw', async () => {
    expect((await run(sb, ['run'], { input: 'plain unmatched text\n' })).stdout).toBe('plain unmatched text\n');
  });

  it('CT-R1: an explicit missing filter names the miss, passes the raw stream, and keeps rc 0', async () => {
    const r = await run(sb, ['run', '--filter=nope'], { input: 'x\n' });
    expect(r.code).toBe(0);
    expect(r.stderr).toContain('filter not found: nope');
    expect(r.stdout).toBe('x\n');
  });

  it('CT-R2: an empty --filter= refuses rc 1 naming the flag and runs no command', async () => {
    const r = await run(sb, ['run', '--filter=', 'sh', '-c', 'printf RAN']);
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toBe('ctx run: --filter= needs a filter name (ctx run --filter=<name>)\n');
  });

  it('CT-R1: ctx run --help prints the run usage rc 0', async () => {
    const r = await run(sb, ['run', '--help']);
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('usage: ctx run');
  });

  it('CT-XR4 [the-engine-r10]: an extension filter resolves by name and by signature', async () => {
    expect((await run(sb, ['run', '--filter=ext'], { input: 'EXTMARK x\n' })).stdout).toBe('EXTFILTER\n');
    expect((await run(sb, ['run'], { input: 'EXTMARK x\n' })).stdout).toBe('EXTFILTER\n');
  });

  it('CT-XR4 [the-engine-r10]: ctx run config owns run.filter-prefer through the one configuration owner', async () => {
    const own = engineSandbox('run-config');
    const schema = await run(own, ['run', 'config', 'schema']);
    expect([schema.code, schema.stderr]).toEqual([0, '']);
    expect(schema.stdout).toContain('filter-prefer: optional string');
    const set = await run(own, ['run', 'config', 'set', 'filter-prefer', 'run/diff fam/probe']);
    expect([set.code, set.stderr]).toEqual([0, '']);
    expect((await run(own, ['run', 'config', 'get', 'filter-prefer'])).stdout).toBe('run/diff fam/probe\n');
    expect((await run(own, ['config', 'get', 'run.filter-prefer'])).stdout).toBe('run/diff fam/probe\n');
    const all = await run(own, ['config', 'schema', 'run']);
    expect(all.stdout).toBe('run:\n  filter-prefer: optional string\n    Filters to prefer when several claim one command, as a space separated list of <module>/<filter>, the first listed winning.\n');
    expect((await run(own, ['run', 'config', 'unset', 'filter-prefer'])).code).toBe(0);
    expect((await run(own, ['run', 'config', 'get', 'filter-prefer'])).code).toBe(1);
  });
});

function familySandbox(label: string): string {
  const sb = engineSandbox(label);
  writeModule(sb, 'modules', 'famone', { manifest: '# summary: fixture module one\n', filters: [filterFile('famone', { command: '^famcmd$', 'format-only': 'famone' }, '{ print "FAM-ONE" }')] });
  writeModule(sb, 'modules', 'famtow', { manifest: '# summary: fixture module two\n', filters: [filterFile('famtow', { command: '^famcmd$', 'format-only': 'famtow' }, '{ print "FAM-TWO" }')] });
  return sb;
}

describe.concurrent('ctx run filter merge', () => {
  awkCase.it('CT-R2 [the-engine-r10, modules-r4]: the first module claiming a command wins and a later claim warns as a clash naming both and the setting', async () => {
    const sb = familySandbox('run-shadow');
    const r = await run(sb, ['run', 'famcmd'], { env: withBin(sb) });
    expect(r.stdout).toBe('FAM-ONE\n');
    expect(r.stderr).toContain('filter clash: famone/famone and famtow/famtow both claim: famcmd; famone/famone serves, and run.filter-prefer settles it');
  });

  awkCase.it('CT-R2 [the-engine-r10, modules-r4]: run.filter-prefer settles a command clash silently in its listed order', async () => {
    const sb = familySandbox('run-prefer');
    expect((await run(sb, ['run', 'config', 'set', 'filter-prefer', 'famtow/famtow famone/famone'], { env: withBin(sb) })).code).toBe(0);
    const r = await run(sb, ['run', 'famcmd'], { env: withBin(sb) });
    expect(r.stdout).toBe('FAM-TWO\n');
    expect(r.stderr).not.toContain('filter clash');
    const listed = await run(sb, ['run', 'config', 'get', 'filter-prefer']);
    expect([listed.code, listed.stdout]).toEqual([0, 'famtow/famtow famone/famone\n']);
  });

  it('CT-R2 [the-engine-r10, modules-r4]: a malformed run.filter-prefer refuses rc 1 naming the setting', async () => {
    const sb = familySandbox('run-prefer-bad');
    expect((await run(sb, ['run', 'config', 'set', 'filter-prefer', 'famtow'])).code).toBe(0);
    const r = await run(sb, ['run', 'famcmd'], { env: withBin(sb) });
    expect([r.code, r.stdout]).toEqual([1, '']);
    expect(r.stderr).toContain("run.filter-prefer takes a space separated list of <module>/<filter>: 'famtow' is malformed");
  });

  it('CT-R2 [the-engine-r10]: the run module builtin filter is named in a clash and in run.filter-prefer', async () => {
    const sb = engineSandbox('run-builtin-clash');
    writeModule(sb, 'modules', 'famlist', { manifest: '# summary: the list signature fixture\n', filters: [filterFile('famlist', { match: '^total [0-9]+', 'format-only': 'famlist' }, '/^total/ { print "FAMLIST" }')] });
    const r = await run(sb, ['run'], { input: 'total 4\n-rw-r--r--  1 a  b  1 Jan 1 x\n' });
    expect(r.stderr).toContain('filter clash: run/list and famlist/famlist both claim: ^total [0-9]+; run/list serves, and run.filter-prefer settles it');
    expect((await run(sb, ['run', 'config', 'set', 'filter-prefer', 'famlist/famlist'])).code).toBe(0);
    const preferred = await run(sb, ['run'], { input: 'total 4\n-rw-r--r--  1 a  b  1 Jan 1 x\n' });
    expect(preferred.stdout).toBe('FAMLIST\n');
    expect(preferred.stderr).not.toContain('filter clash');
  });

  awkCase.it('CT-R2 [the-engine-r10, modules-r4]: the self declared priority over is retired: a rules file carrying it claims nothing', async () => {
    const sb = engineSandbox('run-over-retired');
    writeModule(sb, 'modules', 'famone', { manifest: '# summary: fixture module one\n', filters: [filterFile('famone', { command: '^famcmd$', 'format-only': 'famone' }, '{ print "FAM-ONE" }')] });
    writeModule(sb, 'modules', 'famtow', {
      manifest: '# summary: fixture module two\n',
      filters: [
        {
          line: '# filter: famtow awk -f {module}/filters/famtow.awk',
          files: { 'filters/famtow.awk': '#!/usr/bin/awk -f\n{ print "FAM-TWO" }\n', 'filter-rules/famtow': 'command: ^famcmd$\npriority: over\n' },
        },
      ],
    });
    const r = await run(sb, ['run', 'famcmd'], { env: withBin(sb) });
    expect(r.stdout).toBe('FAM-ONE\n');
    expect(r.stderr).toContain("filter famtow/famtow: line 2: unknown field 'priority'; the filter claims nothing");
  });

  it('CT-R2 [the-engine-r10]: a declared default filter answers before the builtin log, reported in debug', async () => {
    const sb = engineSandbox('run-default');
    writeModule(sb, 'modules', 'famdef', { manifest: '# summary: fixture module default\n', filters: [filterFile('famdef', { default: 'true', 'format-only': 'famdef' }, '{ print "DEF" }')] });
    const r = await run(sb, ['run'], { input: 'hello world\n', env: DEBUG });
    expect(r.stdout).toBe('DEF\n');
    expect(r.stderr).toContain('selected famdef/famdef (default)');
  });
});

describe.concurrent('ctx run signature bounds and root order', () => {
  const sigSandbox = (label: string): string => {
    const sb = engineSandbox(label);
    writeModule(sb, 'modules', 'sigmod', { manifest: '# summary: signature fixture\n', filters: [filterFile('sig', { match: '^SIGLINE', 'format-only': 'sig' }, '/SIGLINE/ { print "SIG" }')] });
    return sb;
  };
  const stream = (at: number): string => Array.from({ length: at - 1 }, (_, i) => `filler ${i + 1}`).concat('SIGLINE here').join('\n') + '\n';

  it('N10 [the-engine-r10]: a signature on line 40 selects its filter', async () => {
    const r = await run(sigSandbox('run-sig40'), ['run'], { input: stream(40), env: DEBUG });
    expect(r.stderr).toContain('selected sigmod/sig (signature match: ^SIGLINE)');
    expect(r.stdout).toBe('SIG\n');
  });

  it('N10 [the-engine-r10]: a signature on line 41 is past the sample and never selects', async () => {
    const input = stream(41);
    const r = await run(sigSandbox('run-sig41'), ['run'], { input, env: DEBUG });
    expect(r.stderr).not.toContain('sigmod/sig.awk');
    expect(r.stdout).not.toContain('SIG\n');
  });

  it('N11 [the-engine-r10]: on a shared signature the workspace module wins over an extension module that sorts first by name', async () => {
    const sb = engineSandbox('run-shared');
    writeModule(sb, 'modules', 'zzclaim', { manifest: '# summary: the workspace claim\n', filters: [filterFile('w', { match: '^SHARED', 'format-only': 'w' }, '{ print "WS" }')] });
    writeModule(sb, 'extensions', 'aaclaim', { manifest: '# summary: the extension claim\n', filters: [filterFile('e', { match: '^SHARED', 'format-only': 'e' }, '{ print "EXT" }')] });
    const r = await run(sb, ['run'], { input: 'SHARED line\n', env: DEBUG });
    expect(r.stdout).toBe('WS\n');
    expect(r.stderr).toContain('selected zzclaim/w (signature match: ^SHARED)');
    expect(r.stderr).toContain('filter clash: zzclaim/w and aaclaim/e both claim: ^SHARED; zzclaim/w serves, and run.filter-prefer settles it');
  });
});
