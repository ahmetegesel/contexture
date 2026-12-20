import { join, relative } from 'node:path';
import { codeLines } from './rust-lines';
import { walk } from './walk';

// The driver-nature source census: the file driver's source (the posix driver and the suite's
// fixture driver copy) holds none of the four rules above the driver. It reads plain files only,
// never starting a product process. A code line is scanned after comments and string and char
// literal contents are blanked for the rule symbol list, while the method-arm and sentence and
// refusal-text rules read the line with its strings kept and its comments blanked. The only
// allowed sites are the named Q3 leftovers/sweep classifier and plain-fact health present
// exception, matched by exact relative path, symbol, and the symbol's occurrence number in the
// file; any other site reads red and an allowed site no code line takes reads dead.

export const SRC = 'base/crates/storage/src/posix';
export const FIXTURE = 'tests/fixtures/storage-fixture/rust/src/driver';
export const ROOTS = [SRC, FIXTURE] as const;
export const PER_ROOT_FLOOR = 7;
export const FLOOR = PER_ROOT_FLOOR * ROOTS.length;

export const EXPECTED_FILES = [
  `${SRC}/batch.rs`,
  `${SRC}/mod.rs`,
  `${SRC}/read.rs`,
  `${SRC}/sweep.rs`,
  `${SRC}/undo.rs`,
  `${SRC}/walk.rs`,
  `${SRC}/write.rs`,
  `${FIXTURE}/batch.rs`,
  `${FIXTURE}/mod.rs`,
  `${FIXTURE}/read.rs`,
  `${FIXTURE}/sweep.rs`,
  `${FIXTURE}/undo.rs`,
  `${FIXTURE}/walk.rs`,
  `${FIXTURE}/write.rs`,
] as const;

// every exported rule symbol of ctx_core::store_rule plus the old search engine names and the
// declaration grammar's refusal type names: a driver code line naming any is a site
export const SYMBOLS = [
  'SUFFIX_CAP',
  'namespace_ok',
  'is_placeholder',
  'is_multi_placeholder',
  'key_pattern_ok',
  'doc_pattern_ok',
  'ends_multi',
  'segments',
  'seg_ok',
  'ends_with_suffix',
  'multi',
  'admits',
  'pattern_admits',
  'key_pattern_admits',
  'key_admits',
  'key_ok',
  'list_prefix_ok',
  'whole_prefix_ok',
  'KeyFacts',
  'KeyPatternRefusal',
  'Declaration',
  'DeclarationRefusal',
  'FieldLineRefusal',
  'parse_declaration',
  'check_declaration_fields',
  'records',
  'SearchSchema',
  'SearchHit',
  'SearchResult',
  'SearchRefusal',
  'DocumentRule',
  'Engine',
  'EngineHit',
  'exact_search',
  'search_answer',
  'check_search_mode',
  'check_search_limit',
  'check_registered_mode',
  'query_from_lines',
  'parse_data',
  'match_line',
  'HealthFacts',
  'HealthState',
  'HealthDetail',
  'HealthVerdict',
  'health_verdict',
] as const;

export type Kind = 'symbol' | 'method-arm' | 'sentence' | 'refusal-text' | 'search-json';

type Pattern = { kind: Kind; symbol: string; re: RegExp };

// the driver's own method arms, health verdict sentences and JSON fields, declaration refusal
// sentences, and search wire/answer names: none belongs in a driver's source
const PATTERNS: readonly Pattern[] = [
  { kind: 'method-arm', symbol: 'store.search', re: /\bstore\.search\b/ },
  {
    kind: 'sentence',
    symbol: 'health-not-made',
    re: /the storage layer is not made yet/,
  },
  {
    kind: 'sentence',
    symbol: 'health-not-readable',
    re: /the storage layer is not readable/,
  },
  {
    kind: 'sentence',
    symbol: 'health-not-writable',
    re: /the storage layer is not writable/,
  },
  { kind: 'sentence', symbol: 'health-locked', re: /is locked by a writer/ },
  {
    kind: 'sentence',
    symbol: 'health-writable-unlocked',
    re: /the storage layer is writable and unlocked/,
  },
  {
    kind: 'sentence',
    symbol: 'health-holds-no-key',
    re: /the storage layer is writable and holds no key/,
  },
  { kind: 'sentence', symbol: 'health-json', re: /"health"\s*:/ },
  {
    kind: 'refusal-text',
    symbol: 'unknown-field',
    re: /unknown field '/,
  },
  {
    kind: 'refusal-text',
    symbol: 'no-key-pattern',
    re: /declares no key pattern/,
  },
  {
    kind: 'refusal-text',
    symbol: 'declared-by-no-module',
    re: /declared by no module data file/,
  },
  {
    kind: 'refusal-text',
    symbol: 'cannot-be-read',
    re: /data file of namespace .* cannot be read/,
  },
  {
    kind: 'refusal-text',
    symbol: 'section-clash',
    re: /matches document rules with different sections/,
  },
  {
    kind: 'refusal-text',
    symbol: 'search-query-empty',
    re: /the search query is empty/,
  },
  {
    kind: 'refusal-text',
    symbol: 'search-missing-query',
    re: /missing the query payload/,
  },
  {
    kind: 'refusal-text',
    symbol: 'search-mode-not-registered',
    re: /is not registered; registered modes/,
  },
  { kind: 'search-json', symbol: 'total_matches', re: /\btotal_matches\b/ },
  { kind: 'search-json', symbol: 'entity_type', re: /\bentity_type\b/ },
  { kind: 'search-json', symbol: 'entity_id', re: /\bentity_id\b/ },
];

export type Site = {
  kind: Kind;
  file: string;
  symbol: string;
  occurrence: number;
};

// The exact named exceptions. The Q3 leftovers/sweep classifier in each sweep.rs and the
// plain-fact health present check in each walk.rs and read.rs; matched by exact path, symbol,
// and occurrence number in the file, nothing broader.
export const ALLOWED: readonly Site[] = [
  // posix/sweep.rs Q3 classifier: pat_key and Pat's pattern reading
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'admits', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'key_ok', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'multi', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'pattern_admits', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'segments', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'whole_prefix_ok', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'segments', occurrence: 2 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'segments', occurrence: 3 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'segments', occurrence: 4 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'multi', occurrence: 2 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'key_ok', occurrence: 2 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'segments', occurrence: 5 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'admits', occurrence: 2 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'key_ok', occurrence: 3 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'multi', occurrence: 3 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'pattern_admits', occurrence: 2 },
  { kind: 'symbol', file: `${SRC}/sweep.rs`, symbol: 'whole_prefix_ok', occurrence: 2 },
  // tests/fixtures/storage-fixture/rust/src/driver/sweep.rs mirrored Q3 classifier
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'admits', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'key_ok', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'multi', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'pattern_admits', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'segments', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'whole_prefix_ok', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'segments', occurrence: 2 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'segments', occurrence: 3 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'segments', occurrence: 4 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'multi', occurrence: 2 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'key_ok', occurrence: 2 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'segments', occurrence: 5 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'admits', occurrence: 2 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'key_ok', occurrence: 3 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'multi', occurrence: 3 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'pattern_admits', occurrence: 2 },
  { kind: 'symbol', file: `${FIXTURE}/sweep.rs`, symbol: 'whole_prefix_ok', occurrence: 2 },
  // posix/walk.rs plain-fact health present check using key_admits
  { kind: 'symbol', file: `${SRC}/walk.rs`, symbol: 'key_admits', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/walk.rs`, symbol: 'KeyFacts', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/walk.rs`, symbol: 'KeyFacts', occurrence: 2 },
  { kind: 'symbol', file: `${SRC}/walk.rs`, symbol: 'key_admits', occurrence: 2 },
  // posix/read.rs constructs the KeyFacts for that health present fact
  { kind: 'symbol', file: `${SRC}/read.rs`, symbol: 'KeyFacts', occurrence: 1 },
  { kind: 'symbol', file: `${SRC}/read.rs`, symbol: 'KeyFacts', occurrence: 2 },
  // tests/fixtures/storage-fixture/rust/src/driver/walk.rs plain-fact health present check
  { kind: 'symbol', file: `${FIXTURE}/walk.rs`, symbol: 'key_admits', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/walk.rs`, symbol: 'KeyFacts', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/walk.rs`, symbol: 'KeyFacts', occurrence: 2 },
  { kind: 'symbol', file: `${FIXTURE}/walk.rs`, symbol: 'key_admits', occurrence: 2 },
  // tests/fixtures/storage-fixture/rust/src/driver/read.rs constructs the KeyFacts
  { kind: 'symbol', file: `${FIXTURE}/read.rs`, symbol: 'KeyFacts', occurrence: 1 },
  { kind: 'symbol', file: `${FIXTURE}/read.rs`, symbol: 'KeyFacts', occurrence: 2 },
];

const escapeRe = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const SYMBOL_RE = new RegExp(`\\b(?:${SYMBOLS.map(escapeRe).join('|')})\\b`, 'g');

type Split = { code: string; noComments: string };

// One code line split into the symbol form (comments and string and char literal contents
// blanked) and the sentence form (comments blanked, strings kept); handles byte and raw strings
// on one line, and leaves lifetimes as code.
export function splitLine(line: string): Split {
  const code: string[] = [];
  const plain: string[] = [];
  let i = 0;
  const n = line.length;
  while (i < n) {
    const c = line[i]!;
    const d = line[i + 1];
    if (c === '/' && d === '/') break;
    const rawAt = (at: number): number => {
      let j = at;
      if (line[j] === 'b') j += 1;
      if (line[j] !== 'r') return -1;
      j += 1;
      let hashes = 0;
      while (line[j] === '#') {
        hashes += 1;
        j += 1;
      }
      return line[j] === '"' ? hashes : -1;
    };
    const hashes = rawAt(i);
    if (hashes >= 0) {
      const start = i;
      let j = i + (line[i] === 'b' ? 1 : 0) + 1 + hashes + 1;
      const closer = `"${'#'.repeat(hashes)}`;
      const end = line.indexOf(closer, j);
      if (end < 0) {
        code.push(' '.repeat(n - start));
        plain.push(line.slice(start));
        i = n;
      } else {
        j = end + closer.length;
        code.push(' '.repeat(j - start));
        plain.push(line.slice(start, j));
        i = j;
      }
      continue;
    }
    if (c === '"' || (c === 'b' && d === '"')) {
      const start = i;
      let j = c === 'b' ? i + 2 : i + 1;
      let closed = false;
      while (j < n) {
        if (line[j] === '\\') {
          j += 2;
          continue;
        }
        if (line[j] === '"') {
          j += 1;
          closed = true;
          break;
        }
        j += 1;
      }
      if (closed) {
        code.push(' '.repeat(j - start));
        plain.push(line.slice(start, j));
        i = j;
        continue;
      }
    }
    if (c === "'") {
      let j = i + 1;
      if (line[j] === '\\') {
        j += 1;
        const e = line[j];
        if (e === 'u' || e === 'x') {
          while (j < n && line[j] !== "'") j += 1;
        } else {
          j += 1;
        }
      } else {
        j += 1;
      }
      if (line[j] === "'" && j > i + 1) {
        const end = j + 1;
        code.push(' '.repeat(end - i));
        plain.push(line.slice(i, end));
        i = end;
        continue;
      }
    }
    code.push(c);
    plain.push(c);
    i += 1;
  }
  return { code: code.join(''), noComments: plain.join('') };
}

export type Hit = {
  kind: Kind;
  file: string;
  at: number;
  symbol: string;
  occurrence: number;
  text: string;
};

export type Scan = {
  files: string[];
  scanned: string[];
  allowed: number;
  hits: Hit[];
  matched: number;
  dead: string[];
  remainder: string[];
};

// Every driver source in the census's scope: both named roots walked by directory, the .rs
// files sorted by their repository-relative path.
export function sourceFiles(root: string): string[] {
  const out: string[] = [];
  for (const rel of ROOTS) {
    for (const f of walk(join(root, rel))) {
      if (f.endsWith('.rs')) out.push(relative(root, f).replaceAll('\\', '/'));
    }
  }
  return out.sort();
}

// One census over the tree at root: every forbidden site not on the exact allow-list reads in
// remainder; an allow-list site no scanned code line takes reads dead.
export function scan(root: string): Scan {
  const files = sourceFiles(root);
  const scanned: string[] = [];
  const hits: Hit[] = [];
  const allowedLeft = ALLOWED.map((site) => ({ ...site, used: false }));
  for (const file of files) {
    scanned.push(file);
    const counts = new Map<string, number>();
    const next = (key: string): number => {
      const value = (counts.get(key) ?? 0) + 1;
      counts.set(key, value);
      return value;
    };
    for (const line of codeLines(root, join(root, file))) {
      const { code, noComments } = splitLine(line.text);
      for (const m of code.matchAll(SYMBOL_RE)) {
        const symbol = m[0];
        const occurrence = next(`symbol:${symbol}`);
        hits.push({ kind: 'symbol', file, at: line.at, symbol, occurrence, text: line.text });
      }
      for (const p of PATTERNS) {
        if (p.re.test(noComments)) {
          const occurrence = next(`${p.kind}:${p.symbol}`);
          hits.push({ kind: p.kind, file, at: line.at, symbol: p.symbol, occurrence, text: line.text });
        }
      }
    }
  }
  const remainder: string[] = [];
  let matched = 0;
  for (const hit of hits) {
    const site = allowedLeft.find(
      (a) =>
        !a.used &&
        a.kind === hit.kind &&
        a.file === hit.file &&
        a.symbol === hit.symbol &&
        a.occurrence === hit.occurrence,
    );
    if (site) {
      site.used = true;
      matched += 1;
    } else {
      remainder.push(`${hit.file}:${hit.at}: ${hit.kind} ${hit.symbol} (${hit.occurrence}): ${hit.text}`);
    }
  }
  const scannedSet = new Set(scanned);
  const dead = allowedLeft
    .filter((a) => !a.used && scannedSet.has(a.file))
    .map((a) => `${a.file}: ${a.kind} ${a.symbol} (${a.occurrence})`);
  return { files, scanned, allowed: ALLOWED.length, hits, matched, dead, remainder };
}
