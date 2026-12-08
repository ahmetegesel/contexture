import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

// The Windows workspace phase runs ctx init and ctx migrate on Windows, and the guides name the
// act. A shipped refusal may not promise a future release: the promise class is what the check
// below forbids, not only the bytes one earlier text happened to use.
const source = (path: string): string => readFileSync(join(ROOT, path), 'utf8');

// a forward promise of a release: every shape the shipped text used, at any version, the
// follow-up sentence phase D removed among them
const PROMISE = /lands in v\d|wait(?:s|ing)? for v\d|in-drawer ctx|follow(?:s|ed)?[ -]?up after v\d/;

// the shipped sites a refusal once carried: no promise class survives in them
const PROMISE_FREE = [
  'base/crates/engine/src/init.rs',
  'base/crates/engine/src/migrate.rs',
  'base/crates/engine/src/lib.rs',
  'base/crates/record/src/lib.rs',
] as const;

// the guides that must name the now-supported act, each by the sentence it carries
const GUIDES: readonly [string, string][] = [
  ['docs/adoption.md', '`ctx init` and `ctx migrate` run on Windows'],
  ['docs/the-engine.md', 'On Windows `ctx init` and `ctx migrate` run the same steps'],
  ['base/.contexture/ONBOARDING.md', 'This release runs ctx init and ctx migrate on Windows'],
];

describe('the Windows workspace refusals', () => {
  it('name no promise of a release, and the guides name ctx init and ctx migrate running on Windows', () => {
    for (const path of PROMISE_FREE) expect(source(path), path).not.toMatch(PROMISE);
    for (const [path, phrase] of GUIDES) {
      const body = source(path);
      expect(body, path).toContain(phrase);
      expect(body, path).not.toMatch(PROMISE);
    }
  });

  it('the release smoke names the hosted vitest rows instead of waiting for a release', () => {
    const smoke = source('tests/support/smoke-archive.ts');
    expect(smoke).toContain('the workspace half runs in the hosted Windows vitest rows');
    expect(smoke).not.toMatch(PROMISE);
  });

  it('the promise class catches the follow-up sentence the release used', () => {
    expect('ctx init on Windows is the Windows workspace follow-up after v0.91.0').toMatch(PROMISE);
    expect('ctx init and ctx migrate follow up after v0.91.0').toMatch(PROMISE);
  });
});
