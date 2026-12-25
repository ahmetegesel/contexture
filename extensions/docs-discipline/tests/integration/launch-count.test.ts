import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { CTX } from '@support/ctx';
import { fresh } from '@support/snapshot';
import { docs, stageSeed } from '../support/corpus';

// W8: a docs write starts at most three programs: one listing, one batched read (or scan
// fallback), and one private door record-write list. The sandbox module binary is wrapped to
// hand its doorway calls a logging ctx wrapper as CTX_BIN, so every `_data` child is logged and
// the built ctx runs unchanged.

const shellQuote = (value: string): string => `'${value.replace(/'/g, `'\\''`)}'`;

function withWrapper(sb: string): string {
  const dir = join(sb, '.contexture/tmp/launch-count');
  mkdirSync(dir, { recursive: true });
  const log = join(dir, 'calls.log');
  const ctxWrapper = join(dir, 'ctx-wrapper.sh');
  writeFileSync(
    ctxWrapper,
    `#!/bin/sh\nprintf '%s\\n' "$*" >> ${shellQuote(log)}\nexec ${shellQuote(CTX)} "$@"\n`,
  );
  chmodSync(ctxWrapper, 0o755);
  const bin = join(sb, '.contexture/extensions/modules/docs/bin/docs');
  const real = join(dir, 'docs-real');
  copyFileSync(bin, real);
  chmodSync(real, 0o755);
  writeFileSync(
    bin,
    `#!/bin/sh\nCTX_BIN=${shellQuote(ctxWrapper)} exec ${shellQuote(real)} "$@"\n`,
  );
  chmodSync(bin, 0o755);
  return log;
}

function calls(log: string): string[] {
  if (!existsSync(log)) return [];
  return readFileSync(log, 'utf8')
    .split('\n')
    .filter((line) => line.length > 0);
}

function expectThreeStarts(log: string): string[] {
  const lines = calls(log);
  expect(lines.filter((line) => line === '_data list' || line.startsWith('_data list ')), JSON.stringify(lines)).toHaveLength(1);
  expect(lines.filter((line) => line === '_data get' || line.startsWith('_data get ') || line === '_data scan' || line.startsWith('_data scan ')), JSON.stringify(lines)).toHaveLength(1);
  expect(lines.filter((line) => line === '_data record-write'), JSON.stringify(lines)).toHaveLength(1);
  expect(lines, JSON.stringify(lines)).toHaveLength(3);
  return lines;
}

describe('a docs write starts at most three programs', () => {
  let base: string;
  beforeAll(async () => {
    base = await stageSeed('posix', 'launch-count');
  });

  it('a single-doc write lists its repo prefix once, reads one batched get, and writes one list', async () => {
    const sb = fresh(base);
    const log = withWrapper(sb);
    const r = await docs(sb, ['header', 'demo-orders', 'order-flow', '--add-keyword=launch']);
    expect(r.code, r.stdout + r.stderr).toBe(0);
    const lines = expectThreeStarts(log);
    expect(lines[0]).toMatch(/^_data list demo-orders\/$/);
    expect(lines[1]).toMatch(/^_data get /);
    expect(lines[1]!.split(' ').length).toBeGreaterThan(3);
    expect(lines[2]).toBe('_data record-write');
  });

  it('a whole-corpus replace lists the store once, reads one batched get, and writes one combined list', async () => {
    const sb = fresh(base);
    const log = withWrapper(sb);
    const r = await docs(sb, ['replace', '--old=publish the order-accepted', '--new=publish the order-recorded', '--count=1']);
    expect(r.code, r.stdout + r.stderr).toBe(0);
    const lines = expectThreeStarts(log);
    expect(lines[0]).toBe('_data list');
    expect(lines[1]).toMatch(/^_data get /);
    expect(lines[1]!.split(' ').length).toBeGreaterThan(3);
    expect(lines[2]).toBe('_data record-write');
  });

  it('a whole-corpus ids lists the store once, reads one batched get, and writes one combined list', async () => {
    const sb = fresh(base);
    const log = withWrapper(sb);
    const r = await docs(sb, ['ids']);
    expect(r.code, r.stdout + r.stderr).toBe(0);
    const lines = expectThreeStarts(log);
    expect(lines[0]).toBe('_data list');
    expect(lines[1]).toMatch(/^_data get /);
    expect(lines[1]!.split(' ').length).toBeGreaterThan(3);
    expect(lines[2]).toBe('_data record-write');
  });
});
