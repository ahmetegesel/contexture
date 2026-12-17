import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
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
// overlay; the release build is placed at rust/dist/<triple>/docs once. A folder-source install
// also refuses a payload file at the installed binary's path, so the module itself never keeps
// bin/docs in the source tree; the sandbox copies get it from here.
export function placeDist(): string {
  const built = join(PLUGIN, 'rust', 'target', 'release', `docs${BIN_SUFFIX}`);
  const dev = join(MODULE, 'bin', `docs${BIN_SUFFIX}`);
  const source = existsSync(built) ? built : existsSync(dev) ? dev : undefined;
  if (!source) {
    throw new Error('the docs binary is not built: run cargo build --release in extensions/docs-discipline/rust (or place it at the module bin/docs) before the project');
  }
  const dest = join(PLUGIN, 'rust', 'dist', HOST_TRIPLE, `docs${BIN_SUFFIX}`);
  mkdirSync(dirname(dest), { recursive: true });
  // the project's files run in parallel: stage then rename, so a reader never opens a half copy
  const stage = `${dest}.tmp-${process.pid}-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;
  copyFileSync(source, stage);
  renameSync(stage, dest);
  return dest;
}

function addDocs(sb: string): void {
  addModule(sb);
  cpSync(join(SAMPLE, 'docs'), join(sb, CORPUS), { recursive: true });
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
  const s = store(sb, driver);
  for (const [key, value] of Object.entries(docsByKey)) answer(await s.put('docs', key, value), 'store.put');
}

export function stageSeed(driver: Driver, label: string, build: (sb: string) => Promise<void> = async () => undefined): Promise<string> {
  return seed(async (sb) => {
    addDocs(sb);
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
        if (driver === 'posix') {
          addModule(sb);
          await writeCorpus(sb);
          return;
        }
        addDocs(sb);
        await writeCorpus(sb);
        rmSync(join(sb, CORPUS), { recursive: true });
      },
    },
  ], driver)(label);
}
