// The comparison of finding THE_PROOF: pairs the call log of two runs of the suite and reports
// every difference their bytes show, after the named masks. A log is the folder launch writes
// when CTX_TEST_CALL_LOG names it (one JSONL line per call, one file per worker, and a content
// addressed blob folder beside them).
//
//   bun tests/support/compare-calls.ts <before-dir> <after-dir> [--list=<file>]
//
// The pairing identity of a call is its file, its hook's suite name when it has one (a body
// carries none, vitest exposing no reliable test identity under in-file concurrency), its fixture
// sandbox, its folder inside that sandbox, its command, and its arguments. Calls sharing an
// identity compare as a multiset, so a Promise.all race reads clean while a real byte difference
// still reports. A log folder may hold one run root per suite invocation (the heavy set runs one
// vitest invocation per entry), so every run header's root and pid are read, not the first one's.
// Each difference is checked against the tracked list of intended changes beside this script: a
// difference a row claims passes, a difference no row claims is a break, and a row no difference
// matches is stale. Exit 0 on clean or on-list, 1 on an unexplained difference or a stale row, 2
// on a usage or read failure (including a damaged log line and a missing list).
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const DEFAULT_LIST = join(HERE, 'intended-changes.tsv');

const sha1 = (b: string | Buffer): string => createHash('sha1').update(b).digest('hex');

// ---------------------------------------------------------------- the masks
// Each mask is a stated blind spot of the comparison. The first six are in the order finding
// THE_PROOF names them; the seventh, a path-only mask for the store's killed-write temp, stands
// on the report's row as THE_PROOF requires. A mask replaces a span on both sides and counts what
// it hid; a mask beyond that list is a finding with the case that needed it, never a silent
// addition here.
interface Side {
  roots: readonly string[];
  today: string;
  tz: string;
  blobs: string;
  pids: readonly string[];
  content: Map<string, string>;
  counts: Map<string, number>;
}

interface Mask {
  name: string;
  apply: (text: string, side: Side) => { text: string; spans: number };
}

const replaceAll = (text: string, from: string, to: string): { text: string; spans: number } => {
  if (from === '') return { text, spans: 0 };
  const parts = text.split(from);
  return { text: parts.join(to), spans: parts.length - 1 };
};

// a regular expression mask over the latin1 view of the bytes, so every byte that is not a span
// round trips exactly
const pattern = (re: RegExp, to: string): ((text: string) => { text: string; spans: number }) => (text) => {
  const spans = text.match(re)?.length ?? 0;
  return { text: spans === 0 ? text : text.replace(re, to), spans };
};

const MASKS: readonly Mask[] = [
  {
    name: 'sandbox-and-run-root-paths',
    apply: (text, side) => {
      // a heavy log folder holds one run root per entry's vitest invocation, so every header's
      // root masks its own sandboxes: the tail mkdtemp gave each sandbox is hidden while the path
      // inside it stays compared; the bare roots are masked after the sandboxes, longest first so
      // one root that is a prefix of another never eats the longer one
      let out = text;
      let spans = 0;
      const roots = [...side.roots].sort((one, two) => two.length - one.length);
      for (const root of roots) {
        const sandboxes = pattern(new RegExp(`${root.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}/[^/\\s"\\\\]*`, 'g'), '<sandbox>')(out);
        out = sandboxes.text;
        spans += sandboxes.spans;
      }
      for (const root of roots) {
        const bare = replaceAll(out, root, '<run>');
        out = bare.text;
        spans += bare.spans;
      }
      return { text: out, spans };
    },
  },
  {
    name: 'store-and-docs-generated-ids',
    apply: (text, side) => {
      // only the minted token is hidden, so the slug, the block's kind, and the date it was minted
      // under stay compared: a store id is <date>-<5>, a docs id is <slug>-<kind>-<5>; masking
      // only the run's own date keeps a fixture's fixed id, which is compared, out of the mask
      const date = side.today.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const store = pattern(new RegExp(`(?<=${date}-)[a-z0-9]{5}\\b`, 'g'), '<id>')(text);
      const docs = pattern(/(?<=-[ropc]-)[a-z0-9]{5}\b/g, '<id>')(store.text);
      return { text: docs.text, spans: store.spans + docs.spans };
    },
  },
  {
    name: 'the-local-date-and-the-epoch-second',
    apply: (text, side) => {
      const date = replaceAll(text, side.today, '<date>');
      const epoch = pattern(/\b1[6-9]\d{8}\b/g, '<epoch>')(date.text);
      return { text: epoch.text, spans: date.spans + epoch.spans };
    },
  },
  {
    name: 'the-process-id-in-scratch-locks-undo-and-backup-stamps',
    apply: (text, side) => {
      let spans = 0;
      let out = text;
      for (const pid of side.pids) {
        // the scratch roots names a run leaves: verb.<pid>.<epoch>, pkg-install.<pid>.*,
        // pkg-uninstall.<pid>.*; the installer's unsettled stage .stage.<pid> and the placed
        // copy <dest>.placing-<pid> stand beside those prefixes, since a crashed install keeps
        // its stage and the next run's comparison would otherwise read the pid as a difference
        const one = pattern(new RegExp(`(?<=(?:verb|pkg-install|pkg-uninstall)\\.)${pid}(?=\\.)`, 'g'), '<pid>')(out);
        out = one.text;
        spans += one.spans;
        const stage = pattern(new RegExp(`(?<=\\.stage\\.)${pid}(?=[./\\\\\\s"']|$)`, 'g'), '<pid>')(out);
        out = stage.text;
        spans += stage.spans;
        const placing = pattern(new RegExp(`(?<=\\.placing-)${pid}(?=[./\\\\\\s"']|$)`, 'g'), '<pid>')(out);
        out = placing.text;
        spans += placing.spans;
      }
      const stamps = pattern(/\b(\d{8})-(\d{6})-(\d+)\b/g, '<backup-stamp>')(out);
      return { text: stamps.text, spans: spans + stamps.spans };
    },
  },
  {
    name: 'file-times-stored-by-the-code-graph',
    apply: (text) => pattern(/"(?:mtime|mtime_ns|modified)"\s*:\s*\d+/g, '"mtime":<time>')(text),
  },
  {
    name: 'git-hashes-a-tests-own-setup-makes',
    apply: (text) => pattern(/\b[0-9a-f]{40}\b/g, '<git-hash>')(text),
  },
];

// a tree path the store's single write leaves when it is killed mid write: the write stages
// `.` + the key's last segment + six random letters and digits, so two runs of one commit leave
// the same bytes under two names. Only a path segment shaped that way is hidden, and only in a
// tree path, so a stored file's content is never reached by this mask. The tail's own alphabet
// holds uppercase letters and digits, so a tail with neither reads as a name (`.contexture`,
// `.worktrees`, `.reports`), while a random tail reads as a temp and is hidden; a random tail of
// six lowercase letters is the one shape it misses. The case that named it is
// tests/drivers/store-leftovers.test.ts, and the report carries its row as finding THE_PROOF asks
const PATH_MASKS: readonly Mask[] = [
  {
    name: 'the-store-write-temp-tail',
    apply: (text) => {
      let spans = 0;
      const out = text.replace(/(^|[/\\])\.[A-Za-z0-9_.-]+([A-Za-z0-9]{6})(?=$|[/\\\s"'])/g, (match: string, lead: string, tail: string) => {
        if (!/[A-Z0-9]/.test(tail)) return match;
        spans += 1;
        return `${lead}<store-temp>`;
      });
      return { text: out, spans };
    },
  },
];

// a tree hash is never passed through the text masks, which is what keeps it the instrument's
// stored-byte record; the bytes a stored file holds are a different domain and take every mask
const CONTENT_MASKS = MASKS;
// a tree path takes the text masks and the path-only masks above
const TREE_MASKS: readonly Mask[] = [...MASKS, ...PATH_MASKS];

function maskText(text: string, side: Side, masks: readonly Mask[]): string {
  let out = text;
  for (const mask of masks) {
    const run = mask.apply(out, side);
    out = run.text;
    side.counts.set(mask.name, (side.counts.get(mask.name) ?? 0) + run.spans);
  }
  return out;
}

// ---------------------------------------------------------------- reading a run
interface Call {
  file: string;
  place: string;
  case: string | null;
  fixture: string | null;
  folder: string;
  cmd: string;
  args: readonly string[];
  env: Record<string, string>;
  stdin: string | null;
  code: number | null;
  signal: string | null;
  pid: number | null;
  stdout: string;
  stderr: string;
  timedOut: boolean;
  overlap?: boolean;
  tb: string | null;
  ta: string | null;
  tbt?: string;
  tat?: string;
}

interface Run {
  dir: string;
  side: Side;
  calls: Call[];
  trees: Map<string, string>;
  workers: number;
  unreadable: string[];
}

interface Header {
  root: string;
  today: string;
  tz: string;
  pid?: number;
}

// the fields a call line must carry for the comparison to read it; a line that parses but lacks
// one is a damaged log, not a call, and the run refuses it rather than crashing on a TypeError
function callProblem(call: Record<string, unknown>): string | null {
  const text = (v: unknown): boolean => typeof v === 'string';
  const nullableText = (v: unknown): boolean => v === null || v === undefined || typeof v === 'string';
  if (!text(call.file)) return 'file is not a string';
  if (!text(call.place)) return 'place is not a string';
  if (!nullableText(call.case)) return 'case is not a string or null';
  if (!nullableText(call.fixture)) return 'fixture is not a string or null';
  if (!text(call.folder)) return 'folder is not a string';
  if (typeof call.overlap !== 'boolean') return 'overlap is not a boolean';
  if (!text(call.cmd)) return 'cmd is not a string';
  if (!Array.isArray(call.args) || call.args.some((a) => typeof a !== 'string')) return 'args is not an array of strings';
  if (call.env !== null && call.env !== undefined && (typeof call.env !== 'object' || Array.isArray(call.env))) return 'env is not an object';
  if (!nullableText(call.stdin)) return 'stdin is not a string or null';
  if (call.code !== null && call.code !== undefined && typeof call.code !== 'number') return 'code is not a number or null';
  if (!nullableText(call.signal)) return 'signal is not a string or null';
  if (call.pid !== null && call.pid !== undefined && typeof call.pid !== 'number') return 'pid is not a number or null';
  if (typeof call.timedOut !== 'boolean') return 'timedOut is not a boolean';
  if (!text(call.stdout)) return 'stdout is not a string';
  if (!text(call.stderr)) return 'stderr is not a string';
  if (!nullableText(call.tb)) return 'tb is not a string or null';
  if (!nullableText(call.ta)) return 'ta is not a string or null';
  if (call.tbt !== undefined && !text(call.tbt)) return 'tbt is not a string';
  if (call.tat !== undefined && !text(call.tat)) return 'tat is not a string';
  return null;
}

function readRun(dir: string): Run {
  const abs = resolve(dir);
  if (!existsSync(abs)) {
    process.stderr.write(`compare-calls: no log folder at ${dir}\n`);
    process.exit(2);
  }
  const files = readdirSync(abs).filter((f) => f.endsWith('.jsonl')).sort();
  if (files.length === 0) {
    process.stderr.write(`compare-calls: no worker log in ${dir}\n`);
    process.exit(2);
  }
  const calls: Call[] = [];
  const trees = new Map<string, string>();
  const headers: Header[] = [];
  const unreadable: string[] = [];
  let workers = 0;
  for (const name of files) {
    workers += 1;
    const body = readFileSync(join(abs, name), 'utf8').split('\n');
    let header: Header | null = null;
    let callsHere = 0;
    for (let i = 0; i < body.length; i++) {
      const text = body[i];
      if (text === '') continue;
      let parsed: Record<string, unknown>;
      try {
        parsed = JSON.parse(text) as Record<string, unknown>;
      } catch {
        unreadable.push(`${name}:${i + 1} is not JSON`);
        continue;
      }
      if (parsed.kind === 'run') {
        if (typeof parsed.root !== 'string' || parsed.root === '') {
          unreadable.push(`${name}:${i + 1} run header names no root`);
          continue;
        }
        if (typeof parsed.today !== 'string' || parsed.today === '') {
          unreadable.push(`${name}:${i + 1} run header names no local date`);
          continue;
        }
        if (typeof parsed.tz !== 'string') {
          unreadable.push(`${name}:${i + 1} run header names no time zone`);
          continue;
        }
        header = { root: parsed.root, today: parsed.today, tz: parsed.tz, pid: typeof parsed.pid === 'number' ? parsed.pid : undefined };
        headers.push(header);
        continue;
      }
      if (parsed.kind !== 'call') {
        unreadable.push(`${name}:${i + 1} is neither a run header nor a call`);
        continue;
      }
      const problem = callProblem(parsed);
      if (problem !== null) {
        unreadable.push(`${name}:${i + 1} call line: ${problem}`);
        continue;
      }
      const call: Call = {
        file: parsed.file as string,
        place: parsed.place as string,
        case: (parsed.case as string | null | undefined) ?? null,
        fixture: (parsed.fixture as string | null | undefined) ?? null,
        folder: parsed.folder as string,
        cmd: parsed.cmd as string,
        args: parsed.args as string[],
        env: (parsed.env as Record<string, string> | undefined) ?? {},
        stdin: (parsed.stdin as string | null | undefined) ?? null,
        code: (parsed.code as number | null | undefined) ?? null,
        signal: (parsed.signal as string | null | undefined) ?? null,
        pid: (parsed.pid as number | null | undefined) ?? null,
        stdout: parsed.stdout as string,
        stderr: parsed.stderr as string,
        timedOut: parsed.timedOut as boolean,
        overlap: parsed.overlap as boolean,
        tb: (parsed.tb as string | null | undefined) ?? null,
        ta: (parsed.ta as string | null | undefined) ?? null,
        tbt: parsed.tbt as string | undefined,
        tat: parsed.tat as string | undefined,
      };
      if (call.tbt !== undefined) trees.set(call.tb ?? '', call.tbt);
      if (call.tat !== undefined) trees.set(call.ta ?? '', call.tat);
      calls.push(call);
      callsHere += 1;
    }
    if (callsHere > 0 && header === null) unreadable.push(`${name} carries calls but no run header`);
  }
  if (unreadable.length > 0) {
    for (const one of unreadable.slice(0, 20)) process.stderr.write(`compare-calls: ${one}\n`);
    process.stderr.write(`compare-calls: ${dir} holds ${unreadable.length} unreadable log line${unreadable.length === 1 ? '' : 's'}\n`);
    process.exit(2);
  }
  const roots = [...new Set(headers.map((h) => h.root))];
  const todays = [...new Set(headers.map((h) => h.today))];
  const zones = [...new Set(headers.map((h) => h.tz))];
  if (todays.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} holds ${todays.length} local dates (${todays.join(', ')}); one run stamps one date\n`);
    process.exit(2);
  }
  if (zones.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} holds ${zones.length} time zones (${zones.join(', ')}); one run reads one TZ\n`);
    process.exit(2);
  }
  const pids = [...new Set([...headers.map((h) => h.pid).filter((p): p is number => p !== undefined), ...calls.map((c) => c.pid).filter((p): p is number => p !== null && p !== undefined)])].map(String);
  const blobs = join(abs, 'blobs');
  const side: Side = {
    roots,
    today: todays[0] as string,
    tz: zones[0] as string,
    blobs,
    pids,
    content: new Map(),
    counts: new Map(),
  };
  return { dir: abs, side, calls, trees, workers, unreadable };
}

// the masked hash of a stored file's bytes, or the raw hash when the run kept no blob of it: a
// file over the 8 MiB limit, or a log written before that limit was raised, reads as `r:<hash>`
function maskedContent(side: Side, hash: string): string {
  const known = side.content.get(hash);
  if (known !== undefined) return known;
  const blob = join(side.blobs, hash);
  let value = `r:${hash}`;
  if (existsSync(blob)) {
    const raw = readFileSync(blob).toString('latin1');
    // a lock's pid file holds nothing but its holder's pid: the whole content is the pid, which
    // the shape masks of a stream cannot name, so it is matched against this run's own children
    const bare = raw.replace(/\n+$/, '');
    value = `c:${sha1(side.pids.includes(bare) ? '<pid>' : maskText(raw, side, CONTENT_MASKS))}`;
  }
  side.content.set(hash, value);
  return value;
}

function treeMap(text: string | undefined): Map<string, string> {
  const out = new Map<string, string>();
  if (text === undefined) return out;
  for (const line of text.split('\n')) {
    const at = line.lastIndexOf(' ');
    if (at < 0) continue;
    const tail = line.slice(at + 1);
    const head = line.slice(0, at);
    if (head.endsWith('/')) {
      out.set(head, `d ${tail}`);
      continue;
    }
    const split = head.lastIndexOf(' ');
    if (split < 0) continue;
    out.set(head.slice(0, split), `${head.slice(split + 1)} ${tail}`);
  }
  return out;
}

// what one call changed in its sandbox, as the thing two runs compare: a path added, removed or
// rewritten between the trees before and after it, with the content hash masked through the
// blobs
function delta(run: Run, call: Call): string {
  const before = treeMap(call.tb === null ? undefined : run.trees.get(call.tb));
  const after = treeMap(call.ta === null ? undefined : run.trees.get(call.ta));
  const lines: string[] = [];
  const path = (p: string): string => maskText(p, run.side, TREE_MASKS);
  for (const [p, v] of after) {
    const was = before.get(p);
    if (was === undefined) {
      lines.push(`+ ${path(p)} ${maskValue(run.side, v)}`);
    } else if (was !== v) {
      lines.push(`~ ${path(p)} ${maskValue(run.side, v)}`);
    }
  }
  for (const p of before.keys()) if (!after.has(p)) lines.push(`- ${path(p)}`);
  return lines.sort().join('\n');
}

function maskValue(side: Side, value: string): string {
  // a folder's mode is part of what the tree records, so it stays compared; only the content
  // hash of a file goes through the content masks
  if (value.startsWith('d ')) return `dir ${value.slice(2)}`;
  const at = value.indexOf(' ');
  if (at < 0) return value;
  const mode = value.slice(0, at);
  const tail = value.slice(at + 1);
  // a link's hash is of its target's text, not of stored bytes: it stays compared as it is
  if (tail.startsWith('link:') || tail === 'special' || tail === 'unreadable') return `${mode} ${tail}`;
  return `${mode} ${maskedContent(side, tail)}`;
}

// ---------------------------------------------------------------- the entries
interface Entry {
  key: string;
  label: string;
  place: string;
  overlap: boolean;
  channels: { stdin: string; code: string; signal: string; stdout: string; stderr: string; tree: string };
}

const latin1 = (b64: string | null): string => (b64 === null ? '<held open>' : Buffer.from(b64, 'base64').toString('latin1'));

function entryOf(run: Run, call: Call): Entry {
  const maskedArgs = call.args.map((a) => maskText(a, run.side, MASKS));
  const maskedStdin = maskText(latin1(call.stdin), run.side, MASKS);
  // a hook's suite name is the one provable place the log carries, so it joins the identity when
  // it is present: a call that moved from a hook to a body then reads as a lost call instead of
  // a clean swap. A body's place is not used, since vitest's current task under in-file
  // concurrency is not reliable and would break a clean compare
  const key = JSON.stringify([call.file, call.fixture, call.folder, maskText(call.cmd, run.side, MASKS), maskedArgs, maskedStdin, call.case]);
  return {
    key,
    label: `${call.file} :: ${call.fixture ?? '<none>'} :: ${call.cmd} ${maskedArgs.join(' ')}`,
    place: `${call.place}${call.case === null ? '' : ` ${call.case}`}`,
    overlap: call.overlap === true,
    channels: {
      stdin: maskedStdin,
      code: call.signal === null ? String(call.code) : `signal:${call.signal}`,
      signal: call.signal ?? '',
      stdout: maskText(latin1(call.stdout), run.side, MASKS),
      stderr: maskText(latin1(call.stderr), run.side, MASKS),
      // a call whose window a sibling call in the same sandbox moved has no stored-byte record of
      // its own, so its tree stays out of the comparison and is counted apart
      tree: call.overlap === true ? '' : delta(run, call),
    },
  };
}

const channelNames = ['code', 'signal', 'stdout', 'stderr', 'stdin', 'tree'] as const;
type ChannelName = (typeof channelNames)[number];

// the channels a call's answer is made of, apart from the stored bytes: a call pairs with its twin
// by these, and the tree is compared only between twins, since a sandbox's state means nothing
// across two different calls
const settledNames = ['code', 'signal', 'stdout', 'stderr', 'stdin'] as const;

// the tuple is length prefixed through JSON, so a NUL inside one channel can never shift the
// boundary into the next
const settledOf = (e: Entry): string => JSON.stringify(settledNames.map((c) => e.channels[c]));

// ---------------------------------------------------------------- the intended-changes list
interface Row {
  line: number;
  pattern: string;
  channel: string;
  expected: string;
  reason: string;
  task: string;
}

function readList(path: string): Row[] {
  // the list is tracked beside this script, so a named or defaulted path that is not there is a
  // read failure, never a silent empty list that passes every difference
  if (!existsSync(path)) {
    process.stderr.write(`compare-calls: no intended-changes list at ${path}\n`);
    process.exit(2);
  }
  const rows: Row[] = [];
  const body = readFileSync(path, 'utf8').split('\n');
  for (let i = 0; i < body.length; i++) {
    const text = body[i];
    if (text.trim() === '' || text.trimStart().startsWith('#')) continue;
    const cells = text.split('\t');
    if (cells.length < 5) {
      process.stderr.write(`compare-calls: ${path}:${i + 1} is not five tab separated cells\n`);
      process.exit(2);
    }
    rows.push({ line: i + 1, pattern: cells[0] as string, channel: cells[1] as string, expected: cells[2] as string, reason: cells.slice(3, -1).join('\t'), task: cells[cells.length - 1] as string });
  }
  return rows;
}

const glob = (patternText: string): RegExp => new RegExp(`^${patternText.split('*').map((p) => p.replace(/[.+?^${}()|[\]\\]/g, '\\$&')).join('.*')}$`);

// ---------------------------------------------------------------- the report
const escape = (text: string, limit = 400): string => {
  const out: string[] = [];
  for (const ch of text.slice(0, limit)) {
    const code = ch.codePointAt(0) ?? 0;
    if (ch === '\n') out.push('\\n');
    else if (ch === '\t') out.push('\\t');
    else if (ch === '\r') out.push('\\r');
    else if (code < 0x20 || code === 0x7f) out.push(`\\x${code.toString(16).padStart(2, '0')}`);
    else out.push(ch);
  }
  return `${out.join('')}${text.length > limit ? '...' : ''}`;
};

const firstDifference = (a: string, b: string): number => {
  const n = Math.min(a.length, b.length);
  for (let i = 0; i < n; i++) if (a[i] !== b[i]) return i;
  return n;
};

interface Difference {
  kind: 'missing' | 'extra' | 'differ';
  label: string;
  channel: ChannelName | null;
  before: Entry | null;
  after: Entry | null;
  offset: number;
}

const differingSettled = (one: Entry, two: Entry): ChannelName[] => settledNames.filter((c) => one.channels[c] !== two.channels[c]);

function compare(before: Run, after: Run): Difference[] {
  const index = (run: Run): Map<string, Entry[]> => {
    const map = new Map<string, Entry[]>();
    for (const call of run.calls) {
      if (call.timedOut) continue;
      const entry = entryOf(run, call);
      const group = map.get(entry.key);
      if (group === undefined) map.set(entry.key, [entry]);
      else group.push(entry);
    }
    return map;
  };
  const left = index(before);
  const right = index(after);
  const keys = [...new Set([...left.keys(), ...right.keys()])].sort();
  const differences: Difference[] = [];
  // the stored bytes of two calls whose settled answer is the same tuple, compared as the
  // multiset of their trees: two cases sharing a fixture may land in either order, so an order
  // that moved reads clean while a stored byte that differs still reports. A call whose window a
  // sibling moved recorded no tree and contributes none
  const compareTrees = (leftTrees: Entry[], rightTrees: Entry[]): void => {
    const group = (list: Entry[]): Map<string, Entry[]> => {
      const map = new Map<string, Entry[]>();
      for (const entry of list) {
        if (entry.channels.tree === '') continue;
        const known = map.get(entry.channels.tree);
        if (known === undefined) map.set(entry.channels.tree, [entry]);
        else known.push(entry);
      }
      return map;
    };
    const leftover = (mine: Map<string, Entry[]>, theirs: Map<string, Entry[]>): Entry[] => {
      const out: Entry[] = [];
      for (const [tree, list] of mine) {
        const known = theirs.get(tree)?.length ?? 0;
        if (list.length > known) out.push(...list.slice(known));
      }
      return out;
    };
    const onlyLeft = leftover(group(leftTrees), group(rightTrees));
    const onlyRight = leftover(group(rightTrees), group(leftTrees));
    const claimed = new Set<Entry>();
    for (const one of onlyLeft) {
      let best: Entry | null = null;
      let bestScore = Number.POSITIVE_INFINITY;
      for (const two of onlyRight) {
        if (claimed.has(two)) continue;
        const score = firstDifference(one.channels.tree, two.channels.tree);
        if (score < bestScore) {
          bestScore = score;
          best = two;
        }
      }
      if (best === null) {
        differences.push({ kind: 'missing', label: one.label, channel: 'tree', before: one, after: null, offset: 0 });
        continue;
      }
      claimed.add(best);
      differences.push({ kind: 'differ', label: one.label, channel: 'tree', before: one, after: best, offset: firstDifference(one.channels.tree, best.channels.tree) });
    }
    for (const two of onlyRight) if (!claimed.has(two)) differences.push({ kind: 'extra', label: two.label, channel: 'tree', before: null, after: two, offset: 0 });
  };
  for (const key of keys) {
    const leftEntries = left.get(key) ?? [];
    const rightEntries = right.get(key) ?? [];
    // exact pairs first: the settled tuples equal as multisets, so a race in the order of two
    // concurrent calls reads clean
    const pools = new Map<string, Entry[]>();
    for (const entry of rightEntries) {
      const tuple = settledOf(entry);
      const group = pools.get(tuple);
      if (group === undefined) pools.set(tuple, [entry]);
      else group.push(entry);
    }
    const exact: { one: Entry; two: Entry }[] = [];
    const unmatchedLeft: Entry[] = [];
    for (const one of leftEntries) {
      const pool = pools.get(settledOf(one));
      if (pool !== undefined && pool.length > 0) exact.push({ one, two: pool.shift() as Entry });
      else unmatchedLeft.push(one);
    }
    const unmatchedRight: Entry[] = [];
    for (const pool of pools.values()) unmatchedRight.push(...pool);
    // a call whose settled answer changed pairs with its closest counterpart on the other side,
    // and reports every channel that changed, so a second changed channel or a changed stored
    // file is never hidden behind the first
    const changed: { one: Entry; two: Entry }[] = [];
    const claimed = new Set<Entry>();
    for (const one of unmatchedLeft) {
      let best: Entry | null = null;
      let bestScore = Number.POSITIVE_INFINITY;
      for (const two of unmatchedRight) {
        if (claimed.has(two)) continue;
        const score = differingSettled(one, two).length;
        if (score < bestScore) {
          bestScore = score;
          best = two;
        }
      }
      if (best === null) {
        differences.push({ kind: 'missing', label: one.label, channel: null, before: one, after: null, offset: 0 });
        continue;
      }
      claimed.add(best);
      changed.push({ one, two: best });
    }
    for (const two of unmatchedRight) if (!claimed.has(two)) differences.push({ kind: 'extra', label: two.label, channel: null, before: null, after: two, offset: 0 });
    for (const { one, two } of changed) {
      for (const channel of differingSettled(one, two)) {
        differences.push({ kind: 'differ', label: one.label, channel, before: one, after: two, offset: firstDifference(one.channels[channel], two.channels[channel]) });
      }
    }
    // the stored bytes of an exact pair, compared by settled tuple as a multiset
    const tuples = new Map<string, { left: Entry[]; right: Entry[] }>();
    for (const { one, two } of exact) {
      const tuple = settledOf(one);
      const group = tuples.get(tuple);
      if (group === undefined) tuples.set(tuple, { left: [one], right: [two] });
      else {
        group.left.push(one);
        group.right.push(two);
      }
    }
    for (const group of tuples.values()) compareTrees(group.left, group.right);
    // the stored bytes of a changed answer are compared with its twin, so a stored change behind
    // a changed stream is claimed separately instead of going unseen
    for (const { one, two } of changed) {
      if (one.overlap || two.overlap) continue;
      const a = one.channels.tree;
      const b = two.channels.tree;
      if (a === b) continue;
      const kind = a === '' ? 'extra' : b === '' ? 'missing' : 'differ';
      const beforeEntry = kind === 'extra' ? null : one;
      const afterEntry = kind === 'missing' ? null : two;
      differences.push({ kind, label: one.label, channel: 'tree', before: beforeEntry, after: afterEntry, offset: kind === 'differ' ? firstDifference(a, b) : 0 });
    }
  }
  return differences;
}

// ---------------------------------------------------------------- main
const args = process.argv.slice(2);
const paths = args.filter((a) => !a.startsWith('--'));
const listFlag = args.find((a) => a.startsWith('--list='));
if (paths.length !== 2) {
  process.stderr.write('usage: bun tests/support/compare-calls.ts <before-dir> <after-dir> [--list=<file>]\n');
  process.exit(2);
}
const listPath = listFlag === undefined ? DEFAULT_LIST : listFlag.slice('--list='.length);
const before = readRun(paths[0] as string);
const after = readRun(paths[1] as string);
// THE_PROOF's one value for both runs: two folders under different TZ values mask different
// dates and can read clean over a real difference
if (before.side.tz !== after.side.tz) {
  process.stderr.write(`compare-calls: the two runs read different time zones (${before.side.tz || '<none>'} and ${after.side.tz || '<none>'}); run both under one TZ\n`);
  process.exit(2);
}
const differences = compare(before, after);

const describeRun = (name: string, run: Run): string => {
  const timedOut = run.calls.filter((c) => c.timedOut).length;
  const overlapped = run.calls.filter((c) => c.overlap === true).length;
  return `${name}: ${run.workers} worker files, ${run.calls.length} calls (${timedOut} timed out, ${overlapped} with a tree left out, ${run.unreadable.length} unreadable lines), run roots ${run.side.roots.join(', ')}, today ${run.side.today}, tz ${run.side.tz || '<none>'}, ${run.side.pids.length} pids`;
};

process.stdout.write(`compare-calls: ${before.dir} -> ${after.dir}\n`);
process.stdout.write(`${describeRun('before', before)}\n`);
process.stdout.write(`${describeRun('after', after)}\n`);
const allMasks: readonly Mask[] = [...MASKS, ...PATH_MASKS];
process.stdout.write(`masks: ${allMasks.length}, each with the spans it hid (a path mask reads tree paths only)\n`);
for (const mask of allMasks) {
  process.stdout.write(`  ${mask.name}: before ${before.side.counts.get(mask.name) ?? 0}, after ${after.side.counts.get(mask.name) ?? 0}\n`);
}

const rows = readList(listPath);
const used = new Map<Row, number>();
const unexplained: Difference[] = [];
const onList: { difference: Difference; row: Row }[] = [];
for (const difference of differences) {
  const identity = difference.label;
  const channel = difference.channel;
  const matched = rows.filter((row) => {
    if (!glob(row.pattern).test(identity)) return false;
    if (row.channel === 'call') return difference.kind !== 'differ';
    if (row.channel !== channel) return false;
    if (row.expected === '*') return true;
    if (difference.after === null || channel === null) return false;
    const value = difference.after.channels[channel];
    if (channel === 'code') return value === row.expected;
    return value.includes(row.expected);
  });
  if (matched.length === 1) {
    const row = matched[0] as Row;
    onList.push({ difference, row });
    used.set(row, (used.get(row) ?? 0) + 1);
  } else {
    unexplained.push(difference);
  }
}

process.stdout.write(`pairs: ${differences.length} difference${differences.length === 1 ? '' : 's'} over ${new Set(before.calls.map((c) => c.file)).size} files\n`);
if (onList.length > 0) {
  process.stdout.write(`on list: ${onList.length}\n`);
  for (const [row, count] of used) process.stdout.write(`  ${listPath}:${row.line} claimed ${count} (${row.task}: ${row.reason})\n`);
}
const stale = rows.filter((row) => !used.has(row));
if (stale.length > 0) {
  process.stdout.write(`stale rows: ${stale.length}\n`);
  for (const row of stale) process.stdout.write(`  ${listPath}:${row.line} ${row.pattern} ${row.channel} (${row.task})\n`);
}
for (const difference of unexplained.slice(0, 40)) {
  process.stdout.write(`\n${difference.kind.toUpperCase()} ${difference.label}\n`);
  if (difference.channel === null) {
    process.stdout.write(`  call ${difference.kind} (${difference.before?.place ?? difference.after?.place ?? '?'})\n`);
    continue;
  }
  const channel = difference.channel;
  const x = difference.before?.channels[channel] ?? '';
  const y = difference.after?.channels[channel] ?? '';
  process.stdout.write(`  channel: ${channel} at offset ${difference.offset}\n`);
  process.stdout.write(`  before: ${escape(x)}\n`);
  process.stdout.write(`  after:  ${escape(y)}\n`);
}
if (unexplained.length > 40) process.stdout.write(`\n${unexplained.length - 40} more differences not printed\n`);

const verdict = unexplained.length > 0 ? 'different' : stale.length > 0 ? 'stale rows' : onList.length > 0 ? 'on list' : 'clean';
process.stdout.write(`\n${verdict}: ${differences.length - unexplained.length} claimed, ${unexplained.length} unexplained, ${stale.length} stale rows, list ${relative(process.cwd(), listPath) || listPath}\n`);
process.exit(unexplained.length === 0 && stale.length === 0 ? 0 : 1);
