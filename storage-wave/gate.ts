#!/usr/bin/env bun
// The storage wave gate: chains the nine checks of the census blueprint and exits 0 only when
// all pass. Default paths: the closing task five logged sets under
// .contexture/tmp/storage-inside-the-process/closing-five/ and storage-wave/results/before.json.
// Check 3 is the library counter non-blind check; the exact library lines are pinned by check 2's
// storage-counter harness test, and step one's before.json/check-before keep the historical shim
// parity record.
import { spawnSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('..', import.meta.url)));
const SELF = fileURLToPath(import.meta.url);

interface SubCommand {
  id: string;
  name: string;
  cwd: string;
  cmds: string[][];
}

interface GateOptions {
  logFast: string;
  logHeavy: string;
  before: string;
  only: string[];
}

const defaultLogs = {
  fast: '.contexture/tmp/storage-inside-the-process/closing-five/log-fast',
  heavy: '.contexture/tmp/storage-inside-the-process/closing-five/log-heavy',
};

const gateChecks = (opts: GateOptions): SubCommand[] => [
  {
    id: '1',
    name: 'cargo ctx-storage count tests',
    cwd: ROOT,
    cmds: [['cargo', 'test', '--locked', '--manifest-path', 'base/Cargo.toml', '-p', 'ctx-storage', 'count']],
  },
  {
    id: '2',
    name: 'focused harness storage-counter test',
    cwd: join(ROOT, 'tests'),
    cmds: [['bun', 'run', 'test:harness', 'storage-counter']],
  },
  {
    id: '3',
    name: 'library counter non-blind check on the fast log',
    cwd: ROOT,
    cmds: [['bun', 'tests/support/counter-check.ts', opts.logFast]],
  },
  {
    id: '4',
    name: 'ceiling checks everyday and release',
    cwd: ROOT,
    cmds: [
      ['bun', 'tests/support/ceiling.ts', '--check', '--set=everyday', `--log=${opts.logFast}`],
      ['bun', 'tests/support/ceiling.ts', '--check', '--set=release', `--log=${opts.logHeavy}`],
    ],
  },
  {
    id: '5',
    name: 'closed-list scanner',
    cwd: ROOT,
    cmds: [['bun', 'tests/support/closed-list.ts']],
  },
  {
    id: '6',
    name: 'governance tests',
    cwd: join(ROOT, 'tests'),
    cmds: [['bun', 'run', 'test:governance']],
  },
  {
    id: '7',
    name: 'typecheck',
    cwd: join(ROOT, 'tests'),
    cmds: [['bun', 'run', 'typecheck']],
  },
  {
    id: '8',
    name: 'check-before',
    cwd: ROOT,
    cmds: [
      opts.before === join(ROOT, 'storage-wave/results/before.json')
        ? ['bun', 'storage-wave/check-before.ts']
        : ['bun', 'storage-wave/check-before.ts', `--before=${opts.before}`],
    ],
  },
  {
    id: '9',
    name: 'windows target check',
    cwd: join(ROOT, 'base'),
    cmds: [['cargo', 'check', '--all-targets', '--target', 'x86_64-pc-windows-msvc']],
  },
];

const displayCmd = (cmd: readonly string[]): string => cmd.map((a) => (/^[A-Za-z0-9_./:=#-]+$/.test(a) ? a : JSON.stringify(a))).join(' ');

const parseGateArgs = (argv: readonly string[]): GateOptions => {
  let logFast = defaultLogs.fast;
  let logHeavy = defaultLogs.heavy;
  let before = join(ROOT, 'storage-wave/results/before.json');
  const only: string[] = [];
  for (const arg of argv) {
    if (arg.startsWith('--log-fast=')) logFast = arg.slice('--log-fast='.length);
    else if (arg.startsWith('--log-heavy=')) logHeavy = arg.slice('--log-heavy='.length);
    else if (arg.startsWith('--before=')) before = resolve(ROOT, arg.slice('--before='.length));
    else if (arg.startsWith('--only=')) {
      for (const id of arg.slice('--only='.length).split(',')) if (id.trim() !== '') only.push(id.trim());
    } else {
      process.stderr.write('usage: bun storage-wave/gate.ts [--log-fast=<dir>] [--log-heavy=<dir>] [--before=<file>] [--only=<id>[,<id>...]] [--self-test]\n');
      process.exit(2);
    }
  }
  return { logFast, logHeavy, before, only };
};

const runGate = (opts: GateOptions): number => {
  const all = gateChecks(opts);
  const selected = opts.only.length === 0 ? all : all.filter((c) => opts.only.includes(c.id));
  if (selected.length === 0) {
    process.stderr.write(`gate: error: --only matched no check: ${opts.only.join(',')}\n`);
    return 2;
  }
  const failures: string[] = [];
  for (let i = 0; i < selected.length; i += 1) {
    const check = selected[i]!;
    process.stdout.write(`gate: [${i + 1}/${selected.length}] ${check.id} ${check.name}\n`);
    let rc = 0;
    for (const cmd of check.cmds) {
      process.stdout.write(`gate: run (cwd ${check.cwd === ROOT ? '.' : check.cwd.slice(ROOT.length + 1).split('\\').join('/')}): ${displayCmd(cmd)}\n`);
      const r = spawnSync(cmd[0]!, cmd.slice(1), { cwd: check.cwd, stdio: 'inherit', env: process.env });
      if (r.error) {
        process.stderr.write(`gate: cannot run ${displayCmd(cmd)}: ${r.error.message}\n`);
        rc = 1;
        break;
      }
      const status = r.status ?? 1;
      if (status !== 0) {
        rc = status;
        break;
      }
    }
    if (rc === 0) process.stdout.write(`gate: check ${check.id} ok\n`);
    else {
      process.stdout.write(`gate: check ${check.id} FAIL (rc=${rc})\n`);
      failures.push(check.id);
    }
  }
  if (failures.length === 0) {
    process.stdout.write(`gate: ok (${selected.length}/${selected.length} checks passed)\n`);
    return 0;
  }
  process.stdout.write(`gate: FAIL (${failures.length} of ${selected.length} checks failed: ${failures.join(',')})\n`);
  return 1;
};

const runSelfTest = (): number => {
  const scratch = join(ROOT, '.contexture/tmp/build-census-tools/gate-selftest');
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });
  const lines: string[] = [];
  let pass = true;
  const record = (name: string, green: boolean, detail: string): void => {
    lines.push(`gate self-test: ${name}: ${green ? 'green' : 'RED'} (${detail})`);
    if (!green) pass = false;
  };
  const opts: GateOptions = {
    logFast: defaultLogs.fast,
    logHeavy: defaultLogs.heavy,
    before: join(ROOT, 'storage-wave/results/before.json'),
    only: [],
  };
  const checks = gateChecks(opts);
  record('nine gate checks', checks.length === 9 && checks.map((c) => c.id).join(',') === '1,2,3,4,5,6,7,8,9', `checks=${checks.length} ids=${checks.map((c) => c.id).join(',')}`);
  const c1 = checks[0]!;
  const c3 = checks[2]!;
  const c4 = checks[3]!;
  const c8 = checks[7]!;
  const c9 = checks[8]!;
  record(
    'pinned commands and working folders',
    displayCmd(c1.cmds[0]!) === 'cargo test --locked --manifest-path base/Cargo.toml -p ctx-storage count' &&
      defaultLogs.fast === '.contexture/tmp/storage-inside-the-process/closing-five/log-fast' &&
      defaultLogs.heavy === '.contexture/tmp/storage-inside-the-process/closing-five/log-heavy' &&
      displayCmd(c3.cmds[0]!) === `bun tests/support/counter-check.ts ${defaultLogs.fast}` &&
      c4.cmds.length === 2 &&
      displayCmd(c4.cmds[0]!) === `bun tests/support/ceiling.ts --check --set=everyday --log=${defaultLogs.fast}` &&
      displayCmd(c4.cmds[1]!) === `bun tests/support/ceiling.ts --check --set=release --log=${defaultLogs.heavy}` &&
      displayCmd(c8.cmds[0]!) === 'bun storage-wave/check-before.ts' &&
      c9.cwd === join(ROOT, 'base') &&
      displayCmd(c9.cmds[0]!) === 'cargo check --all-targets --target x86_64-pc-windows-msvc',
    'cargo count, library counter non-blind check, ceiling sets on closing-five logs, check-before, windows target check',
  );
  const badBefore = join(scratch, 'bad-before.json');
  writeFileSync(badBefore, `${JSON.stringify({ schema: 'wrong' }, null, 2)}\n`);
  const red = spawnSync(process.execPath, [SELF, '--only=8', `--before=${badBefore}`], { cwd: ROOT, encoding: 'utf8' });
  record(
    'planted bad before.json makes gate read red',
    red.status === 1 && `${red.stdout ?? ''}${red.stderr ?? ''}`.includes('gate: FAIL') && `${red.stdout ?? ''}${red.stderr ?? ''}`.includes('check 8 FAIL'),
    `rc=${red.status} ${(red.stdout ?? '').trim().split('\n').slice(-1)[0] ?? ''}`,
  );
  for (const line of lines) process.stdout.write(`${line}\n`);
  return pass ? 0 : 1;
};

if (process.argv.includes('--self-test')) process.exit(runSelfTest());
process.exit(runGate(parseGateArgs(process.argv.slice(2))));
