// The storage counter check: reads a logged run folder's worker-*.jsonl files and shows that the
// library's own standing counter reads on today's started path what the shim in front of the
// resolver reads. Parity is ordered subsequence: every line of storage_shim must appear in
// storage in the same order, while extra storage lines are calls the shim could not front (such
// as diagnose's direct resolver spawn). A missing or reordered shim line reads red, as does a
// null storage beside a shim array. At least one call must carry a shim array, and their matched
// shim entries must total more than zero, so a blind counter or a missing shim cannot pass. The
// summary line is one line on standard output:
//
//   counter: ok (<N> calls, <C> calls with shim, <M> storage entries equal, <H> child starts)
//
// N counts every call line, C the calls whose storage_shim is an array, M the shim entries
// matched in order, and H the child starts summed over every call's children.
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
      const equal = storage !== null && isOrderedSubsequence(storage, shim);
      if (!equal) {
        mismatches.push(
          `counter-check: mismatch ${name}:${i + 1}: storage ${JSON.stringify(line.storage ?? null)} storage_shim ${JSON.stringify(shim)}\n`,
        );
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
    summary: `counter: ok (${calls} calls, ${withShim} calls with shim, ${equalEntries} storage entries equal, ${childStarts} child starts)\n`,
    stderr: '',
  };
}

const isMain = (): boolean => {
  const argv = process.argv[1];
  return argv !== undefined && pathToFileURL(argv).href === import.meta.url;
};

function main(): void {
  const args = process.argv.slice(2);
  if (args.length !== 1) {
    process.stderr.write('usage: bun tests/support/counter-check.ts <log-dir>\n');
    process.exit(2);
  }
  const result = checkCounterLog(args[0]!);
  if (result.summary !== '') process.stdout.write(result.summary);
  if (result.stderr !== '') process.stderr.write(result.stderr);
  process.exit(result.exitCode);
}

if (isMain()) main();
