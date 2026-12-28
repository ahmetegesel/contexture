#!/usr/bin/env bun
// Timed read/write probes over a scratch copy of a format-1 workspace.
// Usage: bun one-wave/timings.ts <workspace-root> [--out=<file>] [--ctx=<binary>] [--runs=3]
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { dirname, join, relative, resolve } from 'node:path';

type Probe = {
  name: string;
  args: string[];
  // a write probe runs on a fresh copy of the scratch workspace so each run starts equal
  freshCopy?: boolean;
  // substitute {run} in args with the run number when needed
  runArgs?: (run: number) => string[];
};

const args = process.argv.slice(2);
const outArg = args.find((a) => a.startsWith('--out='));
const ctxArg = args.find((a) => a.startsWith('--ctx='));
const runsArg = args.find((a) => a.startsWith('--runs='));
const positional = args.filter((a) => !a.startsWith('--'));
if (positional.length !== 1) {
  console.error('usage: bun one-wave/timings.ts <workspace-root> [--out=<file>] [--ctx=<binary>] [--runs=3]');
  process.exit(1);
}
const root = resolve(positional[0]);
const ctxBin = ctxArg ? ctxArg.slice('--ctx='.length) : 'ctx';
const runCount = runsArg ? Number(runsArg.slice('--runs='.length)) : 3;
if (!Number.isInteger(runCount) || runCount < 1) {
  console.error('--runs must be a positive whole number');
  process.exit(1);
}

const probes: Probe[] = [
  { name: 'unit_load', args: ['unit', 'load', 'portable-runtime'] },
  { name: 'get_one_task', args: ['unit', 'get', 'unified-ecosystem/task/build-the-record-as-pieces'] },
  { name: 'unit_list', args: ['unit', 'list'] },
  { name: 'search', args: ['unit', 'search', 'record', '--limit=20'] },
  { name: 'refs_to', args: ['unit', 'refs-to', 'unit#unified-ecosystem/task/build-the-record-as-pieces'] },
  { name: 'docs_query', args: ['docs', 'query', 'workspace', 'the-record'] },
  {
    name: 'docs_write',
    args: ['docs', 'replace', 'workspace', 'store', '--old=The store module 1.2.0', '--new=The store module 1.2.0 timing probe', '--count=1'],
    freshCopy: true,
  },
];

let version = '';
try {
  version = execFileSync(ctxBin, ['--version'], { encoding: 'utf8' }).trim();
} catch {
  version = 'unknown';
}
let binary = ctxBin;
if (existsSync(ctxBin)) {
  binary = resolve(ctxBin);
}
let sha256 = '';
try {
  sha256 = createHash('sha256').update(readFileSync(binary)).digest('hex');
} catch {
  sha256 = '';
}

function runOne(probe: Probe, workspace: string, run: number) {
  const argv = probe.runArgs ? probe.runArgs(run) : probe.args;
  const start = process.hrtime.bigint();
  const res = spawnSync(ctxBin, argv, {
    cwd: workspace,
    encoding: 'utf8',
    env: { ...process.env, CTX_CEILING_DIRECTORIES: root },
    maxBuffer: 64 * 1024 * 1024,
  });
  const end = process.hrtime.bigint();
  const ms = Number(end - start) / 1e6;
  return {
    ms: Math.round(ms * 1000) / 1000,
    status: res.status,
    signal: res.signal,
  };
}

const results: Record<string, { runs_ms: number[]; median_ms: number; min_ms: number; max_ms: number; exit_codes: Array<number | null> }> = {};
const freshRoot = join(dirname(root), 'timing-fresh');

for (const probe of probes) {
  const times: number[] = [];
  const codes: Array<number | null> = [];
  for (let run = 1; run <= runCount; run++) {
    let workspace = root;
    if (probe.freshCopy) {
      const target = join(freshRoot, `${probe.name}-${run}`);
      rmSync(target, { recursive: true, force: true });
      cpSync(root, target, {
        recursive: true,
        filter: (src) => {
          const rel = relative(root, src).split('\\').join('/');
          return rel !== '.contexture/tmp' && !rel.startsWith('.contexture/tmp/');
        },
      });
      workspace = target;
    }
    const one = runOne(probe, workspace, run);
    times.push(one.ms);
    codes.push(one.status);
    if (probe.freshCopy) rmSync(workspace, { recursive: true, force: true });
  }
  const sorted = [...times].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  const median = sorted.length % 2 === 0 ? (sorted[mid - 1] + sorted[mid]) / 2 : sorted[mid];
  results[probe.name] = {
    runs_ms: times,
    median_ms: median,
    min_ms: sorted[0],
    max_ms: sorted[sorted.length - 1],
    exit_codes: codes,
  };
}

const output = {
  workspace: root,
  build: {
    binary: ctxBin,
    version,
    sha256,
  },
  runs: runCount,
  probes: results,
};
const text = `${JSON.stringify(output, null, 2)}\n`;
if (outArg) {
  const out = outArg.slice('--out='.length);
  mkdirSync(dirname(resolve(out)), { recursive: true });
  writeFileSync(out, text);
  process.stdout.write(`timings written: ${out}\n`);
} else {
  process.stdout.write(text);
}
