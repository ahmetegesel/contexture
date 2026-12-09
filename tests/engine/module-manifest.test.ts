import { beforeAll, describe, expect, it } from 'vitest';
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
  it('CT-MF1 [modules-r11, the-engine-p5]: the _module command validates a full manifest, refuses an unknown field word, and names its usage when the argument is missing', async () => {
    expect((await read('fullmod', 'validate')).code).toBe(0);
    const unknown = await read('fullmod', 'nosuch');
    expect(unknown.code).toBe(1);
    expect(unknown.stderr).toContain('ctx: _module: unknown field: nosuch');
    const missing = await run(sb, ['_module']);
    expect(missing.code).toBe(1);
    expect(missing.stderr).toContain('_module: usage:');
  });
});
