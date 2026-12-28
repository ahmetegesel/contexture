// The storage counter check: reads a logged run folder's worker-*.jsonl files and shows that the
// library's own standing counter reads on today's started path what the shim in front of the
// resolver reads. Parity is ordered subsequence: every line of storage_shim must appear in
// storage in the same order, while extra storage lines are calls the shim could not front (such
// as diagnose's direct resolver spawn). A missing or reordered shim line on a normal call reads
// red, as does a null storage beside a shim array. When a call has a non-null signal (killed), its
// matched shim lines form a prefix of shim and none of its unmatched suffix shim lines appears
// anywhere in storage outside the matched positions, the call passes as killed shim-only and
// contributes to killed_shim_only_calls and killed_shim_only_lines instead of mismatch_calls; an
// unmatched shim line on a non-killed call, a non-trailing unmatched line on a killed call, or any
// unmatched shim line found outside the matched positions (a killed reordered call) stays a
// mismatch.
// At least one call must carry a shim array, and their matched shim entries must total more than
// zero, so a blind counter or a missing shim cannot pass. The summary line is one line on
// standard output:
//
//   counter: ok (<N> calls, <C> calls with shim, <M> storage entries equal, <H> child starts, <K> killed shim-only calls, <L> killed shim-only lines)
//
// N counts every call line, C the calls whose storage_shim is an array, M the shim entries
// matched in order on passing calls (killed shim-only calls excluded), H the child starts summed
// over every call's children, K the killed shim-only calls, and L their unmatched trailing shim
// lines.
//
// Exit codes: 0 matched and non-blind; 1 a mismatch (one line naming the worker line and both
// arrays) or a blind instrument (no shim-covered call, or no matched entries); 2 usage, a missing
// or unreadable log folder, no worker file, or a malformed worker line.
import { readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export interface CounterCheckResult {
  readonly exitCode: number;
  readonly summary: string;
  readonly stderr: string;
}

const fail = (exitCode: number, stderr: string): CounterCheckResult => ({ exitCode, summary: '', stderr });

// every shim line appears in storage in the same order; extra storage lines are allowed
export const isOrderedSubsequence = (storage: readonly unknown[], shim: readonly unknown[]): boolean => {
  let at = 0;
  for (const line of shim) {
    while (at < storage.length && storage[at] !== line) at += 1;
    if (at >= storage.length) return false;
    at += 1;
  }
  return true;
};

export interface ShimClassification {
  readonly kind: 'equal' | 'killed_trailing' | 'mismatch';
  readonly unmatched: number;
}

// Classify one shim-covered call: equal when every shim line matches in order; killed_trailing
// when the call was killed, its matched shim lines form a prefix of shim, and no unmatched suffix
// shim line appears anywhere in storage outside the matched positions; otherwise mismatch.
export const classifyShim = (
  storage: readonly unknown[],
  shim: readonly unknown[],
  killed: boolean,
): ShimClassification => {
  let at = 0;
  let matched = 0;
  const matchedPositions = new Set<number>();
  while (matched < shim.length) {
    let scan = at;
    while (scan < storage.length && storage[scan] !== shim[matched]) scan += 1;
    if (scan >= storage.length) break;
    matchedPositions.add(scan);
    matched += 1;
    at = scan + 1;
  }
  if (matched === shim.length) return { kind: 'equal', unmatched: 0 };
  const unmatched = shim.slice(matched);
  if (!killed) return { kind: 'mismatch', unmatched: unmatched.length };
  if (storage.some((line, index) => !matchedPositions.has(index) && unmatched.includes(line))) {
    return { kind: 'mismatch', unmatched: unmatched.length };
  }
  return { kind: 'killed_trailing', unmatched: unmatched.length };
};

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
  let withShim = 0;
  let equalEntries = 0;
  let childStarts = 0;
  let killedCalls = 0;
  let killedLines = 0;
  const mismatches: string[] = [];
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
      calls += 1;
      if (typeof line.children === 'number' && Number.isInteger(line.children) && line.children >= 0) {
        childStarts += line.children;
      }
      if (!Array.isArray(line.storage_shim)) continue;
      withShim += 1;
      const shim = line.storage_shim as unknown[];
      const storage = Array.isArray(line.storage) ? (line.storage as unknown[]) : null;
      const killed = typeof line.signal === 'string' && line.signal !== '';
      const verdict = storage === null ? null : classifyShim(storage, shim, killed);
      if (verdict === null || verdict.kind === 'mismatch') {
        mismatches.push(
          `counter-check: mismatch ${name}:${i + 1}: storage ${JSON.stringify(line.storage ?? null)} storage_shim ${JSON.stringify(shim)}\n`,
        );
        continue;
      }
      if (verdict.kind === 'killed_trailing') {
        killedCalls += 1;
        killedLines += verdict.unmatched;
        continue;
      }
      equalEntries += shim.length;
    }
  }
  if (mismatches.length > 0) return fail(1, mismatches.join(''));
  if (withShim === 0) {
    return fail(1, `counter-check: blind: no call in ${dir} carries a storage_shim array, so the counter is not shown to count\n`);
  }
  if (equalEntries === 0) {
    return fail(1, `counter-check: blind: the ${withShim} shim-covered calls in ${dir} made no storage entries, so the counter is not shown to count\n`);
  }
  return {
    exitCode: 0,
    summary: `counter: ok (${calls} calls, ${withShim} calls with shim, ${equalEntries} storage entries equal, ${childStarts} child starts, ${killedCalls} killed shim-only calls, ${killedLines} killed shim-only lines)\n`,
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
  const trailing = classifyShim(['store.list', 'record.list'], ['store.list', 'record.list', 'record.get'], true);
  pass =
    check(
      'killed trailing shim-only lines pass',
      trailing.kind === 'killed_trailing' && trailing.unmatched === 1,
      JSON.stringify(trailing),
    ) && pass;
  const reordered = classifyShim(['store.get', 'store.list'], ['store.list', 'store.get'], true);
  pass =
    check(
      'planted killed reordered shim line reads red',
      reordered.kind === 'mismatch',
      JSON.stringify(reordered),
    ) && pass;
  const nonTrailing = classifyShim(['store.get', 'store.list'], ['store.get', 'store.batch 1', 'store.list'], true);
  pass =
    check(
      'planted killed non-trailing shim line reads red',
      nonTrailing.kind === 'mismatch',
      JSON.stringify(nonTrailing),
    ) && pass;
  const nonKilledTrailing = classifyShim(['store.get'], ['store.get', 'record.get'], false);
  pass =
    check(
      'planted non-killed trailing shim line reads red',
      nonKilledTrailing.kind === 'mismatch',
      JSON.stringify(nonKilledTrailing),
    ) && pass;
  const extra = classifyShim(
    ['record.list', 'store.list', 'capability', 'store.get'],
    ['record.list', 'store.list', 'store.get'],
    false,
  );
  pass =
    check(
      'ordered subsequence allows extra counter lines',
      extra.kind === 'equal' && extra.unmatched === 0,
      JSON.stringify(extra),
    ) && pass;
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
