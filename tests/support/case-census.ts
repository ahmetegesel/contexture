// Runs the case-attributed census: the 17 vitest projects under CTX_TEST_CASE_CENSUS=1 with one
// case at a time per file, reads the compact census lines each launch appends, and prints the
// candidate starting cases as TSV file and full title, followed by the hook rows. The raw census
// and the two TSV files stay in the run's scratch folder under .contexture/tmp; --out may name any
// folder under .contexture/tmp (a lane's scratch folder included), or CTX_TEST_CASE_CENSUS_DIR
// may name it when --out is absent, and a folder outside .contexture/tmp is refused.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { FAST_PROJECTS, HEAVY, PROJECTS, heavyCasePatterns, heavyFiles } from '../sets';
import { ROOT } from './root';

const tests = fileURLToPath(new URL('..', import.meta.url));
const vitest = `${tests}node_modules/.bin/vitest`;
export const TMP_ROOT = join(ROOT, '.contexture', 'tmp');
const SCRATCH_ROOT = join(TMP_ROOT, 'closed-list-instrument');
const escape = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

interface CensusRow {
  file: string;
  case: string;
  place: 'body' | 'hook';
  cmd: string;
}

interface RunRow {
  label: string;
  code: number;
  ms: number;
}

function usage(message?: string): never {
  if (message !== undefined) process.stderr.write(`case-census: ${message}\n`);
  process.stderr.write('usage: bun support/case-census.ts [--project=<name>[,<name>...]] [--file=<text>] [--out=<dir>]\n');
  process.exit(2);
}

export function censusOut(out: string | undefined, envDir: string | undefined, stamp: string): { dir?: string; error?: string } {
  const chosen = out !== undefined && out !== '' ? out : envDir !== undefined && envDir !== '' ? envDir : '';
  const dir = resolve(ROOT, chosen === '' ? join(SCRATCH_ROOT, 'census', `run-${stamp}`) : chosen);
  const inside = dir === TMP_ROOT || dir.startsWith(`${TMP_ROOT}${sep}`);
  if (!inside) return { error: `the census scratch must stay under ${relative(ROOT, TMP_ROOT).split(sep).join('/')}` };
  return { dir };
}

function parseArgs(argv: readonly string[]): { projects: string[]; file: string | undefined; out: string } {
  let projects: string[] = [];
  let file: string | undefined;
  let out: string | undefined;
  for (const arg of argv) {
    if (arg.startsWith('--project=')) {
      projects = arg.slice('--project='.length).split(',').filter((p) => p !== '');
    } else if (arg.startsWith('--file=')) {
      file = arg.slice('--file='.length);
    } else if (arg.startsWith('--out=')) {
      out = arg.slice('--out='.length);
    } else {
      usage(`unknown argument '${arg}'`);
    }
  }
  for (const p of projects) {
    if (!(PROJECTS as readonly string[]).includes(p)) usage(`unknown project '${p}'`);
  }
  const stamp = new Date().toISOString().replace(/[:.]/g, '-');
  const resolved = censusOut(out, process.env.CTX_TEST_CASE_CENSUS_DIR, stamp);
  if (resolved.error !== undefined || resolved.dir === undefined) usage(resolved.error ?? 'the census scratch path is unresolved');
  return { projects, file, out: resolved.dir };
}

function runVitest(label: string, args: readonly string[], env: NodeJS.ProcessEnv, runs: RunRow[]): number {
  const started = Date.now();
  const r = spawnSync(vitest, args, { cwd: tests, env, encoding: 'utf8', stdio: 'inherit' });
  if (r.error) throw r.error;
  const code = r.status ?? 1;
  runs.push({ label, code, ms: Date.now() - started });
  return code;
}

function parseCensus(text: string): { rows: CensusRow[]; calls: number } {
  const rows: CensusRow[] = [];
  let calls = 0;
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? '';
    if (line === '') continue;
    let value: unknown;
    try {
      value = JSON.parse(line);
    } catch {
      throw new Error(`census line ${i + 1} is not JSON: ${line}`);
    }
    if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new Error(`census line ${i + 1} is not an object`);
    const record = value as Record<string, unknown>;
    const file = record.file;
    const title = record.case;
    const place = record.place;
    const cmd = record.cmd;
    if (typeof file !== 'string' || file === '') throw new Error(`census line ${i + 1} has no file`);
    if (typeof title !== 'string' || title === '') throw new Error(`census line ${i + 1} has no case title`);
    if (place !== 'body' && place !== 'hook') throw new Error(`census line ${i + 1} has an unknown place: ${JSON.stringify(place)}`);
    if (typeof cmd !== 'string' || cmd === '') throw new Error(`census line ${i + 1} has no cmd`);
    rows.push({ file, case: title, place, cmd });
    calls += 1;
  }
  return { rows, calls };
}

function main(): void {
  const options = parseArgs(process.argv.slice(2));
  mkdirSync(options.out, { recursive: true });
  const censusPath = join(options.out, 'census.jsonl');
  // a fresh census for each run: a stale file would merge an earlier run's rows
  writeFileSync(censusPath, '');
  const env: NodeJS.ProcessEnv = { ...process.env, CTX_TEST_CASE_CENSUS: '1', CTX_TEST_CASE_CENSUS_FILE: censusPath };
  const runs: RunRow[] = [];

  if (options.projects.length > 0) {
    const selected = options.projects;
    const filter = options.file === undefined ? [] : [options.file];
    const args = ['run', ...selected.flatMap((p) => ['--project', p]), ...filter];
    const code = runVitest(`projects ${selected.join(',')}`, args, env, runs);
    if (code !== 0) {
      process.stderr.write(`census: project run failed with ${code}\n`);
      process.exit(code);
    }
  } else {
    // the fast pass: every fast project, the wholly heavy files and the heavy mixed-file cases
    // left out exactly as run-set.ts does; then every heavy entry on its own with concurrency 1
    const whole = heavyFiles();
    const cases = heavyCasePatterns();
    const exclude = whole.flatMap((f) => ['--exclude', f]);
    const names = cases.length > 0 ? ['-t', `^(?!.*(?:${cases.map(escape).join('|')})).*$`] : [];
    const fastArgs = ['run', ...FAST_PROJECTS.flatMap((p) => ['--project', p]), ...exclude, ...names];
    const fastCode = runVitest(`fast: ${FAST_PROJECTS.length} projects`, fastArgs, env, runs);
    if (fastCode !== 0) {
      process.stderr.write(`census: fast pass failed with ${fastCode}\n`);
      process.exit(fastCode);
    }
    for (const entry of HEAVY) {
      const args = ['run', '--project', entry.project, '--no-file-parallelism', '--maxConcurrency', '1', entry.file];
      if (entry.cases !== undefined) args.push('-t', entry.cases.map(escape).join('|'));
      const code = runVitest(`heavy ${entry.file}`, args, env, runs);
      if (code !== 0) {
        process.stderr.write(`census: heavy entry ${entry.file} failed with ${code}\n`);
        process.exit(code);
      }
    }
  }

  const text = existsSync(censusPath) ? readFileSync(censusPath, 'utf8') : '';
  let parsed: { rows: CensusRow[]; calls: number };
  try {
    parsed = parseCensus(text);
  } catch (e) {
    process.stderr.write(`census: ${(e as Error).message}\n`);
    process.exit(1);
  }
  const candidates = new Map<string, { file: string; title: string }>();
  const hooks = new Map<string, { file: string; title: string }>();
  for (const row of parsed.rows) {
    const target = row.place === 'body' ? candidates : hooks;
    const key = `${row.file}\t${row.case}`;
    if (!target.has(key)) target.set(key, { file: row.file, title: row.case });
  }
  const sortRows = (rows: Map<string, { file: string; title: string }>): { file: string; title: string }[] =>
    [...rows.values()].sort((a, b) => (a.file === b.file ? a.title.localeCompare(b.title) : a.file.localeCompare(b.file)));
  const candidateRows = sortRows(candidates);
  const hookRows = sortRows(hooks);
  const tsv = (rows: readonly { file: string; title: string }[]): string => rows.map((r) => `${r.file}\t${r.title}\n`).join('');
  writeFileSync(join(options.out, 'candidates.tsv'), tsv(candidateRows));
  writeFileSync(join(options.out, 'hook-rows.tsv'), tsv(hookRows));
  writeFileSync(join(options.out, 'runs.tsv'), runs.map((r) => `${r.label}\t${r.code}\t${r.ms}\n`).join(''));
  process.stderr.write(`census: ${parsed.calls} launch calls, ${candidateRows.length} candidate starts, ${hookRows.length} hook rows; raw=${censusPath} out=${options.out}\n`);
  process.stdout.write(tsv(candidateRows));
  process.stdout.write(tsv(hookRows));
}

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

if (isMain()) {
  try {
    main();
  } catch (e) {
    process.stderr.write(`census: ${(e as Error).message}\n`);
    process.exit(1);
  }
}
