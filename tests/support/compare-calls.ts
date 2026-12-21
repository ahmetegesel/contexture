// The comparison of finding THE_PROOF: pairs the call log of two runs of the suite and reports
// every difference their bytes show, after the named masks. A log is the folder launch writes
// when CTX_TEST_CALL_LOG names it (one JSONL line per call, one file per worker, and a content
// addressed blob folder beside them). Each worker's run header names the binary the suite ran,
// its sha256, and the commit the product was built at (the suite's HEAD when the support code
// names none); the tool prints both sides' products and refuses a pair that names two commits and
// shows one binary hash, since that pair tests one build against itself. One suite runs two
// products, so a twin of one commit with a second build on one side reads clean while both
// headers still name their binaries. The binary's path is the build's own, so the tool replaces
// it with <binary> in each call's command, arguments, and environment from that side's header;
// the header keeps the real path, and only the whole path token is replaced.
//
//   bun tests/support/compare-calls.ts <before-dir> <after-dir> [--list=<file>] [--tasks=<slug>,...]
//
// The pairing identity of a call is the set of its fixture sandbox, its folder inside that
// sandbox, its command, its masked arguments, and its input. Calls sharing an identity compare as
// a multiset, so a Promise.all race reads clean while a real byte difference still reports; a call
// missing on one side and extra on the other in one fixture under one command with the same answer
// is that same race, and its stored bytes belong to the case; and two calls sharing one argument
// set and differing only by their input exchange the one success and the one refusal between those
// inputs, which the input permutation pairs while every answer byte and the stored bytes stay
// compared. The log's file and its case are not in the identity: under the test runner's
// concurrency a shared fixture builder is credited to whichever file started it and a hook's suite
// flips to unknown when a sibling test starts, and the launch log knows a case only for a hook's
// calls, never an ordinal. THE_PROOF's pairing by case and ordinal is withdrawn; the file and the
// case stay in the label for the report. Two calls of one identity exchanging their answers is the
// pairing's blind spot: their settled answers are one multiset, the pair reads clean, and the
// final report names it.
// The nondeterministic classes are settled by name, each printing its count and each recognized by
// the case that proves it, never by a fixture alone: the store faults TERM window (the kill's
// instant, tests/drivers/store-faults.test.ts), the authoring check's live install failing under
// load (tests/packages/authoring.test.ts), and the printed path lengths (the product pid's digit
// count, tests/base/init.test.ts and tests/engine/migrate.test.ts); a fixture's own marker file
// joins the named test artifacts. A log folder may hold one run root per suite
// invocation (the heavy set runs one vitest invocation per entry), so every run header's root and
// pid are read, not the first one's. Each difference is checked against the tracked list of
// intended changes beside this script: a difference a row claims passes, a difference no row
// claims is a break, and a row no difference matches is stale. The list keeps every row through
// the unit, each naming its task; --tasks=<slug>,... reads only the rows whose task cell is one it
// names, so a task's gate reads its own rows and the flag omitted reads every row, as the unit's
// end does. A row outside the read set is neither claimed nor stale, and a row stays when its task
// closes. A storage row whose expected cell starts with `exact:` names the whole after storage
// sequence: the text after the prefix holds newlines as the two characters \n and a literal
// backslash as \\, and the row matches only an after sequence equal to the decoded text; every
// other expected cell stays a substring the after value contains. Exit 0 on clean or on-list, 1 on
// an unexplained difference or a stale row, 2 on a usage or read failure (including a damaged log
// line and a missing list).
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const DEFAULT_LIST = join(HERE, 'intended-changes.tsv');

const sha1 = (b: string | Buffer): string => createHash('sha1').update(b).digest('hex');

// ---------------------------------------------------------------- the masks
// Each mask is a stated blind spot of the comparison: the six finding THE_PROOF names, the store
// temp's path mask, and the reach and artefact rows this harden's report carries (the sandbox's
// tokenized form, the archive pins and checksums a test builds, the loopback port a test's server
// binds, and the generated law layer's source checksum). A mask replaces a span on both sides and
// counts what it hid; a nested test runner's timings and a race's interchangeable call are
// normalised in the pairing instead. The masks that reach past their target are narrowed to their
// carriers (finding AMENDED_AFTER_THE_GROUND_PASS): the generated id mask to the store id and the
// docs id; the 40 hex mask to a git hash carrier (a bare hash line, commit, at, cached, pin,
// --since, a git URL's #, a moved-to, and a git index line), never a plain 40 hex in prose; the
// 64 hex mask to the archive pin's own words (pin=, pin, #sha256=, up to date at, the pin moved
// to, updated to, the source pins, the download is, SHA256SUMS says, was), never a field named
// fingerprint, an if-match, a doc content hash, a graph hash, or a checksum line; the ten digit
// mask to the epoch of a clock-named slug with its occurrence chain, to an epoch field without
// one, and to the product's verb.<pid>.<epoch> scratch stamp; and a digits-only stored file is a
// pid slot only when its name says pid. A mask beyond the named list is a finding with the case
// that needed it, never a silent addition here. Two masks joined on the master's word of
// 2026-12-13 (unit core-separation, entry
// 2026-12-13-the-masters-word-two-narrow-rules-for-the-heavy-comparison): the epoch inside a
// value_b64 carrier, and the test's own process id echoed by two refusal lines and move-freeze's
// holder argument; the final report lists each with its reach.
interface Side {
  roots: readonly string[];
  today: string;
  tz: string;
  binary: string;
  binarySha256: string;
  commit: string;
  blobs: string;
  pids: readonly string[];
  pidSet: Set<string>;
  names: readonly string[];
  content: Map<string, string>;
  counts: Map<string, number>;
  // the bytes of the payload the runtime places: its content hashes, read from the placed runtime
  // paths in the logged trees, and the POSIX cksum:size pairs those bytes produce. A product-changing
  // pair builds a different binary on each side, so these bytes are the build's, never a verb's
  // answer; the path and mode stay compared, and a file with any other bytes stays compared
  payload: Set<string>;
  payloadChecksums: Set<string>;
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
const pattern = (re: RegExp, to: string | ((match: string) => string)): ((text: string) => { text: string; spans: number }) => (text) => {
  const spans = text.match(re)?.length ?? 0;
  return { text: spans === 0 ? text : text.replace(re, to as string), spans };
};

// a hash mask over the carrier words that introduce a git hash or an archive pin: the value is
// hidden only where one of them stands right before it, so a plain 40 or 64 hex value in prose, a
// fingerprint, a doc content hash, or a checksum line stays compared
const atCarrier = (re: RegExp, carriers: readonly RegExp[], to: string): ((text: string) => { text: string; spans: number }) => (text) => {
  let spans = 0;
  const out = text.replace(re, (match: string, offset: number) => {
    const before = text.slice(Math.max(0, offset - 32), offset);
    if (!carriers.some((carrier) => carrier.test(before))) return match;
    spans += 1;
    return to;
  });
  return { text: out, spans };
};

// the words a test's own git setup and the product's git reads put before a git hash: a bare
// hash at the start of a line (git rev-parse), commit, at, cached, pin= and pin, --since, a git
// URL's #, the pin lines' moved-to/was/pinned-to, a JSON commit field, and a git index line's mode
const GIT_HASH_CARRIERS: readonly RegExp[] = [
  /(?:^|\n)$/,
  /\bcommit $/,
  /\bat $/,
  /\bcached: $/,
  /\bpins?[= ]$/,
  /--since=$/,
  /\bsince $/,
  /\.git#$/,
  /ref=$/,
  /\b(?:was|pinned to|moved to|updated to) $/,
  /\bup to date at $/,
  /"commit"\s*:\s*"?$/,
  /\b[0-7]{6} $/,
];

// the words the archive pin is printed under: the configuration's pin=, the install record's
// pin line, a source's #sha256=, and the product's and the installer's own pin lines
const ARCHIVE_PIN_CARRIERS: readonly RegExp[] = [
  /\bpins?[= ]$/,
  /#sha256=$/,
  /\bup to date at $/,
  /\b(?:moved to|updated to|was) $/,
  /\bthe source pins $/,
  /\bthe download is $/,
  /SHA256SUMS says $/,
];

// POSIX cksum's CRC, the same table the engine's cksum_of folds: the installer's record line
// carries '<crc>:<size>' of the bytes it placed, and a payload line's pair is one more way to
// recognize the build's own bytes where the path alone would not (an extension's driver file)
const CRC: readonly number[] = Array.from({ length: 256 }, (_, i) => {
  let c = i << 24;
  for (let k = 0; k < 8; k += 1) c = (c & 0x8000_0000) !== 0 ? ((c << 1) ^ 0x04c1_1db7) >>> 0 : (c << 1) >>> 0;
  return c >>> 0;
});
const posixCksum = (bytes: Buffer): string => {
  let c = 0;
  for (const byte of bytes) c = (((c << 8) >>> 0) ^ (CRC[((c >>> 24) ^ byte) & 0xff] as number)) >>> 0;
  let n = bytes.length;
  while (n !== 0) {
    c = (((c << 8) >>> 0) ^ (CRC[((c >>> 24) ^ (n & 0xff)) & 0xff] as number)) >>> 0;
    n = Math.floor(n / 256);
  }
  return `${(~c) >>> 0}:${bytes.length}`;
};

// the runtime's placed files: the anchor and the seven entries the drawer's shape names. A
// backup of the runtime and a nested workspace's drawer repeat these paths below their own, so a
// path ending in one of them is a placement of the payload
const PAYLOAD_PATHS: readonly string[] = [
  '.contexture/ctx',
  '.contexture/modules/unit/scripts/data',
  '.contexture/storage/drivers/posix/driver',
  '.contexture/storage/scripts/driver-behavior',
  '.contexture/storage/scripts/driver-resolver',
  '.contexture/storage/scripts/store-clear',
  '.contexture/storage/scripts/store-data',
  '.contexture/storage/scripts/store-move',
];
const payloadPath = (p: string): boolean => PAYLOAD_PATHS.some((rel) => p === rel || p.endsWith(`/${rel}`));

// the product's clock values in a text: the run's local date, an entry slug's epoch second with
// its occurrence chain, an epoch field without one, the verb.<pid>.<epoch> scratch stamp, and a
// stamp's local time. The date and epoch mask applies it to a call's bytes and the base64 rule
// applies the same function to a decoded value, so one copy serves both carriers.
function maskDateAndEpoch(text: string, side: Side): { text: string; spans: number } {
  const date = replaceAll(text, side.today, '<date>');
  // an entry slug is <date>-event-<epoch>, and a second entry minted in the same second
  // carries an occurrence suffix whose chain the storage layer can extend (<epoch>-1, -2,
  // -1-1, ...); the whole chain is the same clock value's and is hidden with it, so two runs
  // whose calls straddle a second boundary compare. Elsewhere the epoch is hidden only where
  // the product names it: an epoch field (epoch=, epoch: , "epoch":) takes the bare number
  // with no chain, and the run's verb.<pid>.<epoch> scratch stamp its own. A ten digit value
  // in prose, in a file size, or under any other word stays compared
  let spans = 0;
  const epoch = date.text.replace(/\b1[6-9]\d{8}(?:-\d+)*\b/g, (match: string, offset: number) => {
    const before = date.text.slice(Math.max(0, offset - 24), offset);
    if (/-event-$/.test(before)) {
      spans += 1;
      return '<epoch>';
    }
    if (/(?:^|[^a-z0-9])(?:epoch=|epoch:\s*|"epoch"\s*:\s*"?)$/.test(before) || /verb\.\d+\.$/.test(before)) {
      if (match.includes('-')) return match;
      spans += 1;
      return '<epoch>';
    }
    return match;
  });
  // a stamp the product writes carries the local time of the same moment (a migrate
  // resume line's <date>T HH:MM:SS), which is a clock value like the date
  const time = pattern(/(?<![\d:])\d{2}:\d{2}:\d{2}\b/g, '<time>')(epoch);
  return { text: time.text, spans: date.spans + spans + time.spans };
}

// a test's own process id in move-freeze's holder argument: the number is the pid of a child the
// test started and let exit, so it differs between two runs of one product. A mask sees no
// command, so the argument's number is hidden where the arguments are masked; its own carrier's
// count rides under the mask's name, and the two refusal lines' numbers are the mask's own
function maskHolderArg(side: Side, arg: string): string {
  side.counts.set('the-test-process-id-echoed', (side.counts.get('the-test-process-id-echoed') ?? 0) + 1);
  return '<pid>';
}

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
      // an answer the log already tokenized names a sibling sandbox as <run>/<fixture>-<six
      // random>, and the entry's own sandbox as <sandbox>; only a segment carrying the mkdtemp
      // tail is a sandbox, so <run>/.contexture or any real segment under the run root stays
      // compared. Without this reach two runs of one commit lose each other's cross-fixture calls
      const token = pattern(/<run>\/[^/\s"\\]*-[A-Za-z0-9]{6}(?=$|[/\\\s"'])/g, '<sandbox>')(out);
      out = token.text;
      spans += token.spans;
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
      // only the minted token is hidden, so the date it was minted under stays compared: a store
      // id is <date>-<5> and the token is the whole of what follows the date, so a dated slug
      // (event, start, build) and its word stay compared; a docs id is <slug>-<kind>-<5>, its
      // kind marker <kind>- the carrier. Masking only the run's own date keeps a fixture's fixed
      // id, which is compared, out of the mask
      const date = side.today.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
      const store = pattern(new RegExp(`(?<=\\b${date}-)[a-z0-9]{5}(?![a-z0-9_-])`, 'g'), '<id>')(text);
      const docs = pattern(/(?<=-[ropc]-)[a-z0-9]{5}\b/g, '<id>')(store.text);
      return { text: docs.text, spans: store.spans + docs.spans };
    },
  },
  {
    // the generated law layer's header carries a checksum over its sources, and a source's
    // recorded time or path moves between runs. It runs before the date and epoch mask: a checksum
    // whose first number begins 16-19 is a clock-shaped value the epoch mask would eat first,
    // leaving the second number to compare. The core's own cksum stays compared
    name: 'the-law-layer-source-checksum',
    apply: (text) => pattern(/(?<=sources )\d+-\d+(?=;)/g, '<source-cksum>')(text),
  },
  {
    name: 'the-local-date-and-the-epoch-second',
    apply: (text, side) => maskDateAndEpoch(text, side),
  },
  {
    // a store answer and a storage move's scan dump carry stored values as base64 under a
    // value_b64 field, and a record text inside one carries its entry slug's epoch second. Only
    // that field is decoded: the decoded text takes the date and epoch mask's own function and is
    // encoded again, so every other byte of the decoded value stays compared, and a base64 value
    // under any other field name stays compared. A scan dump is a stored file, so the content
    // masks reach it as a call's stream does
    name: 'the-epoch-inside-an-encoded-value',
    apply: (text, side) => {
      let spans = 0;
      const out = text.replace(/("value_b64"\s*:\s*")([A-Za-z0-9+/]*={0,2})(")/g, (match: string, lead: string, value: string, tail: string) => {
        if (value === '') return match;
        const decoded = Buffer.from(value, 'base64').toString('latin1');
        const masked = maskDateAndEpoch(decoded, side);
        if (masked.text === decoded) return match;
        spans += masked.spans;
        return `${lead}${Buffer.from(masked.text, 'latin1').toString('base64')}${tail}`;
      });
      return { text: out, spans };
    },
  },
  {
    name: 'the-process-id-in-scratch-locks-undo-and-backup-stamps',
    apply: (text, side) => {
      let spans = 0;
      // a pid is hidden where its name or its shape says pid: a file named pid is the content
      // rule's, a bare pid argument is the entry's, and the shapes below are the product's own.
      // A bare number in a stored file that happens to equal a run pid is a stored value, never
      // a pid slot, so it stays compared (a note reading 12345 is not a lock's content)
      let out = text;
      // the scratch names are the product's own shapes: verb.<pid>.<epoch>, pkg-install.<pid>.*,
      // pkg-uninstall.<pid>.*. The pid after verb. can be a child the log never saw (a docs
      // binary's own helper), so those shapes hide any digit run; the epoch after it is the date
      // mask's own verb.<pid>.<epoch> carrier. A set check would miss the grandchild and split
      // two runs' calls
      const scratch = pattern(/(?<=(?:verb|pkg-install|pkg-uninstall)\.)\d+(?=\.)/g, '<pid>')(out);
      out = scratch.text;
      spans += scratch.spans;
      // the installer's unsettled stage .stage.<pid> and the placed copy <dest>.placing-<pid>
      // stand beside the scratch shapes: a crashed install keeps its stage, and a placed copy is
      // the extension's own <name>.<pid>, a child this run logged
      const stage = pattern(/(?<=\.stage\.)\d+(?=[./\\\s"']|$)/g, '<pid>')(out);
      out = stage.text;
      spans += stage.spans;
      const placing = pattern(/(?<=\.placing-)\d+(?=[/\\\s"']|$)/g, '<pid>')(out);
      out = placing.text;
      spans += placing.spans;
      const placedCopy = pattern(/(?<=[A-Za-z0-9_]\.)\d+(?=[/\\\s"']|$)/g, (match: string) => (side.pidSet.has(match) ? '<pid>' : match))(out);
      out = placedCopy.text;
      spans += placedCopy.spans;
      // a child's pid a product answer names in prose, and the init stage's init.<pid>.<n>: the
      // carriers are the product's own words, so a number elsewhere stays compared
      const prose = pattern(/(?<=\bpid )\d+(?=[\s,).:;]|$)/g, '<pid>')(out);
      out = prose.text;
      spans += prose.spans;
      const group = pattern(/(?<=\bgroup )\d+(?=[\s,).:;]|$)/g, '<pid>')(out);
      out = group.text;
      spans += group.spans;
      const init = pattern(/(?<=\binit\.)\d+(?=\.)/g, '<pid>')(out);
      out = init.text;
      spans += init.spans;
      const tmp = pattern(/(?<=\.tmp\.)\d+(?=[\s"':/]|$)/g, '<pid>')(out);
      out = tmp.text;
      spans += tmp.spans;
      const stamps = pattern(/\b(\d{8})-(\d{6})-(\d+)\b/g, '<backup-stamp>')(out);
      return { text: stamps.text, spans: spans + stamps.spans };
    },
  },
  {
    // the resolver's refusals echo the pid a test handed in: move-release's 'the storage moving
    // freeze is not held by pid '<n>'' and move-freeze's 'the holder pid '<n>' names no live
    // process'. The number is the test worker's own or a child's it started and let exit, never
    // the product's, so the pid mask does not reach it; only these two carrier lines hide it, and
    // move-freeze's holder argument is hidden where the arguments are masked, a mask seeing no
    // command. A pid anywhere else, and any other number, stays compared
    name: 'the-test-process-id-echoed',
    apply: (text) => pattern(/(?<=not held by pid ')\d+(?=')|(?<=the holder pid ')\d+(?=' names no live process)/g, '<pid>')(text),
  },
  {
    name: 'file-times-stored-by-the-code-graph',
    // the graph stores a fractional epoch (mtime: 1796865395.6210485): the epoch mask runs
    // first and replaces the ten digits with <epoch>, leaving the fraction, which differs every
    // run, so the value here is the raw number or the already masked <epoch>
    apply: (text) => pattern(/"(?:mtime|mtime_ns|modified)"\s*:\s*(?:\d+(?:\.\d+)?|<epoch>(?:\.\d+)?)/g, '"mtime":<time>')(text),
  },
  {
    // a test's own git setup writes commits and blobs whose hashes move between runs; the value
    // is hidden at a git hash carrier only, never a plain 40 hex in prose or a stored content hash
    name: 'git-hashes-a-tests-own-setup-makes',
    apply: atCarrier(/\b[0-9a-f]{40}\b/g, GIT_HASH_CARRIERS, '<git-hash>'),
  },
  {
    // a test's own package server binds an ephemeral loopback port (tests/packages/sources*);
    // the product receives the URL as an opaque source, so the port is the test's per-run value
    // and the case's success carries that the URL was right
    name: 'the-ephemeral-loopback-port-a-tests-server-binds',
    apply: (text) => pattern(/\b127\.0\.0\.1:\d{2,5}\b/g, '127.0.0.1:<port>')(text),
  },
  {
    // an extension archive a test rebuilds embeds its files' per-run times, so its sha256 pin
    // differs although the tree is the same; the pin stands on a state file's line, a config
    // line's pin=, a source URL's #sha256=, and in the product's own update and mismatch lines.
    // Only those carriers hide it: a field named fingerprint, an if-match, a doc content hash,
    // the code graph's per-file hash, and a Cargo.lock checksum stay compared
    name: 'the-archive-pin-a-test-rebuilds',
    apply: atCarrier(/(?<![0-9a-f])[0-9a-f]{64}\b/g, ARCHIVE_PIN_CARRIERS, '<pin>'),
  },
  {
    // the same rebuilt archive's compressed length moves by a few bytes with its header's time,
    // and the product's preview prints it; the archive's own bytes are compared by the case
    name: 'the-archive-length-a-test-builds',
    apply: (text) => pattern(/\barchive: \d+ bytes\b/g, 'archive: <bytes> bytes')(text),
  },
  {
    // an install record's file line carries the POSIX cksum:size of the bytes it placed. A copy
    // of the payload binary (a driver extension built from it) is the build's own bytes, so its
    // pair is hidden; any other file's pair, and the line's mode and path, stay compared
    name: 'the-installer-record-line-of-a-placed-payload',
    apply: (text, side) => {
      let spans = 0;
      const out = text.replace(/\bfile ([rwx-]{9}) (\d+:\d+) (\.contexture\/extensions\/[^\s"\\]+)/g, (match: string, mode: string, cksum: string, path: string) => {
        if (!side.payloadChecksums.has(cksum)) return match;
        spans += 1;
        return `file ${mode} <payload> ${path}`;
      });
      return { text: out, spans };
    },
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

// the one-landing race's stored body: two conditioned writers of one key, and the winner's value is
// stored. Which writer won moves between runs, and its rewrite is a delta only when the call's
// window missed its sibling's start or end, so delta hides that rewrite for the fixture alone and
// counts it here. The mask is reached from that fixture-keyed rule, never from a text mask, so its
// spans are only the rewrites it removed; an addition, a removal, the path, and the mode still
// compare, and the case asserts exactly one lands
const RACE_MASKS: readonly Mask[] = [
  {
    name: 'the-data-cond-race-winners-body',
    apply: (text) => ({ text, spans: 0 }),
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

// the same masks without their spans: a rule that validates an accepted record against a mask
// reads the masked bytes without inflating the counts the report prints beside the differences
function maskQuiet(text: string, side: Side, masks: readonly Mask[]): string {
  let out = text;
  for (const mask of masks) out = mask.apply(out, side).text;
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
  // the storage calls the shim recorded for this call, in order, or null when the call is not
  // covered (a test named its own resolver, no drawer resolver stood under its folder, or the
  // channel is not placed on this host)
  storage: readonly string[] | null;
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
  binary?: string;
  binarySha256?: string;
  commit?: string;
}

// the product's path moves with the build, and a pair compares two builds: the path is replaced
// with <binary> in a call's command, arguments, and environment from the header's own path, so a
// second build of one commit pairs on the product. Only the whole path token is replaced: a path
// character touching it on either side (an argument naming another file that merely starts with
// the binary's path) keeps the value compared, which the plants test holds
const PATH_CHAR = /[A-Za-z0-9._/-]/;
function binaryToken(text: string, binary: string): string {
  if (binary === '') return text;
  let out = text;
  let at = out.indexOf(binary);
  while (at >= 0) {
    const before = at === 0 ? '' : (out[at - 1] as string);
    const after = out.charAt(at + binary.length);
    if (!PATH_CHAR.test(before) && !PATH_CHAR.test(after)) {
      out = `${out.slice(0, at)}<binary>${out.slice(at + binary.length)}`;
      at = out.indexOf(binary, at + '<binary>'.length);
    } else {
      at = out.indexOf(binary, at + 1);
    }
  }
  return out;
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
  if (call.storage !== null && call.storage !== undefined) {
    if (!Array.isArray(call.storage) || call.storage.some((s) => typeof s !== 'string')) return 'storage is not an array of strings or null';
  }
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
        if (typeof parsed.binary !== 'string' || parsed.binary === '') {
          unreadable.push(`${name}:${i + 1} run header names no binary`);
          continue;
        }
        if (typeof parsed.binarySha256 !== 'string' || !/^[0-9a-f]{64}$/.test(parsed.binarySha256)) {
          unreadable.push(`${name}:${i + 1} run header names no binary sha256`);
          continue;
        }
        if (typeof parsed.commit !== 'string' || !/^[0-9a-f]{7,40}$/.test(parsed.commit)) {
          unreadable.push(`${name}:${i + 1} run header names no commit`);
          continue;
        }
        header = { root: parsed.root, today: parsed.today, tz: parsed.tz, pid: typeof parsed.pid === 'number' ? parsed.pid : undefined, binary: parsed.binary, binarySha256: parsed.binarySha256, commit: parsed.commit };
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
        storage: (parsed.storage as string[] | null | undefined) ?? null,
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
  const binaries = [...new Set(headers.map((h) => h.binary as string))];
  const hashes = [...new Set(headers.map((h) => h.binarySha256 as string))];
  const commits = [...new Set(headers.map((h) => h.commit as string))];
  if (todays.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} holds ${todays.length} local dates (${todays.join(', ')}); one run stamps one date\n`);
    process.exit(2);
  }
  if (zones.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} holds ${zones.length} time zones (${zones.join(', ')}); one run reads one TZ\n`);
    process.exit(2);
  }
  // one side of a comparison is one suite's log against one product: a folder naming two
  // binaries, two hashes, or two commits is not one run's log, and the pair's own reading would
  // be undefined, so it refuses here rather than in the pair
  if (binaries.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} names ${binaries.length} binaries (${binaries.join(', ')}); one side runs one product\n`);
    process.exit(2);
  }
  if (hashes.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} names ${hashes.length} binary hashes (${hashes.join(', ')}); one side runs one product\n`);
    process.exit(2);
  }
  if (commits.length !== 1) {
    process.stderr.write(`compare-calls: ${dir} names ${commits.length} commits (${commits.join(', ')}); one side names one product\n`);
    process.exit(2);
  }
  const pids = [...new Set([...headers.map((h) => h.pid).filter((p): p is number => p !== undefined), ...calls.map((c) => c.pid).filter((p): p is number => p !== null && p !== undefined)])].map(String);
  const blobs = join(abs, 'blobs');
  // the payload's own bytes, recognized where the runtime places them: a tree line under one of
  // the anchor's or the seven entries' paths, at any depth (a backup's runtime copy, a nested
  // workspace's drawer), names the build's binary. Its content hash and the POSIX cksum the
  // installer records for it are the two forms a difference can show
  const payload = new Set<string>();
  for (const text of trees.values()) {
    for (const line of text.split('\n')) {
      const parsedTree = /^(.*) ([0-7]+) ([0-9a-f]{40})$/.exec(line);
      if (parsedTree === null) continue;
      if (payloadPath(parsedTree[1] as string)) payload.add(parsedTree[3] as string);
    }
  }
  const payloadChecksums = new Set<string>();
  for (const hash of payload) {
    const blob = join(blobs, hash);
    if (existsSync(blob)) payloadChecksums.add(posixCksum(readFileSync(blob)));
  }
  const side: Side = {
    roots,
    today: todays[0] as string,
    tz: zones[0] as string,
    binary: binaries[0] as string,
    binarySha256: hashes[0] as string,
    commit: commits[0] as string,
    blobs,
    pids,
    pidSet: new Set(pids),
    names: [...new Set(calls.flatMap((call) => namedSandboxes(call.args)))],
    content: new Map(),
    counts: new Map(),
    payload,
    payloadChecksums,
  };
  // the product's path is the build's own: each call's command, arguments, and environment carry
  // the token in its place, so two builds of one commit pair on the product, never the path. The
  // header keeps the real path, and the hash and commit stay compared and printed
  for (const call of calls) {
    call.cmd = binaryToken(call.cmd, side.binary);
    call.args = call.args.map((one) => binaryToken(one, side.binary));
    call.env = Object.fromEntries(Object.entries(call.env).map(([k, v]) => [k, binaryToken(v, side.binary)]));
  }
  return { dir: abs, side, calls, trees, workers, unreadable };
}

// the masked hash of a stored file's bytes, or the raw hash when the run kept no blob of it: a
// file over the 8 MiB limit, or a log written before that limit was raised, reads as `r:<hash>`
function maskedContent(side: Side, hash: string, digitsArePids = false): string {
  // the cache keeps the two treatments apart: the same bytes in a pid file and in a stored file
  // are a pid slot in one and a stored value in the other
  const cacheKey = `${digitsArePids ? 'p' : 'c'}:${hash}`;
  const known = side.content.get(cacheKey);
  if (known !== undefined && !digitsArePids) return known;
  const blob = join(side.blobs, hash);
  let value = `r:${hash}`;
  if (existsSync(blob)) {
    const raw = readFileSync(blob).toString('latin1');
    // a lock's pid file holds nothing but its holder's pid, and a test's capture file holds the
    // pid of the child it started: the name alone says pid, so a stored file whose bytes happen
    // to be digits (a fixture's note, a counter) stays compared
    const text = digitsArePids ? raw.replace(/\d+/g, '<pid>') : maskText(raw, side, CONTENT_MASKS);
    value = `c:${sha1(maskNames(text, side.names).text)}`;
  }
  side.content.set(cacheKey, value);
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

// a tree path holding a test's own git repository: the index's stat data and the object set a
// git command writes differ between two runs of one commit, and the git-reading behavior under
// test is carried by the call's answers and the case's assertions, never by these bytes
const gitState = (p: string): boolean => p.split('/').includes('.git');
// a nested test runner's own cache and JSON report: its timings and its cache keys differ per run
const runnerState = (p: string): boolean => p.split('/').includes('vitest') || p.split('/').pop() === 'report.json';

// a file a fixture's own harness writes to observe or steer the product (a call log, a sweep
// marker, a captured pid, a hook's evidence): its bytes are the test's bookkeeping, never the
// product's answer, and their order or pid moves between runs. marker.log is the hook fixtures'
// own evidence file: three concurrent cases share one sandbox in tests/engine/help-native.test.ts,
// and a hook's write lands inside another call's tree window by timing alone
const testArtifact = (p: string): boolean => {
  const name = p.split('/').pop() ?? '';
  return name === 'pids' || name === 'marks-at-sweep' || name === 'resolver-calls' || name === 'hook-saw' || name === 'driver-state' || name === 'second-load-end.env' || name === 'marker.log'
    || name.endsWith('.pid') || name.endsWith('.pids') || name.endsWith('.calls');
};

// the extension installer's private stage: its backup files are numbered by the order the plan
// walks them, and its done marker is a digest of that order, so two runs of one commit may put
// the same files under different numbers
const stagePath = (p: string): boolean => p.includes('/.stage.') || p.startsWith('.stage.');
const stageBackup = (p: string): boolean => stagePath(p) && p.split('/').pop() === 'done';
// the data-cond race's one landing: the winner's rewrite of the key both writers conditioned on.
// The rewrite's body is whichever writer won, so delta hides it for that fixture alone and the
// mask table counts it; an addition, a removal, the path, and the mode still compare
const raceBody = (call: Call, p: string): boolean => fixtureKey(call.fixture) === 'data-cond-race-posix' && /^\.contexture\/notes\/r\d+$/.test(p);
// a file whose name says it holds a process id (a lock's pid, a capture's .pid): its digits are
// the pid slot, never a stored value; a file named anything else is compared by its bytes
const pidFile = (p: string): boolean => {
  const name = p.split('/').pop() ?? '';
  return name === 'pid' || name === 'pids' || name.endsWith('.pid') || name.endsWith('.pids');
};
// a test runner started inside the suite's own sandbox (tests/harness runs vitest again): it is
// found by its executable or by the vitest module its arguments name
const nestedRunner = (call: Call): boolean => /(^|\/)(vitest|vitest\.mjs)$/.test(call.cmd) || call.args.some((a) => /(^|\/)vitest(\.mjs)?$/.test(a));

// what one call changed in its sandbox, as the thing two runs compare: a path added, removed or
// rewritten between the trees before and after it, with the content hash masked through the
// blobs. A test's own git state, a nested runner's cache, and a test's pid capture files are the
// stated blind spots: their content is not compared
function delta(run: Run, call: Call): string {
  const before = treeMap(call.tb === null ? undefined : run.trees.get(call.tb));
  const after = treeMap(call.ta === null ? undefined : run.trees.get(call.ta));
  const lines: string[] = [];
  const names = run.side.names as readonly string[];
  const skip = (p: string): boolean => gitState(p) || (nestedRunner(call) && runnerState(p)) || testArtifact(p);
  const path = (p: string): string => {
    const masked = maskNames(maskText(p, run.side, TREE_MASKS), names).text;
    return stagePath(p) ? masked.replace(/(\/backup\/bak\.)\d+$/, '$1<n>') : masked;
  };
  for (const [p, v] of after) {
    if (skip(p)) continue;
    const was = before.get(p);
    if (was === undefined) {
      lines.push(`+ ${path(p)} ${stageBackup(p) ? '<stage-done>' : maskValue(run.side, v, pidFile(p))}`);
    } else if (was !== v) {
      if (raceBody(call, p)) {
        run.side.counts.set('the-data-cond-race-winners-body', (run.side.counts.get('the-data-cond-race-winners-body') ?? 0) + 1);
        continue;
      }
      lines.push(`~ ${path(p)} ${stageBackup(p) ? '<stage-done>' : maskValue(run.side, v, pidFile(p))}`);
    }
  }
  for (const p of before.keys()) if (!after.has(p) && !skip(p)) lines.push(`- ${path(p)}`);
  return lines.sort().join('\n');
}

function maskValue(side: Side, value: string, digitsArePids = false): string {
  // a folder's mode is part of what the tree records, so it stays compared; only the content
  // hash of a file goes through the content masks
  if (value.startsWith('d ')) return `dir ${value.slice(2)}`;
  const at = value.indexOf(' ');
  if (at < 0) return value;
  const mode = value.slice(0, at);
  const tail = value.slice(at + 1);
  // a link's hash is of its target's text, not of stored bytes: it stays compared as it is
  if (tail.startsWith('link:') || tail === 'special' || tail === 'unreadable') return `${mode} ${tail}`;
  // the build's own bytes at whatever path a placement or a backup repeats them: the path and
  // mode already compared, and only a file whose bytes are the payload's reads this way
  if (/^[0-9a-f]{40}$/.test(tail) && side.payload.has(tail)) {
    side.counts.set('the-placed-payload-binary', (side.counts.get('the-placed-payload-binary') ?? 0) + 1);
    return `${mode} c:<payload>`;
  }
  return `${mode} ${maskedContent(side, tail, digitsArePids)}`;
}

// ---------------------------------------------------------------- the entries
interface Entry {
  key: string;
  args: string;
  bucket: string;
  fixture: string;
  label: string;
  place: string;
  overlap: boolean;
  wrapped: boolean;
  term: TermCall | null;
  pid: number | null;
  channels: { stdin: string; code: string; signal: string; stdout: string; stderr: string; storage: string; tree: string };
}

const latin1 = (b64: string | null): string => (b64 === null ? '<held open>' : Buffer.from(b64, 'base64').toString('latin1'));

// a sandbox's basename as the product prints it: a fixture that a test cloned stands as
// <fixture>-<six>-clone-<target>, and one copied as <fixture>-<six>-copy-<six>; the fixture label
// is the call's own, so the reach is that label's run tail in prose, never another fixture's
function fixtureName(text: string, fixture: string | null): { text: string; spans: number } {
  if (fixture === null || fixture === '') return { text, spans: 0 };
  const escaped = fixture.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`\\b${escaped}-(?:[A-Za-z0-9]+-)?[A-Za-z0-9]{6}(?:(?:-copy|-clone)(?:-[A-Za-z0-9]{6})?)*\\b`, 'g');
  const spans = text.match(re)?.length ?? 0;
  return { text: spans === 0 ? text : text.replace(re, '<sandbox>'), spans };
}

// a nested test runner's console report carries the run's own timings, percentages and start
// clock; the pass/fail lines and counts stay compared, the timing values do not
function runnerTimings(text: string): string {
  return text
    // the colour codes a reporter writes are chosen by the run's own durations, so they go with
    // the timings they encode
    .replace(/\x1b\[[0-9;]*m/g, '')
    .replace(/\b\d+(?:\.\d+)? ?ms\b/g, '<ms>')
    .replace(/\b\d+(?:\.\d+)? ?s\b/g, '<s>')
    .replace(/\bStart at \d{2}:\d{2}:\d{2}\b/g, 'Start at <time>')
    .replace(/\b\d+%/g, '<pct>')
    // the parts of a Duration line are sorted by their relative cost, so their order moves with
    // the run's own samples
    .replace(/\([^)]*<pct>[^)]*\)/g, '(<parts>)');
}

// a fixture label a test copied: a clone made beside its sandbox carries the source's random
// suffix inside (<fixture>-<six>-clone-<target>) and a snapshot carries -copy markers; the
// fixture a call ran in is the label without those run tails, the target stays compared
function fixtureKey(fixture: string | null): string | null {
  if (fixture === null) return null;
  let label = fixture;
  for (;;) {
    const clone = label.replace(/-[A-Za-z0-9]{6}(?=-clone-)/, '');
    if (clone !== label) {
      label = clone;
      continue;
    }
    const copy = label.replace(/-[A-Za-z0-9]{6}-copy$/, '').replace(/-copy$/, '');
    if (copy !== label) {
      label = copy;
      continue;
    }
    return label;
  }
}

// a sandbox the call itself names under the run root: the product prints a bare name for it (an
// extension package named from the folder it was installed from), and the name carries the
// run's random tail
function namedSandboxes(args: readonly string[]): string[] {
  const out: string[] = [];
  for (const arg of args) {
    for (const match of arg.matchAll(/<run>\/([^/\s"\\]+)/g)) {
      const name = match[1] as string;
      if (/-[A-Za-z0-9]{6}$/.test(name)) out.push(name);
    }
  }
  return [...new Set(out)];
}

function maskNames(text: string, names: readonly string[]): { text: string; spans: number } {
  let out = text;
  let spans = 0;
  for (const name of names) {
    const run = replaceAll(out, name, '<sandbox>');
    out = run.text;
    spans += run.spans;
  }
  return { text: out, spans };
}

function entryOf(run: Run, call: Call): Entry {
  // an argument that is nothing but one of the run's pids hands a child's own number to the
  // product (the driver's move-freeze); it is the pid mask's value in an argument's position
  const names = run.side.names;
  const named = (a: string): string => {
    const masked = /^\d+$/.test(a) && run.side.pidSet.has(a) ? '<pid>' : maskText(a, run.side, MASKS);
    const namedFixture = fixtureName(masked, call.fixture);
    run.side.counts.set('sandbox-and-run-root-paths', (run.side.counts.get('sandbox-and-run-root-paths') ?? 0) + namedFixture.spans);
    return maskNames(namedFixture.text, names).text;
  };
  // the test's own process id echoed: the resolver's two refusal lines carry the pid a test handed
  // in (its worker's own, or a child it started and let exit), and move-freeze's holder argument
  // is the one argument a test fills with that child's pid. A mask sees no command, so the
  // argument's number is hidden here; every other argument, and every other number, stays compared
  const maskedArgs = call.args.map((a, i) => (call.args[0] === 'move-freeze' && i === 1 && /^\d+$/.test(a) ? maskHolderArg(run.side, a) : named(a)));
  const maskedStdin = named(latin1(call.stdin));
  const nested = nestedRunner(call);
  const streams = (bytes: string): string => {
    const masked = maskText(bytes, run.side, MASKS);
    const namedFixture = fixtureName(masked, call.fixture);
    run.side.counts.set('sandbox-and-run-root-paths', (run.side.counts.get('sandbox-and-run-root-paths') ?? 0) + namedFixture.spans);
    const namedSandbox = maskNames(namedFixture.text, names);
    run.side.counts.set('sandbox-and-run-root-paths', (run.side.counts.get('sandbox-and-run-root-paths') ?? 0) + namedSandbox.spans);
    return namedSandbox.text;
  };
  // the pairing identity is what two runs can agree on: the fixture label, the folder, the
  // command, the masked arguments, and the input, calls of one identity compared as a set. The
  // file and the case stay in the label and out of the key (vitest's place and case under in-file
  // concurrency are not stable, a shared fixture builder's call is attributed to whichever file
  // started it, and a hook's suite flips to unknown when a sibling test starts), and the log knows
  // a case only for a hook's call, never an ordinal: THE_PROOF's case-and-ordinal pairing is
  // withdrawn. Every byte still compares; two calls of one identity exchanging their answers are
  // the pairing's blind spot, named in the final report
  const identity = [fixtureKey(call.fixture), call.folder, maskText(call.cmd, run.side, MASKS), maskedArgs];
  const key = JSON.stringify([...identity, maskedStdin]);
  const fixture = fixtureKey(call.fixture) ?? '<none>';
  return {
    key,
    args: JSON.stringify(identity),
    bucket: JSON.stringify([fixture, call.folder, maskText(call.cmd, run.side, MASKS)]),
    fixture,
    label: `${call.file} :: ${call.fixture ?? '<none>'} :: ${call.cmd} ${maskedArgs.join(' ')}`,
    place: `${call.place}${call.case === null ? '' : ` ${call.case}`}`,
    overlap: call.overlap === true,
    wrapped: call.args[0] === 'run',
    term: termCall(call),
    pid: call.pid,
    channels: {
      stdin: maskedStdin,
      // the shell's 128+15 reads the same as a SIGTERM death: a case that sends TERM while a
      // batch runs accepts either, so the two terminations settle to one value and the signal
      // channel stays empty for them (the call's other signals keep their distinction)
      code: call.signal === 'SIGTERM' || (call.signal === null && call.code === 143) ? '143' : call.signal === null ? String(call.code) : `signal:${call.signal}`,
      signal: call.signal === 'SIGTERM' ? '' : call.signal ?? '',
      stdout: nested ? runnerTimings(streams(latin1(call.stdout))) : streams(latin1(call.stdout)),
      stderr: nested ? runnerTimings(streams(latin1(call.stderr))) : streams(latin1(call.stderr)),
      // the storage calls the shim recorded: the operation names in order and a batch's write
      // count, so a write landing in two parts or a read done twice reads as a difference. A
      // call outside the channel's reach is a constant no real line sequence can be
      storage: call.storage === null ? '<not covered>' : call.storage.join('\n'),
      // a call whose window a sibling call in the same sandbox moved has no stored-byte record of
      // its own, so its tree stays out of the comparison and is counted apart
      tree: call.overlap === true ? '' : delta(run, call),
    },
  };
}

const channelNames = ['code', 'signal', 'stdout', 'stderr', 'stdin', 'storage', 'tree'] as const;
type ChannelName = (typeof channelNames)[number];

// the channels a call's answer is made of, apart from the stored bytes: a call pairs with its twin
// by these, and the stored bytes are compared per fixture as a set of deltas (compare below),
// since which concurrent call a write is credited to moves between runs
const settledNames = ['code', 'signal', 'stdout', 'stderr', 'stdin', 'storage'] as const;

// the tuple is length prefixed through JSON, so a NUL inside one channel can never shift the
// boundary into the next
const settledOf = (e: Entry): string => JSON.stringify(settledNames.map((c) => e.channels[c]));

// ---------------------------------------------------------------- the settled classes
// Two nondeterministic classes the fast pair shows are settled here by name, each printing its
// count and each refusing anything outside the case that proves it. Neither hides a product
// answer: the states a case accepts are validated per side, and every byte outside them stays a
// difference.
//
// THE STORE FAULTS TERM WINDOW (tests/drivers/store-faults.test.ts, the two TERM cases): one
// batch writes workspace/x and workspace/y, a TERM is sent at nine delays, and the case accepts
// either rc 0 with the batch's answer or rc 143 with nothing, and the stored pair either the
// seeded OLD values or the batch's own NEW ones (the 4 MiB pair, or NEW plus the 3000 many keys).
// Which delay landed is the kill's instant, the timing finding THE_PROOF's what-bytes-cannot-show
// leaves to the case. The calls are recognized by the case's own payloads, never by the fixture
// alone, since docs-store-posix is shared with the native twin and store-locks; a code outside
// {0, 143}, a changed answer, a key other than the pair, or a stored byte outside OLD, NEW, or
// the big pair stays a difference.
const TERM_BIG: ReadonlyMap<string, string> = new Map([
  ['workspace/x', 'x'.repeat(4 << 20)],
  ['workspace/y', 'y'.repeat(4 << 20)],
]);
const TERM_NEW: ReadonlyMap<string, string> = new Map([
  ['workspace/x', 'new x\n'],
  ['workspace/y', 'new y\n'],
]);
const TERM_OLD: ReadonlyMap<string, string> = new Map([
  ['workspace/x', 'old x\n'],
  ['workspace/y', 'old y\n'],
]);

type TermCall = { kind: 'batch'; actions: number } | { kind: 'get'; key: string };

// the batch payload exactly as the case builds it: the 4 MiB pair, or NEW plus the 3000 many
// keys; any other payload (the read-only and umask refusals, the native NEW pair, store-locks'
// batches) reads as no TERM call
function termPayload(stdin: string): number | null {
  const lines = stdin.split('\n');
  const keys: string[] = [];
  const values: string[] = [];
  for (let i = 0; i + 2 < lines.length && lines[i] === 'action=put'; i += 3) {
    const key = lines[i + 1] as string;
    const value = lines[i + 2] as string;
    if (!key.startsWith('key=') || !value.startsWith('value_b64=')) return null;
    keys.push(key.slice(4));
    values.push(Buffer.from(value.slice(10), 'base64').toString('latin1'));
  }
  if (keys.length === 2 && keys[0] === 'workspace/x' && keys[1] === 'workspace/y' && values[0] === TERM_BIG.get('workspace/x') && values[1] === TERM_BIG.get('workspace/y')) return 2;
  if (keys.length === 3002 && keys[0] === 'workspace/x' && keys[1] === 'workspace/y' && values[0] === TERM_NEW.get('workspace/x') && values[1] === TERM_NEW.get('workspace/y')) {
    for (let i = 0; i < 3000; i++) if (keys[i + 2] !== `many/k${i}` || values[i + 2] !== `v${i}\n`) return null;
    return 3002;
  }
  return null;
}

function termCall(call: Call): TermCall | null {
  if (fixtureKey(call.fixture) !== 'docs-store-posix') return null;
  if (call.args.length === 3 && call.args[0] === 'store.get' && call.args[1] === 'docs' && (call.args[2] === 'workspace/x' || call.args[2] === 'workspace/y')) {
    return { kind: 'get', key: call.args[2] };
  }
  if (call.args.length === 2 && call.args[0] === 'store.batch' && call.args[1] === 'docs' && call.stdin !== null) {
    const actions = termPayload(latin1(call.stdin));
    if (actions !== null) return { kind: 'batch', actions };
  }
  return null;
}

// one side of a TERM call inside the case's accepted set: the batch rc 0 with its answer or 143
// with nothing, and a get answering the seeded OLD value or the big pair the first case's assert
// names. The second case's NEW values are written but never read back by a get its assertions
// cover (its get runs only after rc 143 and asserts OLD), so a NEW answer stays a difference. The
// TERM calls launch the resolver itself, so their storage list is empty; a line there is planted
function termState(e: Entry): boolean {
  const term = e.term;
  if (term === null) return false;
  if (e.channels.signal !== '' || e.channels.stderr !== '' || e.channels.storage !== '') return false;
  if (term.kind === 'batch') {
    if (e.channels.code === '143') return e.channels.stdout === '';
    return e.channels.code === '0' && e.channels.stdout === `{"namespace":"docs","actions":${term.actions}}\n`;
  }
  const accepted = [TERM_OLD.get(term.key), TERM_BIG.get(term.key)];
  return e.channels.code === '0' && accepted.includes(e.channels.stdout);
}

// a whole batch landing's stored bytes: the two rewrites to the big pair, or the two to NEW plus
// the 3000 many keys the second case's batch writes; a subset, an extra path, or a changed value
// refuses, so a partial landing or a changed key set reads red
const TERM_MANY_LANDING: ReadonlySet<string> = new Set([
  `~ docs/workspace/x.md 644 c:${sha1(TERM_NEW.get('workspace/x') as string)}`,
  `~ docs/workspace/y.md 644 c:${sha1(TERM_NEW.get('workspace/y') as string)}`,
  '+ docs/many/ dir 755',
  ...Array.from({ length: 3000 }, (_, i) => `+ docs/many/k${i}.md 644 c:${sha1(`v${i}\n`)}`),
]);
const TERM_BIG_LANDING: ReadonlySet<string> = new Set([
  `~ docs/workspace/x.md 644 c:${sha1(TERM_BIG.get('workspace/x') as string)}`,
  `~ docs/workspace/y.md 644 c:${sha1(TERM_BIG.get('workspace/y') as string)}`,
]);

function termLanding(tree: string): boolean {
  const lines = tree.split('\n').filter((line) => line !== '');
  const want = lines.length === 2 ? TERM_BIG_LANDING : lines.length === TERM_MANY_LANDING.size ? TERM_MANY_LANDING : null;
  if (want === null || new Set(lines).size !== lines.length) return false;
  return lines.every((line) => want.has(line));
}

// THE PRINTED PATH LENGTHS (tests/base/init.test.ts's init stage and tests/engine/migrate.test.ts's
// migration backup, each past the child-start limit): the refusal prints the path's own length,
// and the path carries the product's process id (init.<pid>.0; migrate-<stamp>-<pid>, its stamp
// masked whole), so a run whose product pid has fewer digits prints a number one smaller. The
// two masked lines must agree on the form, the path, and every other byte, and the printed length
// minus the pid's digit count must be the same on both sides: a planted length, a moved path, or
// any other changed byte stays a difference
const PRINTED_LENGTHS = [
  {
    name: 'init stage',
    pattern: /the init stage (.+\/init\.<pid>\.\d+) is (\d+) characters, past the child-start limit of 259/,
  },
  {
    name: 'migration backup',
    pattern: /the migration's backup (.+\/backups\/migrate-<backup-stamp>) is (\d+) characters, past the child-start limit of 259/,
  },
] as const;

function printedLength(one: Entry, two: Entry, form: (typeof PRINTED_LENGTHS)[number]): boolean {
  if (one.pid === null || two.pid === null) return false;
  const a = form.pattern.exec(one.channels.stderr);
  const b = form.pattern.exec(two.channels.stderr);
  if (a === null || b === null || a[1] !== b[1]) return false;
  const rest = (e: Entry, m: RegExpExecArray): string => e.channels.stderr.split(m[0]).join(`<${form.name}>`);
  return rest(one, a) === rest(two, b) && Number(a[2]) - String(one.pid).length === Number(b[2]) - String(two.pid).length;
}

function longPathLength(one: Entry, two: Entry): boolean {
  return PRINTED_LENGTHS.some((form) => printedLength(one, two, form));
}

// THE AUTHORING CHECK'S LIVE RUN UNDER LOAD (tests/packages/authoring.test.ts): the check installs
// the candidate in its own scratch workspace, and under the fast set's load one of the nested
// installs or uninstalls can fail with nothing on stderr; the check reports that row failed and
// the case's own expect (every row passes) aborts the rest of its flow. The file alone is 31 of
// 31 green, twice (the report's reading). The class is recognized by the row line check.rs writes
// for a nested run that failed with an empty answer, replaced by its pass on the other side, and
// the summary moved by that one row; the calls the abort left missing are the case's own later
// steps (the con skeleton and its check) and the con tree. A changed row, a child that fails with
// a line, a changed call set, or a changed skeleton byte stays a difference; a deterministic
// failure is the case's red in the suite run, never a pair exception.
const LOAD_ROWS: readonly string[] = ['live install', 'command help', 'hooks at their points', 'filter sample', 'data outside ctx _data', 'uninstall leaves no file', 'kept data on reinstall'];
const LOAD_DEFECTS: ReadonlySet<string> = new Set([
  'the install failed',
  "the uninstall check's install failed",
  'the uninstall failed',
  "the kept data check's install failed",
  'the keep uninstall failed',
  'the reinstall failed after the keep',
  'the delete uninstall failed',
]);
const LOAD_REMAINDER: readonly (readonly string[])[] = [
  ['extension', 'new', 'con', '--lang=sh'],
  ['extension', 'check', './con'],
];

interface CheckSummary {
  folder: string;
  failed: number;
  total: number;
}

function checkSummary(line: string): CheckSummary | null {
  const pass = /^extension check: (.+): pass \((\d+) checks\)$/.exec(line);
  if (pass !== null) return { folder: pass[1] as string, failed: 0, total: Number(pass[2]) };
  const fail = /^extension check: (.+): fail \((\d+) of (\d+) checks\)$/.exec(line);
  if (fail !== null) return { folder: fail[1] as string, failed: Number(fail[2]), total: Number(fail[3]) };
  return null;
}

// the row line fail_row writes when the nested run failed with no stderr and no stdout
function loadRow(line: string): string | null {
  const m = /^fail (live install|command help|hooks at their points|filter sample|data outside ctx _data|uninstall leaves no file|kept data on reinstall): (.+): $/.exec(line);
  return m !== null && LOAD_DEFECTS.has(m[2] as string) ? (m[1] as string) : null;
}

// the two answers of one check call differ only by that one row and by the summary it moves; the
// code follows the summary (0 when every row passes, 1 when one fails)
function loadAnswers(before: Entry, after: Entry): boolean {
  if (!before.fixture.startsWith('authoring-') || before.fixture !== after.fixture) return false;
  const one = before.channels.stdout.split('\n');
  const two = after.channels.stdout.split('\n');
  if (one.length !== two.length) return false;
  let row: string | null = null;
  let summary = false;
  for (let i = 0; i < one.length; i++) {
    const a = one[i] as string;
    const b = two[i] as string;
    if (a === b) continue;
    const passA = a.startsWith('pass ') ? a.slice(5) : null;
    const passB = b.startsWith('pass ') ? b.slice(5) : null;
    const failA = loadRow(a);
    const failB = loadRow(b);
    if (row === null && passA !== null && LOAD_ROWS.includes(passA) && failB === passA) {
      row = passA;
      continue;
    }
    if (row === null && passB !== null && LOAD_ROWS.includes(passB) && failA === passB) {
      row = passB;
      continue;
    }
    const sumA = checkSummary(a);
    const sumB = checkSummary(b);
    if (!summary && sumA !== null && sumB !== null && sumA.folder === sumB.folder && sumA.total === sumB.total && Math.abs(sumA.failed - sumB.failed) === 1) {
      const failedLines = (text: string): number => text.split('\n').filter((line) => line.startsWith('fail ')).length;
      const codeOk = (e: Entry, s: CheckSummary, text: string): boolean => (s.failed === 0 ? e.channels.code === '0' : e.channels.code === '1') && s.failed === failedLines(text);
      if (!codeOk(before, sumA, before.channels.stdout) || !codeOk(after, sumB, after.channels.stdout)) return false;
      summary = true;
      continue;
    }
    return false;
  }
  return row !== null && summary;
}

// the case's own later calls, the ones its aborted expect never reached
function isLoadRemainder(e: Entry): boolean {
  const argv = entryArgv(e);
  return argv !== null && LOAD_REMAINDER.some((want) => want.length === argv.length && want.every((a, i) => a === argv[i]));
}

function entryArgv(e: Entry): string[] | null {
  try {
    const parts = JSON.parse(e.args) as unknown[];
    const argv = parts[3];
    return Array.isArray(argv) && argv.every((a) => typeof a === 'string') ? (argv as string[]) : null;
  } catch {
    return null;
  }
}

// the con skeleton the aborted case never created: the 13 lines of its make, paths and modes
// compared, the content hashes the absent side cannot carry left to the case's own output and the
// suite's skeleton cases
const CON_LINES: ReadonlySet<string> = new Set([
  'work/con/ dir 755',
  'work/con/.contexture/ dir 755',
  'work/con/.contexture/extensions/ dir 755',
  'work/con/.contexture/extensions/modules/ dir 755',
  'work/con/.contexture/extensions/modules/con/ dir 755',
  'work/con/.contexture/extensions/modules/con/data 644',
  'work/con/.contexture/extensions/modules/con/help/ dir 755',
  'work/con/.contexture/extensions/modules/con/help/hello 644',
  'work/con/.contexture/extensions/modules/con/laws 644',
  'work/con/.contexture/extensions/modules/con/module 644',
  'work/con/.contexture/extensions/modules/con/scripts/ dir 755',
  'work/con/.contexture/extensions/modules/con/scripts/hello 755',
  'work/con/manifest 644',
]);

function conDelta(tree: string): boolean {
  const lines = tree.split('\n').filter((line) => line !== '');
  if (lines.length !== CON_LINES.size || new Set(lines).size !== lines.length) return false;
  return lines.every((line) => {
    const dir = /^\+ (.+\/) dir 755$/.exec(line);
    if (dir !== null) return CON_LINES.has(`${dir[1] as string} dir 755`);
    const file = /^\+ (.+) ([0-7]{3}) c:[0-9a-f]{40}$/.exec(line);
    return file !== null && CON_LINES.has(`${file[1] as string} ${file[2] as string}`);
  });
}

// ---------------------------------------------------------------- the ideas race
// THE IDEAS THREE-MOVE AND FOUR-WRITER RACE (tests/engine/ideas.test.ts, the writers serialize
// case): four concurrent adds of one id (--what=writer 1 to 4) and, for each raced id, three
// concurrent moves (pick --by=demo, drop --reason=r, pick --by=other). Exactly one of each group
// lands; every loser refuses with the module's own line naming the status the winner left, so
// which call won, and which record the fixture holds, is the run's order. The rule is keyed on
// the case's own arguments, never on the fixture alone: the exact adds ('same', writers 1 to 4)
// and the exact moves ('raced-N', the two --by values and --reason=r) in ideas-posix, so a
// different case with similar arguments is untouched. Each side is validated inside the case's
// accepted set before a difference is settled: the winner's one success, every loser's exact
// refusal with the winner's status, and the stored record one of the case's own outcomes. A
// swapped winner reads clean; a changed answer, a changed argument set, a changed number of
// writers, or a changed stored byte reads red.
type IdeasKind = 'adds' | 'moves';

interface IdeasCall {
  id: string;
  kind: IdeasKind;
  role: string;
}

const IDEAS_RAISED = "ideas add: error: key 'same' already exists in namespace 'ideas' (ERR_ENTITY_EXISTS)\n";
const IDEAS_EXPECTED = 'same\n';

function ideasCall(e: Entry): IdeasCall | null {
  if (e.fixture !== 'ideas-posix') return null;
  const argv = entryArgv(e);
  if (argv === null || argv.length !== 4 || argv[0] !== 'ideas') return null;
  const id = argv[2] as string;
  const last = argv[3] as string;
  if (argv[1] === 'add' && id === 'same') {
    const writer = /^--what=writer ([1-4])$/.exec(last);
    return writer === null ? null : { id: 'same', kind: 'adds', role: writer[1] as string };
  }
  if (!/^raced-[1-9]\d*$/.test(id)) return null;
  if (argv[1] === 'pick' && (last === '--by=demo' || last === '--by=other')) return { id, kind: 'moves', role: `pick-${last.slice('--by='.length)}` };
  if (argv[1] === 'drop' && last === '--reason=r') return { id, kind: 'moves', role: 'drop-r' };
  return null;
}

const ideasMoveLine = (verb: 'pick' | 'drop', id: string, status: 'PICKED' | 'DROPPED'): string =>
  `ideas ${verb}: error: idea '${id}' is ${status}; ${verb} moves only from OPEN (ERR_INVALID_TRANSITION)\n`;

function ideasWinner(e: Entry): boolean {
  return e.channels.signal === '' && e.channels.code === '0' && e.channels.stderr === '';
}

// the storage calls one race call may make, as the module's own code shapes them: an add is one
// create (one store.cond); a move is one raw read, then zero or more (store.get, store.cond)
// rounds, then a last raw read only when the round refused with a conflict and the module read the
// status again. The winner ends on its write (store.cond) and a loser ends on its read
// (store.get), so a write landing in two parts, a read done twice, or an extra line planted on a
// race call leaves this shape and the rule refuses to settle it
function ideasStorageOk(call: IdeasCall, e: Entry): boolean {
  const lines = e.channels.storage.split('\n').filter((line) => line !== '');
  if (call.kind === 'adds') return lines.length === 1 && lines[0] === 'store.cond';
  if (lines.length === 0 || lines[0] !== 'store.get') return false;
  let i = 1;
  while (i + 1 < lines.length && lines[i] === 'store.get' && lines[i + 1] === 'store.cond') i += 2;
  if (i < lines.length) {
    if (lines.length !== i + 1 || lines[i] !== 'store.get') return false;
    i = lines.length;
  }
  const ends = lines[lines.length - 1] as string;
  return ideasWinner(e) ? ends === 'store.cond' : ends === 'store.get';
}

// one side's race groups, by id and kind, validated against the case's accepted set: the adds
// group holds writers 1 to 4 exactly once with one success printing 'same' and three EXISTS
// refusals, and each moves group holds the three roles exactly once with one success printing the
// id and two refusals naming the status the winner left. The stored byte is the tree rule's.
function ideasRaceOk(list: Entry[]): boolean {
  const groups = new Map<string, Map<string, Entry>>();
  for (const entry of list) {
    const call = ideasCall(entry);
    if (call === null) continue;
    // the storage calls are part of the case's accepted set: a race call outside the shape the
    // module's code makes refuses the whole side, so the rule settles no difference for it
    if (!ideasStorageOk(call, entry)) return false;
    const group = groups.get(call.id) ?? new Map<string, Entry>();
    if (group.has(call.role)) return false;
    group.set(call.role, entry);
    groups.set(call.id, group);
  }
  for (const [id, group] of groups) {
    if (id === 'same') {
      if (group.size !== 4 || !['1', '2', '3', '4'].every((w) => group.has(w))) return false;
      const wins = [...group.values()].filter((e) => ideasWinner(e) && e.channels.stdout === IDEAS_EXPECTED);
      if (wins.length !== 1) return false;
      for (const e of group.values()) {
        if (e === wins[0]) continue;
        if (e.channels.code !== '1' || e.channels.stdout !== '' || e.channels.stderr !== IDEAS_RAISED || e.channels.signal !== '') return false;
      }
      continue;
    }
    if (!/^raced-[1-9]\d*$/.test(id) || group.size !== 3 || !['pick-demo', 'pick-other', 'drop-r'].every((r) => group.has(r))) return false;
    const wins = [...group.values()].filter((e) => ideasWinner(e) && e.channels.stdout === `${id}\n`);
    if (wins.length !== 1) return false;
    const winnerRole = [...group.entries()].find(([, e]) => e === wins[0])?.[0] ?? '';
    const status = winnerRole === 'drop-r' ? 'DROPPED' : 'PICKED';
    for (const [role, e] of group) {
      if (e === wins[0]) continue;
      const verb = role === 'drop-r' ? 'drop' : 'pick';
      if (e.channels.code !== '1' || e.channels.stdout !== '' || e.channels.stderr !== ideasMoveLine(verb, id, status) || e.channels.signal !== '') return false;
    }
  }
  return groups.has('same') && [...groups.keys()].some((id) => id !== 'same');
}

// the stored record of a raced idea, one of the case's own outcomes for that id: the four writers'
// OPEN records and the later pick's PICKED record for 'same', and the three move outcomes for a
// raced id. The content masks are the comparison's, applied quietly so the printed counts stay
// the difference's own; any other byte reads as a tree difference.
function ideasHashes(id: string, side: Side): Set<string> {
  const out = new Set<string>();
  const add = (raw: string): void => {
    out.add(`c:${sha1(maskQuiet(raw, side, CONTENT_MASKS))}`);
  };
  if (id === 'same') {
    for (let n = 1; n <= 4; n += 1) {
      add(`what ::\n  writer ${n}\nstatus: "OPEN"\ndumped: "${side.today}"\n`);
      add(`what ::\n  writer ${n}\nstatus: "PICKED"\ndumped: "${side.today}"\npicked_by: "demo"\n`);
    }
    return out;
  }
  add(`what ::\n  r\nstatus: "PICKED"\ndumped: "${side.today}"\npicked_by: "demo"\n`);
  add(`what ::\n  r\nstatus: "PICKED"\ndumped: "${side.today}"\npicked_by: "other"\n`);
  add(`what ::\n  r\nstatus: "DROPPED"\ndumped: "${side.today}"\nreason: "r"\n`);
  return out;
}

function ideasTreeLine(line: string, side: Side): boolean {
  // the first raced write of the fixture creates the container's folder; which call's window
  // carries the creation moves between runs, and the folder holds no bytes of its own
  if (line === '+ .contexture/ideas/ dir 755') return true;
  const at = /^[+~] \.contexture\/ideas\/([a-z0-9-]+) 644 (c:[0-9a-f]{40})$/.exec(line);
  if (at === null) return false;
  const id = at[1] as string;
  if (id !== 'same' && !/^raced-[1-9]\d*$/.test(id)) return false;
  return ideasHashes(id, side).has(at[2] as string);
}

// a stored-byte difference the race owns: every line present on one side and not the other is a
// rewrite or creation of a raced idea whose content is one of the case's accepted records. Any
// other line, and any other byte under the same path, stays a difference.
function ideasTreeSettled(fixture: string, one: Entry | null, two: Entry | null, oneSide: Side, twoSide: Side): boolean {
  if (fixture !== 'ideas-posix') return false;
  const lines = (e: Entry | null): string[] => (e === null ? [] : e.channels.tree.split('\n').filter((line) => line !== ''));
  const left = lines(one);
  const right = lines(two);
  const onlyLeft = left.filter((line) => !right.includes(line));
  const onlyRight = right.filter((line) => !left.includes(line));
  if (onlyLeft.length === 0 && onlyRight.length === 0) return false;
  return onlyLeft.every((line) => ideasTreeLine(line, oneSide)) && onlyRight.every((line) => ideasTreeLine(line, twoSide));
}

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

// An `exact:` storage cell's text with \n and \\ decoded to the sequence it names; any other
// backslash stays as written.
function decodeStorageSequence(text: string): string {
  let out = '';
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i] as string;
    if (ch === '\\' && i + 1 < text.length) {
      const next = text[i + 1] as string;
      if (next === 'n') {
        out += '\n';
        i += 1;
        continue;
      }
      if (next === '\\') {
        out += '\\';
        i += 1;
        continue;
      }
    }
    out += ch;
  }
  return out;
}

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

// two answers holding the same lines in another order: the wrapped command's stdout is the
// child's, and a case that reads it as a set does not promise the order
const sameLines = (a: string, b: string): boolean => a === b || a.split('\n').sort().join('\n') === b.split('\n').sort().join('\n');

interface Difference {
  kind: 'missing' | 'extra' | 'differ';
  label: string;
  channel: ChannelName | null;
  before: Entry | null;
  after: Entry | null;
  offset: number;
}

let races = 0;
// the input permutation's own count: differences inside an argument set whose calls differ only by
// their input, paired as one race class apart from the bucket multiset's
let inputRaces = 0;
// the two settled classes' counts: the store faults TERM window and the authoring check's live
// install under load
let termWindow = 0;
let loadFlake = 0;
// a printed path's length line: its number moves with the product pid's digit count
let printedLengths = 0;
// the ideas race's counts: its call differences (a swapped winner) and its stored-byte deltas
let ideasRaceCalls = 0;
let ideasRaceTrees = 0;

const differingSettled = (one: Entry, two: Entry): ChannelName[] => settledNames.filter((c) => one.channels[c] !== two.channels[c]);

function compare(before: Run, after: Run): Difference[] {
  const build = (run: Run): Entry[] => {
    const out: Entry[] = [];
    for (const call of run.calls) {
      if (call.timedOut) continue;
      out.push(entryOf(run, call));
    }
    return out;
  };
  const leftEntries = build(before);
  const rightEntries = build(after);
  // the ideas race's two sides, validated once each: a pending difference of one of the case's
  // calls is the race's only if both sides' groups are inside the case's accepted set
  const leftIdeas = ideasRaceOk(leftEntries);
  const rightIdeas = ideasRaceOk(rightEntries);
  // the fixtures whose batch payloads are the store faults TERM case's own: only there can a
  // stored-byte delta be that case's landing
  const termFixtures = new Set<string>();
  for (const entry of [...leftEntries, ...rightEntries]) if (entry.term !== null && entry.term.kind === 'batch') termFixtures.add(entry.fixture);
  const index = (list: Entry[]): Map<string, Entry[]> => {
    const map = new Map<string, Entry[]>();
    for (const entry of list) {
      const group = map.get(entry.key);
      if (group === undefined) map.set(entry.key, [entry]);
      else group.push(entry);
    }
    return map;
  };
  const left = index(leftEntries);
  const right = index(rightEntries);
  const keys = [...new Set([...left.keys(), ...right.keys()])].sort();
  const differences: Difference[] = [];
  const missing: Entry[] = [];
  const extra: Entry[] = [];
  const changedDiffs: { bucket: string; diff: Difference }[] = [];
  // a call whose twin overlapped (a sibling moved the sandbox inside its window) recorded no
  // stored bytes on that side; the surviving side's tree has nothing to compare against and
  // leaves the fixture's bag too
  const uncomparable = new Set<Entry>();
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
    const unmatchedLeft: Entry[] = [];
    for (const one of leftEntries) {
      const pool = pools.get(settledOf(one));
      if (pool !== undefined && pool.length > 0) {
        const two = pool.shift() as Entry;
        if (one.overlap !== two.overlap) uncomparable.add(one.overlap ? two : one);
      } else unmatchedLeft.push(one);
    }
    const unmatchedRight: Entry[] = [];
    for (const pool of pools.values()) unmatchedRight.push(...pool);
    // a call whose settled answer changed pairs with its closest counterpart on the other side,
    // and reports every channel that changed, so a second changed channel or a changed stored
    // file is never hidden behind the first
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
        missing.push(one);
        continue;
      }
      claimed.add(best);
      for (const channel of differingSettled(one, best)) {
        // the wrapped command's own line order: the run verb hands the child's stdout through
        // and its case reads a set (run-capture's find prints two files), so a permutation of the
        // same lines is the child's order, not a product answer. A changed line, an added line,
        // or the same swap on any other verb stays a difference
        if (one.wrapped && (channel === 'stdout' || channel === 'stderr') && sameLines(one.channels[channel], best.channels[channel])) {
          races += 1;
          continue;
        }
        changedDiffs.push({ bucket: one.bucket, diff: { kind: 'differ', label: one.label, channel, before: one, after: best, offset: firstDifference(one.channels[channel], best.channels[channel]) } });
      }
    }
    for (const two of unmatchedRight) if (!claimed.has(two)) extra.push(two);
  }
  // a bucket whose answers are the same multiset but not the same per call is a race a case
  // accepts (four writers, one wins): the outcome of the calls is order-free, so their channel
  // differences and their stored bytes belong to the case's assertions, not to the comparison
  const multisetOf = (list: Entry[]): Map<string, number> => {
    const map = new Map<string, number>();
    for (const entry of list) {
      const tuple = settledOf(entry);
      map.set(tuple, (map.get(tuple) ?? 0) + 1);
    }
    return map;
  };
  const bucketOf = (list: Entry[]): Map<string, Entry[]> => {
    const map = new Map<string, Entry[]>();
    for (const entry of list) {
      const group = map.get(entry.bucket);
      if (group === undefined) map.set(entry.bucket, [entry]);
      else group.push(entry);
    }
    return map;
  };
  const leftBuckets = bucketOf(leftEntries);
  const rightBuckets = bucketOf(rightEntries);
  // a bucket whose answers are the same multiset but not the same per call is a race a case
  // accepts (four writers, one wins): the outcome of the calls is order-free, so their channel
  // differences and their stored bytes belong to the case's assertions, not to the comparison.
  // The check covers a bucket with a changed answer and one with a missing/extra pair alike
  const raced = new Set<string>();
  const sameMultiset = (bucket: string): boolean => {
    const one = multisetOf(leftBuckets.get(bucket) ?? []);
    const two = multisetOf(rightBuckets.get(bucket) ?? []);
    return JSON.stringify([...one.entries()].sort()) === JSON.stringify([...two.entries()].sort());
  };
  const differenceBuckets = new Set<string>([...changedDiffs.map((d) => d.bucket), ...missing.map((e) => e.bucket), ...extra.map((e) => e.bucket)]);
  for (const bucket of differenceBuckets) {
    if (!sameMultiset(bucket)) continue;
    raced.add(bucket);
    // the TERM calls are the term rule's to settle or refuse, so a raced bucket counts and keeps
    // out only the other calls; a TERM call's own difference still reaches that rule
    const notTerm = (e: Entry): boolean => e.term === null;
    races += changedDiffs.filter((d) => d.bucket === bucket && notTerm((d.diff.before ?? d.diff.after) as Entry)).length
      + missing.filter((e) => e.bucket === bucket && notTerm(e)).length
      + extra.filter((e) => e.bucket === bucket && notTerm(e)).length;
  }
  // the differences a bucket race did not settle, held until the input permutation below has read
  // its own class
  const pending: { one: Entry; diff: Difference }[] = [];
  for (const { bucket, diff } of changedDiffs) {
    const entry = (diff.before ?? diff.after) as Entry;
    if (raced.has(bucket) && entry.term === null) continue;
    pending.push({ one: entry, diff });
  }
  // a call missing on one side and an extra on the other in one fixture under one command with
  // the same answer is a race a case accepts (which concurrent writer won); the arguments and the
  // stored bytes belong to the case's assertions, so the pair cancels. The count prints apart
  const byBucket = (list: Entry[]): Map<string, Entry[]> => {
    const map = new Map<string, Entry[]>();
    for (const entry of list) {
      const group = map.get(entry.bucket);
      if (group === undefined) map.set(entry.bucket, [entry]);
      else group.push(entry);
    }
    return map;
  };
  const extraBuckets = byBucket(extra.filter((two) => !raced.has(two.bucket) || two.term !== null));
  const raceLeft = missing.filter((one) => {
    if (raced.has(one.bucket) && one.term === null) return false;
    const pool = extraBuckets.get(one.bucket);
    if (pool === undefined) return true;
    // a TERM call never pairs across an argument set: the case's gets and its batch are one key
    // set, so a missing get x or batch payload against an extra get z is a changed key set, not
    // the concurrent-writer race this pairing reads
    const at = one.term !== null ? -1 : pool.findIndex((two) => two.term === null && settledOf(two) === settledOf(one));
    if (at < 0) return true;
    pool.splice(at, 1);
    races += 1;
    return false;
  });
  const raceRight = [...extraBuckets.values()].flat();
  for (const one of raceLeft) pending.push({ one, diff: { kind: 'missing', label: one.label, channel: null, before: one, after: null, offset: 0 } });
  for (const two of raceRight) pending.push({ one: two, diff: { kind: 'extra', label: two.label, channel: null, before: null, after: two, offset: 0 } });
  // the input permutation: one argument set under one command whose calls differ only by their
  // input, the union of their answers the same multiset on both sides, is the concurrent writer
  // pair a case accepts (tests/engine/data-doorway-native.test.ts, data-cond-race-posix: two
  // conditioned writers of one key, exactly one lands, so which input won is the run's order and
  // never a product difference). The pairing identity carries the input, so the exact pairing and
  // the bucket multiset above cannot recover the swap; this rule pairs the inputs one to one and
  // the answers as a multiset. A changed answer, a changed input set, or a changed number of
  // writers breaks one of the two multisets and reads red; the stored bytes stay compared
  const byArgs = (list: Entry[]): Map<string, Entry[]> => {
    const map = new Map<string, Entry[]>();
    for (const entry of list) {
      const group = map.get(entry.args);
      if (group === undefined) map.set(entry.args, [entry]);
      else group.push(entry);
    }
    return map;
  };
  const leftArgs = byArgs(leftEntries);
  const rightArgs = byArgs(rightEntries);
  const multiset = (list: Entry[], value: (e: Entry) => string): string => JSON.stringify(list.map(value).sort());
  // the answers the permutation pairs as one multiset: the storage calls ride in it, so a
  // storage difference between two calls of one argument set is never settled by the pairing
  const answerOf = (e: Entry): string => JSON.stringify([e.channels.code, e.channels.signal, e.channels.stdout, e.channels.stderr, e.channels.storage]);
  const permuted = new Set<string>();
  for (const args of new Set(pending.map((p) => p.one.args))) {
    if (args === '') continue;
    const one = leftArgs.get(args) ?? [];
    const two = rightArgs.get(args) ?? [];
    if (one.length === 0 || two.length === 0) continue;
    if (multiset(one, (e) => e.channels.stdin) !== multiset(two, (e) => e.channels.stdin)) continue;
    if (multiset(one, answerOf) !== multiset(two, answerOf)) continue;
    permuted.add(args);
    inputRaces += pending.filter((p) => p.one.args === args).length;
  }
  // the two settled classes, read after the permutation's own: the authoring check's live install
  // failing under load is recognized by the one row line it moves, and every call the aborted case
  // never reached is that case's own remainder; the store faults TERM window is a call whose two
  // sides are both inside the case's accepted set (the kill's instant). A missing or extra TERM
  // call is not the kill's: the case runs its nine delays on both sides
  const loadTriggers = new Map<string, string>();
  for (const { diff } of pending) {
    if (diff.kind !== 'differ' || diff.channel !== 'stdout' || diff.before === null || diff.after === null) continue;
    if (!loadAnswers(diff.before, diff.after)) continue;
    loadTriggers.set(diff.before.fixture, diff.before.args);
  }
  for (const { one, diff } of pending) {
    if (permuted.has(one.args)) continue;
    // a printed path's length moves with the product pid's digit count: the rule's own form,
    // path, and remainder must agree, and the length minus the pid's digits must be equal
    if (diff.kind === 'differ' && diff.channel === 'stderr' && diff.before !== null && diff.after !== null && longPathLength(diff.before, diff.after)) {
      printedLengths += 1;
      continue;
    }
    if (diff.kind === 'differ' && diff.before !== null && diff.after !== null && diff.before.term !== null && diff.before.term.kind === diff.after.term?.kind && termState(diff.before) && termState(diff.after)) {
      termWindow += 1;
      continue;
    }
    // the ideas race: a call of the case whose two sides' whole race groups validate; a missing
    // or extra race call stays a difference, since the case makes all of them on both sides
    if (diff.kind === 'differ' && diff.before !== null && diff.after !== null && leftIdeas && rightIdeas) {
      const one = ideasCall(diff.before);
      const two = ideasCall(diff.after);
      if (one !== null && two !== null && one.id === two.id && one.role === two.role) {
        ideasRaceCalls += 1;
        continue;
      }
    }
    const trigger = loadTriggers.get(one.fixture);
    if (trigger !== undefined && (diff.kind !== 'differ' ? one.args === trigger || isLoadRemainder(one) : one.args === trigger)) {
      loadFlake += 1;
      continue;
    }
    differences.push(diff);
  }
  // the stored bytes compare per fixture as a set of deltas, never per call: two concurrent calls
  // of one sandbox can attribute the same write to either, a shared fixture builder can create
  // its files under whichever case first needs them, and an idempotent rewrite of the same bytes
  // is not a difference. The set still compares every stored byte; it compares neither which call
  // wrote one nor how many times the same bytes were written, which the case's assertions carry
  const treesOf = (list: Entry[]): Map<string, Map<string, string>> => {
    const map = new Map<string, Map<string, string>>();
    for (const entry of list) {
      if (entry.channels.tree === '' || (raced.has(entry.bucket) && entry.term === null) || uncomparable.has(entry)) continue;
      let group = map.get(entry.fixture);
      if (group === undefined) {
        group = new Map();
        map.set(entry.fixture, group);
      }
      if (!group.has(entry.channels.tree)) group.set(entry.channels.tree, entry.label);
    }
    return map;
  };
  const leftTrees = treesOf(leftEntries);
  const rightTrees = treesOf(rightEntries);
  const fixtures = [...new Set([...leftTrees.keys(), ...rightTrees.keys()])].sort();
  const treeEntry = (fixture: string, label: string, tree: string): Entry => ({ key: fixture, args: '', bucket: fixture, fixture, label, place: '', overlap: false, wrapped: false, term: null, pid: null, channels: { stdin: '', code: '', signal: '', stdout: '', stderr: '', storage: '', tree } });
  // a stored-byte difference the two settled classes own: the TERM case's batch landing on one
  // side of a kill, and the con skeleton an aborted authoring case never made; every present side
  // must be the accepted shape, so a partial landing, a changed key set, or a changed skeleton
  // stays a difference
  const settledTree = (fixture: string, one: Entry | null, two: Entry | null): boolean => {
    const present = [one, two].filter((e): e is Entry => e !== null);
    if (termFixtures.has(fixture) && present.every((e) => termLanding(e.channels.tree))) {
      termWindow += 1;
      return true;
    }
    if (loadTriggers.has(fixture) && present.every((e) => conDelta(e.channels.tree))) {
      loadFlake += 1;
      return true;
    }
    if (ideasTreeSettled(fixture, one, two, before.side, after.side)) {
      ideasRaceTrees += 1;
      return true;
    }
    return false;
  };
  for (const fixture of fixtures) {
    const one = leftTrees.get(fixture) ?? new Map<string, string>();
    const two = rightTrees.get(fixture) ?? new Map<string, string>();
    const onlyLeft = [...one].filter(([tree]) => !two.has(tree));
    const onlyRight = [...two].filter(([tree]) => !one.has(tree));
    // a stored byte that changed is one difference: the leftover on the other side whose first
    // differing byte comes earliest is taken as its twin, so a single planted stored byte reads as
    // one tree difference. The pairing is by earliest divergence, not by distance: the counts are
    // unaffected, but a printed pair can join two unrelated deltas, as the final report's
    // instrument note says
    const claimed = new Set<string>();
    for (const [tree, label] of onlyLeft) {
      let best: string | null = null;
      let bestScore = Number.POSITIVE_INFINITY;
      for (const [twin] of onlyRight) {
        if (claimed.has(twin)) continue;
        const score = firstDifference(tree, twin);
        if (score < bestScore) {
          bestScore = score;
          best = twin;
        }
      }
      if (best === null) {
        const before = treeEntry(fixture, label, tree);
        if (!settledTree(fixture, before, null)) differences.push({ kind: 'missing', label, channel: 'tree', before, after: null, offset: 0 });
        continue;
      }
      claimed.add(best);
      {
        const before = treeEntry(fixture, label, tree);
        const after = treeEntry(fixture, label, best);
        if (!settledTree(fixture, before, after)) differences.push({ kind: 'differ', label, channel: 'tree', before, after, offset: firstDifference(tree, best) });
      }
    }
    for (const [tree, label] of onlyRight) {
      if (claimed.has(tree)) continue;
      const after = treeEntry(fixture, label, tree);
      if (!settledTree(fixture, null, after)) differences.push({ kind: 'extra', label, channel: 'tree', before: null, after, offset: 0 });
    }
  }
  return differences;
}

// ---------------------------------------------------------------- main
const args = process.argv.slice(2);
const paths = args.filter((a) => !a.startsWith('--'));
const listFlag = args.find((a) => a.startsWith('--list='));
const tasksFlag = args.find((a) => a.startsWith('--tasks='));
if (paths.length !== 2) {
  process.stderr.write('usage: bun tests/support/compare-calls.ts <before-dir> <after-dir> [--list=<file>] [--tasks=<slug>,...]\n');
  process.exit(2);
}
const listPath = listFlag === undefined ? DEFAULT_LIST : listFlag.slice('--list='.length);
// the tasks a gate reads, by the list's task cell; omitted, every row, as the unit's end reads all
const tasks = tasksFlag === undefined ? null : new Set(tasksFlag.slice('--tasks='.length).split(',').map((s) => s.trim()).filter((s) => s !== ''));
if (tasks !== null && tasks.size === 0) {
  process.stderr.write('compare-calls: --tasks names no task; name a task slug or omit the flag to read every row\n');
  process.exit(2);
}
const before = readRun(paths[0] as string);
const after = readRun(paths[1] as string);
// THE_PROOF's one value for both runs: two folders under different TZ values mask different
// dates and can read clean over a real difference
if (before.side.tz !== after.side.tz) {
  process.stderr.write(`compare-calls: the two runs read different time zones (${before.side.tz || '<none>'} and ${after.side.tz || '<none>'}); run both under one TZ\n`);
  process.exit(2);
}
const describeRun = (name: string, run: Run): string => {
  const timedOut = run.calls.filter((c) => c.timedOut).length;
  const overlapped = run.calls.filter((c) => c.overlap === true).length;
  return `${name}: ${run.workers} worker files, ${run.calls.length} calls (${timedOut} timed out, ${overlapped} with a tree left out, ${run.unreadable.length} unreadable lines), run roots ${run.side.roots.join(', ')}, today ${run.side.today}, tz ${run.side.tz || '<none>'}, ${run.side.pids.length} pids`;
};

process.stdout.write(`compare-calls: ${before.dir} -> ${after.dir}\n`);
process.stdout.write(`${describeRun('before', before)}\n`);
process.stdout.write(`${describeRun('after', after)}\n`);
// the pair's two products, printed before anything is read: each side's binary, its hash, and
// the commit it was built at. One suite runs two products, so a normal pair reads one commit
// and two builds; a pair naming two commits while showing one binary hash ran one build against
// itself, which is the substitution the amended proof's header exists to stop
const product = (name: string, run: Run): string => `${name} binary: ${run.side.binary} sha256 ${run.side.binarySha256} commit ${run.side.commit}`;
process.stdout.write(`${product('before', before)}\n`);
process.stdout.write(`${product('after', after)}\n`);
const pairHashes = new Set([before.side.binarySha256, after.side.binarySha256]);
const pairCommits = new Set([before.side.commit, after.side.commit]);
if (pairCommits.size === 2 && pairHashes.size === 1) {
  const one = [...pairHashes][0] as string;
  process.stderr.write(`compare-calls: the two runs name two commits (${[...pairCommits].join(', ')}) and one binary hash (${one}); that pair runs one build, and two commits need two products\n`);
  process.exit(2);
}
const differences = compare(before, after);

const allMasks: readonly Mask[] = [...MASKS, ...PATH_MASKS, ...RACE_MASKS];
process.stdout.write(`masks: ${allMasks.length}, each with the spans it hid (a path mask reads tree paths only, the race mask its fixture's rewrites)\n`);
for (const mask of allMasks) {
  process.stdout.write(`  ${mask.name}: before ${before.side.counts.get(mask.name) ?? 0}, after ${after.side.counts.get(mask.name) ?? 0}\n`);
}
const payloadCount = (run: Run): number => run.side.counts.get('the-placed-payload-binary') ?? 0;
process.stdout.write(`payload: ${payloadCount(before)} and ${payloadCount(after)} content lines of the placed payload binary masked (the binary's path and mode still compare; its bytes are the build's)\n`);

const allRows = readList(listPath);
// a task's gate reads its own task's rows; the unit's end reads all. A row outside the read set
// claims nothing and cannot read stale, and a row is never cleared when its task closes
const rows = tasks === null ? allRows : allRows.filter((row) => tasks.has(row.task));
process.stdout.write(`list: reading ${rows.length} of ${allRows.length} rows${tasks === null ? ' (every task)' : ` (tasks: ${[...tasks].join(', ')})`}\n`);
const used = new Map<Row, number>();
const unexplained: Difference[] = [];
let claimedDifferences = 0;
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
    if (channel === 'storage' && row.expected.startsWith('exact:')) return value === decodeStorageSequence(row.expected.slice('exact:'.length));
    return value.includes(row.expected);
  });
  // a difference may satisfy more than one row: the unit's end reads every task's rows and a
  // cumulative answer (the stage listing) carries an earlier task's line and a later task's. Each
  // matching row claims it and reads used; no matching row leaves it unexplained
  if (matched.length > 0) {
    claimedDifferences += 1;
    for (const row of matched) used.set(row, (used.get(row) ?? 0) + 1);
  } else {
    unexplained.push(difference);
  }
}

process.stdout.write(`pairs: ${differences.length} difference${differences.length === 1 ? '' : 's'} over ${new Set(before.calls.map((c) => c.file)).size} files\n`);
process.stdout.write(`races: ${races} call differences paired by fixture and command (their answers are a permutation or a wrapped command's line order; their arguments and stored bytes are the case's)\n`);
if (inputRaces > 0) process.stdout.write(`input races: ${inputRaces} call differences with one argument set whose calls differ only by their input (the inputs pair one to one and the answers as one multiset: the data-cond-race-posix case's two conditioned writers, exactly one lands, so which input won is the run's order; a changed answer or input set reads red)\n`);
if (termWindow > 0) process.stdout.write(`term window: ${termWindow} difference${termWindow === 1 ? '' : 's'} inside the store faults TERM case's accepted set (the batch rc 0 with its answer or 143 with nothing, the old keys or the batch's own: the kill's instant is the case's proof; a changed code, key, answer, or stored byte stays a difference)\n`);
if (printedLengths > 0) process.stdout.write(`printed lengths: ${printedLengths} difference${printedLengths === 1 ? '' : 's'} inside a printed path's length line (the init stage's or the migration backup's path carries the product's pid, whose digit count moves the printed length; the line's masked path and every other byte still compare, and the length minus the pid's digits must be equal)\n`);
if (loadFlake > 0) process.stdout.write(`live-check load flake: ${loadFlake} difference${loadFlake === 1 ? '' : 's'} from the authoring check's nested install failing under load (the file alone 31 of 31 green twice; a changed failure line, call set, or skeleton stays a difference)\n`);
if (ideasRaceCalls > 0 || ideasRaceTrees > 0) process.stdout.write(`ideas race: ${ideasRaceCalls} call difference${ideasRaceCalls === 1 ? '' : 's'} and ${ideasRaceTrees} stored-byte delta${ideasRaceTrees === 1 ? '' : 's'} inside the ideas writers case (four concurrent adds and the three concurrent moves of an idea; each side is validated as one success and the losers' exact refusals naming the winner's status, and the record as one of the case's own outcomes; a swapped winner reads clean, a changed answer, argument set, or stored byte reads red)\n`);
if (claimedDifferences > 0) {
  process.stdout.write(`on list: ${claimedDifferences}\n`);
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

const verdict = unexplained.length > 0 ? 'different' : stale.length > 0 ? 'stale rows' : claimedDifferences > 0 ? 'on list' : 'clean';
process.stdout.write(`\n${verdict}: ${differences.length - unexplained.length} claimed, ${unexplained.length} unexplained, ${stale.length} stale rows, list ${relative(process.cwd(), listPath) || listPath}\n`);
process.exit(unexplained.length === 0 && stale.length === 0 ? 0 : 1);
