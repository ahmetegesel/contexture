// The library counter check: reads a logged run folder's worker-*.jsonl files and proves the
// storage library's own standing counter (`storage`, CTX_TEST_STORAGE_LOG) and its child-start
// count (`children`, CTX_TEST_CHILD_LOG) were measured, not silent. The POSIX shim and its
// storage_shim parity are retired from new-run gating; the step-one before.json and check-before
// keep that historical parity record. A call line's storage is its counter lines array or null
// when uncovered, and children is its child-start count. Every call line must carry a string
// array or null storage and a non-negative integer children, and at least one call must carry a
// nonempty storage array, so a blind counter or a missing counter cannot pass. The exact library
// lines are pinned by tests/harness/storage-counter.test.ts (gate check 2). The summary line is
// one line on standard output:
//
//   counter: ok (<N> calls, <C> covered calls, <E> storage entries, <H> child starts)
//
// N counts every call line, C the calls whose storage is an array, E the total storage entries
// summed over those arrays, and H the child starts summed over every call's children.
//
// Exit codes: 0 non-blind and well formed; 1 a blind counter (no call carries a nonempty storage
// array); 2 usage, a missing or unreadable log folder, no worker file, no call lines, or a
// malformed worker line.
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export interface CounterCheckResult {
  readonly exitCode: number;
  readonly summary: string;
  readonly stderr: string;
}

const fail = (exitCode: number, stderr: string): CounterCheckResult => ({ exitCode, summary: '', stderr });

const isStringArray = (value: unknown): value is string[] =>
  Array.isArray(value) && value.every((item) => typeof item === 'string');

export function checkCounterLog(logDir: string): CounterCheckResult {
  const dir = resolve(logDir);
  let names: string[];
  try {
    names = readdirSync(dir)
      .filter((name) => /^worker-.*\.jsonl$/.test(name))
      .sort();
  } catch (err) {
    return fail(2, `counter-check: cannot read log folder ${dir}: ${(err as Error).message}\n`);
  }
  if (names.length === 0) return fail(2, `counter-check: no worker-*.jsonl files in ${dir}\n`);
  let calls = 0;
  let covered = 0;
  let entries = 0;
  let childStarts = 0;
  for (const name of names) {
    let content: string;
    try {
      content = readFileSync(join(dir, name), 'utf8');
    } catch (err) {
      return fail(2, `counter-check: cannot read ${name}: ${(err as Error).message}\n`);
    }
    const lines = content.split('\n');
    for (let i = 0; i < lines.length; i += 1) {
      const raw = lines[i]!;
      if (raw === '') continue;
      let parsed: unknown;
      try {
        parsed = JSON.parse(raw);
      } catch {
        return fail(2, `counter-check: ${name}:${i + 1}: malformed JSONL\n`);
      }
      if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
        return fail(2, `counter-check: ${name}:${i + 1}: malformed JSONL\n`);
      }
      const line = parsed as Record<string, unknown>;
      if (line.kind === 'run') continue;
      if (line.kind !== 'call') {
        return fail(2, `counter-check: ${name}:${i + 1}: malformed JSONL (unknown kind ${JSON.stringify(line.kind)})\n`);
      }
      if (!('storage' in line) || !(line.storage === null || isStringArray(line.storage))) {
        return fail(2, `counter-check: ${name}:${i + 1}: malformed JSONL (call line storage must be a string array or null)\n`);
      }
      if (typeof line.children !== 'number' || !Number.isSafeInteger(line.children) || line.children < 0) {
        return fail(2, `counter-check: ${name}:${i + 1}: malformed JSONL (call line children must be a non-negative integer)\n`);
      }
      calls += 1;
      childStarts += line.children;
      if (Array.isArray(line.storage)) {
        covered += 1;
        entries += line.storage.length;
      }
    }
  }
  if (calls === 0) {
    return fail(2, `counter-check: ${dir} holds no call lines\n`);
  }
  if (entries === 0) {
    return fail(1, `counter-check: blind: no call in ${dir} carries a nonempty storage array, so the counter is not shown to count\n`);
  }
  return {
    exitCode: 0,
    summary: `counter: ok (${calls} calls, ${covered} covered calls, ${entries} storage entries, ${childStarts} child starts)\n`,
    stderr: '',
  };
}

const runSelfTest = (): number => {
  const checks: Array<{ name: string; green: boolean; detail: string }> = [];
  const check = (name: string, green: boolean, detail: string): boolean => {
    checks.push({ name, green, detail });
    return green;
  };
  let pass = true;
  const scratch = join(process.cwd(), '.contexture/tmp/build-census-tools/counter-check-selftest');
  const wrote = (label: string, lines: string[], worker = 'worker-1.jsonl'): string => {
    const dir = join(scratch, label);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, worker), `${lines.join('\n')}\n`);
    return dir;
  };
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });
  const greenDir = wrote('green', [
    JSON.stringify({ kind: 'run', pid: 1 }),
    JSON.stringify({ kind: 'call', storage: ['store.get', 'store.list'], children: 2 }),
    JSON.stringify({ kind: 'call', storage: null, children: 3 }),
  ]);
  const green = checkCounterLog(greenDir);
  pass =
    check(
      'nonempty storage arrays and measured children read green',
      green.exitCode === 0 && green.summary === 'counter: ok (2 calls, 1 covered calls, 2 storage entries, 5 child starts)\n',
      `rc=${green.exitCode} ${green.summary.trim()}`,
    ) && pass;
  const blindDir = wrote('blind', [
    JSON.stringify({ kind: 'run', pid: 1 }),
    JSON.stringify({ kind: 'call', storage: [], children: 0 }),
    JSON.stringify({ kind: 'call', storage: null, children: 1 }),
  ]);
  const blind = checkCounterLog(blindDir);
  pass =
    check(
      'planted blind log with empty and null storage reads red',
      blind.exitCode === 1 && blind.stderr.includes('blind:'),
      `rc=${blind.exitCode} ${blind.stderr.trim()}`,
    ) && pass;
  const missingChildDir = wrote('missing-children', [
    JSON.stringify({ kind: 'call', storage: ['store.get'] }),
  ]);
  const missingChild = checkCounterLog(missingChildDir);
  pass =
    check(
      'planted call line without children reads red',
      missingChild.exitCode === 2 && missingChild.stderr.includes('children must be a non-negative integer'),
      `rc=${missingChild.exitCode} ${missingChild.stderr.trim()}`,
    ) && pass;
  const negativeChildDir = wrote('negative-children', [
    JSON.stringify({ kind: 'call', storage: ['store.get'], children: -1 }),
  ]);
  const negativeChild = checkCounterLog(negativeChildDir);
  pass =
    check(
      'planted call line with negative children reads red',
      negativeChild.exitCode === 2 && negativeChild.stderr.includes('children must be a non-negative integer'),
      `rc=${negativeChild.exitCode} ${negativeChild.stderr.trim()}`,
    ) && pass;
  const badStorageDir = wrote('bad-storage', [
    JSON.stringify({ kind: 'call', storage: 'store.get', children: 0 }),
  ]);
  const badStorage = checkCounterLog(badStorageDir);
  pass =
    check(
      'planted call line with malformed storage reads red',
      badStorage.exitCode === 2 && badStorage.stderr.includes('storage must be a string array or null'),
      `rc=${badStorage.exitCode} ${badStorage.stderr.trim()}`,
    ) && pass;
  const malformedDir = wrote('malformed', ['{not json}']);
  const malformed = checkCounterLog(malformedDir);
  pass =
    check(
      'planted malformed JSONL reads red',
      malformed.exitCode === 2 && malformed.stderr.includes('malformed JSONL'),
      `rc=${malformed.exitCode} ${malformed.stderr.trim()}`,
    ) && pass;
  const absent = checkCounterLog(join(scratch, 'absent'));
  pass =
    check(
      'missing log folder exits 2',
      absent.exitCode === 2 && absent.stderr.includes('cannot read log folder'),
      `rc=${absent.exitCode} ${absent.stderr.trim()}`,
    ) && pass;
  const emptyDir = join(scratch, 'empty');
  mkdirSync(emptyDir, { recursive: true });
  const noWorkers = checkCounterLog(emptyDir);
  pass =
    check(
      'log folder without worker files exits 2',
      noWorkers.exitCode === 2 && noWorkers.stderr.includes('no worker-*.jsonl files'),
      `rc=${noWorkers.exitCode} ${noWorkers.stderr.trim()}`,
    ) && pass;
  const runOnlyDir = wrote('run-only', [JSON.stringify({ kind: 'run', pid: 1 })]);
  const runOnly = checkCounterLog(runOnlyDir);
  pass =
    check(
      'worker file with a run line and no call lines exits 2',
      runOnly.exitCode === 2 && runOnly.stderr.includes('holds no call lines'),
      `rc=${runOnly.exitCode} ${runOnly.stderr.trim()}`,
    ) && pass;
  rmSync(scratch, { recursive: true, force: true });
  for (const item of checks) {
    process.stdout.write(`counter-check self-test: ${item.name}: ${item.green ? 'green' : 'RED'} (${item.detail})\n`);
  }
  return pass ? 0 : 1;
};

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

function main(): void {
  const args = process.argv.slice(2);
  if (args.length === 1 && args[0] === '--self-test') {
    process.exit(runSelfTest());
  }
  if (args.length !== 1) {
    process.stderr.write('usage: bun tests/support/counter-check.ts <log-dir>|--self-test\n');
    process.exit(2);
  }
  const result = checkCounterLog(args[0]!);
  if (result.summary !== '') process.stdout.write(result.summary);
  if (result.stderr !== '') process.stderr.write(result.stderr);
  process.exit(result.exitCode);
}

if (isMain()) main();
