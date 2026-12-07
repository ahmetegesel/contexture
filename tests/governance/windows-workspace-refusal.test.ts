import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

// The Windows workspace half is the Windows workspace follow-up after v0.91.0, which ships the
// machine installer and the hosted suite. No shipped refusal, and no release smoke text, may
// promise ctx init or ctx migrate on Windows in this release: the promise class is what the
// plants below forbid, not only the bytes one earlier text happened to use.
const source = (path: string): string => readFileSync(join(ROOT, path), 'utf8');

// a forward promise of a release: either shape the shipped text used, at any version
const PROMISE = /lands in v\d|wait(?:s|ing)? for v\d|in-drawer ctx/;

const REFUSALS = [
  ['base/crates/engine/src/init.rs', 'ctx init on Windows is the Windows workspace follow-up after v0.91.0'],
  ['base/crates/engine/src/lib.rs', 'ctx init on Windows is the Windows workspace follow-up after v0.91.0'],
  ['base/crates/engine/src/migrate.rs', 'the Windows workspace migration is the follow-up after v0.91.0'],
] as const;

// the record crate is not a shipped site of this refusal, but an earlier brief placed the third
// site there by mistake, so the negative reads it too
const PROMISE_FREE = ['base/crates/record/src/lib.rs'] as const;

describe('the Windows workspace refusals', () => {
  it('name the follow-up after v0.91.0, never a promise of it', () => {
    for (const [path, phrase] of REFUSALS) {
      const body = source(path);
      expect(body, path).toContain(phrase);
      expect(body, path).not.toMatch(PROMISE);
    }
    for (const path of PROMISE_FREE) expect(source(path), path).not.toMatch(PROMISE);
  });

  it('the release smoke names the same follow-up instead of waiting for v0.91.0', () => {
    const smoke = source('tests/support/smoke-archive.ts');
    expect(smoke).toContain('the Windows workspace follow-up after v0.91.0');
    expect(smoke).not.toMatch(PROMISE);
  });
});
