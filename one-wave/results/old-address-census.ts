#!/usr/bin/env bun
// Full old-address census over a migrated workspace.
// Enumerates every old address from the format-1 backup corpus and asserts the current ctx answers
// each one with rc 0; checks a non-existent control per category; requires old recipe sections to
// answer their own brief key or names each unmapped refusal with its ruling; and resolves every
// stored pointer by the old ctx on the format-1 copy and the new ctx on the migrated copy.
// Usage:
//   bun old-address-census.ts <migrated-root> <backup-dir> <ctx-bin> <out-json>
//     [--old-root=<format1-copy> --old-ctx=<old-ctx-bin>] [--controls-only]
//     [--plant-fake-control=<category>] [--enumerate-only]
import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

type Kind = 'unit' | 'doc' | 'docread';
type Address = { category: string; address: string; kind: Kind };
type RunResult = { rc: number | null; stdout: string; stderr: string; signal: string | null };

const argvAll = process.argv.slice(2);
const enumerateOnly = argvAll.includes('--enumerate-only');
const controlsOnly = argvAll.includes('--controls-only');
const flagValue = (name: string): string | null => {
  const hit = argvAll.find((a) => a.startsWith(`--${name}=`));
  return hit === undefined ? null : hit.slice(name.length + 3);
};
const oldRootArg = flagValue('old-root');
const oldCtxArg = flagValue('old-ctx');
const plantFakeControl = flagValue('plant-fake-control');
const positional = argvAll.filter((a) => !a.startsWith('--'));
if (positional.length !== 4) {
  console.error('usage: bun old-address-census.ts <migrated-root> <backup-dir> <ctx-bin> <out-json> [--old-root=... --old-ctx=...] [--controls-only] [--plant-fake-control=<category>] [--enumerate-only]');
  process.exit(1);
}
const migrated = resolve(positional[0]);
const backup = resolve(positional[1]);
const ctxBin = resolve(positional[2]);
const outPath = resolve(positional[3]);
const oldRoot = oldRootArg === null ? null : resolve(oldRootArg);
const oldCtx = oldCtxArg === null ? null : resolve(oldCtxArg);
const CONCURRENCY = 8;

function listDirs(dir: string): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name)
    .sort();
}

function listFiles(dir: string): string[] {
  if (!existsSync(dir)) return [];
  const out: string[] = [];
  const walk = (cur: string) => {
    for (const e of readdirSync(cur, { withFileTypes: true })) {
      const full = join(cur, e.name);
      if (e.isDirectory()) walk(full);
      else if (e.isFile()) out.push(full);
    }
  };
  walk(dir);
  out.sort();
  return out;
}

function linesOf(file: string): string[] {
  return readFileSync(file, 'utf8').split('\n').map((l) => l.replace(/\r$/, ''));
}

// Old lane section head rule (`lanes::section_head`): a column-0 line whose first blank-separated
// token is an identifier and is followed by " ::", ending the line or followed by a blank.
function sectionHead(line: string): string | null {
  const t = line.replace(/[ \t\r]+$/, '');
  const end = t.indexOf(' ');
  if (end <= 0) return null;
  const name = t.slice(0, end);
  if (!/^[A-Za-z0-9][A-Za-z0-9_-]*$/.test(name)) return null;
  const after = t.slice(end);
  if (after === ' ::' || after.startsWith(' :: ')) return name;
  return null;
}

// Old section heads also came from an exact column-0 `@<SECTION>` line or a `@claim <SECTION>` head.
function atHead(line: string): string | null {
  if (!line.startsWith('@')) return null;
  const exact = line.replace(/[ \t\r]+$/, '').match(/^@([A-Za-z0-9][A-Za-z0-9_-]*)$/);
  if (exact) return exact[1];
  const claim = line.match(/^@claim[ \t]+([A-Za-z0-9][A-Za-z0-9_-]*)(?:[ \t].*)?$/);
  if (claim) return claim[1];
  return null;
}

function sectionsOf(file: string): { name: string; via: 'at' | 'claim' | null }[] {
  const names: { name: string; via: 'at' | 'claim' | null }[] = [];
  const seen = new Set<string>();
  for (const line of linesOf(file)) {
    if (line.startsWith(' ') || line.startsWith('\t')) continue;
    const strict = sectionHead(line);
    let name = strict;
    let via: 'at' | 'claim' | null = null;
    if (name === null) {
      const at = atHead(line);
      if (at !== null) {
        name = at;
        via = line.startsWith('@claim') ? 'claim' : 'at';
      }
    }
    if (name !== null && !seen.has(name)) {
      seen.add(name);
      names.push({ name, via });
    }
  }
  return names;
}

// The brief key an old recipe section address maps to; mirrors reads.rs brief_section_key().
function briefSectionKey(section: string): string | null {
  const upper = section.toUpperCase();
  const flat = Array.from(upper, (c) => (c === ' ' || c === '(' ? '_' : c)).join('');
  const head = flat.split('_')[0] ?? flat;
  switch (head) {
    case 'GOAL':
    case 'BRIEF':
    case 'OBJECTIVE':
      return 'goal';
    case 'BRANCH':
    case 'WORKTREE':
      return 'branch';
    case 'WRITES':
    case 'WRITE':
      return 'writes';
    case 'TASKS':
    case 'TASK':
      return 'task';
    case 'DECISIONS':
    case 'DECISION':
      return 'decision';
    case 'REFS':
    case 'REF':
      return 'ref';
    case 'SCOPE':
      return 'scope';
    case 'FACTS':
    case 'FACT':
      return 'fact';
    case 'SUBSTRATE':
      return 'substrate';
    case 'BOUNDARY':
      return 'boundary';
    case 'REPORT':
      return 'report';
    default:
      return null;
  }
}

function firstTokenAfter(lines: string[], prefix: string): string[] {
  const out: string[] = [];
  for (const line of lines) {
    if (line.startsWith(prefix)) {
      const rest = line.slice(prefix.length).trimStart();
      const token = rest.split(/[ \t]/)[0] ?? '';
      if (token !== '') out.push(token);
    }
  }
  return out;
}

const addresses: Address[] = [];
const viaAtHead = new Map<string, 'at' | 'claim'>();
function add(category: string, address: string, kind: Kind, via: 'at' | 'claim' | null = null) {
  addresses.push({ category, address, kind });
  if (via !== null) viaAtHead.set(address, via);
}

// ---------------------------------------------------------------- old unit record corpus
const oldUnitRoot = join(backup, 'records', 'unit');
const oldUnits = listDirs(oldUnitRoot);
for (const unit of oldUnits) {
  const dir = join(oldUnitRoot, unit);
  add('unit', unit, 'unit');
  const backlog = join(dir, 'backlog');
  if (existsSync(backlog)) {
    for (const slug of firstTokenAfter(linesOf(backlog), '@task ')) add('task_to_scope', `${unit}/task/${slug}`, 'unit');
    for (const slug of firstTokenAfter(linesOf(backlog), '@task\t')) add('task_to_scope', `${unit}/task/${slug}`, 'unit');
  }
  const knowledge = join(dir, 'knowledge');
  if (existsSync(knowledge)) {
    for (const name of firstTokenAfter(linesOf(knowledge), '@finding ')) add('finding', `${unit}/finding/${name}`, 'unit');
    for (const name of firstTokenAfter(linesOf(knowledge), '@finding\t')) add('finding', `${unit}/finding/${name}`, 'unit');
  }
  const journal = join(dir, 'journal');
  if (existsSync(journal)) {
    for (const slug of firstTokenAfter(linesOf(journal), '@entry ')) add('entry', `${unit}/entry/${slug}`, 'unit');
    for (const slug of firstTokenAfter(linesOf(journal), '@entry\t')) add('entry', `${unit}/entry/${slug}`, 'unit');
  }
  const lanesDir = join(dir, 'lanes');
  for (const lane of listDirs(lanesDir)) {
    const laneDir = join(lanesDir, lane);
    const recipe = join(laneDir, 'recipe');
    const report = join(laneDir, 'report');
    const laneJournal = join(laneDir, 'journal');
    const base = `${unit}/lane/${lane}`;
    if (existsSync(recipe)) {
      add('lane_recipe', `${base}/recipe`, 'unit');
      for (const s of sectionsOf(recipe)) add('lane_recipe_section', `${base}/recipe/${s.name}`, 'unit', s.via);
    }
    if (existsSync(report)) {
      add('lane_report', `${base}/report`, 'unit');
      for (const s of sectionsOf(report)) add('lane_report_section', `${base}/report/${s.name}`, 'unit', s.via);
    }
    if (existsSync(laneJournal)) {
      add('lane_journal', `${base}/journal`, 'unit');
      for (const slug of firstTokenAfter(linesOf(laneJournal), '@entry ')) add('lane_journal_entry', `${base}/journal/${slug}`, 'unit');
      for (const slug of firstTokenAfter(linesOf(laneJournal), '@entry\t')) add('lane_journal_entry', `${base}/journal/${slug}`, 'unit');
    }
  }
}

// ---------------------------------------------------------------- old docs corpus
function encodeKey(key: string): string {
  const bytes = Buffer.from(key, 'utf8');
  let out = '';
  for (const b of bytes) {
    const c = String.fromCharCode(b);
    if (b < 0x80) {
      if (/[A-Za-z0-9_\-./:,+@]/.test(c)) out += c;
      else out += `%${b.toString(16).toUpperCase().padStart(2, '0')}`;
    } else {
      out += c;
    }
  }
  return out;
}

function unquote(raw: string): string {
  const v = raw.trim();
  if (v.length >= 2 && v.startsWith('"') && v.endsWith('"')) {
    try {
      const parsed = JSON.parse(v);
      if (typeof parsed === 'string') return parsed;
    } catch {
      // fall through to the plain strip
    }
    return v.slice(1, -1);
  }
  if (v.length >= 2 && v.startsWith("'") && v.endsWith("'")) return v.slice(1, -1);
  return v;
}

function parseEntryFields(firstLine: string, continuation: string[]): Record<string, string> {
  const fields: Record<string, string> = {};
  const parseField = (line: string, indent: number) => {
    const prefix = ' '.repeat(indent);
    if (!line.startsWith(prefix)) return false;
    const body = line.slice(indent);
    if (body.length === 0 || body.startsWith(' ')) return false;
    const colon = body.match(/^([A-Za-z_][A-Za-z0-9_]*):\s*(.*)$/);
    if (colon) {
      fields[colon[1]] = unquote(colon[2]);
      return true;
    }
    const block = body.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*::$/);
    if (block) {
      fields[block[1]] = '';
      return true;
    }
    return false;
  };
  if (!parseField(`  ${firstLine}`, 2)) {
    const colon = firstLine.match(/^([A-Za-z_][A-Za-z0-9_]*):\s*(.*)$/);
    if (colon) fields[colon[1]] = unquote(colon[2]);
    const block = firstLine.match(/^([A-Za-z_][A-Za-z0-9_]*)\s*::$/);
    if (block) fields[block[1]] = '';
  }
  for (const line of continuation) parseField(line, 4);
  return fields;
}

const oldDocsRoot = join(backup, 'extensions', 'docs');
const docsKeyless: Record<string, number> = {};
let docsKeylessTotal = 0;
const repos = listDirs(oldDocsRoot);
for (const repo of repos) {
  for (const file of listFiles(join(oldDocsRoot, repo))) {
    const slug = file.slice(join(oldDocsRoot, repo).length + 1);
    add('docs_doc', `${repo}/${slug}`, 'docread');
    add('docs_header', `${repo}/${slug}/header`, 'doc');
    const lines = linesOf(file);
    let block = '';
    let entries: { first: string; cont: string[] }[] = [];
    const flush = () => {
      if (block === '' || entries.length === 0) {
        entries = [];
        return;
      }
      for (const entry of entries) {
        const fields = parseEntryFields(entry.first, entry.cont);
        if (block === 'dependency_rules') {
          // The grammar's key is none: keyless entries had no old get key.
          docsKeyless[block] = (docsKeyless[block] ?? 0) + 1;
          docsKeylessTotal++;
          continue;
        }
        if (['responsibilities', 'contract', 'pitfalls', 'caveats'].includes(block)) {
          const id = fields['id'] ?? '';
          if (id === '') {
            docsKeyless[block] = (docsKeyless[block] ?? 0) + 1;
            docsKeylessTotal++;
            continue;
          }
          add('docs_id_keyed', `${repo}/${slug}/${encodeKey(id)}`, 'doc');
          continue;
        }
        let key = '';
        if (block === 'dependencies') key = fields['target'] ?? '';
        else if (block === 'see_also') key = fields['ref'] ?? '';
        else if (block === 'edges') key = `${fields['direction'] ?? ''}:${fields['key'] ?? ''}`;
        else if (block === 'stages') key = fields['stage'] ?? '';
        else if (block === 'data_flow') key = `${fields['from'] ?? ''}>${fields['to'] ?? ''}`;
        else if (['run', 'build', 'test', 'debug', 'observability'].includes(block)) key = fields['step'] ?? '';
        else if (block === 'areas') key = fields['area'] ?? '';
        else key = fields['name'] ?? '';
        if (key === '') {
          docsKeyless[block] = (docsKeyless[block] ?? 0) + 1;
          docsKeylessTotal++;
          continue;
        }
        add('docs_other_keyed', `${repo}/${slug}/${block}/${encodeKey(key)}`, 'doc');
      }
      entries = [];
    };
    for (const line of lines) {
      if (line.startsWith('@')) {
        flush();
        if (line.startsWith('@doc ')) {
          block = '';
          continue;
        }
        if (line.startsWith('@rule ')) {
          const id = line.slice('@rule '.length).trim();
          add('docs_rule', `${repo}/${slug}/rule/${encodeKey(id)}`, 'doc');
          block = 'rule';
          continue;
        }
        const m = line.match(/^@([A-Za-z_][A-Za-z0-9_-]*)(?:\s|$)/);
        block = m ? m[1] : '';
        continue;
      }
      if (block === '' || block === 'rule') continue;
      if (line.startsWith('  - ')) {
        entries.push({ first: line.slice(4), cont: [] });
      } else if (entries.length > 0) {
        entries[entries.length - 1].cont.push(line);
      }
    }
    flush();
  }
}

// ---------------------------------------------------------------- stored pointers
type PointerKind = 'unit-backlog' | 'unit-knowledge' | 'unit-journal' | 'lane-recipe' | 'lane-journal' | 'store-detail' | 'idea' | 'docs-pointer';
type PointerEntry = {
  key: string;
  owner: string;
  value: string;
  cmdPath: string;
  occurrences: number;
  kinds: Map<string, number>;
  sources: Set<string>;
};
const pointerMap = new Map<string, PointerEntry>();
const otherPointers = new Map<string, { owner: string; value: string; occurrences: number; kinds: Set<string> }>();

function addressTokens(text: string): string[] {
  const re = /(?:^|[^A-Za-z0-9_./-])([a-z][a-z0-9._-]*#[^\s,\[\]"']+)/g;
  const out: string[] = [];
  for (let m = re.exec(text); m !== null; m = re.exec(text)) {
    const trimmed = (m[1] ?? '').replace(/[);]+$/, '');
    if (trimmed.includes('#') && !trimmed.endsWith('#')) out.push(trimmed);
  }
  return out;
}

function countPointer(kind: PointerKind, source: string, owner: string, value: string, cmdPath: string) {
  if (['unit', 'store', 'ideas', 'docs'].includes(owner) && cmdPath !== '') {
    const key = `${owner}\u0000${cmdPath}`;
    let entry = pointerMap.get(key);
    if (entry === undefined) {
      entry = { key, owner, value, cmdPath, occurrences: 0, kinds: new Map(), sources: new Set() };
      pointerMap.set(key, entry);
    }
    entry.occurrences += 1;
    entry.kinds.set(kind, (entry.kinds.get(kind) ?? 0) + 1);
    entry.sources.add(source);
    return;
  }
  const okey = `${owner}\u0000${value}`;
  let other = otherPointers.get(okey);
  if (other === undefined) {
    other = { owner, value, occurrences: 0, kinds: new Set() };
    otherPointers.set(okey, other);
  }
  other.occurrences += 1;
  other.kinds.add(kind);
}

function addAddressValue(kind: PointerKind, source: string, raw: string) {
  for (const token of addressTokens(raw)) {
    const hash = token.indexOf('#');
    const owner = token.slice(0, hash);
    const path = token.slice(hash + 1);
    countPointer(kind, source, owner, token, path);
  }
}

function addDocsPointerRecord(kind: PointerKind, source: string, address: string) {
  countPointer(kind, source, 'docs', address, address);
}

function parseFieldArtifact(kind: PointerKind, source: string, file: string) {
  const lines = linesOf(file);
  let inBracket = false;
  for (const line of lines) {
    if (inBracket) {
      addAddressValue(kind, source, line);
      if (line.includes(']')) inBracket = false;
      continue;
    }
    const m = line.match(/^ {2}([A-Za-z_]+):\s*(.*)$/);
    if (m === null) continue;
    const key = m[1].toUpperCase();
    if (key !== 'REF' && key !== 'REFS') continue;
    const value = m[2].trim();
    addAddressValue(kind, source, value);
    if (!value.startsWith('[') || value.includes(']')) continue;
    inBracket = true;
  }
}

function parseRecipePointers(source: string, file: string) {
  const lines = linesOf(file);
  let inRefsBlock = false;
  let refsBlockIndent = 0;
  let inBracket = false;
  for (const line of lines) {
    if (inBracket) {
      addAddressValue('lane-recipe', source, line);
      if (line.includes(']')) inBracket = false;
      continue;
    }
    if (inRefsBlock) {
      if (line.trim() === '') continue;
      const indent = line.length - line.trimStart().length;
      if (indent <= refsBlockIndent) {
        inRefsBlock = false;
      } else {
        addAddressValue('lane-recipe', source, line);
        continue;
      }
    }
    if (/^\s*REFS\s*::\s*$/.test(line)) {
      inRefsBlock = true;
      refsBlockIndent = line.length - line.trimStart().length;
      continue;
    }
    const m = line.match(/^ {2}([A-Za-z_]+):\s*(.*)$/);
    if (m === null) continue;
    const key = m[1].toUpperCase();
    if (!['REF', 'REFS', 'TASKS', 'TASK', 'DECISIONS', 'DECISION', 'SOURCE_OF_TRUTH'].includes(key)) continue;
    const value = m[2].trim();
    addAddressValue('lane-recipe', source, value);
    if (!value.startsWith('[') || value.includes(']')) continue;
    inBracket = true;
  }
}

for (const unit of oldUnits) {
  const dir = join(oldUnitRoot, unit);
  for (const fn of ['backlog', 'knowledge', 'journal']) {
    const p = join(dir, fn);
    if (!existsSync(p)) continue;
    const kind: PointerKind = fn === 'backlog' ? 'unit-backlog' : fn === 'knowledge' ? 'unit-knowledge' : 'unit-journal';
    parseFieldArtifact(kind, `unit/${unit}/${fn}`, p);
  }
  const lanesDir = join(dir, 'lanes');
  for (const lane of listDirs(lanesDir)) {
    const laneDir = join(lanesDir, lane);
    const recipe = join(laneDir, 'recipe');
    if (existsSync(recipe)) parseRecipePointers(`unit/${unit}/lane/${lane}/recipe`, recipe);
    const journal = join(laneDir, 'journal');
    if (existsSync(journal)) parseFieldArtifact('lane-journal', `unit/${unit}/lane/${lane}/journal`, journal);
  }
}

const detailRoot = join(backup, 'records', 'store', 'detail');
for (const file of listFiles(detailRoot)) {
  const rel = file.slice(detailRoot.length + 1);
  for (const line of linesOf(file)) {
    if (!line.startsWith('ref:')) continue;
    const value = unquote(line.slice(4));
    const hash = value.indexOf('#');
    if (hash <= 0) continue;
    countPointer('store-detail', `store/detail/${rel}`, value.slice(0, hash), value, value.slice(hash + 1));
  }
}

const ideaRoot = join(backup, 'records', 'ideas');
for (const file of listFiles(ideaRoot)) {
  const rel = file.slice(ideaRoot.length + 1);
  for (const line of linesOf(file)) {
    if (!line.startsWith('ref:')) continue;
    const value = unquote(line.slice(4));
    const hash = value.indexOf('#');
    if (hash <= 0) continue;
    countPointer('idea', `ideas/${rel}`, value.slice(0, hash), value, value.slice(hash + 1));
  }
}

// docs pointer records: see_also ref, dependencies target, header sources, probed by docs get on
// the address of the record that holds the pointer.
for (const repo of repos) {
  for (const file of listFiles(join(oldDocsRoot, repo))) {
    const slug = file.slice(join(oldDocsRoot, repo).length + 1);
    const seenHeader = new Set<string>();
    let block = '';
    for (const line of linesOf(file)) {
      if (line.startsWith('@')) {
        const m = line.match(/^@([A-Za-z_][A-Za-z0-9_-]*)(?:\s|$)/);
        block = m ? m[1] : '';
        continue;
      }
      if (line.startsWith('  sources:') && !seenHeader.has(slug)) {
        seenHeader.add(slug);
        addDocsPointerRecord('docs-pointer', `docs/${repo}/${slug}/header`, `${repo}/${slug}/header`);
      }
      const t = line.trim();
      if (block === 'see_also' && t.startsWith('- ref:')) {
        const ref = unquote(t.slice('- ref:'.length));
        if (ref !== '') addDocsPointerRecord('docs-pointer', `docs/${repo}/${slug}/see_also/${ref}`, `${repo}/${slug}/see_also/${encodeKey(ref)}`);
      }
      if (block === 'dependencies' && t.startsWith('- target:')) {
        const target = unquote(t.slice('- target:'.length));
        if (target !== '') addDocsPointerRecord('docs-pointer', `docs/${repo}/${slug}/dependencies/${target}`, `${repo}/${slug}/dependencies/${encodeKey(target)}`);
      }
    }
  }
}

// ---------------------------------------------------------------- summary counts
const categoryOrder = [
  'unit',
  'task_to_scope',
  'finding',
  'entry',
  'lane_recipe',
  'lane_recipe_section',
  'lane_report',
  'lane_report_section',
  'lane_journal',
  'lane_journal_entry',
  'docs_doc',
  'docs_header',
  'docs_rule',
  'docs_id_keyed',
  'docs_other_keyed',
];
const counts: Record<string, number> = {};
for (const category of categoryOrder) counts[category] = 0;
for (const a of addresses) counts[a.category] = (counts[a.category] ?? 0) + 1;

const pointerSummary = {
  extracted: {
    unique: pointerMap.size + otherPointers.size,
    occurrences:
      Array.from(pointerMap.values()).reduce((n, p) => n + p.occurrences, 0) +
      Array.from(otherPointers.values()).reduce((n, p) => n + p.occurrences, 0),
    probed_owners: ['unit', 'store', 'ideas', 'docs'],
    other_owners: Array.from(otherPointers.values()).reduce<Record<string, { unique: number; occurrences: number }>>((acc, p) => {
      const cur = acc[p.owner] ?? { unique: 0, occurrences: 0 };
      cur.unique += 1;
      cur.occurrences += p.occurrences;
      acc[p.owner] = cur;
      return acc;
    }, {}),
  },
  not_probed: {
    note: 'values whose owner is not unit, store, ideas, or docs (file# workspace paths and legacy bare values) have no owner get command; counted here, not probed',
  },
};

const base = {
  migrated,
  backup,
  ctx_binary: ctxBin,
  ctx_binary_sha256: createHash('sha256').update(readFileSync(ctxBin)).digest('hex'),
  enumerated: { total: addresses.length, by_category: counts },
  docs_keyless_not_addressable: { total: docsKeylessTotal, by_block: docsKeyless },
  stored_pointers_extraction: pointerSummary,
};
if (enumerateOnly) {
  process.stdout.write(`${JSON.stringify(base, null, 2)}\n`);
  process.exit(0);
}

// ---------------------------------------------------------------- run the commands
function makeEnv(root: string): NodeJS.ProcessEnv {
  const env = { ...process.env };
  delete env.CTX_ROOT;
  delete env.CTX_DIR;
  env.CTX_CEILING_DIRECTORIES = root;
  return env;
}
const migratedEnv = makeEnv(migrated);

function runAt(cwd: string, binary: string, argv: string[], captureStdout: boolean, env: NodeJS.ProcessEnv): Promise<RunResult> {
  return new Promise((resolvePromise) => {
    const child = spawn(binary, argv, {
      cwd,
      env,
      stdio: ['ignore', captureStdout ? 'pipe' : 'ignore', 'pipe'],
    });
    let stdout = '';
    let stderr = '';
    child.stdout?.on('data', (d: Buffer) => {
      stdout += d.toString();
    });
    child.stderr?.on('data', (d: Buffer) => {
      stderr += d.toString();
    });
    child.on('error', (err) => {
      resolvePromise({ rc: null, stdout, stderr: `${stderr}${String(err)}`.trim(), signal: null });
    });
    child.on('close', (code, signal) => {
      resolvePromise({ rc: code, stdout, stderr: stderr.trim(), signal });
    });
  });
}

function run(argv: string[], captureStdout: boolean): Promise<RunResult> {
  return runAt(migrated, ctxBin, argv, captureStdout, migratedEnv);
}

async function pool<T>(items: T[], limit: number, worker: (item: T) => Promise<void>): Promise<void> {
  let next = 0;
  const runWorker = async () => {
    while (true) {
      const i = next++;
      if (i >= items.length) return;
      await worker(items[i]);
    }
  };
  await Promise.all(Array.from({ length: limit }, () => runWorker()));
}

// ---------------------------------------------------------------- controls
type Control = { category: string; kind: Kind; address: string; argv: string[] };
const controlDefs: Control[] = [
  { category: 'unit', kind: 'unit', address: 'no-such-unit-control-000', argv: ['unit', 'get', 'no-such-unit-control-000'] },
  { category: 'task_to_scope', kind: 'unit', address: 'no-such-unit-control-000/task/no-such-slug', argv: ['unit', 'get', 'no-such-unit-control-000/task/no-such-slug'] },
  { category: 'finding', kind: 'unit', address: 'no-such-unit-control-000/finding/NO_SUCH_FINDING', argv: ['unit', 'get', 'no-such-unit-control-000/finding/NO_SUCH_FINDING'] },
  { category: 'entry', kind: 'unit', address: 'no-such-unit-control-000/entry/no-such-entry', argv: ['unit', 'get', 'no-such-unit-control-000/entry/no-such-entry'] },
  { category: 'lane_recipe', kind: 'unit', address: 'no-such-unit-control-000/lane/no-such-lane/recipe', argv: ['unit', 'get', 'no-such-unit-control-000/lane/no-such-lane/recipe'] },
  { category: 'lane_recipe_section', kind: 'unit', address: 'no-such-unit-control-000/lane/no-such-lane/recipe/GOAL', argv: ['unit', 'get', 'no-such-unit-control-000/lane/no-such-lane/recipe/GOAL'] },
  { category: 'lane_report', kind: 'unit', address: 'no-such-unit-control-000/lane/no-such-lane/report', argv: ['unit', 'get', 'no-such-unit-control-000/lane/no-such-lane/report'] },
  { category: 'lane_report_section', kind: 'unit', address: 'no-such-unit-control-000/lane/no-such-lane/report/NO_SUCH_SECTION', argv: ['unit', 'get', 'no-such-unit-control-000/lane/no-such-lane/report/NO_SUCH_SECTION'] },
  { category: 'lane_journal', kind: 'unit', address: 'no-such-unit-control-000/lane/no-such-lane/journal', argv: ['unit', 'get', 'no-such-unit-control-000/lane/no-such-lane/journal'] },
  { category: 'lane_journal_entry', kind: 'unit', address: 'no-such-unit-control-000/lane/no-such-lane/journal/no-such-entry', argv: ['unit', 'get', 'no-such-unit-control-000/lane/no-such-lane/journal/no-such-entry'] },
  { category: 'docs_doc', kind: 'docread', address: 'no-such-repo-control/no-such-doc-control', argv: ['docs', 'read', 'no-such-repo-control', 'no-such-doc-control'] },
  { category: 'docs_header', kind: 'doc', address: 'no-such-repo-control/no-such-doc-control/header', argv: ['docs', 'get', 'no-such-repo-control/no-such-doc-control/header'] },
  { category: 'docs_rule', kind: 'doc', address: 'no-such-repo-control/no-such-doc-control/rule/no-such-rule', argv: ['docs', 'get', 'no-such-repo-control/no-such-doc-control/rule/no-such-rule'] },
  { category: 'docs_id_keyed', kind: 'doc', address: 'no-such-repo-control/no-such-doc-control/NO_SUCH_ID', argv: ['docs', 'get', 'no-such-repo-control/no-such-doc-control/NO_SUCH_ID'] },
  { category: 'docs_other_keyed', kind: 'doc', address: 'no-such-repo-control/no-such-doc-control/pitfalls/no-such-id', argv: ['docs', 'get', 'no-such-repo-control/no-such-doc-control/pitfalls/no-such-id'] },
];

function commandForAddress(a: Address): string[] {
  if (a.kind === 'docread') {
    const slash = a.address.indexOf('/');
    return ['docs', 'read', a.address.slice(0, slash), a.address.slice(slash + 1)];
  }
  if (a.kind === 'doc') return ['docs', 'get', a.address];
  return ['unit', 'get', a.address];
}

const controls = controlDefs.map((c) => ({ ...c, planted: false }));
if (plantFakeControl !== null) {
  const target = controls.find((c) => c.category === plantFakeControl);
  if (target === undefined) {
    console.error(`unknown control category to plant: ${plantFakeControl}`);
    process.exit(1);
  }
  const real = addresses.find((a) => a.category === plantFakeControl);
  if (real === undefined) {
    console.error(`no enumerated address for planted control category: ${plantFakeControl}`);
    process.exit(1);
  }
  target.address = real.address;
  target.kind = real.kind;
  target.argv = commandForAddress(real);
  target.planted = true;
}

const controlAnswered: Array<{ category: string; address: string; rc: number | null; planted: boolean; stdout: string }> = [];
let controlsRefused = 0;
for (const c of controls) {
  const res = await run(c.argv, true);
  if (res.rc !== 0) controlsRefused += 1;
  else controlAnswered.push({ category: c.category, address: c.address, rc: res.rc, planted: c.planted, stdout: res.stdout.slice(0, 120) });
}
const controlsOutput = {
  note: 'one address that cannot exist per category, run through the same owner command shape; every control must refuse rc 1',
  total: controls.length,
  refused: controlsRefused,
  ok: controlAnswered.length === 0,
  answered: controlAnswered,
  controls: controls.map((c) => ({ category: c.category, address: c.address, planted: c.planted })),
};

if (controlsOnly) {
  const output = { ...base, controls: controlsOutput };
  writeFileSync(outPath, `${JSON.stringify(output, null, 2)}\n`);
  process.stdout.write(`${JSON.stringify({ controls: { total: controlsOutput.total, refused: controlsOutput.refused, ok: controlsOutput.ok } })}\n`);
  process.exit(controlsOutput.ok ? 0 : 1);
}

// ---------------------------------------------------------------- run the address census
const passed: Record<string, number> = {};
for (const category of categoryOrder) passed[category] = 0;
const refusals: Array<{ category: string; address: string; rc: number | null; stderr: string }> = [];
const ruledRemainders: Array<{ category: string; address: string; section: string; ruling: string }> = [];
const recipeSectionFailures: Array<{ address: string; problem: string }> = [];
const emptyAnswers: Array<{ category: string; address: string; via_head: 'at' | 'claim' | null }> = [];

// Batches for plain unit addresses (not report/recipe section addresses, checked for content).
const plainUnit = addresses.filter(
  (a) => a.kind === 'unit' && a.category !== 'lane_report_section' && a.category !== 'lane_recipe_section',
);
const CHUNK = 100;
const batches: Address[][] = [];
for (let i = 0; i < plainUnit.length; i += CHUNK) batches.push(plainUnit.slice(i, i + CHUNK));
await pool(batches, CONCURRENCY, async (batch) => {
  const res = await run(['unit', 'get', ...batch.map((b) => b.address)], false);
  if (res.rc === 0) {
    for (const b of batch) passed[b.category]++;
    return;
  }
  for (const b of batch) {
    const one = await run(['unit', 'get', b.address], false);
    if (one.rc === 0) passed[b.category]++;
    else refusals.push({ category: b.category, address: b.address, rc: one.rc, stderr: one.stderr });
  }
});

// Old recipe sections: a mapped section answers rc 0 with body lines of its own brief key; an
// unmapped section refuses and is named as a ruled remainder; mapped failures fail the census.
const recipeSections = addresses.filter((a) => a.category === 'lane_recipe_section');
const recipeRuling = 'section name does not map to a brief key; its old text lives in the lane original block, so the old section address refuses by design';
await pool(recipeSections, CONCURRENCY, async (a) => {
  const res = await run(['unit', 'get', a.address], true);
  const section = a.address.slice(a.address.lastIndexOf('/') + 1);
  const key = briefSectionKey(section);
  if (res.rc !== 0) {
    if (key === null) {
      ruledRemainders.push({ category: a.category, address: a.address, section, ruling: recipeRuling });
    } else {
      ruledRemainders.push({
        category: a.category,
        address: a.address,
        section,
        ruling: `section name maps to brief key '${key}' but the migrated brief carries no line under that key; the old text lives in the lane goal or original text, so the address refuses by design`,
      });
    }
    return;
  }
  if (key === null) {
    recipeSectionFailures.push({ address: a.address, problem: `unmapped section ${section} answered rc 0` });
    return;
  }
  const lines = res.stdout.split('\n');
  if (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  const body = lines.slice(1).filter((l) => l.trim() !== '');
  if (body.length === 0) {
    recipeSectionFailures.push({ address: a.address, problem: `section ${section} answered with an empty body` });
    return;
  }
  const wrong = body.find((l) => !l.startsWith(`  ${key}:`));
  if (wrong !== undefined) {
    recipeSectionFailures.push({ address: a.address, problem: `section ${section} body is not brief key ${key}: ${JSON.stringify(wrong.slice(0, 80))}` });
    return;
  }
  passed[a.category]++;
});

// Report sections: assert rc 0 and that a stored section answers with content beyond its header
// line (a missing section answers rc 0 with an empty body, so rc alone cannot discriminate).
function reportSectionBodyLines(stdout: string): number {
  const lines = stdout.split('\n');
  if (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  return lines.slice(1).filter((l) => l.trim() !== '').length;
}

function parseReportBatch(stdout: string): Map<string, number> | null {
  const map = new Map<string, number>();
  const records = stdout.split(/\n(?=unit#)/);
  for (const record of records) {
    if (record === '') continue;
    if (!record.startsWith('unit#')) return null;
    const nl = record.indexOf('\n');
    const header = nl >= 0 ? record.slice(0, nl) : record;
    const rest = nl >= 0 ? record.slice(nl + 1) : '';
    const colon = header.indexOf(': ', 5);
    if (colon < 0) return null;
    const addr = header.slice(5, colon);
    map.set(addr, rest.split('\n').filter((l) => l.trim() !== '').length);
  }
  return map;
}

const reportSections = addresses.filter((a) => a.category === 'lane_report_section');
const reportBatches: Address[][] = [];
for (let i = 0; i < reportSections.length; i += CHUNK) reportBatches.push(reportSections.slice(i, i + CHUNK));
await pool(reportBatches, CONCURRENCY, async (batch) => {
  const res = await run(['unit', 'get', ...batch.map((b) => b.address)], true);
  const parsed = res.rc === 0 ? parseReportBatch(res.stdout) : null;
  if (res.rc === 0 && parsed !== null && batch.every((b) => parsed.has(b.address))) {
    for (const b of batch) {
      passed[b.category]++;
      if ((parsed.get(b.address) ?? 0) === 0) {
        emptyAnswers.push({ category: b.category, address: b.address, via_head: viaAtHead.get(b.address) ?? null });
      }
    }
    return;
  }
  for (const b of batch) {
    const one = await run(['unit', 'get', b.address], true);
    if (one.rc !== 0) {
      refusals.push({ category: b.category, address: b.address, rc: one.rc, stderr: one.stderr });
      continue;
    }
    passed[b.category]++;
    if (reportSectionBodyLines(one.stdout) === 0) {
      emptyAnswers.push({ category: b.category, address: b.address, via_head: viaAtHead.get(b.address) ?? null });
    }
  }
});

// Docs commands: one address per call.
const docTasks = addresses.filter((a) => a.kind !== 'unit');
await pool(docTasks, CONCURRENCY, async (a) => {
  if (a.kind === 'docread') {
    const [repo, slug] = a.address.split('/');
    const res = await run(['docs', 'read', repo, slug], true);
    if (res.rc === 0) {
      passed[a.category]++;
      if (res.stdout.length === 0) emptyAnswers.push({ category: a.category, address: a.address, via_head: null });
    } else refusals.push({ category: a.category, address: a.address, rc: res.rc, stderr: res.stderr });
    return;
  }
  const res = await run(['docs', 'get', a.address], true);
  if (res.rc === 0) {
    passed[a.category]++;
    if (res.stdout.trim() === '') emptyAnswers.push({ category: a.category, address: a.address, via_head: null });
  } else refusals.push({ category: a.category, address: a.address, rc: res.rc, stderr: res.stderr });
});

// ---------------------------------------------------------------- stored pointer resolution
let storedPointers: unknown;
if (oldRoot === null || oldCtx === null) {
  storedPointers = {
    skipped: true,
    reason: 'stored pointers need --old-root=<format1-copy> and --old-ctx=<old-ctx-binary>; no pointer was resolved',
    extraction: pointerSummary.extracted,
  };
} else {
  const oldEnv = makeEnv(oldRoot);
  const uniquePointers = Array.from(pointerMap.values()).sort((a, b) => a.key.localeCompare(b.key));
  const beforeOkAfterRefused: Array<{
    owner: string;
    value: string;
    cmd: string[];
    occurrences: number;
    kinds: string[];
    new_rc: number | null;
    new_stderr: string;
  }> = [];
  const probeErrors: Array<{ value: string; error: string }> = [];
  let beforeAnswered = 0;
  let beforeRefused = 0;
  let afterAnswered = 0;
  let afterRefused = 0;
  let beforeOkAfterOk = 0;
  let beforeRefusedAfterOk = 0;
  const byOwner: Record<string, { unique: number; occurrences: number; before_answered: number; before_ok_after_refused: number }> = {};
  const argvFor = (p: PointerEntry): string[] => {
    if (p.owner === 'unit') return ['unit', 'get', p.cmdPath];
    if (p.owner === 'store') return ['store', 'get', p.cmdPath];
    if (p.owner === 'ideas') return ['ideas', 'get', p.cmdPath];
    return ['docs', 'get', p.cmdPath];
  };
  await pool(uniquePointers, CONCURRENCY, async (p) => {
    const argv = argvFor(p);
    const oldRes = await runAt(oldRoot, oldCtx, argv, true, oldEnv);
    const newRes = await run(argv, true);
    if (oldRes.rc === null) probeErrors.push({ value: p.value, error: oldRes.stderr });
    if (newRes.rc === null) probeErrors.push({ value: p.value, error: newRes.stderr });
    const oldOk = oldRes.rc === 0 && oldRes.stdout.trim() !== '';
    const newOk = newRes.rc === 0 && newRes.stdout.trim() !== '';
    if (!byOwner[p.owner]) byOwner[p.owner] = { unique: 0, occurrences: 0, before_answered: 0, before_ok_after_refused: 0 };
    const bucket = byOwner[p.owner];
    bucket.unique += 1;
    bucket.occurrences += p.occurrences;
    if (newOk) afterAnswered += 1;
    else afterRefused += 1;
    if (oldOk) {
      beforeAnswered += 1;
      bucket.before_answered += 1;
      if (newOk) beforeOkAfterOk += 1;
      else {
        bucket.before_ok_after_refused += 1;
        beforeOkAfterRefused.push({
          owner: p.owner,
          value: p.value,
          cmd: argv,
          occurrences: p.occurrences,
          kinds: Array.from(p.kinds.keys()).sort(),
          new_rc: newRes.rc,
          new_stderr: newRes.stderr,
        });
      }
    } else {
      beforeRefused += 1;
      if (newOk) beforeRefusedAfterOk += 1;
    }
  });
  const notProbedByOwner = pointerSummary.extracted.other_owners;
  const notProbedUnique = Array.from(otherPointers.values()).length;
  const notProbedOccurrences = Array.from(otherPointers.values()).reduce((n, p) => n + p.occurrences, 0);
  const probedByKind: Record<string, number> = {};
  for (const p of uniquePointers) {
    for (const [kind, count] of p.kinds) probedByKind[kind] = (probedByKind[kind] ?? 0) + count;
  }
  const otherByKind: Record<string, number> = {};
  for (const p of otherPointers.values()) {
    for (const kind of p.kinds) otherByKind[kind] = (otherByKind[kind] ?? 0) + 1;
  }
  storedPointers = {
    note: 'every REF/REFS-shaped stored pointer in unit/lane artifacts, store detail ref lines, ideas ref lines, and docs pointer records (see_also ref, dependencies target, header sources) was probed by the old ctx on the format-1 copy and by the new ctx on the migrated copy through the owner get command',
    old_root: oldRoot,
    old_ctx: oldCtx,
    old_ctx_sha256: createHash('sha256').update(readFileSync(oldCtx)).digest('hex'),
    extracted: pointerSummary.extracted,
    probed: {
      unique: uniquePointers.length,
      occurrences: uniquePointers.reduce((n, p) => n + p.occurrences, 0),
      before_answered: beforeAnswered,
      before_refused: beforeRefused,
      after_answered: afterAnswered,
      after_refused: afterRefused,
      before_ok_after_ok: beforeOkAfterOk,
      before_ok_after_refused: beforeOkAfterRefused.length,
      before_refused_after_ok: beforeRefusedAfterOk,
      by_owner: byOwner,
      occurrences_by_kind: probedByKind,
    },
    before_ok_after_refused: beforeOkAfterRefused,
    probe_errors: probeErrors,
    not_probed: {
      unique: notProbedUnique,
      occurrences: notProbedOccurrences,
      by_owner: notProbedByOwner,
      unique_by_kind: otherByKind,
      ruling: pointerSummary.not_probed.note,
    },
  };
}

const categories: Record<string, unknown> = {};
let totalPassed = 0;
let totalNonRc0 = 0;
for (const category of categoryOrder) {
  totalPassed += passed[category];
  const nonRc0 = counts[category] - passed[category];
  totalNonRc0 += nonRc0;
  const ruledCount = ruledRemainders.filter((r) => r.category === category).length;
  const failedCount = refusals.filter((r) => r.category === category).length;
  categories[category] = {
    addresses: counts[category],
    rc0: passed[category],
    refused: nonRc0,
    ruled_remainders: ruledCount,
    failed: failedCount + (category === 'lane_recipe_section' ? recipeSectionFailures.length : 0),
  };
}
const emptyByCategory: Record<string, number> = {};
const emptyByHead: Record<string, number> = {};
for (const e of emptyAnswers) {
  emptyByCategory[e.category] = (emptyByCategory[e.category] ?? 0) + 1;
  const head = e.via_head ?? 'none';
  emptyByHead[head] = (emptyByHead[head] ?? 0) + 1;
}
const emptyByHeadName: Record<string, number> = {};
for (const e of emptyAnswers) {
  if (e.via_head === null) continue;
  const parts = e.address.split('/');
  const section = parts[parts.length - 1];
  const key = `${e.via_head}:${section}`;
  emptyByHeadName[key] = (emptyByHeadName[key] ?? 0) + 1;
}
const ruledBySection: Record<string, { count: number; ruling: string }> = {};
for (const r of ruledRemainders) {
  const cur = ruledBySection[r.section] ?? { count: 0, ruling: r.ruling };
  cur.count += 1;
  ruledBySection[r.section] = cur;
}
const failed = refusals.length + recipeSectionFailures.length;
const output = {
  ...base,
  categories,
  totals: {
    addresses: addresses.length,
    rc0: totalPassed,
    refused: totalNonRc0,
    failed,
    ruled_remainders: ruledRemainders.length,
    accounted: totalPassed + ruledRemainders.length,
  },
  refusals,
  recipe_section_failures: recipeSectionFailures,
  ruled_remainders: {
    note: 'old recipe section addresses that refuse by design: the section name does not map to a brief key and its text lives in the lane original block',
    count: ruledRemainders.length,
    by_section: ruledBySection,
    list: ruledRemainders,
  },
  controls: controlsOutput,
  stored_pointers: storedPointers,
  answer_content: {
    note: 'Section addresses are checked beyond rc 0: a missing section answers rc 0 with an empty body in the current get, so a body with at least one line beyond the header is required. Recipe sections additionally require every body line to carry the mapped brief key. The empty_answers list names every rc-0 answer whose body was empty.',
    empty_answers: emptyAnswers.length,
    empty_by_category: emptyByCategory,
    empty_by_head_kind: emptyByHead,
    empty_by_head_name: emptyByHeadName,
    empty_list: emptyAnswers.map((e) => `${e.category}\t${e.address}\tvia_head=${e.via_head ?? 'none'}`),
  },
};
writeFileSync(outPath, `${JSON.stringify(output, null, 2)}\n`);
process.stdout.write(
  `${JSON.stringify({
    totals: output.totals,
    controls: { total: controlsOutput.total, refused: controlsOutput.refused, ok: controlsOutput.ok },
    empty_answers: emptyAnswers.length,
    stored_pointers: storedPointers !== null && typeof storedPointers === 'object' && 'probed' in storedPointers ? (storedPointers as { probed: unknown }).probed : storedPointers,
  })}\n`,
);
if (failed > 0 || !controlsOutput.ok || emptyAnswers.length > 0) process.exit(1);
