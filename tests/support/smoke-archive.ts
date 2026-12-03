// bun run smoke:archive <archive> [--scratch=<dir>] [--plant=<step>]: the archive smoke every
// platform's release job runs: install.sh --from the archive under bash into a scratch folder,
// then the installed ctx answers --version and compose --check, a unit's bootstrap, record and
// audit, a store container with a put and a get, a batch through the placed driver, two
// concurrent writers of 25 records each into one unit, and ctx run of a shebang script (and of
// a .cmd on Windows); every exit code is read. --plant=<step> breaks that step's input and
// expects the smoke to read red there, so the checker itself is proven to discriminate.
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { RECORD_ROOT } from './drawer';
import { ROOT } from './root';

const WINDOWS = process.platform === 'win32';
// a path handed to bash goes in with forward slashes; MSYS tools read a drive path that way
const shPath = (p: string): string => (WINDOWS ? p.replace(/\\/g, '/') : p);

type Run = { code: number | null; stdout: string; stderr: string; error?: Error };

const run = (cmd: string, args: readonly string[], opts: { cwd?: string; input?: string } = {}): Run => {
  const r = spawnSync(cmd, args, { cwd: opts.cwd, input: opts.input, encoding: 'utf8', env: cleanEnv() });
  return { code: r.status, stdout: r.stdout ?? '', stderr: r.stderr ?? '', error: r.error };
};

// every CTX_ variable the calling workspace exports is dropped, so the installed binary cannot
// inherit a drawer
function cleanEnv(): Record<string, string> {
  const e: Record<string, string> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (v !== undefined && !k.startsWith('CTX_')) e[k] = v;
  }
  return e;
}

function ok(r: Run, what: string): Run {
  if (r.error) throw new Error(`${what}: ${r.error.message}`);
  if (r.code !== 0) throw new Error(`${what} rc ${r.code}: ${(r.stderr || r.stdout).trim()}`);
  return r;
}

const versionOf = (): string => readFileSync(join(ROOT, 'base/AGENTS.md'), 'utf8').match(/^# contexture v([^:]+):/)?.[1] ?? '';

async function main(): Promise<void> {
  const argv = process.argv.slice(2);
  const archiveArg = argv.find((a) => !a.startsWith('--'));
  if (!archiveArg) {
    console.error('usage: bun run smoke:archive <archive> [--scratch=<dir>] [--plant=<step>]');
    process.exit(1);
  }
  const archive = resolve(archiveArg);
  const scratchArg = argv.find((a) => a.startsWith('--scratch='))?.slice('--scratch='.length);
  const plant = argv.find((a) => a.startsWith('--plant='))?.slice('--plant='.length);
  const base = resolve(scratchArg ?? tmpdir());
  mkdirSync(base, { recursive: true });
  const ws = mkdtempSync(join(base, 'smoke-'));
  const ctx = join(ws, WINDOWS ? '.contexture/ctx.exe' : '.contexture/ctx');
  const driverResolver = join(ws, `.contexture/storage/scripts/driver-resolver${WINDOWS ? '.exe' : ''}`);
  const steps: [string, () => void | Promise<void>][] = [];

  steps.push([
    'install',
    () => {
      const from = plant === 'install' ? join(ws, 'no-such.tar.gz') : archive;
      ok(run('bash', [shPath(join(ROOT, 'install.sh')), `--from=${shPath(from)}`, `--dir=${shPath(ws)}`, '--non-interactive'], { cwd: ws }), 'install.sh --from');
      if (!existsSync(ctx)) throw new Error(`the archive placed no ${ctx}`);
    },
  ]);

  steps.push([
    'version',
    () => {
      if (plant === 'version') {
        if (WINDOWS) renameSync(ctx, `${ctx}.off`);
        else chmodSync(ctx, 0o644);
      }
      const r = ok(run(ctx, ['--version'], { cwd: ws }), 'ctx --version');
      const want = `ctx ${versionOf()}`;
      if (r.stdout.trim() !== want) throw new Error(`ctx --version said ${JSON.stringify(r.stdout.trim())}, wanted ${JSON.stringify(want)}`);
    },
  ]);

  steps.push([
    'compose',
    () => {
      if (plant === 'compose') appendFileSync(join(ws, 'AGENTS.generated.md'), '\nstale\n');
      ok(run(ctx, ['compose', '--check'], { cwd: ws }), 'ctx compose --check');
    },
  ]);

  steps.push([
    'bootstrap',
    () => {
      ok(run(ctx, ['unit', 'bootstrap', 'smoke', 'the archive smoke workspace'], { cwd: ws }), 'ctx unit bootstrap');
    },
  ]);

  steps.push([
    'record',
    () => {
      ok(run(ctx, ['unit', 'record', 'smoke', '--what=the archive smoke writes its first record'], { cwd: ws }), 'ctx unit record');
    },
  ]);

  steps.push([
    'audit',
    () => {
      if (plant === 'audit') {
        appendFileSync(join(ws, RECORD_ROOT, 'smoke', 'journal.md'), '\n@entry 2026-12-01-event-plant\n  WHAT: "a planted closer"\n  CLOSES: no-such-entry (done: nothing)\n');
      }
      ok(run(ctx, ['unit', 'audit', 'smoke'], { cwd: ws }), 'ctx unit audit');
    },
  ]);

  steps.push([
    'store',
    () => {
      if (plant === 'store') {
        ok(run(ctx, ['store', 'put', 'containers/smoke', '--description=a planted container', '--minting=given', '--add-fields=body: required line'], { cwd: ws }), 'the planted declaration');
      }
      ok(run(ctx, ['store', 'put', 'containers/smoke', '--description=the archive smoke container', '--minting=given', '--add-fields=body: required line'], { cwd: ws }), 'ctx store put containers/smoke');
      ok(run(ctx, ['store', 'put', 'smoke/first', '--body=one'], { cwd: ws }), 'ctx store put smoke/first');
      const r = ok(run(ctx, ['store', 'get', 'smoke/first'], { cwd: ws }), 'ctx store get smoke/first');
      if (!r.stdout.includes('one')) throw new Error(`the record read back ${JSON.stringify(r.stdout)}`);
    },
  ]);

  steps.push([
    'batch',
    () => {
      const key = plant === 'batch' ? 'smoke//a' : 'smoke/a';
      const payload = `action=put\nkey=${key}\nvalue_b64=${Buffer.from('batch one\n').toString('base64')}\n`;
      ok(run(driverResolver, ['store.batch', 'store'], { cwd: ws, input: payload }), 'the placed driver store.batch');
      const r = ok(run(driverResolver, ['store.get', 'store', 'smoke/a'], { cwd: ws }), 'the placed driver store.get');
      if (r.stdout !== 'batch one\n') throw new Error(`the batch wrote ${JSON.stringify(r.stdout)}`);
    },
  ]);

  steps.push([
    'writers',
    async () => {
      const unit = plant === 'writers' ? 'absent' : 'smoke';
      const series = (label: string): Promise<number> =>
        new Promise((done) => {
          const script = 'i=0; while [ $i -lt 25 ]; do "$1" unit record "$2" --group=writers --what="$3 $i" || exit 1; i=$((i+1)); done';
          const c = spawn('sh', ['-c', script, 'sh', ctx, unit, label], { cwd: ws, env: cleanEnv(), stdio: 'ignore' });
          c.on('exit', (code) => done(code ?? 1));
          c.on('error', () => done(1));
        });
      const [a, b] = await Promise.all([series('writer-a'), series('writer-b')]);
      if (a !== 0 || b !== 0) throw new Error(`a writer pair ended rc ${a} and ${b}`);
      const list = ok(run(ctx, ['unit', 'entry', 'list', 'smoke', '--group=writers', '--json'], { cwd: ws }), 'ctx unit entry list');
      const held = (JSON.parse(list.stdout) as { entries?: unknown[] }).entries?.length ?? 0;
      if (held !== 50) throw new Error(`the concurrent writers left ${held} of 50 records`);
      ok(run(ctx, ['unit', 'audit', 'smoke'], { cwd: ws }), 'ctx unit audit after the writers');
    },
  ]);

  steps.push([
    'extension',
    () => {
      const info = ok(run(ctx, ['extension', 'info', 'toolchain-filters'], { cwd: ws }), 'ctx extension info toolchain-filters');
      if (!info.stdout.includes('toolchain-filters')) throw new Error(`info said ${JSON.stringify(info.stdout)}`);
      ok(run(ctx, ['extension', 'install', 'toolchain-filters'], { cwd: ws }), 'ctx extension install toolchain-filters');
    },
  ]);

  steps.push([
    'filter',
    () => {
      const errors = Array.from({ length: 25 }, (_, i) => `error: planted ${i + 1}`).join('\\n');
      const r = ok(run(ctx, ['run', '--filter=compiler-errors', 'sh', '-c', `printf '${errors}\\n'`], { cwd: ws }), 'ctx run with a module filter');
      if (!r.stdout.includes('elided 5 additional errors')) throw new Error(`the filter did not cap the cascade: ${JSON.stringify(r.stdout.slice(0, 200))}`);
      if (r.stdout.includes('error: planted 25')) throw new Error('the raw stream passed through, so the filter did not run');
    },
  ]);

  steps.push([
    'run',
    () => {
      const script = join(ws, 'smoke.sh');
      if (plant === 'run') writeFileSync(script, '#!/no/such/interp\necho never\n');
      else writeFileSync(script, '#!/bin/sh\necho ran\n');
      chmodSync(script, 0o755);
      const r = ok(run(ctx, ['run', script], { cwd: ws }), 'ctx run of a shebang script');
      if (!r.stdout.includes('ran')) throw new Error(`ctx run said ${JSON.stringify(r.stdout)}`);
      if (!WINDOWS) {
        console.log('smoke: the .cmd half runs on Windows only, skipped here');
        return;
      }
      const cmd = join(ws, 'smoke.cmd');
      writeFileSync(cmd, '@echo cmdy\r\n@exit /b 0\r\n');
      const c = ok(run(ctx, ['run', cmd], { cwd: ws }), 'ctx run of a .cmd');
      if (!c.stdout.includes('cmdy')) throw new Error(`ctx run of a .cmd said ${JSON.stringify(c.stdout)}`);
    },
  ]);

  let failed: { step: string; message: string } | null = null;
  for (const [name, work] of steps) {
    try {
      await work();
      console.log(`smoke: ${name} ok`);
    } catch (e) {
      failed = { step: name, message: (e as Error).message };
      break;
    }
  }
  if (plant) {
    if (!failed) {
      console.error(`smoke: the plant in ${plant} did not read red`);
      process.exit(1);
    }
    if (failed.step !== plant) {
      console.error(`smoke: the plant in ${plant} read red at ${failed.step} instead: ${failed.message}`);
      process.exit(1);
    }
    console.log(`smoke: the plant in ${plant} read red: ${failed.message}`);
    process.exit(0);
  }
  if (failed) {
    console.error(`smoke: ${failed.step}: ${failed.message}`);
    process.exit(1);
  }
  console.log(`smoke: all ${steps.length} steps green in ${ws}`);
}

main().catch((e) => {
  console.error(`smoke: ${(e as Error).message}`);
  process.exit(1);
});
