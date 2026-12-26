#!/usr/bin/env bun
// Read-only census of the shipped text against the ruled command table.
// Usage (from the repository branch root): bun one-wave/text-census.ts
//
// The script reads files only. It derives the canonical ctx unit and ctx rhythm
// command sets and the quiet alias verbs from one-wave/tables/commands.md,
// scans the tracked shipped text areas on the branch, and fails on any
// ctx unit or ctx rhythm verb outside the table, any removed name, any
// removed flag (--gate, --yes, --piece), and any --lane on an act other than
// ctx unit load.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { extname, join, relative, resolve } from 'node:path';

const ROOT = resolve(import.meta.dir, '..');
const TABLE = join(ROOT, 'one-wave', 'tables', 'commands.md');

const REMOVED_UNIT_VERBS = new Set(['rhythm', 'gate', 'word', 'correct', 'looked', 'remove', 'end']);
const REMOVED_FLAGS = ['--gate', '--yes', '--piece'];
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
  category: 'unknown-command' | 'removed-name' | 'removed-flag' | 'lane-flag';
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
  violations: number;
};

function splitLines(text: string): string[] {
  return text.split('\n').map((line) => line.replace(/\r$/, ''));
}

function readTableSets(): { unitHeadings: string[]; rhythmHeadings: string[]; unitAliases: Set<string> } {
  const text = readFileSync(TABLE, 'utf8');
  const lines = splitLines(text);
  const unitHeadings: string[] = [];
  const rhythmHeadings: string[] = [];
  let inAliases = false;
  const unitAliases = new Set<string>();
  let section = '';
  for (const line of lines) {
    const sec = /^#{2,3} (.*)$/.exec(line);
    if (sec) {
      section = sec[1];
      inAliases = section.startsWith('2.1 ');
      continue;
    }
    const hu = /^#### ctx unit (.+)$/.exec(line);
    if (hu) {
      unitHeadings.push(hu[1].trim());
      continue;
    }
    const hr = /^#### ctx rhythm (.+)$/.exec(line);
    if (hr) {
      rhythmHeadings.push(hr[1].trim());
      continue;
    }
    if (inAliases && /^\| `ctx unit /.test(line)) {
      const m = /^\| `ctx unit ([a-z][a-z-]*)/.exec(line);
      if (m) unitAliases.add(m[1]);
    }
  }
  return { unitHeadings, rhythmHeadings, unitAliases };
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

  // 1. Laws and loader.
  const laws: string[] = [];
  laws.push(join(ROOT, 'base', 'AGENTS.md'));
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

  // 2. Help, module READMEs, manifests, package guide.
  const help: string[] = [];
  help.push(...listFilesUnder(join(ROOT, 'base', 'crates', 'engine', 'src', 'builtin_data')));
  help.push(...listFilesUnder(join(ROOT, 'base', '.contexture', 'modules')));
  help.push(join(ROOT, 'base', '.contexture', 'storage', 'README.md'));
  for (const ext of readdirSync(join(ROOT, 'extensions'))) {
    const extRoot = join(ROOT, 'extensions', ext);
    const readme = join(extRoot, 'README.md');
    if (existsSync(readme)) help.push(readme);
    const mods = join(extRoot, '.contexture', 'extensions', 'modules');
    if (!existsSync(mods)) continue;
    for (const mod of readdirSync(mods)) {
      const modRoot = join(mods, mod);
      for (const name of ['README.md', 'module', 'data']) {
        const f = join(modRoot, name);
        if (existsSync(f)) help.push(f);
      }
      help.push(...listFilesUnder(join(modRoot, 'help')));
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
    if (rel.endsWith('/laws') || rel === 'base/AGENTS.md') return false;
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
      rust.push(...listFilesUnder(join(crates, crate, 'src')).filter((f) => extname(f) === '.rs'));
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

function isLaneAllowed(line: string): boolean {
  if (/ctx unit load\b/.test(line)) return true;
  // Statements that the flag is absent from every act but load are the rule itself.
  if (/no flag on any other act|leaves every act but load|on load only|operand of ctx unit load only|--lane is no flag|no other act takes|only on load|--lane=.*only as/i.test(line)) {
    return true;
  }
  // Implementation lines that only name the flag while serving load.
  if (/ctx unit/.test(line)) return false;
  if (/--lane/.test(line) && /\bload\b/.test(line)) return true;
  // A bare flag mention without any ctx unit command on the line is not an act.
  return !/ctx unit [a-z]/.test(line);
}

function main(): number {
  const { unitHeadings, rhythmHeadings, unitAliases } = readTableSets();
  if (unitHeadings.length !== 37) {
    console.error(`text-census: expected 37 ctx unit canonical headings in commands.md, found ${unitHeadings.length}`);
    return 1;
  }
  if (rhythmHeadings.length !== 5) {
    console.error(`text-census: expected 5 ctx rhythm canonical headings in commands.md, found ${rhythmHeadings.length}`);
    return 1;
  }
  const allowedUnit = new Set<string>(['help']);
  for (const h of unitHeadings) allowedUnit.add(h.split(/\s+/)[0]);
  for (const verb of unitAliases) allowedUnit.add(verb);
  const allowedRhythm = new Set<string>(['help']);
  for (const h of rhythmHeadings) allowedRhythm.add(h.split(/\s+/)[0]);

  const areas = collectAreas();
  const stats: Record<string, AreaStats> = {};
  const violations: Violation[] = [];

  for (const [area, files] of areas) {
    const st: AreaStats = { files: 0, commands: 0, unit: 0, rhythm: 0, removedNames: 0, removedFlags: 0, laneFlags: 0, violations: 0 };
    stats[area] = st;
    for (const file of files) {
      const rel = relative(ROOT, file).replace(/\\/g, '/');
      const raw = readFileSync(file, 'utf8');
      if (raw.includes('\0')) continue; // binary payload, not shipped text
      const lines = stripHistoricalSections(rel, splitLines(raw));
      st.files++;
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i];
        const lineNo = i + 1;
        const excerpt = line.trim().slice(0, 180);

        // ctx unit verbs
        for (const m of line.matchAll(/\bctx\s+unit\s+([a-z][a-z-]*)/g)) {
          const verb = m[1];
          if (PROSE_WORDS.has(verb) && !REMOVED_UNIT_VERBS.has(verb)) continue;
          st.commands++;
          st.unit++;
          if (REMOVED_UNIT_VERBS.has(verb)) {
            st.removedNames++;
            st.violations++;
            violations.push({ area, file: rel, line: lineNo, category: 'removed-name', text: `ctx unit ${verb}`, excerpt });
          } else if (!allowedUnit.has(verb)) {
            st.violations++;
            violations.push({ area, file: rel, line: lineNo, category: 'unknown-command', text: `ctx unit ${verb}`, excerpt });
          }
        }
        // ctx rhythm verbs
        for (const m of line.matchAll(/\bctx\s+rhythm\s+([a-z][a-z-]*)/g)) {
          const verb = m[1];
          if (PROSE_WORDS.has(verb)) continue;
          st.commands++;
          st.rhythm++;
          if (!allowedRhythm.has(verb)) {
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
        // --lane only on ctx unit load
        for (const _ of line.matchAll(/(?<![A-Za-z0-9_-])--lane\b/g)) {
          if (isLaneAllowed(line)) continue;
          st.laneFlags++;
          st.violations++;
          violations.push({ area, file: rel, line: lineNo, category: 'lane-flag', text: '--lane', excerpt });
        }
      }
    }
  }

  const header = ['area', 'files', 'commands', 'unit', 'rhythm', 'removed-names', 'removed-flags', 'lane-flags', 'violations'];
  const rows = Object.entries(stats).map(([area, s]) => [
    area,
    String(s.files),
    String(s.commands),
    String(s.unit),
    String(s.rhythm),
    String(s.removedNames),
    String(s.removedFlags),
    String(s.laneFlags),
    String(s.violations),
  ]);
  const widths = header.map((h, idx) => Math.max(h.length, ...rows.map((r) => r[idx].length)));
  const fmt = (row: string[]) => row.map((cell, idx) => cell.padEnd(widths[idx])).join('  ');
  console.log(fmt(header));
  console.log(widths.map((w) => '-'.repeat(w)).join('  '));
  for (const row of rows) console.log(fmt(row));

  const totalCommands = Object.values(stats).reduce((a, s) => a + s.commands, 0);
  const totalUnit = Object.values(stats).reduce((a, s) => a + s.unit, 0);
  const totalRhythm = Object.values(stats).reduce((a, s) => a + s.rhythm, 0);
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
  console.log('text-census: clean (zero unknown commands, zero removed names or flags, zero misplaced --lane)');
  return 0;
}

process.exit(main());
