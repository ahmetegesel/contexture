import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { hookFile, verb, writeModule } from '../support/modules';
import { NATIVE_BINARY } from '../support/native';
import { sandbox } from '../support/sandbox';

const run = (sb: string, args: readonly string[]) => exec(CTX, args, { cwd: sb });

describe('a machine drawer: the runtime it starts is the running binary', () => {
  it('carries no engine entry, record.format 2, and still fires the point hooks, the ref owner get, and the docs index path', async () => {
    const sb = sandbox('machine-drawer');
    const init = await exec(NATIVE_BINARY, ['init', '--extensions=none', '--non-interactive'], { cwd: sb });
    expect(init.code, init.stderr).toBe(0);
    expect(existsSync(join(sb, '.contexture/ctx'))).toBe(false);
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('record.format: 2');
    writeModule(sb, 'modules', 'probe', {
      manifest: '# summary: the machine point probe\n',
      hooks: [
        hookFile('load-pre', 'hooks/10-pre.sh', 'echo load-pre >> "$CTX_ROOT/marker.log"'),
        hookFile('load-post', 'hooks/10-post.sh', 'echo load-post >> "$CTX_ROOT/marker.log"'),
        hookFile('load-end', 'hooks/10-load.sh', 'echo load-end >> "$CTX_ROOT/marker.log"'),
      ],
    });
    writeModule(sb, 'modules', 'memos', {
      manifest: '# summary: the ref owner probe\n',
      verbs: [verb('get', 'read one memo', 'if [ "$1" = x ]; then echo ok; else exit 1; fi')],
    });
    expect((await run(sb, ['unit', 'begin', 'probe', '--objective=a machine unit'])).code).toBe(0);
    expect((await run(sb, ['unit', 'scope', 'begin', 'probe', 'first', '--objective=fire the landing'])).code).toBe(0);
    let load = '';
    for (let page = 1; page <= 4; page++) {
      const r = await run(sb, ['unit', 'load', 'probe', ...(page === 1 ? [] : [String(page)])]);
      expect(r.code, r.stderr).toBe(0);
      load += r.stdout;
      if (load.includes('LOAD COMPLETE')) break;
    }
    expect(load).toContain('LOAD COMPLETE');
    expect((await run(sb, ['unit', 'check', 'probe'])).code).toBe(0);
    const marker = readFileSync(join(sb, 'marker.log'), 'utf8').split('\n').filter(Boolean);
    expect([...new Set(marker)].sort()).toEqual(['load-end', 'load-post', 'load-pre']);
    expect((await run(sb, ['unit', 'note', 'add', 'probe', '--what=ref owner', '--ref=memos#x'])).code).toBe(0);
    const missing = await run(sb, ['unit', 'note', 'add', 'probe', '--what=ref owner missing', '--ref=memos#y']);
    expect(missing.code).toBe(1);
    expect(missing.stderr).toBe('refused: note add: memos#y names nothing; check the address or drop the flag (--ref)\n');
  });
});
