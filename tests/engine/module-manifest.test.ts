import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { CASE_SKIP_REASONS, caseSkip } from '../support/posix';
import { verb, writeModule } from '../support/modules';
import { run } from '../support/unit';
import { engineSandbox, writeManifests } from './fixture';

describe.concurrent('the ctx _module reader', () => {
  let sb: string;
  beforeAll(() => {
    sb = engineSandbox('module-manifest');
    writeManifests(sb);
  });
  const read = (name: string, word?: string) => run(sb, ['_module', `.contexture/modules/${name}/module`, ...(word ? [word] : [])]);

  // The field reads and the manifest's refusals live in the engine crate's discovery.rs tests,
  // the reader's own grammar beside its implementation. This case keeps the command contract
  // around that parser: a valid manifest, an unknown field word, and the missing-argument usage.
  it('CT-MF1 [modules-r11]: the _module command validates a full manifest, refuses an unknown field word, wraps a parser refusal, and names its usage when the argument is missing', async () => {
    expect((await read('fullmod', 'validate')).code).toBe(0);
    const unknown = await read('fullmod', 'nosuch');
    expect(unknown.code).toBe(1);
    expect(unknown.stderr).toContain('ctx: _module: unknown field: nosuch');
    // the private reader's wrapper around a parser refusal: rc 1 and the 'module-file: error:'
    // line, which the parser's own crate tests cannot see
    const badver = await read('badvermod', 'validate');
    expect(badver.code).toBe(1);
    expect(badver.stderr).toContain("module-file: error: line 2: malformed version '1.0 beta'");
    const missing = await run(sb, ['_module']);
    expect(missing.code).toBe(1);
    expect(missing.stderr).toContain('_module: usage:');
  });

  // the fixture helper inserts helper-generated declarations above a description block, since
  // the parser reads the description to the end of the file; the retired helper case owned this
  // branch. The dispatch half is a sh fixture, so Windows skips it by name.
  const { it: shCase } = caseSkip(CASE_SKIP_REASONS.sh);
  shCase('CT-MF3 [modules-r11]: a described module keeps its helper verb above the description block and runs it', async () => {
    const dir = writeModule(sb, 'modules', 'described', {
      manifest: '# summary: a described module\n# description:\n# The preamble.\n#\n# The second paragraph.\n',
      verbs: [verb('hi', 'say hi', 'echo "hi described"')],
    });
    const text = readFileSync(join(dir, 'module'), 'utf8');
    expect(text.indexOf('# command: hi ')).toBeGreaterThanOrEqual(0);
    expect(text.indexOf('# command: hi ')).toBeLessThan(text.indexOf('# description:'));
    expect((await read('described', 'validate')).code).toBe(0);
    const dispatch = await run(sb, ['described', 'hi']);
    expect(dispatch.code).toBe(0);
    expect(dispatch.stdout).toBe('hi described\n');
  });
});
