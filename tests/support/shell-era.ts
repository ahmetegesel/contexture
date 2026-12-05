import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, cpSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { CTX } from './ctx';
import { exec } from './exec';
import { PLACED } from './native';
import { ROOT } from './root';
import { sandbox } from './sandbox';

// the five extensions the v0.89 line's official catalog ships
export const SHIPPED: readonly string[] = [
  'docs-discipline',
  'ast-doc-graph',
  'git',
  'starter-rhythms',
  'toolchain-filters',
];

// the tracked tree a v0.89.1 drawer is built from: the tag's loader, payload and catalog
const ARCHIVED: readonly string[] = ['base/AGENTS.md', 'base/.contexture', 'extensions'];

// A v0.89.1 shell era drawer built from its own tag: the tag's base payload lands as the
// drawer, the tag's extensions as the vendored catalog, and the five extensions install from
// that catalog through this build's verbs. The runtime copies are not planted yet: a test adds
// its units, data and extension fixtures while the drawer still reads current, then calls
// plantShellRuntime, which copies this binary to the engine entry and every placed path.
export async function shellEra(label = 'shell-era'): Promise<string> {
  const sb = sandbox(label);
  const tree = spawnSync('git', ['archive', '--format=tar', 'v0.89.1', '--', ...ARCHIVED], {
    cwd: ROOT,
    maxBuffer: 64 * 1024 * 1024,
  });
  if (tree.status !== 0) throw new Error(`git archive v0.89.1: ${tree.error ?? tree.stderr}`);
  const extract = spawnSync('tar', ['-x', '-p', '-f', '-', '-C', sb], { input: tree.stdout });
  if (extract.status !== 0) throw new Error(`tar: ${extract.error ?? extract.stderr}`);
  cpSync(join(sb, 'base/.contexture'), join(sb, '.contexture'), { recursive: true });
  cpSync(join(sb, 'base/AGENTS.md'), join(sb, 'AGENTS.md'));
  cpSync(join(sb, 'extensions'), join(sb, '.contexture/catalog'), { recursive: true });
  rmSync(join(sb, 'base'), { recursive: true, force: true });
  rmSync(join(sb, 'extensions'), { recursive: true, force: true });
  writeFileSync(join(sb, '.contexture/config'), '');
  plantShellTools(sb);
  for (const name of SHIPPED) {
    const r = await exec(CTX, ['extension', 'install', name], { cwd: sb });
    if (r.code !== 0) throw new Error(`shell-era install ${name}: ${r.stderr}`);
  }
  return sb;
}

const ENGINE = 'base/.contexture/ctx';

function place(sb: string, rel: string): void {
  const target = join(sb, rel.replace(/^base\//, ''));
  mkdirSync(dirname(target), { recursive: true });
  copyFileSync(CTX, target);
  chmodSync(target, 0o755);
}

// The seven placed storage and data paths, copies of this build as the v0.89.1 archive lays them
// down. The engine entry stays out: the drawer still reads current, so the setup verbs run.
function plantShellTools(sb: string): void {
  for (const rel of PLACED.filter((p) => p !== ENGINE)) place(sb, rel);
}

// Plants the format 0 marker too, the shape the v0.89.1 archive lays down. After this the drawer
// reads format 0 and every verb but ctx migrate refuses, so all setup writes happen before it.
export function plantShellRuntime(sb: string): void {
  plantShellTools(sb);
  place(sb, ENGINE);
}
