#!/usr/bin/env bun
// The census-only resolver wrapper: forwards argv, stdin, stdout and stderr byte for byte to the
// real resolver named by CENSUS_REAL_RESOLVER, exits with its status, and appends one pinned JSONL
// line {op, args, keys, stdout_bytes, stderr_bytes, rc} to CENSUS_TAP_LOG. keys is the length of
// the keys array of a list answer, null for any other answer.
import { spawnSync } from 'node:child_process';
import { appendFileSync, chmodSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SELF = fileURLToPath(import.meta.url);

const forward = (): number => {
  const real = process.env.CENSUS_REAL_RESOLVER ?? '';
  const tap = process.env.CENSUS_TAP_LOG ?? '';
  if (real === '' || tap === '') {
    process.stderr.write('resolver-tap: error: CENSUS_REAL_RESOLVER and CENSUS_TAP_LOG are required (ERR_INVALID_ARGUMENT)\n');
    return 2;
  }
  const argv = process.argv.slice(2);
  let input = Buffer.alloc(0);
  try {
    input = readFileSync(0);
  } catch {
    input = Buffer.alloc(0);
  }
  const result = spawnSync(real, argv, {
    input,
    encoding: null,
    maxBuffer: 1024 * 1024 * 1024,
  });
  if (result.error) {
    process.stderr.write(`resolver-tap: error: cannot run CENSUS_REAL_RESOLVER: ${result.error.message}\n`);
    return 2;
  }
  const stdout = Buffer.isBuffer(result.stdout) ? result.stdout : Buffer.alloc(0);
  const stderr = Buffer.isBuffer(result.stderr) ? result.stderr : Buffer.alloc(0);
  writeFileSync(1, stdout);
  writeFileSync(2, stderr);
  let keys: number | null = null;
  try {
    const parsed: unknown = JSON.parse(stdout.toString('utf8'));
    if (typeof parsed === 'object' && parsed !== null && !Array.isArray(parsed)) {
      const maybe = (parsed as Record<string, unknown>).keys;
      if (Array.isArray(maybe)) keys = maybe.length;
    }
  } catch {
    keys = null;
  }
  const op = argv[0] ?? '';
  const args = argv.slice(1);
  const rc = result.status ?? 1;
  const line = JSON.stringify({
    op,
    args,
    keys,
    stdout_bytes: stdout.length,
    stderr_bytes: stderr.length,
    rc,
  });
  mkdirSync(dirname(tap), { recursive: true });
  appendFileSync(tap, `${line}\n`);
  return rc;
};

const runSelfTest = (): number => {
  const root = resolve(dirname(SELF), '..', '..');
  const scratch = join(root, '.contexture/tmp/build-census-tools/resolver-tap-selftest');
  rmSync(scratch, { recursive: true, force: true });
  mkdirSync(scratch, { recursive: true });
  const real = join(scratch, 'real-resolver.ts');
  writeFileSync(
    real,
    [
      '#!/usr/bin/env bun',
      'import { readFileSync, writeFileSync } from "node:fs";',
      'const op = process.argv[2] ?? "";',
      'if (op === "record.list") {',
      '  process.stdout.write(JSON.stringify({ namespace: "unit", keys: ["a", "b", "c"] }) + "\\n");',
      '  process.stderr.write("notice-line\\n");',
      '  process.exit(3);',
      '}',
      'if (op === "large") {',
      '  writeFileSync(1, "x".repeat(1024 * 1024));',
      '  process.exit(0);',
      '}',
      'const input = readFileSync(0);',
      'process.stdout.write(input);',
      'process.stderr.write("err-bytes");',
      'process.exit(7);',
      '',
    ].join('\n'),
  );
  chmodSync(real, 0o755);

  const runWrapper = (wrapper: string, args: string[], input: Buffer, tap: string) => {
    const env = { ...process.env, CENSUS_REAL_RESOLVER: real, CENSUS_TAP_LOG: tap };
    return spawnSync(process.execPath, [wrapper, ...args], { input, encoding: null, env, maxBuffer: 64 * 1024 * 1024 });
  };
  const direct = (args: string[], input: Buffer) =>
    spawnSync(real, args, { input, encoding: null, maxBuffer: 64 * 1024 * 1024 });

  const checks: string[] = [];
  let pass = true;
  const ok = (name: string, cond: boolean, detail: string): void => {
    checks.push(`${name}: ${cond ? 'green' : 'RED'} (${detail})`);
    if (!cond) pass = false;
  };

  const listArgs = ['record.list', 'unit', ''];
  const tapList = join(scratch, 'tap-list.jsonl');
  const got = runWrapper(SELF, listArgs, Buffer.alloc(0), tapList);
  const want = direct(listArgs, Buffer.alloc(0));
  const outBytes = Buffer.isBuffer(got.stdout) ? got.stdout : Buffer.alloc(0);
  const errBytes = Buffer.isBuffer(got.stderr) ? got.stderr : Buffer.alloc(0);
  const wantOut = Buffer.isBuffer(want.stdout) ? want.stdout : Buffer.alloc(0);
  const wantErr = Buffer.isBuffer(want.stderr) ? want.stderr : Buffer.alloc(0);
  const streamEqual = outBytes.equals(wantOut) && errBytes.equals(wantErr) && got.status === want.status && want.status === 3;
  ok('streams byte-equal and status forwarded', streamEqual, `rc=${got.status} out=${outBytes.length}B err=${errBytes.length}B`);
  const tapText = existsSync(tapList) ? readFileSync(tapList, 'utf8').trim() : '';
  const tapLines = tapText === '' ? [] : tapText.split('\n');
  let tapLine: Record<string, unknown> | null = null;
  try {
    const p: unknown = JSON.parse(tapLines[0] ?? '{}');
    if (typeof p === 'object' && p !== null && !Array.isArray(p)) tapLine = p as Record<string, unknown>;
  } catch {
    tapLine = null;
  }
  const answerKeys = (JSON.parse(wantOut.toString('utf8')) as { keys: unknown[] }).keys.length;
  ok(
    'one pinned tap line with keys count and bytes',
    tapLines.length === 1 &&
      tapLine !== null &&
      JSON.stringify(Object.keys(tapLine).sort()) === JSON.stringify(['args', 'keys', 'op', 'rc', 'stderr_bytes', 'stdout_bytes']) &&
      tapLine.op === 'record.list' &&
      JSON.stringify(tapLine.args) === JSON.stringify(['unit', '']) &&
      tapLine.keys === answerKeys &&
      tapLine.stdout_bytes === wantOut.length &&
      tapLine.stderr_bytes === wantErr.length &&
      tapLine.rc === 3,
    `lines=${tapLines.length} keys=${String(tapLine?.keys)} answer=${answerKeys}`,
  );
  ok('tap keys count matches the list answer', tapLine !== null && tapLine.keys === 3, `tap=${String(tapLine?.keys)} expected=3`);

  const bigTap = join(scratch, 'tap-large.jsonl');
  const bigArgs = ['large'];
  const bigGot = runWrapper(SELF, bigArgs, Buffer.alloc(0), bigTap);
  const bigWant = direct(bigArgs, Buffer.alloc(0));
  const bigOut = Buffer.isBuffer(bigGot.stdout) ? bigGot.stdout : Buffer.alloc(0);
  const bigWantOut = Buffer.isBuffer(bigWant.stdout) ? bigWant.stdout : Buffer.alloc(0);
  ok(
    'large stdout forwarded whole',
    bigOut.length === 1024 * 1024 && bigOut.equals(bigWantOut) && bigGot.status === 0,
    `rc=${bigGot.status} out=${bigOut.length}B want=${bigWantOut.length}B`,
  );

  const tapBatch = join(scratch, 'tap-batch.jsonl');
  const batchInput = Buffer.from('action=put\nkey=k\nvalue_b64=QQ==\n', 'utf8');
  const batchArgs = ['store.batch', 'unit'];
  const gotBatch = runWrapper(SELF, batchArgs, batchInput, tapBatch);
  const wantBatch = direct(batchArgs, batchInput);
  const batchOut = Buffer.isBuffer(gotBatch.stdout) ? gotBatch.stdout : Buffer.alloc(0);
  const wantBatchOut = Buffer.isBuffer(wantBatch.stdout) ? wantBatch.stdout : Buffer.alloc(0);
  const batchErr = Buffer.isBuffer(gotBatch.stderr) ? gotBatch.stderr : Buffer.alloc(0);
  const wantBatchErr = Buffer.isBuffer(wantBatch.stderr) ? wantBatch.stderr : Buffer.alloc(0);
  let batchTap: Record<string, unknown> | null = null;
  try {
    const p: unknown = JSON.parse(readFileSync(tapBatch, 'utf8').trim().split('\n')[0] ?? '{}');
    if (typeof p === 'object' && p !== null && !Array.isArray(p)) batchTap = p as Record<string, unknown>;
  } catch {
    batchTap = null;
  }
  ok(
    'stdin forwarded byte for byte and non-list keys null',
    batchOut.equals(batchInput) &&
      batchOut.equals(wantBatchOut) &&
      batchErr.equals(wantBatchErr) &&
      gotBatch.status === 7 &&
      batchTap !== null &&
      batchTap.keys === null &&
      batchTap.op === 'store.batch' &&
      batchTap.rc === 7 &&
      batchTap.stdout_bytes === batchInput.length,
    `rc=${gotBatch.status} stdin=${batchInput.length}B out=${batchOut.length}B keys=${String(batchTap?.keys)}`,
  );

  const source = readFileSync(SELF, 'utf8');
  const plantedSource = source.replace('if (Array.isArray(maybe)) keys = maybe.length;', 'if (Array.isArray(maybe)) keys = maybe.length + 1;');
  const plantedWrapper = join(scratch, 'planted-tap.ts');
  writeFileSync(plantedWrapper, plantedSource.replace('const runSelfTest = (): number => {', 'const runSelfTest = (): number => { return 0;'));
  const tapPlanted = join(scratch, 'tap-planted.jsonl');
  runWrapper(plantedWrapper, listArgs, Buffer.alloc(0), tapPlanted);
  let plantedTap: Record<string, unknown> | null = null;
  try {
    const p: unknown = JSON.parse(readFileSync(tapPlanted, 'utf8').trim().split('\n')[0] ?? '{}');
    if (typeof p === 'object' && p !== null && !Array.isArray(p)) plantedTap = p as Record<string, unknown>;
  } catch {
    plantedTap = null;
  }
  const plantedReadsRed = plantedSource !== source && plantedTap !== null && plantedTap.keys !== answerKeys;
  ok('planted keys-count error reads red', plantedReadsRed, `planted keys=${String(plantedTap?.keys)} answer=${answerKeys}`);

  for (const line of checks) process.stdout.write(`resolver-tap self-test: ${line}\n`);
  return pass ? 0 : 1;
};

if (process.argv.includes('--self-test')) process.exit(runSelfTest());
process.exit(forward());
