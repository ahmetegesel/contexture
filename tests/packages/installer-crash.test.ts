import { type ChildProcess, spawn } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { exec, launch, type Launched, type Run } from '../support/exec';
import { addFile, extPath, newPkg, recordPath, recordText, uninstall, writeManifest } from '../support/packages';
import { ROOT_USER } from '../support/plants';
import { alive, killGroupIfOurs, ours } from '../support/procs';
import { fresh, seedSteps } from '../support/snapshot';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh', 'modes', 'signals');


// a feature extension's install, upgrade, kept data take back, and uninstall SIGKILLed through
// their overlay: the dead run's note in its stage is settled by the next run of the extension
// before its preflight, back to the recorded state when the record did not land, forward when
// it did, so the tree and the record end consistent with the module data intact and no stage
// or scratch left

const PKG = 'pkg-crash';
const NS = 'memos';
const FILES = 24;
const RHYTHMS = Array.from({ length: FILES }, (_, i) => `rhythms/r${String(i).padStart(2, '0')}.md`);
const MODULE = ['modules/memos/module', 'modules/memos/data', 'modules/memos/scripts/put'];
const TARGETS = [...MODULE, ...RHYTHMS].sort();
// the upgrade's own changed files: the module file and every rhythm, the dropped one aside,
// plus the added one
const UPGRADE_FILES = ['modules/memos/module', ...RHYTHMS.filter((p) => !p.endsWith('r05.md')), 'rhythms/r99.md'].sort();

const ctx = (sb: string, args: readonly string[], input = ''): Promise<Run> => exec(CTX, args, { cwd: sb, input, timeout: 600_000 });
const install = (sb: string): Promise<Run> => ctx(sb, ['extension', 'install', join(sb, 'catalog', PKG)]);
const uninstallPkg = (sb: string, answer: '--keep-data' | '--delete-data'): Promise<Run> => uninstall(sb, PKG, answer);

function writePackage(sb: string, version: string): string {
  const p = newPkg(sb, PKG);
  const dir = join(p, '.contexture/extensions/modules', NS);
  put(join(dir, 'module'), `# summary: the ${NS} module of ${PKG}\n# version: ${version}\n# command: put scripts/put\n# description:\n# A memo fixture module.\n`);
  put(join(dir, 'data'), 'key: <a>/<b>\n');
  put(join(dir, 'scripts/put'), '#!/bin/sh\nm=${0%/scripts/*}\nns=${m##*/}\n{ printf "action=put\\nkey=%s\\nvalue_b64=" "$1"; base64 | tr -d "\\n"; printf "\\n"; } | (cd "${CTX_ROOT:?}" && ./.contexture/storage/scripts/driver-resolver store.batch "$ns") >/dev/null || exit $?\n', 0o755);
  for (let i = 0; i < FILES; i++) {
    const stem = `r${String(i).padStart(2, '0')}`;
    addFile(p, `rhythms/${stem}.md`, `@rhythm ${stem}\n  use when: never\n  activation: propose\n  1. STEP: step ${version}`);
  }
  writeManifest(p, version);
  return p;
}

// the extension's rhythms change at v2, one is dropped from the payload and one is added, so an
// upgrade both replaces and removes recorded files
function upgradePackage(sb: string): string {
  const p = writePackage(sb, '2.0.0');
  rmSync(join(p, '.contexture/extensions/rhythms/r05.md'));
  addFile(p, 'rhythms/r99.md', '@rhythm r99\n  use when: never\n  activation: propose\n  1. STEP: step 2.0.0');
  writeManifest(p, '2.0.0');
  return p;
}

const ext = (sb: string): string => extPath(sb);
const state = (sb: string): string => extPath(sb, '.state');
const kept = (sb: string, ns = NS): string => extPath(sb, `.state/retained/${ns}`);
const keyTree = (sb: string): string => treeState(join(sb, NS));

// the world the matrix compares: the extension's extension tree (the record area aside), its
// install record, and the kept data declarations
function world(sb: string): string {
  const tree = treeState(ext(sb))
    .split('\n')
    .filter((l) => l !== '.state/' && l !== '.state' && !l.startsWith('.state/'))
    .join('\n');
  const rec = existsSync(recordPath(sb, PKG)) ? recordText(sb, PKG) : '';
  return `tree:\n${tree}\nrecord:\n${rec}\nretained:\n${treeState(join(state(sb), 'retained'))}`;
}

// posix cksum's '<crc>:<size>', the record's own column; the null check below pins it
const CRC = new Uint32Array(256);
for (let i = 0; i < 256; i++) {
  let c = i << 24;
  for (let k = 0; k < 8; k++) c = c & 0x80000000 ? (c << 1) ^ 0x04c11db7 : c << 1;
  CRC[i] = c >>> 0;
}
function cksum(buf: Buffer): string {
  let c = 0;
  for (const b of buf) c = ((c << 8) ^ CRC[((c >>> 24) ^ b) & 0xff]) >>> 0;
  let n = buf.length;
  while (n !== 0) {
    c = ((c << 8) ^ CRC[((c >>> 24) ^ (n & 0xff)) & 0xff]) >>> 0;
    n = Math.floor(n / 256);
  }
  return `${(~c) >>> 0}:${buf.length}`;
}
const perm = (mode: number): string => {
  const bit = (m: number, c: string): string => (mode & m ? c : '-');
  return `${bit(0o400, 'r')}${bit(0o200, 'w')}${bit(0o100, 'x')}${bit(0o040, 'r')}${bit(0o020, 'w')}${bit(0o010, 'x')}${bit(0o004, 'r')}${bit(0o002, 'w')}${bit(0o001, 'x')}`;
};
const fileState = (p: string): string => `${perm(statSync(p).mode & 0o777)} ${cksum(readFileSync(p))}`;
const recordFiles = (sb: string): { mode: string; crc: string; path: string }[] =>
  (existsSync(recordPath(sb, PKG)) ? recordText(sb, PKG) : '')
    .split('\n')
    .filter((l) => l.startsWith('file '))
    .map((l) => {
      const [kind, mode, crc, path] = l.split(' ');
      expect(kind).toBe('file');
      return { mode, crc, path };
    });

// every recorded file stands with its mode and cksum; every file under the extension root is
// recorded; no line names a file that is absent
function recordConsistent(sb: string): void {
  const files = recordFiles(sb);
  for (const f of files) {
    const p = join(sb, f.path);
    expect(existsSync(p), `recorded ${f.path} is absent`).toBe(true);
    expect(fileState(p), `recorded ${f.path} changed`).toBe(`${f.mode} ${f.crc}`);
  }
  const recorded = new Set(files.map((f) => f.path));
  const walk = (d: string): void => {
    for (const n of readdirSync(d)) {
      const p = join(d, n);
      const rel = p.slice(sb.length + 1);
      if (rel.startsWith('.contexture/extensions/.state')) continue;
      if (statSync(p).isDirectory()) {
        walk(p);
        continue;
      }
      expect(recorded.has(rel), `${rel} is not recorded`).toBe(true);
    }
  };
  if (existsSync(ext(sb))) walk(ext(sb));
}

const scratch = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('pkg-install.') || n.startsWith('pkg-uninstall.'));
const stages = (sb: string): string[] => (existsSync(state(sb)) ? readdirSync(state(sb)).filter((n) => n.startsWith('.stage.')) : []);
const notes = (sb: string): string[] => stages(sb).flatMap((s) => ['plan', 'done'].filter((m) => existsSync(join(state(sb), s, m))).map((m) => `${s}/${m}`));

type Point = { plan: number } | { stage: number } | { file: string; marker?: string; gone?: boolean } | { record: number; marker?: string; gone?: boolean } | { done: number } | { stageGone: number };

// at least twenty instants over each run: the note's arrival, the middle and end of the overlay
// moves, the record's rename, the note's commit marker, and the stage's removal
const spread = (files: readonly string[], marker?: string, gone?: boolean): Point[] => {
  const n = files.length;
  const at = [...new Set([0, 1, 2, 4, 7, 11, 15, Math.floor(n * 0.8), n - 1])].filter((i) => i >= 0 && i < n);
  return at.map((i) => ({ file: files[i], ...(marker === undefined ? {} : { marker }), ...(gone ? { gone } : {}) }) as Point);
};
const points = (kind: 'install' | 'upgrade' | 'uninstall'): Point[] => [
  { stage: 0 },
  { stage: 3 },
  { plan: 0 },
  { plan: 3 },
  { plan: 8 },
  ...spread(kind === 'upgrade' ? UPGRADE_FILES : TARGETS, kind === 'upgrade' ? '2.0.0' : undefined, kind === 'uninstall'),
  ...(kind === 'uninstall' ? [{ record: 0, gone: true }, { record: 2, gone: true }, { record: 6, gone: true }] : [
    { record: 0, ...(kind === 'upgrade' ? { marker: 'version 2.0.0' } : {}) },
    { record: 2, ...(kind === 'upgrade' ? { marker: 'version 2.0.0' } : {}) },
    { record: 6, ...(kind === 'upgrade' ? { marker: 'version 2.0.0' } : {}) },
  ]),
  { done: 0 },
  { done: 2 },
  { done: 6 },
  { stageGone: 0 },
  { stageGone: 2 },
];

// a watcher process that kills the run's process group at its point, polling with the shell's
// own test so the kill never waits on the test's event loop. The condition proves the run is
// inside its stage, and the stop keeps it there, so the kill cannot land after the stage was
// removed. The floor below then counts only the points whose stage existed at the kill by
// construction.
const watcher = (script: string, args: string[]): ChildProcess => spawn('/bin/sh', ['-c', script, 'sh', ...args], { stdio: 'ignore' });
const FREEZE = `${ours('$2')} && kill -s STOP -- "-$2"`;
const KILL = `${FREEZE}; ${killGroupIfOurs('$2')}`;
// the point's delay, in hundredths of a second (the matrix names milliseconds 0, 2, 6, and 8)
const pause = (delay: number | undefined): string => (delay === undefined || delay === 0 ? '' : `sleep "0.0${String(delay).padStart(2, '0')}"; `);
const whenExists = (p: string, pgid: number, delay?: number): ChildProcess => watcher(`until [ -e "$1" ]; do :; done; ${pause(delay)}${KILL}`, [p, String(pgid)]);
const whenHolds = (p: string, marker: string, pgid: number, delay?: number): ChildProcess => watcher(`until grep -q "$3" "$1" 2>/dev/null; do :; done; ${pause(delay)}${KILL}`, [p, String(pgid), marker]);
const whenGone = (p: string, pgid: number, delay?: number): ChildProcess => watcher(`while [ -e "$1" ]; do :; done; ${pause(delay)}${KILL}`, [p, String(pgid)]);

interface Landing {
  at: string;
  code: number;
  note: string | undefined;
  stage: string | undefined;
}

async function killAt(sb: string, start: (env?: Record<string, string>) => Launched, at: Point): Promise<Landing> {
  const st = state(sb);
  const rec = recordPath(sb, PKG);
  let launched: Launched;
  let w: ChildProcess | undefined;
  let atLabel: string;
  if ('plan' in at || 'stage' in at) {
    const stop = 'plan' in at ? 'plan' : 'stage';
    const delay = 'plan' in at ? at.plan : at.stage;
    launched = start({ CTX_PACKAGE_TEST_STOP: stop });
    const pid = launched.child.pid ?? 0;
    const dir = join(st, `.stage.${pid}`);
    const marker = stop === 'plan' ? join(dir, 'plan') : dir;
    // the stage and plan stops hold until 120 s after they began on the wall clock; the 60 s
    // marker wait and the 200 ms dwell below stay far below that hold, so the kill lands inside it
    const end = Date.now() + 60_000;
    while (Date.now() < end && !existsSync(marker)) await new Promise((r) => setTimeout(r, 1));
    expect(existsSync(marker), `the ${stop} stop marker never appeared`).toBe(true);
    if (delay > 0) await new Promise((r) => setTimeout(r, delay));
    // a product without the stop hook finishes its stage or plan quickly; dwell past that and
    // prove the stop still holds the run before the kill, so a missing hook reads red here
    await new Promise((r) => setTimeout(r, 200));
    expect(alive(pid), `the ${stop} stop still held the run`).toBe(true);
    expect(launched.child.exitCode, `the ${stop} stop still held the run`).toBeNull();
    launched.signal('SIGKILL');
    atLabel = `${stop} +${delay} ms`;
  } else {
    launched = start();
    const pid = launched.child.pid ?? 0;
    const dir = join(st, `.stage.${pid}`);
    if ('file' in at) {
      const p = join(ext(sb), at.file);
      w = at.gone ? whenGone(p, pid) : at.marker === undefined ? whenExists(p, pid) : whenHolds(p, at.marker, pid);
      atLabel = `${at.gone ? 'after' : 'after'} ${at.file}${at.marker ? ' reads v2' : at.gone ? ' went' : ' appeared'}`;
    } else if ('record' in at) {
      w = at.gone ? whenGone(rec, pid, at.record) : at.marker === undefined ? whenExists(rec, pid, at.record) : whenHolds(rec, at.marker, pid, at.record);
      atLabel = `${at.gone ? 'after the record went' : `record${at.marker ? ' reads v2' : ''}`} +${at.record} ms`;
    } else if ('done' in at) {
      w = whenExists(join(dir, 'done'), pid, at.done);
      atLabel = `done +${at.done} ms`;
    } else {
      w = whenGone(dir, pid, at.stageGone);
      atLabel = `stage gone +${at.stageGone} ms`;
    }
  }
  const r = await launched.result;
  w?.kill('SIGKILL');
  return { at: atLabel, code: r.code, note: notes(sb)[0], stage: stages(sb)[0] };
}

// module data intact right after the kill: a delete only after the record went, a kept
// declaration made before it goes, a take back only after the record landed
function rightAfterKill(sb: string, scenario: string): void {
  const hasRecord = existsSync(recordPath(sb, PKG));
  if (scenario === 'takeback' && !hasRecord) {
    expect(existsSync(join(kept(sb), 'data')), 'the take back removed the kept declaration before the record landed').toBe(true);
  }
  if (scenario === 'uninstall-delete' && hasRecord) {
    expect(keyTree(sb), 'a delete removed keys before the record went').not.toBe('');
  }
  if (scenario === 'uninstall-keep' && !hasRecord) {
    expect(existsSync(join(kept(sb), 'data')), 'the keep declaration is absent after the record went').toBe(true);
  }
}

interface Scenario {
  name: string;
  kind: 'install' | 'upgrade' | 'uninstall';
  seed: string;
  kill: (sb: string, env?: Record<string, string>) => Launched;
  next: (sb: string) => Promise<Run>;
  keys: string[];
}

const scenarios: Scenario[] = [
  { name: 'first', kind: 'install', seed: 'before-first', kill: (sb, env) => launch(CTX, ['extension', 'install', join(sb, 'catalog', PKG)], { cwd: sb, group: true, ...(env ? { env } : {}) }), next: install, keys: [] },
  { name: 'upgrade', kind: 'upgrade', seed: 'before-upgrade', kill: (sb, env) => launch(CTX, ['extension', 'install', join(sb, 'catalog', PKG)], { cwd: sb, group: true, ...(env ? { env } : {}) }), next: install, keys: [] },
  { name: 'takeback', kind: 'install', seed: 'before-takeback', kill: (sb, env) => launch(CTX, ['extension', 'install', join(sb, 'catalog', PKG)], { cwd: sb, group: true, ...(env ? { env } : {}) }), next: install, keys: ['a/one'] },
  {
    name: 'uninstall-delete',
    kind: 'uninstall',
    seed: 'before-uninstall-delete',
    kill: (sb, env) => launch(CTX, ['extension', 'uninstall', PKG, '--delete-data'], { cwd: sb, group: true, ...(env ? { env } : {}) }),
    next: (sb) => uninstallPkg(sb, '--delete-data'),
    keys: [],
  },
  {
    name: 'uninstall-keep',
    kind: 'uninstall',
    seed: 'before-uninstall-keep',
    kill: (sb, env) => launch(CTX, ['extension', 'uninstall', PKG, '--keep-data'], { cwd: sb, group: true, ...(env ? { env } : {}) }),
    next: (sb) => uninstallPkg(sb, '--keep-data'),
    keys: ['a/one'],
  },
];

describe.skipIf(process.platform === 'win32' || ROOT_USER)('the extension overlay settles a dead run before its preflight', { concurrent: false }, () => {
  const steps = seedSteps('installer-crash', [
    { name: 'before-first', build: async (sb) => void writePackage(sb, '1.0.0') },
    {
      name: 'before-upgrade',
      from: 'before-first',
      build: async (sb) => {
        expect((await install(sb)).code).toBe(0);
        upgradePackage(sb);
      },
    },
    {
      name: 'before-takeback',
      from: 'before-upgrade',
      build: async (sb) => {
        expect((await ctx(sb, [NS, 'put', 'a/one'], 'one\n')).code).toBe(0);
        expect((await uninstallPkg(sb, '--keep-data')).code).toBe(0);
      },
    },
    {
      name: 'before-uninstall-delete',
      from: 'before-upgrade',
      build: async (sb) => {
        expect((await ctx(sb, [NS, 'put', 'a/one'], 'one\n')).code).toBe(0);
        expect((await ctx(sb, [NS, 'put', 'c/two'], 'two\n')).code).toBe(0);
      },
    },
    {
      name: 'before-uninstall-keep',
      from: 'before-upgrade',
      build: async (sb) => {
        expect((await ctx(sb, [NS, 'put', 'a/one'], 'one\n')).code).toBe(0);
      },
    },
  ]);

  beforeAll(() => {
    expect(cksum(Buffer.from('hello\n'))).toBe('3015617425:6');
    expect(cksum(Buffer.from(''))).toBe('4294967295:0');
  });

  for (const scenario of scenarios) {
    it(`[the-engine-r-pk1cr] ${scenario.name}: each kill point leaves the note settled, the tree and record consistent, the module data intact, and no stage or scratch`, { timeout: 600_000 }, async () => {
      const before = await steps(scenario.seed);
      const afterSb = fresh(before);
      const afterRun = await scenario.next(afterSb);
      expect(afterRun.code, `the completed run: ${afterRun.stderr}`).toBe(0);
      const after = world(afterSb);
      expect(after, 'the completed run moved nothing').not.toBe(world(before));
      const landings: Landing[] = [];
      let settled = 0;
      let inside = 0;
      // the construction: the no-delay stage and plan points kill the group at the product's
      // own stop markers, so the stage existed at the kill; every one must leave a note for the
      // next run to settle. A delayed point can land after the run finished (code 0) and is not
      // part of the floor; the loop still checks its next run when a stage remains.
      const constructedAt = (at: Point): boolean => ('stage' in at && at.stage === 0) || ('plan' in at && at.plan === 0);
      const constructed = points(scenario.kind).filter(constructedAt).length;
      for (const at of points(scenario.kind)) {
        const sb = fresh(before);
        const l = await killAt(sb, (env) => scenario.kill(sb, env), at);
        landings.push(l);
        expect([0, 137], `rc ${l.code} killed ${l.at}`).toContain(l.code);
        rightAfterKill(sb, scenario.name);
        const next = await scenario.next(sb);
        expect([0, 1], `the next run's rc at ${l.at}: ${next.stderr}`).toContain(next.code);
        if (l.stage !== undefined) {
          expect(`${next.stdout}${next.stderr}`, `the settle named nothing after a kill at ${l.at}`).toMatch(/settled the dead run|swept the stage a dead run/);
          settled += 1;
          if (constructedAt(at)) inside += 1;
        }
        expect(stages(sb), `a stage is left after ${l.at}`).toEqual([]);
        expect(scratch(sb), `a scratch is left after ${l.at}`).toEqual([]);
        expect(world(sb), `the world after the next run at ${l.at} (rc ${next.code}): ${next.stderr}`).toBe(after);
        recordConsistent(sb);
        const keys = keyTree(sb);
        if (scenario.keys.length === 0) expect(keys, `the module data at ${l.at}`).toBe('');
        else expect(keys, `the module data at ${l.at}`).not.toBe('');
      }
      expect(inside, `the constructed stage and plan points: ${JSON.stringify(landings)}`).toBe(constructed);
      expect(settled).toBeGreaterThanOrEqual(constructed);
    });
  }

  it('[the-engine-r-pk1cr] a live run\'s note is never touched: an install stopped before its moves keeps its note through another install, uninstall, and bare install of the extension, then completes', { timeout: 420_000 }, async () => {
    const sb = await steps('before-first');
    // the plan stop holds the product run until 120 s after it began on the wall clock, whatever
    // a sleep stretches to; the 300 s launch bound leaves 180 s for plan, overlay, hooks and post
    // work, and the 420 s case bound adds 120 s for the three other calls and the checks
    const first = launch(CTX, ['extension', 'install', join(sb, 'catalog', PKG)], { cwd: sb, group: true, env: { CTX_PACKAGE_TEST_STOP: 'plan' }, timeout: 300_000 });
    const dir = join(state(sb), `.stage.${first.child.pid}`);
    const plan = join(dir, 'plan');
    const until = async (): Promise<void> => {
      const end = Date.now() + 120_000;
      while (Date.now() < end && !existsSync(plan)) await new Promise((r) => setTimeout(r, 1));
      expect(existsSync(plan), 'the install never wrote its plan').toBe(true);
    };
    await until();
    first.signal('SIGSTOP');
    const note = readFileSync(plan);
    try {
      const again = await install(sb);
      expect([0, 1], again.stderr).toContain(again.code);
      const out = await uninstallPkg(sb, '--keep-data');
      expect([0, 1], out.stderr).toContain(out.code);
      const bare = await ctx(sb, ['extension', 'install']);
      expect([0, 1], bare.stderr).toContain(bare.code);
      expect(readFileSync(plan), 'the live run\'s note changed').toEqual(note);
      expect(stages(sb), 'the live stage was removed').toContain(`.stage.${first.child.pid}`);
    } finally {
      first.signal('SIGCONT');
    }
    const r = await first.result;
    expect(r.code, r.stderr).toBe(0);
    expect(stages(sb)).toEqual([]);
    expect(existsSync(recordPath(sb, PKG)), 'the resumed install landed its record').toBe(true);
    recordConsistent(sb);
  });

  it('[the-engine-r-pk1cr] a dead note whose pid a live process took reads dead by its start time and is settled without touching that process; a note naming neither record state refuses rc 2 and keeps its stage', { timeout: 300_000 }, async () => {
    const sb = await steps('before-first');
    expect((await install(sb)).code).toBe(0);
    const stray = '.contexture/extensions/modules/stray/new';
    put(join(sb, stray), 'x\n');
    const rec = readFileSync(recordPath(sb, PKG));
    const fake = (prior: string, next: string, acts: string[]): string =>
      [`package-stage 1 install ${process.pid} 0.000000 ${PKG} ${sb}`, `rec prior ${prior}`, `rec new ${next}`, 'stash drop no', ...acts].join('\n') + '\n';
    const dir = join(state(sb), `.stage.${process.pid}`);
    put(join(dir, 'plan'), fake(cksum(rec), '1:1', [
      `file put rw-r--r-- ${cksum(Buffer.from('x\n'))} - ${stray}`,
      'd .contexture/extensions/modules/stray',
    ]));
    const again = await install(sb);
    expect(again.code, again.stderr).toBe(0);
    expect(again.stderr).toContain(`settled the dead run of '${PKG}' (pid ${process.pid}): the record had not landed, so the overlay was rolled back`);
    expect(existsSync(join(sb, stray)), 'the stray stands').toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/modules/stray')), 'the folder the run made stands').toBe(false);
    expect(stages(sb)).toEqual([]);
    expect(existsSync(recordPath(sb, PKG))).toBe(true);
    recordConsistent(sb);
    put(join(dir, 'plan'), fake('2:2', '3:3', []));
    const refused = await install(sb);
    expect(refused.code, refused.stderr).toBe(2);
    expect(refused.stderr).toContain("cannot be settled: its record reads neither the state before the run nor the state it would have landed");
    expect(stages(sb), 'the unsettleable stage is kept').toEqual([`.stage.${process.pid}`]);
    rmSync(dir, { recursive: true, force: true });
  });
});
