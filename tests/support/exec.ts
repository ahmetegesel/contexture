import { createHash } from 'node:crypto';
import { type ChildProcess, spawn, spawnSync } from 'node:child_process';
import { accessSync, appendFileSync, chmodSync, constants as fsConstants, copyFileSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, readlinkSync, renameSync, type Stats, writeFileSync } from 'node:fs';
import { constants } from 'node:os';
import { performance } from 'node:perf_hooks';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { expect, inject } from 'vitest';
import { exeName, hostCommand, NATIVE_BINARY, PRODUCT_COMMIT, PRODUCT_COMMIT_VAR } from './native';
import { ROOT } from './root';

export interface Run {
  code: number;
  stdout: string;
  stderr: string;
  bytes: Buffer;
  /** the signal that ended the child, or null when it ended by its own exit: two ways to read 143 */
  signal: NodeJS.Signals | null;
  /**
   * the child's own wall time in ms from just before spawn to its close event, before the launch
   * log's tree walks and line write, so a timing assertion measures the call and not the log's work
   */
  durationMs: number;
}

export interface ExecOptions {
  cwd: string;
  input?: string | Buffer | null;
  env?: Record<string, string>;
  group?: boolean;
  timeout?: number;
}

const WINDOWS = process.platform === 'win32';

// the child bound: 90 s on POSIX and 180 s on Windows. The x64 runner's process creation costs
// about 2.4 times the arm64 per case, and under a full group a child's first start ran the 90 s
// default out on a simple ctx unit list, so Windows gets 180 s; the POSIX 90 s is unchanged.
// A case that passes its own timeout narrows or widens its call alone.
export const EXEC_TIMEOUT_MS = WINDOWS ? 180_000 : 90_000;
const KILL_GRACE_MS = 1_000;

const PASSED = ['PATH', 'HOME', 'USER', 'TZ'] as const;

function cleanEnv(cwd: string, extra: Record<string, string>): Record<string, string> {
  const env: Record<string, string> = {};
  for (const k of PASSED) {
    const v = process.env[k];
    if (v !== undefined) env[k] = v;
  }
  const tmp = join(cwd, '.contexture', 'tmp');
  mkdirSync(tmp, { recursive: true });
  // the sandbox root is the drawer ceiling, so a walk from any fixture stops below the live
  // workspace's own drawer; a case may name its own ceiling through extra
  const ceiling = sandboxRoot();
  // the Windows temp variables mirror TMPDIR so the product's std::env::temp_dir stays in the
  // sandbox, and CTX_CACHE keeps the per-machine extension cache there too: a Windows child
  // otherwise falls back to %LOCALAPPDATA% or, with no such variable, no cache at all. A case
  // that proves the OS cache default passes CTX_CACHE: '' (the product reads an empty value as
  // unset); a case that needs its own cache passes another folder through extra.
  const cache = join(tmp, 'cache');
  return { ...env, LC_ALL: 'C', TMPDIR: tmp, TEMP: tmp, TMP: tmp, CTX_CACHE: cache, ...(ceiling === undefined ? {} : { CTX_CEILING_DIRECTORIES: ceiling }), ...extra };
}

function sandboxRoot(): string | undefined {
  try {
    return inject('sandboxRoot');
  } catch {
    return undefined;
  }
}

// the call log. launch is the suite's one doorway to the product, so one record here replays
// every call the suite makes. When the environment names a folder, each call appends one JSONL
// line to one file per worker; with no folder named nothing is written and the child is exactly
// the child a run without the log starts. A line carries what the comparer needs to pair the call
// with its twin in another run and to compare the bytes: the case's file and provable place, the
// fixture it ran in, the command as the test named it, the arguments with the fixture tokenized,
// standard input as bytes or held open, the call's own extra environment, the folder relative to
// the sandbox, the exit code or signal, both streams, and the sandbox's tree before and after.
// The tree holds treeState's lines with the drawer's scratch left out; the bytes of the files it
// names travel once per run in a content addressed folder beside the lines, so a mask can reach
// inside a stored file instead of only its hash.
//
// The worker's run header names the product the suite ran: the binary's path, its sha256, and the
// commit it was built at. A comparison of two builds reads one suite's log on each side, so the
// header is where the pair's two products are told apart; the commit is the support code's own
// value CTX_TEST_PRODUCT_COMMIT when it names one (the commit the before or after product was
// built at) and the suite's HEAD otherwise, and the comparer refuses a pair that names two
// commits and shows one binary. The binary's own path is tokenized as <binary> in a call's
// command, arguments, and environment by the comparer from the header's path, since the path
// moves with the build while the product is what the pair compares.
const LOG_VAR = 'CTX_TEST_CALL_LOG';
// the case census: under CTX_TEST_CASE_CENSUS=1 every launch appends one compact line naming the
// source file, the exact full case title or hook suite, the place, and the command's basename to
// the census file. It is separate from the call log and changes no call log byte when off. The
// file is CTX_TEST_CASE_CENSUS_FILE, else the workspace scratch default
const CENSUS_VAR = 'CTX_TEST_CASE_CENSUS';
const CENSUS_FILE_VAR = 'CTX_TEST_CASE_CENSUS_FILE';
let censusActiveCase: string | null = null;
let censusFilePath: string | undefined;

export function setCensusActiveCase(title: string | null): void {
  censusActiveCase = title;
}

function censusFile(): string {
  if (censusFilePath !== undefined) return censusFilePath;
  const named = process.env[CENSUS_FILE_VAR];
  const file = named === undefined || named === '' ? join(ROOT, '.contexture', 'tmp', 'closed-list-instrument', 'census.jsonl') : named;
  mkdirSync(dirname(file), { recursive: true });
  censusFilePath = file;
  return file;
}

function censusLine(cmd: string): void {
  if (process.env[CENSUS_VAR] !== '1') return;
  const state = expect.getState() as { testPath?: string; currentTestName?: string };
  const worker = (globalThis as { __vitest_worker__?: { current?: { type?: string; fullTestName?: string } } }).__vitest_worker__;
  const file = state.testPath === undefined || state.testPath === '' ? '' : relative(ROOT, state.testPath).split(sep).join('/');
  const active = censusActiveCase ?? state.currentTestName ?? '';
  const suite = worker?.current?.fullTestName ?? '';
  // a body (and a per-case hook, which vitest reports as the test) carries its case title; a
  // suite-level hook carries no case and is recorded once under its suite title or file
  const place: 'body' | 'hook' = active !== '' ? 'body' : 'hook';
  const title = place === 'body' ? active : `hook:${suite !== '' ? suite : file}`;
  appendFileSync(censusFile(), `${JSON.stringify({ file, case: title, place, cmd: basename(cmd) })}\n`);
}
// a blob is written for a file up to this size. The placed payload's binary is about 4.7 MB and is
// the same on both sides of a comparison, and the docs and graph fixtures sit far below it, so 8
// MiB blobs every stored file the product's answers can mask inside; a file over the limit is
// compared by its raw hash and reads as `r:<hash>` in the report, which is the visible mark of an
// exemption. The limit was 256 KiB, under which any larger stored file lost mask reach
const BLOB_LIMIT = 8 * 1024 * 1024;
// a file is read again only when its stat changed, so a walk costs one lstat per entry, which is
// what makes a tree affordable on every call
const CONTENTS = new Map<string, { ino: number; size: number; mtimeMs: number; ctimeMs: number; sha1: string }>();
const TEXTS = new Map<string, string>();
// a sandbox's generation: every call that starts or ends in it moves it, so a call whose window a
// sibling call moved is known to have overlapped one, and its stored bytes belong to neither alone
const GENERATION = new Map<string, number>();

interface CallLog {
  dir: string;
  lines: string;
  blobs: string;
  root: string;
  today: string;
  binary: string;
  binarySha256: string;
  commit: string;
}

let callLog: CallLog | null | undefined;

const digest = (bytes: string | Buffer): string => createHash('sha1').update(bytes).digest('hex');

// the product's own commit: the support code's second value when it names one (the commit the
// before or after product was built at), else the suite's repository HEAD, read once per worker
// when the log opens. A missing git, a repository that cannot answer, and a value that is not a
// commit each refuse the logged run, never write a header with an empty commit
function productCommit(): string {
  if (PRODUCT_COMMIT !== null) {
    if (!/^[0-9a-f]{7,40}$/.test(PRODUCT_COMMIT)) {
      throw new Error(`the launch log cannot name the product's commit: ${PRODUCT_COMMIT_VAR}=${PRODUCT_COMMIT} is not a 7 to 40 character hex commit`);
    }
    return PRODUCT_COMMIT;
  }
  return headCommit();
}

function headCommit(): string {
  const r = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT, encoding: 'utf8' });
  const out = (r.stdout ?? '').trim();
  if (r.error || r.status !== 0 || out === '') {
    throw new Error(`the launch log cannot read the commit: git rev-parse HEAD in ${ROOT} failed\n${r.error ?? r.stderr}`);
  }
  return out;
}

// the binary the suite runs: NATIVE_BINARY is the built default or the build the support code's
// value named, and the header carries its bytes' sha256 so two products never read as one
function binarySha256(): string {
  try {
    return createHash('sha256').update(readFileSync(NATIVE_BINARY)).digest('hex');
  } catch (e) {
    throw new Error(`the launch log cannot read the binary at ${NATIVE_BINARY}: ${(e as Error).message}`);
  }
}

// the storage shim: the fixed place it stands in a run and the line file a call writes. The shim
// is a tracked POSIX program placed in front of the drawer's resolver through the resolver's own
// variable (CTX_STORE_RESOLVER), and only when the log is on: with no log the value is never set
// and the child is exactly the child a run without the log starts. It stands at one fixed path
// under the run root and finds the real resolver and store-data under the workspace the call
// names, so the environment a hook captures carries no per-run path. A test that names a resolver
// or a store root of another kind than the drawer's own is left alone, and its calls read as not
// covered in the comparison; the data helper names the drawer's own resolver and the sandbox as
// its root, which is what the product would find by itself, so those calls are covered.
const STORAGE_LOG = 'STORAGE_SHIM_LOG';
// the library's own test-only counters, handed to the child through its environment only when the
// log is on: CTX_TEST_STORAGE_LOG names the per-call standing storage-call file and
// CTX_TEST_CHILD_LOG the per-call child-start file. With no value the product opens or creates
// nothing.
export const CTX_TEST_STORAGE_LOG = 'CTX_TEST_STORAGE_LOG';
export const CTX_TEST_CHILD_LOG = 'CTX_TEST_CHILD_LOG';
const STORAGE_SHIM_SOURCE = join(ROOT, 'tests', 'support', 'storage-shim.sh');
const STORAGE_DATA_SHIM_SOURCE = join(ROOT, 'tests', 'support', 'storage-data-shim.sh');

interface CallChannel {
  env: Record<string, string>;
  covered: boolean;
  counter: string | null;
  shim: string | null;
  child: string;
}

let shimDir: string | null | undefined;
let loggedCalls = 0;
const RESOLVER_NAME = exeName('driver-resolver');

function executable(p: string): boolean {
  try {
    accessSync(p, fsConstants.X_OK);
    return true;
  } catch {
    return false;
  }
}

const inside = (p: string, root: string): boolean => p === root || p.startsWith(`${root}${sep}`);

// the drawer's resolver under a call's folder: the nearest ancestor up to the sandbox root that
// holds .contexture, then its storage core or the base mirror's, the two places the product looks.
// A call with no resolver under its folder keeps today's missing-resolver path, never the shim
function drawerResolver(cwd: string): string | null {
  const root = sandboxRoot();
  if (root === undefined) return null;
  let at = resolve(cwd);
  if (!inside(at, root)) return null;
  for (;;) {
    if (existsSync(join(at, '.contexture'))) {
      for (const candidate of [join(at, '.contexture', 'storage', 'scripts', RESOLVER_NAME), join(at, 'base', '.contexture', 'storage', 'scripts', RESOLVER_NAME)]) {
        if (executable(candidate)) return candidate;
      }
      return null;
    }
    if (at === root) return null;
    at = dirname(at);
  }
}

// the resolver directly under one root: the same two places the shim looks under the CTX_ROOT the
// product sets, so a call the shim covers delegates to the very resolver it named
function resolverUnder(root: string): string | null {
  for (const candidate of [join(root, '.contexture', 'storage', 'scripts', RESOLVER_NAME), join(root, 'base', '.contexture', 'storage', 'scripts', RESOLVER_NAME)]) {
    if (executable(candidate)) return candidate;
  }
  return null;
}

// the coverage decision as a pure function: a call is covered when it names only what the product
// would find by itself, either nothing with a drawer resolver under its folder, or the sandbox as
// its root with the drawer's own resolver under that root. Every other resolver or root is the
// test's own plant, stays out of the channel, and reads as not covered
export function coversStorage(
  namedRoot: string | undefined,
  namedResolver: string | undefined,
  folderResolver: string | null,
  sandbox: string | undefined,
  sandboxResolver: string | null,
): boolean {
  if (namedRoot === undefined && namedResolver === undefined) return folderResolver !== null;
  if (sandbox === undefined) return false;
  if (namedRoot !== undefined && resolve(namedRoot) !== sandbox) return false;
  const own = namedRoot === undefined ? folderResolver : sandboxResolver;
  return own !== null && (namedResolver === undefined || resolve(namedResolver) === own);
}

// whether a call names only what the product would find by itself: no resolver or root at all, or
// the drawer's own resolver under its own sandbox as the root. The data helper names exactly that
// pair, so its calls are covered like a plain call's; a resolver or a root of another kind is the
// test's own plant, stays out of the channel, and reads as not covered
function namesOnlyTheDrawer(cwd: string, extra: Record<string, string>, log: CallLog): boolean {
  const sandbox = sandboxOf(cwd, log);
  return coversStorage(
    extra.CTX_STORE_ROOT,
    extra.CTX_STORE_RESOLVER,
    drawerResolver(cwd),
    sandbox,
    sandbox === undefined ? null : resolverUnder(sandbox),
  );
}

// one file placed from a tracked source: written beside its name and renamed, so a second worker
// starting at the same time reads a whole file or none
function place(dest: string, source: string): void {
  if (existsSync(dest)) return;
  const tmp = `${dest}.${process.pid}`;
  copyFileSync(source, tmp);
  chmodSync(tmp, 0o755);
  renameSync(tmp, dest);
}

function placeShim(): string | null {
  if (shimDir !== undefined) return shimDir;
  const root = sandboxRoot();
  if (root === undefined) {
    shimDir = null;
    return null;
  }
  const dir = join(root, 'storage-shim');
  mkdirSync(dir, { recursive: true });
  place(join(dir, 'driver-resolver'), STORAGE_SHIM_SOURCE);
  place(join(dir, 'store-data'), STORAGE_DATA_SHIM_SOURCE);
  shimDir = dir;
  return dir;
}

// the values a logged call's child carries: the child-start file every logged call names, the
// library's standing storage-call file for a covered call on every platform, and on POSIX the
// fixed shim as its resolver with the per-call file the shim writes its lines to. The shim's
// folder also carries a store-data wrapper, so the configuration hook and the store client that
// look beside the resolver answer from the workspace's own program. The ordinal n is the
// worker's 1-based call ordinal, the same one the shim file and the child file use
function callChannel(cwd: string, extra: Record<string, string>, log: CallLog, ordinal: number): CallChannel {
  const covered = namesOnlyTheDrawer(cwd, extra, log);
  const child = join(log.dir, 'children', `call-${process.pid}-${ordinal}.log`);
  const env: Record<string, string> = { [CTX_TEST_CHILD_LOG]: child };
  let counter: string | null = null;
  let shim: string | null = null;
  if (covered) {
    counter = join(log.dir, 'storage-counter', `call-${process.pid}-${ordinal}.log`);
    env[CTX_TEST_STORAGE_LOG] = counter;
    if (!WINDOWS) {
      const dir = placeShim();
      if (dir !== null) {
        shim = join(log.dir, 'storage', `call-${process.pid}-${ordinal}.log`);
        env.CTX_STORE_RESOLVER = join(dir, 'driver-resolver');
        env[STORAGE_LOG] = shim;
      }
    }
  }
  return { env, covered, counter, shim, child };
}

// the non-empty lines of a file in the order they were written, or an empty list when the file
// is absent: the library counter's standing lines, the shim's lines, and the child-start lines
export function readLines(file: string): string[] {
  if (!existsSync(file)) return [];
  return readFileSync(file, 'utf8').split('\n').filter((line) => line !== '');
}

// the number of child starts a call made: the non-empty lines of its child-start file, 0 when
// the file is absent
export function readChildren(file: string): number {
  return readLines(file).length;
}

// the product stamps the local date through its own libc call under the child's TZ, and the
// worker shares that TZ, so the worker's own local date is the value the comparison masks
function localDate(): string {
  const d = new Date();
  const pad = (n: number): string => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

function logOf(): CallLog | null {
  const dir = process.env[LOG_VAR];
  if (dir === undefined || dir === '') {
    callLog = null;
    return null;
  }
  if (callLog !== undefined && callLog !== null && callLog.dir === dir) return callLog;
  mkdirSync(dir, { recursive: true });
  const root = sandboxRoot() ?? '';
  const blobs = join(dir, 'blobs');
  mkdirSync(blobs, { recursive: true });
  // the shim's, the library counter's, and the child-start per-call files stand in their own
  // folders of the log
  mkdirSync(join(dir, 'storage'), { recursive: true });
  mkdirSync(join(dir, 'storage-counter'), { recursive: true });
  mkdirSync(join(dir, 'children'), { recursive: true });
  const log: CallLog = { dir, lines: join(dir, `worker-${process.pid}.jsonl`), blobs, root, today: localDate(), binary: NATIVE_BINARY, binarySha256: binarySha256(), commit: productCommit() };
  appendFileSync(log.lines, `${JSON.stringify({ kind: 'run', root, worktree: ROOT, today: log.today, tz: process.env.TZ ?? '', pid: process.pid, binary: log.binary, binarySha256: log.binarySha256, commit: log.commit })}\n`);
  callLog = log;
  return log;
}

function tokens(text: string, sandbox: string | undefined, log: CallLog): string {
  let out = sandbox === undefined ? text : text.split(sandbox).join('<sandbox>');
  if (log.root !== '') out = out.split(log.root).join('<run>');
  // the product's path is the build's own, so a second build of one commit moves it: the comparer
  // tokenizes it as <binary> from the run header's path, where the real path stays named
  return out;
}

// the sandbox a folder belongs to: the direct child of the run root that contains it, which names
// a case's fixture without the random suffix mkdtemp appends
function sandboxOf(cwd: string, log: CallLog): string | undefined {
  if (log.root === '') return undefined;
  let at = resolve(cwd);
  for (;;) {
    if (dirname(at) === log.root) return at;
    const up = dirname(at);
    if (up === at || up.length < log.root.length) return undefined;
    at = up;
  }
}

function contentSha1(path: string, st: Stats, log: CallLog): string {
  const known = CONTENTS.get(path);
  if (known && known.ino === st.ino && known.size === st.size && known.mtimeMs === st.mtimeMs && known.ctimeMs === st.ctimeMs) return known.sha1;
  const bytes = readFileSync(path);
  const sha1 = digest(bytes);
  CONTENTS.set(path, { ino: st.ino, size: st.size, mtimeMs: st.mtimeMs, ctimeMs: st.ctimeMs, sha1 });
  if (bytes.length <= BLOB_LIMIT) {
    const blob = join(log.blobs, sha1);
    if (!existsSync(blob)) writeFileSync(blob, bytes);
  }
  return sha1;
}

// treeState's lines, the drawer's scratch skipped, and the two entry kinds treeState cannot
// record: a link by the hash of its target (following it can leave the sandbox) and a pipe or a
// socket by its type (reading one never returns). An entry that vanishes mid walk is left out
// rather than failing a call another test's concurrent write removed
function treeLines(dir: string, log: CallLog): string[] {
  if (!existsSync(dir)) return [];
  const lines: string[] = [];
  const walk = (d: string): void => {
    // a folder the walk cannot read (a case plants a 000-mode folder to prove the product's
    // leftover answer) stops here: the folder's own line and mode stand, its contents are not
    // walked. Throwing would fail the case that planted it, which is the suite's, not the log's
    let names: string[];
    try {
      names = readdirSync(d).sort();
    } catch {
      return;
    }
    for (const name of names) {
      const p = join(d, name);
      const rel = relative(dir, p);
      if (rel === join('.contexture', 'tmp')) continue;
      let st: Stats;
      try {
        st = lstatSync(p);
      } catch {
        continue;
      }
      const mode = WINDOWS ? (st.isDirectory() ? 'd' : 'f') : (st.mode & 0o777).toString(8);
      if (st.isDirectory()) {
        lines.push(`${rel}/ ${mode}`);
        walk(p);
      } else if (st.isFile()) {
        let sha1: string;
        try {
          sha1 = contentSha1(p, st, log);
        } catch {
          sha1 = 'unreadable';
        }
        lines.push(`${rel} ${mode} ${sha1}`);
      } else if (st.isSymbolicLink()) {
        let target: string;
        try {
          target = digest(readlinkSync(p));
        } catch {
          target = 'unreadable';
        }
        lines.push(`${rel} ${mode} link:${target}`);
      } else {
        lines.push(`${rel} ${mode} special`);
      }
    }
  };
  walk(dir);
  return lines;
}

function treeField(lines: string[]): { id: string; text: string } {
  const text = lines.join('\n');
  return { id: digest(text), text };
}

// the text a line carries for one tree, or undefined when an earlier line already carried it: a
// tree's text is registered only when a line emits it, never when it is computed. Registering at
// computation lost the text for a call whose before tree an earlier overlapping call had seen
// (an overlapping call writes no tree), so the comparer read that call's before as empty and its
// delta as the whole tree added, a window a test's own concurrent write then moved between runs
function carryTree(tree: { id: string; text: string }): { id: string; text?: string } {
  if (TEXTS.has(tree.id)) return { id: tree.id };
  TEXTS.set(tree.id, tree.text);
  return tree;
}

// the fixture a sandbox stands for: mkdtemp appends six random characters to every folder it
// makes, and a snapshot's copy carries the seed's own suffix before its -copy marker, so the last
// level's random suffix is stripped first and then, walking out through every copy level, a
// random suffix with its -copy marker; a label's own six letter word is never stripped
function fixtureOf(sandbox: string): string {
  let label = basename(sandbox);
  const last = label.replace(/-[A-Za-z0-9]{6}$/, '');
  if (last !== label) label = last;
  for (;;) {
    const pair = label.replace(/-[A-Za-z0-9]{6}-copy$/, '');
    if (pair !== label) {
      label = pair;
      continue;
    }
    // a clone a test makes beside its sandbox carries the source's random suffix inside:
    // <fixture>-<six>-clone-<target>
    const clone = label.replace(/-[A-Za-z0-9]{6}(?=-clone-)/, '');
    if (clone !== label) {
      label = clone;
      continue;
    }
    if (label.endsWith('-copy')) {
      label = label.slice(0, -'-copy'.length);
      continue;
    }
    return label;
  }
}

// the place a call is made from. vitest 5.1.0 exposes no reliable test identity under in-file
// concurrency: every case's expect state is set before any body runs, and the worker's current
// task falls back to the suite as soon as a sibling case completes, which a body's own awaits
// allow. So a body is provable only while the current task is a test, a hook only before any test
// has started, and the rest reads unknown; the pairing never uses this field
interface Place {
  file: string;
  place: 'hook' | 'body' | 'unknown';
  task: string;
  suite: string | null;
  sandbox: string | undefined;
  folder: string;
  generation: number | undefined;
  before: { id: string; text: string } | undefined;
}

function currentPlace(log: CallLog, cwd: string): Place {
  const state = expect.getState() as { testPath?: string; currentTestName?: string };
  const worker = (globalThis as { __vitest_worker__?: { current?: { type?: string; fullTestName?: string } } }).__vitest_worker__;
  const current = worker?.current;
  const started = (state.currentTestName ?? '') !== '';
  const place = current === undefined ? 'unknown' : current.type === 'test' ? 'body' : started ? 'unknown' : 'hook';
  const sandbox = sandboxOf(cwd, log);
  const generation = sandbox === undefined ? undefined : GENERATION.get(sandbox) ?? 0;
  if (sandbox !== undefined) GENERATION.set(sandbox, (generation ?? 0) + 1);
  return {
    file: state.testPath === undefined || state.testPath === '' ? '' : relative(ROOT, state.testPath).split(sep).join('/'),
    place,
    task: current?.type ?? 'none',
    suite: place === 'hook' ? (current?.fullTestName ?? null) : null,
    sandbox,
    folder: sandbox === undefined ? '.' : relative(sandbox, resolve(cwd)).split(sep).join('/') || '.',
    generation,
    before: sandbox === undefined ? undefined : treeField(treeLines(sandbox, log)),
  };
}

interface CallRecord {
  cmd: string;
  args: readonly string[];
  input: string | Buffer | null;
  env: Record<string, string>;
  code: number | null;
  signal: NodeJS.Signals | null;
  stdout: Buffer;
  stderr: Buffer;
  pid: number | undefined;
  timedOut: boolean;
  // the library counter's standing lines in order, or null when the call is not covered: the test
  // named a resolver of its own, or no drawer resolver stood under its folder
  storage: readonly string[] | null;
  // the shim's lines in order, or null where the shim was not placed: not POSIX, or not covered
  storage_shim: readonly string[] | null;
  // the number of child starts the call made
  children: number;
}

function logCall(log: CallLog, at: Place, call: CallRecord): void {
  // the window moved more than this call's own start when a sibling call started or ended in the
  // same sandbox: its writes are then in this call's delta, which no run can reproduce, so the
  // line says so and the comparer leaves the stored bytes out of it
  const sandbox = at.sandbox;
  const overlap = sandbox !== undefined && at.generation !== undefined && (GENERATION.get(sandbox) ?? 0) !== at.generation + 1;
  const after = sandbox === undefined || overlap ? undefined : carryTree(treeField(treeLines(sandbox, log)));
  const before = overlap ? undefined : at.before === undefined ? undefined : carryTree(at.before);
  if (sandbox !== undefined && at.generation !== undefined) GENERATION.set(sandbox, (GENERATION.get(sandbox) ?? 0) + 1);
  const line: Record<string, unknown> = {
    kind: 'call',
    file: at.file,
    place: at.place,
    task: at.task,
    case: at.suite,
    fixture: sandbox === undefined ? null : fixtureOf(sandbox),
    folder: at.folder,
    overlap,
    cmd: tokens(call.cmd, sandbox, log),
    args: call.args.map((a) => tokens(a, sandbox, log)),
    env: Object.fromEntries(Object.entries(call.env).map(([k, v]) => [k, tokens(v, sandbox, log)])),
    stdin: call.input === null ? null : (Buffer.isBuffer(call.input) ? call.input : Buffer.from(call.input, 'utf8')).toString('base64'),
    code: call.code,
    signal: call.signal,
    pid: call.pid ?? null,
    timedOut: call.timedOut,
    stdout: call.stdout.toString('base64'),
    stderr: call.stderr.toString('base64'),
    tb: overlap ? null : (at.before?.id ?? null),
    ta: after?.id ?? null,
    storage: call.storage,
    storage_shim: call.storage_shim,
    children: call.children,
  };
  if (before?.text !== undefined) line.tbt = before.text;
  if (after?.text !== undefined) line.tat = after.text;
  appendFileSync(log.lines, `${JSON.stringify(line)}\n`);
}

const groups = new Set<number>();

// the Windows tree kill: taskkill's process-tree form, forced, the pid as its own argument so no
// shell parses it; it follows the live tree from the leader, which is what a hung call has. The
// shape is pure so the harness pins it on a host that cannot run it.
export function windowsTreeKill(pid: number): { command: string; args: readonly string[] } {
  return { command: 'taskkill', args: ['/PID', String(pid), '/T', '/F'] };
}

const alive = (pid: number): boolean => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === 'EPERM';
  }
};

function signalGroup(pid: number, sig: NodeJS.Signals | 0): boolean {
  if (WINDOWS) {
    // a Windows call is one leader and its live tree: taskkill stops the tree, never a group
    if (sig === 0) return alive(pid);
    const { command, args } = windowsTreeKill(pid);
    const r = spawnSync(command, args, { stdio: 'ignore' });
    if (!r.error && r.status === 0) return true;
    // taskkill refused (already gone, or a PATH without System32): stop the leader at least,
    // and the file's final sweep tries the tree again
    try {
      process.kill(pid, 'SIGKILL');
      return true;
    } catch {
      return false;
    }
  }
  try {
    process.kill(-pid, sig);
    return true;
  } catch {
    return false;
  }
}

const parentOf = (pid: number): string => {
  const r = spawnSync('ps', ['-o', 'ppid=', '-p', String(pid)], { encoding: 'utf8' });
  return (r.stdout ?? '').trim();
};

export function sweep(): void {
  for (const pid of groups) {
    // a group whose leader is gone may have had its id reused by another worker's process, so
    // the kill is guarded by the parent; the product's own sweep leaves such a group too
    if (process.platform !== 'win32' && parentOf(pid) !== String(process.pid)) {
      if (signalGroup(pid, 0)) console.error(`exec sweep: left process group ${pid}: its leader is not this worker's child`);
      continue;
    }
    signalGroup(pid, 'SIGKILL');
  }
  groups.clear();
}

export function exec(cmd: string, args: readonly string[], options: ExecOptions): Promise<Run> {
  return launch(cmd, args, options).result;
}

export interface Launched {
  child: ChildProcess;
  result: Promise<Run>;
  signal: (sig: NodeJS.Signals) => void;
}

export function launch(cmd: string, args: readonly string[], { cwd, input = '', env = {}, group = false, timeout = EXEC_TIMEOUT_MS }: ExecOptions): Launched {
  // the log's target and the call's place are read before the child starts: a concurrent case may
  // have moved vitest's state by the time the child closes, and the before tree must be the one
  // the call starts on
  censusLine(cmd);
  const log = logOf();
  const at = log === null ? null : currentPlace(log, cwd);
  // the channel files and the shim are placed before the child starts, and only when the log is
  // on: the channel's variables ride the child's environment, never the test's recorded extra
  // environment. The shim's variables win over the test's as before; a test that explicitly names
  // its own counter or child file keeps that path so a probe can read the product's files itself
  const ordinal = log === null ? 0 : ++loggedCalls;
  const channel = log === null ? null : callChannel(cwd, env, log, ordinal);
  const childEnv =
    channel === null
      ? env
      : {
          ...env,
          ...channel.env,
          ...(env[CTX_TEST_STORAGE_LOG] === undefined ? {} : { [CTX_TEST_STORAGE_LOG]: env[CTX_TEST_STORAGE_LOG] }),
          ...(env[CTX_TEST_CHILD_LOG] === undefined ? {} : { [CTX_TEST_CHILD_LOG]: env[CTX_TEST_CHILD_LOG] }),
        };
  // detached gives a unix call its own group, the unit the timeout kills; on Windows the tree
  // kill follows the live tree from the leader, so the call still starts detached and tracked
  const started = performance.now();
  const child = spawn(hostCommand(cmd), args, { cwd, env: cleanEnv(cwd, childEnv), stdio: ['pipe', 'pipe', 'pipe'], detached: true });
  const pid = child.pid;
  if (pid) groups.add(pid);
  const result = new Promise<Run>((done, fail) => {
    const out: Buffer[] = [];
    const err: Buffer[] = [];
    let timedOut = false;
    const timer = setTimeout(() => {
      if (!pid) return;
      timedOut = true;
      if (WINDOWS) {
        signalGroup(pid, 'SIGKILL');
        return;
      }
      signalGroup(pid, 'SIGTERM');
      setTimeout(() => signalGroup(pid, 'SIGKILL'), KILL_GRACE_MS);
    }, timeout);
    // a pending bound is not a reason to keep the worker alive after its file: the child's own
    // stdio holds the process while it runs, and the sweep stops any child a test left behind
    timer.unref();
    child.stdout.on('data', (b: Buffer) => out.push(b));
    child.stderr.on('data', (b: Buffer) => err.push(b));
    child.on('error', (e) => {
      clearTimeout(timer);
      fail(e);
    });
    child.on('close', (code, signal) => {
      const durationMs = performance.now() - started;
      clearTimeout(timer);
      // a finished call drops from the set: a unix group that still holds a member reads alive,
      // while taskkill /T follows only a live tree, so a dead Windows leader has nothing left to
      // reach; the file's sweep kills whatever a live call left
      if (pid && !signalGroup(pid, 0)) groups.delete(pid);
      const bytes = Buffer.concat(out);
      const errBytes = Buffer.concat(err);
      if (log !== null && at !== null) {
        logCall(log, at, {
          cmd,
          args,
          input,
          env,
          code: code ?? null,
          signal,
          stdout: bytes,
          stderr: errBytes,
          pid,
          timedOut,
          storage: channel === null || !channel.covered || channel.counter === null ? null : readLines(channel.counter),
          storage_shim: channel === null || channel.shim === null ? null : readLines(channel.shim),
          children: channel === null ? 0 : readChildren(channel.child),
        });
      }
      if (timedOut) {
        const killed = WINDOWS ? 'process tree' : 'process group';
        fail(new Error(`exec: ${[cmd, ...args].join(' ')} timed out after ${timeout} ms; its ${killed} was killed`));
        return;
      }
      const run: Run = {
        code: code ?? 128 + (signal ? constants.signals[signal] : 0),
        stdout: bytes.toString('utf8'),
        stderr: errBytes.toString('utf8'),
        bytes,
        signal,
        durationMs,
      };
      // the timing is the call's own edge, never part of a result's compared shape: a check that
      // deep-equals two runs compares their answers, not how long each took
      Object.defineProperty(run, 'durationMs', { enumerable: false });
      done(run);
    });
  });
  child.stdin.on('error', () => undefined);
  if (input !== null) child.stdin.end(input);
  const signal = (sig: NodeJS.Signals) => {
    if (group && pid) {
      if (WINDOWS) signalGroup(pid, 'SIGKILL');
      else process.kill(-pid, sig);
    } else {
      child.kill(sig);
    }
  };
  return { child, result, signal };
}
