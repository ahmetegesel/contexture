#!/usr/bin/env bun
// Field-by-field sample: take one of each old item kind from the format 1 migration backup and
// assert every carried field against the migrated format 2 record on the migrated copy. The
// round-two widening adds drawn-across-units and odd-shape cases (legacy STATUS entry, legacy lane
// journal block, MISSION-shape recipe, recipe with hash lines, REPORT/BOUNDARY header text, a
// colon address) and the post-trial ideas get and list reads through the built ctx.
// Usage: bun one-wave/results/step-eight-sample.ts <migrated-root> <backup-dir> [<ctx-bin>]
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

const args = process.argv.slice(2).filter((a) => !a.startsWith('--'));
if (args.length < 2 || args.length > 3) {
  console.error('usage: bun step-eight-sample.ts <migrated-root> <backup-dir> [<ctx-bin>]');
  process.exit(1);
}
const root = resolve(args[0]);
const backup = resolve(args[1]);
const ctxBin = args.length === 3 ? resolve(args[2]) : null;
const drawer = join(root, '.contexture');

let passed = 0;
let failed = 0;
const failures: string[] = [];

function check(caseName: string, field: string, ok: boolean, detail = ''): void {
  if (ok) {
    passed += 1;
    console.log(`PASS ${caseName}: ${field}`);
  } else {
    failed += 1;
    const line = `${caseName}: ${field}${detail === '' ? '' : ` (${detail})`}`;
    failures.push(line);
    console.log(`FAIL ${line}`);
  }
}

function readLines(file: string): string[] {
  return readFileSync(file, 'utf8').replace(/\r\n/g, '\n').split('\n');
}

function trimTrailingBlanks(lines: string[]): string[] {
  const out = [...lines];
  while (out.length > 0 && out.at(-1) === '') out.pop();
  return out;
}

function dedent(lines: string[], n: number): string[] {
  return lines.map((l) => (l.startsWith(' '.repeat(n)) ? l.slice(n) : l));
}

function unquote(raw: string): string {
  const v = raw.trim();
  if (v.length >= 2 && v.startsWith('"') && v.endsWith('"')) {
    try {
      const parsed = JSON.parse(v);
      if (typeof parsed === 'string') return parsed;
    } catch {
      return v.slice(1, -1);
    }
  }
  return v;
}

function parseListValue(raw: string): string[] {
  const v = raw.trim();
  if (!(v.startsWith('[') && v.endsWith(']'))) return [unquote(v)];
  const inner = v.slice(1, -1).trim();
  if (inner === '') return [];
  return inner.split(',').map((x) => unquote(x.trim()));
}

type RecordFields = {
  scalars: Map<string, string[]>;
  blocks: Map<string, string[]>;
};

function parseRecord(text: string): RecordFields {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  const scalars = new Map<string, string[]>();
  const blocks = new Map<string, string[]>();
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const blockHead = line.match(/^([A-Za-z_][A-Za-z0-9_ ]*?)\s+::\s*$/);
    if (blockHead) {
      const key = blockHead[1];
      const body: string[] = [];
      i += 1;
      while (i < lines.length) {
        const cur = lines[i];
        if (cur.startsWith('  ') || cur === '') {
          body.push(cur);
          i += 1;
        } else {
          break;
        }
      }
      blocks.set(key, trimTrailingBlanks(dedent(trimTrailingBlanks(body), 2)));
      continue;
    }
    const scalar = line.match(/^([A-Za-z_][A-Za-z0-9_]*):\s?(.*)$/);
    if (scalar) {
      const key = scalar[1];
      const list = scalars.get(key) ?? [];
      list.push(scalar[2]);
      scalars.set(key, list);
    }
    i += 1;
  }
  return { scalars, blocks };
}

function one(rec: RecordFields, key: string): string {
  const list = rec.scalars.get(key);
  if (!list || list.length === 0) return '';
  return unquote(list[0]);
}

function many(rec: RecordFields, key: string): string[] {
  const list = rec.scalars.get(key) ?? [];
  return list.map((v) => unquote(v));
}

function block(rec: RecordFields, key: string): string[] {
  return rec.blocks.get(key) ?? [];
}

// a text field stored as a block in the old form may land as a single quoted scalar or a block
function textField(rec: RecordFields, key: string): string[] {
  if (rec.blocks.has(key)) return block(rec, key);
  const list = many(rec, key);
  return list.length === 0 ? [] : [list[0]];
}

function linesMatch(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((x, idx) => x === b[idx]);
}

function firstDiff(a: string[], b: string[]): string {
  const n = Math.max(a.length, b.length);
  for (let i = 0; i < n; i++) {
    if (a[i] !== b[i]) return `line ${i + 1}: old=${JSON.stringify(a[i] ?? null)} new=${JSON.stringify(b[i] ?? null)}`;
  }
  return 'equal';
}

function oldBlockRange(lines: string[], headPattern: RegExp, nextPattern: RegExp): string[] {
  let start = -1;
  for (let i = 0; i < lines.length; i++) {
    if (headPattern.test(lines[i])) {
      start = i;
      break;
    }
  }
  if (start < 0) throw new Error(`missing block ${headPattern}`);
  const out: string[] = [];
  for (let i = start + 1; i < lines.length; i++) {
    if (nextPattern.test(lines[i])) break;
    out.push(lines[i]);
  }
  return trimTrailingBlanks(dedent(trimTrailingBlanks(out), 2));
}

function walkDirs(dir: string, name: string): string[] {
  const out: string[] = [];
  if (!existsSync(dir)) return out;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name === name) out.push(full);
      else out.push(...walkDirs(full, name));
    }
  }
  return out;
}

function walkFiles(dir: string): string[] {
  const out: string[] = [];
  if (!existsSync(dir)) return out;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, e.name);
    if (e.isDirectory()) out.push(...walkFiles(full));
    else if (e.isFile()) out.push(full);
  }
  return out;
}

// ------------------------------------------------------------ 1. unit state
{
  const caseName = 'unit-state unified-ecosystem';
  const old = parseRecord(readFileSync(join(backup, 'records/unit/unified-ecosystem/state'), 'utf8'));
  const migratedPath = join(drawer, 'units/unified-ecosystem.md');
  const cur = parseRecord(readFileSync(migratedPath, 'utf8'));
  check(caseName, 'objective', one(old, 'objective') === one(cur, 'objective'));
  check(caseName, 'status ACTIVE to active', one(old, 'status') === 'ACTIVE' && one(cur, 'status') === 'active');
  const oldRepos = parseListValue(old.scalars.get('repos')?.[0] ?? '[]');
  const newRepos = many(cur, 'repos');
  check(caseName, 'repos carried', linesMatch(oldRepos, newRepos), firstDiff(oldRepos, newRepos));
  check(caseName, 'title from unit name', one(cur, 'title') === 'unified-ecosystem');
  check(caseName, 'current_anchor dropped (periods leave)', !cur.scalars.has('current_anchor') && !cur.blocks.has('current_anchor'));
  const stamp = block(cur, 'rhythm_stamp');
  const stampMap = new Map(stamp.map((l) => {
    const m = l.match(/^\s*([a-z_]+):\s?(.*)$/);
    return m ? [m[1], unquote(m[2])] : ['', ''];
  }));
  check(caseName, 'rhythm_stamp carried', stamp.length === 3 && stampMap.get('name') === 'authoring' && stampMap.get('step') === '8' && stampMap.get('gate') === 'REFRESH');
  check(caseName, 'mechanical _version 1', one(cur, '_version') === '1');
}

// ------------------------------------------------------------ 2. old task to scope
{
  const caseName = 'task-to-scope unify-contexture-workspace-and-recon-stages';
  const slug = 'unify-contexture-workspace-and-recon-stages';
  const backlogLines = readLines(join(backup, 'records/unit/unified-ecosystem/backlog'));
  const taskLines = oldBlockRange(backlogLines, new RegExp(`^@task ${slug}$`), /^@task\s/);
  const old = parseRecord(taskLines.join('\n'));
  const cur = parseRecord(readFileSync(join(drawer, `units/unified-ecosystem/scope/${slug}.md`), 'utf8'));
  check(caseName, 'objective', one(old, 'OBJECTIVE') === one(cur, 'objective'));
  check(caseName, 'status IN_PROGRESS to in_hand', one(old, 'STATUS') === 'IN_PROGRESS' && one(cur, 'status') === 'in_hand');
  check(caseName, 'title from slug', one(cur, 'title') === slug);
  check(caseName, 'part_of unit', one(cur, 'part_of') === 'unit#unified-ecosystem');
  const oldRefs = parseListValue(old.scalars.get('REFS')?.[0] ?? '[]');
  const newRefs = many(cur, 'ref');
  check(caseName, 'refs carried in order', linesMatch(oldRefs, newRefs), firstDiff(oldRefs, newRefs));
  check(caseName, 'description', linesMatch(block(old, 'DESCRIPTION'), textField(cur, 'description')), firstDiff(block(old, 'DESCRIPTION'), textField(cur, 'description')));
  check(caseName, 'acceptance criteria', linesMatch(block(old, 'ACCEPTANCE CRITERIA'), textField(cur, 'criteria')), firstDiff(block(old, 'ACCEPTANCE CRITERIA'), textField(cur, 'criteria')));
  check(caseName, 'implementation details', linesMatch(block(old, 'IMPLEMENTATION DETAILS'), textField(cur, 'details')), firstDiff(block(old, 'IMPLEMENTATION DETAILS'), textField(cur, 'details')));
  check(caseName, 'mechanical _version 1', one(cur, '_version') === '1');
}

// ------------------------------------------------------------ 3. finding
{
  const caseName = 'finding SYNAPTIQ_REPO_AND_HERITAGE';
  const name = 'SYNAPTIQ_REPO_AND_HERITAGE';
  const knowledgeLines = readLines(join(backup, 'records/unit/unified-ecosystem/knowledge'));
  const findingLines = oldBlockRange(knowledgeLines, new RegExp(`^@finding ${name}$`), /^@finding\s/);
  const old = parseRecord(findingLines.join('\n'));
  const cur = parseRecord(readFileSync(join(drawer, `units/unified-ecosystem/finding/${name}.md`), 'utf8'));
  check(caseName, 'statement equal SUMMARY', linesMatch(block(old, 'SUMMARY'), textField(cur, 'statement')), firstDiff(block(old, 'SUMMARY'), textField(cur, 'statement')));
  check(caseName, 'status stands', one(cur, 'status') === 'stands');
  const oldRefs = many(old, 'REF');
  const newRefs = many(cur, 'ref');
  check(caseName, 'refs carried in order', linesMatch(oldRefs, newRefs), firstDiff(oldRefs, newRefs));
  check(caseName, 'mechanical _version 1', one(cur, '_version') === '1');
}

// ------------------------------------------------------------ 4. entry
{
  const caseName = 'entry 2026-12-03-realignment-pivot-handoff';
  const slug = '2026-12-03-realignment-pivot-handoff';
  const journalPath = join(backup, 'records/unit/unified-ecosystem/journal');
  const journalLines = readLines(journalPath);
  const entryLines = oldBlockRange(journalLines, new RegExp(`^@entry ${slug}$`), /^@(entry|anchor)\s/);
  const old = parseRecord(entryLines.join('\n'));
  const cur = parseRecord(readFileSync(join(drawer, `units/unified-ecosystem/entry/${slug}.md`), 'utf8'));
  check(caseName, 'what equal', one(old, 'WHAT') === one(cur, 'what'));
  check(caseName, 'date from slug', one(cur, 'date') === '2026-12-03');
  check(caseName, 'period carried from ANCHOR', one(old, 'ANCHOR') === one(cur, 'period'));
  check(caseName, 'group carried', one(old, 'GROUP') === one(cur, 'group'));
  check(caseName, 'thread carried', one(old, 'THREAD') === one(cur, 'thread'));
  const oldRefs = many(old, 'REF');
  const newRefs = many(cur, 'ref');
  check(caseName, 'refs carried in order', linesMatch(oldRefs, newRefs), firstDiff(oldRefs, newRefs));
  const closerSlug = '2026-12-03-boot-realignment-discuss';
  const closerOld = parseRecord(oldBlockRange(journalLines, new RegExp(`^@entry ${closerSlug}$`), /^@(entry|anchor)\s/).join('\n'));
  const closerExpected = `${slug} (superseded: fresh post-compaction boot at A3 taking over the realignment discussion)`;
  check(caseName, 'old closing line carried on closer entry', one(closerOld, 'SUPERSEDES') === closerExpected);
  const closerCur = parseRecord(readFileSync(join(drawer, `units/unified-ecosystem/entry/${closerSlug}.md`), 'utf8'));
  check(caseName, 'closer supersedes line equal', one(closerCur, 'supersedes') === closerExpected);
  check(caseName, 'closed entry status digested and left_why names closer', one(cur, 'status') === 'digested' && one(cur, 'left_why') === `closed by ${closerSlug}`);
  check(caseName, 'knowledge false', one(cur, 'knowledge') === 'false');
  check(caseName, 'mechanical _version 1', one(cur, '_version') === '1');
}

// ------------------------------------------------------------ 5. lane brief, report, journal entry
{
  const lane = 'ground-the-one-wave-against-the-code-on-main';
  const laneOldDir = join(backup, `records/unit/unified-ecosystem/lanes/${lane}`);
  const recipeLines = readLines(join(laneOldDir, 'recipe'));
  const meta = new Map<string, string>();
  const oldBlocks = new Map<string, string[]>();
  let curKey = '';
  for (const line of recipeLines) {
    if (line.startsWith('@recipe ')) continue;
    const blockHead = line.match(/^(.+?)\s+::\s*$/);
    if (blockHead && !line.startsWith(' ')) {
      curKey = blockHead[1];
      oldBlocks.set(curKey, []);
      continue;
    }
    if (curKey === '') {
      const m = line.match(/^  ([A-Z]+):\s?(.*)$/);
      if (m) meta.set(m[1], unquote(m[2]));
    } else {
      const arr = oldBlocks.get(curKey) ?? [];
      arr.push(line);
      oldBlocks.set(curKey, arr);
    }
  }
  const oldB = new Map<string, string[]>();
  for (const [k, v] of oldBlocks) oldB.set(k, trimTrailingBlanks(dedent(trimTrailingBlanks(v), 2)));
  const migratedLane = parseRecord(readFileSync(join(drawer, `units/unified-ecosystem/lane/${lane}.md`), 'utf8'));
  const briefLines = block(migratedLane, 'brief');
  const brief = new Map<string, string[]>();
  for (const line of briefLines) {
    const m = line.match(/^([a-z_]+):\s?(.*)$/);
    if (m) {
      const arr = brief.get(m[1]) ?? [];
      arr.push(unquote(m[2]));
      brief.set(m[1], arr);
    }
  }
  const bOne = (k: string): string => brief.get(k)?.[0] ?? '';
  const bMany = (k: string): string[] => brief.get(k) ?? [];
  const briefCase = `lane-brief ${lane}`;
  const goalOld = oldB.get('GOAL') ?? [];
  check(briefCase, 'goal equal', goalOld.join('\n') === bOne('goal'), firstDiff(goalOld, [bOne('goal')]));
  check(briefCase, 'branch equal', (meta.get('BRANCH') ?? '') === bOne('branch'));
  check(briefCase, 'task equal', (meta.get('TASKS') ?? '') === bOne('task'));
  check(briefCase, 'decision equal', (meta.get('DECISIONS') ?? '') === bOne('decision'));
  const oldRefB = oldB.get('REFS') ?? [];
  check(briefCase, 'refs carried in order', linesMatch(oldRefB, bMany('ref')), firstDiff(oldRefB, bMany('ref')));
  const oldScope = (oldB.get('SCOPE') ?? []).map((l) => l.replace(/^\d+\.\s*/, ''));
  check(briefCase, 'scope steps carried in order', linesMatch(oldScope, bMany('scope')), firstDiff(oldScope, bMany('scope')));
  const oldFacts = oldB.get('FACTS') ?? [];
  check(briefCase, 'facts carried in order', linesMatch(oldFacts, bMany('fact')), firstDiff(oldFacts, bMany('fact')));
  const boundaryKey = [...oldB.keys()].find((k) => k.startsWith('BOUNDARY')) ?? '';
  const oldBoundary = oldB.get(boundaryKey) ?? [];
  check(briefCase, 'boundary rules carried in order', linesMatch(oldBoundary, bMany('boundary')), firstDiff(oldBoundary, bMany('boundary')));
  const reportKey = [...oldB.keys()].find((k) => k.startsWith('REPORT')) ?? '';
  const shapeBySection = new Map<string, string>();
  for (const l of oldB.get(reportKey) ?? []) {
    const m = l.match(/^([A-Z][A-Z0-9_-]*) ::/);
    if (m && !shapeBySection.has(m[1])) shapeBySection.set(m[1], l);
  }
  const oldReportShape = [...shapeBySection.values()];
  check(briefCase, 'report shape carried in order', linesMatch(oldReportShape, bMany('report')), firstDiff(oldReportShape, bMany('report')));
  check(briefCase, 'handed_from unit', one(migratedLane, 'handed_from') === 'unit#unified-ecosystem');
  const original = block(migratedLane, 'original');
  const oldBoot = oldB.get([...oldB.keys()].find((k) => k.startsWith('BOOT')) ?? '') ?? [];
  const oldJournal = oldB.get('JOURNAL') ?? [];
  check(briefCase, 'original keeps BOOT and JOURNAL text', oldBoot.length > 0 && original.some((l) => l.includes(oldBoot[0])) && oldJournal.length > 0 && original.some((l) => l.includes(oldJournal[0])));

  // report sections
  type Report = Array<{ name: string; body: string[] }>;
  const parseReport = (lines: string[]): Report => {
    const sections: Report = [];
    let curName = '';
    let curBody: string[] = [];
    const flush = () => {
      if (curName !== '') sections.push({ name: curName, body: trimTrailingBlanks(curBody) });
      curBody = [];
    };
    for (const line of lines) {
      const head = line.match(/^([A-Z][A-Z0-9_-]*)\s+::\s*(.*)$/);
      if (head && !line.startsWith(' ')) {
        flush();
        curName = head[1];
        curBody = head[2].trim() === '' ? [] : [head[2]];
        continue;
      }
      if (curName !== '') curBody.push(line);
    }
    flush();
    return sections;
  };
  const oldReportLines = readLines(join(laneOldDir, 'report')).filter((l) => !l.startsWith('@report '));
  const oldReport = parseReport(oldReportLines);
  const newReport = parseReport(block(migratedLane, 'report'));
  const reportCase = `lane-report ${lane}`;
  check(reportCase, 'section names and order equal', linesMatch(oldReport.map((s) => s.name), newReport.map((s) => s.name)), firstDiff(oldReport.map((s) => s.name), newReport.map((s) => s.name)));
  let allBodies = oldReport.length > 0 && oldReport.length === newReport.length;
  const bodyDiffs: string[] = [];
  for (let i = 0; i < oldReport.length; i++) {
    const oldBody = oldReport[i].body;
    const newBody = newReport[i]?.body ?? [];
    if (!linesMatch(oldBody, newBody)) {
      allBodies = false;
      bodyDiffs.push(`${oldReport[i].name} ${firstDiff(oldBody, newBody)}`);
    }
  }
  check(reportCase, 'every section body equal', allBodies, bodyDiffs.join('; '));

  // lane journal entry
  const entrySlug = '2026-12-23-event-1798043917';
  const oldJournalLines = readLines(join(laneOldDir, 'journal'));
  const oldEntry = parseRecord(oldBlockRange(oldJournalLines, new RegExp(`^@entry ${entrySlug}$`), /^@(entry|anchor)\s/).join('\n'));
  const newEntry = parseRecord(readFileSync(join(drawer, `units/unified-ecosystem/lane/${lane}/journal/${entrySlug}.md`), 'utf8'));
  const entryCase = `lane-journal-entry ${entrySlug}`;
  check(entryCase, 'what equal', one(oldEntry, 'WHAT') === one(newEntry, 'what'));
  check(entryCase, 'date from slug', one(newEntry, 'date') === '2026-12-23');
  const oldRefsJ = many(oldEntry, 'REF');
  const newRefsJ = many(newEntry, 'ref');
  check(entryCase, 'refs carried in order', linesMatch(oldRefsJ, newRefsJ), firstDiff(oldRefsJ, newRefsJ));
  check(entryCase, 'thread none omitted', one(oldEntry, 'THREAD') === 'none' && !newEntry.scalars.has('thread'));
  check(entryCase, 'mechanical _version 1', one(newEntry, '_version') === '1');
}

// ------------------------------------------------------------ 6. store detail
{
  const id = 'unified-ecosystem--CONTEXTURE_THREE_PRODUCT_ECOSYSTEM--3';
  const caseName = `store-detail ${id}`;
  const old = parseRecord(readFileSync(join(backup, `records/store/detail/${id}`), 'utf8'));
  const cur = parseRecord(readFileSync(join(drawer, `store/detail/${id}`), 'utf8'));
  for (const field of ['of', 'unit', 'status', 'version', 'change', 'why', 'anchor']) {
    check(caseName, `${field} equal`, one(old, field) === one(cur, field));
  }
  check(caseName, 'body equal', linesMatch(block(old, 'body'), block(cur, 'body')), firstDiff(block(old, 'body'), block(cur, 'body')));
  const oldRefs = many(old, 'ref');
  const newRefs = many(cur, 'ref');
  check(caseName, 'refs carried in order', linesMatch(oldRefs, newRefs), firstDiff(oldRefs, newRefs));
  check(caseName, 'mechanical _change not_said and _version 1', one(cur, '_change') === 'not_said' && one(cur, '_version') === '1');
}

// ------------------------------------------------------------ 7. idea
{
  const id = 'catalog-vs-extension-naming';
  const caseName = `idea ${id}`;
  const old = parseRecord(readFileSync(join(backup, `records/ideas/${id}`), 'utf8'));
  const cur = parseRecord(readFileSync(join(drawer, `ideas/${id}`), 'utf8'));
  check(caseName, 'what equal', linesMatch(block(old, 'what'), block(cur, 'what')), firstDiff(block(old, 'what'), block(cur, 'what')));
  check(caseName, 'why equal', linesMatch(block(old, 'why'), block(cur, 'why')), firstDiff(block(old, 'why'), block(cur, 'why')));
  for (const field of ['status', 'dumped', 'picked_by']) {
    check(caseName, `${field} equal`, one(old, field) === one(cur, field));
  }
  const oldRefs = many(old, 'ref');
  const newRefs = many(cur, 'ref');
  check(caseName, 'refs carried in order', linesMatch(oldRefs, newRefs), firstDiff(oldRefs, newRefs));
  check(caseName, 'mechanical _version 1', one(cur, '_version') === '1');
}

// ------------------------------------------------------------ 8. doc header and doc rule
{
  const oldDoc = readLines(join(backup, 'extensions/docs/workspace/conventions'));
  let docIndex = -1;
  for (let i = 0; i < oldDoc.length; i++) {
    if (oldDoc[i].startsWith('@doc ')) {
      docIndex = i;
      break;
    }
  }
  if (docIndex < 0) throw new Error('missing @doc header');
  const docHead = oldDoc[docIndex].split(/\s+/);
  const oldKind = docHead[1];
  const oldSlug = docHead[2];
  const headerFields = new Map<string, string>();
  for (let i = docIndex + 1; i < oldDoc.length; i++) {
    const line = oldDoc[i];
    if (line.trim() === '' || !line.startsWith('  ')) break;
    const m = line.trim().match(/^([a-z_]+):\s?(.*)$/);
    if (m) headerFields.set(m[1], m[2]);
  }
  const curDoc = parseRecord(readFileSync(join(drawer, 'docs/workspace/conventions.md'), 'utf8'));
  const docCase = 'doc-header workspace/conventions';
  check(docCase, 'kind equal', oldKind === one(curDoc, 'kind'));
  check(docCase, 'slug equal', oldSlug === one(curDoc, 'slug'));
  check(docCase, 'repo equal', unquote(headerFields.get('repo') ?? '') === one(curDoc, 'repo'));
  check(docCase, 'description equal', unquote(headerFields.get('description') ?? '') === one(curDoc, 'description'));
  const oldSources = parseListValue(headerFields.get('sources') ?? '[]');
  const newSources = many(curDoc, 'sources');
  check(docCase, 'sources carried in order', linesMatch(oldSources, newSources), firstDiff(oldSources, newSources));
  const oldKeywords = parseListValue(headerFields.get('keywords') ?? '[]');
  const newKeywords = many(curDoc, 'keywords');
  check(docCase, 'keywords carried in order', linesMatch(oldKeywords, newKeywords), firstDiff(oldKeywords, newKeywords));
  check(docCase, 'mechanical _change not_said and _version 1', one(curDoc, '_change') === 'not_said' && one(curDoc, '_version') === '1');

  const ruleId = 'git/conventional-commits';
  let ruleIndex = -1;
  for (let i = 0; i < oldDoc.length; i++) {
    if (oldDoc[i] === `@rule ${ruleId}`) {
      ruleIndex = i;
      break;
    }
  }
  if (ruleIndex < 0) throw new Error('missing @rule block');
  const oldRule = new Map<string, string>();
  for (let i = ruleIndex + 1; i < oldDoc.length; i++) {
    const line = oldDoc[i];
    if (line.trim() === '' || !line.startsWith('  ')) break;
    const m = line.trim().match(/^([a-z_]+):\s?(.*)$/);
    if (m) oldRule.set(m[1], unquote(m[2]));
  }
  const ruleFile = join(drawer, 'docs/workspace/conventions/rule/git-conventional-commits.md');
  const curRule = parseRecord(readFileSync(ruleFile, 'utf8'));
  const ruleCase = `doc-rule ${ruleId}`;
  check(ruleCase, 'id equal old @rule id', one(curRule, 'id') === ruleId);
  for (const field of ['directive', 'statement', 'status', 'prevalence', 'layer', 'provenance', 'scope', 'evidence', 'anti', 'good']) {
    check(ruleCase, `${field} equal`, (oldRule.get(field) ?? '') === one(curRule, field));
  }
  check(ruleCase, 'renamed rule record file exists', existsSync(ruleFile));
  check(ruleCase, 'mechanical _change not_said and _version 1', one(curRule, '_change') === 'not_said' && one(curRule, '_version') === '1');
}

// ------------------------------------------------------------ 9. global checks on the copy
{
  const traceCase = 'traces-outside-store';
  for (const ns of ['units', 'ideas', 'rhythms', 'docs']) {
    const found = walkDirs(join(drawer, ns), '_trace');
    check(traceCase, `${ns} has no _trace`, found.length === 0, found.join(','));
  }
  const storeTraceFiles = walkFiles(join(drawer, 'store/_trace'));
  check(traceCase, 'store removal records 102 all named removed', storeTraceFiles.length === 102 && storeTraceFiles.every((f) => f.endsWith('/removed')), `count=${storeTraceFiles.length}`);

  const docsCase = 'docs-null-times';
  const docsData = walkFiles(join(drawer, 'docs')).filter((f) => !f.includes('/_decl/'));
  let born = 0;
  let changed = 0;
  let notSaid = 0;
  let versionOne = 0;
  for (const f of docsData) {
    const lines = readLines(f);
    if (lines.some((l) => l.startsWith('_born:'))) born += 1;
    if (lines.some((l) => l.startsWith('_changed:'))) changed += 1;
    if (lines.some((l) => l === '_change: "not_said"')) notSaid += 1;
    if (lines.some((l) => l === '_version: "1"')) versionOne += 1;
  }
  check(docsCase, 'docs data files 428', docsData.length === 428, `count=${docsData.length}`);
  check(docsCase, 'no _born', born === 0, `count=${born}`);
  check(docsCase, 'no _changed', changed === 0, `count=${changed}`);
  check(docsCase, 'all _change not_said', notSaid === docsData.length, `count=${notSaid}`);
  check(docsCase, 'all _version 1', versionOne === docsData.length, `count=${versionOne}`);
}

// ------------------------------------------------------------ 10. drawn across units and odd shapes
{
  // unit state in another unit: fold
  const caseName = 'unit-state fold';
  const old = parseRecord(readFileSync(join(backup, 'records/unit/fold/state'), 'utf8'));
  const cur = parseRecord(readFileSync(join(drawer, 'units/fold.md'), 'utf8'));
  check(caseName, 'objective equal', one(old, 'objective') === one(cur, 'objective'));
  check(caseName, 'status CLOSED to closed', one(old, 'status') === 'CLOSED' && one(cur, 'status') === 'closed');
  check(caseName, 'title from unit name', one(cur, 'title') === 'fold');
  const curOriginal = block(cur, 'original').join('\n');
  check(caseName, 'original keeps next_action', curOriginal.includes('next_action: "the land is done'));
  check(caseName, 'original keeps anchor line', curOriginal.includes('@anchor A1'));
  check(caseName, 'mechanical _change not_said and _version 1', one(cur, '_change') === 'not_said' && one(cur, '_version') === '1');

  // scope in another unit: fold/task/fold-command
  const scopeName = 'task-to-scope fold-command';
  const slug = 'fold-command';
  const backlogLines = readLines(join(backup, 'records/unit/fold/backlog'));
  const taskLines = oldBlockRange(backlogLines, new RegExp(`^@task ${slug}$`), /^@task\s/);
  const oldTask = parseRecord(taskLines.join('\n'));
  const newTask = parseRecord(readFileSync(join(drawer, `units/fold/scope/${slug}.md`), 'utf8'));
  check(scopeName, 'objective equal', one(oldTask, 'OBJECTIVE') === one(newTask, 'objective'));
  check(scopeName, 'status DONE to concluded', one(oldTask, 'STATUS') === 'DONE' && one(newTask, 'status') === 'concluded');
  check(scopeName, 'title from slug', one(newTask, 'title') === slug);
  const oldTaskRefs = parseListValue(oldTask.scalars.get('REFS')?.[0] ?? '[]');
  const newTaskRefs = many(newTask, 'ref');
  check(scopeName, 'refs carried in order', linesMatch(oldTaskRefs, newTaskRefs), firstDiff(oldTaskRefs, newTaskRefs));
  check(scopeName, 'description equal', linesMatch(block(oldTask, 'DESCRIPTION'), textField(newTask, 'description')), firstDiff(block(oldTask, 'DESCRIPTION'), textField(newTask, 'description')));
  const newCriteria = textField(newTask, 'criteria').flatMap((s) => s.split('\n'));
  check(scopeName, 'acceptance criteria equal', linesMatch(block(oldTask, 'ACCEPTANCE CRITERIA'), newCriteria), firstDiff(block(oldTask, 'ACCEPTANCE CRITERIA'), newCriteria));
  check(scopeName, 'implementation details equal', linesMatch(block(oldTask, 'IMPLEMENTATION DETAILS'), textField(newTask, 'details')), firstDiff(block(oldTask, 'IMPLEMENTATION DETAILS'), textField(newTask, 'details')));
  check(scopeName, 'outcome carried', one(newTask, 'outcome').startsWith('dispatcher verification: sh tests/run.sh rc0'));

  // finding in another unit: fold/FOLDING_ONE_VERB_RECORD_STATE
  const findName = 'finding FOLDING_ONE_VERB_RECORD_STATE';
  const finding = 'FOLDING_ONE_VERB_RECORD_STATE';
  const knowledgeLines = readLines(join(backup, 'records/unit/fold/knowledge'));
  const findingLines = oldBlockRange(knowledgeLines, new RegExp(`^@finding ${finding}$`), /^@finding\s/);
  const oldFinding = parseRecord(findingLines.join('\n'));
  const newFinding = parseRecord(readFileSync(join(drawer, `units/fold/finding/${finding}.md`), 'utf8'));
  check(findName, 'statement equal SUMMARY', linesMatch(block(oldFinding, 'SUMMARY'), textField(newFinding, 'statement')), firstDiff(block(oldFinding, 'SUMMARY'), textField(newFinding, 'statement')));
  check(findName, 'refs carried in order', linesMatch(many(oldFinding, 'REF'), many(newFinding, 'ref')), firstDiff(many(oldFinding, 'REF'), many(newFinding, 'ref')));
  check(findName, 'status stands and reason superseded', one(newFinding, 'status') === 'stands' && one(newFinding, 'reason') === 'superseded');

  // legacy STATUS entry: workspace-convention/entry/2026-08-25-unit-born
  const entryName = 'legacy-status entry 2026-08-25-unit-born';
  const entrySlug = '2026-08-25-unit-born';
  const oldJournal = readLines(join(backup, 'records/unit/workspace-convention/journal'));
  const entryOld = parseRecord(oldBlockRange(oldJournal, new RegExp(`^@entry ${entrySlug}$`), /^@(entry|anchor)\s/).join('\n'));
  const entryCur = parseRecord(readFileSync(join(drawer, `units/workspace-convention/entry/${entrySlug}.md`), 'utf8'));
  check(entryName, 'what equal', one(entryOld, 'WHAT') === one(entryCur, 'what'));
  check(entryName, 'date from slug', one(entryCur, 'date') === '2026-08-25');
  check(entryName, 'legacy STATUS closed kept in original', one(entryOld, 'STATUS') === 'closed' && block(entryCur, 'original').includes('STATUS: closed'));
  check(entryName, 'status digested and left_why names its closer', one(entryCur, 'status') === 'digested' && one(entryCur, 'left_why').startsWith('closed by '));

  // legacy lane journal block: piri reference-sweep, opaque record with original text
  const legacyName = 'legacy-lane-journal-block reference-sweep';
  const legacyOld = readLines(join(backup, 'records/unit/piri-workspace-integration/lanes/reference-sweep/journal'));
  const legacyOldText = legacyOld.join('\n');
  const legacyRec = parseRecord(readFileSync(join(drawer, 'units/piri-workspace-integration/lane/reference-sweep/journal/1970-01-01-opaque-431217b2fe38.md'), 'utf8'));
  const legacyOriginal = block(legacyRec, 'original').join('\n');
  check(legacyName, 'opaque record what is first old block line', one(legacyRec, 'what') === '2026-09-10-lane-boot');
  check(legacyName, 'original keeps the legacy block head and what lines', legacyOldText.includes('2026-09-10-lane-boot') && legacyOriginal.includes('2026-09-10-lane-boot') && legacyOriginal.includes('load receipt, one per line:'));
  check(legacyName, 'original keeps every old line of the legacy block', legacyOld.filter((l) => l.trim() !== '' && !l.startsWith('@')).every((l) => legacyOriginal.includes(l.trim())));
  check(legacyName, 'date is the opaque base date', one(legacyRec, 'date') === '1970-01-01');

  // MISSION-shape recipe with REPORT and BOUNDARY header text:
  // bilingo-workspace-integration/lane/citations-sweep
  const missionLane = 'citations-sweep';
  const missionUnit = 'bilingo-workspace-integration';
  const missionOldDir = join(backup, `records/unit/${missionUnit}/lanes/${missionLane}`);
  const oldRecipeLines = readLines(join(missionOldDir, 'recipe'));
  const oldMeta = new Map<string, string>();
  const oldBlocks = new Map<string, string[]>();
  let oldKey = '';
  for (const line of oldRecipeLines) {
    if (line.startsWith('@recipe ')) continue;
    const blockHead = line.match(/^(.+?)\s+::\s*$/);
    if (blockHead && !line.startsWith(' ')) {
      oldKey = blockHead[1];
      oldBlocks.set(oldKey, []);
      continue;
    }
    if (oldKey === '') {
      const m = line.match(/^  ([A-Z]+):\s?(.*)$/);
      if (m) oldMeta.set(m[1], unquote(m[2]));
    } else {
      const arr = oldBlocks.get(oldKey) ?? [];
      arr.push(line);
      oldBlocks.set(oldKey, arr);
    }
  }
  const oldB = new Map<string, string[]>();
  for (const [k, v] of oldBlocks) oldB.set(k, trimTrailingBlanks(dedent(trimTrailingBlanks(v), 2)));
  const missionRec = parseRecord(readFileSync(join(drawer, `units/${missionUnit}/lane/${missionLane}.md`), 'utf8'));
  const missionBrief = new Map<string, string[]>();
  for (const line of block(missionRec, 'brief')) {
    const m = line.match(/^([a-z_]+):\s?(.*)$/);
    if (!m) continue;
    const arr = missionBrief.get(m[1]) ?? [];
    arr.push(unquote(m[2]));
    missionBrief.set(m[1], arr);
  }
  const mOne = (k: string): string => missionBrief.get(k)?.[0] ?? '';
  const mMany = (k: string): string[] => missionBrief.get(k) ?? [];
  const missionCase = `MISSION-shape recipe ${missionUnit}/${missionLane}`;
  check(missionCase, 'goal equal', (oldB.get('GOAL') ?? []).join('\n') === mOne('goal'), firstDiff(oldB.get('GOAL') ?? [], [mOne('goal')]));
  check(missionCase, 'branch equal', (oldMeta.get('BRANCH') ?? '') === mOne('branch'));
  check(missionCase, 'refs carried in order', linesMatch(oldB.get('REFS') ?? [], mMany('ref')), firstDiff(oldB.get('REFS') ?? [], mMany('ref')));
  const oldMissionScope = (oldB.get('SCOPE') ?? []).map((l) => l.replace(/^\d+\.\s*/, ''));
  check(missionCase, 'scope steps carried in order', linesMatch(oldMissionScope, mMany('scope')), firstDiff(oldMissionScope, mMany('scope')));
  check(missionCase, 'facts carried in order', linesMatch(oldB.get('FACTS') ?? [], mMany('fact')), firstDiff(oldB.get('FACTS') ?? [], mMany('fact')));
  check(missionCase, 'substrate carried', linesMatch(oldB.get('SUBSTRATE') ?? [], mMany('substrate')));
  const boundaryKey = [...oldB.keys()].find((k) => k.startsWith('BOUNDARY')) ?? '';
  check(missionCase, 'boundary rules carried in order', linesMatch(oldB.get(boundaryKey) ?? [], mMany('boundary')), firstDiff(oldB.get(boundaryKey) ?? [], mMany('boundary')));
  const reportKey = [...oldB.keys()].find((k) => k.startsWith('REPORT')) ?? '';
  const shapeBySection = new Map<string, string>();
  for (const l of oldB.get(reportKey) ?? []) {
    const m = l.match(/^([A-Z][A-Z0-9_-]*) ::/);
    if (m && !shapeBySection.has(m[1])) shapeBySection.set(m[1], l);
  }
  check(missionCase, 'report shape carried in order', linesMatch([...shapeBySection.values()], mMany('report')));
  const missionOriginal = block(missionRec, 'original').join('\n');
  check(missionCase, 'original keeps REPORT header text', missionOriginal.includes(`REPORT (ctx lane report ${missionUnit} ${missionLane}, the body on stdin; self-sufficient: the dispatcher reads only the report) ::`));
  check(missionCase, 'original keeps BOUNDARY header text', missionOriginal.includes('BOUNDARY (hard rules) ::'));
  check(missionCase, 'original keeps BOOT and JOURNAL header text', missionOriginal.includes('BOOT (read only, before any work) ::') && missionOriginal.includes('JOURNAL ::'));

  // recipe with hash lines: context-mode-rtk/lane/research-rtk
  const hashRec = parseRecord(readFileSync(join(drawer, 'units/context-mode-rtk/lane/research-rtk.md'), 'utf8'));
  const hashBrief = new Map<string, string[]>();
  for (const line of block(hashRec, 'brief')) {
    const m = line.match(/^([a-z_]+):\s?(.*)$/);
    if (!m) continue;
    const arr = hashBrief.get(m[1]) ?? [];
    arr.push(unquote(m[2]));
    hashBrief.set(m[1], arr);
  }
  const hashOriginal = block(hashRec, 'original').join('\n');
  const hashCase = 'recipe-with-hash-lines context-mode-rtk/research-rtk';
  check(hashCase, 'goal line carried', (hashBrief.get('goal')?.[0] ?? '') === 'Analyze rtk repository, CLI commands, token compression tactics, and dependency footprint');
  check(hashCase, 'original keeps the hash line', hashOriginal.includes('# recipe grammar'));
  check(hashCase, 'original keeps legacy header lines', hashOriginal.includes('@context: "investigate rtk repository architecture, features, and dependencies"') && hashOriginal.includes('REFS: [file#AGENTS.md#subagents, file#AGENTS.workspace.md#L7-L10]'));

  // colon address: piri poc-review 2026-09-10T00:23:10+03:00 answers its renamed record
  const colonSlugOld = '2026-09-10T00:23:10+03:00';
  const colonSlugNew = '2026-09-10T00-23-10-03-00';
  const colonOldLines = readLines(join(backup, 'records/unit/piri-workspace-integration/lanes/poc-review/journal'));
  const colonOld = parseRecord(oldBlockRange(colonOldLines, new RegExp(`^@entry ${colonSlugOld.replace(/[+]/g, '\\+')}$`), /^@entry\s/).join('\n'));
  const colonNew = parseRecord(readFileSync(join(drawer, `units/piri-workspace-integration/lane/poc-review/journal/${colonSlugNew}.md`), 'utf8'));
  const colonCase = 'colon-address piri-workspace-integration/poc-review';
  check(colonCase, 'what equal old colon entry to renamed record', one(colonOld, 'WHAT') === one(colonNew, 'what'));
  check(colonCase, 'original keeps RESULT and WHY', block(colonNew, 'original').some((l) => l.startsWith('RESULT:')) && block(colonNew, 'original').some((l) => l.startsWith('WHY:')));

  // store detail in another record
  const detailId = 'unified-ecosystem--CONTEXTURE_COST_MAP_AND_HARNESS_EXPECTATION--1';
  const detailOld = parseRecord(readFileSync(join(backup, `records/store/detail/${detailId}`), 'utf8'));
  const detailCur = parseRecord(readFileSync(join(drawer, `store/detail/${detailId}`), 'utf8'));
  const detailCase = `store-detail ${detailId}`;
  for (const field of ['of', 'unit', 'status', 'version', 'change', 'anchor']) {
    check(detailCase, `${field} equal`, one(detailOld, field) === one(detailCur, field));
  }
  check(detailCase, 'body equal', linesMatch(block(detailOld, 'body'), block(detailCur, 'body')), firstDiff(block(detailOld, 'body'), block(detailCur, 'body')));
  check(detailCase, 'mechanical _change not_said and _version 1', one(detailCur, '_change') === 'not_said' && one(detailCur, '_version') === '1');

  // idea in another shape: apply-not-mirror
  const ideaId = 'apply-not-mirror';
  const ideaOld = parseRecord(readFileSync(join(backup, `records/ideas/${ideaId}`), 'utf8'));
  const ideaCur = parseRecord(readFileSync(join(drawer, `ideas/${ideaId}`), 'utf8'));
  const ideaCase = `idea ${ideaId}`;
  check(ideaCase, 'what equal', linesMatch(block(ideaOld, 'what'), block(ideaCur, 'what')), firstDiff(block(ideaOld, 'what'), block(ideaCur, 'what')));
  check(ideaCase, 'why equal', linesMatch(block(ideaOld, 'why'), block(ideaCur, 'why')), firstDiff(block(ideaOld, 'why'), block(ideaCur, 'why')));
  for (const field of ['status', 'dumped', 'reason', 'ref']) {
    check(ideaCase, `${field} equal`, one(ideaOld, field) === one(ideaCur, field));
  }
  check(ideaCase, 'mechanical _change not_said and _version 1', one(ideaCur, '_change') === 'not_said' && one(ideaCur, '_version') === '1');

  // doc header in another doc: workspace/the-record
  const oldDocLines = readLines(join(backup, 'extensions/docs/workspace/the-record'));
  let docIndex = -1;
  for (let i = 0; i < oldDocLines.length; i++) {
    if (oldDocLines[i].startsWith('@doc ')) {
      docIndex = i;
      break;
    }
  }
  if (docIndex < 0) throw new Error('missing @doc header in the-record');
  const docHead = oldDocLines[docIndex].split(/\s+/);
  const docHeaderFields = new Map<string, string>();
  for (let i = docIndex + 1; i < oldDocLines.length; i++) {
    const line = oldDocLines[i];
    if (line.trim() === '' || !line.startsWith('  ')) break;
    const m = line.trim().match(/^([a-z_]+):\s?(.*)$/);
    if (m) docHeaderFields.set(m[1], m[2]);
  }
  const curDoc = parseRecord(readFileSync(join(drawer, 'docs/workspace/the-record.md'), 'utf8'));
  const docCase = 'doc-header workspace/the-record';
  check(docCase, 'kind equal', docHead[1] === one(curDoc, 'kind'));
  check(docCase, 'slug equal', docHead[2] === one(curDoc, 'slug'));
  check(docCase, 'repo equal', unquote(docHeaderFields.get('repo') ?? '') === one(curDoc, 'repo'));
  check(docCase, 'description equal', unquote(docHeaderFields.get('description') ?? '') === one(curDoc, 'description'));
  check(docCase, 'sources carried in order', linesMatch(parseListValue(docHeaderFields.get('sources') ?? '[]'), many(curDoc, 'sources')));
  check(docCase, 'keywords carried in order', linesMatch(parseListValue(docHeaderFields.get('keywords') ?? '[]'), many(curDoc, 'keywords')));
  check(docCase, 'mechanical _change not_said and _version 1', one(curDoc, '_change') === 'not_said' && one(curDoc, '_version') === '1');
}

// ------------------------------------------------------------ 11. post-trial ctx reads
if (ctxBin === null) {
  console.log('SKIP post-trial ctx reads: give the built ctx binary as the third argument');
} else {
  const env = { ...process.env, CTX_CEILING_DIRECTORIES: root };
  delete env.CTX_ROOT;
  delete env.CTX_DIR;
  const runCtx = (argv: string[]) => spawnSync(ctxBin, argv, { cwd: root, env, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const oldColon = 'unit#piri-workspace-integration/lane/poc-review/journal/2026-09-10T00:23:10+03:00';
  const colonRead = runCtx(['unit', 'get', oldColon]);
  const colonCase = 'ctx-reads old colon address';
  check(colonCase, 'rc 0 and empty stderr', colonRead.status === 0 && (colonRead.stderr ?? '') === '', `rc=${colonRead.status} stderr=${colonRead.stderr}`);
  check(
    colonCase,
    'answers the renamed record address',
    (colonRead.stdout ?? '').startsWith('unit#piri-workspace-integration/lane/poc-review/journal/2026-09-10T00-23-10-03-00: Read lane recipe and poc-code report'),
  );
  const ideasGet = runCtx(['ideas', 'get', 'apply-not-mirror']);
  const ideasCase = 'ctx-reads ideas get and list';
  check(ideasCase, 'ideas get rc 0 and empty stderr', ideasGet.status === 0 && (ideasGet.stderr ?? '') === '', `rc=${ideasGet.status} stderr=${ideasGet.stderr}`);
  check(ideasCase, 'ideas get answers apply-not-mirror', (ideasGet.stdout ?? '').includes("Name or prune the apply's additive-overwrite semantics in the apply flow"));
  const ideasList = runCtx(['ideas', 'list']);
  check(ideasCase, 'ideas list rc 0 and empty stderr', ideasList.status === 0 && (ideasList.stderr ?? '') === '', `rc=${ideasList.status} stderr=${ideasList.stderr}`);
  check(ideasCase, 'ideas list names an open idea', (ideasList.stdout ?? '').includes('all-units-sweep-wallclock | status: OPEN'));
}

console.log(`sample: ${passed} passed, ${failed} failed`);
if (failed > 0) {
  console.error('failures:');
  for (const f of failures) console.error(`- ${f}`);
  process.exit(1);
}
