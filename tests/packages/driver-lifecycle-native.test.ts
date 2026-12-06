import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { twinPkg } from '../support/twin';
import { CTX } from '../support/ctx';


const SLOW = { timeout: 1_200_000 };
const sandbox = (label = 'drv') => stage('posix', label);
const ctx = (sb: string, args: readonly string[], env: Record<string, string> = {}, input = ''): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, input, timeout: 600_000 });
const install = (sb: string, pkg: string, ...flags: string[]) => ctx(sb, ['extension', 'install', pkg, ...flags]);
const uninstall = (sb: string, pkg: string, ...flags: string[]) => ctx(sb, ['extension', 'uninstall', pkg, ...flags]);
const resolver = (sb: string, args: readonly string[], input = '') =>
  exec('./.contexture/storage/scripts/driver-resolver', args, { cwd: sb, input, env: { CTX_ROOT: sb } });
const keys = async (sb: string, driver: string, ns: string): Promise<string[]> =>
  JSON.parse((await resolver(sb, [`--driver=${driver}`, 'store.list', ns])).stdout).keys;
const scan = async (sb: string, driver: string, ns: string): Promise<string> => (await resolver(sb, [`--driver=${driver}`, 'store.scan', ns])).stdout;
const moveState = async (sb: string): Promise<string> => (await resolver(sb, ['move-state'])).stdout.trim();
const conf = (sb: string): string => (existsSync(join(sb, '.contexture/config')) ? readFileSync(join(sb, '.contexture/config'), 'utf8') : '');
// tree: the workspace's fingerprint, the drawer's scratch and the fixture catalog aside
const tree = (sb: string): string => treeState(sb).split('\n').filter((l) => !l.startsWith('.contexture/tmp') && !l.startsWith('catalog/')).join('\n');
// unconfigure: storage.driver removed as a crash between a move's switch and its record leaves
// it, written to the configuration directly, since ctx store config refuses a hand switch
const unconfigure = (sb: string): void =>
  writeFileSync(join(sb, '.contexture/config'), conf(sb).split('\n').filter((l) => !l.startsWith('storage.driver:')).join('\n'));
// putInto: a put into a driver other than the configured one, the configuration naming it for
// the call alone, since a one off override reads only
async function putInto(sb: string, driver: string, ns: string, key: string, value: string): Promise<Run> {
  const saved = conf(sb);
  writeFileSync(join(sb, '.contexture/config'), `${saved.split('\n').filter((l) => l !== '' && !l.startsWith('storage.driver:')).map((l) => `${l}\n`).join('')}storage.driver: ${driver}\n`);
  try {
    return await resolver(sb, ['store.put', ns, key], value);
  } finally {
    writeFileSync(join(sb, '.contexture/config'), saved);
  }
}
const runs = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((n) => n.startsWith('driver-run.'));
const ANSWER = "this needs the human's answer, backup (--backup-old) or delete (--delete-old): relay the question and run it again with the flag the human chooses (the answer is the human's, never a default)";

async function seed(sb: string): Promise<void> {
  expect((await ctx(sb, ['unit', 'bootstrap', 'demo', 'a unit to move'])).code).toBe(0);
  expect((await ctx(sb, ['unit', 'record', 'demo', '--what=an event to move'])).code).toBe(0);
}

async function waitFor(path: string, ms = 240_000): Promise<number> {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (existsSync(path)) {
      const pid = Number(readFileSync(path, 'utf8').trim());
      if (pid > 0) return pid;
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`waitFor: ${path} never appeared`);
}

// behaviorSeams: the twin's driver read from the copy the behavior test makes under the
// sandbox's scratch, where the fail-behavior seam refuses every call and slow-behavior holds one
function behaviorSeams(p: string): string {
  const drv = join(p, '.contexture/extensions/storage/drivers/twin/driver');
  const seams = [
    'case "$0" in */.contexture/tmp/*)',
    '  w=${0%/.contexture/tmp/*}/.contexture',
    '  [ ! -f "$w/twin-seams/fail-behavior" ] || exit 2',
    '  if [ -f "$w/twin-seams/slow-behavior" ]; then echo $$ > "$w/tmp/twin-behavior.pid"; exec sleep 60; fi ;;',
    'esac',
  ].join('\n');
  writeFileSync(drv, readFileSync(drv, 'utf8').replace('#!/bin/sh\n', () => `#!/bin/sh\n${seams}\n`));
  return p;
}

// unchanged: the run that failed left the workspace as it found it: the fingerprint, no
// freeze, no run folder
async function unchanged(sb: string, before: string): Promise<void> {
  expect(tree(sb)).toBe(before);
  expect(await moveState(sb)).toBe('free');
  expect(runs(sb)).toEqual([]);
}









































































































































































































































































































































































































































describe.concurrent('a driver extension carries no module part', () => {
  it('[plugins-r9, modules-r16] the manifest reader refuses a driver extension declaring a module part', async () => {
    const sb = sandbox();
    const p = twinPkg(sb);
    const mod = join(p, '.contexture/extensions/modules/extra');
    put(join(mod, 'module'), '# summary: an extra module\n# version: 1.0.0\n# description:\n# A module a driver extension may not carry.\n');
    writeFileSync(join(p, 'manifest'), `${readFileSync(join(p, 'manifest'), 'utf8')}# part: module modules/extra\n`);
    const r = await install(sb, p, '--backup-old');
    expect([r.code, r.stderr]).toEqual([1, 'extension-install: malformed extension manifest: package-file: error: a driver extension carries no module part (its install and uninstall move the record)\n']);
  });
});
