#!/usr/bin/env bun
// Read-only census of the shipped text against the ruled command table and the words,
// prompts, and briefs the build teaches.
// Usage (from the repository branch root): bun one-wave/text-census.ts [--extra=<file>]... [--wire=<wire.rs>]
//
// The script reads files only. It derives the canonical ctx unit and ctx rhythm
// command pairs and the quiet alias verbs from one-wave/tables/commands.md,
// scans the tracked shipped text areas on the branch, and fails on any
// ctx unit or ctx rhythm command outside the table (including unknown
// subcommands and wrong-case spellings), any removed name, any removed flag
// (--gate, --yes, --piece), and any --lane not on a ctx unit load command
// segment. It also fails on a workspace-own word (the master, a master unit,
// the one wave, this wave), the storage token not_said in printed help or a
// prompt, an old alias taught as current unless labelled an alias, and a lane
// prompt or brief that does not teach ctx unit load --lane or still names
// ctx lane show. Printed help and answers kept in the Rust sources are read
// too: help_texts.rs, the HELP constants of package/verbs.rs, and the printed
// string literals of unit_verbs are checked for the forbidden words and for
// not_said. --extra adds a synthetic file for a planted control; --wire
// overrides the wire.rs read by the prompt check.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { extname, join, relative, resolve } from 'node:path';

const ROOT = resolve(import.meta.dir, '..');
const TABLE = join(ROOT, 'one-wave', 'tables', 'commands.md');
const WIRE_DEFAULT = join(ROOT, 'base', 'crates', 'ctx-core', 'src', 'wire.rs');
const LANE_CORE = join(ROOT, 'base', 'crates', 'ctx-core', 'src', 'unit_records', 'lane.rs');
const LANE_VERBS = join(ROOT, 'base', 'crates', 'engine', 'src', 'unit_verbs', 'lane.rs');

const REMOVED_UNIT_VERBS = new Set(['rhythm', 'gate', 'word', 'correct', 'looked', 'remove', 'end']);
const GROUP_VERBS = new Set(['scope', 'plan', 'note', 'wait', 'finding', 'lane', 'task', 'entry']);
const REMOVED_FLAGS = ['--gate', '--yes', '--piece'];
const FORBIDDEN_WORDS: readonly [string, RegExp][] = [
  ['master unit', /\bmaster\s+unit\b/i],
  ["the master's", /\bthe\s+master's\b/i],
  ['the master', /\bthe\s+master\b/i],
  ["master's", /\bmaster's\b/i],
  ['a master', /\ba\s+master\b/i],
  ['one wave', /\b(?:the\s+)?one[\s-]wave\b/i],
  ['this wave', /\bthis\s+wave\b/i],
];
const NOT_SAID_TOKEN = /\bnot_said\b/;
const OLD_ALIAS_CMD =
  /\bctx\s+(?:unit\s+(?:task|entry|board|bootstrap|objective|record|refs|refs-to|stamp|audit|refresh|transfer)\b|lane\s+(?:create|show)\b)/;
const ALIAS_LABEL = /\b(?:alias|aliases|old|gone|retired|history|legacy|previous|migrat\w*|accepted|kept)\b/i;

function isPrintedHelp(rel: string): boolean {
  return rel.includes('/builtin_data/') || rel.includes('/package/guide/') || rel.includes('/help/');
}

// The Rust sources that keep printed help and answers: help_texts.rs, the HELP constants of
// package/verbs.rs, and the printed string literals of unit_verbs. The census reads those
// strings for the forbidden words and for the storage token not_said.
type RustPrinted = { line: number; text: string };

function rustStringLiterals(raw: string): RustPrinted[] {
  const out: RustPrinted[] = [];
  const n = raw.length;
  let i = 0;
  let line = 1;
  while (i < n) {
    const c = raw[i];
    if (c === '\n') {
      line++;
      i++;
      continue;
    }
    if (c === '/' && raw[i + 1] === '/') {
      while (i < n && raw[i] !== '\n') i++;
      continue;
    }
    if (c === '/' && raw[i + 1] === '*') {
      i += 2;
      while (i < n && !(raw[i] === '*' && raw[i + 1] === '/')) {
        if (raw[i] === '\n') line++;
        i++;
      }
      i += 2;
      continue;
    }
    if (c === "'") {
      if (raw[i + 1] === '\\') {
        let j = i + 2;
        while (j < n && raw[j] !== "'" && j < i + 12) j++;
        if (raw[j] === "'") {
          i = j + 1;
          continue;
        }
      } else if (raw[i + 2] === "'") {
        i += 3;
        continue;
      }
      i++;
      continue;
    }
    if (c === '"' || (c === 'b' && raw[i + 1] === '"')) {
      if (c === 'b') i++;
      const start = line;
      i++;
      let text = '';
      while (i < n && raw[i] !== '"') {
        if (raw[i] === '\\' && i + 1 < n) {
          const e = raw[i + 1];
          if (e === 'n') text += '\n';
          else if (e === 't') text += '\t';
          else if (e === 'r') text += '\r';
          else text += e;
          i += 2;
        } else {
          if (raw[i] === '\n') line++;
          text += raw[i];
          i++;
        }
      }
      i++;
      out.push({ line: start, text });
      continue;
    }
    i++;
  }
  return out;
}

function rustHelpConstants(raw: string): RustPrinted[] {
  const out: RustPrinted[] = [];
  const lines = splitLines(raw);
  const start = /^const [A-Z0-9_]*HELP: &\[u8\]/;
  let inHelp = false;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    if (!inHelp && start.test(line)) inHelp = true;
    if (!inHelp) continue;
    out.push({ line: i + 1, text: line });
    const trimmed = line.trimEnd();
    if (trimmed.endsWith('";') || (start.test(line) && trimmed.endsWith(';'))) inHelp = false;
  }
  return out;
}

function rustPrintedText(rel: string, raw: string): RustPrinted[] | null {
  if (rel === 'base/crates/engine/src/help_texts.rs') return rustStringLiterals(raw);
  if (rel === 'base/crates/engine/src/package/verbs.rs') return rustHelpConstants(raw);
  if (rel.startsWith('base/crates/engine/src/unit_verbs/') && rel.endsWith('.rs')) {
    return rustStringLiterals(raw);
  }
  return null;
}

function aliasLabelledFile(lines: string[]): boolean {
  return /quiet old alias|quiet alias|gone:/.test(lines.slice(0, 8).join('\n'));
}

function extractFunction(lines: string[], name: string): { start: number; body: string[] } | null {
  const head = `pub fn ${name}(`;
  const at = lines.findIndex((l) => l.includes(head));
  if (at < 0) return null;
  const body: string[] = [];
  for (let i = at; i < lines.length; i++) {
    body.push(lines[i]!);
    if (i > at && /^ {4}\}\s*$/.test(lines[i]!)) break;
  }
  return { start: at, body };
}
// English words that can follow "ctx unit" or "ctx rhythm" in prose without naming a verb.
const PROSE_WORDS = new Set([
  'act', 'acts', 'is', 'are', 'was', 'were', 'be', 'been', 'has', 'have', 'had', 'does', 'do', 'did',
  'will', 'would', 'can', 'could', 'should', 'may', 'might', 'must', 'and', 'or', 'but', 'the', 'a',
  'an', 'to', 'of', 'in', 'on', 'for', 'with', 'that', 'which', 'who', 'as', 'when', 'if', 'it', 'its',
  'this', 'these', 'those', 'not', 'no', 'only', 'also', 'then', 'than', 'so',
]);
const SKIP_DIRS = new Set(['.git', 'node_modules', 'target', 'tests', 'test', 'fixtures', 'fixture', '.worktrees']);

type Violation = {
  area: string;
  file: string;
  line: number;
  category:
    | 'unknown-command'
    | 'removed-name'
    | 'removed-flag'
    | 'lane-flag'
    | 'forbidden-word'
    | 'storage-token'
    | 'old-alias'
    | 'prompt-brief';
  text: string;
  excerpt: string;
};

type AreaStats = {
  files: number;
  commands: number;
  unit: number;
  rhythm: number;
  removedNames: number;
  removedFlags: number;
  laneFlags: number;
  words: number;
  tokens: number;
  oldAliases: number;
  prompts: number;
  violations: number;
};

function splitLines(text: string): string[] {
  return text.split('\n').map((line) => line.replace(/\r$/, ''));
}

type TableSets = {
  unitHeadings: string[];
  rhythmHeadings: string[];
  unitTop: Set<string>;
  unitPairs: Set<string>;
};

function readTableSets(): TableSets {
  const text = readFileSync(TABLE, 'utf8');
  const lines = splitLines(text);
  const unitHeadings: string[] = [];
  const rhythmHeadings: string[] = [];
  const unitTop = new Set<string>();
  const unitPairs = new Set<string>();
  let inAliases = false;
  let section = '';
  const addHeading = (heading: string, top: Set<string>, pairs?: Set<string>) => {
    const tokens = heading.split(/\s+/).filter((t) => t.length > 0);
    if (tokens.length === 0) return;
    top.add(tokens[0]);
    if (pairs && tokens.length >= 2) pairs.add(`${tokens[0]} ${tokens[1]}`);
  };
  for (const line of lines) {
    const sec = /^#{2,3} (.*)$/.exec(line);
    if (sec) {
      section = sec[1];
      inAliases = section.startsWith('2.1 ');
      continue;
    }
    const hu = /^#### ctx unit (.+)$/.exec(line);
    if (hu) {
      const heading = hu[1].trim();
      unitHeadings.push(heading);
      addHeading(heading, unitTop, unitPairs);
      continue;
    }
    const hr = /^#### ctx rhythm (.+)$/.exec(line);
    if (hr) {
      rhythmHeadings.push(hr[1].trim());
      continue;
    }
    if (inAliases && /^\| `ctx unit /.test(line)) {
      const m = /^\| `ctx unit ([a-z][a-z-]*)(?:\s+([a-z][a-z-]*))?/.exec(line);
      if (m) {
        unitTop.add(m[1]);
        if (m[2]) unitPairs.add(`${m[1]} ${m[2]}`);
      }
    }
  }
  return { unitHeadings, rhythmHeadings, unitTop, unitPairs };
}

function listFilesUnder(dir: string): string[] {
  if (!existsSync(dir)) return [];
  const st = statSync(dir);
  if (st.isFile()) return [dir];
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue;
    const full = join(dir, name);
    const s = statSync(full);
    if (s.isDirectory()) out.push(...listFilesUnder(full));
    else if (s.isFile()) out.push(full);
  }
  return out.sort();
}

function listGlobDir(parent: string, kind: string): string[] {
  if (!existsSync(parent)) return [];
  const out: string[] = [];
  for (const name of readdirSync(parent)) {
    const full = join(parent, name);
    if (kind === 'dir' && statSync(full).isDirectory()) out.push(...listFilesUnder(full));
    if (kind === 'file' && statSync(full).isFile()) out.push(full);
  }
  return out;
}

function matchesExt(file: string, exts: string[]): boolean {
  return exts.includes(extname(file));
}

function isTestOrFixture(rel: string): boolean {
  const parts = rel.split('/');
  if (parts.some((p) => p === 'tests' || p === 'test' || p === 'fixtures' || p === 'fixture')) return true;
  if (/\.test\.[a-z]+$/.test(rel) || /\.spec\.[a-z]+$/.test(rel)) return true;
  if (rel === 'CHANGELOG.md' || rel.endsWith('/CHANGELOG.md')) return true;
  return false;
}

function collectAreas(): Map<string, string[]> {
  const areas = new Map<string, string[]>();
  const add = (area: string, files: string[]) => {
    const cur = areas.get(area) ?? [];
    cur.push(...files);
    areas.set(area, cur);
  };
  const rels = (files: string[]) => files.map((f) => relative(ROOT, f).replace(/\\/g, '/'));

  // 1. Laws, loader, and the root shared overlay.
  const laws: string[] = [];
  laws.push(join(ROOT, 'base', 'AGENTS.md'));
  laws.push(join(ROOT, 'AGENTS.workspace.md'));
  laws.push(join(ROOT, 'base', 'crates', 'engine', 'src', 'extension_templates', 'none', 'laws'));
  laws.push(join(ROOT, 'base', 'crates', 'engine', 'src', 'extension_templates', 'shared', 'laws'));
  laws.push(...listFilesUnder(join(ROOT, 'base', '.contexture', 'laws')));
  for (const name of readdirSync(join(ROOT, 'base', '.contexture', 'modules'))) {
    const f = join(ROOT, 'base', '.contexture', 'modules', name, 'laws');
    if (existsSync(f)) laws.push(f);
  }
  for (const ext of readdirSync(join(ROOT, 'extensions'))) {
    const mods = join(ROOT, 'extensions', ext, '.contexture', 'extensions', 'modules');
    if (!existsSync(mods)) continue;
    for (const mod of readdirSync(mods)) {
      const f = join(mods, mod, 'laws');
      if (existsSync(f)) laws.push(f);
    }
  }
  laws.push(join(ROOT, '.contexture', 'modules', 'ideas', 'laws'));
  add('laws-loader', laws.filter(existsSync));

  // 2. Help, module READMEs, manifests, extension docs, declarations, scripts, package guide.
  const help: string[] = [];
  help.push(...listFilesUnder(join(ROOT, 'base', 'crates', 'engine', 'src', 'builtin_data')));
  help.push(...listFilesUnder(join(ROOT, 'base', 'crates', 'engine', 'src', 'extension_templates')));
  help.push(...listFilesUnder(join(ROOT, 'base', '.contexture', 'modules')));
  help.push(join(ROOT, 'base', '.contexture', 'storage', 'README.md'));
  help.push(join(ROOT, 'extensions', 'catalog'));
  for (const ext of readdirSync(join(ROOT, 'extensions'))) {
    const extRoot = join(ROOT, 'extensions', ext);
    for (const name of ['README.md', 'manifest']) {
      const f = join(extRoot, name);
      if (existsSync(f)) help.push(f);
    }
    const rustReadme = join(extRoot, 'rust', 'README.md');
    if (existsSync(rustReadme)) help.push(rustReadme);
    if (existsSync(join(extRoot, 'docs'))) help.push(...listFilesUnder(join(extRoot, 'docs')));
    const mods = join(extRoot, '.contexture', 'extensions', 'modules');
    if (!existsSync(mods)) continue;
    for (const mod of readdirSync(mods)) {
      help.push(...listFilesUnder(join(mods, mod)));
    }
  }
  help.push(...listFilesUnder(join(ROOT, '.contexture', 'modules', 'ideas', 'help')));
  for (const name of ['module', 'data']) {
    const f = join(ROOT, '.contexture', 'modules', 'ideas', name);
    if (existsSync(f)) help.push(f);
  }
  help.push(...listFilesUnder(join(ROOT, 'base', 'crates', 'engine', 'src', 'package', 'guide')));
  const helpUnique = Array.from(new Set(help.filter(existsSync))).filter((f) => {
    const rel = relative(ROOT, f).replace(/\\/g, '/');
    // laws and loader belong to their own area; avoid double counting
    if (rel.endsWith('/laws') || rel === 'base/AGENTS.md' || rel === 'AGENTS.workspace.md') return false;
    // docs work rhythm belongs to rhythms-draft; avoid double counting
    if (rel === 'extensions/docs-discipline/docs/work.md') return false;
    return !isTestOrFixture(rel);
  });
  add('help-modules', helpUnique);

  // 3. Guides.
  const guides: string[] = [join(ROOT, 'README.md')];
  guides.push(...listFilesUnder(join(ROOT, 'docs')).filter((f) => matchesExt(f, ['.md'])));
  add('guides', guides.filter(existsSync));

  // 4. Onboarding and installers.
  const onboard: string[] = [
    join(ROOT, 'base', '.contexture', 'ONBOARDING.md'),
    join(ROOT, 'install.sh'),
    join(ROOT, 'install.ps1'),
  ];
  add('onboarding-installers', onboard.filter(existsSync));

  // 5. Shipped rhythms and the branch draft.
  const rhythms: string[] = [];
  rhythms.push(...listFilesUnder(join(ROOT, 'extensions', 'starter-rhythms')));
  rhythms.push(...listFilesUnder(join(ROOT, 'extensions', 'docs-discipline', '.contexture', 'extensions', 'rhythms')));
  rhythms.push(join(ROOT, 'extensions', 'docs-discipline', 'docs', 'work.md'));
  rhythms.push(join(ROOT, 'base', 'crates', 'ctx-loop', 'src', 'builtin_data', 'rhythm', 'authoring'));
  rhythms.push(...listFilesUnder(join(ROOT, 'one-wave', 'drafts')));
  add('rhythms-draft', rhythms.filter(existsSync));

  // 6. Workspace modules on the branch (the ideas module text, its rust is in rust area).
  const modules: string[] = [];
  modules.push(join(ROOT, '.contexture', 'modules', 'ideas', 'laws'));
  modules.push(join(ROOT, '.contexture', 'modules', 'ideas', 'module'));
  modules.push(join(ROOT, '.contexture', 'modules', 'ideas', 'data'));
  modules.push(...listFilesUnder(join(ROOT, '.contexture', 'modules', 'ideas', 'help')));
  add('workspace-modules', modules.filter(existsSync));

  // 7. Plugin source, held copies, docs, install script.
  const plugin: string[] = [];
  plugin.push(...listFilesUnder(join(ROOT, 'harness-plugins', 'opencode', 'hold')));
  plugin.push(...listFilesUnder(join(ROOT, 'harness-plugins', 'opencode', 'src')));
  plugin.push(join(ROOT, 'harness-plugins', 'opencode', 'README.md'));
  plugin.push(join(ROOT, 'harness-plugins', 'opencode', 'install-live.sh'));
  plugin.push(...listFilesUnder(join(ROOT, 'harness-plugins', 'core', 'src')));
  plugin.push(...listFilesUnder(join(ROOT, 'harness-plugins', 'corpus-doc')));
  add('plugin', plugin.filter(existsSync));

  // 8. Active Rust shipped text.
  const rust: string[] = [];
  const crates = join(ROOT, 'base', 'crates');
  if (existsSync(crates)) {
    for (const crate of readdirSync(crates)) {
      rust.push(...listFilesUnder(join(crates, crate, 'src')).filter((f) => ['.rs', '.schema'].includes(extname(f))));
    }
  }
  for (const ext of readdirSync(join(ROOT, 'extensions'))) {
    const rustRoot = join(ROOT, 'extensions', ext, 'rust');
    if (!existsSync(rustRoot)) continue;
    const walk = (dir: string) => {
      for (const name of readdirSync(dir)) {
        if (SKIP_DIRS.has(name)) continue;
        const full = join(dir, name);
        if (statSync(full).isDirectory()) walk(full);
        else if (extname(full) === '.rs' && full.includes(`${join('', 'src')}`)) rust.push(full);
      }
    };
    walk(rustRoot);
  }
  rust.push(...listFilesUnder(join(ROOT, '.contexture', 'modules', 'ideas', 'rust', 'src')).filter((f) => extname(f) === '.rs'));
  add('rust-shipped-text', rust.filter(existsSync));

  // Deduplicate inside each area and drop tests/fixtures/CHANGELOG.
  for (const [area, files] of areas) {
    const unique = Array.from(new Set(files)).filter((f) => !isTestOrFixture(relative(ROOT, f).replace(/\\/g, '/')));
    areas.set(area, unique);
  }
  return areas;
}

function stripHistoricalSections(rel: string, lines: string[]): string[] {
  if (rel !== 'docs/adoption.md') return lines;
  const out: string[] = [];
  let skipping = false;
  for (const line of lines) {
    if (/^### (Updating to |The pre-v0\.90\.0 manual apply)/.test(line)) {
      skipping = true;
      continue;
    }
    if (skipping && /^## [^#]/.test(line)) skipping = false;
    if (!skipping) out.push(line);
  }
  return out;
}

function laneSegmentAllowed(segment: string): boolean {
  // ctx lane is never allowed to carry --lane.
  if (/\bctx\s+lane\b/.test(segment)) return false;
  const unitCmds = Array.from(segment.matchAll(/\bctx\s+unit\s+([A-Za-z][A-Za-z-]*)/g));
  for (const lm of segment.matchAll(/(?<![A-Za-z0-9_-])--lane\b/g)) {
    const idx = lm.index ?? 0;
    const before = unitCmds.filter((m) => (m.index ?? 0) < idx);
    const after = unitCmds.filter((m) => (m.index ?? 0) > idx);
    const own = before.length > 0 ? before[before.length - 1] : after.length > 0 ? after[0] : null;
    if (own) {
      if (own[1].toLowerCase() !== 'load' || own[1] !== 'load') return false;
      continue;
    }
    // No ctx unit command in this segment: allow only an explicit rule or help
    // sentence that names load and carries no act token, or a source code
    // literal of load's own lane option.
    if (/\bload\b/i.test(segment)) continue;
    if (/\bb?"[^"]*--lane[^"]*"/.test(segment)) continue;
    return false;
  }
  return true;
}

function laneAllowedOnLine(line: string): boolean {
  for (const segment of line.split(/[;|]/)) {
    if (!/(?<![A-Za-z0-9_-])--lane\b/.test(segment)) continue;
    if (!laneSegmentAllowed(segment)) return false;
  }
  return true;
}

function checkPromptAndBrief(
  wirePath: string,
  violations: Violation[],
): AreaStats {
  const st: AreaStats = {
    files: 0,
    commands: 0,
    unit: 0,
    rhythm: 0,
    removedNames: 0,
    removedFlags: 0,
    laneFlags: 0,
    words: 0,
    tokens: 0,
    oldAliases: 0,
    prompts: 0,
    violations: 0,
  };
  const push = (file: string, line: number, category: Violation['category'], text: string, excerpt: string) => {
    st.violations++;
    violations.push({ area: 'prompt-brief', file, line, category, text, excerpt });
  };
  if (existsSync(wirePath)) {
    st.files++;
    const rel = relative(ROOT, wirePath).replace(/\\/g, '/');
    const lines = splitLines(readFileSync(wirePath, 'utf8'));
    for (const name of ['lane_boundary', 'lane_boot', 'lane_journal', 'lane_report', 'lane_prompt']) {
      const fn = extractFunction(lines, name);
      if (!fn) {
        push(rel, 1, 'prompt-brief', `missing function ${name}`, name);
        continue;
      }
      st.prompts++;
      const body = fn.body.join('\n');
      fn.body.forEach((line, i) => {
        for (const [label, re] of FORBIDDEN_WORDS) {
          if (re.test(line)) {
            st.words++;
            push(rel, fn.start + i + 1, 'forbidden-word', label, line.trim().slice(0, 180));
          }
        }
        if (NOT_SAID_TOKEN.test(line)) {
          st.tokens++;
          push(rel, fn.start + i + 1, 'storage-token', 'not_said', line.trim().slice(0, 180));
        }
        if (/ctx lane show|lane recipe/.test(line)) {
          st.oldAliases++;
          push(rel, fn.start + i + 1, 'old-alias', 'ctx lane show or lane recipe', line.trim().slice(0, 180));
        }
      });
      if ((name === 'lane_prompt' || name === 'lane_boot') && !(body.includes('ctx unit load ') && body.includes('--lane='))) {
        push(rel, fn.start + 1, 'prompt-brief', `${name} names no ctx unit load --lane`, name);
      }
      if (name === 'lane_journal' && !body.includes('ctx unit lane record ')) {
        push(rel, fn.start + 1, 'prompt-brief', 'lane_journal names no ctx unit lane record', name);
      }
      if (name === 'lane_report' && !body.includes('ctx unit lane report ')) {
        push(rel, fn.start + 1, 'prompt-brief', 'lane_report names no ctx unit lane report', name);
      }
    }
  } else {
    push(relative(ROOT, wirePath), 1, 'prompt-brief', 'wire.rs not found', wirePath);
  }
  for (const file of [LANE_CORE, LANE_VERBS]) {
    if (!existsSync(file)) continue;
    st.files++;
    const rel = relative(ROOT, file).replace(/\\/g, '/');
    const raw = readFileSync(file, 'utf8');
    const lines = splitLines(raw);
    lines.forEach((line, i) => {
      if (/ctx lane show|lane recipe/.test(line)) {
        st.oldAliases++;
        push(rel, i + 1, 'old-alias', 'ctx lane show or lane recipe', line.trim().slice(0, 180));
      }
      if (NOT_SAID_TOKEN.test(line) && file === LANE_CORE) {
        st.tokens++;
        push(rel, i + 1, 'storage-token', 'not_said', line.trim().slice(0, 180));
      }
    });
    if (file === LANE_CORE) {
      st.prompts++;
      for (const key of ['b"boot"', 'b"journal"', 'b"report"']) {
        if (!raw.includes(key)) push(rel, 1, 'prompt-brief', `brief fixed block ${key} missing`, key);
      }
    }
  }
  return st;
}

function main(): number {
  const extraFiles: string[] = [];
  let wirePath = WIRE_DEFAULT;
  for (const arg of process.argv.slice(2)) {
    if (arg.startsWith('--extra=')) extraFiles.push(resolve(arg.slice('--extra='.length)));
    else if (arg.startsWith('--wire=')) wirePath = resolve(arg.slice('--wire='.length));
  }
  const { unitHeadings, rhythmHeadings, unitTop, unitPairs } = readTableSets();
  if (unitHeadings.length !== 37) {
    console.error(`text-census: expected 37 ctx unit canonical headings in commands.md, found ${unitHeadings.length}`);
    return 1;
  }
  if (rhythmHeadings.length !== 5) {
    console.error(`text-census: expected 5 ctx rhythm canonical headings in commands.md, found ${rhythmHeadings.length}`);
    return 1;
  }
  const allowedUnit = new Set<string>(['help', ...unitTop]);
  const allowedPairs = new Set<string>(unitPairs);
  const allowedRhythm = new Set<string>(['help']);
  for (const h of rhythmHeadings) allowedRhythm.add(h.split(/\s+/)[0]);

  const areas = collectAreas();
  if (extraFiles.length > 0) {
    const missing = extraFiles.filter((f) => !existsSync(f));
    if (missing.length > 0) {
      console.error(`text-census: --extra file not found: ${missing.join(', ')}`);
      return 1;
    }
    areas.set('planted', extraFiles);
  }
  const stats: Record<string, AreaStats> = {};
  const violations: Violation[] = [];

  for (const [area, files] of areas) {
    const st: AreaStats = {
      files: 0,
      commands: 0,
      unit: 0,
      rhythm: 0,
      removedNames: 0,
      removedFlags: 0,
      laneFlags: 0,
      words: 0,
      tokens: 0,
      oldAliases: 0,
      prompts: 0,
      violations: 0,
    };
    stats[area] = st;
    for (const file of files) {
      const rel = relative(ROOT, file).replace(/\\/g, '/');
      const raw = readFileSync(file, 'utf8');
      if (raw.includes('\0')) continue; // binary payload, not shipped text
      const lines = stripHistoricalSections(rel, splitLines(raw));
      const planted = area === 'planted';
      const textArea = planted || area !== 'rust-shipped-text';
      const rustPrinted = area === 'rust-shipped-text' ? rustPrintedText(rel, raw) : null;
      const printed = planted || isPrintedHelp(file.replace(/\\/g, '/'));
      const aliasLabelled = !planted && aliasLabelledFile(lines);
      st.files++;
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i];
        const lineNo = i + 1;
        const excerpt = line.trim().slice(0, 180);

        // ctx unit verbs and group subcommands
        for (const m of line.matchAll(/\bctx\s+unit\s+([A-Za-z][A-Za-z-]*)/g)) {
          const verb = m[1];
          const lower = verb.toLowerCase();
          if (PROSE_WORDS.has(lower) && !REMOVED_UNIT_VERBS.has(lower)) continue;
          st.commands++;
          st.unit++;
          if (REMOVED_UNIT_VERBS.has(lower)) {
            st.removedNames++;
            st.violations++;
            violations.push({ area, file: rel, line: lineNo, category: 'removed-name', text: `ctx unit ${verb}`, excerpt });
            continue;
          }
          if (!allowedUnit.has(lower) || verb !== lower) {
            st.violations++;
            violations.push({ area, file: rel, line: lineNo, category: 'unknown-command', text: `ctx unit ${verb}`, excerpt });
            continue;
          }
          if (GROUP_VERBS.has(lower)) {
            const rest = line.slice((m.index ?? 0) + m[0].length);
            const next = /^[ \t]+([A-Za-z][A-Za-z-]*)/.exec(rest);
            if (next) {
              const sub = next[1];
              const subLower = sub.toLowerCase();
              if (PROSE_WORDS.has(subLower)) continue;
              const pair = `${lower} ${subLower}`;
              if (!allowedPairs.has(pair) || sub !== subLower) {
                st.violations++;
                violations.push({ area, file: rel, line: lineNo, category: 'unknown-command', text: `ctx unit ${verb} ${sub}`, excerpt });
              }
            }
          }
        }
        // ctx rhythm verbs
        for (const m of line.matchAll(/\bctx\s+rhythm\s+([A-Za-z][A-Za-z-]*)/g)) {
          const verb = m[1];
          const lower = verb.toLowerCase();
          if (PROSE_WORDS.has(lower)) continue;
          st.commands++;
          st.rhythm++;
          if (!allowedRhythm.has(lower) || verb !== lower) {
            st.violations++;
            violations.push({ area, file: rel, line: lineNo, category: 'unknown-command', text: `ctx rhythm ${verb}`, excerpt });
          }
        }
        // removed flags
        for (const flag of REMOVED_FLAGS) {
          const re = new RegExp(`(?<![A-Za-z0-9_-])${flag.replace('-', '\\-')}\\b`, 'g');
          for (const _ of line.matchAll(re)) {
            st.removedFlags++;
            st.violations++;
            violations.push({ area, file: rel, line: lineNo, category: 'removed-flag', text: flag, excerpt });
          }
        }
        // --lane only on a ctx unit load command segment
        for (const _ of line.matchAll(/(?<![A-Za-z0-9_-])--lane\b/g)) {
          if (laneAllowedOnLine(line)) continue;
          st.laneFlags++;
          st.violations++;
          violations.push({ area, file: rel, line: lineNo, category: 'lane-flag', text: '--lane', excerpt });
        }
        // workspace-own words in the shipped text
        if (textArea) {
          for (const [label, re] of FORBIDDEN_WORDS) {
            if (re.test(line)) {
              st.words++;
              st.violations++;
              violations.push({ area, file: rel, line: lineNo, category: 'forbidden-word', text: label, excerpt });
            }
          }
        }
        // the storage token not_said in printed help or prompts
        if (printed && NOT_SAID_TOKEN.test(line)) {
          st.tokens++;
          st.violations++;
          violations.push({ area, file: rel, line: lineNo, category: 'storage-token', text: 'not_said', excerpt });
        }
        // an old alias taught as current unless labelled an alias
        if (printed && !aliasLabelled && OLD_ALIAS_CMD.test(line) && !ALIAS_LABEL.test(line)) {
          st.oldAliases++;
          st.violations++;
          violations.push({ area, file: rel, line: lineNo, category: 'old-alias', text: 'old alias taught as current', excerpt });
        }
      }
      // The rust-shipped-text area's text check: printed help and answers kept in the three
      // Rust places are read for the forbidden words and for the not_said token.
      if (rustPrinted !== null) {
        for (const p of rustPrinted) {
          const excerpt = p.text.trim().slice(0, 180);
          for (const [label, re] of FORBIDDEN_WORDS) {
            if (re.test(p.text)) {
              st.words++;
              st.violations++;
              violations.push({ area, file: rel, line: p.line, category: 'forbidden-word', text: label, excerpt });
            }
          }
          if (NOT_SAID_TOKEN.test(p.text)) {
            st.tokens++;
            st.violations++;
            violations.push({ area, file: rel, line: p.line, category: 'storage-token', text: 'not_said', excerpt });
          }
        }
      }
    }
  }
  stats['prompt-brief'] = checkPromptAndBrief(wirePath, violations);

  const header = [
    'area',
    'files',
    'commands',
    'unit',
    'rhythm',
    'removed-names',
    'removed-flags',
    'lane-flags',
    'words',
    'tokens',
    'old-aliases',
    'prompt-brief',
    'violations',
  ];
  const rows = Object.entries(stats).map(([area, s]) => [
    area,
    String(s.files),
    String(s.commands),
    String(s.unit),
    String(s.rhythm),
    String(s.removedNames),
    String(s.removedFlags),
    String(s.laneFlags),
    String(s.words),
    String(s.tokens),
    String(s.oldAliases),
    String(s.prompts),
    String(s.violations),
  ]);
  const widths = header.map((h, idx) => Math.max(h.length, ...rows.map((r) => r[idx].length)));
  const fmt = (row: string[]) => row.map((cell, idx) => cell.padEnd(widths[idx])).join('  ');
  console.log(fmt(header));
  console.log(widths.map((w) => '-'.repeat(w)).join('  '));
  for (const row of rows) console.log(fmt(row));

  const shipped = Object.entries(stats).filter(([area]) => area !== 'prompt-brief' && area !== 'planted');
  const totalCommands = shipped.reduce((a, [, s]) => a + s.commands, 0);
  const totalUnit = shipped.reduce((a, [, s]) => a + s.unit, 0);
  const totalRhythm = shipped.reduce((a, [, s]) => a + s.rhythm, 0);
  const totalViolations = violations.length;
  console.log('');
  console.log(`canonical: ${unitHeadings.length} ctx unit, ${rhythmHeadings.length} ctx rhythm; allowed ctx unit top-level verbs ${allowedUnit.size - 1} plus help, allowed ctx rhythm verbs ${allowedRhythm.size - 1} plus help`);
  console.log(`totals: commands ${totalCommands} (ctx unit ${totalUnit}, ctx rhythm ${totalRhythm}), violations ${totalViolations}`);
  if (violations.length > 0) {
    console.log('');
    for (const v of violations) {
      console.log(`${v.category}: ${v.file}:${v.line}: ${v.text} :: ${v.excerpt}`);
    }
    return 1;
  }
  console.log(
    'text-census: clean (zero unknown commands, zero removed names or flags, zero misplaced --lane, zero workspace-own words, zero storage tokens in printed help or prompts, zero unlabelled old aliases, prompts and briefs teach ctx unit load --lane)',
  );
  return 0;
}

process.exit(main());
