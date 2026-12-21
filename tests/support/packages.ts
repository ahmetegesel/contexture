import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { exec, type Run } from './exec';
import { copyExtensionTree, placeHostBinary } from './extension-copy';
import { ROOT } from './root';
import { put } from './tree';
import { CTX } from './ctx';

export const extPath = (sb: string, rel = ''): string => join(sb, '.contexture/extensions', rel);
export const recordPath = (sb: string, name: string): string => extPath(sb, `.state/${name}.files`);
export const recordText = (sb: string, name: string): string => readFileSync(recordPath(sb, name), 'utf8');
export const isExec = (path: string): boolean => (statSync(path).mode & 0o111) !== 0;
export const out = (r: Run): string => r.stdout.replace(/\n+$/, '');

export function newPkg(sb: string, name: string): string {
  const p = join(sb, 'catalog', name);
  mkdirSync(join(p, '.contexture/extensions'), { recursive: true });
  put(join(p, 'README.md'), '# fixture package\n');
  put(join(p, 'tests/fixture.test.ts'), '// an extension test never installs\n');
  put(join(p, 'AGENTS.workspace.md'), '@append @laws\n  fixture-law: a fixture law\n');
  put(join(p, 'docs/workspace/conventions.md'), '# seed\n');
  return p;
}

export function addModule(pkg: string, name: string, withData = false): void {
  const dir = join(pkg, '.contexture/extensions/modules', name);
  put(join(dir, 'module'), `# summary: the ${name} fixture module\n# version: 1.0.0\n# command: hello scripts/hello\n# description:\n# A fixture module for the extension overlay suite.\n`);
  put(join(dir, 'help/hello'), `summary: say hello from ${name}\n`);
  put(join(dir, 'scripts/hello'), `#!/bin/sh\necho "hello from ${name}"\n`, 0o755);
  put(join(dir, 'laws'), `@append @laws\n  ${name}-law: a fixture law\n`);
  if (withData) put(join(dir, 'data'), 'key: <a>/<b>\n');
}

// declareHook: append one hook line to a fixture module's manifest, before its description block
export function declareHook(pkg: string, module: string, point: string, file: string, block = false): void {
  const manifest = join(pkg, '.contexture/extensions/modules', module, 'module');
  const text = readFileSync(manifest, 'utf8');
  const at = text.indexOf('# description:');
  const head = at < 0 ? text : text.slice(0, at);
  const tail = at < 0 ? '' : text.slice(at);
  writeFileSync(manifest, `${head}# hook: ${point}${block ? ' block' : ''} ${file}\n${tail}`);
}

export function addFile(pkg: string, rel: string, text: string, mode = 0o644): void {
  put(join(pkg, '.contexture/extensions', rel), `${text}\n`, mode);
}

const entries = (dir: string): string[] => (existsSync(dir) ? readdirSync(dir).sort() : []);

export function writeManifest(pkg: string, version = '1.0.0', needs: readonly string[] = [], binaries: readonly string[] = [], containers: readonly (readonly [string, string])[] = []): void {
  const ext = join(pkg, '.contexture/extensions');
  const parts: string[] = [];
  const driver = entries(join(ext, 'storage/drivers'))[0];
  if (driver) parts.push(`driver storage/drivers/${driver}`);
  for (const m of entries(join(ext, 'modules'))) {
    const d = join(ext, 'modules', m);
    if (!statSync(d).isDirectory()) continue;
    if (existsSync(join(d, 'module')) || existsSync(join(d, 'scripts'))) {
      parts.push(`module modules/${m}`);
      continue;
    }
    if (existsSync(join(d, 'filters'))) parts.push(`filters modules/${m}/filters`);
    if (existsSync(join(d, 'hooks'))) parts.push(`hooks modules/${m}/hooks`);
    if (existsSync(join(d, 'laws'))) parts.push(`laws modules/${m}/laws`);
  }
  if (existsSync(join(ext, 'rhythms'))) parts.push('rhythms rhythms');
  if (entries(join(ext, 'laws')).length > 0) parts.push('laws laws');
  const name = pkg.split('/').pop();
  const head = [`# summary: fixture package ${name}`, `# version: ${version}`, `# kind: ${driver ? 'driver' : 'feature'}`];
  if (driver) head.push(`# driver: ${driver}`, '# format: 1');
  writeFileSync(join(pkg, 'manifest'), [...head, ...needs.map((n) => `# needs: ${n}`), ...binaries.map((b) => `# binary: ${b}`), ...containers.map(([n, f]) => `# container: ${n} ${f}`), ...parts.map((p) => `# part: ${p}`)].join('\n') + '\n');
}

export function install(sb: string, pkg: string): Promise<Run> {
  return exec(CTX, ['extension', 'install', pkg], { cwd: sb, timeout: 600_000 });
}

export function installPkg(sb: string, pkg: string, version = '1.0.0', needs: readonly string[] = []): Promise<Run> {
  writeManifest(pkg, version, needs);
  return install(sb, pkg);
}

// uninstall: ctx extension uninstall with the data answer given ahead (--keep-data or
// --delete-data), or none, so an extension holding data meets the question
export function uninstall(sb: string, target: string, answer: '' | '--keep-data' | '--delete-data' = '', env: Record<string, string> = {}): Promise<Run> {
  return exec(CTX, ['extension', 'uninstall', target, ...(answer ? [answer] : [])], { cwd: sb, env, timeout: 600_000 });
}

export function catalogCopy(sb: string, plugin: string): string {
  const from = join(ROOT, 'extensions', plugin);
  const to = join(sb, 'extensions', plugin);
  copyExtensionTree(from, to);
  // a copied package carries its host binary as a release archive does, the placed file alone
  placeHostBinary(from, to);
  return plugin;
}

// fixtureCopy: the thin second driver extension placed in the sandbox's catalog fallback under
// its extension name, installed by name as a catalog package is
export function fixtureCopy(sb: string): string {
  // the crate and its target are the suite's build, not the extension's payload
  const src = join(ROOT, 'tests/fixtures/storage-fixture');
  cpSync(src, join(sb, 'extensions/storage-fixture'), { recursive: true, filter: (p) => !p.startsWith(join(src, 'rust')) });
  return 'storage-fixture';
}
