import { accessSync, appendFileSync, constants, existsSync, lstatSync, renameSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { compose, count, layer, layerBytes, layerPath } from '../support/laws';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { stage } from '../support/stage';
import { firstByteDifference } from '../support/tree';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const LEGACY = '.contexture/laws/AGENTS.generated.md';
const REMOVED = 'compose: removed legacy .contexture/laws/AGENTS.generated.md';

const writable = (path: string): boolean => {
  try {
    accessSync(path, constants.W_OK);
    return true;
  } catch {
    return false;
  }
};

function plantLegacy(sb: string): string {
  const p = join(sb, LEGACY);
  writeFileSync(p, '# contexture v0.67.0: generated law layer; the legacy copy\n');
  return p;
}

































describe.concurrent('the legacy layer cleanup (the composer default mode, until the idea legacy-sunset retires it)', () => {






















































  it.skipIf(ROOT_USER)('[modules-r19] fails rc 2 when the legacy layer cannot be removed, the root layer already written', async ({ onTestFinished, skip }) => {
    const sb = stage('posix', 'laws-legacy-readonly');
    const legacy = plantLegacy(sb);
    const laws = join(sb, '.contexture/laws');
    chmodPlant(laws, 0o555, 0o755, onTestFinished);
    if (writable(laws)) skip('the chmod plant did not take');
    const r = await compose(sb);
    expect(r.code).toBe(2);
    expect(r.stderr).toContain('compose: composed AGENTS.generated.md');
    expect(r.stderr).toContain('compose: error: cannot remove the legacy generated law layer, the root layer already written; check its permissions or remove it, then run ctx compose again');
    expect(r.stderr).not.toContain('removed legacy');
    expect(existsSync(legacy)).toBe(true);
    expect(count(layer(sb), /^@boot$/)).toBe(1);
  });
});
