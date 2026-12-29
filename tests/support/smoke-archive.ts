// bun run smoke:archive <bare asset> [--scratch=<dir>] [--triple=<triple>] [--plant=<step>]: the
// release smoke every platform's release job runs. It stages the bare asset with its SHA256SUMS,
// runs install.sh --from into a scratch bin, runs ctx init, then boots the loader, a unit's
// ctx unit begin, ctx unit note add, and ctx unit check, a store container with a put and a get, a batch through the
// placed driver, two concurrent writers of 25 records each into one unit, an extension install,
// and ctx run of a shebang script; every exit code is read. On Windows this smoke proves the
// installer and --version; the workspace half runs in the hosted Windows vitest rows, where the
// base and engine projects carry the init, migrate and lookup cases. --plant=<step> breaks that
// step's input and expects the smoke to read red there, so the checker itself is proven to
// discriminate.
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, chmodSync, copyFileSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { RECORD_ROOT } from './drawer';
import { ROOT } from './root';

const WINDOWS = process.platform === 'win32';
const EXE = WINDOWS ? '.exe' : '';
// a path handed to bash goes in with forward slashes; MSYS tools read a drive path that way
const shPath = (p: string): string => (WINDOWS ? p.replace(/\\/g, '/') : p);

type Run = { code: number | null; stdout: string; stderr: string; error?: Error };

const run = (cmd: string, args: readonly string[], opts: { cwd?: string; input?: string; env?: Record<string, string> } = {}): Run => {
  const r = spawnSync(cmd, args, { cwd: opts.cwd, input: opts.input, encoding: 'utf8', env: { ...cleanEnv(), ...opts.env } });
  return { code: r.status, stdout: r.stdout ?? '', stderr: r.stderr ?? '', error: r.error };
};

// every CTX_ variable the calling workspace exports is dropped, so the installed binary cannot
// inherit a drawer; the smoke's own run root is the ceiling, so a scratch inside a checkout that
// sits under a live drawer never walks into it
let CEILING = '';
function cleanEnv(): Record<string, string> {
  const e: Record<string, string> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (v !== undefined && !k.startsWith('CTX_')) e[k] = v;
  }
  if (CEILING) e.CTX_CEILING_DIRECTORIES = CEILING;
  return e;
}

function ok(r: Run, what: string): Run {
  if (r.error) throw new Error(`${what}: ${r.error.message}`);
  if (r.code !== 0) throw new Error(`${what} rc ${r.code}: ${(r.stderr || r.stdout).trim()}`);
  return r;
}

const versionOf = (): string => readFileSync(join(ROOT, 'base/AGENTS.md'), 'utf8').match(/^# contexture v([^:]+):/)?.[1] ?? '';

// the triple the asset names, so install.sh finds it under its platform name; a binary built
// here is named ctx, so the host's uname decides instead
function hostTriple(): string {
  const [s, m] = [run('uname', ['-s']).stdout.trim(), run('uname', ['-m']).stdout.trim()];
  if (s === 'Darwin' && m === 'arm64') return 'aarch64-apple-darwin';
  if (s === 'Darwin' && m === 'x86_64') return 'x86_64-apple-darwin';
  if (s === 'Linux' && m === 'x86_64') return 'x86_64-unknown-linux-musl';
  if (s === 'Linux' && (m === 'aarch64' || m === 'arm64')) return 'aarch64-unknown-linux-musl';
  const msys = /^(MINGW|MSYS|CYGWIN)/.test(s);
  if (msys && m === 'x86_64') return 'x86_64-pc-windows-msvc';
  if (msys && (m === 'aarch64' || m === 'arm64')) return 'aarch64-pc-windows-msvc';
  return '';
}

// the triple the bare asset's file name carries (contexture-<triple>[.exe]); empty for a binary
// built here named ctx, where the host's uname decides instead
function assetTriple(asset: string, named: string | undefined): string {
  if (named) return named;
  return /^contexture-(.+?)(?:\.exe)?$/.exec(basename(asset))?.[1] ?? '';
}

function sha256(file: string): string {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}

function extension(dir: string): void {
  mkdirSync(join(dir, '.contexture/extensions/modules/smoke/help'), { recursive: true });
  mkdirSync(join(dir, '.contexture/extensions/modules/smoke/scripts'), { recursive: true });
  writeFileSync(join(dir, 'manifest'), '# summary: the release smoke extension\n# version: 0.0.1\n# kind: feature\n# needs: sh\n# part: module modules/smoke\n');
  writeFileSync(join(dir, '.contexture/extensions/modules/smoke/module'), '# summary: the release smoke module\n# command: hello scripts/hello\n');
  writeFileSync(join(dir, '.contexture/extensions/modules/smoke/help/hello'), 'usage: ctx smoke hello\nprints the smoke extension\'s one line\n');
  writeFileSync(join(dir, '.contexture/extensions/modules/smoke/scripts/hello'), '#!/bin/sh\necho smoke-extension-ok\n', { mode: 0o755 });
}

async function main(): Promise<void> {
  const argv = process.argv.slice(2);
  const assetArg = argv.find((a) => !a.startsWith('--'));
  if (!assetArg) {
    console.error('usage: bun run smoke:archive <bare asset> [--scratch=<dir>] [--triple=<triple>] [--plant=<step>]');
    process.exit(1);
  }
  const asset = resolve(assetArg);
  const scratchArg = argv.find((a) => a.startsWith('--scratch='))?.slice('--scratch='.length);
  const namedTriple = argv.find((a) => a.startsWith('--triple='))?.slice('--triple='.length);
  const plant = argv.find((a) => a.startsWith('--plant='))?.slice('--plant='.length);
  // the asset's own triple, when its file name carries one, is handed to install.sh as
  // CTX_PLATFORM: an x64 Git Bash on an arm64 Windows runner answers uname -m x86_64 while the
  // workflow handed it the aarch64 asset, so the uname pick would look for the wrong bare file
  const declared = assetTriple(asset, namedTriple);
  const triple = declared || hostTriple();
  if (!triple) {
    console.error(`smoke: cannot name the asset's platform; pass --triple=<triple> (${basename(asset)})`);
    process.exit(1);
  }
  const base = resolve(scratchArg ?? join(ROOT, '.contexture/tmp'));
  mkdirSync(base, { recursive: true });
  const runRoot = mkdtempSync(join(base, 'smoke-'));
  CEILING = runRoot;
  const assets = join(runRoot, 'assets');
  const bin = join(runRoot, 'bin');
  const ws = join(runRoot, 'workspace');
  const ext = join(runRoot, 'extension');
  mkdirSync(assets, { recursive: true });
  mkdirSync(ws, { recursive: true });
  const ctx = join(bin, `ctx${EXE}`);
  const resolver = join(ws, `.contexture/storage/scripts/driver-resolver${EXE}`);
  const steps: [string, () => void | Promise<void>][] = [];

  const stageAssets = (): void => {
    const named = join(assets, `contexture-${triple}${EXE}`);
    if (plant === 'install') {
      writeFileSync(named, 'not the asset\n');
      writeFileSync(join(assets, 'SHA256SUMS'), `${sha256(resolve(asset))}  contexture-${triple}${EXE}\n`);
      return;
    }
    copyFileSync(asset, named);
    chmodSync(named, 0o755);
    writeFileSync(join(assets, 'SHA256SUMS'), `${sha256(named)}  contexture-${triple}${EXE}\n`);
  };

  steps.push([
    'install',
    () => {
      if (!existsSync(asset)) throw new Error(`the asset is absent: ${asset}`);
      stageAssets();
      ok(run('bash', [shPath(join(ROOT, 'install.sh')), `--from=${shPath(assets)}`, `--bin-dir=${shPath(bin)}`], { cwd: runRoot, env: declared ? { CTX_PLATFORM: declared } : {} }), 'install.sh --from');
      if (!existsSync(ctx)) throw new Error(`the installer placed no ${ctx}`);
    },
  ]);

  steps.push([
    'version',
    () => {
      if (plant === 'version') {
        if (WINDOWS) renameSync(ctx, `${ctx}.off`);
        else chmodSync(ctx, 0o644);
      }
      const r = ok(run(ctx, ['--version'], { cwd: runRoot }), 'ctx --version');
      const want = `ctx ${versionOf()}`;
      if (r.stdout.trim() !== want) throw new Error(`ctx --version said ${JSON.stringify(r.stdout.trim())}, wanted ${JSON.stringify(want)}`);
    },
  ]);

  if (!WINDOWS) {
    steps.push([
      'init',
      () => {
        if (plant === 'init') {
          mkdirSync(join(ws, '.contexture'), { recursive: true });
          writeFileSync(join(ws, '.contexture/ctx'), '');
        }
        ok(run(ctx, ['init', '--non-interactive', '--extensions=none', `--dir=${ws}`], { cwd: runRoot }), 'ctx init');
        const loader = readFileSync(join(ws, 'AGENTS.md'), 'utf8');
        if (!loader.includes('ctx compose')) throw new Error('the loader does not say ctx compose');
        const config = readFileSync(join(ws, '.contexture/config'), 'utf8');
        if (!config.includes('record.format: 2')) throw new Error(`the configuration holds no record.format 2: ${JSON.stringify(config)}`);
        if (!config.includes('catalog.official: ahmetegesel/contexture/extensions@')) throw new Error('the configuration holds no official catalog pin');
        if (existsSync(join(ws, '.contexture/ctx'))) throw new Error('the machine drawer carries an engine entry');
        for (const link of [
          '.contexture/storage/scripts/driver-resolver',
          '.contexture/storage/scripts/store-data',
          '.contexture/storage/scripts/store-clear',
          '.contexture/storage/scripts/store-move',
          '.contexture/storage/scripts/driver-behavior',
          '.contexture/storage/drivers/posix/driver',
          '.contexture/modules/unit/scripts/data',
        ]) {
          const st = lstatSync(join(ws, link));
          if (!st.isSymbolicLink()) throw new Error(`${link} is no link to the running binary`);
        }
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
      'unit-begin',
      () => {
        ok(run(ctx, ['unit', 'begin', 'smoke', '--objective=the release smoke workspace'], { cwd: ws }), 'ctx unit begin');
      },
    ]);

    steps.push([
      'unit-note-add',
      () => {
        ok(run(ctx, ['unit', 'note', 'add', 'smoke', '--what=the release smoke writes its first record'], { cwd: ws }), 'ctx unit note add');
      },
    ]);

    steps.push([
      'unit-check',
      () => {
        if (plant === 'unit-check') {
          const planted = join(ws, RECORD_ROOT, 'smoke', 'note', 'bad.md');
          mkdirSync(dirname(planted), { recursive: true });
          writeFileSync(planted, 'text: "a planted bad record"\n');
        }
        ok(run(ctx, ['unit', 'check', 'smoke'], { cwd: ws }), 'ctx unit check');
      },
    ]);

    steps.push([
      'store',
      () => {
        if (plant === 'store') {
          ok(run(ctx, ['store', 'put', 'containers/smoke', '--description=a planted container', '--minting=given', '--add-fields=body: required line'], { cwd: ws }), 'the planted declaration');
        }
        ok(run(ctx, ['store', 'put', 'containers/smoke', '--description=the release smoke container', '--minting=given', '--add-fields=body: required line'], { cwd: ws }), 'ctx store put containers/smoke');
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
        ok(run(resolver, ['store.batch', 'store'], { cwd: ws, input: payload }), 'the placed driver store.batch');
        const r = ok(run(resolver, ['store.get', 'store', 'smoke/a'], { cwd: ws }), 'the placed driver store.get');
        if (r.stdout !== 'batch one\n') throw new Error(`the batch wrote ${JSON.stringify(r.stdout)}`);
      },
    ]);

    steps.push([
      'writers',
      async () => {
        const unit = plant === 'writers' ? 'absent' : 'smoke';
        const series = (label: string): Promise<number> =>
          new Promise((done) => {
            const script = 'i=0; while [ $i -lt 25 ]; do "$1" unit note add "$2" --what="$3 $i" || exit 1; i=$((i+1)); done';
            const c = spawn('sh', ['-c', script, 'sh', ctx, unit, label], { cwd: ws, env: cleanEnv(), stdio: 'ignore' });
            c.on('exit', (code) => done(code ?? 1));
            c.on('error', () => done(1));
          });
        const [a, b] = await Promise.all([series('writer-a'), series('writer-b')]);
        if (a !== 0 || b !== 0) throw new Error(`a writer pair ended rc ${a} and ${b}`);
        let load = '';
        for (let page = 1; page <= 10; page++) {
          const r = ok(run(ctx, ['unit', 'load', 'smoke', ...(page === 1 ? [] : [String(page)])], { cwd: ws }), 'ctx unit load');
          load += r.stdout;
          if (load.includes('LOAD COMPLETE')) break;
        }
        if (!load.includes('LOAD COMPLETE')) throw new Error('the load after the writers did not complete');
        const held = load.match(/^  note n/gm)?.length ?? 0;
        if (held !== 51) throw new Error(`the concurrent writers left ${held} of 51 notes`);
        ok(run(ctx, ['unit', 'check', 'smoke'], { cwd: ws }), 'ctx unit check after the writers');
      },
    ]);

    steps.push([
      'extension',
      () => {
        if (plant === 'extension') {
          ok(run(ctx, ['extension', 'install', join(runRoot, 'absent-extension')], { cwd: ws }), 'the planted absent extension');
          return;
        }
        extension(ext);
        ok(run(ctx, ['extension', 'install', ext], { cwd: ws }), 'ctx extension install');
        const r = ok(run(ctx, ['smoke', 'hello'], { cwd: ws }), 'ctx smoke hello');
        if (!r.stdout.includes('smoke-extension-ok')) throw new Error(`the extension said ${JSON.stringify(r.stdout)}`);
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
      },
    ]);
  }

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
  if (WINDOWS && !failed) {
    console.log('smoke: the installer and --version are green; the workspace half runs in the hosted Windows vitest rows, so it is not run here');
  }
  if (plant) {
    if (!failed) {
      console.error(`smoke: the plant in ${plant} did not read red${WINDOWS && plant !== 'install' && plant !== 'version' ? ' (the step is Windows-deferred)' : ''}`);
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
  console.log(`smoke: all ${steps.length} steps green in ${runRoot}`);
}

main().catch((e) => {
  console.error(`smoke: ${(e as Error).message}`);
  process.exit(1);
});
