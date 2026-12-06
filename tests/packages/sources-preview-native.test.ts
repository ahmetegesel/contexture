import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, declareHook, newPkg, recordPath, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';


// The declaration preview: every install prints what the extension declares before the installer
// writes, a re-install adds the changed set, and an installer refusal after the preview leaves
// the tree as it found it.

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env, timeout: 240_000 });
const from = (sb: string, source: string, env: Record<string, string> = {}): Promise<Run> =>
  run(sb, ['extension', 'install', source], env);
const confText = (sb: string): string => {
  const p = join(sb, '.contexture', 'config');
  return existsSync(p) ? readFileSync(p, 'utf8').replace(/^record\.format: 1\n/, '') : '';
};

function addLine(pkg: string, module: string, line: string): void {
  const file = join(pkg, '.contexture/extensions/modules', module, 'module');
  writeFileSync(file, readFileSync(file, 'utf8').replace('# description:', `${line}\n# description:`));
}

function declared(name: string): string {
  return `extension install: preview of ${name} (./catalog/${name})
  commands: ${name}: hello
  hooked events: ${name}: load-end block
  filtered commands: ${name}: pvfilter
  needs: sh
  binaries: modules/${name}/bin/tool aarch64-apple-darwin dist/tool
  containers: none
  the command is the go; this preview prints before any write
`;
}

describe('extension sources: the declaration preview', () => {





















  it('[the-engine-r22] an installer refusal prints the preview first and writes nothing', async () => {
    const sb = stage('posix', 'preview-refusal');
    const p = newPkg(sb, 'pvbad');
    addModule(p, 'pvbad');
    addLine(p, 'pvbad', '# command: ghost nosuchprogram');
    writeManifest(p);
    const before = treeState(sb);
    const r = await from(sb, './catalog/pvbad');
    expect(r.code).toBe(1);
    expect(r.stdout).toContain('extension install: preview of pvbad (./catalog/pvbad)');
    expect(r.stdout).toContain('  commands: pvbad: hello, pvbad: ghost');
    expect(r.stderr).toContain('nosuchprogram');
    expect(existsSync(recordPath(sb, 'pvbad'))).toBe(false);
    expect(treeState(sb)).toBe(before);
  });














});
