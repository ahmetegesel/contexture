import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { launch } from '../support/exec';
import { verb, writeModule } from '../support/modules';
import { alive } from '../support/procs';
import { stage } from '../support/stage';
import { run } from '../support/unit';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'signals');


// A bounded child starts in a process group of its own, its group noted in the run's scratch
// folder while it runs; a run killed outright leaves the group noted, and the next dispatch's
// dead root sweep stops it before the folder goes, only while the group's leader is still the
// noted process, so a reused group id is never killed; the sweep also takes the scratch a killed
// extension install or uninstall leaves.

const tmp = (sb: string): string => join(sb, '.contexture/tmp');

async function until(test: () => boolean, ms = 30_000): Promise<void> {
  const end = Date.now() + ms;
  while (!test() && Date.now() < end) await new Promise((r) => setTimeout(r, 50));
  expect(test()).toBe(true);
}

describe.concurrent('bounded children: process groups, notes, and the guarded sweep', () => {
  it('[the-engine-r-ha7uc, the-engine-r20] a search killed outright leaves its child\'s group noted; the next dispatch stops the group with its grandchild and removes the folders', async () => {
    const sb = stage('posix', 'bounded-orphan');
    writeFileSync(join(sb, '.contexture/config'), 'search.timeout: 120\n');
    writeModule(sb, 'modules', 'omod', {
      manifest: '# summary: the orphan fixture\n',
      verbs: [verb('search', 'search the fixture', 'sleep 120 & printf "%s\\n%s\\n" "$!" "$$" > "$CTX_ROOT/omod.pids"; sleep 120')],
    });
    const { result, signal } = launch(CTX, ['search', 'needle', '--module=omod'], { cwd: sb, timeout: 90_000 });
    const pidFile = join(sb, 'omod.pids');
    await until(() => existsSync(pidFile) && readFileSync(pidFile, 'utf8').split('\n').filter(Boolean).length === 2);
    const pids = readFileSync(pidFile, 'utf8').split('\n').filter(Boolean).map(Number);
    const io = readdirSync(tmp(sb)).find((n) => /^verb\.\d+\.search-1\.io$/.test(n));
    expect(io).toBeDefined();
    const [group, start] = readFileSync(join(tmp(sb), io!, 'held'), 'utf8').trim().split(' ');
    expect(Number(group)).toBe(pids[1]);
    expect(start).toMatch(/^\d+(\.\d{6})?$/);
    signal('SIGKILL');
    await result;
    expect(pids.map(alive)).toEqual([true, true]);
    const r = await run(sb, ['unit', 'list']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    await until(() => pids.every((p) => !alive(p)), 5_000);
    expect(readdirSync(tmp(sb)).filter((n) => n.includes('search'))).toEqual([]);
  });

  it('[the-engine-r20] a noted group whose leader is a live process of another start time is a reused id: the sweep leaves it running, says so, and removes the folder', async () => {
    const sb = stage('posix', 'bounded-reused');
    const other = spawn('sleep', ['60'], { detached: true, stdio: 'ignore' });
    try {
      const dead = spawnSync('true').pid!;
      const folder = join(tmp(sb), `verb.${dead}.search-1.io`);
      mkdirSync(folder, { recursive: true });
      writeFileSync(join(folder, 'held'), `${other.pid} 1.000001\n`);
      const r = await run(sb, ['unit', 'list']);
      expect(r.code).toBe(0);
      expect(r.stderr).toBe(`ctx: left process group ${other.pid} running: its leader is not the process a dead run noted (a reused id)\n`);
      expect(alive(other.pid!)).toBe(true);
      expect(existsSync(folder)).toBe(false);
    } finally {
      other.kill('SIGKILL');
    }
  });

  it('[the-engine-r20] a note with no start time and a live leader is left running too, said as an unreadable start; a note naming no live process is stopped quietly', async () => {
    const sb = stage('posix', 'bounded-nostart');
    const other = spawn('sleep', ['60'], { detached: true, stdio: 'ignore' });
    try {
      const dead = spawnSync('true').pid!;
      const left = join(tmp(sb), `verb.${dead}.help.io`);
      const quiet = join(tmp(sb), `verb.${dead}.search-2.io`);
      mkdirSync(left, { recursive: true });
      mkdirSync(quiet, { recursive: true });
      writeFileSync(join(left, 'held'), `${other.pid} -\n`);
      writeFileSync(join(quiet, 'held'), `${dead} 1.000001\n`);
      const r = await run(sb, ['unit', 'list']);
      expect(r.code).toBe(0);
      expect(r.stderr.split('\n').filter(Boolean)).toEqual([`ctx: left process group ${other.pid} running: its leader's start was unreadable when a dead run noted it, so it cannot be told from a reused id`]);
      expect(alive(other.pid!)).toBe(true);
      expect([existsSync(left), existsSync(quiet)]).toEqual([false, false]);
    } finally {
      other.kill('SIGKILL');
    }
  });

  it('[the-engine-r20] a noted group whose leader is gone while members live cannot be told from a reused id: the sweep leaves the members running, says so, and removes the folder', async () => {
    const sb = stage('posix', 'bounded-leaderless');
    // a session leader that exits at once, leaving two members in its group
    const lead = spawn('sh', ['-c', 'sh -c \'exec sleep 60\' </dev/null >/dev/null 2>&1 & a=$!; sh -c \'exec sleep 60\' </dev/null >/dev/null 2>&1 & echo "$$ $a $!"'], { detached: true, stdio: ['ignore', 'pipe', 'ignore'] });
    let said = '';
    lead.stdout!.on('data', (d: Buffer) => (said += d.toString()));
    await new Promise((r) => lead.on('close', r));
    const [leader, ...members] = said.trim().split(' ').map(Number);
    try {
      expect(members.map(alive)).toEqual([true, true]);
      expect(alive(leader!)).toBe(false);
      const dead = spawnSync('true').pid!;
      const folder = join(tmp(sb), `verb.${dead}.search-1.io`);
      mkdirSync(folder, { recursive: true });
      writeFileSync(join(folder, 'held'), `${leader} 1.000001\n`);
      const r = await run(sb, ['unit', 'list']);
      expect(r.code).toBe(0);
      expect(r.stderr).toBe(`ctx: left process group ${leader} running: its leader is gone, so it cannot be told from a reused id\n`);
      expect(members.map(alive)).toEqual([true, true]);
      expect(existsSync(folder)).toBe(false);
    } finally {
      for (const m of members) if (alive(m)) process.kill(m, 'SIGKILL');
    }
  });

  it('[the-engine-r20] the next dispatch sweeps the scratch a killed extension install or uninstall leaves, by the pid in its name, and keeps a live run\'s and a name without a pid', async () => {
    const sb = stage('posix', 'bounded-pkg');
    const dead = spawnSync('true').pid!;
    const names = [`pkg-install.${dead}.AbC123`, `pkg-uninstall.${dead}.XyZ789`, `pkg-install.${process.pid}.LiVe12`, 'pkg-install.OldStyle'];
    for (const n of names) mkdirSync(join(tmp(sb), n, 'held-out'), { recursive: true });
    expect((await run(sb, ['unit', 'list'])).code).toBe(0);
    expect(names.map((n) => existsSync(join(tmp(sb), n)))).toEqual([false, false, true, true]);
  });

  it('[the-engine-r20] null check: with no dispatch, no sweep; the planted folders stay', async () => {
    const sb = stage('posix', 'bounded-nosweep');
    const dead = spawnSync('true').pid!;
    const f = join(tmp(sb), `pkg-install.${dead}.AbC123`);
    mkdirSync(f, { recursive: true });
    expect((await run(sb, ['help'])).code).toBe(0);
    expect(existsSync(f)).toBe(true);
  });
});
