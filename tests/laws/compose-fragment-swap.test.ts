import { readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { launch } from '../support/exec';
import { compose, layerBytes, synth } from '../support/laws';
import { fresh } from '../support/snapshot';
import { CTX } from '../support/ctx';

const BETA = '.contexture/modules/beta/laws';
const ALPHA_EXTRA = '.contexture/extensions/laws/alpha-extra';

// the composer's test seam: it marks the named fragment's check on stderr and waits for one
// stdin line, so this swap lands between the check and the read rather than racing them
async function swap(sb: string, rel: string, act: () => void) {
  const marker = `compose: seam: ${rel}\n`;
  const run = launch(CTX, ['compose'], {
    cwd: sb,
    env: { CTX_COMPOSE_LAW_SEAM: '1', CTX_COMPOSE_LAW_SEAM_AT: rel },
    input: null,
  });
  let seen = '';
  await new Promise<void>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`the compose seam never marked ${rel}`)), 10_000);
    run.child.stderr?.on('data', (b: Buffer) => {
      seen += b.toString('utf8');
      if (seen.includes(marker)) {
        clearTimeout(timer);
        resolve();
      }
    });
    run.child.on('close', () => {
      clearTimeout(timer);
      reject(new Error(`compose ended before the seam marked ${rel}: ${seen}`));
    });
  });
  act();
  run.child.stdin?.end('go\n');
  return run.result;
}

describe.concurrent('the compose fragment swap', () => {
  let composed: string;
  beforeAll(async () => {
    composed = synth();
    expect((await compose(composed)).code).toBe(0);
  });

  it('[practice/compose-fragment] refuses rc2 a module laws fragment that vanishes between its check and its read, naming the module, writing nothing', async () => {
    const sb = fresh(composed);
    const before = layerBytes(sb);
    const r = await swap(sb, BETA, () => rmSync(join(sb, BETA)));
    expect(r.code).toBe(2);
    expect(r.stderr).toContain("module 'beta': the laws fragment vanished while composing; run ctx compose again");
    expect(layerBytes(sb)).toEqual(before);
  });

  it('[practice/compose-fragment] refuses rc2 a module laws fragment that changes between its check and its read, naming the module, writing nothing', async () => {
    const sb = fresh(composed);
    const before = layerBytes(sb);
    const r = await swap(sb, BETA, () => writeFileSync(join(sb, BETA), '# swapped\n'));
    expect(r.code).toBe(2);
    expect(r.stderr).toContain("module 'beta': the laws fragment changed while composing; run ctx compose again");
    expect(layerBytes(sb)).toEqual(before);
  });

  it('[practice/compose-fragment] refuses rc2 a module laws fragment rewritten to the same length between its check and its read when its modified time changed, naming the module, writing nothing', async () => {
    const sb = fresh(composed);
    const fragment = join(sb, BETA);
    const older = new Date(Date.now() - 60_000);
    utimesSync(fragment, older, older);
    const before = layerBytes(sb);
    const r = await swap(sb, BETA, () => {
      writeFileSync(fragment, readFileSync(fragment, 'utf8').replaceAll('beta', 'BETA'));
    });
    expect(r.code).toBe(2);
    expect(r.stderr).toContain("module 'beta': the laws fragment changed while composing; run ctx compose again");
    expect(layerBytes(sb)).toEqual(before);
  });

  it('[practice/compose-fragment] refuses rc2 a standalone law fragment that vanishes between its check and its read, naming it, writing nothing', async () => {
    const sb = fresh(composed);
    const before = layerBytes(sb);
    const r = await swap(sb, ALPHA_EXTRA, () => rmSync(join(sb, ALPHA_EXTRA)));
    expect(r.code).toBe(2);
    expect(r.stderr).toContain("standalone law fragment 'alpha-extra' vanished while composing; run ctx compose again");
    expect(layerBytes(sb)).toEqual(before);
  });
});
