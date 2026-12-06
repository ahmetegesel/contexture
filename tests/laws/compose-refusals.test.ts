import { accessSync, appendFileSync, constants, copyFileSync, cpSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { CTX } from '../support/ctx';
import { exec } from '../support/exec';
import { compose, DOCS_MOD, GOLDEN, layer, layerBytes, synth, SYNTH } from '../support/laws';
import { chmodPlant, ROOT_USER } from '../support/plants';
import { fresh } from '../support/snapshot';
import { stage } from '../support/stage';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


const readable = (path: string): boolean => {
  try {
    accessSync(path, constants.R_OK);
    return true;
  } catch {
    return false;
  }
};

describe.concurrent('the compose refusals', () => {
  let composed: string;
  beforeAll(async () => {
    composed = synth();
    expect((await compose(composed)).code).toBe(0);
  });

  const refusal = async (sb: string, rc: number, ...names: string[]) => {
    const before = layerBytes(sb);
    const r = await compose(sb);
    expect(r.code).toBe(rc);
    for (const n of names) expect(r.stderr).toContain(n);
    expect(r.stderr).not.toContain('.contexture/');
    expect(layerBytes(sb)).toEqual(before);
  };













  it.skipIf(ROOT_USER)('[modules-r19] refuses rc2 an unreadable workspace overlay, writing nothing', async ({ onTestFinished, skip }) => {
    const sb = fresh(composed);
    const overlay = join(sb, 'AGENTS.workspace.md');
    writeFileSync(overlay, '@append @laws\n  workspace-law: a workspace overlay law\n');
    chmodPlant(overlay, 0o000, 0o644, onTestFinished);
    if (readable(overlay)) skip('the chmod plant did not take');
    await refusal(sb, 2, 'unreadable overlay');
  });



















  it.skipIf(ROOT_USER)('[modules-r19] refuses rc2 an unreadable install record, writing nothing', async ({ onTestFinished, skip }) => {
    const sb = fresh(composed);
    const record = join(sb, '.contexture/extensions/.state/alpha.files');
    chmodPlant(record, 0o000, 0o644, onTestFinished);
    if (readable(record)) skip('the chmod plant did not take');
    await refusal(sb, 2, 'unreadable install record');
  });

  it.skipIf(ROOT_USER)('[modules-r19] refuses rc2 an unreadable module laws fragment, writing nothing', async ({ onTestFinished, skip }) => {
    const sb = fresh(composed);
    const laws = join(sb, '.contexture/modules/beta/laws');
    chmodPlant(laws, 0o000, 0o644, onTestFinished);
    if (readable(laws)) skip('the chmod plant did not take');
    await refusal(sb, 2, 'unreadable laws fragment');
  });























  // the loader stops on a nonzero compose and reports its error line, so the refusal names the
  // payload path even when the folder holding it is gone











  it.skipIf(ROOT_USER)('[modules-r19] refuses rc2 a laws folder it cannot enter naming the core law source, writing nothing', async ({ onTestFinished, skip }) => {
    const sb = fresh(composed);
    const laws = join(sb, '.contexture/laws');
    chmodPlant(laws, 0o000, 0o755, onTestFinished);
    if (readable(join(laws, 'core.md'))) skip('the chmod plant did not take');
    const before = layerBytes(sb);
    const r = await compose(sb);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', 'compose: error: unreadable core law source of this workspace; restore it or reinstall the base payload, then run ctx compose\n']);
    expect(layerBytes(sb)).toEqual(before);
  });

  it("[modules-r19] ends by SIGPIPE when its stderr is a broken pipe, the layer written and its scratch already removed, as the shell composer's exit trap removed it", async () => {
    const sb = stage('posix', 'compose-broken-stderr');
    const brokenStderr = 'pipe(R, W) or die; close R; open(STDERR, ">&", \\*W) or die; close W; $SIG{PIPE} = "DEFAULT"; exec @ARGV or die';
    const r = await exec('perl', ['-e', brokenStderr, CTX, 'compose'], { cwd: sb });
    expect(r.code).toBe(141);
    expect(layerBytes(sb)?.equals(readFileSync(GOLDEN))).toBe(true);
    expect(readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('law-compose.'))).toEqual([]);
  });















});
