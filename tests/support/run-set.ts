// Runs one named set from tests/sets.ts: the fast set (one vitest run, parallel) or the heavy set
// (one entry at a time, one test at a time). test:fast and test:heavy in package.json are the
// scripts; each guards with the set's exit code and names the set's wall through the timing reporter.
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { HEAVY, FAST_PROJECTS, heavyCasePatterns, heavyFiles } from '../sets';

const tests = fileURLToPath(new URL('..', import.meta.url));
const vitest = `${tests}node_modules/.bin/vitest`;
const escape = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

const run = (args: readonly string[]): number => {
  const r = spawnSync(vitest, [...args], { cwd: tests, encoding: 'utf8', stdio: 'inherit' });
  if (r.error) throw r.error;
  return r.status ?? 1;
};

const mode = process.argv[2];

if (mode === 'fast') {
  const whole = heavyFiles();
  const cases = heavyCasePatterns();
  const exclude = whole.flatMap((f) => ['--exclude', f]);
  const names = cases.length > 0 ? ['-t', `^(?!.*(?:${cases.map(escape).join('|')})).*$`] : [];
  const projects = FAST_PROJECTS.flatMap((p) => ['--project', p]);
  process.stdout.write(`fast: ${FAST_PROJECTS.length} projects, ${whole.length} heavy files out, ${cases.length} heavy case patterns out\n`);
  process.exit(run(['run', ...projects, ...exclude, ...names]));
} else if (mode === 'heavy') {
  const only = process.argv.slice(3).find((a) => a.startsWith('--only='))?.slice('--only='.length);
  const entries = only === undefined ? HEAVY : HEAVY.filter((e) => e.file.includes(only));
  if (entries.length === 0) {
    process.stderr.write(`heavy: no entry names ${only}\n`);
    process.exit(2);
  }
  process.stdout.write(`heavy: ${entries.length} of ${HEAVY.length} entries, one at a time\n`);
  for (const entry of entries) {
    const args = ['run', '--project', entry.project, '--no-file-parallelism', '--maxConcurrency', '1', entry.file];
    if (entry.cases !== undefined) args.push('-t', entry.cases.map(escape).join('|'));
    const label = entry.cases === undefined ? 'the whole file' : `${entry.cases.length} case patterns`;
    process.stdout.write(`heavy: ${entry.file} (${label}) ${entry.why}\n`);
    const code = run(args);
    if (code !== 0) {
      process.stdout.write(`heavy: red at ${entry.file}, stopping before ${entry.file}'s successors\n`);
      process.exit(code);
    }
  }
  process.exit(0);
} else {
  process.stderr.write('usage: bun support/run-set.ts fast|heavy [--only=<file part>]\n');
  process.exit(2);
}
