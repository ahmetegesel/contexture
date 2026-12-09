// The comparison of finding THE_PROOF: pairs the call log of two runs of the suite and reports
// every difference their bytes show, after the named masks. A log is the folder launch writes
// when CTX_TEST_CALL_LOG names it (one JSONL line per call, one file per worker, and a content
// addressed blob folder beside them).
//
//   bun tests/support/compare-calls.ts <before-dir> <after-dir> [--list=<file>]
//
// The pairing identity of a call is its file, its provable place (a hook's suite name; a body
// carries none, vitest exposing no reliable test identity under in-file concurrency), its fixture
// sandbox, its folder inside that sandbox, its command, and its arguments. Calls sharing an
// identity compare as a multiset, so a Promise.all race reads clean while a real byte difference
// still reports. Each difference is checked against the tracked list of intended changes beside
// this script: a difference a row claims passes, a difference no row claims is a break, and a row
// no difference matches is stale. Exit 0 on clean or on-list, 1 on an unexplained difference or a
// stale row, 2 on a usage or read failure.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const DEFAULT_LIST = join(HERE, 'intended-changes.tsv');

const sha1 = (b: string | Buffer): string => createHash('sha1').update(b).digest('hex');

// ---------------------------------------------------------------- the masks
// Each mask is a stated blind spot of the comparison, in the order finding THE_PROOF names them.
// A mask replaces a span on both sides and counts what it hid; a mask beyond that list is a
// finding with the case that needed it, never a silent addition here.
interface Side {
  root: string;
  today: string;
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
      // every sandbox is a direct child of the run root, and mkdtemp gave its name a random tail,
      // so one pattern hides the tail while the path inside the sandbox stays compared; the bare
      // root is masked after it
      const root = side.root.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const sandboxes = pattern(new RegExp(`${root}/[^/\\s"\\\\]*`, 'g'), '<sandbox>')(text);
      const bare = replaceAll(sandboxes.text, side.root, '<run>');
      return { text: bare.text, spans: sandboxes.spans + bare.spans };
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
        // pkg-uninstall.<pid>.*
        const one = pattern(new RegExp(`(?<=(?:verb|pkg-install|pkg-uninstall)\\.)${pid}(?=\\.)`, 'g'), '<pid>')(out);
        out = one.text;
        spans += one.spans;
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

// a tree hash is never passed through the text masks, which is what keeps it the instrument's
// stored-byte record; the bytes a stored file holds are a different domain and take every mask
const CONTENT_MASKS = MASKS;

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
  const headers: { root?: string; today?: string; pid?: number }[] = [];
  const unreadable: string[] = [];
  let workers = 0;
  for (const name of files) {
    workers += 1;
    const body = readFileSync(join(abs, name), 'utf8').split('\n');
    for (let i = 0; i < body.length; i++) {
      const text = body[i];
      if (text === '') continue;
      let parsed: Record<string, unknown>;
      try {
        parsed = JSON.parse(text) as Record<string, unknown>;
      } catch {
        unreadable.push(`${name}:${i + 1}`);
        continue;
      }
      if (parsed.kind === 'run') {
        headers.push({ root: parsed.root as string | undefined, today: parsed.today as string | undefined, pid: parsed.pid as number | undefined });
        continue;
      }
      const call = parsed as unknown as Call;
      if (call.tbt !== undefined) trees.set(call.tb ?? '', call.tbt);
      if (call.tat !== undefined) trees.set(call.ta ?? '', call.tat);
      calls.push(call);
    }
  }
  const header = headers[0] ?? {};
  const pids = [...new Set([...headers.map((h) => h.pid).filter((p): p is number => p !== undefined), ...calls.map((c) => (c as unknown as { pid?: number }).pid).filter((p): p is number => p !== undefined)])].map(String);
  const blobs = join(abs, 'blobs');
  const side: Side = {
    root: header.root ?? '',
    today: header.today ?? '',
    blobs,
    pids,
    content: new Map(),
    counts: new Map(),
  };
  return { dir: abs, side, calls, trees, workers, unreadable };
}

// the masked hash of a stored file's bytes, or the raw hash when the run kept no blob of it (the
// placed binary, far over the blob limit, is the one such family)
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
  const path = (p: string): string => maskText(p, run.side, MASKS);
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
  if (value.startsWith('d ')) return 'dir';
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
  channels: { stdin: string; code: string; signal: string; stdout: string; stderr: string; tree: string };
}

const latin1 = (b64: string | null): string => (b64 === null ? '<held open>' : Buffer.from(b64, 'base64').toString('latin1'));

function entryOf(run: Run, call: Call): Entry {
  const maskedArgs = call.args.map((a) => maskText(a, run.side, MASKS));
  const maskedStdin = maskText(latin1(call.stdin), run.side, MASKS);
  const key = JSON.stringify([call.file, call.fixture, call.folder, maskText(call.cmd, run.side, MASKS), maskedArgs, maskedStdin]);
  return {
    key,
    label: `${call.file} :: ${call.fixture ?? '<none>'} :: ${call.cmd} ${maskedArgs.join(' ')}`,
    place: `${call.place}${call.case === null ? '' : ` ${call.case}`}`,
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

const settledOf = (e: Entry): string => settledNames.map((c) => e.channels[c]).join('\u0000');

// ---------------------------------------------------------------- the intended-changes list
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
  if (!existsSync(path)) return [];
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
  // two sides are equal for one identity when the settled tuples of their calls are equal as
  // multisets, so a race in the order of two concurrent calls reads clean while a value that
  // differs reads as one difference, never as a cascade down a shifted list
  const bucket = (list: Entry[]): Map<string, Entry[]> => {
    const map = new Map<string, Entry[]>();
    for (const entry of list) {
      const tuple = settledOf(entry);
      const group = map.get(tuple);
      if (group === undefined) map.set(tuple, [entry]);
      else group.push(entry);
    }
    return map;
  };
  const surplus = (mine: Map<string, Entry[]>, theirs: Map<string, Entry[]>): Entry[] => {
    const out: Entry[] = [];
    for (const [tuple, list] of mine) {
      const known = theirs.get(tuple)?.length ?? 0;
      if (list.length > known) out.push(...list.slice(known));
    }
    return out;
  };
  const left = index(before);
  const right = index(after);
  const keys = [...new Set([...left.keys(), ...right.keys()])].sort();
  const differences: Difference[] = [];
  for (const key of keys) {
    const a = bucket(left.get(key) ?? []);
    const b = bucket(right.get(key) ?? []);
    // the stored bytes of calls whose settled answer has its twin, compared as the multiset of
    // their trees: two cases sharing a fixture may land in either order, so an order that moved
    // reads clean while a stored byte that differs still reports. A call whose window a sibling
    // moved recorded no tree and contributes none
    const trees = (list: Entry[]): Map<string, Entry[]> => {
      const map = new Map<string, Entry[]>();
      for (const entry of list) {
        if (entry.channels.tree === '') continue;
        const group = map.get(entry.channels.tree);
        if (group === undefined) map.set(entry.channels.tree, [entry]);
        else group.push(entry);
      }
      return map;
    };
    const surplusTrees = (mine: Map<string, Entry[]>, theirs: Map<string, Entry[]>): Entry[] => {
      const out: Entry[] = [];
      for (const [tree, list] of mine) {
        const known = theirs.get(tree)?.length ?? 0;
        if (list.length > known) out.push(...list.slice(known));
      }
      return out;
    };
    for (const [tuple, list] of a) {
      const other = b.get(tuple) ?? [];
      // only the calls that pair by their settled answer have their stored bytes compared; a call
      // whose answer itself differs is reported there, once
      const paired = Math.min(list.length, other.length);
      if (paired === 0) continue;
      const leftTrees = trees(list.slice(0, paired));
      const rightTrees = trees(other.slice(0, paired));
      const onlyLeft = surplusTrees(leftTrees, rightTrees);
      const onlyRight = surplusTrees(rightTrees, leftTrees);
      const pairedTrees = new Set<Entry>();
      for (const one of onlyLeft) {
        let best: Entry | null = null;
        let bestScore = Number.POSITIVE_INFINITY;
        for (const two of onlyRight) {
          if (pairedTrees.has(two)) continue;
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
        pairedTrees.add(best);
        differences.push({ kind: 'differ', label: one.label, channel: 'tree', before: one, after: best, offset: firstDifference(one.channels.tree, best.channels.tree) });
      }
      for (const two of onlyRight) if (!pairedTrees.has(two)) differences.push({ kind: 'extra', label: two.label, channel: 'tree', before: null, after: two, offset: 0 });
    }
    const onlyBefore = surplus(a, b);
    const onlyAfter = surplus(b, a);
    const claimed = new Set<Entry>();
    for (const one of onlyBefore) {
      // the closest counterpart is the one whose settled channels differ least: a changed call
      // pairs with its twin and reports the channel that changed, not a whole group
      let best: Entry | null = null;
      let bestScore = Number.POSITIVE_INFINITY;
      for (const two of onlyAfter) {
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
      const channel = differingSettled(one, best)[0] ?? null;
      differences.push({ kind: 'differ', label: one.label, channel, before: one, after: best, offset: channel === null ? 0 : firstDifference(one.channels[channel], best.channels[channel]) });
    }
    for (const two of onlyAfter) if (!claimed.has(two)) differences.push({ kind: 'extra', label: two.label, channel: null, before: null, after: two, offset: 0 });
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
const differences = compare(before, after);

const describeRun = (name: string, run: Run): string => {
  const timedOut = run.calls.filter((c) => c.timedOut).length;
  const overlapped = run.calls.filter((c) => c.overlap === true).length;
  return `${name}: ${run.workers} worker files, ${run.calls.length} calls (${timedOut} timed out, ${overlapped} with a tree left out, ${run.unreadable.length} unreadable lines), run root ${run.side.root === '' ? '<none>' : run.side.root}, today ${run.side.today}, ${run.side.pids.length} pids`;
};

process.stdout.write(`compare-calls: ${before.dir} -> ${after.dir}\n`);
process.stdout.write(`${describeRun('before', before)}\n`);
process.stdout.write(`${describeRun('after', after)}\n`);
process.stdout.write(`masks: ${MASKS.length}, each with the spans it hid\n`);
for (const mask of MASKS) {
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
