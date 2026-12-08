import { spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync, chmodSync, utimesSync } from 'node:fs';
import { join } from 'node:path';
import { CTX } from '@support/ctx';
import { exec, type Run } from '@support/exec';
import { ROOT } from '@support/root';
import { sandbox } from '@support/sandbox';

export const PLUGIN = join(ROOT, 'extensions/ast-doc-graph');
export const MODULE = join(PLUGIN, '.contexture/extensions/modules/ast-doc-graph');
export const FIXTURES = join(PLUGIN, 'tests/fixtures');
export const CRATE = join(PLUGIN, 'rust');

const EXE = process.platform === 'win32' ? '.exe' : '';
export const STORE = (repo: string): string => join(repo, '.contexture/cache/ast-doc-graph/graph.json');

let built: string | null = null;

const sleep = (milliseconds: number): void => {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
};

/**
 * Whether the build lock's owner is gone: a pid no longer alive, or a pid-less lock aged past
 * ten minutes. A live pid and EPERM read as a live holder, and so does a fresh pid-less folder
 * whose owner has not written its pid yet.
 */
function lockIsStale(lock: string): boolean {
  try {
    const pid = Number(readFileSync(join(lock, 'pid'), 'utf8').trim());
    if (Number.isInteger(pid) && pid > 0) {
      try {
        process.kill(pid, 0);
        return false;
      } catch (error) {
        return (error as NodeJS.ErrnoException).code === 'ESRCH';
      }
    }
  } catch {
    // The holder may not have written its pid yet.
  }
  try {
    return Date.now() - statSync(lock).mtimeMs > 10 * 60_000;
  } catch {
    return false;
  }
}

/**
 * The crate's debug binary. The shipped extension carries a release binary per triple; the
 * tests exercise the same program. The vitest project runs one fork per file, so the build and
 * the copy are serialized by a folder lock: every process runs cargo's freshness check and
 * copies the shared binary while it holds the lock, so a waiter never copies a binary another
 * process is replacing, and a source change always rebuilds before a test runs. A lock left by
 * a killed run is cleared by its dead pid, or by age when it has no pid.
 */
export function binary(): string {
  if (built) return built;
  const target = join(CRATE, 'target', 'debug');
  const shared = join(target, `ast-doc-graph${EXE}`);
  mkdirSync(target, { recursive: true });
  const lock = join(CRATE, 'target', '.ast-doc-graph-build-lock');
  let owns = false;
  for (let attempt = 0; attempt < 3600; attempt += 1) {
    try {
      mkdirSync(lock);
      writeFileSync(join(lock, 'pid'), String(process.pid));
      owns = true;
      break;
    } catch {
      if (lockIsStale(lock)) {
        try {
          rmSync(lock, { recursive: true, force: true });
        } catch {
          // another waiter cleared it first
        }
        continue;
      }
      sleep(50);
    }
  }
  if (!owns) throw new Error('the ast-doc-graph build lock was not released within 180 s');
  let privateCopy = '';
  try {
    const r = spawnSync('cargo', ['build', '--quiet', '--locked', '--manifest-path', join(CRATE, 'Cargo.toml')], {
      cwd: ROOT,
      encoding: 'utf8',
    });
    if (r.error || r.status !== 0) throw new Error(`the ast-doc-graph crate did not build: ${r.error ?? r.stderr}`);
    privateCopy = join(target, `ast-doc-graph.${process.pid}${EXE}`);
    copyFileSync(shared, privateCopy);
    chmodSync(privateCopy, 0o755);
    built = privateCopy;
  } finally {
    rmSync(lock, { recursive: true, force: true });
  }
  return privateCopy;
}

/** The host's release triple, the key the manifest's binary lines use. */
export function hostTriple(): string {
  const arch = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
  if (process.platform === 'darwin') return `${arch}-apple-darwin`;
  if (process.platform === 'win32') return `${arch}-pc-windows-msvc`;
  return `${arch}-unknown-linux-musl`;
}

/** A sandbox drawer with the module part staged and the built binary placed, ready for ctx dispatch. */
export function stageModule(sb: string): string {
  const module = join(sb, '.contexture/extensions/modules/ast-doc-graph');
  cpSync(MODULE, module, { recursive: true });
  mkdirSync(join(module, 'bin'), { recursive: true });
  const installed = join(module, 'bin', `ast-doc-graph${EXE}`);
  copyFileSync(binary(), installed);
  chmodSync(installed, 0o755);
  return module;
}

/** A copy of the extension source with the matching dist binary, the folder `ctx extension install` takes. */
export function installableSource(label: string): string {
  const source = sandbox(label);
  cpSync(PLUGIN, source, { recursive: true, filter: (src) => !src.includes(`${join('rust', 'target')}`) });
  const dist = join(source, 'rust', 'dist', hostTriple());
  mkdirSync(dist, { recursive: true });
  copyFileSync(binary(), join(dist, `ast-doc-graph${EXE}`));
  return source;
}

/** Install the staged extension source into the sandbox through ctx, the shipped install path. */
export async function installExtension(sb: string): Promise<Run> {
  return exec(CTX, ['extension', 'install', installableSource('install-source')], { cwd: sb });
}

export interface SymbolRow {
  id: string;
  name: string;
  qname: string;
  kind: string;
  file: string;
  line_start: number;
  line_end: number;
  signature?: string | null;
  docstring?: string | null;
}

export interface EdgeRow {
  source: string;
  target: string;
  kind: string;
}

export interface DocRow {
  id: string;
  repo: string;
  kind: string;
  summary: string;
  sources: string[];
  keywords: string[];
  file: string;
}

export interface RuleRow {
  id: string;
  doc_id: string;
  statement: string;
  evidence_symbols: string[];
  evidence_raw?: string | null;
  detail?: string | null;
  anti?: string | null;
  good?: string | null;
}

export interface PitfallRow {
  id: string;
  doc_id: string;
  severity: string;
  type: string;
  statement: string;
  trigger?: string | null;
  evidence_symbols: string[];
  evidence_raw?: string | null;
  detail?: string | null;
}

export interface IndexedRow {
  mtime: number;
  hash: string;
  mode: string;
}

export interface Store {
  format: string;
  sources: string[];
  symbols: SymbolRow[];
  edges: EdgeRow[];
  docs?: DocRow[];
  rules?: RuleRow[];
  pitfalls?: PitfallRow[];
  graph_meta?: { repo_root: string; src_root: string; docs_root: string; docs_mode: string };
  indexed_files?: Record<string, IndexedRow>;
}

export function readStore(repo: string): Store {
  return JSON.parse(readFileSync(STORE(repo), 'utf8')) as Store;
}

export const docs = (store: Store): DocRow[] => store.docs ?? [];
export const rules = (store: Store): RuleRow[] => store.rules ?? [];
export const pitfalls = (store: Store): PitfallRow[] => store.pitfalls ?? [];
export const indexed = (store: Store): Record<string, IndexedRow> => store.indexed_files ?? {};
export const symbolsOf = (store: Store, qname: string): SymbolRow[] => store.symbols.filter((s) => s.qname === qname);
export const hasSymbol = (repo: string, qname: string): boolean => symbolsOf(readStore(repo), qname).length === 1;
export const edgesOf = (store: Store, kind: string): EdgeRow[] => store.edges.filter((e) => e.kind === kind);
export const edgesTouching = (store: Store, file: string): EdgeRow[] =>
  store.edges.filter((e) => e.source === file || e.target === file || e.source.startsWith(`sym:${file}:`) || e.target.startsWith(`sym:${file}:`));
export const symbolsIn = (repo: string, file: string): SymbolRow[] => readStore(repo).symbols.filter((s) => s.file === file);

export interface IndexOptions {
  cwd?: string;
  env?: Record<string, string>;
  timeout?: number;
}

/** The shipped index verb, with the store at its default path. */
export function index(repo: string, args: readonly string[] = [], { cwd = repo, env = {}, timeout }: IndexOptions = {}): Promise<Run> {
  return exec(binary(), ['index', '--repo-root', repo, ...args], { cwd, env: { CTX_BIN: CTX, ...env }, timeout });
}

/** The shipped index verb with no --db, so the default store path is the claim. */
export function indexDefault(repo: string, args: readonly string[] = []): Promise<Run> {
  return exec(binary(), ['index', '--repo-root', repo, ...args], { cwd: repo });
}

/** The shipped query verb over the repository's store. */
export function query(repo: string, args: readonly string[], opts: IndexOptions = {}): Promise<Run> {
  return exec(binary(), ['query', ...args, '--db', STORE(repo)], { cwd: repo, ...opts, env: { CTX_BIN: CTX, ...(opts.env ?? {}) } });
}

/** The query verb over a named store, for a store kept outside its repository. */
export function queryOn(db: string, cwd: string, args: readonly string[], opts: IndexOptions = {}): Promise<Run> {
  return exec(binary(), ['query', ...args, '--db', db], { cwd, ...opts, env: { CTX_BIN: CTX, ...(opts.env ?? {}) } });
}

/** The shipped verbs through ctx dispatch, as an agent runs them. */
export function ctxGraph(sb: string, args: readonly string[]): Promise<Run> {
  return exec(CTX, ['ast-doc-graph', ...args], { cwd: sb });
}

export function miniRepo(label: string): string {
  const sb = sandbox(label);
  cpSync(join(FIXTURES, 'mini-repo'), sb, { recursive: true });
  writeConfiguration(sb);
  return sb;
}

export function docsRepo(label: string): string {
  const sb = sandbox(label);
  cpSync(join(FIXTURES, 'mini-repo/docs'), join(sb, 'docs'), { recursive: true });
  writeConfiguration(sb);
  return sb;
}

/** A complete drawer: the probe ceiling law says a scratch without its configuration is not a workspace. */
export function writeConfiguration(sb: string): void {
  mkdirSync(join(sb, '.contexture'), { recursive: true });
  writeFileSync(join(sb, '.contexture', 'config'), 'record.format: 1\n');
}

export function writeFiles(repo: string, files: Record<string, string>): string {
  for (const [rel, text] of Object.entries(files)) {
    mkdirSync(join(repo, rel, '..'), { recursive: true });
    writeFileSync(join(repo, rel), text);
  }
  return repo;
}

/** Mark a file dirty for the delta's newer-than scan, never by sleeping. */
export function touch(repo: string, rel: string, text = ''): void {
  const path = join(repo, rel);
  if (text) writeFileSync(path, readFileSync(path, 'utf8') + text);
  const later = new Date(Date.now() + 10_000);
  utimesSync(path, later, later);
}

export interface SeedStore {
  repo: string;
  db: string;
}

/**
 * The query fixture store: four symbols, the call cycle, one doc, its rule and pitfall,
 * and the semantic edges. Built here so the query cases have a fixed graph without an
 * index run.
 */
export function seededStore(label: string): SeedStore {
  const repo = sandbox(label);
  writeConfiguration(repo);
  const db = STORE(repo);
  mkdirSync(join(repo, '.contexture/cache/ast-doc-graph'), { recursive: true });
  const symbols: SymbolRow[] = [
    { id: 'sym:backend/core/orderCore.ts:OrderCore.startOrder', name: 'startOrder', qname: 'OrderCore.startOrder', kind: 'method', file: 'backend/core/orderCore.ts', line_start: 35, line_end: 78, signature: '(userFog: number) => void', docstring: 'Starts the cascade' },
    { id: 'sym:backend/services/orderService.ts:OrderService.startOrder', name: 'startOrder', qname: 'OrderService.startOrder', kind: 'method', file: 'backend/services/orderService.ts', line_start: 55, line_end: 61, signature: null, docstring: null },
    { id: 'sym:simulation/checkoutRun.ts:runCheckout', name: 'runCheckout', qname: 'runCheckout', kind: 'function', file: 'simulation/checkoutRun.ts', line_start: 36, line_end: 48, signature: null, docstring: null },
    { id: 'sym:backend/core/orderCore.ts:OrderCore.getNextPhase', name: 'getNextPhase', qname: 'OrderCore.getNextPhase', kind: 'method', file: 'backend/core/orderCore.ts', line_start: 80, line_end: 96, signature: null, docstring: null },
  ];
  const edges: EdgeRow[] = [
    { source: 'sym:simulation/checkoutRun.ts:runCheckout', target: 'OrderService.startOrder', kind: 'CALLS' },
    { source: 'sym:backend/services/orderService.ts:OrderService.startOrder', target: 'OrderCore.startOrder', kind: 'CALLS' },
    { source: 'sym:backend/core/orderCore.ts:OrderCore.startOrder', target: 'OrderCore.getNextPhase', kind: 'CALLS' },
    { source: 'sym:backend/core/orderCore.ts:OrderCore.getNextPhase', target: 'OrderCore.startOrder', kind: 'CALLS' },
    { source: 'rule:phase-tracking', target: 'sym:backend/core/orderCore.ts:OrderCore.startOrder', kind: 'GOVERNS' },
    { source: 'pitfall:rounding-threshold', target: 'sym:backend/core/orderCore.ts:OrderCore.startOrder', kind: 'WARNS' },
    { source: 'doc:order-protocol', target: 'sym:backend/core/orderCore.ts:OrderCore.startOrder', kind: 'COVERS' },
  ];
  const store: Store = {
    format: 'graph/1',
    sources: ['backend/core/orderCore.ts', 'backend/services/orderService.ts', 'simulation/checkoutRun.ts'],
    symbols,
    edges,
    docs: [{ id: 'doc:order-protocol', repo: 'demo-shop', kind: 'protocol', summary: 'cascade phases and rounding', sources: ['backend/**'], keywords: ['cascade', 'phase'], file: 'docs/demo-shop/order-protocol.md' }],
    rules: [{ id: 'rule:phase-tracking', doc_id: 'doc:order-protocol', statement: 'phase count tracks the cascade', evidence_symbols: ['OrderCore.startOrder'], evidence_raw: 'OrderCore.startOrder' }],
    pitfalls: [{ id: 'pitfall:rounding-threshold', doc_id: 'doc:order-protocol', severity: 'high', type: 'gotcha', statement: 'the rounding threshold drifts', trigger: 'a threshold edit', evidence_symbols: ['OrderCore.startOrder'], evidence_raw: 'OrderCore.startOrder' }],
    graph_meta: { repo_root: repo, src_root: repo, docs_root: 'docs', docs_mode: 'walk' },
    indexed_files: {},
  };
  writeFileSync(db, `${JSON.stringify(store, null, 2)}\n`);
  return { repo, db };
}
