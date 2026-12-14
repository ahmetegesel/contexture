import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { compose, layerBytes, synth } from '../support/laws';
import { isPlaced } from '../support/native';

// Every source the composer reads reads alike in LF and CRLF (LINE_ENDINGS_BOTH): the core law
// source, each module's manifest and laws fragment, the standalone law parts and the install
// records naming them, and both overlays, which it reads for a law slug they would name twice;
// the layer it writes is LF, and its checksums are taken over the LF reading, so a CRLF
// checkout's layer is byte for byte an LF checkout's.

const CRLF = (s: string): string => s.replace(/\r?\n/g, '\r\n');
const LOCAL = '@append @laws\n  local-law: the local amendment\n';

// every text file of the drawer the composer reads (the engine binary and the runtime entries a
// compose places left as they are) and both overlays, relative to the workspace root
function sources(sb: string): string[] {
  const walk = (dir: string): string[] =>
    readdirSync(dir).flatMap((n) => {
      const p = join(dir, n);
      return statSync(p).isDirectory() ? walk(p) : [p];
    });
  const runtime = (p: string): boolean => isPlaced(`base/${relative(sb, p).replace(/\\/g, '/')}`);
  const drawer = ['laws', 'modules', 'extensions']
    .flatMap((d) => walk(join(sb, '.contexture', d)))
    .filter((p) => !runtime(p));
  return [...drawer, join(sb, 'AGENTS.workspace.md'), join(sb, 'AGENTS.local.md')].map((p) => relative(sb, p));
}

function world(): string {
  const sb = synth('overlay-clean.md');
  writeFileSync(join(sb, 'AGENTS.local.md'), LOCAL);
  return sb;
}

describe.concurrent('the composer reads its sources alike in LF and CRLF', () => {
  it('[modules-r19] the core law source, the module manifests and laws, the standalone parts, their install records, and both overlays of CRLF lines compose the LF twin\'s layer byte for byte, written LF', async () => {
    const lf = world();
    const crlf = world();
    const files = sources(crlf);
    expect(files.length).toBeGreaterThanOrEqual(12);
    for (const f of files) {
      writeFileSync(join(crlf, f), CRLF(readFileSync(join(crlf, f), 'utf8')));
      expect(readFileSync(join(crlf, f), 'utf8'), f).toContain('\r\n');
    }
    const [a, b] = [await compose(lf), await compose(crlf)];
    expect([a.code, a.stderr]).toEqual([0, 'compose: composed AGENTS.generated.md\n']);
    expect([b.code, b.stdout, b.stderr]).toEqual([a.code, a.stdout, a.stderr]);
    const layer = layerBytes(crlf)!;
    expect(layer.equals(layerBytes(lf)!)).toBe(true);
    expect(layer.includes('\r')).toBe(false);
  });

  it.for(['AGENTS.workspace.md', 'AGENTS.local.md'])('[modules-r19] %s of CRLF lines naming a layer slug again refuses as its LF twin does, writing nothing', async (overlay) => {
    const twins = [world(), world()];
    const dup = '@append @laws\n  alpha-law: the duplicate law\n';
    writeFileSync(join(twins[0]!, overlay), dup);
    writeFileSync(join(twins[1]!, overlay), CRLF(dup));
    const [a, b] = [await compose(twins[0]!), await compose(twins[1]!)];
    expect(a.code).toBe(1);
    expect(a.stderr).toContain("duplicate law slug 'alpha-law'");
    expect(a.stderr).toContain(overlay);
    expect([b.code, b.stdout, b.stderr]).toEqual([a.code, a.stdout, a.stderr]);
    expect([layerBytes(twins[0]!), layerBytes(twins[1]!)]).toEqual([undefined, undefined]);
  });

  it('[modules-r19] a layer composed over LF sources reads current under --check once every source turns CRLF, and the reverse', async () => {
    const sb = world();
    expect((await compose(sb)).code).toBe(0);
    const files = sources(sb);
    const lf = files.map((f) => readFileSync(join(sb, f), 'utf8'));
    files.forEach((f, i) => writeFileSync(join(sb, f), CRLF(lf[i]!)));
    expect(await compose(sb, '--check')).toMatchObject({ code: 0, stderr: '' });
    expect((await compose(sb)).code).toBe(0);
    files.forEach((f, i) => writeFileSync(join(sb, f), lf[i]!));
    expect(await compose(sb, '--check')).toMatchObject({ code: 0, stderr: '' });
  });
});
