import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

// The Windows workspace half is windows-support criterion 3's follow-up after v0.91.0, which
// ships the machine installer and the hosted suite. No shipped refusal, and no release smoke
// text, may promise ctx init or ctx migrate on Windows in this release.
const source = (path: string): string => readFileSync(join(ROOT, path), 'utf8');

const REFUSALS = [
  ['base/crates/engine/src/init.rs', "ctx init on Windows is windows-support criterion 3's follow-up after v0.91.0"],
  ['base/crates/engine/src/lib.rs', "ctx init on Windows is windows-support criterion 3's follow-up after v0.91.0"],
  ['base/crates/engine/src/migrate.rs', "the Windows workspace migration is windows-support criterion 3's follow-up after v0.91.0"],
] as const;

describe('the Windows workspace refusals', () => {
  it('name the follow-up after v0.91.0, never a promise of it', () => {
    for (const [path, phrase] of REFUSALS) {
      const body = source(path);
      expect(body, path).toContain(phrase);
      expect(body, path).not.toMatch(/lands in v0\.91\.0/);
      expect(body, path).not.toMatch(/in-drawer ctx until then/);
    }
  });

  it('the release smoke names the same follow-up instead of waiting for v0.91.0', () => {
    const smoke = source('tests/support/smoke-archive.ts');
    expect(smoke).toContain("windows-support criterion 3's follow-up after v0.91.0");
    expect(smoke).not.toMatch(/wait(?:s|ing)? for v0\.91\.0/);
  });
});
