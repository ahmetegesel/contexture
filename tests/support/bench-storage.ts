// bun run bench:storage [--runs=<n>] <workspace>...: the storage benchmark. In each workspace
// ctx init made, with the machine ctx on the PATH or named by CTX_BIN, it seeds a unit with
// journal entries and a container with records, then times a unit load, a journal write, a 1000
// put store.batch through the driver resolver, ctx store search over the seeded container, and
// ctx unit search over the seeded unit, each the median of its runs, with the working folder at
// the workspace, so the lookup finds that workspace's drawer. It runs under bun on any host whose
// workspace answers its ctx; the numbers print as one table, a ratio column against the first
// workspace when more than one is given.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { performance } from 'node:perf_hooks';

const UNIT = 'bench';
const CONTAINER = 'benchnotes';
const ENTRIES = 60;
const RECORDS = 500;
const PUTS = 1000;
const NEEDLE = 'quartz';
const CTX = process.env.CTX_BIN ?? `ctx${process.platform === 'win32' ? '.exe' : ''}`;

type Call = { code: number; stdout: string; stderr: string; ms: number };

function call(ws: string, cmd: string, args: readonly string[], input = ''): Call {
  const tmp = join(ws, '.contexture', 'tmp');
  mkdirSync(tmp, { recursive: true });
  const t0 = performance.now();
  const r = spawnSync(cmd, args, { cwd: ws, input, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, env: { ...process.env, TMPDIR: tmp } });
  const ms = performance.now() - t0;
  return { code: r.status ?? 1, stdout: r.stdout ?? '', stderr: r.stderr ?? String(r.error ?? ''), ms };
}

const ctx = (ws: string, ...args: string[]): Call => call(ws, CTX, args);
const resolver = (ws: string, args: readonly string[], input: string): Call => call(ws, join(ws, '.contexture', 'storage', 'scripts', 'driver-resolver'), args, input);

function must(r: Call, what: string): Call {
  if (r.code !== 0) throw new Error(`${what} answered rc ${r.code}: ${r.stderr.trim()}`);
  return r;
}

const b64 = (s: string): string => Buffer.from(s).toString('base64');
const batch = (puts: readonly [key: string, value: string][]): string => puts.map(([k, v]) => `action=put\nkey=${k}\nvalue_b64=${b64(v)}\n`).join('');
const pad = (n: number): string => String(n).padStart(4, '0');

function seed(ws: string): void {
  if (!existsSync(join(ws, '.contexture', 'config'))) throw new Error(`${ws} holds no initialized drawer (.contexture/config); run ctx init there`);
  must(ctx(ws, 'unit', 'bootstrap', UNIT, 'the storage benchmark unit'), 'unit bootstrap');
  for (let i = 1; i <= ENTRIES; i++) {
    must(ctx(ws, 'unit', 'record', UNIT, `--what=seeded entry ${i}: a ${i % 7 === 0 ? NEEDLE : 'plain'} line of the benchmark journal`), 'unit record');
  }
  must(ctx(ws, 'store', 'put', `containers/${CONTAINER}`, '--description=benchmark notes', '--minting=given', '--add-fields=body: required block'), 'store put containers');
  const records = Array.from({ length: RECORDS }, (_, i): [string, string] => [`${CONTAINER}/n${pad(i + 1)}`, `body ::\n  note ${i + 1}, the first line\n  a ${i % 9 === 0 ? NEEDLE : 'plain'} second line\n`]);
  must(resolver(ws, ['store.batch', 'store'], batch(records)), 'the seeded records');
}

function median(xs: readonly number[]): number {
  const s = [...xs].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m]! : (s[m - 1]! + s[m]!) / 2;
}

type Measure = { name: string; run: (ws: string, i: number) => Call };

const MEASURES: Measure[] = [
  { name: 'unit load', run: (ws) => must(ctx(ws, 'unit', 'load', UNIT), 'unit load') },
  { name: 'journal write', run: (ws, i) => must(ctx(ws, 'unit', 'record', UNIT, `--what=timed entry ${i}`), 'unit record') },
  {
    name: `${PUTS} put store.batch`,
    run: (ws, i) => {
      const puts = Array.from({ length: PUTS }, (_, k): [string, string] => [`bench${i}/k${pad(k + 1)}`, `value ${k + 1} of run ${i}\n`]);
      const body = batch(puts);
      return must(resolver(ws, ['store.batch', 'store'], body), 'store.batch');
    },
  },
  { name: 'ctx store search', run: (ws) => must(ctx(ws, 'store', 'search', NEEDLE, `--container=${CONTAINER}`, '--limit=1000'), 'store search') },
  { name: 'ctx unit search', run: (ws) => must(ctx(ws, 'unit', 'search', NEEDLE, `--unit=${UNIT}`, '--limit=1000'), 'unit search') },
];

function main(argv: readonly string[]): void {
  const runs = Number(argv.find((a) => a.startsWith('--runs='))?.slice('--runs='.length) ?? '7');
  const spaces = argv.filter((a) => !a.startsWith('--')).map((a) => resolve(a));
  if (!spaces.length || !Number.isInteger(runs) || runs < 1) {
    process.stderr.write('usage: bun support/bench-storage.ts [--runs=<n>] <workspace>...\n');
    process.exit(1);
  }
  const results: number[][] = [];
  for (const ws of spaces) {
    seed(ws);
    results.push(
      MEASURES.map((m) => {
        m.run(ws, 0);
        return median(Array.from({ length: runs }, (_, i) => m.run(ws, i + 1).ms));
      }),
    );
  }
  const head = ['measure', ...spaces.map((s, j) => `${j}: ms`), ...spaces.slice(1).map((_, j) => `0/${j + 1}`)];
  const rows = MEASURES.map((m, i) => [m.name, ...results.map((r) => r[i]!.toFixed(1)), ...results.slice(1).map((r) => (results[0]![i]! / r[i]!).toFixed(1))]);
  process.stdout.write(`${spaces.map((s, j) => `${j}: ${s}`).join('\n')}\nmedian of ${runs} runs after one warm run\n`);
  for (const r of [head, ...rows]) process.stdout.write(`${r.join('\t')}\n`);
}

main(process.argv.slice(2));
