import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { exec, launch } from '../support/exec';
import { scriptText, verb, writeModule } from '../support/modules';
import { fresh, seed } from '../support/snapshot';
import { stage } from '../support/stage';
import { run } from '../support/unit';
import { CTX } from '../support/ctx';
import { alive } from '../support/procs';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('signals', 'exits');


const MANIFEST = (name: string) => `# summary: the ${name} search fixture\n# version: 1.0.0\n`;
const row = (m: string, id: string) =>
  `{"module":"${m}","container":"${m}/c","type":"item","id":"${id}","address":"${m}#c/${id}","snippet":"a needle ${id}","read":"ctx ${m} get c/${id}"}`;
const answer = (m: string, total: number, ids: string[]) => `{"query":"needle","mode":"exact","total":${total},"rows":[${ids.map((i) => row(m, i)).join(',')}]}`;
const SEARCH = (body: string) => verb('search', 'search the fixture', body);

function plant(sb: string, name: string, body: string): void {
  writeModule(sb, 'modules', name, { manifest: MANIFEST(name), verbs: [SEARCH(body)] });
}

const procAlive = (pid: string): boolean => alive(Number(pid));

describe.concurrent('the ctx search builtin', () => {
  let base: string;
  beforeAll(async () => {
    base = await seed(async (sb) => {
      plant(sb, 'hmod', `printf '%s\\n' '${answer('hmod', 3, ['a', 'b'])}'`);
      plant(sb, 'zmod', `printf '%s\\n' '{"query":"needle","mode":"exact","total":0,"rows":[]}'`);
    }, 'posix', 'search-arm');
  });
  it('[the-engine-r-ha7uc] a TERM to the engine mid search stops the running child with its grandchild and removes the run\'s scratch, rc 143', async () => {
    const sb = fresh(base);
    const pidFile = join(sb, 'imod.pids');
    const written = (): string[] => (existsSync(pidFile) ? readFileSync(pidFile, 'utf8').split('\n').filter(Boolean) : []);
    writeFileSync(join(sb, '.contexture/config'), 'search.timeout: 120\n');
    plant(sb, 'imod', `sleep 120 & printf '%s\\n%s\\n' "$!" "$$" > "$CTX_ROOT/imod.pids"; sleep 120`);
    const { result, signal } = launch(CTX, ['search', 'needle', '--module=imod'], { cwd: sb, timeout: 90_000 });
    const started = Date.now();
    while (written().length < 2 && Date.now() - started < 60_000) await new Promise((done) => setTimeout(done, 50));
    const pids = written();
    expect(pids).toHaveLength(2);
    signal('SIGTERM');
    const r = await result;
    expect([r.code, r.stderr]).toEqual([143, '']);
    expect(pids.filter(procAlive)).toEqual([]);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.includes('search'))).toEqual([]);
  });
});

describe('the ctx search answer into a stdout whose reader is gone', () => {
  const broken = (pipe: 'DEFAULT' | 'BLOCK') =>
    `use POSIX qw(:signal_h); ${pipe === 'BLOCK' ? 'sigprocmask(SIG_BLOCK, POSIX::SigSet->new(SIGPIPE)) or die;' : '$SIG{PIPE} = "DEFAULT";'} pipe(R, W) or die; close R; open(STDOUT, ">&", \\*W) or die; close W; exec @ARGV or die`;

  it('[the-engine-r-ha7uc] ends by SIGPIPE when the caller leaves the signal default, and fails the write rc 0 when the caller blocks it, which stays blocked', async () => {
    const sb = stage('posix', 'search-broken-pipe');
    plant(sb, 'pmod', `printf '%s\\n' '${answer('pmod', 1, ['a'])}'`);
    const into = (pipe: 'DEFAULT' | 'BLOCK') => exec('perl', ['-e', broken(pipe), CTX, 'search', 'needle', '--module=pmod'], { cwd: sb });
    expect((await into('DEFAULT')).code).toBe(141);
    const blocked = await into('BLOCK');
    expect([blocked.code, blocked.stderr]).toEqual([0, '']);
  });
});
