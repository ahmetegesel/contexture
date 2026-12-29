import { existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, extPath } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const sandbox = (label: string) => stage('posix', `host-needs-${label}`);

function packageWith(root: string, name: string, lines: string[]): string {
  const p = join(root, name);
  mkdirSync(join(p, '.contexture/extensions'), { recursive: true });
  addModule(p, `m-${name}`);
  put(
    join(p, 'manifest'),
    [`# summary: ${name} fixture`, '# version: 1.0.0', '# kind: feature', `# part: module modules/m-${name}`, ...lines, ''].join('\n'),
  );
  return p;
}

function tool(sb: string, name: string, body: string): string {
  const bin = join(sb, 'bin');
  mkdirSync(bin, { recursive: true });
  put(join(bin, name), body, 0o755);
  return `${bin}:${process.env.PATH ?? ''}`;
}

function run(sb: string, args: readonly string[], path?: string): Promise<Run> {
  return exec(CTX, args, { cwd: sb, env: path ? { PATH: path } : {}, timeout: 600_000 });
}

const host = process.platform === 'darwin' ? 'macos' : process.platform === 'linux' ? 'linux' : 'windows';
const other = host === 'macos' ? 'linux' : 'macos';

describe.concurrent('the host needs an extension declares', () => {
  it('[modules-r16] a declared need met by a version flag installs, and a higher range refuses naming the found version', async () => {
    const sb = sandbox('met');
    const path = tool(sb, 'tool', '#!/bin/sh\necho "tool 1.2.3"\n');
    const met = await run(sb, ['extension', 'install', packageWith(join(sb, 'extensions'), 'metpkg', ['# needs: tool >=1.2 (--version)'])], path);
    expect(met.code, met.stderr).toBe(0);
    expect(existsSync(extPath(sb, 'modules/m-metpkg/module'))).toBe(true);

    const unmetPkg = packageWith(join(sb, 'extensions'), 'unmetpkg', ['# needs: tool >=2 (--version)']);
    const unmet = await run(sb, ['extension', 'install', unmetPkg], path);
    expect(unmet.code).toBe(1);
    expect(unmet.stderr).toContain("unmet need 'tool >=2': the machine has 1.2.3");
    expect(existsSync(extPath(sb, 'modules/m-unmetpkg/module'))).toBe(false);
  });

  it('[modules-r16] a missing program and an unreadable version refuse naming the need and the reason', async () => {
    const sb = sandbox('missing');
    const absent = packageWith(join(sb, 'extensions'), 'absentpkg', ['# needs: no-such-host-tool']);
    const a = await run(sb, ['extension', 'install', absent]);
    expect(a.code).toBe(1);
    expect(a.stderr).toContain("unmet need 'no-such-host-tool': not found on the PATH");

    const path = tool(sb, 'odd', '#!/bin/sh\necho "no version here"\n');
    const odd = packageWith(join(sb, 'extensions'), 'oddpkg', ['# needs: odd >=1 (--version)']);
    const o = await run(sb, ['extension', 'install', odd], path);
    expect(o.code).toBe(1);
    expect(o.stderr).toContain("unmet need 'odd >=1': its version cannot be read (no dotted version in its answer)");

    const path2 = tool(sb, 'bad', '#!/bin/sh\nexit 7\n');
    const bad = packageWith(join(sb, 'extensions'), 'badpkg', ['# needs: bad >=1 (--version)']);
    const b = await run(sb, ['extension', 'install', bad], path2);
    expect(b.code).toBe(1);
    expect(b.stderr).toContain("unmet need 'bad >=1': its version cannot be read (exit 7)");
  });

  it('[modules-r16] the version flag is the argument that answers, and a range without one is refused at the manifest line', async () => {
    const sb = sandbox('flag');
    const path = tool(sb, 'flagged', '#!/bin/sh\n[ "${1:-}" = version ] && { echo "2.0.0"; exit 0; }\necho "1.0.0"\n');
    const p = packageWith(join(sb, 'extensions'), 'flagpkg', ['# needs: flagged >=2 (version)']);
    const r = await run(sb, ['extension', 'install', p], path);
    expect(r.code, r.stderr).toBe(0);

    const noFlag = packageWith(join(sb, 'extensions'), 'noflagpkg', ['# needs: flagged >=2']);
    const n = await run(sb, ['extension', 'install', noFlag], path);
    expect(n.code).toBe(1);
    expect(n.stderr).toContain('a range declares its version flag, as (version)');
  });

  it('[modules-r16] ctx compares the running binary, never a PATH lookup, and a mismatched os refuses naming the host', async () => {
    const sb = sandbox('ctxos');
    const path = tool(sb, 'ctx', '#!/bin/sh\necho "ctx 99.0.0"\n');
    const ok = packageWith(join(sb, 'extensions'), 'ctxok', ['# needs: ctx >=0.87']);
    expect((await run(sb, ['extension', 'install', ok], path)).code).toBe(0);

    const tooNew = packageWith(join(sb, 'extensions'), 'ctxnew', ['# needs: ctx >99']);
    const t = await run(sb, ['extension', 'install', tooNew], path);
    expect(t.code).toBe(1);
    expect(t.stderr).toContain("unmet need 'ctx >99': the running binary is ");

    const os = packageWith(join(sb, 'extensions'), 'ospkg', [`# os: ${other}`]);
    const o = await run(sb, ['extension', 'install', os], path);
    expect(o.code).toBe(1);
    expect(o.stderr).toContain(`this host runs ${host}, and the extension supports ${other} (its # os: line)`);
  });
});

describe.concurrent('the declared probe at install', () => {
  it('[modules-r16] a feature probe answering 1 refuses naming its line, and 3 installs with a warning naming the partial line', async () => {
    const sb = sandbox('feature');
    const unmet = packageWith(join(sb, 'extensions'), 'probe1', ['# probe: hooks/probe']);
    put(join(unmet, 'hooks/probe'), '#!/bin/sh\necho "no host library"\nexit 1\n', 0o755);
    const u = await run(sb, ['extension', 'install', unmet]);
    expect(u.code).toBe(1);
    expect(u.stderr).toContain("the extension's readiness probe answers that this host cannot run it: no host library");
    expect(existsSync(extPath(sb, 'modules/m-probe1/module'))).toBe(false);

    const partial = packageWith(join(sb, 'extensions'), 'probe3', ['# probe: hooks/probe']);
    put(join(partial, 'hooks/probe'), '#!/bin/sh\necho "optional helper absent"\nexit 3\n', 0o755);
    const p = await run(sb, ['extension', 'install', partial]);
    expect(p.code, p.stderr).toBe(0);
    expect(p.stderr).toContain("warning: the extension's readiness probe answers partial: optional helper absent (installing)");
    expect(existsSync(extPath(sb, 'modules/m-probe3/module'))).toBe(true);
  });

  // OFF UNTIL THE STORAGE MOVE'S REWORK (the ruling of 2026-12-27): driver extensions are off; re-enable with it( once the storage move's rework lands.
  it.skip('[modules-r16] a driver probe keeps refusing on 1 and on 3', async () => {
    for (const [rc, line] of [
      [1, 'driver unmet'],
      [3, 'driver partial'],
    ] as const) {
      const sb = sandbox(`driver-${rc}`);
      const p = twinPkg(sb, { probe: `echo "${line}"; exit ${rc}` });
      const r = await run(sb, ['extension', 'install', p, '--backup-old']);
      expect(r.code).toBe(1);
      expect(r.stderr).toContain(`the extension's readiness probe answers that this host cannot run it: ${line}`);
    }
  });

  it('[modules-r16] a probe in a non-shell language runs directly, and a hooks/probe file with no declared line never runs', async () => {
    const sb = sandbox('nonshell');
    const node = packageWith(join(sb, 'extensions'), 'nodeprobe', ['# probe: hooks/probe.mjs']);
    put(join(node, 'hooks/probe.mjs'), '#!/usr/bin/env node\nimport { writeFileSync } from "node:fs";\nwriteFileSync("probe-ran", "yes");\n', 0o755);
    const n = await run(sb, ['extension', 'install', node]);
    expect(n.code, n.stderr).toBe(0);
    expect(existsSync(join(sb, 'probe-ran'))).toBe(true);

    const retired = packageWith(join(sb, 'extensions'), 'presence', []);
    put(join(retired, 'hooks/probe'), '#!/bin/sh\ntouch presence-ran\nexit 1\n', 0o755);
    const r = await run(sb, ['extension', 'install', retired]);
    expect(r.code, r.stderr).toBe(0);
    expect(existsSync(join(sb, 'presence-ran'))).toBe(false);
  });

  it('[modules-r16] a refused package runs no probe', async () => {
    const sb = sandbox('refused');
    const refused = packageWith(join(sb, 'extensions'), 'refused', ['# part: module modules/absent', '# probe: hooks/probe']);
    put(join(refused, 'hooks/probe'), '#!/bin/sh\ntouch refused-probe-ran\nexit 3\n', 0o755);
    const r = await run(sb, ['extension', 'install', refused]);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('declared part is missing: module modules/absent');
    expect(existsSync(join(sb, 'refused-probe-ran'))).toBe(false);
  });

  it('[modules-r16] a declared probe absent from the PATH refuses naming it', async () => {
    const sb = sandbox('pathprobe');
    const absent = packageWith(join(sb, 'extensions'), 'pathprobe', ['# probe: nowhere-probe']);
    const a = await run(sb, ['extension', 'install', absent]);
    expect(a.code).toBe(1);
    expect(a.stderr).toContain('the declared probe is not on the PATH: nowhere-probe');
  });

  it('[modules-r16] catalog --no-probe skips only the declared probe, and the help says the needs are still resolved', async () => {
    const sb = sandbox('noprobe');
    const path = tool(sb, 'tool', '#!/bin/sh\necho "tool 1.2.3"\n');
    const p = packageWith(join(sb, 'extensions'), 'noprobe', ['# needs: tool >=1.2 (--version)', '# probe: hooks/probe']);
    put(join(p, 'hooks/probe'), '#!/bin/sh\ntouch noprobe-ran\nexit 0\n', 0o755);
    const c = await run(sb, ['extension', 'catalog', '--no-probe', '--json'], path);
    expect(c.code, c.stderr).toBe(0);
    const row = JSON.parse(c.stdout).extensions.find((x: any) => x.name === 'noprobe');
    expect(row.probe).toEqual({ status: 'not run', code: null, detail: '' });
    expect(row.needs).toEqual([{ program: 'tool', range: '>=1.2', found: '1.2.3', met: true }]);
    expect(existsSync(join(sb, 'noprobe-ran'))).toBe(false);

    const help = await run(sb, ['extension', 'catalog', '--help']);
    expect(help.code, help.stderr).toBe(0);
    expect(help.stdout).toContain('each need is still resolved');
  });

  it('[modules-r16, the-engine-r22] catalog and info answer os and needs as found and met, in JSON and text', async () => {
    const sb = sandbox('answers');
    const path = tool(sb, 'tool', '#!/bin/sh\necho "tool 1.2.3"\n');
    packageWith(join(sb, 'extensions'), 'answered', ['# os: macos linux', '# needs: tool >=1.2 (--version)', '# probe: hooks/probe']);
    put(join(sb, 'extensions/answered/hooks/probe'), '#!/bin/sh\nexit 0\n', 0o755);

    const js = await run(sb, ['extension', 'catalog', '--json'], path);
    expect(js.code, js.stderr).toBe(0);
    const row = JSON.parse(js.stdout).extensions.find((p: any) => p.name === 'answered');
    expect(row.os).toEqual(['macos', 'linux']);
    expect(row.needs).toEqual([{ program: 'tool', range: '>=1.2', found: '1.2.3', met: true }]);
    expect(row.probe).toEqual({ status: 'not run', code: null, detail: '' });

    const txt = await run(sb, ['extension', 'catalog'], path);
    expect(txt.code, txt.stderr).toBe(0);
    expect(txt.stdout).toContain('  os: macos linux');
    expect(txt.stdout).toContain('  needs: tool >=1.2 (found 1.2.3, met)');

    const info = await run(sb, ['extension', 'info', 'answered', '--json'], path);
    expect(info.code, info.stderr).toBe(0);
    expect(JSON.parse(info.stdout)).toMatchObject({ os: ['macos', 'linux'], needs: [{ program: 'tool', range: '>=1.2', found: '1.2.3', met: true }] });
  });
});
