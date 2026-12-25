import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { exec, type Run } from '@support/exec';
import { ROOT } from '@support/root';
import { sandbox } from '@support/sandbox';
import { seed, seedSteps } from '@support/snapshot';
import type { Driver } from '@support/stage';
import { store } from '@support/store';
import { answer } from '@support/wire';
import { git, gitCommit, gitInit } from './git';
import { CTX } from '@support/ctx';

export const PLUGIN = join(ROOT, 'extensions/docs-discipline');
export const MODULE = join(PLUGIN, '.contexture/extensions/modules/docs');
export const TESTS = join(PLUGIN, 'tests');
export const WRITE = join(TESTS, 'write');
export const SAMPLE = join(TESTS, 'sample');
export const STAGED_SCRIPTS = '.contexture/extensions/modules/docs/scripts';
// the one line the unit-form nudge leads with when the corpus holds workspace/conventions
export const CONVENTIONS_LINE = 'The workspace conventions bind: read them with ctx docs query workspace conventions; the summary of the rules is there.';
// the folder the module's data file declares for the corpus under posix
export const CORPUS = /^root: (.+)$/m.exec(readFileSync(join(MODULE, 'data'), 'utf8'))?.[1] ?? 'docs';
const IN_DRAWER = CORPUS.startsWith('.contexture/');

export function addModule(sb: string): void {
  const dest = join(sb, '.contexture/extensions/modules/docs');
  cpSync(MODULE, dest, { recursive: true });
  // a copied module answers its verbs from the host binary, as an install places it
  const dist = placeDist();
  if (dist) {
    mkdirSync(join(dest, 'bin'), { recursive: true });
    copyFileSync(dist, join(dest, 'bin', `docs${BIN_SUFFIX}`));
  }
  seedDeclarations(sb);
}

const BIN_SUFFIX = process.platform === 'win32' ? '.exe' : '';

// The host's release triple, as the manifest's binary lines spell it.
export const HOST_TRIPLE =
  process.platform === 'darwin'
    ? process.arch === 'arm64'
      ? 'aarch64-apple-darwin'
      : 'x86_64-apple-darwin'
    : process.arch === 'arm64'
      ? 'aarch64-unknown-linux-musl'
      : 'x86_64-unknown-linux-musl';

// The extension install reads the matching '# binary:' file from the source tree before the
// overlay; the suite's global setup builds and places rust/dist/<triple>/docs once before workers
// (tests/support/global-setup.ts). Workers never write the shared dist: a placeDist call verifies
// the placed file and returns it, refusing when the global setup did not place it. A folder-source
// install also refuses a payload file at the installed binary's path, so the module itself never
// keeps bin/docs in the source tree; the sandbox copies get it from here.
export function placeDist(): string {
  const dest = join(PLUGIN, 'rust', 'dist', HOST_TRIPLE, `docs${BIN_SUFFIX}`);
  if (!existsSync(dest)) {
    throw new Error(`the docs binary is not placed at rust/dist/${HOST_TRIPLE}/docs${BIN_SUFFIX}: the suite global setup builds and places it before workers (tests/support/global-setup.ts)`);
  }
  return dest;
}

function placeOf(sb: string, driver: Driver): string {
  return driver === 'fixture' ? join(sb, '.contexture/fixture') : join(sb, CORPUS);
}

function seedDeclarations(sb: string, driver: Driver = 'posix'): void {
  const from = join(MODULE, 'declarations');
  const root = join(placeOf(sb, driver), '_decl');
  if (!existsSync(from)) return;
  mkdirSync(join(root, 'doc'), { recursive: true });
  for (const name of readdirSync(from)) {
    const dest = name === 'doc' || name === 'repo_version' ? join(root, `${name}.md`) : join(root, 'doc', `${name}.md`);
    cpSync(join(from, name), dest);
  }
}

function docsEnv(sb: string): Record<string, string> {
  return {
    ...process.env as Record<string, string>,
    CTX_ROOT: sb,
    CTX_MODULE: 'docs',
    CTX_MODULE_DIR: join(sb, '.contexture/extensions/modules/docs'),
    CTX_BIN: CTX,
    LC_ALL: 'C',
    GIT_CEILING_DIRECTORIES: dirname(sb),
  };
}

function upgradeWire(sb: string): string {
  const bin = join(sb, '.contexture/extensions/modules/docs/bin', `docs${BIN_SUFFIX}`);
  const r = spawnSync(bin, ['lifecycle', 'upgrade'], { cwd: sb, env: docsEnv(sb), encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`docs lifecycle upgrade failed rc ${r.status}: ${r.stderr}`);
  return r.stdout;
}

function landWire(sb: string, wire: string): void {
  const chunks = wire.split('\n\n').map((c) => (c.endsWith('\n') ? c : `${c}\n`)).filter((c) => c.trim().length > 0);
  for (const chunk of chunks) {
    const r = spawnSync(CTX, ['_data', 'record-write'], { cwd: sb, env: docsEnv(sb), input: chunk, encoding: 'utf8' });
    if (r.status !== 0) throw new Error(`landing converted docs failed rc ${r.status}: ${r.stderr}`);
  }
}

function addDocs(sb: string, driver: Driver = 'posix'): void {
  addModule(sb);
  seedDeclarations(sb, driver);
  const place = placeOf(sb, driver);
  cpSync(join(SAMPLE, 'docs'), place, { recursive: true });
  const wire = upgradeWire(sb);
  for (const [key] of stagedDocs()) {
    const [repo, slug] = key.split('/');
    rmSync(join(place, repo, `${slug}.md`), { force: true });
  }
  landWire(sb, wire);
  copyFileSync(join(SAMPLE, 'backlog.md'), join(sb, 'backlog.md'));
}

export interface DocsOptions {
  input?: string | Buffer;
  env?: Record<string, string>;
  // the call's kill ceiling, the exec default unless given
  timeout?: number;
}

export function docs(sb: string, args: readonly string[], { input = '', env = {}, timeout }: DocsOptions = {}): Promise<Run> {
  return exec(CTX, ['docs', ...args], { cwd: sb, input, env: { GIT_CEILING_DIRECTORIES: dirname(sb), ...env }, timeout });
}

export async function putDocs(sb: string, driver: Driver, docsByKey: Record<string, string | Buffer>): Promise<void> {
  seedDeclarations(sb, driver);
  const bin = join(sb, '.contexture/extensions/modules/docs/bin', `docs${BIN_SUFFIX}`);
  const grammar = join(sb, '.contexture/extensions/modules/docs/scripts/doc.grammar');
  for (const [key, value] of Object.entries(docsByKey)) {
    const [repo, slug] = key.split('/');
    const split = spawnSync(bin, ['_engine', 'split', grammar, repo, slug], { cwd: sb, env: docsEnv(sb), input: value, encoding: 'utf8' });
    if (split.status !== 0) throw new Error(`putDocs ${key}: ${split.stderr}`);
    const wire = split.stdout.endsWith('\n') ? split.stdout : `${split.stdout}\n`;
    const landed = spawnSync(CTX, ['_data', 'record-write'], { cwd: sb, env: docsEnv(sb), input: wire, encoding: 'utf8' });
    if (landed.status !== 0) throw new Error(`putDocs ${key}: ${landed.stderr}`);
  }
}

export function stageSeed(driver: Driver, label: string, build: (sb: string) => Promise<void> = async () => undefined): Promise<string> {
  return seed(async (sb) => {
    addDocs(sb, driver);
    await build(sb);
  }, driver, label);
}

export const ENGINE_FIXTURES = join(TESTS, 'fixtures/engine');
export const OWNER_FIXTURES = join(TESTS, 'fixtures/owner');

export function corpusDir(label: string, ...roots: string[]): string {
  const dir = sandbox(label);
  for (const root of roots.length ? roots : [SAMPLE]) cpSync(join(root, 'docs'), join(dir, 'docs'), { recursive: true });
  return dir;
}

export function matches(actual: string, expectedFile: string): string {
  if (process.env.DOCS_WRITE_EXPECTED === '1') {
    mkdirSync(dirname(expectedFile), { recursive: true });
    writeFileSync(expectedFile, actual);
  }
  return readFileSync(expectedFile, 'utf8');
}

// the ignore file of a workspace whose drawer git ignores: the corpus ignored with it, or
// tracked by a whitelist of its declared folder
export function corpusIgnore(ignoreCorpus: boolean): string {
  if (IN_DRAWER) return ignoreCorpus ? '.contexture/\n' : `.contexture/*\n!/${CORPUS}/\n`;
  return ignoreCorpus ? `.contexture/\n/${CORPUS}/\n` : '.contexture/\n';
}

export async function gwWorkspace(driver: Driver, label: string, { ignoreCorpus = false } = {}): Promise<string> {
  return seed(async (sb) => {
    addModule(sb);
    mkdirSync(join(sb, 'src'));
    writeFileSync(join(sb, 'src/gw.sh'), 'echo gw\n');
    writeFileSync(join(sb, '.gitignore'), corpusIgnore(ignoreCorpus));
    await gitInit(sb);
    await git(sb, 'add', '-A');
    await gitCommit(sb, 'h0');
    const r = await docs(sb, ['new', 'workspace', 'gw-unit', '--kind=capability', "--description=the suite's own unit", '--sources=src/gw.sh', '--keywords=gw']);
    if (r.code !== 0) throw new Error(`gw docs new: rc ${r.code}: ${r.stderr}`);
  }, driver, label);
}

export function stagedDocs(): [string, string][] {
  return readdirSync(join(SAMPLE, 'docs'), { withFileTypes: true })
    .filter((d) => d.isDirectory())
    .flatMap((d) => readdirSync(join(SAMPLE, 'docs', d.name)).filter((f) => f.endsWith('.md')).map((f): [string, string] => [`${d.name}/${f.slice(0, -3)}`, join(SAMPLE, 'docs', d.name, f)]));
}

async function writeCorpus(sb: string): Promise<void> {
  let pending = stagedDocs();
  for (let pass = 0; pending.length && pass < stagedDocs().length; pass++) {
    const left: [string, string][] = [];
    for (const [key, path] of pending) {
      const [repo, slug] = key.split('/');
      if ((await docs(sb, ['write', repo, slug], { input: readFileSync(path) })).code !== 0) left.push([key, path]);
    }
    pending = left;
  }
  if (pending.length) throw new Error(`the store seed refused: ${pending.map(([k]) => k).join(', ')}`);
}

export function storeCorpus(label: string, driver: Driver = 'fixture'): Promise<string> {
  const id = driver === 'posix' ? 'docs-store-posix' : 'docs-store';
  return seedSteps(id, [
    {
      name: 'corpus',
      build: async (sb) => {
        addDocs(sb, driver);
      },
    },
  ], driver)(label);
}
