#!/usr/bin/env bun
// Read-only census of every evidence symbol of the twelve corpus drafts against the source.
// Usage (from the branch worktree root):
//   bun one-wave/evidence-symbols.ts [<repo-root>] [--plant=<name>]
//
// The script reads one-wave/drafts/*.md sorted, parses every evidence: field (an inline
// single or double quoted string or a block scalar), splits it on ; and , and keeps tokens
// shaped like an identifier or an A::B path (pure numbers skipped). It walks the code corpus
// (.rs .ts .mts .mjs .js .sh .awk .py .go .toml) under base/, extensions/, harness-plugins/
// and tests/, excluding one-wave/, tests/fixtures/, tests/ledger/, base/.contexture/tmp/,
// target, node_modules and .git, builds one whole-token set (split on non [A-Za-z0-9_]) and
// requires every segment of a token whole (so A::B checks A and B whole).
//
// Output: one "<draft> symbols <n> absent <m>" line per draft with a row
// "<draft>:<line> <token> missing: <segments>" for each absent token, then
// "TOTAL symbols <n> absent <m> distinct-absent <d> corpus-files <f>".
// Exit 0 when absent is 0, 1 when any token is absent. --plant=<name> adds one synthetic
// absent token, prints "PLANT <name> absent (null check reads red)" and exits 1.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { extname, join, relative, resolve } from 'node:path';

const CODE_EXTENSIONS = new Set([
  '.rs',
  '.ts',
  '.mts',
  '.mjs',
  '.js',
  '.sh',
  '.awk',
  '.py',
  '.go',
  '.toml',
]);
const CORPUS_ROOTS = ['base', 'extensions', 'harness-plugins', 'tests'];
const EXCLUDED_PREFIXES = ['one-wave', 'tests/fixtures', 'tests/ledger', 'base/.contexture/tmp'];
const EXCLUDED_SEGMENTS = new Set(['target', 'node_modules', '.git']);
const TOKEN_PATTERN = /^[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)*$/;

type EvidenceToken = { line: number; token: string };
type DraftResult = {
  draft: string;
  symbols: number;
  absent: Array<{ line: number; token: string; missing: string[] }>;
};

function parseArgs(argv: string[]): { root: string; plant: string | null } {
  let root = '';
  let plant: string | null = null;
  for (const arg of argv) {
    if (arg.startsWith('--plant=')) {
      plant = arg.slice('--plant='.length);
      if (!plant) throw new Error('--plant needs a name');
    } else if (arg.startsWith('--')) {
      throw new Error(`unknown option ${arg}`);
    } else if (!root) {
      root = arg;
    } else {
      throw new Error(`unexpected argument ${arg}`);
    }
  }
  const fallback = resolve(import.meta.dir, '..');
  return { root: root ? resolve(root) : fallback, plant };
}

function excluded(rel: string): boolean {
  const segments = rel.split('/');
  if (segments.some((s) => EXCLUDED_SEGMENTS.has(s))) return true;
  return EXCLUDED_PREFIXES.some((prefix) => rel === prefix || rel.startsWith(`${prefix}/`));
}

function walkCorpus(root: string): string[] {
  const files: string[] = [];
  const visit = (dir: string): void => {
    let entries: string[];
    try {
      entries = readdirSync(dir).sort();
    } catch {
      return;
    }
    for (const name of entries) {
      const full = join(dir, name);
      const rel = relative(root, full).split('\\').join('/');
      if (excluded(rel)) continue;
      let st: ReturnType<typeof statSync>;
      try {
        st = statSync(full);
      } catch {
        continue;
      }
      if (st.isDirectory()) {
        visit(full);
      } else if (st.isFile() && CODE_EXTENSIONS.has(extname(name))) {
        files.push(rel);
      }
    }
  };
  for (const dir of CORPUS_ROOTS) {
    const full = join(root, dir);
    if (existsSync(full)) visit(full);
  }
  return files;
}

function wholeTokens(files: string[], root: string): { tokens: Set<string>; count: number } {
  const tokens = new Set<string>();
  for (const rel of files) {
    const text = readFileSync(join(root, rel), 'utf8');
    for (const match of text.matchAll(/[A-Za-z0-9_]+/g)) {
      tokens.add(match[0]);
    }
  }
  return { tokens, count: files.length };
}

function unescapeQuoted(raw: string): string {
  return raw.replace(/\\(["'\\])/g, '$1');
}

// Parse the evidence fields of one draft, with 1-based line numbers.
function parseEvidenceFields(text: string): EvidenceToken[] {
  const lines = text.split('\n').map((l) => l.replace(/\r$/, ''));
  const out: EvidenceToken[] = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const inline = line.match(/^\s*(?:-\s*)?evidence:\s*(.*)$/);
    if (inline) {
      let value = inline[1].trim();
      if (value.startsWith('::')) {
        // block scalar: body lines indented below, each with its own line number
        let j = i + 1;
        while (j < lines.length && (lines[j].trim() === '' || /^\s+/.test(lines[j]))) {
          if (lines[j].trim() !== '') out.push(...splitEvidence(lines[j].trim(), j + 1));
          j++;
        }
        i = j - 1;
        continue;
      }
      if (
        (value.startsWith('"') && value.endsWith('"')) ||
        (value.startsWith("'") && value.endsWith("'"))
      ) {
        const quote = value[0];
        value = value.slice(1, -1);
        if (quote === '"') {
          // unescape outer-string escapes only; keep the content readable
          value = unescapeQuoted(value);
        }
      }
      out.push(...splitEvidence(value, i + 1));
    }
  }
  return out;
}

function splitEvidence(value: string, line: number): EvidenceToken[] {
  const out: EvidenceToken[] = [];
  for (const piece of value.split(/[;,]/)) {
    const token = piece.trim();
    if (!token) continue;
    if (!TOKEN_PATTERN.test(token)) continue;
    if (/^[0-9]+$/.test(token)) continue;
    out.push({ line, token });
  }
  return out;
}

function main(): number {
  const { root, plant } = parseArgs(process.argv.slice(2));
  const draftsDir = join(root, 'one-wave', 'drafts');
  if (!existsSync(draftsDir)) {
    throw new Error(`no drafts folder at ${draftsDir}`);
  }
  const draftNames = readdirSync(draftsDir)
    .filter((name) => name.endsWith('.md'))
    .sort();
  const corpus = walkCorpus(root);
  const { tokens, count } = wholeTokens(corpus, root);

  const results: DraftResult[] = [];
  const distinctAbsent = new Set<string>();
  let totalSymbols = 0;
  let totalAbsent = 0;
  for (const name of draftNames) {
    const text = readFileSync(join(draftsDir, name), 'utf8');
    const evidence = parseEvidenceFields(text);
    const absent: DraftResult['absent'] = [];
    for (const item of evidence) {
      const missing = item.token.split('::').filter((seg) => !tokens.has(seg));
      if (missing.length > 0) {
        absent.push({ line: item.line, token: item.token, missing });
        distinctAbsent.add(item.token);
      }
    }
    results.push({ draft: name, symbols: evidence.length, absent });
    totalSymbols += evidence.length;
    totalAbsent += absent.length;
  }

  for (const r of results) {
    console.log(`${r.draft} symbols ${r.symbols} absent ${r.absent.length}`);
    for (const a of r.absent) {
      console.log(`${r.draft}:${a.line} ${a.token} missing: ${a.missing.join(', ')}`);
    }
  }

  let planted = false;
  let plantedToken = '';
  if (plant) {
    const missing = plant.split('::').filter((seg) => !tokens.has(seg));
    if (missing.length > 0) {
      planted = true;
      plantedToken = plant;
      totalSymbols += 1;
      totalAbsent += 1;
      distinctAbsent.add(plant);
      console.log(`PLANT ${plant} absent (null check reads red) missing: ${missing.join(', ')}`);
    } else {
      console.log(`PLANT ${plant} reads present: choose a name absent from the corpus`);
      return 2;
    }
  }

  console.log(
    `TOTAL symbols ${totalSymbols} absent ${totalAbsent} distinct-absent ${distinctAbsent.size} corpus-files ${count}`,
  );
  if (planted) return 1;
  return totalAbsent > 0 ? 1 : 0;
}

try {
  process.exit(main());
} catch (err) {
  console.error(`evidence-symbols: ${err instanceof Error ? err.message : String(err)}`);
  process.exit(2);
}
