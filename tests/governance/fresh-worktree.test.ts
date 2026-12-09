import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FIXTURE_NAMES, placeFixture } from '../support/fixture';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';

// the wave-1 lanes met this in a fresh worktree: the fixture part is tracked with its config
// alone, and the setup copied the binary into hooks/prepare before any hooks folder existed,
// so global setup failed ENOENT before a test ran. The plant pins both halves: the bare copy
// reads red on a fresh part, and the placement helper creates the folder and lands every file.
describe('the fixture part places into a fresh tree', () => {
  it('a fresh part has no hooks folder, so the bare copy reds and the placement helper creates it', () => {
    const sb = sandbox('fresh-fixture');
    const file = join(sb, 'storage-fixture');
    put(file, 'the fixture binary\n');
    const part = join(sb, 'fixture');
    mkdirSync(part, { recursive: true });
    expect(() => copyFileSync(file, join(part, 'hooks/prepare.placing'))).toThrow();
    placeFixture(part, file);
    expect(existsSync(join(part, FIXTURE_NAMES[0]!))).toBe(true);
    for (const name of FIXTURE_NAMES.slice(1)) {
      expect(existsSync(join(part, name)), name).toBe(true);
    }
  });

  it('the tracked part carries no hooks folder, so only the placement makes a fresh checkout run', () => {
    const r = spawnSync('git', ['ls-files', 'tests/fixtures/storage-fixture/.contexture/extensions/storage/drivers/fixture'], { cwd: ROOT, encoding: 'utf8' });
    expect(r.status, r.stderr).toBe(0);
    expect(r.stdout).toContain('fixture/config');
    expect(r.stdout).not.toContain('/hooks/');
  });
});
