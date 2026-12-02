import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';

const WORKED = join(ROOT, 'tests/fixtures/worked-package');
const NOTES = join(WORKED, '.contexture/extensions/modules/notes');

describe('the worked example package', () => {
  it('[modules-r18] carries its package manifest and its test, which the packages project runs', () => {
    expect(existsSync(join(WORKED, 'manifest'))).toBe(true);
    expect(existsSync(join(WORKED, 'tests/notes.test.ts'))).toBe(true);
  });

  it('[modules-r18] teaches only the public way: the version is 0.1.2 and no file sources a storage library', () => {
    expect(readFileSync(join(WORKED, 'manifest'), 'utf8')).toContain('# version: 0.1.2');
    expect(readFileSync(join(NOTES, 'module'), 'utf8')).toContain('# version: 0.1.2');
    const script = readFileSync(join(NOTES, 'scripts/notes'), 'utf8');
    expect(script).toContain('_data');
    expect(script).not.toContain('storage/scripts');
    expect(script).not.toContain('store_put');
    for (const file of ['module', 'laws', 'data']) {
      expect(readFileSync(join(NOTES, file), 'utf8')).not.toContain('storage/scripts/library');
    }
    expect(readFileSync(join(WORKED, 'README.md'), 'utf8')).not.toContain('storage/scripts/library');
  });
});
