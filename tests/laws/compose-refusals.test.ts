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

  it('[modules-r19] reads the workspace overlay only for its slugs: a unique overlay law passes and stays out of the layer', async () => {
    const sb = synth('overlay-clean.md');
    expect((await compose(sb)).code).toBe(0);
    expect(layer(sb)).not.toContain('workspace-law');
  });

  it('[modules-r19] refuses rc1 a slug duplicated across the layer and the workspace overlay, naming both, writing nothing', async () => {
    const sb = fresh(composed);
    copyFileSync(join(SYNTH, 'overlay-duplicate.md'), join(sb, 'AGENTS.workspace.md'));
    await refusal(sb, 1, "duplicate law slug 'alpha-law'", 'AGENTS.workspace.md');
  });

  it.skipIf(ROOT_USER)('[modules-r19] refuses rc2 an unreadable workspace overlay, writing nothing', async ({ onTestFinished, skip }) => {
    const sb = fresh(composed);
    const overlay = join(sb, 'AGENTS.workspace.md');
    writeFileSync(overlay, '@append @laws\n  workspace-law: a workspace overlay law\n');
    chmodPlant(overlay, 0o000, 0o644, onTestFinished);
    if (readable(overlay)) skip('the chmod plant did not take');
    await refusal(sb, 2, 'unreadable overlay');
  });

  it('[modules-r19] refuses rc1 a @replace fragment, writing nothing', async () => {
    const sb = fresh(composed);
    writeFileSync(join(sb, '.contexture/modules/beta/laws'), '@replace @laws\n  x-law: x\n');
    await refusal(sb, 1, '@replace');
  });

  it('[modules-r11, modules-r19] refuses rc1 a module manifest carrying a requires line, naming the module and the rule, writing nothing', async () => {
    const sb = fresh(composed);
    appendFileSync(join(sb, '.contexture/modules/beta/module'), '# requires: x\n');
    await refusal(sb, 1, "module 'beta'", 'requires is reserved');
  });

  it('[modules-r19] refuses rc2 a recorded standalone law fragment that is missing, writing nothing', async () => {
    const sb = fresh(composed);
    rmSync(join(sb, '.contexture/extensions/laws/alpha-extra'));
    await refusal(sb, 2, 'missing or unreadable standalone law fragment');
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

  it('[modules-r19] refuses rc1 an edited core whose block skeleton changed, writing nothing', async () => {
    const sb = fresh(composed);
    const core = join(sb, '.contexture/laws/core.md');
    let dropping = false;
    const edited = readFileSync(core, 'utf8')
      .split('\n')
      .filter((l) => {
        if (l === '@record') dropping = true;
        else if (dropping && l.startsWith('@')) dropping = false;
        return !dropping;
      })
      .join('\n');
    writeFileSync(core, edited);
    await refusal(sb, 1, 'core law source', 'block skeleton');
  });

  it('[modules-r19] refuses rc2 a missing core source, writing nothing', async () => {
    const sb = fresh(composed);
    rmSync(join(sb, '.contexture/laws/core.md'));
    await refusal(sb, 2, 'missing core law source');
  });

  // the loader stops on a nonzero compose and reports its error line, so the refusal names the
  // payload path even when the folder holding it is gone
  it('[modules-r19] refuses rc2 a missing laws folder naming the core law source, writing nothing', async () => {
    const sb = fresh(composed);
    rmSync(join(sb, '.contexture/laws'), { recursive: true });
    const before = layerBytes(sb);
    for (const args of [[], ['--check']]) {
      const r = await compose(sb, ...args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([2, '', 'compose: error: missing core law source of this workspace; restore it or reinstall the base payload, then run ctx compose\n']);
    }
    expect(layerBytes(sb)).toEqual(before);
  });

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

  it('refuses rc1 an unknown argument', async () => {
    expect((await compose(fresh(composed), '--bogus')).code).toBe(1);
  });

  it("[modules-r19] refuses rc1 an old overlay's docs-first beside the composed docs module, writing no layer", async () => {
    const sb = stage('posix', 'laws-docs-overlay');
    cpSync(DOCS_MOD, join(sb, '.contexture/extensions/modules/docs'), { recursive: true });
    writeFileSync(join(sb, 'AGENTS.workspace.md'), '@append @laws\n  docs-first: the overlay twin\n');
    const r = await compose(sb);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("duplicate law slug 'docs-first'");
    expect(r.stderr).toContain('AGENTS.workspace.md');
    expect(layerBytes(sb)).toBeUndefined();
  });
});
