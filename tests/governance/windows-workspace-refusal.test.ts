import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

// ctx init and ctx migrate run on Windows as of the Windows workspace phase, so no shipped
// refusal may promise the release: the promise class is what the case below forbids, not only
// the bytes one earlier text happened to use.
const source = (path: string): string => readFileSync(join(ROOT, path), 'utf8');

// a forward promise of a release: either shape the shipped text used, at any version
const PROMISE = /lands in v\d|wait(?:s|ing)? for v\d|in-drawer ctx/;

// the record crate is not a shipped site of this refusal, but an earlier brief placed a site
// there by mistake, so the negative reads it too; init.rs and migrate.rs join it since both run
// on Windows, so a reintroduced forward promise in any of them must read red
const PROMISE_FREE = [
  'base/crates/record/src/lib.rs',
  'base/crates/engine/src/init.rs',
  'base/crates/engine/src/migrate.rs',
] as const;

describe('the Windows workspace refusals', () => {
  it('leave no forward promise of the Windows workspace half', () => {
    for (const path of PROMISE_FREE) expect(source(path), path).not.toMatch(PROMISE);
  });

  it('the release smoke names the same follow-up instead of waiting for v0.91.0', () => {
    const smoke = source('tests/support/smoke-archive.ts');
    expect(smoke).toContain('the Windows workspace follow-up after v0.91.0');
    expect(smoke).not.toMatch(PROMISE);
  });
});
