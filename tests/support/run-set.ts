// Runs one named set from tests/sets.ts: the fast set (one vitest run, parallel) or the heavy set
// (one entry at a time, one test at a time). test:fast and test:heavy in package.json are the
// scripts; each guards with the set's exit code and names the set's wall through the timing reporter.
// Every run prints its set wall line (set: fast rc=<code> wall=<s> s or set: heavy entries=<n>
// rc=<code> wall=<s> s) and, when CTX_TEST_CALL_LOG names a folder, writes wall.txt there; the
// time is printed and gates nothing. --ceiling[=<dir>] sets CTX_TEST_CALL_LOG (default
// .contexture/tmp/release-gate/<set>, cleaned of an earlier run's log files), runs the set, then
// runs the ceiling check on that log and propagates its exit code (a red set keeps its own code).
import { spawnSync } from 'node:child_process';
import { mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';
import { HEAVY, FAST_PROJECTS, heavyCasePatterns, heavyFiles } from '../sets';

const tests = fileURLToPath(new URL('..', import.meta.url));
const workspace = resolve(tests, '..');
const vitest = `${tests}node_modules/.bin/vitest`;
const escape = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const prerelease = process.env.VITEST_PRERELEASE === '1';

let invocationEnv: NodeJS.ProcessEnv | undefined;

const run = (args: readonly string[]): number => {
  const r = spawnSync(vitest, [...args], { cwd: tests, encoding: 'utf8', stdio: 'inherit', env: invocationEnv });
  if (r.error) throw r.error;
  return r.status ?? 1;
};

const argv = process.argv.slice(2);
const mode = argv[0];
let ceilingDir: string | null = null;
for (const arg of argv.slice(1)) {
  if (arg === '--ceiling') ceilingDir = join(workspace, '.contexture', 'tmp', 'release-gate', mode ?? '');
  else if (arg.startsWith('--ceiling=')) {
    const value = arg.slice('--ceiling='.length);
    ceilingDir = value === '' ? join(workspace, '.contexture', 'tmp', 'release-gate', mode ?? '') : resolve(workspace, value);
  }
}

// a fresh log folder for a ceiling run: an earlier run's worker files, wall and blobs would be
// counted with this run's, so the log layout inside the named folder is removed before the set
// starts; anything else the folder holds is left alone
const cleanLog = (dir: string): void => {
  mkdirSync(dir, { recursive: true });
  for (const name of readdirSync(dir)) {
    if (/^worker-.*\.jsonl$/.test(name) || name === 'wall.txt' || name === 'blobs' || name === 'storage') {
      rmSync(join(dir, name), { recursive: true, force: true });
    }
  }
};

if (ceilingDir !== null) {
  cleanLog(ceilingDir);
  process.env.CTX_TEST_CALL_LOG = ceilingDir;
  invocationEnv = { ...process.env, CTX_TEST_CALL_LOG: ceilingDir };
}
// the prerelease gate's two logged sets each collect the rule coverage reporter's part, and the
// fast set clears the previous gate's parts before it starts; the report step merges them
if (prerelease) {
  invocationEnv = { ...(invocationEnv ?? process.env), VITEST_RULES_ACCUMULATE: '1' };
}

const printWall = (line: string, seconds: string): void => {
  process.stdout.write(`${line}\n`);
  const dir = process.env.CTX_TEST_CALL_LOG;
  if (dir === undefined || dir === '') return;
  try {
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, 'wall.txt'), `${seconds}\n`);
  } catch {
    // the time is printed and gates nothing
  }
};

const ceilingCheck = (setCode: number): number => {
  const dir = process.env.CTX_TEST_CALL_LOG ?? '';
  const set = mode === 'fast' ? 'everyday' : 'release';
  const r = spawnSync('bun', [join(tests, 'support', 'ceiling.ts'), '--check', `--set=${set}`, `--log=${dir}`], {
    cwd: workspace,
    stdio: 'inherit',
  });
  if (r.error) throw r.error;
  const check = r.status ?? 1;
  return setCode !== 0 ? setCode : check;
};

const finish = (setCode: number, wallLine: string, seconds: string): never => {
  printWall(wallLine, seconds);
  const code = ceilingDir !== null ? ceilingCheck(setCode) : setCode;
  process.exit(code);
};

if (mode === 'fast') {
  if (prerelease) rmSync(join(tests, '.reports', 'rules-runs'), { recursive: true, force: true });
  const whole = heavyFiles();
  const cases = heavyCasePatterns();
  const exclude = whole.flatMap((f) => ['--exclude', f]);
  const names = cases.length > 0 ? ['-t', `^(?!.*(?:${cases.map(escape).join('|')})).*$`] : [];
  const projects = FAST_PROJECTS.flatMap((p) => ['--project', p]);
  process.stdout.write(`fast: ${FAST_PROJECTS.length} projects, ${whole.length} heavy files out, ${cases.length} heavy case patterns out\n`);
  const started = performance.now();
  const code = run(['run', ...projects, ...exclude, ...names]);
  const wall = ((performance.now() - started) / 1000).toFixed(2);
  finish(code, `set: fast rc=${code} wall=${wall} s`, wall);
} else if (mode === 'heavy') {
  const only = argv.slice(1).find((a) => a.startsWith('--only='))?.slice('--only='.length);
  const entries = only === undefined ? HEAVY : HEAVY.filter((e) => e.file.includes(only));
  if (entries.length === 0) {
    process.stderr.write(`heavy: no entry names ${only}\n`);
    process.exit(2);
  }
  process.stdout.write(`heavy: ${entries.length} of ${HEAVY.length} entries, one at a time\n`);
  const started = performance.now();
  let code = 0;
  for (const entry of entries) {
    const args = ['run', '--project', entry.project, '--no-file-parallelism', '--maxConcurrency', '1', entry.file];
    if (entry.cases !== undefined) args.push('-t', entry.cases.map(escape).join('|'));
    const label = entry.cases === undefined ? 'the whole file' : `${entry.cases.length} case patterns`;
    process.stdout.write(`heavy: ${entry.file} (${label}) ${entry.why}\n`);
    code = run(args);
    if (code !== 0) {
      process.stdout.write(`heavy: red at ${entry.file}, stopping before ${entry.file}'s successors\n`);
      break;
    }
  }
  const wall = ((performance.now() - started) / 1000).toFixed(2);
  finish(code, `set: heavy entries=${entries.length} rc=${code} wall=${wall} s`, wall);
} else {
  process.stderr.write('usage: bun support/run-set.ts fast|heavy [--only=<file part>] [--ceiling[=<dir>]]\n');
  process.exit(2);
}
