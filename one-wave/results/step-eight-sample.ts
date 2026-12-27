#!/usr/bin/env bun
// Field-by-field sample: take one of each old item kind from the format 1 migration backup and
// assert every carried field against the migrated format 2 record on the migrated copy.
// Usage: bun one-wave/results/step-eight-sample.ts <migrated-root> <backup-dir>
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

const args = process.argv.slice(2).filter((a) => !a.startsWith('--'));
if (args.length !== 2) {
  console.error('usage: bun step-eight-sample.ts <migrated-root> <backup-dir>');
  process.exit(1);
}
const root = resolve(args[0]);
const backup = resolve(args[1]);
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

console.log(`sample: ${passed} passed, ${failed} failed`);
if (failed > 0) {
  console.error('failures:');
  for (const f of failures) console.error(`- ${f}`);
  process.exit(1);
}
