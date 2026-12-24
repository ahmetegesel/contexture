#!/usr/bin/env bun
// Read-only census over a workspace's format-1 stored shape.
// Usage: bun one-wave/census.ts <workspace-root> [--out=<file>]
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';

type ItemKind = 'task' | 'finding' | 'entry' | 'anchor' | 'opaque';

type Item = {
  kind: ItemKind;
  id: string;
  lines: string[];
};

type ArtifactKind = 'backlog' | 'knowledge' | 'journal' | 'laneJournal';

function linesOf(file: string): string[] {
  return readFileSync(file, 'utf8')
    .split('\n')
    .map((line) => line.replace(/\r$/, ''));
}

function itemKind(artifact: ArtifactKind, head: string): ItemKind {
  if (artifact === 'journal' || artifact === 'laneJournal') {
    if (head.startsWith('@entry ')) return 'entry';
    return 'anchor';
  }
  if (artifact === 'backlog') {
    if (head.startsWith('@task ') || head.startsWith('@task\t')) return 'task';
    return 'opaque';
  }
  if (head.startsWith('@finding ') || head.startsWith('@finding\t')) return 'finding';
  return 'opaque';
}

function isHead(artifact: ArtifactKind, line: string): boolean {
  if (artifact === 'journal' || artifact === 'laneJournal') {
    return line.startsWith('@entry ') || line.startsWith('@anchor ');
  }
  return /^@[A-Za-z]/.test(line);
}

function parseItems(text: string, artifact: ArtifactKind): Item[] {
  const lines = text.split('\n').map((line) => line.replace(/\r$/, ''));
  const heads: number[] = [];
  for (let i = 0; i < lines.length; i++) {
    if (isHead(artifact, lines[i])) heads.push(i);
  }
  const items: Item[] = [];
  for (let h = 0; h < heads.length; h++) {
    const start = heads[h];
    const end = h + 1 < heads.length ? heads[h + 1] : lines.length;
    const head = lines[start];
    const kind = itemKind(artifact, head);
    const rest = head.replace(/^@[A-Za-z_-]+/, '').trim();
    const id = rest.split(/[ \t]/)[0] ?? '';
    items.push({ kind, id, lines: lines.slice(start + 1, end) });
  }
  return items;
}

function isDateSlug(token: string): boolean {
  if (token.length < 12) return false;
  if (!/^\d{4}-\d{2}-\d{2}$/.test(token.slice(0, 10))) return false;
  if (token[10] !== '-') return false;
  const tail = token.slice(11);
  return /^[A-Za-z0-9_-]*[A-Za-z0-9]$/.test(tail);
}

function closerTargets(value: string): string[] {
  const p1 = value.indexOf(' - ');
  const p2 = value.indexOf(' (');
  let cut = -1;
  if (p1 >= 0 && p2 >= 0) cut = Math.min(p1, p2);
  else if (p1 >= 0) cut = p1;
  else if (p2 >= 0) cut = p2;
  const tpart = cut >= 0 ? value.slice(0, cut) : value;
  const targets: string[] = [];
  for (const token of tpart.split(/[ \t]+/)) {
    if (token !== '' && isDateSlug(token)) targets.push(token);
  }
  return targets;
}

function fieldValue(item: Item, label: string): string | undefined {
  for (const line of item.lines) {
    const m = line.match(/^  ([A-Z_]+): (.*)$/);
    if (m && m[1] === label) return m[2];
  }
  return undefined;
}

function unquote(value: string): string {
  if (value.length >= 2 && value.startsWith('"') && value.endsWith('"')) return value.slice(1, -1);
  if (value.startsWith('"')) return value.slice(1);
  return value;
}

function journalCounts(items: Item[]): { entries: number; live: number; closed: number; anchors: number } {
  let live = 0;
  let closed = 0;
  let anchors = 0;
  const closedSlugs = new Set<string>();
  for (let i = items.length - 1; i >= 0; i--) {
    const item = items[i];
    if (item.kind === 'anchor') {
      anchors++;
      continue;
    }
    if (item.kind !== 'entry') continue;
    if (closedSlugs.has(item.id)) closed++;
    else live++;
    for (const line of item.lines) {
      const m = line.match(/^  (CLOSES|SUPERSEDES): (.*)$/);
      if (!m) continue;
      for (const target of closerTargets(m[2])) closedSlugs.add(target);
    }
  }
  return { entries: live + closed, live, closed, anchors };
}

function listFiles(dir: string): string[] {
  if (!existsSync(dir)) return [];
  const out: string[] = [];
  const walk = (current: string) => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.isFile()) out.push(full);
    }
  };
  walk(dir);
  out.sort();
  return out;
}

function sortedObject<T>(entries: Array<[string, T]>): Record<string, T> {
  const obj: Record<string, T> = {};
  for (const [k, v] of entries.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))) obj[k] = v;
  return obj;
}

function census(rootArg: string) {
  const root = resolve(rootArg);
  const drawer = join(root, '.contexture');
  const unitsDir = join(drawer, 'units');

  const unitDirs = existsSync(unitsDir)
    ? readdirSync(unitsDir, { withFileTypes: true })
        .filter((e) => e.isDirectory())
        .map((e) => e.name)
        .sort()
    : [];

  let active = 0;
  let closed = 0;
  let statesMissing = 0;
  const taskStatuses = new Map<string, number>();
  let tasksTotal = 0;
  let findingsTotal = 0;
  let supersedesLinks = 0;
  let entriesTotal = 0;
  let entriesLive = 0;
  let entriesClosed = 0;
  let periodMarkers = 0;
  let oddTotal = 0;
  const oddByArtifact = new Map<string, number>([['backlog', 0], ['knowledge', 0]]);

  let lanesTotal = 0;
  let recipeFiles = 0;
  let journalFiles = 0;
  let reportFiles = 0;
  let laneEntriesTotal = 0;
  let laneEntriesLive = 0;
  let laneEntriesClosed = 0;
  let laneAnchors = 0;
  let laneFilesMissingAll = 0;

  for (const unit of unitDirs) {
    const dir = join(unitsDir, unit);
    const stateFile = join(dir, 'state.md');
    if (!existsSync(stateFile)) statesMissing++;
    else {
      const state = readFileSync(stateFile, 'utf8');
      const m = state.match(/^status: (.*)$/m);
      if (m && m[1].trim() === 'CLOSED') closed++;
      else active++;
    }

    const backlogFile = join(dir, 'backlog.md');
    if (existsSync(backlogFile)) {
      const items = parseItems(readFileSync(backlogFile, 'utf8'), 'backlog');
      for (const item of items) {
        if (item.kind === 'task') {
          tasksTotal++;
          const status = unquote(fieldValue(item, 'STATUS') ?? 'TODO');
          taskStatuses.set(status, (taskStatuses.get(status) ?? 0) + 1);
        } else if (item.kind === 'opaque') {
          oddTotal++;
          oddByArtifact.set('backlog', (oddByArtifact.get('backlog') ?? 0) + 1);
        }
      }
    }

    const knowledgeFile = join(dir, 'knowledge.md');
    if (existsSync(knowledgeFile)) {
      const items = parseItems(readFileSync(knowledgeFile, 'utf8'), 'knowledge');
      for (const item of items) {
        if (item.kind === 'finding') {
          findingsTotal++;
          if (fieldValue(item, 'SUPERSEDES') !== undefined) supersedesLinks++;
        } else if (item.kind === 'opaque') {
          oddTotal++;
          oddByArtifact.set('knowledge', (oddByArtifact.get('knowledge') ?? 0) + 1);
        }
      }
    }

    const journalFile = join(dir, 'journal.md');
    if (existsSync(journalFile)) {
      const counts = journalCounts(parseItems(readFileSync(journalFile, 'utf8'), 'journal'));
      entriesTotal += counts.entries;
      entriesLive += counts.live;
      entriesClosed += counts.closed;
      periodMarkers += counts.anchors;
    }

    const lanesDir = join(dir, 'lanes');
    if (existsSync(lanesDir)) {
      const laneNames = readdirSync(lanesDir, { withFileTypes: true })
        .filter((e) => e.isDirectory())
        .map((e) => e.name)
        .sort();
      for (const lane of laneNames) {
        const laneDir = join(lanesDir, lane);
        const recipe = join(laneDir, 'recipe.md');
        const journal = join(laneDir, 'journal.md');
        const report = join(laneDir, 'report.md');
        const hasRecipe = existsSync(recipe);
        const hasJournal = existsSync(journal);
        const hasReport = existsSync(report);
        if (!hasRecipe && !hasJournal && !hasReport) {
          laneFilesMissingAll++;
          continue;
        }
        lanesTotal++;
        if (hasRecipe) recipeFiles++;
        if (hasJournal) {
          journalFiles++;
          const counts = journalCounts(parseItems(readFileSync(journal, 'utf8'), 'laneJournal'));
          laneEntriesTotal += counts.entries;
          laneEntriesLive += counts.live;
          laneEntriesClosed += counts.closed;
          laneAnchors += counts.anchors;
        }
        if (hasReport) reportFiles++;
      }
    }
  }

  // docs
  const docsDir = join(drawer, 'docs');
  const docFiles = listFiles(docsDir).filter((f) => f.endsWith('.md'));
  const repos = new Set<string>();
  const docBlocks = new Map<string, number>();
  const docBlockEntries = new Map<string, number>();
  for (const file of docFiles) {
    const rel = relative(docsDir, file).split('/');
    if (rel.length >= 2) repos.add(rel[0]);
    let currentKind = '';
    for (const line of readFileSync(file, 'utf8').split('\n').map((l) => l.replace(/\r$/, ''))) {
      const head = line.match(/^@([A-Za-z][A-Za-z0-9_-]*)/);
      if (head) {
        currentKind = head[1];
        docBlocks.set(currentKind, (docBlocks.get(currentKind) ?? 0) + 1);
        if (!docBlockEntries.has(currentKind)) docBlockEntries.set(currentKind, 0);
        continue;
      }
      if (currentKind !== '' && /^  - /.test(line)) {
        docBlockEntries.set(currentKind, (docBlockEntries.get(currentKind) ?? 0) + 1);
      }
    }
  }

  // store and details
  const storeDir = join(drawer, 'store');
  const declarationsDir = join(storeDir, 'containers');
  const declarationFiles = existsSync(declarationsDir)
    ? readdirSync(declarationsDir, { withFileTypes: true })
        .filter((e) => e.isFile())
        .map((e) => e.name)
        .sort()
    : [];
  const storeContainers = existsSync(storeDir)
    ? readdirSync(storeDir, { withFileTypes: true })
        .filter((e) => e.isDirectory() && e.name !== 'containers')
        .map((e) => e.name)
        .sort()
    : [];
  const storeRecordsByContainer = new Map<string, number>();
  for (const container of storeContainers) {
    const files = listFiles(join(storeDir, container));
    storeRecordsByContainer.set(container, files.length);
  }
  let storeRecordsTotal = 0;
  for (const n of storeRecordsByContainer.values()) storeRecordsTotal += n;
  const details = storeRecordsByContainer.get('detail') ?? 0;

  // ideas
  const ideasDir = join(drawer, 'ideas');
  const ideaFiles = existsSync(ideasDir)
    ? readdirSync(ideasDir, { withFileTypes: true })
        .filter((e) => e.isFile())
        .map((e) => e.name)
        .sort()
    : [];
  const ideaStatuses = new Map<string, number>();
  for (const file of ideaFiles) {
    const text = readFileSync(join(ideasDir, file), 'utf8');
    const m = text.match(/^status: (.*)$/m);
    const status = m ? unquote(m[1].trim()) : 'OPEN';
    ideaStatuses.set(status, (ideaStatuses.get(status) ?? 0) + 1);
  }

  // rhythms: files left alone
  const rhythmFiles = [
    ...listFiles(join(drawer, 'rhythms')).filter((f) => f.endsWith('.md')),
    ...listFiles(join(drawer, 'extensions', 'rhythms')).filter((f) => f.endsWith('.md')),
  ]
    .map((f) => relative(drawer, f).split('/').join('/'))
    .sort();

  const byStatus = (map: Map<string, number>) => sortedObject(Array.from(map.entries()));
  return {
    root,
    record_format: (() => {
      const config = join(drawer, 'config');
      if (!existsSync(config)) return null;
      const m = readFileSync(config, 'utf8').match(/^record\.format:\s*(\d+)/m);
      return m ? Number(m[1]) : null;
    })(),
    units: {
      total: unitDirs.length,
      active,
      closed,
      states_missing: statesMissing,
    },
    tasks: {
      total: tasksTotal,
      by_status: byStatus(taskStatuses),
    },
    findings: {
      total: findingsTotal,
      supersedes_links: supersedesLinks,
    },
    entries: {
      total: entriesTotal,
      live: entriesLive,
      closed: entriesClosed,
    },
    period_markers: {
      unit_journal: periodMarkers,
      lane_journal: laneAnchors,
      total: periodMarkers + laneAnchors,
    },
    lanes: {
      total: lanesTotal,
      recipe_files: recipeFiles,
      journal_files: journalFiles,
      report_files: reportFiles,
      empty_lane_dirs: laneFilesMissingAll,
      entries: {
        total: laneEntriesTotal,
        live: laneEntriesLive,
        closed: laneEntriesClosed,
      },
      anchors: laneAnchors,
    },
    odd_items: {
      total: oddTotal,
      by_artifact: byStatus(oddByArtifact),
    },
    docs: {
      docs: docFiles.length,
      repos: repos.size,
      blocks_by_kind: byStatus(docBlocks),
      block_entries_by_kind: byStatus(docBlockEntries),
    },
    store: {
      declarations: declarationFiles.length,
      declaration_names: declarationFiles,
      records_total: storeRecordsTotal,
      records_by_container: byStatus(storeRecordsByContainer),
    },
    details,
    ideas: {
      total: ideaFiles.length,
      by_status: byStatus(ideaStatuses),
    },
    rhythm_files: {
      total: rhythmFiles.length,
      files: rhythmFiles,
    },
  };
}

const args = process.argv.slice(2);
const outArg = args.find((a) => a.startsWith('--out='));
const positional = args.filter((a) => !a.startsWith('--'));
if (positional.length !== 1) {
  console.error('usage: bun one-wave/census.ts <workspace-root> [--out=<file>]');
  process.exit(1);
}
const result = census(positional[0]);
const text = `${JSON.stringify(result, null, 2)}\n`;
if (outArg) {
  const out = outArg.slice('--out='.length);
  mkdirSync(dirname(resolve(out)), { recursive: true });
  writeFileSync(out, text);
  process.stdout.write(`census written: ${out}\n`);
} else {
  process.stdout.write(text);
}
