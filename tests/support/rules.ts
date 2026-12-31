import { execFile } from 'node:child_process';
import { accessSync, constants, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { delimiter, dirname, join, relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Reporter, TestModule, TestRunEndReason, Vitest } from 'vitest/node';
import { fileKey } from './keys';
import { ROOT } from './root';

export const CORPUS_ROOT_ENV = 'VITEST_CORPUS_ROOT';

export type RulesOptions = {
  projects: readonly string[];
  outputFile: string;
  reasons: string;
};

export interface DocIds {
  repo: string;
  slug: string;
  contract: string[];
  responsibilities: string[];
  pitfalls: string[];
}

export interface Corpus {
  root: string;
  docs: DocIds[];
}

export interface Need {
  need: string;
}

export interface Tested {
  where: string;
  name: string;
  state: string;
  suite?: boolean;
}

// a rule id a Rust test carries in its doc comment: the cargo layer's citation, read from the
// source. It is deliberately not a "passed" test for this vitest run: the reporter names it as
// crate-owned, so the id is visible without claiming this run proved it.
export interface RustCitation {
  id: string;
  where: string;
}

export interface Reasons {
  reasons: Map<string, string>;
  malformed: string[];
}

const TOKEN = '[a-z][a-z0-9]*(?:-[a-z0-9]+)*-[orpc](?:[0-9]+|-[0-9a-z]{5})';
// a bracket holding a grammar class is not a citation: the token grammar refuses `a-z` and
// `a-z0-9` already, and the regression case beside the reader pins that. The inventory census
// that read them as ids was an ad-hoc reader outside this file, not this one.
const ONE = new RegExp(`^${TOKEN}$`);
const ANY = new RegExp(`(?<![A-Za-z0-9-])${TOKEN}(?![A-Za-z0-9-])`, 'g');
const GROUP = /\[([^[\]]*)\]/g;
const MARKER = /^index complete: (\d+) entries$/;
const SECTION = /^([A-Z_]+):$/;
const ID_LINE = /^(?: {4}| {2}- )id: (\S+)$/;
const REASON = new RegExp(`^(${TOKEN}) (\\S.*)$`);

const rank = (id: string): [number, number, string] => {
  const n = /-[orpc]([0-9]+)$/.exec(id)?.[1];
  return n === undefined ? [1, 0, id] : [0, Number(n), ''];
};

const byId = (a: string, b: string): number => {
  const [x, y] = [rank(a), rank(b)];
  return x[0] - y[0] || x[1] - y[1] || (x[2] < y[2] ? -1 : x[2] > y[2] ? 1 : 0);
};

export function citations(name: string): { ids: string[]; offForm: string[] } {
  const ids: string[] = [];
  const rest = name.replace(GROUP, (whole, body: string) => {
    const parts = body.split(', ');
    if (!parts.every((p) => ONE.test(p))) return whole;
    ids.push(...parts);
    return ' ';
  });
  return { ids: [...new Set(ids)], offForm: [...rest.matchAll(ANY)].map((m) => m[0]) };
}

export function indexEntries(text: string): { entries: { repo: string; slug: string }[] } | Need {
  const lines = text.split('\n').filter((l) => l.trim() !== '');
  const at = lines.findIndex((l) => MARKER.test(l));
  if (at === -1) return { need: 'ctx docs query --index to end with its index complete marker' };
  const entries = lines.slice(0, at).map((l) => {
    const [repo = '', slug = ''] = l.split(/\s+/);
    return { repo, slug };
  });
  const count = Number(MARKER.exec(lines[at])?.[1]);
  if (count !== entries.length) return { need: `ctx docs query --index to list the ${count} entries its marker counts (it listed ${entries.length})` };
  return { entries };
}

export function projectionIds(repo: string, slug: string, text: string): DocIds {
  const doc: DocIds = { repo, slug, contract: [], responsibilities: [], pitfalls: [] };
  const into: Record<string, string[]> = { CONTRACT: doc.contract, RESPONSIBILITIES: doc.responsibilities, PITFALLS: doc.pitfalls };
  let section = '';
  for (const line of text.split('\n')) {
    const head = SECTION.exec(line);
    if (head) section = head[1];
    const id = ID_LINE.exec(line);
    if (id) into[section]?.push(id[1]);
  }
  for (const ids of Object.values(into)) ids.sort(byId);
  return doc;
}

export function reasonsTable(text: string): Reasons {
  const reasons = new Map<string, string>();
  const malformed: string[] = [];
  for (const line of text.split('\n')) {
    if (line.trim() === '' || line.startsWith('#')) continue;
    const m = REASON.exec(line);
    if (!m || reasons.has(m[1])) malformed.push(line);
    else reasons.set(m[1], m[2]);
  }
  return { reasons, malformed };
}

// the crate layer's citations: every Rust source under base/crates, its comment lines read with
// the same bracket grammar the vitest titles use. A comment is read only when it carries its case
// id (the `TC60 [id]` form), so a production comment without a case cannot hide an unproven rule
// from the uncovered list. The record crate's moved cases carry their ids in doc comments, so the
// reporter can see them; they stay crate-owned and are never counted as a passed vitest test.
// Named limits: the extension crates under extensions/*/rust are outside this read, their 283
// tests run by the extension crate gate.
export const citationWhere = (rel: string, caseId: string): string => `${fileKey(rel)} ${caseId}`;

export function rustCitations(root: string): RustCitation[] {
  const base = join(root, 'base/crates');
  if (!existsSync(base)) return [];
  const files: string[] = [];
  const walk = (dir: string): void => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.name === 'target' || entry.name === 'node_modules') continue;
      const p = join(dir, entry.name);
      if (entry.isDirectory()) walk(p);
      else if (entry.name.endsWith('.rs')) files.push(p);
    }
  };
  walk(base);
  const found: RustCitation[] = [];
  for (const file of files) {
    const rel = fileKey(relative(root, file));
    for (const line of readFileSync(file, 'utf8').split('\n')) {
      if (!/^\s*\/\//.test(line)) continue;
      const caseId = /^\s*\/\/+\s*([A-Za-z0-9-]+)\s+\[/.exec(line)?.[1];
      if (caseId === undefined) continue;
      for (const id of citations(line).ids) found.push({ id, where: citationWhere(rel, caseId) });
    }
  }
  return found.sort((a, b) => (a.id === b.id ? (a.where < b.where ? -1 : a.where > b.where ? 1 : 0) : a.id < b.id ? -1 : 1));
}

function ctx(bin: string, root: string, args: readonly string[]): Promise<{ code: number; stdout: string }> {
  // the ceiling keeps a corpus read inside the root it names: a machine ctx on the PATH must not
  // climb from a fixture to the live drawer, and a root with no drawer must read as no drawer
  const env = { PATH: process.env.PATH ?? '', HOME: process.env.HOME ?? '', LC_ALL: 'C', CTX_CEILING_DIRECTORIES: root };
  return new Promise((done) => {
    execFile(bin, args, { cwd: root, env, timeout: 60_000, maxBuffer: 1 << 26 }, (error, stdout) => {
      done({ code: error ? (typeof error.code === 'number' ? error.code : -1) : 0, stdout });
    });
  });
}

function onPath(): string | undefined {
  const name = process.platform === 'win32' ? 'ctx.exe' : 'ctx';
  for (const dir of (process.env.PATH ?? '').split(delimiter)) {
    const p = join(dir, name);
    try {
      accessSync(p, constants.X_OK);
      return p;
    } catch {
      // the next folder
    }
  }
  return undefined;
}

// the corpus reader's ctx: CTX_BIN when set, else a drawer's engine entry when it holds one (a
// pre-v0.90.0 drawer), else ctx on the PATH
function corpusBin(root: string): string | Need {
  if (process.env.CTX_BIN) return process.env.CTX_BIN;
  const need = { need: `a ctx for the corpus at ${root}: set CTX_BIN, put the machine ctx on the PATH, or hold a pre-v0.90.0 engine entry (${CORPUS_ROOT_ENV} names a workspace root whose drawer it reads)` };
  // a folder that holds no .contexture cannot hold a corpus; never borrow the machine's ctx for
  // it, since the machine ctx would then read the live drawer (or refuse past the ceiling)
  if (!existsSync(join(root, '.contexture'))) return need;
  const entry = join(root, '.contexture', process.platform === 'win32' ? 'ctx.exe' : 'ctx');
  if (existsSync(entry)) {
    try {
      accessSync(entry, constants.X_OK);
      return entry;
    } catch {
      // an entry that cannot run; fall through to the PATH
    }
  }
  const found = onPath();
  if (found) return found;
  return need;
}

export async function readCorpus(root: string): Promise<Corpus | Need> {
  const bin = corpusBin(root);
  if (typeof bin !== 'string') return bin;
  const index = await ctx(bin, root, ['docs', 'query', '--index']);
  if (index.code !== 0) return { need: `the live corpus: ctx docs query --index answered rc ${index.code}` };
  const listed = indexEntries(index.stdout);
  if ('need' in listed) return listed;
  const runs = await Promise.all(listed.entries.map(async (e) => ({ ...e, run: await ctx(bin, root, ['docs', 'query', e.repo, e.slug]) })));
  const failed = runs.find((r) => r.run.code !== 0);
  if (failed) return { need: `the live corpus: ctx docs query ${failed.repo} ${failed.slug} answered rc ${failed.run.code}` };
  return { root, docs: runs.map((r) => projectionIds(r.repo, r.slug, r.run.stdout)) };
}

function add(map: Map<string, string[]>, id: string, where: string): void {
  map.set(id, [...(map.get(id) ?? []), where]);
}

export function coverage(tests: readonly Tested[], corpus: Corpus, table: Reasons, partial: readonly string[], rust: readonly RustCitation[] = []) {
  const passed = new Map<string, string[]>();
  const cited = new Map<string, string[]>();
  const offForm: string[] = [];
  const onDescribe: string[] = [];
  for (const t of tests) {
    const c = citations(t.name);
    if (t.suite) {
      if (c.ids.length + c.offForm.length > 0) onDescribe.push(`${[...c.ids, ...c.offForm].join(', ')} in ${t.where}`);
      continue;
    }
    if (c.offForm.length > 0) offForm.push(`${c.offForm.join(', ')} in ${t.where}`);
    for (const id of c.ids) {
      add(cited, id, t.where);
      if (t.state === 'passed') add(passed, id, t.where);
    }
  }
  const contract = new Set(corpus.docs.flatMap((d) => d.contract));
  const known = new Set(corpus.docs.flatMap((d) => [...d.contract, ...d.responsibilities, ...d.pitfalls]));
  const crate = new Map<string, string[]>();
  for (const c of rust) add(crate, c.id, c.where);
  const docs = corpus.docs
    .filter((d) => d.contract.length > 0)
    .map((d) => ({
      repo: d.repo,
      slug: d.slug,
      contract: d.contract.length,
      covered: d.contract.filter((id) => passed.has(id)),
      reasoned: d.contract.filter((id) => !passed.has(id) && table.reasons.has(id)),
      // a crate-owned id is visible, never silently absent, and never a vitest pass
      crate: d.contract.filter((id) => crate.has(id)),
      uncovered: d.contract.filter((id) => !passed.has(id) && !table.reasons.has(id) && !crate.has(id)),
    }));
  const apart = (pick: (d: DocIds) => string[]) => {
    const ids = corpus.docs.flatMap(pick);
    return { total: ids.length, cited: ids.filter((id) => passed.has(id)) };
  };
  return {
    status: partial.length > 0 ? 'partial' : 'complete',
    partial,
    root: corpus.root,
    total: contract.size,
    read: corpus.docs.length,
    docs,
    responsibilities: apart((d) => d.responsibilities),
    pitfalls: apart((d) => d.pitfalls),
    crate: Object.fromEntries([...crate]),
    crateUnknown: Object.fromEntries([...crate].filter(([id]) => !known.has(id))),
    unknown: Object.fromEntries([...cited].filter(([id]) => !known.has(id))),
    offForm,
    onDescribe,
    stale: [...table.reasons.keys()].filter((id) => contract.has(id) && passed.has(id)),
    orphanReasons: [...table.reasons.keys()].filter((id) => !contract.has(id)),
    malformedReasons: table.malformed,
    tests: Object.fromEntries([...passed].sort(([a], [b]) => (a < b ? -1 : 1))),
  };
}

export type Coverage = ReturnType<typeof coverage>;

const list = (ids: readonly string[]): string => (ids.length > 0 ? ids.join(', ') : 'none');

export function render(c: Coverage): string[] {
  const sum = (pick: (d: Coverage['docs'][number]) => readonly string[]) => c.docs.reduce((n, d) => n + pick(d).length, 0);
  return [
    `rules: ${c.total} contract rule ids in ${c.docs.length} of the ${c.read} docs of the corpus at ${c.root}: ${sum((d) => d.covered)} covered, ${sum((d) => d.reasoned)} reasoned, ${sum((d) => d.uncovered)} uncovered`,
    ...(c.partial.length > 0 ? [`rules: partial run, so the counts read low: ${c.partial.join('; ')}`] : []),
    ...(Object.keys(c.crate).length > 0 ? [`rules: crate-owned ids, visible but not counted by this run: ${list(Object.keys(c.crate))}`] : []),
    ...c.docs.map((d) => `rules:   ${d.slug} ${d.covered.length} of ${d.contract} covered, ${d.reasoned.length} reasoned${d.crate.length > 0 ? `, ${d.crate.length} crate` : ''}; uncovered: ${list(d.uncovered)}`),
    `rules: cited apart: responsibilities ${c.responsibilities.cited.length} of ${c.responsibilities.total}, pitfalls ${c.pitfalls.cited.length} of ${c.pitfalls.total}`,
    ...Object.entries(c.unknown).map(([id, where]) => `rules: cited but absent from the corpus: ${id} in ${where.join('; ')}`),
    ...Object.entries(c.crateUnknown).map(([id, where]) => `rules: crate-side cited but absent from the corpus: ${id} in ${where.join('; ')}`),
    ...c.offForm.map((o) => `rules: outside the canonical form [<id>] or [<id>, <id>]: ${o}`),
    ...c.onDescribe.map((o) => `rules: on a describe, which proves nothing: ${o}`),
    ...(c.stale.length > 0 ? [`rules: stale reasons, the id is covered now: ${list(c.stale)}`] : []),
    ...(c.orphanReasons.length > 0 ? [`rules: reasons naming no contract rule id of the corpus: ${list(c.orphanReasons)}`] : []),
    ...c.malformedReasons.map((l) => `rules: malformed reason line: ${l}`),
  ];
}

const PARTS_DIR = join(ROOT, 'tests', '.reports', 'rules-runs');

type TestRef = { project: string; moduleId: string };

type CollectedPart = {
  options: RulesOptions;
  reason: TestRunEndReason;
  runningProjects: string[];
  specs: TestRef[];
  ran: TestRef[];
  tests: Tested[];
};

// The release gate runs the two logged sets instead of one full vitest run, so each run's
// reporter writes its own part under .reports/rules-runs and this merges every part into the one
// report the old whole-suite run printed: executed cases stay executed, a skipped copy of an
// executed case in a name-pattern run folds away, and completeness is judged over the union of
// projects, files and run ends rather than over any single partial run.
export async function reportCollected(partsDir = PARTS_DIR): Promise<string[]> {
  if (!existsSync(partsDir)) return ['rules: no report: no collected runs'];
  const files = readdirSync(partsDir).filter((f) => f.endsWith('.json')).sort();
  if (files.length === 0) return ['rules: no report: no collected runs'];
  const parts = files.map((f) => JSON.parse(readFileSync(join(partsDir, f), 'utf8')) as CollectedPart);
  const options = parts[0]!.options;
  const written = `rules: written to ${options.outputFile}`;
  const keyOf = (t: Tested): string => `${t.where}\u0000${t.suite === true ? 'suite' : 'test'}\u0000${t.name}`;
  const allTests = parts.flatMap((p) => p.tests);
  const executed = new Set(allTests.filter((t) => t.state !== 'skipped').map(keyOf));
  const seenSkipped = new Set<string>();
  const tests: Tested[] = [];
  for (const t of allTests) {
    if (t.state !== 'skipped') {
      tests.push(t);
      continue;
    }
    const key = keyOf(t);
    if (executed.has(key) || seenSkipped.has(key)) continue;
    seenSkipped.add(key);
    tests.push(t);
  }
  const partial: string[] = [];
  const running = new Set(parts.flatMap((p) => p.runningProjects));
  const absent = options.projects.filter((p) => !running.has(p));
  if (absent.length > 0) partial.push(`the projects ${absent.join(', ')} did not run`);
  const specKey = (r: TestRef): string => `${r.project}\u0000${r.moduleId}`;
  const specKeys = new Set(parts.flatMap((p) => p.specs.map(specKey)));
  const ranKeys = new Set(parts.flatMap((p) => p.ran.map(specKey)));
  const unrun = [...specKeys].filter((k) => !ranKeys.has(k));
  if (unrun.length > 0) partial.push(`${unrun.length} test files did not run`);
  const ended = [...new Set(parts.map((p) => p.reason).filter((r) => r !== 'passed'))];
  for (const reason of ended) partial.push(`the run ended ${reason}`);
  const corpus = await readCorpus(resolve(process.env[CORPUS_ROOT_ENV] || ROOT));
  mkdirSync(dirname(options.outputFile), { recursive: true });
  if ('need' in corpus) {
    writeFileSync(options.outputFile, `${JSON.stringify({ status: 'skipped', need: corpus.need }, null, 1)}\n`);
    return [`rules: skipped, needs ${corpus.need}`, written];
  }
  const table = reasonsTable(readFileSync(options.reasons, 'utf8'));
  const result = coverage(tests, corpus, table, partial, rustCitations(corpus.root));
  writeFileSync(options.outputFile, `${JSON.stringify(result, null, 1)}\n`);
  return [...render(result), written];
}

const invokedDirectly = process.argv[1] !== undefined && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (invokedDirectly) {
  if (process.argv[2] === '--report') {
    void reportCollected()
      .then((lines) => {
        process.stdout.write(`\n${lines.join('\n')}\n`);
      })
      .catch((e: unknown) => {
        process.stderr.write(`rules: no report: ${e instanceof Error ? e.message : String(e)}\n`);
        process.exitCode = 1;
      });
  } else {
    process.stderr.write('usage: bun support/rules.ts --report\n');
    process.exit(2);
  }
}

export default class Rules implements Reporter {
  private vitest: Vitest | undefined;
  private corpus: Promise<Corpus | Need> = Promise.resolve({ need: 'the reporter to be initialized' });

  constructor(private readonly options: RulesOptions) {}

  onInit(vitest: Vitest): void {
    this.vitest = vitest;
    if (process.env.VITEST_RULES_ACCUMULATE !== '1') {
      this.corpus = readCorpus(resolve(process.env[CORPUS_ROOT_ENV] || ROOT));
    }
  }

  async onTestRunEnd(modules: ReadonlyArray<TestModule>, _errors: unknown, reason: TestRunEndReason): Promise<void> {
    if (process.env.VITEST_RULES_ACCUMULATE === '1') {
      try {
        await this.collect(modules, reason);
      } catch (e) {
        process.stderr.write(`rules: collect failed: ${e instanceof Error ? e.message : String(e)}\n`);
      }
      return;
    }
    let lines: string[];
    try {
      lines = await this.report(modules, reason);
    } catch (e) {
      lines = [`rules: no report: ${e instanceof Error ? e.message : String(e)}`];
    }
    process.stdout.write(`\n${lines.join('\n')}\n`);
  }

  private testsFrom(modules: ReadonlyArray<TestModule>): Tested[] {
    return modules.flatMap((m) => [
      ...[...m.children.allSuites()].map((s) => ({ where: `${m.project.name} ${m.relativeModuleId} > ${s.fullName}`, name: s.name, state: s.state(), suite: true })),
      ...[...m.children.allTests()].map((t) => ({ where: `${m.project.name} ${m.relativeModuleId} > ${t.fullName}`, name: t.name, state: t.result().state })),
    ]);
  }

  private async collect(modules: ReadonlyArray<TestModule>, reason: TestRunEndReason): Promise<void> {
    const specs = (await this.vitest?.globTestSpecifications()) ?? [];
    const part: CollectedPart = {
      options: this.options,
      reason,
      runningProjects: this.vitest?.projects.map((p) => p.name) ?? [],
      specs: specs.map((s) => ({ project: s.project.name, moduleId: s.moduleId })),
      ran: modules.map((m) => ({ project: m.project.name, moduleId: m.moduleId })),
      tests: this.testsFrom(modules),
    };
    mkdirSync(PARTS_DIR, { recursive: true });
    const name = `part-${process.pid}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}.json`;
    writeFileSync(join(PARTS_DIR, name), `${JSON.stringify(part)}\n`);
  }

  private async partial(modules: ReadonlyArray<TestModule>, reason: TestRunEndReason): Promise<string[]> {
    const running = new Set(this.vitest?.projects.map((p) => p.name) ?? []);
    const absent = this.options.projects.filter((p) => !running.has(p));
    const ran = new Set(modules.map((m) => m.moduleId));
    const files = (await this.vitest?.globTestSpecifications()) ?? [];
    const unrun = new Set(files.filter((s) => !ran.has(s.moduleId)).map((s) => s.moduleId));
    return [
      ...(absent.length > 0 ? [`the projects ${absent.join(', ')} did not run`] : []),
      ...(this.vitest?.config.testNamePattern ? ['a test name pattern is set'] : []),
      ...(unrun.size > 0 ? [`${unrun.size} test files did not run`] : []),
      ...(reason !== 'passed' ? [`the run ended ${reason}`] : []),
    ];
  }

  private async report(modules: ReadonlyArray<TestModule>, reason: TestRunEndReason): Promise<string[]> {
    const corpus = await this.corpus;
    const written = `rules: written to ${this.options.outputFile}`;
    mkdirSync(dirname(this.options.outputFile), { recursive: true });
    if ('need' in corpus) {
      writeFileSync(this.options.outputFile, `${JSON.stringify({ status: 'skipped', need: corpus.need }, null, 1)}\n`);
      return [`rules: skipped, needs ${corpus.need}`, written];
    }
    const tests: Tested[] = this.testsFrom(modules);
    const table = reasonsTable(readFileSync(this.options.reasons, 'utf8'));
    // the crate side is read beside the corpus, never from the live drawer's record: the ids are
    // the Rust sources' own doc comments, and they stay named as crate-owned, not as passes
    const result = coverage(tests, corpus, table, await this.partial(modules, reason), rustCitations(corpus.root));
    writeFileSync(this.options.outputFile, `${JSON.stringify(result, null, 1)}\n`);
    return [...render(result), written];
  }
}
