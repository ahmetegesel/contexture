import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

// The lint table's census: base/Cargo.toml carries the adopted workspace table and
// base/clippy.toml carries the test allowances. Phase one adopted the 26-row set; phase two's
// closing act promotes the seven panic lints, the five not already denied here, and allows test
// code to panic through clippy's three test switches.

const CARGO = join(ROOT, 'base/Cargo.toml');
const CLIPPY = join(ROOT, 'base/clippy.toml');

const RUST_ROWS: readonly string[] = [
  'unsafe_op_in_unsafe_fn',
  'unused_imports',
  'dead_code',
  'unused_mut',
  'unused_lifetimes',
  'trivial_numeric_casts',
  'elided_lifetimes_in_paths',
  'unused_qualifications',
  'trivial_casts',
];

const CLIPPY_ROWS: readonly string[] = [
  'all',
  'correctness',
  'cargo',
  'undocumented_unsafe_blocks',
  'missing_safety_doc',
  'dbg_macro',
  'todo',
  'unimplemented',
  'unwrap_used',
  'expect_used',
  'panic',
  'unreachable',
  'panic_in_result_fn',
  'print_stdout',
  'mem_forget',
  'allow_attributes',
  'allow_attributes_without_reason',
  'multiple_unsafe_ops_per_block',
  'suspicious',
  'style',
  'complexity',
  'perf',
];

// the standard's panic set: the seven lints the table denies so production code cannot panic
const PANIC_ROWS: readonly string[] = ['unwrap_used', 'expect_used', 'panic', 'unreachable', 'todo', 'unimplemented', 'panic_in_result_fn'];

// the one place a panic is sanctioned: test code, through clippy's own test switches
const ALLOWANCES: readonly string[] = ['allow-unwrap-in-tests', 'allow-expect-in-tests', 'allow-panic-in-tests'];

type Table = Map<string, string>;

// one TOML table read as its string levels, the header line's table through the next header;
// a row the census cannot read as key = "level" keeps its line so the audit can name it
function table(source: string, header: string): Table {
  const out: Table = new Map();
  const lines = source.split('\n');
  const at = lines.findIndex((line) => line.trim() === `[${header}]`);
  if (at < 0) return out;
  for (const line of lines.slice(at + 1)) {
    if (/^\s*\[/.test(line)) break;
    const m = /^\s*([A-Za-z0-9_-]+)\s*=\s*(.*)$/.exec(line);
    if (!m) continue;
    out.set(m[1]!, m[2]!.trim());
  }
  return out;
}

// a scalar read as the value a TOML row names: a quoted string, a bare true or false
function scalar(source: string, key: string): string | undefined {
  const m = new RegExp(`^\\s*${key}\\s*=\\s*(.+)$`, 'm').exec(source);
  const raw = m?.[1]?.trim();
  if (raw === undefined) return undefined;
  return raw.replace(/^"(.*)"$/, '$1');
}

// every departure of one table and one clippy file from the adopted set; the real files must
// read empty and a planted level, row or allowance must read its exact line
function audit(cargo: string, clippy: string): string[] {
  const out: string[] = [];
  const rust = table(cargo, 'workspace.lints.rust');
  const clippyRows = table(cargo, 'workspace.lints.clippy');
  for (const [header, rows, expected] of [
    ['rust', rust, RUST_ROWS],
    ['clippy', clippyRows, CLIPPY_ROWS],
  ] as const) {
    for (const row of expected) {
      const level = rows.get(row);
      if (level === undefined) out.push(`the ${header} table lacks ${row}`);
      else if (level !== '"deny"') out.push(`the ${header} table reads ${row} = ${level}, not deny`);
    }
    for (const row of rows.keys()) if (!expected.includes(row)) out.push(`the ${header} table carries ${row}, outside the adopted set`);
  }
  for (const row of PANIC_ROWS) if (clippyRows.get(row) !== '"deny"') out.push(`the panic lint ${row} is not denied`);
  if (scalar(clippy, 'msrv') !== '1.93') out.push(`base/clippy.toml reads msrv = ${scalar(clippy, 'msrv') ?? 'nothing'}, not 1.93`);
  for (const key of ALLOWANCES) if (scalar(clippy, key) !== 'true') out.push(`base/clippy.toml reads ${key} = ${scalar(clippy, key) ?? 'nothing'}, not true`);
  return out;
}

describe.concurrent('the adopted workspace lint table and its test allowances', () => {
  const cargo = readFileSync(CARGO, 'utf8');
  const clippy = readFileSync(CLIPPY, 'utf8');

  it('the table carries the adopted 31 rows, 9 rust and 22 clippy, every row at deny', () => {
    const rust = table(cargo, 'workspace.lints.rust');
    const rows = table(cargo, 'workspace.lints.clippy');
    expect([...rust.keys()]).toEqual(RUST_ROWS);
    expect([...rows.keys()]).toEqual(CLIPPY_ROWS);
    expect([rust.size, rows.size, rust.size + rows.size]).toEqual([9, 22, 31]);
    expect(audit(cargo, clippy)).toEqual([]);
    expect([...rust.values(), ...rows.values()].filter((level) => level !== '"deny"')).toEqual([]);
  });

  it('the seven panic lints are denied, production may not panic while test code may', () => {
    const rows = table(cargo, 'workspace.lints.clippy');
    expect(PANIC_ROWS.map((row) => rows.get(row))).toEqual(PANIC_ROWS.map(() => '"deny"'));
    expect(ALLOWANCES.map((key) => scalar(clippy, key))).toEqual(ALLOWANCES.map(() => 'true'));
    expect(scalar(clippy, 'msrv')).toBe('1.93');
  });

  it('a lowered level, a missing row, an extra row and a closed allowance read red', () => {
    expect(audit(cargo.replace(/^unwrap_used = "deny"$/m, 'unwrap_used = "warn"'), clippy)).toEqual([
      'the clippy table reads unwrap_used = "warn", not deny',
      'the panic lint unwrap_used is not denied',
    ]);
    expect(audit(cargo.replace(/^panic = "deny"\n/m, ''), clippy)).toEqual(['the clippy table lacks panic', 'the panic lint panic is not denied']);
    expect(audit(cargo.replace('[workspace.lints.clippy]\n', '[workspace.lints.clippy]\narbitrary = "deny"\n'), clippy)).toEqual([
      'the clippy table carries arbitrary, outside the adopted set',
    ]);
    expect(audit(cargo, clippy.replace(/^allow-unwrap-in-tests = true$/m, 'allow-unwrap-in-tests = false'))).toEqual([
      'base/clippy.toml reads allow-unwrap-in-tests = false, not true',
    ]);
    expect(audit(cargo, clippy.replace(/^msrv = "1.93"$/m, 'msrv = "1.92"'))).toEqual(['base/clippy.toml reads msrv = 1.92, not 1.93']);
  });
});
