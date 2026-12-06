import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect, describe, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { extPath, newPkg, recordPath, recordText, uninstall, writeManifest } from '../support/packages';
import { MODE_MASK, PLAIN_MODE } from '../support/plants';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';
import { CTX } from '../support/ctx';


// the release triples a '# binary:' line names, the same words the release assets use
const APPLE = 'aarch64-apple-darwin';
const LINUX = 'x86_64-unknown-linux-musl';
const INTEL = 'x86_64-apple-darwin';

const sandbox = (label: string): string => stage('posix', label);
const ctx = (sb: string, args: string[], env: Record<string, string> = {}): Promise<Run> => exec(CTX, args, { cwd: sb, env, timeout: 600_000 });
const installAs = (sb: string, pkg: string, platform: string, flags: string[] = []): Promise<Run> =>
  ctx(sb, ['extension', 'install', ...flags, pkg.startsWith('catalog/') ? `./${pkg}` : pkg], { CTX_PLATFORM: platform });

function toolPkg(sb: string, name: string, module = 'binmod', platforms: readonly string[] = [APPLE, LINUX]): string {
  const p = newPkg(sb, name);
  const dir = join(p, '.contexture/extensions/modules', module);
  put(join(dir, 'module'), `# summary: the ${name} binary fixture\n# version: 1.0.0\n# command: tool bin/tool\n# description:\n# A fixture module running an installed binary.\n`);
  put(join(dir, 'help/tool'), 'summary: run the installed tool\n');
  const binaries: string[] = [];
  platforms.forEach((platform, i) => {
    const file = `dist/tool-${i}`;
    put(join(p, file), `#!/bin/sh\necho ${platform}\n`, PLAIN_MODE);
    binaries.push(`modules/${module}/bin/tool ${platform} ${file}`);
  });
  writeManifest(p, '1.0.0', [], binaries);
  return p;
}

const installed = (sb: string, module = 'binmod'): string => extPath(sb, `modules/${module}/bin/tool`);
const mode = (p: string): string => (statSync(p).mode & MODE_MASK).toString(8);
const ignoreText = (sb: string): string => (existsSync(extPath(sb, '.gitignore')) ? readFileSync(extPath(sb, '.gitignore'), 'utf8') : '');

const git = (cwd: string, args: string[]): Promise<Run> => exec('git', ['-c', 'user.name=ctx', '-c', 'user.email=ctx@example.invalid', ...args], { cwd, timeout: 120_000 });

describe.concurrent('the extension binary lines', () => {



























































  it('[the-engine-r23, modules-r16] a malformed binary line refuses at the manifest read naming the line, before any write', async () => {
    const sb = sandbox('pkg-bin-malformed');
    const p = toolPkg(sb, 'pkg-bin', 'binmod', [APPLE]);
    writeManifest(p, '1.0.0', [], ['/modules/binmod/bin/tool aarch64-apple-darwin dist/tool-0']);
    const before = treeState(sb);
    const r = await installAs(sb, 'catalog/pkg-bin', APPLE);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('malformed extension manifest: package-file: error: line ');
    expect(r.stderr).toContain('the binary installed path is relative to .contexture/extensions');
    expect(treeState(sb)).toBe(before);
  });



















  it('[the-engine-r23, modules-r16] a re-install that drops the binary line removes the file and its ignore line', async () => {
    const sb = sandbox('pkg-bin-drop');
    const p = toolPkg(sb, 'pkg-bin');
    expect((await installAs(sb, 'catalog/pkg-bin', APPLE)).code).toBe(0);
    writeManifest(p, '1.0.0', [], []);
    const again = await installAs(sb, 'catalog/pkg-bin', APPLE);
    expect(again.code, again.stderr).toBe(0);
    expect(existsSync(installed(sb))).toBe(false);
    expect(ignoreText(sb)).toBe('');
  });














  it('[the-engine-r23, modules-r16] an installed path that is a directory on a re-install refuses naming it', async () => {
    const sb = sandbox('pkg-bin-directory');
    toolPkg(sb, 'pkg-bin', 'binmod', [APPLE]);
    expect((await installAs(sb, 'catalog/pkg-bin', APPLE)).code).toBe(0);
    rmSync(installed(sb));
    mkdirSync(installed(sb), { recursive: true });
    const r = await installAs(sb, 'catalog/pkg-bin', APPLE);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain('path conflict: .contexture/extensions/modules/binmod/bin/tool is a directory');
  });
















































  it('[the-engine-r23, modules-r16] a fresh clone whose extension root is machine state bare-installs the clone machine\'s own file from the extension source', async () => {
    const sb = sandbox('pkg-bin-clone');
    toolPkg(sb, 'pkg-bin');
    writeFileSync(join(sb, '.gitignore'), [
      '*',
      '!.gitignore',
      '!.contexture/',
      '.contexture/*',
      '!.contexture/config',
      '!.contexture/laws/',
      '!.contexture/laws/**',
      '!.contexture/modules/',
      '!.contexture/modules/**',
      '.contexture/modules/unit/scripts/data',
      '!.contexture/rhythms/',
      '!.contexture/rhythms/**',
      '.contexture/ctx',
      '.contexture/storage/',
      '.contexture/extensions/',
      '!catalog/',
      '!catalog/**',
      '',
    ].join('\n'));
    writeFileSync(join(sb, '.contexture/config'), 'extension.pkg-bin: ./catalog/pkg-bin\n');
    expect((await git(sb, ['init', '-q'])).code).toBe(0);
    expect((await git(sb, ['add', '-A'])).code).toBe(0);
    expect((await git(sb, ['commit', '-q', '-m', 'the extension source and its declaration'])).code).toBe(0);
    expect(existsSync(join(sb, '.contexture/extensions'))).toBe(false);
    for (const [target, platform] of [['clone-linux', LINUX], ['clone-apple', APPLE]] as const) {
      const clone = `${sb}-${target}`;
      expect((await git(dirname(sb), ['clone', '-q', sb, clone])).code).toBe(0);
      expect(existsSync(join(clone, '.contexture/extensions'))).toBe(false);
      expect(existsSync(recordPath(clone, 'pkg-bin'))).toBe(false);
      const bare = await ctx(clone, ['extension', 'install'], { CTX_PLATFORM: platform });
      expect(bare.code, bare.stdout + bare.stderr).toBe(0);
      expect(readFileSync(installed(clone), 'utf8')).toContain(platform);
      expect(existsSync(recordPath(clone, 'pkg-bin'))).toBe(true);
      expect(ignoreText(clone)).toBe('/modules/binmod/bin/tool\n');
    }
  });
});
