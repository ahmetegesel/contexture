import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

// PORTED_MODULE_BY_RESPONSIBILITY: a ported file splits into modules named for what they hold,
// never by order, and a stub function kept only to silence an unused import is dead code. The
// record layer's first phase landed ops2.rs, ops3.rs, and ops4.rs beside a _unused stub; this
// census reads the native sources for both shapes.
const CRATES = join(ROOT, 'base/crates');

function sources(dir = CRATES): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir).sort()) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...sources(p));
    else if (name.endsWith('.rs')) out.push(p);
  }
  return out;
}

const ORDERED = /^(?:ops|part|module|mod|impl|code|file|misc|other)_?\d+$/;
const STUB = /^(?:(?:pub(?:\(crate\))?)\s+)?fn\s+_\w+\s*\([^);]*\)[^{;]*\{/m;

const rel = (p: string): string => p.slice(ROOT.length + 1);

describe('the native module shape: named by responsibility, no stub functions', () => {
  it('every Rust file is named for what it holds, never by an ordinal', () => {
    expect(sources().map(rel).filter((f) => ORDERED.test(f.split('/').pop()?.replace(/\.rs$/, '') ?? ''))).toEqual([]);
  });

  it('no source keeps a _named stub function whose body only silences an import', () => {
    expect(sources().filter((f) => STUB.test(readFileSync(f, 'utf8'))).map(rel)).toEqual([]);
  });

  it('the census reads a planted part file and a planted stub, so a clean read means something', () => {
    expect(ORDERED.test('ops2')).toBe(true);
    expect(ORDERED.test('ops')).toBe(false);
    expect(ORDERED.test('sessions')).toBe(false);
    expect(STUB.test('pub(crate) fn _unused(_: BlockKind) {}\n')).toBe(true);
    expect(STUB.test('fn module_summary(&self) {}\n')).toBe(false);
    expect(sources().length).toBeGreaterThan(20);
  });
});
