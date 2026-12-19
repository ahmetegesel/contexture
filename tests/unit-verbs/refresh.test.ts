import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { fresh, seed } from '../support/snapshot';
import { seedUnit, unit } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


function hook(sb: string, mod: string, name: string, body: string, block = false): void {
  mkdirSync(join(sb, '.contexture/modules', mod, 'hooks'), { recursive: true });
  writeFileSync(join(sb, '.contexture/modules', mod, 'module'), `# hook: refresh${block ? ' block' : ''} hooks/${name}\n`);
  writeFileSync(join(sb, '.contexture/modules', mod, 'hooks', name), `#!/bin/sh\n${body}`, { mode: 0o755 });
}

const refresh = async (sb: string): Promise<number> => (await unit(sb, 'refresh', 'refresh-unit')).code;

describe.concurrent('ctx unit refresh: the audit rc wins over the hook rc', () => {
  let sb0: string;
  beforeAll(async () => {
    sb0 = await seed((sb) => seedUnit(sb, 'refresh-unit', 'refresh semantics unit'), 'posix', 'refresh');
  });

  it('H [the-engine-r13, modules-r5]: a clean refresh answers rc 0; a warn hook warns on stderr and keeps rc 0; a block hook fails it rc 1', async () => {
    const sb = fresh(sb0);
    expect(await refresh(sb)).toBe(0);
    hook(sb, 'warnmod', 'w', 'exit 3\n');
    const warned = await unit(sb, 'refresh', 'refresh-unit');
    expect(warned.code).toBe(0);
    expect(warned.stderr).toContain('hook failed at refresh: warnmod: hooks/w (rc=3); continuing');
    hook(sb, 'blockmod', 'b', 'exit 4\n', true);
    expect(await refresh(sb)).toBe(1);
  });
});
