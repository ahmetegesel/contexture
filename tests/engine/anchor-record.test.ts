import { cpSync, existsSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec, type Run } from '../support/exec';
import { sandbox } from '../support/sandbox';

const run = (sb: string, args: readonly string[]): Promise<Run> => exec(CTX, args, { cwd: sb });

// the record's clock fields are the only bytes two runs of the same commands can differ by
const maskTimes = (text: string): string => text.replace(/\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z/g, '<time>');

describe('ctx record and store verbs with the runtime anchor removed', () => {
  it('[the-engine-r19] runs a load, a note add, and a store put and get with the runtime anchor removed, each answering as with it', async () => {
    const seed = sandbox('anchor-record-seed');
    expect((await run(seed, ['init', '--extensions=none', '--non-interactive'])).code).toBe(0);
    expect((await run(seed, ['unit', 'bootstrap', 'anchor-unit', 'the anchor outside case'])).code).toBe(0);
    const pair = sandbox('anchor-record-twins');
    const withAnchor = join(pair, 'with');
    const withoutAnchor = join(pair, 'without');
    // verbatimSymlinks keeps the seven relative links relative, so removing the anchor alone
    // dangles them instead of re-pointing them at the binary
    cpSync(seed, withAnchor, { recursive: true, verbatimSymlinks: true });
    cpSync(seed, withoutAnchor, { recursive: true, verbatimSymlinks: true });
    rmSync(join(withoutAnchor, '.contexture/runtime'), { force: true });
    rmSync(join(withoutAnchor, '.contexture/runtime.exe'), { force: true });
    expect(
      existsSync(join(withAnchor, '.contexture/runtime')) || existsSync(join(withAnchor, '.contexture/runtime.exe')),
      'the seeded workspace carries its runtime anchor',
    ).toBe(true);
    expect(existsSync(join(withoutAnchor, '.contexture/runtime'))).toBe(false);
    expect(existsSync(join(withoutAnchor, '.contexture/runtime.exe'))).toBe(false);
    const commands: readonly (readonly string[])[] = [
      ['unit', 'load', 'anchor-unit'],
      ['unit', 'note', 'add', 'anchor-unit', '--what=the-anchor-note'],
      ['store', 'put', 'containers/anchor', '--description=the-anchor-container', '--minting=given', '--add-fields=text: optional line'],
      ['store', 'get', 'containers/anchor'],
    ];
    for (const argv of commands) {
      const label = argv.join(' ');
      const withIt = await run(withAnchor, argv);
      const without = await run(withoutAnchor, argv);
      expect({ label, code: without.code, stderr: without.stderr, stdout: maskTimes(without.stdout) }).toEqual({
        label,
        code: withIt.code,
        stderr: withIt.stderr,
        stdout: maskTimes(withIt.stdout),
      });
      expect(withIt.code, label).toBe(0);
      expect(withIt.stderr, label).toBe('');
    }
    expect((await run(withoutAnchor, ['store', 'get', 'containers/anchor'])).stdout).toContain('description: "the-anchor-container"');
  });
});
