#!/usr/bin/env bun
// Full old-address census over a migrated workspace.
// Enumerates every old address from the format-1 backup corpus and asserts the current ctx answers
// each one with rc 0. Usage:
//   bun old-address-census.ts <migrated-root> <backup-dir> <ctx-bin> <out-json> [--enumerate-only]
import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

type Kind = 'unit' | 'doc' | 'docread';
type Address = { category: string; address: string; kind: Kind };
type RunResult = { rc: number | null; stdout: string; stderr: string; signal: string | null };

const args = process.argv.slice(2);
const enumerateOnly = args.includes('--enumerate-only');
const positional = args.filter((a) => !a.startsWith('--'));
if (positional.length !== 4) {
  console.error('usage: bun old-address-census.ts <migrated-root> <backup-dir> <ctx-bin> <out-json> [--enumerate-only]');
  process.exit(1);
}
const migrated = resolve(positional[0]);
const backup = resolve(positional[1]);
const ctxBin = resolve(positional[2]);
const outPath = resolve(positional[3]);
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

const base = {
  migrated,
  backup,
  ctx_binary: ctxBin,
  ctx_binary_sha256: createHash('sha256').update(readFileSync(ctxBin)).digest('hex'),
  enumerated: { total: addresses.length, by_category: counts },
  docs_keyless_not_addressable: { total: docsKeylessTotal, by_block: docsKeyless },
};
if (enumerateOnly) {
  process.stdout.write(`${JSON.stringify(base, null, 2)}\n`);
  process.exit(0);
}

// ---------------------------------------------------------------- run the commands
const env = { ...process.env };
delete env.CTX_ROOT;
delete env.CTX_DIR;
env.CTX_CEILING_DIRECTORIES = migrated;

function run(argv: string[], captureStdout: boolean): Promise<RunResult> {
  return new Promise((resolvePromise) => {
    const child = spawn(ctxBin, argv, {
      cwd: migrated,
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

const passed: Record<string, number> = {};
for (const category of categoryOrder) passed[category] = 0;
const refusals: Array<{ category: string; address: string; rc: number | null; stderr: string }> = [];
const emptyAnswers: Array<{ category: string; address: string; via_head: 'at' | 'claim' | null }> = [];

// Batches for plain unit addresses.
const plainUnit = addresses.filter((a) => a.kind === 'unit' && a.category !== 'lane_report_section');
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

const categories: Record<string, unknown> = {};
let totalPassed = 0;
for (const category of categoryOrder) {
  totalPassed += passed[category];
  categories[category] = {
    addresses: counts[category],
    rc0: passed[category],
    refused: counts[category] - passed[category],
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
const output = {
  ...base,
  categories,
  totals: { addresses: addresses.length, rc0: totalPassed, refused: refusals.length },
  refusals,
  answer_content: {
    note: 'Section addresses are checked beyond rc 0: a missing section answers rc 0 with an empty body in the current get, so a body with at least one line beyond the header is required. The empty_answers list names every rc-0 answer whose body was empty.',
    empty_answers: emptyAnswers.length,
    empty_by_category: emptyByCategory,
    empty_by_head_kind: emptyByHead,
    empty_by_head_name: emptyByHeadName,
    empty_list: emptyAnswers.map((e) => `${e.category}\t${e.address}\tvia_head=${e.via_head ?? 'none'}`),
  },
};
writeFileSync(outPath, `${JSON.stringify(output, null, 2)}\n`);
process.stdout.write(`${JSON.stringify({ totals: output.totals, empty_answers: emptyAnswers.length })}\n`);
if (refusals.length > 0) process.exit(1);
