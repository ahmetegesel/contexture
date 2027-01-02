import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, sep } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CTX } from '../support/ctx';
import { exec, type Run } from '../support/exec';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { extensionArchive, localReleaseCatalog, serveArchives, type ExtensionArchive } from '../support/extension-archive';
import { ROOT } from '../support/root';
import { stageFormatOne } from '../support/stage';
import { put, putExec, treeState } from '../support/tree';

const run = (sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> =>
  exec(CTX, args, { cwd: sb, env });
const cfg = (sb: string): string => readFileSync(join(sb, '.contexture/config'), 'utf8');
const backups = (sb: string): string[] =>
  existsSync(join(sb, '.contexture/backups'))
    ? readdirSync(join(sb, '.contexture/backups')).filter((n) => n.startsWith('migrate-'))
    : [];
const hasTrace = (sb: string, root: string): boolean => existsSync(join(sb, '.contexture', root, '_trace'));

const OLD_STATE = (unit: string): string =>
  `status: ACTIVE\ncurrent_anchor: A2\nobjective: "${unit} objective"\nrepos: [contexture]\n`;
const OLD_LOADER =
  '# contexture v0.95.0: the base loader; workspaces overlay it via AGENTS.workspace.md, never edit this file\n@boot\n  boot-first: read the rhythm in force, ground check, and stamp, before any other act.\n';
const OLD_DETAIL_DECL =
  'description: "one version of the detail behind a task or finding summary"\nminting: "given"\nfields: "of: required line"\nfields: "unit: required line"\nfields: "status: required line one-of current|replaced"\nfields: "version: required line"\nfields: "change: required line one-of first|changed|wrong"\nfields: "why: optional line"\nfields: "anchor: required line"\nfields: "body: required block"\nretired: "old"\n';
const OLD_BACKLOG = `@task open-task
  STATUS: TODO
  OBJECTIVE: "Open task"
  CRITERIA: "the open task accepts"
@task done-task
  STATUS: DONE
  OBJECTIVE: "Done task"
`;
const OLD_KNOWLEDGE = `@finding OPEN_ONE
  SUMMARY ::
    an open finding
  REF: "file#./x.ts"
`;
const OLD_JOURNAL = (stamp: string): string =>
  `@anchor A1 ("continues A0")\n\n@entry 2026-12-25-backlog-done-task-completed\n  ANCHOR: A1\n  WHAT: "backlog/done-task: DONE (evidence)"\n  THREAD: none\n  RHYTHM: ${stamp}\n\n@entry 2026-12-25-event-1\n  ANCHOR: A1\n  WHAT: "a plain old entry"\n  THREAD: none\n`;
const OLD_RECIPE = `@recipe lane-one\n  UNIT: u1\n  LANE: lane-one\n  BRANCH: main\n\nGOAL ::\n  do the lane work\n\nSCOPE ::\n  1. answer the lane question\n\nREPORT ::\n  FINDINGS :: each answer\n`;
const OLD_REPORT = `@report lane-one\n\nFINDINGS :: an answer\n  detail line\n`;
const OLD_LANE_JOURNAL = `@entry 2026-12-25-lane-event-1\n  WHAT: "the lane took one step"\n  THREAD: none\n`;
const WORK_RHYTHM = `@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. OPEN: begin the work\n  2. CLOSE: end the work\n`;
const EXT_RHYTHM = `@rhythm ext\n  use when: an extension rhythm is needed\n  activation: propose\n  1. STEP: do the step\n  2. END: finish\n`;

function plantUnit(sb: string, unit: string, stamp = 'work 1 OPEN'): void {
  const dir = join(sb, RECORD_ROOT, unit);
  put(join(dir, 'state.md'), OLD_STATE(unit));
  put(join(dir, 'backlog.md'), OLD_BACKLOG);
  put(join(dir, 'knowledge.md'), OLD_KNOWLEDGE);
  put(join(dir, 'journal.md'), OLD_JOURNAL(stamp));
  put(join(dir, 'lanes/lane-one/recipe.md'), OLD_RECIPE.replace('UNIT: u1', `UNIT: ${unit}`));
  put(join(dir, 'lanes/lane-one/report.md'), OLD_REPORT);
  put(join(dir, 'lanes/lane-one/journal.md'), OLD_LANE_JOURNAL);
}

function plantKnownFixture(sb: string): void {
  plantUnit(sb, 'u1');
  put(join(sb, '.contexture/store/containers/detail'), OLD_DETAIL_DECL);
  put(
    join(sb, '.contexture/store/detail/d-one'),
    'of: "unit#u1/task/open-task"\nunit: "u1"\nstatus: "current"\nversion: "1"\nchange: "first"\nanchor: "A1"\nref: "unit#u1/lane/lane-one/recipe"\nbody ::\n  the old detail\n',
  );
  put(join(sb, '.contexture/modules/ideas/data'), 'root: .contexture/ideas\nkey: <id>\n');
  put(
    join(sb, '.contexture/ideas/i1'),
    'what ::\n  an old idea\nstatus: "OPEN"\ndumped: "2026-12-01"\nref: "unit#u1/task/open-task"\nref: "unit#u1/lane/lane-one/recipe"\n',
  );
  put(join(sb, '.contexture/rhythms/work.md'), WORK_RHYTHM);
  put(join(sb, '.contexture/extensions/rhythms/ext.md'), EXT_RHYTHM);
  put(
    join(sb, '.contexture/extensions/.state/suite.files'),
    'package suite\nversion 0.1.0\nkind feature\nfile rw-r--r-- 0:11 .contexture/extensions/rhythms/ext.md\n',
  );
}

function plantNoRhythmAndMalformed(sb: string): void {
  plantKnownFixture(sb);
  put(join(sb, '.contexture/rhythms/plain.md'), 'just notes, no rhythm header\n');
  put(
    join(sb, '.contexture/extensions/rhythms/plain-ext.md'),
    'extension notes, no rhythm header\n',
  );
}

const backupDir = (sb: string): string =>
  join(sb, '.contexture/backups', backups(sb)[0]!);
const PAYLOAD_FILES = [
  '.contexture/laws/core.md',
  '.contexture/modules/unit/module',
  '.contexture/modules/unit/laws',
  '.contexture/modules/unit/data',
  '.contexture/modules/unit/README.md',
  '.contexture/modules/store/module',
  '.contexture/modules/store/laws',
  '.contexture/modules/store/data',
  '.contexture/modules/lane/module',
  '.contexture/modules/lane/laws',
  '.contexture/modules/rhythm/module',
  '.contexture/modules/rhythm/data',
  '.contexture/modules/rhythm/README.md',
  '.contexture/storage/config',
  '.contexture/ONBOARDING.md',
] as const;
const OLD_LAW_SLUGS: Record<string, string> = {
  '.contexture/modules/unit/laws': 'old-unit-payload',
  '.contexture/modules/store/laws': 'old-store-payload',
  '.contexture/modules/lane/laws': 'old-lane-payload',
};
// The old payload a format 1 workspace carries before this release: its law texts teach the old
// commands, its unit data declaration uses the old key pattern, and its rhythm module ships no
// data declaration yet. Every file the migration replaces differs from the release payload.
function plantOldPayload(sb: string): void {
  const base = (rel: string): string => readFileSync(join(ROOT, 'base', rel), 'utf8');
  const core = base('.contexture/laws/core.md').replaceAll('ctx unit scope begin', 'ctx unit task add');
  expect(core).not.toBe(base('.contexture/laws/core.md'));
  put(join(sb, '.contexture/laws/core.md'), core);
  for (const rel of PAYLOAD_FILES) {
    if (rel === '.contexture/laws/core.md' || rel === '.contexture/modules/rhythm/data') continue;
    const body = base(rel);
    if (OLD_LAW_SLUGS[rel] !== undefined) {
      put(join(sb, rel), `${body}\n@append @laws\n  ${OLD_LAW_SLUGS[rel]}: an old payload clause\n`);
    } else if (rel.endsWith('/module')) {
      put(join(sb, rel), body.replace(/^# summary: (.*)$/m, '# summary: $1 (old payload)'));
    } else if (rel === '.contexture/modules/unit/data') {
      const old = body.replace('key: <unit...>', 'key: <unit>/<path...>');
      expect(old).not.toBe(body);
      put(join(sb, rel), old);
    } else if (rel.endsWith('/README.md') || rel === '.contexture/ONBOARDING.md') {
      put(join(sb, rel), `${body}\nold payload marker\n`);
    }
  }
  rmSync(join(sb, '.contexture/modules/rhythm/data'), { force: true });
}
const recordField = (sb: string, name: string, field: string): string | undefined =>
  new RegExp(`^${field} (.+)$`, 'm').exec(
    readFileSync(join(sb, '.contexture/extensions/.state', `${name}.files`), 'utf8'),
  )?.[1];

const DEMO_DOC = '@doc capability demo\n  repo: workspace\n  description: "demo"\n  sources: [src/demo.sh]\n  keywords: [demo]\n';
const GUARD_LINE =
  "ctx migrate: error: extension 'docs-discipline' holds data as whole documents and its installed version declares no containers for them; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install docs-discipline by name (ctx extension install docs-discipline), then retry (ERR_INVALID_TRANSITION)\n";

// The format 1 workspace an adopter holds at today's release: docs-discipline 1.15.1 installed
// with its corpus as whole documents and no container declarations. The fixture starts from the
// new extension's install tree and records and brings its installed files, module manifest, and
// install record to the 1.15.1 release shape.
function downgradeDocsTo1151(sb: string): void {
  rmSync(join(sb, '.contexture/extensions/modules/docs/declarations'), { recursive: true, force: true });
  rmSync(join(sb, '.contexture/docs/_decl'), { recursive: true, force: true });
  rmSync(join(sb, '.contexture/rhythms/docs-discipline'), { recursive: true, force: true });
  const moduleFile = join(sb, '.contexture/extensions/modules/docs/module');
  writeFileSync(
    moduleFile,
    readFileSync(moduleFile, 'utf8')
      .replace('# data-format: 2', '# data-format: 1')
      .replace('# hook: scope-in-hand bin/docs lifecycle scope-in-hand', '# hook: task-landing bin/docs lifecycle task-landing')
      .replace('# hook: upgrade bin/docs lifecycle upgrade\n', ''),
  );
  const recordFile = join(sb, '.contexture/extensions/.state/docs-discipline.files');
  writeFileSync(
    recordFile,
    readFileSync(recordFile, 'utf8')
      .replace(/^version 1\.16\.1$/m, 'version 1.15.1')
      .replace(/^data-format docs 2$/m, 'data-format docs 1')
      .split('\n')
      .filter((line) => !line.includes('.contexture/extensions/modules/docs/declarations/'))
      .join('\n'),
  );
}

async function installHeldDocs(sb: string, docs: Array<[string, string]> = [['demo', DEMO_DOC]]): Promise<void> {
  for (const [slug, text] of docs) put(join(sb, '.contexture/docs/workspace', `${slug}.md`), text);
  const install = await run(sb, ['extension', 'install', join(ROOT, 'extensions/docs-discipline')]);
  expect(install.code, install.stdout + install.stderr).toBe(0);
  downgradeDocsTo1151(sb);
}

// The local proof of the release's catalog route: docs-discipline's archive assembled as the
// release workflow packs it and served over HTTP, and a local git catalog repository at an
// annotated tag shaped like the new release's tag, its docs-discipline line naming the served
// archive URL and its starter-rhythms line the repository's own folder.
const RELEASE_TAG = 'v0.97.0';
const RELEASE_ADDRESS = `ahmetegesel/contexture/extensions@${RELEASE_TAG}`;

interface ReleaseRoute {
  readonly env: Record<string, string>;
  readonly catalogCommit: string;
  readonly docs: ExtensionArchive;
  readonly docsUrl: string;
  readonly close: () => Promise<void>;
}

async function stageReleaseRoute(sb: string): Promise<ReleaseRoute> {
  const docs = extensionArchive(sb, 'docs-discipline');
  const server = await serveArchives({ 'docs-discipline': docs.bytes });
  try {
    const catalog = localReleaseCatalog(sb, RELEASE_TAG, {
      'docs-discipline': server.url('docs-discipline'),
      'starter-rhythms': './starter-rhythms',
    });
    return {
      env: catalog.env,
      catalogCommit: catalog.commit,
      docs,
      docsUrl: server.url('docs-discipline'),
      close: server.close,
    };
  } catch (e) {
    await server.close();
    throw e;
  }
}

// The guide's record step 3 route, by its words: move the official catalog pin to the new
// release's tag, update the catalog, then install each extension at its new version by name.
async function runReleaseRoute(
  sb: string,
  route: ReleaseRoute,
): Promise<{ add: Run; update: Run; docs: Run; rhythms: Run }> {
  const add = await run(sb, ['extension', 'catalog', 'add', 'official', RELEASE_ADDRESS], route.env);
  expect(add.code, add.stdout + add.stderr).toBe(0);
  expect(add.stdout).toBe(`catalog official: ${RELEASE_ADDRESS}\n`);
  const update = await run(sb, ['extension', 'catalog', 'update', 'official'], route.env);
  expect(update.code, update.stdout + update.stderr).toBe(0);
  expect(update.stdout).toBe(`catalog official: pinned to ${route.catalogCommit}\n`);
  const docs = await run(sb, ['extension', 'install', 'docs-discipline'], route.env);
  expect(docs.code, docs.stdout + docs.stderr).toBe(0);
  expect(docs.stdout).toContain(`extension install: preview of docs-discipline (${route.docsUrl})`);
  expect(docs.stdout).toContain('containers: none');
  expect(recordField(sb, 'docs-discipline', 'version')).toBe('1.16.1');
  expect(recordField(sb, 'docs-discipline', 'data-format docs')).toBe('1');
  expect(existsSync(join(sb, '.contexture/extensions/modules/docs/declarations/doc'))).toBe(true);
  const rhythms = await run(sb, ['extension', 'install', 'starter-rhythms'], route.env);
  expect(rhythms.code, rhythms.stdout + rhythms.stderr).toBe(0);
  expect(rhythms.stdout).toContain('containers: none');
  expect(recordField(sb, 'starter-rhythms', 'version')).toBe('1.1.4');
  return { add, update, docs, rhythms };
}

// The extension configuration lines after the route: the archive URL with its sha256 pin and the
// catalog's folder source pinned to the tag's commit, with no scratch folder under .contexture/tmp.
function expectReleaseLines(sb: string, route: ReleaseRoute): void {
  const config = cfg(sb);
  expect(config).toContain(`catalog.official: ${RELEASE_ADDRESS} pin=${route.catalogCommit}\n`);
  expect(config).toContain(`extension.docs-discipline: ${route.docsUrl} pin=${route.docs.sha256}\n`);
  expect(config).toContain(
    `extension.starter-rhythms: ahmetegesel/contexture/extensions/starter-rhythms@${RELEASE_TAG} pin=${route.catalogCommit}\n`,
  );
  expect(config).not.toContain('.contexture/tmp');
}

const OLD_DOCS = (n: number): Array<[string, string]> =>
  Array.from({ length: n }, (_, i) => {
    const slug = `doc-${String(i + 1).padStart(2, '0')}`;
    return [
      slug,
      `@doc capability ${slug}\n  repo: workspace\n  description: "doc ${slug}"\n  sources: [src/${slug}.sh]\n  keywords: [${slug}]\n`,
    ];
  });

// The kept state today's ctx (0.96.0) leaves at format 1 when docs-discipline 1.15.1 is
// uninstalled with its data kept: the declaration copied under retained beside an origin with
// no data-format line, the module folder, install record, rhythms and configuration line gone,
// and the whole-document corpus in place with 12 keys.
async function stageKeptDocs(sb: string): Promise<Array<[string, string]>> {
  const docs = OLD_DOCS(12);
  for (const [slug, text] of docs) {
    put(join(sb, '.contexture/docs/workspace', `${slug}.md`), text);
  }
  const install = await run(sb, ['extension', 'install', join(ROOT, 'extensions/docs-discipline')]);
  expect(install.code, install.stdout + install.stderr).toBe(0);
  downgradeDocsTo1151(sb);
  const mod = join(sb, '.contexture/extensions/modules/docs');
  const retained = join(sb, '.contexture/extensions/.state/retained/docs');
  mkdirSync(retained, { recursive: true });
  cpSync(join(mod, 'data'), join(retained, 'data'));
  writeFileSync(
    join(retained, 'origin'),
    'package docs-discipline\nversion 1.15.1\nmodule docs docs\n',
  );
  rmSync(mod, { recursive: true, force: true });
  rmSync(join(sb, '.contexture/extensions/.state/docs-discipline.files'), { force: true });
  rmSync(join(sb, '.contexture/extensions/rhythms/docs-authoring.md'), { force: true });
  rmSync(join(sb, '.contexture/extensions/rhythms/docs-drift.md'), { force: true });
  const cfgPath = join(sb, '.contexture/config');
  writeFileSync(
    cfgPath,
    readFileSync(cfgPath, 'utf8')
      .split('\n')
      .filter((line) => !line.startsWith('extension.docs-discipline:'))
      .join('\n'),
  );
  return docs;
}

const KEPT_DOCS_LINE =
  "  kept data of an uninstalled extension: docs holds 12 keys, kept by docs-discipline 1.15.1; it stays unconverted; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install docs-discipline by name (ctx extension install docs-discipline), then convert it with ctx migrate";

// The raw bytes of every old doc in a backup's extensions/docs namespace, or an empty list
// when the backup holds no such namespace.
function backupDocsBytes(sb: string): string[] {
  const out: string[] = [];
  const walk = (dir: string): void => {
    for (const ent of readdirSync(dir, { withFileTypes: true })) {
      const at = join(dir, ent.name);
      if (ent.isDirectory()) walk(at);
      else out.push(createHash('sha256').update(readFileSync(at)).digest('hex'));
    }
  };
  for (const made of backups(sb)) {
    const docs = join(sb, '.contexture/backups', made, 'extensions/docs');
    if (existsSync(docs)) walk(docs);
  }
  return out.sort();
}

const hashOf = (bytes: Buffer): string => createHash('sha256').update(bytes).digest('hex');
const docHashes = (docs: Array<[string, string]>, sb: string): string[] =>
  docs.map(([slug]) => hashOf(readFileSync(join(sb, '.contexture/docs/workspace', `${slug}.md`)))).sort();

// The guide's first record step: merge long-lived git lines before the drawer's shape changes.
async function mergeLongLivedLineFirst(sb: string): Promise<void> {
  const git = (args: readonly string[]): Promise<Run> =>
    exec('git', args, {
      cwd: sb,
      env: {
        GIT_AUTHOR_NAME: 't',
        GIT_AUTHOR_EMAIL: 't@example.test',
        GIT_COMMITTER_NAME: 't',
        GIT_COMMITTER_EMAIL: 't@example.test',
      },
    });
  expect((await git(['init', '-q', '-b', 'main'])).code).toBe(0);
  put(join(sb, 'AGENTS.workspace.md'), '@append @laws\n  rule-one: first\n');
  expect((await git(['add', 'AGENTS.workspace.md'])).code).toBe(0);
  expect((await git(['commit', '-q', '-m', 'one'])).code).toBe(0);
  expect((await git(['checkout', '-q', '-b', 'long-lived'])).code).toBe(0);
  put(join(sb, 'AGENTS.workspace.md'), '@append @laws\n  rule-one: first\n  rule-two: long-lived line\n');
  expect((await git(['commit', '-q', '-a', '-m', 'two'])).code).toBe(0);
  expect((await git(['checkout', '-q', 'main'])).code).toBe(0);
  put(join(sb, 'main-line.md'), 'a main line\n');
  expect((await git(['add', 'main-line.md'])).code).toBe(0);
  expect((await git(['commit', '-q', '-m', 'three'])).code).toBe(0);
  const status = await git(['status', '-sb']);
  expect(status.stdout).toContain('## main');
  const merge = await git(['merge', '--no-edit', 'long-lived']);
  expect(merge.code, merge.stdout + merge.stderr).toBe(0);
  const clean = await git(['status', '-sb']);
  expect(clean.stdout).toContain('## main');
  expect(clean.stdout).not.toContain(' M ');
  expect(clean.stdout).not.toContain('UU ');
}

async function installUpgraderFixture(sb: string): Promise<void> {
  cpSync(join(ROOT, 'tests/fixtures/migrate-upgrader'), join(sb, 'sources/upgrader'), {
    recursive: true,
  });
  const install = await run(sb, ['extension', 'install', './sources/upgrader']);
  expect(install.code, install.stderr).toBe(0);
  const moduleFile = join(sb, '.contexture/extensions/modules/upgrader/module');
  writeFileSync(moduleFile, readFileSync(moduleFile, 'utf8').replace('# data-format: 1', '# data-format: 2'));
}

describe('ctx migrate: format 2 records step', () => {
  it('dry-runs the conversion counts with drops named and writes nothing, then migrates a copied fixture workspace', async () => {
    const sb = stageFormatOne('posix', 'records-migrate');
    plantNoRhythmAndMalformed(sb);
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('step records-2: convert the unit module');
    expect(dry.stdout).toContain('units: 1 (active 1, closed 0); unit declarations 8');
    expect(dry.stdout).toContain('per unit record counts');
    expect(dry.stdout).toContain('      u1: unit 1, scope 2, finding 1, entry 2, lane 1, lane journal 1, original 7 lines in 3 records');
    expect(dry.stdout).toContain('tasks: 2 (todo 1, in progress 0, done 1); scopes concluded 1, dropped 0');
    expect(dry.stdout).toContain('findings: 1 (supersedes links 0)');
    expect(dry.stdout).toContain('entries: 2 (live 2, closed 0); period markers dropped: 0 unit journal, 0 lane journal (0 total)');
    expect(dry.stdout).toContain('anchor lines with text kept: unit 1, lane 0; anchor-following blocks kept as lane journal records: 0');
    expect(dry.stdout).toContain('lanes: 1 (recipes 1, journals 1, reports 1); lane entries: 1 (live 1, closed 0); lane anchors dropped 0');
    expect(dry.stdout).toContain('store: declarations 1 (detail 1); records 1, details 1 (detail 1)');
    expect(dry.stdout).toContain('ideas: 1 (OPEN 1); idea declarations 1');
    expect(dry.stdout).toContain('rhythms: files 2, converted 2; rhythm declarations 1; dropped rhythm files: unowned 0, duplicate 0; left in place without @rhythm header 2');
    expect(dry.stdout).toContain('rhythm files left in place (no @rhythm header): 2 (.contexture/extensions/rhythms/plain-ext.md, .contexture/rhythms/plain.md)');
    expect(dry.stdout).toContain('stamps: carried 1, failed 0');
    expect(dry.stdout).toContain('original kept: 7 lines in 3 records (unit 1, scope 1, finding 0, entry 0, lane 5, lane journal 0; store declaration lines 0, retired ids 1)');
    expect(dry.stdout).toContain('warnings: 0');
    expect(dry.stdout).toContain('dropped: current anchors 1, period markers unit 0, period markers lane 0, rhythm files unowned 0, duplicate rhythms 0 (total 1)');
    expect(dry.stdout).toContain('modules declaring nothing: none');
    expect(dry.stdout).toContain('step record-format: write record.format 2 and record.written-by ctx');
    expect(dry.stdout).toContain('step records-cleanup: remove 8 old documents and 1 old rhythm files after the format switch; the backup holds them');
    expect(dry.stdout.indexOf('step records-2')).toBeLessThan(dry.stdout.indexOf('step record-format'));
    expect(dry.stdout.indexOf('step record-format')).toBeLessThan(dry.stdout.indexOf('step records-cleanup'));
    expect(dry.stdout).toContain('dry run: 3 steps, nothing written');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);

    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(cfg(sb)).toContain('record.written-by: ');
    expect(r.stdout).toContain('records-2: 24 records landed through the record path, no traces');
    expect(r.stdout).toContain('step records-2: done; stamped');
    expect(r.stdout).toContain('records-cleanup: removed 8 old documents and 1 old rhythm files after the switch');
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(false);
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/backlog.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/store/containers/detail'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/ext.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/plain-ext.md'))).toBe(true);
    expect(readFileSync(join(sb, '.contexture/extensions/rhythms/plain-ext.md'), 'utf8')).toBe(
      'extension notes, no rhythm header\n',
    );
    expect(existsSync(join(sb, '.contexture/rhythms/plain.md'))).toBe(true);
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toContain('objective: "u1 objective"');
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/scope/open-task.md'), 'utf8')).toContain('status: "waiting"');
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/scope/done-task.md'), 'utf8')).toContain('status: "concluded"');
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toContain('rhythm_stamp ::');
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/lane/lane-one.md'), 'utf8')).toContain('handed_from: "unit#u1"');
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/lane/lane-one/journal/2026-12-25-lane-event-1.md'), 'utf8')).toContain('the lane took one step');
    expect(readFileSync(join(sb, '.contexture/store/_decl/detail'), 'utf8')).toContain('module: "store"');
    expect(readFileSync(join(sb, '.contexture/store/detail/d-one'), 'utf8')).toContain('_version: "1"');
    expect(readFileSync(join(sb, '.contexture/store/detail/d-one'), 'utf8')).not.toContain('_born');
    const detailText = readFileSync(join(sb, '.contexture/store/detail/d-one'), 'utf8');
    expect(detailText).toContain('of: "unit#u1/task/open-task"');
    expect(detailText).toContain('ref: "unit#u1/lane/lane-one/recipe"');
    expect(readFileSync(join(sb, '.contexture/store/_decl/detail'), 'utf8')).toContain('module: "store"');
    expect(existsSync(join(sb, '.contexture/store/_decl/containers'))).toBe(false);
    expect(readFileSync(join(sb, '.contexture/ideas/_decl/idea'), 'utf8')).toContain('name: "idea"');
    const ideaText = readFileSync(join(sb, '.contexture/ideas/i1'), 'utf8');
    expect(ideaText).toContain('_change: "not_said"');
    expect(ideaText).toContain('ref: "unit#u1/task/open-task"');
    expect(ideaText).toContain('ref: "unit#u1/lane/lane-one/recipe"');
    expect(readFileSync(join(sb, '.contexture/rhythms/work.md'), 'utf8')).toContain('name: "work"');
    expect(readFileSync(join(sb, '.contexture/rhythms/work.md'), 'utf8')).not.toContain('@rhythm');
    expect(readFileSync(join(sb, '.contexture/rhythms/suite/ext.md'), 'utf8')).toContain('status: "in_use"');
    expect(readFileSync(join(sb, '.contexture/rhythms/suite/ext.md'), 'utf8')).not.toContain('origin:');
    expect(readFileSync(join(sb, '.contexture/rhythms/suite/ext.md'), 'utf8')).not.toContain('extension:');
    expect(readFileSync(join(sb, '.contexture/rhythms/_decl/rhythm.md'), 'utf8')).toContain('name: "rhythm"');
    const migratedData = readFileSync(join(sb, '.contexture/modules/unit/data'), 'utf8');
    expect(migratedData).toContain('key: <unit...>');
    expect(migratedData).toContain(`fallback_root: ${FALLBACK_ROOT}`);
    expect(migratedData).not.toContain('unsearched:');
    expect(hasTrace(sb, 'units')).toBe(false);
    // the store's old retired id lands as a fixed removal record, never a change trace
    expect(readFileSync(join(sb, '.contexture/store/_trace/detail/old/removed'), 'utf8'))
      .toContain('removed: "true"');
    expect(existsSync(join(sb, '.contexture/ideas/_trace'))).toBe(false);
    expect(hasTrace(sb, 'rhythms')).toBe(false);
    const kept = backupDir(sb);
    expect(readFileSync(join(kept, 'records/unit/u1/state'), 'utf8')).toBe(OLD_STATE('u1'));
    expect(readFileSync(join(kept, 'old-rhythms/rhythms/work.md'), 'utf8')).toBe(WORK_RHYTHM);
    expect(readFileSync(join(kept, 'old-rhythms/rhythms/plain.md'), 'utf8')).toBe('just notes, no rhythm header\n');
    expect(readFileSync(join(kept, 'old-rhythms/extensions/rhythms/ext.md'), 'utf8')).toBe(EXT_RHYTHM);
    expect(readFileSync(join(kept, 'old-rhythms/extensions/rhythms/plain-ext.md'), 'utf8')).toBe(
      'extension notes, no rhythm header\n',
    );
    expect(readFileSync(join(kept, 'records/store/containers/detail'), 'utf8')).toContain('minting: "given"');
    expect(readFileSync(join(kept, 'MANIFEST'), 'utf8')).toContain('records: 10');
    expect(readFileSync(join(kept, 'MANIFEST'), 'utf8')).toContain('rhythms: 4');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);

    const list = await run(sb, ['rhythm', 'list']);
    expect([list.code, list.stderr]).toEqual([0, '']);
    expect(list.stdout).toContain('work');
    expect(list.stdout).toContain('ext');
    expect(list.stdout).toContain('authoring');
    const show = await run(sb, ['rhythm', 'show', 'ext']);
    expect([show.code, show.stderr]).toEqual([0, '']);
    expect(show.stdout).toContain('@rhythm ext');
    const current = await run(sb, ['rhythm', 'current', 'u1']);
    expect([current.code, current.stderr]).toEqual([0, '']);
    expect(current.stdout).toContain('rhythm in force: work at 1 OPEN; next gate: 2 CLOSE: end');

    const again = await run(sb, ['migrate', '--dry-run']);
    expect([again.code, again.stderr]).toEqual([0, '']);
    expect(again.stdout).toContain('nothing to migrate, nothing written');
  });

  it('stops after extension-data-format before the switch, lands the hook lists, leaves format 1 and old documents, then resumes through the switch and cleanup', async () => {
    const sb = stageFormatOne('posix', 'records-resume-extension');
    plantKnownFixture(sb);
    await installUpgraderFixture(sb);
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    const order = [
      dry.stdout.indexOf('step records-2'),
      dry.stdout.indexOf('step extension-data-format'),
      dry.stdout.indexOf('step record-format'),
      dry.stdout.indexOf('step records-cleanup'),
    ];
    for (const at of order) expect(at).toBeGreaterThanOrEqual(0);
    for (let i = 1; i < order.length; i += 1) expect(order[i - 1]).toBeLessThan(order[i]!);
    expect(dry.stdout).toContain('upgrader: data format 1 -> 2');
    expect(dry.stdout).toContain('dry run: 4 steps, nothing written');
    expect(cfg(sb)).toContain('record.format: 1');

    const first = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'extension-data-format' });
    expect(first.code).toBe(1);
    expect(first.stderr).toBe(
      'ctx migrate: error: stopped by CTX_MIGRATE_TEST_STOP after the step stamp (ERR_INVALID_ARGUMENT)\n',
    );
    expect(first.stdout).toContain('"key":"converted-one","state":"created","version":1');
    expect(first.stdout).toContain('"key":"converted-two","state":"created","version":1');
    expect(first.stdout).toContain(
      'extension-data-format: upgrader upgraded to 2; the record reads 2; 2 record lists landed',
    );
    expect(first.stdout).not.toContain('records-cleanup: removed');
    expect(cfg(sb)).toContain('record.format: 1');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 2');
    for (const [address, body] of [
      ['converted-one', 'first'],
      ['converted-two', 'second'],
    ] as const) {
      const stored = readFileSync(join(sb, '.contexture/upgrader', address), 'utf8');
      expect(stored).toContain(`text ::\n  ${body}\n`);
      expect(stored).toContain('_change: "not_said"');
      expect(stored).toContain('_version: "1"');
      expect(stored).not.toContain('_born');
      expect(stored).not.toContain('_changed');
      expect(hasTrace(sb, 'upgrader')).toBe(false);
    }
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/ext.md'))).toBe(true);
    expect(readFileSync(join(sb, '.contexture/rhythms/work.md'), 'utf8')).toContain('name: "work"');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/steps/records-2'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/steps/extension-data-format'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/steps/record-format'))).toBe(false);
    const made = backups(sb);
    expect(made.length).toBe(1);

    const second = await run(sb, ['migrate']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toContain('resuming from the last stamped step');
    expect(second.stdout).toContain('resume: records-2 already stamped at ctx ');
    expect(second.stdout).toContain('resume: extension-data-format already stamped at ctx ');
    expect(second.stdout).not.toContain('step records-2: done; stamped');
    expect(second.stdout).not.toContain(' records landed through the record path');
    expect(second.stdout).not.toContain('extension-data-format: upgrader');
    expect(cfg(sb)).toContain('record.format: 2');
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/ext.md'))).toBe(false);
    expect(readFileSync(join(sb, '.contexture/rhythms/work.md'), 'utf8')).toContain('name: "work"');
    expect(recordField(sb, 'upgrader', 'data-format')).toBe('upgrader 2');
    expect(readFileSync(join(sb, '.contexture/upgrader/converted-one'), 'utf8')).toContain('text ::\n  first\n');
    expect(backups(sb)).toEqual(made);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
  });

  it('fails a malformed rhythm file naming the file and writes nothing', async () => {
    const sb = stageFormatOne('posix', 'records-malformed');
    plantKnownFixture(sb);
    put(join(sb, '.contexture/rhythms/bad.md'), '@rhythm bad\n  use when: broken\n');
    const before = treeState(join(sb, '.contexture'));
    const r = await run(sb, ['migrate', '--dry-run']);
    expect(r.code).toBe(1);
    expect(r.stdout).toBe('');
    expect(r.stderr).toBe(
      "ctx migrate: error: the rhythm file '.contexture/rhythms/bad.md' is malformed; fix its @rhythm text, then retry (ERR_INVALID_ARGUMENT)\n",
    );
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);
  });

  it('counts an unparseable unit stamp and leaves it off the migrated unit', async () => {
    const sb = stageFormatOne('posix', 'records-badstamp');
    plantUnit(sb, 'u1', 'work nope OPEN');
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('      u1: unit 1, scope 2, finding 1, entry 2, lane 1, lane journal 1, original 7 lines in 3 records');
    expect(dry.stdout).toContain('    rhythms: files 0, converted 0; rhythm declarations 1; dropped rhythm files: unowned 0, duplicate 0');
    expect(dry.stdout).toContain('    stamps: carried 0, failed 1');
    expect(dry.stdout).toContain('    dropped: current anchors ');
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).not.toContain('rhythm_stamp');
  });

  it('names a module holding data and declaring nothing in the dry run and refuses the run', async () => {
    const sb = stageFormatOne('posix', 'records-undeclared');
    plantUnit(sb, 'u1');
    put(join(sb, '.contexture/modules/notes/module'), '# summary: the notes module\n# command: notes scripts/x\n');
    put(join(sb, '.contexture/notes/one.md'), 'an undeclared record\n');
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('    modules declaring nothing: 1 (notes)');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    const r = await run(sb, ['migrate']);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe(
      "ctx migrate: error: module 'notes' holds data and declares nothing; add its data declaration, then retry (ERR_INVALID_ARGUMENT)\n",
    );
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);
  });

  it('resumes after a kill between units at the next unit, reuses the backup, and leaves no traces', async () => {
    const sb = stageFormatOne('posix', 'records-resume-unit');
    plantUnit(sb, 'a-one');
    plantUnit(sb, 'b-two');
    const first = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'records-2-unit:a-one' });
    expect(first.code).toBe(1);
    expect(first.stdout).toContain('step records-2');
    expect(first.stderr).toBe(
      "ctx migrate: error: stopped between units by CTX_MIGRATE_TEST_STOP after the records-2 checkpoint of 'a-one' (ERR_INVALID_ARGUMENT)\n",
    );
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/unit-steps/records-2/a-one'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/unit-steps/records-2/b-two'))).toBe(false);
    expect(existsSync(join(sb, RECORD_ROOT, 'a-one.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'b-two.md'))).toBe(false);
    expect(existsSync(join(sb, RECORD_ROOT, 'a-one/state.md'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state/steps/records-2'))).toBe(false);
    const made = backups(sb);
    expect(made.length).toBe(1);
    const kept = backupDir(sb);

    const second = await run(sb, ['migrate']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toContain('resuming from the last stamped step');
    expect(second.stdout).toContain(`ctx migrate: backup ${kept.split(sep).join('/')}`);
    expect(existsSync(join(sb, RECORD_ROOT, 'b-two.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'a-one/state.md'))).toBe(false);
    expect(existsSync(join(sb, RECORD_ROOT, 'b-two/state.md'))).toBe(false);
    expect(backups(sb)).toEqual(made);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
    expect(hasTrace(sb, 'units')).toBe(false);
  });

  it('resumes after the format switch and before cleanup, removing the old documents then', async () => {
    const sb = stageFormatOne('posix', 'records-resume-switch');
    plantUnit(sb, 'u1');
    const first = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'record-format' });
    expect(first.code).toBe(1);
    expect(first.stderr).toBe(
      'ctx migrate: error: stopped by CTX_MIGRATE_TEST_STOP after the step stamp (ERR_INVALID_ARGUMENT)\n',
    );
    expect(first.stdout.indexOf('step records-2: done; stamped')).toBeLessThan(
      first.stdout.indexOf('step record-format: done; stamped'),
    );
    expect(cfg(sb)).toContain('record.format: 2');
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'u1.md'))).toBe(true);
    const second = await run(sb, ['migrate']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toContain('step records-cleanup');
    expect(second.stdout).not.toContain('step records-2');
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(false);
    expect(existsSync(join(sb, RECORD_ROOT, 'u1.md'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
  });

  it('keeps the work done after the switch when a killed run is run again with its stamps and with none, and ends cleaned', async () => {
    const branch = async (label: string, keepStamps: boolean): Promise<void> => {
      const sb = stageFormatOne('posix', label);
      plantKnownFixture(sb);
      const stopped = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'record-format' });
      expect(stopped.code).toBe(1);
      expect(stopped.stderr).toBe(
        'ctx migrate: error: stopped by CTX_MIGRATE_TEST_STOP after the step stamp (ERR_INVALID_ARGUMENT)\n',
      );
      expect(cfg(sb)).toContain('record.format: 2');
      expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(true);
      expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toContain('objective: "u1 objective"');
      expect(backups(sb).length).toBe(1);
      // work on after the switch: the unit record moves to version 2 with one trace
      const work = await run(sb, [
        'unit',
        'update',
        'u1',
        '--part=objective',
        '--set=work after the switch',
        '--changed=worked on after the switch',
      ]);
      expect([work.code, work.stderr]).toEqual([0, '']);
      const record = readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8');
      expect(record).toContain('objective: "work after the switch"');
      expect(record).toContain('_version: "2"');
      const traces = treeState(join(sb, RECORD_ROOT, '_trace'));
      expect(traces).toContain(join('u1', '1.md'));
      if (!keepStamps) {
        rmSync(join(sb, '.contexture/tmp'), { recursive: true, force: true });
        mkdirSync(join(sb, '.contexture/tmp'), { recursive: true });
      }
      const again = await run(sb, ['migrate']);
      expect([again.code, again.stderr]).toEqual([0, '']);
      if (keepStamps) expect(again.stdout).toContain('resuming from the last stamped step');
      expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toBe(record);
      expect(treeState(join(sb, RECORD_ROOT, '_trace'))).toBe(traces);
      expect(again.stdout).not.toContain('step records-2');
      expect(again.stdout).not.toContain(' records landed through the record path');
      expect(again.stdout).toContain(
        'old document u1/state: its record stands; it is not a source; left in place',
      );
      expect(again.stdout).toContain(
        'old document store containers/detail: its record stands; it is not a source; left in place',
      );
      expect(again.stdout).toContain(
        'records-cleanup: removed 8 old documents and 1 old rhythm files after the switch; the backup holds them',
      );
      expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(false);
      expect(existsSync(join(sb, '.contexture/store/containers/detail'))).toBe(false);
      expect(existsSync(join(sb, '.contexture/tmp/migrate/state'))).toBe(false);
      const sweep = await run(sb, ['unit', 'migrate', '--sweep', '--dry-run', 'u1']);
      expect([sweep.code, sweep.stderr]).toEqual([0, '']);
      expect(sweep.stdout).toBe(
        'unit u1: nothing beyond the records\ndry run: nothing beyond the records; nothing to sweep\n',
      );
    };
    await branch('records-again-none', false);
    await branch('records-again-stamps', true);
  });

  it('names old unit and store documents brought back beside standing records, lands nothing over them, and cleans up only backed byte-equal copies', async () => {
    const sb = stageFormatOne('posix', 'records-oldfile');
    plantKnownFixture(sb);
    const first = await run(sb, ['migrate']);
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/store/containers/detail'))).toBe(false);
    // work on after the finished migration: the unit record moves to version 2 with one trace
    const work = await run(sb, [
      'unit',
      'update',
      'u1',
      '--part=objective',
      '--set=work after the switch',
      '--changed=worked on after the switch',
    ]);
    expect([work.code, work.stderr]).toEqual([0, '']);
    const record = readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8');
    expect(record).toContain('objective: "work after the switch"');
    expect(record).toContain('_version: "2"');
    const traces = treeState(join(sb, RECORD_ROOT, '_trace'));
    // one old unit document and one old store declaration brought back as a restore or late merge would
    put(join(sb, RECORD_ROOT, 'u1/state.md'), OLD_STATE('u1'));
    put(join(sb, '.contexture/store/containers/detail'), OLD_DETAIL_DECL);
    // the sweep's dry run counts the restored old document as a leftover
    const sweep = await run(sb, ['unit', 'migrate', '--sweep', '--dry-run', 'u1']);
    expect([sweep.code, sweep.stderr]).toEqual([0, '']);
    expect(sweep.stdout).toContain(
      `unit u1: records of no declared container 1 (${Buffer.byteLength(OLD_STATE('u1'))} bytes); 0 folders emptied`,
    );
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).not.toContain('step records-2');
    expect(dry.stdout).toContain(
      'old document u1/state: its record stands; it is not a source; left in place',
    );
    expect(dry.stdout).toContain(
      'old document store containers/detail: its record stands; it is not a source; left in place',
    );
    expect(dry.stdout).toContain(
      'step records-cleanup: remove 2 old documents and 0 old rhythm files after the format switch; the backup holds them',
    );
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toBe(record);
    expect(treeState(join(sb, RECORD_ROOT, '_trace'))).toBe(traces);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain(
      'old document u1/state: its record stands; it is not a source; left in place',
    );
    expect(r.stdout).toContain(
      'old document store containers/detail: its record stands; it is not a source; left in place',
    );
    expect(r.stdout).not.toContain('step records-2');
    expect(r.stdout).not.toContain('records-2:');
    expect(r.stdout).toContain(
      'records-cleanup: removed 2 old documents and 0 old rhythm files after the switch; the backup holds them',
    );
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toBe(record);
    expect(treeState(join(sb, RECORD_ROOT, '_trace'))).toBe(traces);
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/store/containers/detail'))).toBe(false);
    // an old document whose backup holds no byte-equal copy is left in place and named by cleanup
    put(join(sb, RECORD_ROOT, 'u1/state.md'), OLD_STATE('u1'));
    const config = join(sb, '.contexture/config');
    writeFileSync(config, cfg(sb).replace(/^record\.written-by: .*$/m, 'record.written-by: ctx rehearsal'));
    const stopped = await run(sb, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'record-format' });
    expect(stopped.code).toBe(1);
    expect(stopped.stdout).toContain(
      'old document u1/state: its record stands; it is not a source; left in place',
    );
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/state.md'))).toBe(true);
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toBe(record);
    put(join(sb, RECORD_ROOT, 'u1/state.md'), `${OLD_STATE('u1')}edited after the backup\n`);
    const left = await run(sb, ['migrate']);
    expect([left.code, left.stderr]).toEqual([0, '']);
    expect(left.stdout).toContain(
      'records-cleanup: left old document u1/state in place: its record stands and the backup holds no byte-equal copy',
    );
    expect(left.stdout).toContain(
      'records-cleanup: removed 0 old documents and 0 old rhythm files after the switch; the backup holds them; left 1 in place',
    );
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1/state.md'), 'utf8')).toBe(
      `${OLD_STATE('u1')}edited after the backup\n`,
    );
    expect(readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8')).toBe(record);
    expect(treeState(join(sb, RECORD_ROOT, '_trace'))).toBe(traces);
  });

  it('runs an upgrade hook child with no CTX_STORAGE_MOVE token while freeze is held as a value', async () => {
    const sb = stageFormatOne('posix', 'records-hook-env');
    plantUnit(sb, 'u1');
    const src = join(sb, 'sources/upgrader');
    const mod = join(src, '.contexture/extensions/modules/upgrader');
    mkdirSync(join(mod, 'scripts'), { recursive: true });
    writeFileSync(
      join(src, 'manifest'),
      '# summary: the migrate upgrader\n# kind: feature\n# version: 0.1.0\n# part: module modules/upgrader\n# needs: sh\n',
    );
    writeFileSync(
      join(mod, 'module'),
      '# summary: the migrate upgrader module\n# command: upgrader-ping scripts/ping\n# data-format: 1\n# hook: upgrade sh {module}/scripts/upgrade\n',
    );
    writeFileSync(join(mod, 'data'), 'root: .contexture/upgrader\nkey: <id>\n');
    putExec(join(mod, 'scripts/ping'), "#!/bin/sh\nprintf 'pong\\n'\n");
    putExec(
      join(mod, 'scripts/upgrade'),
      `#!/bin/sh\nprintf '%s|%s\\n' "\${CTX_STORAGE_MOVE-unset}" "$CTX_HOOK_POINT" > "$CTX_ROOT/.contexture/tmp/upgrader-env"\n`,
    );
    const install = await run(sb, ['extension', 'install', './sources/upgrader']);
    expect(install.code, install.stderr).toBe(0);
    writeFileSync(
      join(sb, '.contexture/extensions/modules/upgrader/module'),
      '# summary: the migrate upgrader module\n# command: upgrader-ping scripts/ping\n# data-format: 2\n# hook: upgrade sh {module}/scripts/upgrade\n',
    );
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(readFileSync(join(sb, '.contexture/tmp/upgrader-env'), 'utf8')).toBe('unset|upgrade\n');
  });

  it('lists every renamed record name in the dry run', async () => {
    const sb = stageFormatOne('posix', 'records-rename');
    plantUnit(sb, 'u1');
    put(
      join(sb, RECORD_ROOT, 'u1/journal.md'),
      `${readFileSync(join(sb, RECORD_ROOT, 'u1/journal.md'), 'utf8')}\n@entry 2026-12-25-event-2:colon\n  ANCHOR: A1\n  WHAT: "a time stamped entry"\n  THREAD: none\n`,
    );
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('renames: 1');
    expect(dry.stdout).toContain('unit u1 entry: 2026-12-25-event-2:colon -> 2026-12-25-event-2-colon');
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(existsSync(join(sb, RECORD_ROOT, 'u1/entry/2026-12-25-event-2-colon.md'))).toBe(true);
  });

  it('keeps legacy lane recipes and non-section reports, keeps next_action as original text, and leaves old pointers as written', async () => {
    const sb = stageFormatOne('posix', 'records-legacy-shapes');
    plantUnit(sb, 'u1');
    put(
      join(sb, RECORD_ROOT, 'u1/lanes/lane-one/recipe.md'),
      '@context: "legacy lane work"\n\nMISSION\n  GOAL: "Keep every legacy brief line"\n  TASKS:\n    1. one: do the first thing\n    2. unit#u1/task/open-task (with a note)\n  BRANCH: main\n\nGROUND_AND_REFS\n  REFS: [unit#u1/task/open-task, unit#u1/lane/lane-one/recipe, unit#u1/lane/lane-one/recipe/GOAL]\n  FACTS ::\n    a legacy fact is kept\n  WRITE_SCOPE: [./README.md, docs/the-record.md]\n\nOUTPUTS\n  REPORT: ctx lane report u1 lane-one\n',
    );
    put(
      join(sb, RECORD_ROOT, 'u1/lanes/lane-one/report.md'),
      '@orientation\n  STATUS: COMPLETE\n  VERDICT: EXECUTE-READY\n\n@claim coverage\n  EVIDENCE: "every line mapped"\n',
    );
    put(
      join(sb, RECORD_ROOT, 'u1/state.md'),
      `${OLD_STATE('u1')}next_action: "a legacy pointer"\n`,
    );
    put(join(sb, '.contexture/modules/ideas/data'), 'root: .contexture/ideas\nkey: <id>\n');
    put(
      join(sb, '.contexture/ideas/i1'),
      'what ::\n  an old idea\nstatus: "OPEN"\nref: "unit#u1/task/open-task"\nref: "unit#u1/lane/lane-one/recipe"\nref: "unit#u1/lane/lane-one/recipe/FACTS"\n',
    );
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).not.toContain('old unit fields');
    expect(dry.stdout).toContain('original kept: ');
    expect(dry.stdout).toContain('    dropped: current anchors 1, period markers unit 0, period markers lane 0, rhythm files unowned 0, duplicate rhythms 0 (total 1)');
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    const laneText = readFileSync(join(sb, RECORD_ROOT, 'u1/lane/lane-one.md'), 'utf8');
    expect(laneText).toContain('goal: Keep every legacy brief line');
    expect(laneText).toContain('fact: a legacy fact is kept');
    expect(laneText).toContain('writes: ./README.md, docs/the-record.md');
    expect(laneText).toContain('task: one: do the first thing');
    expect(laneText).toContain('task: unit#u1/task/open-task (with a note)');
    expect(laneText).toContain('ref: unit#u1/task/open-task');
    expect(laneText).toContain('ref: unit#u1/lane/lane-one/recipe');
    expect(laneText).not.toContain('goal: \n');
    expect(laneText).toContain('report ::');
    expect(laneText).toContain('@orientation');
    expect(laneText).toContain('every line mapped');
    expect(laneText).toContain('original ::');
    const unitText = readFileSync(join(sb, RECORD_ROOT, 'u1.md'), 'utf8');
    expect(unitText).toContain('original ::');
    expect(unitText).toContain('next_action: "a legacy pointer"');
    const ideaText = readFileSync(join(sb, '.contexture/ideas/i1'), 'utf8');
    expect(ideaText).toContain('ref: "unit#u1/task/open-task"');
    expect(ideaText).toContain('ref: "unit#u1/lane/lane-one/recipe"');
    const oldBrief = await run(sb, ['unit', 'get', 'unit#u1/lane/lane-one/recipe']);
    expect([oldBrief.code, oldBrief.stderr]).toEqual([0, '']);
    expect(oldBrief.stdout).toContain('Keep every legacy brief line');
    for (const [oldAddress, needle, absent] of [
      ['unit#u1/lane/lane-one/recipe/GOAL', 'Keep every legacy brief line', 'a legacy fact is kept'],
      ['unit#u1/lane/lane-one/recipe/FACTS', 'a legacy fact is kept', 'Keep every legacy brief line'],
    ]) {
      const oldSection = await run(sb, ['unit', 'get', oldAddress]);
      expect([oldSection.code, oldSection.stderr]).toEqual([0, '']);
      expect(oldSection.stdout).toContain(needle);
      expect(oldSection.stdout).not.toContain(absent);
    }
    const oldScope = await run(sb, ['unit', 'get', 'unit#u1/task/open-task']);
    expect([oldScope.code, oldScope.stderr]).toEqual([0, '']);
    expect(oldScope.stdout).toContain('Open task');
    for (const [oldHead, needle] of [
      ['orientation', 'STATUS: COMPLETE'],
      ['coverage', 'every line mapped'],
    ] as const) {
      const got = await run(sb, ['unit', 'get', `unit#u1/lane/lane-one/report/${oldHead}`]);
      expect([got.code, got.stderr]).toEqual([0, '']);
      expect(got.stdout).toContain(needle);
    }
    const absent = await run(sb, ['unit', 'get', 'unit#u1/lane/lane-one/report/ABSENT']);
    expect([absent.code, absent.stdout, absent.stderr]).toEqual([
      1,
      '',
      'refused: get: unit#u1/lane/lane-one/report/ABSENT names nothing; a lane report section address is unit#u1/lane/lane-one/report/<SECTION>, a head the written report holds, and ctx unit get unit#u1/lane/lane-one shows the brief, journal, and the report\'s sections (ctx unit lane report u1 lane-one writes the report)\n',
    ]);
  });

  it('resolves old @head report sections before and after strict sections and refuses an absent head naming the address', async () => {
    const sb = stageFormatOne('posix', 'records-head-sections');
    plantUnit(sb, 'u1');
    put(
      join(sb, RECORD_ROOT, 'u1/lanes/lane-one/report.md'),
      '@before\n  before body\n\nVERDICT :: done\n  verdict body\n\n@claim after\n  after body\n',
    );
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    for (const [section, needle] of [
      ['before', 'before body'],
      ['after', 'after body'],
      ['VERDICT', 'verdict body'],
    ] as const) {
      const got = await run(sb, ['unit', 'get', `unit#u1/lane/lane-one/report/${section}`]);
      expect([got.code, got.stderr]).toEqual([0, '']);
      expect(got.stdout).toContain(needle);
    }
    const absent = await run(sb, ['unit', 'get', 'unit#u1/lane/lane-one/report/ABSENT']);
    expect([absent.code, absent.stdout, absent.stderr]).toEqual([
      1,
      '',
      'refused: get: unit#u1/lane/lane-one/report/ABSENT names nothing; a lane report section address is unit#u1/lane/lane-one/report/<SECTION>, a head the written report holds, and ctx unit get unit#u1/lane/lane-one shows the brief, journal, and the report\'s sections (ctx unit lane report u1 lane-one writes the report)\n',
    ]);
  });

  it('migrates a real docs-discipline 1.16.1 format 1 corpus over colliding old markdown docs and lands null-time records', async () => {
    const sb = stageFormatOne('posix', 'records-docs-upgrade');
    const install = await run(sb, ['extension', 'install', join(ROOT, 'extensions/docs-discipline')]);
    expect(install.code, install.stdout + install.stderr).toBe(0);
    // an installation upgraded from the 1.15.1 release keeps its data-format record at 1 while
    // its manifest now declares 2, so migrate runs the upgrade hook
    const state = join(sb, '.contexture/extensions/.state/docs-discipline.files');
    writeFileSync(state, readFileSync(state, 'utf8').replace(/^data-format docs 2$/m, 'data-format docs 1'));
    const OLD_DEMO = '@doc capability demo\n  repo: workspace\n  description: "demo"\n  sources: [src/demo.sh]\n  keywords: [demo]\n\n@see_also\n  - ref: one\n    why: "one"\n\n@see_also\n  - ref: two\n    why: "two"\n';
    const OLD_KEEP = '@doc capability keep\n  repo: workspace\n  description: "keep"\n  sources: [src/keep.sh]\n  keywords: [keep]\n';
    put(join(sb, '.contexture/docs/workspace/demo.md'), OLD_DEMO);
    put(join(sb, '.contexture/docs/workspace/keep.md'), OLD_KEEP);
    put(join(sb, '.contexture/docs/notes/scratch.md'), 'not a doc\n');
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.code).toBe(0);
    expect(dry.stderr).toContain("docs upgrade: docs#workspace/demo: duplicate block name '@see_also' merged");
    expect(dry.stderr).toContain('docs#notes/scratch: file under the corpus root is not a doc; left in place');
    expect(dry.stderr).not.toContain('edit the old doc');
    expect(dry.stdout).toContain('step extension-data-format: 1 module (1 upgrade)');
    expect(dry.stdout).toContain('docs: data format 1 -> 2');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);

    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain("docs upgrade: docs#workspace/demo: duplicate block name '@see_also' merged");
    expect(r.stderr).toContain('fix: ctx docs remove workspace demo --reason="fix duplicate block @see_also" && ctx docs write workspace demo < <doc>');
    expect(r.stderr).not.toContain('edit the old doc');
    expect(r.stdout).toContain('extension-data-format: docs upgraded to 2; the record reads 2; 2 record lists landed');
    expect(cfg(sb)).toContain('record.format: 2');
    const made = backups(sb);
    expect(made.length).toBe(1);
    expect(readFileSync(join(sb, '.contexture/backups', made[0]!, 'extensions/docs/workspace/demo'), 'utf8')).toBe(OLD_DEMO);
    const demo = readFileSync(join(sb, '.contexture/docs/workspace/demo.md'), 'utf8');
    expect(demo).not.toContain('_born');
    expect(demo).not.toContain('_changed');
    expect(demo).toContain('_change: "not_said"');
    expect(demo).toContain('_version: "1"');
    expect(demo).toContain('original ::');
    expect(existsSync(join(sb, '.contexture/docs/_trace'))).toBe(false);
    expect(readFileSync(join(sb, '.contexture/docs/notes/scratch.md'), 'utf8')).toBe('not a doc\n');
    const read = await run(sb, ['docs', 'read', 'workspace', 'demo']);
    expect([read.code, read.stderr]).toEqual([0, '']);
    expect(read.stdout.match(/@see_also/g)?.length).toBe(1);
    expect(read.stdout).toContain('ref: one');
    expect(read.stdout).toContain('ref: two');
    const audit = await run(sb, ['docs', 'audit']);
    expect(audit.code).toBe(1);
    expect(audit.stderr).toContain("docs#workspace/demo: duplicate block name '@see_also' merged");
    expect(audit.stderr).toContain('docs#notes/scratch: file under the corpus root is not a doc; left in place');
    expect(audit.stderr).not.toContain('edit the old doc');
    const index = await run(sb, ['docs', 'query', '--index']);
    expect([index.code, index.stderr]).toEqual([0, '']);
    expect(index.stdout).toMatch(/workspace\s+demo\b/);
    expect(index.stdout).toMatch(/workspace\s+keep\b/);
    expect(index.stdout).toContain('index complete: 2 entries');
  });

  it('refuses the dry run and the run while an installed module holds whole documents and declares no containers', async () => {
    const sb = stageFormatOne('posix', 'records-adoption-guard');
    plantUnit(sb, 'u1');
    await installHeldDocs(sb);
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stdout, dry.stderr]).toEqual([1, '', GUARD_LINE]);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', GUARD_LINE]);
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);
    // a module holding no whole document passes the guard
    rmSync(join(sb, '.contexture/docs/workspace'), { recursive: true, force: true });
    const empty = await run(sb, ['migrate', '--dry-run']);
    expect(empty.code, empty.stderr).toBe(0);
    expect(empty.stdout).toContain('dry run: ');
  });

  it('walks the guide catalog route at format 1 from docs-discipline 1.15.1 and a 12 doc corpus to format 2 records with docs audit rc 0 and the index complete', async () => {
    const sb = stageFormatOne('posix', 'records-adoption-walk');
    const workspaceOverlay = '@append @laws\n  workspace-stays: the workspace rule stays\n';
    const localOverlay = '@append @laws\n  local-stays: the local rule stays\n';
    const notesModule = '# summary: the workspace notes module\n# version: 0.1.0\n';
    const notesLaws = '@append @laws\n  notes-stays: the workspace module law stays\n';
    put(join(sb, 'AGENTS.workspace.md'), workspaceOverlay);
    put(join(sb, 'AGENTS.local.md'), localOverlay);
    put(join(sb, '.contexture/modules/notes/module'), notesModule);
    put(join(sb, '.contexture/modules/notes/laws'), notesLaws);
    plantOldPayload(sb);
    put(join(sb, 'AGENTS.md'), OLD_LOADER);
    put(join(sb, 'CLAUDE.md'), OLD_LOADER);
    const oldPayload = new Map<string, string>();
    for (const rel of PAYLOAD_FILES) {
      if (rel === '.contexture/modules/rhythm/data') continue;
      oldPayload.set(rel, readFileSync(join(sb, rel), 'utf8'));
    }
    plantUnit(sb, 'u1');
    const docs: Array<[string, string]> = [['demo', DEMO_DOC], ...OLD_DOCS(11)];
    await installHeldDocs(sb, docs);
    const oldHashes = docHashes(docs, sb);
    await mergeLongLivedLineFirst(sb);
    // The guide's record step 3: the catalog route, its extension archive assembled as the
    // release workflow packs it and served from a local catalog at a tag shaped like the new tag.
    const route = await stageReleaseRoute(sb);
    try {
      await runReleaseRoute(sb, route);
      expectReleaseLines(sb, route);
    } finally {
      await route.close();
    }
    const mergedOverlay = readFileSync(join(sb, 'AGENTS.workspace.md'), 'utf8');
    // the old composition still teaches the old command before the migration
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).toContain('ctx unit task add');
    // the guide's plan step
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.code, dry.stderr).toBe(0);
    expect(dry.stdout).toContain('docs: data format 1 -> 2');
    expect(dry.stdout).toContain("seed the payload's core law source, builtin modules' files, storage schema, and onboarding text from this ctx");
    // the guide's migrate step: ctx migrate itself brings the new payload texts and composes
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(r.stdout).toContain('extension-data-format: docs upgraded to 2');
    expect(r.stdout).toContain('record-format payload: core law source, builtin modules, storage schema, and onboarding text seeded from this ctx; law layer composed');
    expect(recordField(sb, 'docs-discipline', 'data-format docs')).toBe('2');
    // the backup of the migration that converted the corpus holds the old documents byte for byte
    expect(backupDocsBytes(sb)).toEqual(oldHashes);
    // every release payload text equals the binary's payload, and the rhythm data created stands too
    for (const rel of PAYLOAD_FILES) {
      expect(readFileSync(join(sb, rel)).equals(readFileSync(join(ROOT, 'base', rel))), rel).toBe(true);
    }
    // the workspace's own overlays and module are untouched
    expect(readFileSync(join(sb, 'AGENTS.workspace.md'), 'utf8')).toBe(mergedOverlay);
    expect(readFileSync(join(sb, 'AGENTS.local.md'), 'utf8')).toBe(localOverlay);
    expect(readFileSync(join(sb, '.contexture/modules/notes/module'), 'utf8')).toBe(notesModule);
    expect(readFileSync(join(sb, '.contexture/modules/notes/laws'), 'utf8')).toBe(notesLaws);
    // the backup holds every payload file the migration replaced, byte for byte
    const kept = backupDir(sb);
    for (const [rel, old] of oldPayload) {
      expect(readFileSync(join(kept, 'payload', rel), 'utf8'), rel).toBe(old);
    }
    expect(existsSync(join(kept, 'payload/.contexture/modules/rhythm/data'))).toBe(false);
    // the old root loaders are replaced by this ctx's loader and keep their old bytes under root/
    for (const name of ['AGENTS.md', 'CLAUDE.md']) {
      expect(readFileSync(join(sb, name)).equals(readFileSync(join(ROOT, 'base', 'AGENTS.md'))), name).toBe(true);
      expect(readFileSync(join(kept, 'root', name), 'utf8'), name).toBe(OLD_LOADER);
    }
    // the guide's Verify compose check reads current without any separate apply or compose
    const composed = await run(sb, ['compose', '--check']);
    expect([composed.code, composed.stdout, composed.stderr]).toEqual([0, '', '']);
    const layer = readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8');
    expect(layer).toContain('ctx unit scope begin');
    expect(layer).not.toContain('ctx unit task add');
    expect(layer).toContain('notes-stays: the workspace module law stays');
    const census = spawnSync(
      'bun',
      ['one-wave/text-census.ts', `--extra=${join(sb, 'AGENTS.generated.md')}`],
      { cwd: ROOT, encoding: 'utf8' },
    );
    const censusOut = census.stdout + census.stderr;
    const violations = censusOut
      .split('\n')
      .filter((line) =>
        /^(unknown-command|removed-name|removed-flag|lane-flag|forbidden-word|storage-token|old-alias|prompt-brief): /.test(line),
      );
    // The composed laws hold the stored value not_said, which the census's extra-file mode
    // counts as a printed-help token; every command and alias claim is clean.
    expect(violations.every((line) => line.startsWith('storage-token:'))).toBe(true);
    expect(violations.every((line) => line.includes('AGENTS.generated.md'))).toBe(true);
    expect(censusOut).not.toMatch(/^(unknown-command|old-alias):/m);
    expect(censusOut).toContain('canonical: 37 ctx unit, 5 ctx rhythm');
    // the corpus is declared records and the guide's post reads answer
    const doc = readFileSync(join(sb, '.contexture/docs/workspace/demo.md'), 'utf8');
    expect(doc).toContain('_change: "not_said"');
    expect(doc).toContain('_version: "1"');
    expect(doc).not.toContain('_born');
    const audit = await run(sb, ['docs', 'audit']);
    expect([audit.code, audit.stdout, audit.stderr]).toEqual([0, '', '']);
    const index = await run(sb, ['docs', 'query', '--index']);
    expect([index.code, index.stderr]).toEqual([0, '']);
    expect(index.stdout).toContain('index complete: 12 entries');
    for (const [slug] of docs) expect(index.stdout).toContain(slug);
    const read = await run(sb, ['docs', 'read', 'workspace', 'demo']);
    expect([read.code, read.stderr]).toEqual([0, '']);
    expect(read.stdout).toContain('@doc capability demo');
    const load = await run(sb, ['unit', 'load', 'u1']);
    expect([load.code, load.stderr]).toEqual([0, '']);
    const check = await run(sb, ['unit', 'check', 'u1']);
    expect([check.code, check.stderr]).toEqual([0, '']);
    const rhythm = await run(sb, ['rhythm', 'show', 'work']);
    expect([rhythm.code, rhythm.stderr]).toEqual([0, '']);
    expect(rhythm.stdout).toContain('SETTLE');
    expect(rhythm.stdout).not.toContain('REFRESH');
  });

  it('the guide record step 3 names the one catalog route, the kept data lines, and the true machine and renormalize sentences', () => {
    const guide = readFileSync(join(ROOT, 'docs/adoption.md'), 'utf8');
    const start = guide.indexOf('3. **Bring the extensions');
    const end = guide.indexOf('\n4. **Plan**', start);
    expect(start).toBeGreaterThan(0);
    expect(end).toBeGreaterThan(start);
    const step = guide.slice(start, end);
    // one route, the official catalog pin moved first (add then update), then the install by name in order
    const catalogAdd = step.indexOf(
      'ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>',
    );
    const catalogUpdate = step.indexOf('ctx extension catalog update official', catalogAdd);
    const installDocs = step.indexOf('ctx extension install docs-discipline', catalogUpdate);
    const installRhythms = step.indexOf('ctx extension install starter-rhythms', installDocs);
    expect(catalogAdd).toBeGreaterThan(-1);
    expect(catalogUpdate).toBeGreaterThan(catalogAdd);
    expect(installDocs).toBeGreaterThan(catalogUpdate);
    expect(installRhythms).toBeGreaterThan(installDocs);
    // no source install from an unpacked archive, no GitHub source, no scratch folder source, no step 6 pointer
    expect(step).not.toContain('.contexture/tmp/');
    expect(step).not.toContain('The manual path');
    expect(step).not.toContain('ctx extension install ahmetegesel/contexture/extensions/');
    expect(step).not.toContain("from the new release's source at the new tag");
    // the kept data lines as the binary prints them
    expect(step).toContain('`kept data of an uninstalled extension:`');
    expect(step).toContain(
      "it stays unconverted; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install <extension> by name (ctx extension install <extension>), then convert it with ctx migrate",
    );
    expect(step).toContain('`converted at data format 2; nothing owed`');
    expect(step).not.toContain('On both routes');
    expect(step).toContain('`docs-discipline` 1.16.1');
    expect(step).toContain('`starter-rhythms` 1.1.4');
    expect(step).toContain('`containers: none`');
    expect(step).toContain('declaration records as `_decl` records');
    expect(step).toContain("new release's sources");
    // the workspace module sentence and the one route in the refusal
    const plan = guide.slice(guide.indexOf('   A workspace module outside the four builtins'), guide.indexOf('### The machine migration'));
    expect(plan).toContain('A workspace module outside the four builtins is kept untouched.');
    expect(plan).not.toContain('kept and named in the plan');
    expect(plan).toContain('the one route that brings its new version');
    expect(plan).not.toContain('both routes that bring its new version');
    const refusalAdd = plan.indexOf(
      'ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>',
    );
    const refusalUpdate = plan.indexOf('ctx extension catalog update official', refusalAdd);
    const refusalInstall = plan.indexOf('ctx extension install <extension>', refusalUpdate);
    const refusalRetry = plan.indexOf('then a retry', refusalInstall);
    expect(refusalAdd).toBeGreaterThan(-1);
    expect(refusalUpdate).toBeGreaterThan(refusalAdd);
    expect(refusalInstall).toBeGreaterThan(refusalUpdate);
    expect(refusalRetry).toBeGreaterThan(refusalInstall);
    // the machine migration lines agree: format 2, old documents in place, a second ctx migrate
    const machine = guide.slice(guide.indexOf('### The machine migration'), guide.indexOf('### Verify and commit'));
    expect(machine).toContain('writes `record.format: 2` and `record.written-by`');
    expect(machine).not.toContain('stands at format 1');
    const afterMachine = guide.slice(
      guide.indexOf('The archive is the manual extraction artifact'),
      guide.indexOf('### Updating to v0.97.0'),
    );
    expect(afterMachine).toContain(
      'after it the drawer stands at record format 2 with its old documents still in place, and a second `ctx migrate` takes the record migration above',
    );
    // a format-0 migration prints the scoped renormalize command and a record migration prints none
    const commit = guide.slice(
      guide.indexOf('**Commit once**'),
      guide.indexOf('The archive is the manual extraction artifact'),
    );
    expect(commit).toContain(
      "a format-0 migration's closing lines print the scoped renormalize command for that commit; a record migration prints none",
    );
    const readme = readFileSync(join(ROOT, 'README.md'), 'utf8');
    expect(readme).toContain(
      "a format-0 migration's closing lines print the scoped renormalize command for that commit; a record migration prints none",
    );
    const extensions = readFileSync(join(ROOT, 'docs/extensions.md'), 'utf8');
    expect(extensions).toContain(
      "The preview's `containers:` line lists only the store containers a manifest declares with a `# container:` line",
    );
    expect(extensions).toContain("prints `containers: none` while its install still writes them");
  });

  it('names the loader among what the record migration brings in the guide, changelog, README, engine guide, drafts, and commands table', () => {
    const guide = readFileSync(join(ROOT, 'docs/adoption.md'), 'utf8');
    const step5 = guide.slice(guide.indexOf('5. **Migrate**'), guide.indexOf('\n### The machine migration'));
    expect(step5).toContain(
      "replaces every root loader that is contexture's own (`AGENTS.md` and every regular root copy such as `CLAUDE.md` or `GEMINI.md` whose first line is the contexture loader) by the binary's loader, backing the old bytes up under the migration backup's `root/` folder",
    );
    expect(step5).toContain(
      'keeps a foreign `AGENTS.md` untouched with the contexture loader staged at `.contexture/tmp/AGENTS.loader.md` for onboarding to swap in, as `ctx init` does',
    );
    expect(step5).toContain('a workspace at record format 2 whose root loader is still old is put right by `ctx migrate`');
    expect(guide).toContain(
      "the loader, laws, modules, storage configuration and onboarding arrive through `ctx init` or `ctx migrate`, and `ctx migrate`'s `record-format` step replaces a contexture-owned root loader with this ctx's loader",
    );
    const verify = guide.slice(guide.indexOf('### Verify and commit'), guide.indexOf('### Updating to v0.97.0'));
    expect(verify).toContain(
      "the record migration's `record-format` step already replaced every contexture-owned root loader with this ctx's loader",
    );
    const changelog = readFileSync(join(ROOT, 'CHANGELOG.md'), 'utf8');
    const unreleased = changelog.slice(changelog.indexOf('## [0.97.0]'), changelog.indexOf('## [0.96.0]'));
    expect(unreleased).toContain(
      "`ctx migrate`'s `record-format` step replaces every root loader that is contexture's own (`AGENTS.md` and every regular root copy such as `CLAUDE.md` or `GEMINI.md` whose first line is the contexture loader) by the binary's loader, backing the old bytes up under the migration backup's `root/` folder",
    );
    expect(unreleased).toContain(
      "a foreign `AGENTS.md` is kept untouched and the contexture loader staged at `.contexture/tmp/AGENTS.loader.md` for onboarding to swap in, as `ctx init` does; a workspace at record format 2 whose root loader is still old is put right by `ctx migrate`",
    );
    expect(unreleased).toContain('replaces every contexture-owned root loader with the binary\'s loader');
    expect(unreleased).toContain('so a migrated workspace ends on the new laws and the new loader');
    const readme = readFileSync(join(ROOT, 'README.md'), 'utf8');
    expect(readme).toContain(
      "`AGENTS.md` remains a small loader that `ctx migrate`'s `record-format` step brings to the latest release (the old bytes stand in the backup's `root/` folder)",
    );
    expect(readme).toContain(
      "at its `record-format` step replaces every contexture-owned root loader with this binary's loader (the old bytes stand in the backup's `root/` folder), keeps a foreign `AGENTS.md` untouched and stages the contexture loader at `.contexture/tmp/AGENTS.loader.md` as `ctx init` does",
    );
    const engine = readFileSync(join(ROOT, 'docs/the-engine.md'), 'utf8');
    expect(engine).toContain(
      "replaces every contexture-owned root loader with this binary's loader (`AGENTS.md` and every regular root copy such as `CLAUDE.md` or `GEMINI.md` whose first line is the contexture loader; the old bytes stand in the backup's `root/` folder)",
    );
    expect(engine).toContain('A workspace at record format 2 whose root loader is still old is put right by `ctx migrate`, which plans this step alone.');
    const engineDraft = readFileSync(join(ROOT, 'one-wave/drafts/the-engine.md'), 'utf8');
    expect(engineDraft).toContain(
      "every contexture-owned root loader replaced by the binary's loader with the old bytes backed up under the backup's `root/` folder",
    );
    expect(engineDraft).toContain('a workspace at record format 2 whose root loader is still old is put right by ctx migrate');
    const operationsDraft = readFileSync(join(ROOT, 'one-wave/drafts/operations.md'), 'utf8');
    expect(operationsDraft).toContain(
      "every contexture-owned root loader replaced by the binary's loader with the old bytes backed up under the backup's `root/` folder",
    );
    const commands = readFileSync(join(ROOT, 'one-wave/tables/commands.md'), 'utf8');
    expect(commands).toContain(
      "replace every contexture-owned root loader with the binary's loader, backing the old bytes up under the backup's `root/` folder, keeping a foreign `AGENTS.md` untouched and staging the contexture loader at `.contexture/tmp/AGENTS.loader.md` as `ctx init` does",
    );
    expect(commands).toContain("AGENTS.md: replace the old contexture loader with this ctx's loader (backed up under root/)");
  });

  it('replaces contexture-owned root loaders at record-format, stages the loader for a foreign AGENTS.md, repairs a format 2 loader, resumes a killed step whole, and walks a boot on the new laws', async () => {
    const baseLoader = readFileSync(join(ROOT, 'base', 'AGENTS.md'));
    const retired = /\bctx unit (?:stamp|audit|refresh|transfer)\b/;
    const expectBootWalk = async (sb: string): Promise<void> => {
      const composed = await run(sb, ['compose', '--check']);
      expect([composed.code, composed.stdout, composed.stderr]).toEqual([0, '', '']);
      const list = await run(sb, ['unit', 'list']);
      expect([list.code, list.stderr]).toEqual([0, '']);
      const load = await run(sb, ['unit', 'load', 'u1']);
      expect([load.code, load.stderr]).toEqual([0, '']);
      const check = await run(sb, ['unit', 'check', 'u1']);
      expect([check.code, check.stderr]).toEqual([0, '']);
      const rhythm = await run(sb, ['rhythm', 'current', 'u1']);
      expect([rhythm.code, rhythm.stderr]).toEqual([0, '']);
      for (const r of [list, load, check, rhythm]) {
        expect(r.stdout).not.toMatch(retired);
        expect(r.stdout + r.stderr).not.toContain('is gone');
      }
      const loader = readFileSync(join(sb, 'AGENTS.md'), 'utf8');
      expect(loader).toContain(
        'an explicit instruction to begin a named or immediate task and proceed is the confirmation',
      );
      expect(loader).not.toContain('ground check, and stamp');
      expect(loader).not.toMatch(retired);
      const layer = readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8');
      expect(layer).toContain('no stamp is written at boot');
      expect(layer).not.toMatch(retired);
    };

    // a format 1 drawer with old AGENTS.md and regular root copies: the dry run names each loader
    // file and the run replaces them with this ctx's loader, old bytes backed up under root/
    const sb = stageFormatOne('posix', 'records-loaders');
    plantUnit(sb, 'u1');
    put(join(sb, 'AGENTS.md'), OLD_LOADER);
    put(join(sb, 'CLAUDE.md'), OLD_LOADER);
    put(join(sb, 'GEMINI.md'), OLD_LOADER);
    put(join(sb, 'NOTES.md'), '# team notes\na non-loader root file\n');
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain(
      "    loaders:\n      AGENTS.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n      CLAUDE.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n      GEMINI.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n",
    );
    expect(dry.stdout).not.toContain('NOTES.md:');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain('  loaders: replaced AGENTS.md, CLAUDE.md, GEMINI.md; backed up 3 under root/');
    for (const name of ['AGENTS.md', 'CLAUDE.md', 'GEMINI.md']) {
      expect(readFileSync(join(sb, name)).equals(baseLoader), name).toBe(true);
      expect(readFileSync(join(backupDir(sb), 'root', name), 'utf8'), name).toBe(OLD_LOADER);
    }
    expect(readFileSync(join(sb, 'NOTES.md'), 'utf8')).toBe('# team notes\na non-loader root file\n');
    expect(existsSync(join(backupDir(sb), 'root/NOTES.md'))).toBe(false);
    await expectBootWalk(sb);

    // a foreign AGENTS.md is kept untouched and this ctx's loader is staged for onboarding
    const foreign = stageFormatOne('posix', 'records-loaders-foreign');
    plantUnit(foreign, 'u1');
    const foreignBytes = '# Team rules\n\nour own loader stays\n';
    put(join(foreign, 'AGENTS.md'), foreignBytes);
    const fdry = await run(foreign, ['migrate', '--dry-run']);
    expect([fdry.code, fdry.stderr]).toEqual([0, '']);
    expect(fdry.stdout).toContain(
      "      AGENTS.md: kept, not a contexture loader; stage this ctx's loader at .contexture/tmp/AGENTS.loader.md\n",
    );
    const fr = await run(foreign, ['migrate']);
    expect([fr.code, fr.stderr]).toEqual([0, '']);
    expect(fr.stdout).toContain(
      '  loaders: none replaced; kept AGENTS.md as a foreign loader; staged .contexture/tmp/AGENTS.loader.md',
    );
    expect(readFileSync(join(foreign, 'AGENTS.md'), 'utf8')).toBe(foreignBytes);
    expect(readFileSync(join(foreign, '.contexture/tmp/AGENTS.loader.md')).equals(baseLoader)).toBe(true);
    expect(existsSync(join(backupDir(foreign), 'root/AGENTS.md'))).toBe(false);

    // a workspace at record format 2 written by this ctx whose loader is still old is put right
    // by ctx migrate planning record-format alone
    const atTwo = stageFormatOne('posix', 'records-loaders-format2');
    plantUnit(atTwo, 'u1');
    const firstRun = await run(atTwo, ['migrate']);
    expect([firstRun.code, firstRun.stderr]).toEqual([0, '']);
    expect(cfg(atTwo)).toContain('record.format: 2');
    put(join(atTwo, 'AGENTS.md'), OLD_LOADER);
    put(join(atTwo, 'CLAUDE.md'), OLD_LOADER);
    const madeBefore = backups(atTwo);
    const repairDry = await run(atTwo, ['migrate', '--dry-run']);
    expect([repairDry.code, repairDry.stderr]).toEqual([0, '']);
    expect(repairDry.stdout).toContain('step record-format:');
    expect(repairDry.stdout).not.toContain('step records-2');
    expect(repairDry.stdout).toContain(
      "      AGENTS.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n",
    );
    expect(repairDry.stdout).toContain(
      "      CLAUDE.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n",
    );
    expect(repairDry.stdout).toContain('dry run: 1 step, nothing written');
    const repair = await run(atTwo, ['migrate']);
    expect([repair.code, repair.stderr]).toEqual([0, '']);
    expect(repair.stdout).toContain('  loaders: replaced AGENTS.md, CLAUDE.md; backed up 2 under root/');
    expect(readFileSync(join(atTwo, 'AGENTS.md')).equals(baseLoader)).toBe(true);
    expect(readFileSync(join(atTwo, 'CLAUDE.md')).equals(baseLoader)).toBe(true);
    const repairBackup = backups(atTwo).find((n) => !madeBefore.includes(n));
    expect(repairBackup).toBeDefined();
    expect(readFileSync(join(atTwo, '.contexture/backups', repairBackup!, 'root/AGENTS.md'), 'utf8')).toBe(OLD_LOADER);
    expect(readFileSync(join(atTwo, '.contexture/backups', repairBackup!, 'root/CLAUDE.md'), 'utf8')).toBe(OLD_LOADER);

    // a run killed inside record-format leaves one loader replaced and the other old, no stamp;
    // running ctx migrate again ends whole with the backup holding both old loaders
    const killed = stageFormatOne('posix', 'records-loaders-killed');
    plantUnit(killed, 'u1');
    put(join(killed, 'AGENTS.md'), OLD_LOADER);
    put(join(killed, 'CLAUDE.md'), OLD_LOADER);
    const stopped = await run(killed, ['migrate'], { CTX_MIGRATE_TEST_STOP: 'records-2' });
    expect(stopped.code).toBe(1);
    expect(stopped.stderr).toBe(
      'ctx migrate: error: stopped by CTX_MIGRATE_TEST_STOP after the step stamp (ERR_INVALID_ARGUMENT)\n',
    );
    put(join(killed, 'AGENTS.md'), baseLoader);
    expect(cfg(killed)).toContain('record.format: 1');
    expect(existsSync(join(killed, '.contexture/tmp/migrate/state/steps/record-format'))).toBe(false);
    const resumed = await run(killed, ['migrate']);
    expect([resumed.code, resumed.stderr]).toEqual([0, '']);
    expect(resumed.stdout).toContain('resuming from the last stamped step');
    expect(resumed.stdout).toContain(
      '  loaders: replaced CLAUDE.md; backed up 1 under root/; kept AGENTS.md unchanged',
    );
    expect(readFileSync(join(killed, 'AGENTS.md')).equals(baseLoader)).toBe(true);
    expect(readFileSync(join(killed, 'CLAUDE.md')).equals(baseLoader)).toBe(true);
    expect(readFileSync(join(backupDir(killed), 'root/AGENTS.md'), 'utf8')).toBe(OLD_LOADER);
    expect(readFileSync(join(backupDir(killed), 'root/CLAUDE.md'), 'utf8')).toBe(OLD_LOADER);
    expect(cfg(killed)).toContain('record.format: 2');
    expect(existsSync(join(killed, '.contexture/tmp/migrate/state'))).toBe(false);
  });

  it('names kept data of an uninstalled extension in the dry run and the run, writes nothing of it, and leaves it for the way after the switch', async () => {
    const sb = stageFormatOne('posix', 'kept-data-naming');
    plantUnit(sb, 'u1');
    const docs = await stageKeptDocs(sb);
    const beforeHashes = docHashes(docs, sb);
    const beforeTree = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain(KEPT_DOCS_LINE);
    expect(treeState(join(sb, '.contexture'))).toBe(beforeTree);
    const docsTree = treeState(join(sb, '.contexture/docs'));
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toContain(KEPT_DOCS_LINE);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(treeState(join(sb, '.contexture/docs'))).toBe(docsTree);
    expect(docHashes(docs, sb)).toEqual(beforeHashes);
    expect(backups(sb).length).toBe(1);
    expect(backupDocsBytes(sb)).toEqual([]);
    const again = await run(sb, ['migrate', '--dry-run']);
    expect([again.code, again.stderr]).toEqual([0, '']);
    expect(again.stdout).toContain(KEPT_DOCS_LINE);
    expect(again.stdout).toContain('nothing to migrate, nothing written');
  });

  it('walks the catalog route at format 1 for docs-discipline uninstalled with its old data kept to format 2 records, then names kept data at data format 2 converted with nothing owed', async () => {
    const sb = stageFormatOne('posix', 'kept-data-before-switch');
    plantUnit(sb, 'u1');
    const docs = await stageKeptDocs(sb);
    const oldHashes = docHashes(docs, sb);
    // before the route the dry run names the kept data at the old format and what is owed
    const before = await run(sb, ['migrate', '--dry-run']);
    expect([before.code, before.stderr]).toEqual([0, '']);
    expect(before.stdout).toContain(KEPT_DOCS_LINE);
    expect(before.stdout).toContain('dry run: 3 steps, nothing written');
    const route = await stageReleaseRoute(sb);
    try {
      const runs = await runReleaseRoute(sb, route);
      expect(runs.docs.stdout).toContain('took back the kept data of docs');
      expectReleaseLines(sb, route);
    } finally {
      await route.close();
    }
    expect(existsSync(join(sb, '.contexture/extensions/.state/retained/docs'))).toBe(false);
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect(dry.code, dry.stderr).toBe(0);
    expect(dry.stderr).toContain('docs upgrade: conversion counts:');
    expect(dry.stdout).not.toContain('kept data of an uninstalled extension');
    expect(dry.stdout).toContain('docs: data format 1 -> 2');
    expect(dry.stdout).toContain('dry run: 4 steps, nothing written');
    const r = await run(sb, ['migrate']);
    expect(r.code, r.stderr).toBe(0);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(r.stdout).toContain('extension-data-format: docs upgraded to 2');
    expect(recordField(sb, 'docs-discipline', 'data-format docs')).toBe('2');
    const audit = await run(sb, ['docs', 'audit']);
    expect([audit.code, audit.stdout, audit.stderr]).toEqual([0, '', '']);
    const index = await run(sb, ['docs', 'query', '--index']);
    expect([index.code, index.stderr]).toEqual([0, '']);
    expect(index.stdout).toContain('index complete: 12 entries');
    for (const [slug] of docs) expect(index.stdout).toContain(slug);
    expect(backupDocsBytes(sb)).toEqual(oldHashes);
    // kept data already at data format 2: the uninstall keeps the converted corpus's data, and
    // the dry run names it converted with nothing owed, no route or migrate command on its line
    const un = await run(sb, ['extension', 'uninstall', 'docs-discipline', '--keep-data']);
    expect(un.code, un.stdout + un.stderr).toBe(0);
    const kept = await run(sb, ['migrate', '--dry-run']);
    expect([kept.code, kept.stderr]).toEqual([0, '']);
    const keptLine = kept.stdout
      .split('\n')
      .find((line) => line.includes('kept data of an uninstalled extension:')) ?? '';
    expect(keptLine).toBe(
      '  kept data of an uninstalled extension: docs holds 13 keys, kept by docs-discipline 1.16.1; converted at data format 2; nothing owed',
    );
    expect(keptLine).not.toContain('ctx extension install');
    expect(keptLine).not.toContain('ctx migrate');
    expect(kept.stdout).toContain('nothing to migrate, nothing written');
  });

  it('names kept data at the switch and brings the kept corpus to records after a reinstall only after the switch and a second ctx migrate', async () => {
    const sb = stageFormatOne('posix', 'kept-data-after-switch');
    plantUnit(sb, 'u1');
    const docs = await stageKeptDocs(sb);
    const oldHashes = docHashes(docs, sb);
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain(KEPT_DOCS_LINE);
    const docsTree = treeState(join(sb, '.contexture/docs'));
    const first = await run(sb, ['migrate']);
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(first.stdout).toContain(KEPT_DOCS_LINE);
    expect(cfg(sb)).toContain('record.format: 2');
    expect(treeState(join(sb, '.contexture/docs'))).toBe(docsTree);
    expect(docHashes(docs, sb)).toEqual(oldHashes);
    expect(backups(sb).length).toBe(1);
    expect(backupDocsBytes(sb)).toEqual([]);
    const idle = await run(sb, ['migrate', '--dry-run']);
    expect([idle.code, idle.stderr]).toEqual([0, '']);
    expect(idle.stdout).toContain(KEPT_DOCS_LINE);
    expect(idle.stdout).toContain('nothing to migrate, nothing written');
    const install = await run(sb, ['extension', 'install', join(ROOT, 'extensions/docs-discipline')]);
    expect(install.code, install.stdout + install.stderr).toBe(0);
    expect(install.stdout).toContain('took back the kept data of docs');
    expect(install.stdout + install.stderr).toContain('the docs corpus is at its old data format; ctx migrate is owed to convert it');
    expect(recordField(sb, 'docs-discipline', 'data-format docs')).toBe('1');
    const dry2 = await run(sb, ['migrate', '--dry-run']);
    expect(dry2.code, dry2.stderr).toBe(0);
    expect(dry2.stderr).toContain('docs upgrade: conversion counts:');
    expect(dry2.stdout).toContain('step extension-data-format');
    expect(dry2.stdout).not.toContain('step records-2');
    expect(dry2.stdout).not.toContain('step records-cleanup');
    expect(dry2.stdout).toContain('docs: data format 1 -> 2');
    expect(dry2.stdout).toContain('dry run: 1 step, nothing written');
    const second = await run(sb, ['migrate']);
    expect(second.code, second.stderr).toBe(0);
    expect(second.stdout).toContain('extension-data-format: docs upgraded to 2');
    expect(second.stdout).not.toContain('records-2:');
    expect(recordField(sb, 'docs-discipline', 'data-format docs')).toBe('2');
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/docs-authoring.md'))).toBe(true);
    expect(existsSync(join(sb, '.contexture/extensions/rhythms/docs-drift.md'))).toBe(true);
    const audit = await run(sb, ['docs', 'audit']);
    expect([audit.code, audit.stdout, audit.stderr]).toEqual([0, '', '']);
    const index = await run(sb, ['docs', 'query', '--index']);
    expect([index.code, index.stderr]).toEqual([0, '']);
    expect(index.stdout).toContain('index complete: 12 entries');
    for (const [slug] of docs) expect(index.stdout).toContain(slug);
    expect(backups(sb).length).toBe(2);
    expect(backupDocsBytes(sb)).toEqual(oldHashes);
  });

  it('dry-runs zero idea declarations and lands no idea declaration when the ideas module is absent', async () => {
    const sb = stageFormatOne('posix', 'records-no-ideas');
    plantUnit(sb, 'u1');
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('ideas: 0 (none); idea declarations 0');
    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(existsSync(join(sb, '.contexture/ideas/_decl/idea'))).toBe(false);
    expect(existsSync(join(sb, '.contexture/ideas/_decl'))).toBe(false);
  });

  it('lands anchor blocks, anchor text, recipe header and hash lines, and header values as original text, and prints warnings by kind and key', async () => {
    const sb = stageFormatOne('posix', 'records-losses-warnings');
    plantUnit(sb, 'u1');
    put(
      join(sb, RECORD_ROOT, 'u1/state.md'),
      'status: PAUSED\ncurrent_anchor: A2\nobjective: "u1 objective"\nrepos: [contexture]\n',
    );
    put(
      join(sb, RECORD_ROOT, 'u1/backlog.md'),
      '@task blocked-task\n  STATUS: BLOCKED\n  OBJECTIVE: "blocked task"\n\n@task done-task\n  STATUS: DONE\n  OBJECTIVE: "done task"\n',
    );
    put(
      join(sb, RECORD_ROOT, 'u1/journal.md'),
      '@anchor A1 ("continues A0", attention: boot receipt; objective: keep it)\n@anchor A2 2026-12-25\n\n@entry 2026-12-25-event-1\n  ANCHOR: A2\n  WHAT: "a plain old entry"\n  THREAD: none\n',
    );
    put(
      join(sb, RECORD_ROOT, 'u1/lanes/lane-one/recipe.md'),
      '# recipe grammar: lane-one\n@recipe lane-one\n  UNIT: storage (ACTIVE, A24)\n  LANE: lane-one (carried note)\n  BRANCH: main\n\nGOAL ::\n  the lane goal\n\nREPORT (ctx lane report u l, the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  VERDICT :: done\n\nBOUNDARY (hard rules) ::\n  1. rule one\n',
    );
    put(
      join(sb, RECORD_ROOT, 'u1/lanes/lane-one/journal.md'),
      '@anchor A1 2026-12-25\n\n@entry 2026-12-25-lane-event-1\n  WHAT: "the lane took one step"\n  THREAD: none\n\n@anchor A2 2026-12-26\norphan block line one\norphan block line two\n',
    );
    put(join(sb, RECORD_ROOT, 'u1/lanes/lane-two/recipe.md'), '');
    const block = 'orphan block line one\norphan block line two';
    const slug = `opaque-${createHash('sha256').update(block).digest('hex').slice(0, 12)}`;
    const before = treeState(join(sb, '.contexture'));
    const dry = await run(sb, ['migrate', '--dry-run']);
    expect([dry.code, dry.stderr]).toEqual([0, '']);
    expect(dry.stdout).toContain('      u1: unit 1, scope 2, finding 1, entry 1, lane 2, lane journal 2, original 11 lines in 4 records');
    expect(dry.stdout).toContain('entries: 1 (live 1, closed 0); period markers dropped: 1 unit journal, 2 lane journal (3 total)');
    expect(dry.stdout).toContain('anchor lines with text kept: unit 1, lane 0; anchor-following blocks kept as lane journal records: 1');
    expect(dry.stdout).toContain('lanes: 2 (recipes 2, journals 1, reports 1); lane entries: 1 (live 1, closed 0); lane anchors dropped 2');
    expect(dry.stdout).toContain('original kept: 11 lines in 4 records (unit 2, scope 1, finding 0, entry 0, lane 6, lane journal 2; store declaration lines 0, retired ids 0)');
    expect(dry.stdout).toContain('warnings: 4');
    expect(dry.stdout).toContain('      unknown status unit u1: PAUSED');
    expect(dry.stdout).toContain('      unknown status u1/scope/blocked-task: BLOCKED');
    expect(dry.stdout).toContain('      missing receipt u1/scope/done-task');
    expect(dry.stdout).toContain('      missing recipe unit u1/lane/lane-two');
    expect(dry.stdout).toContain(`      unit u1 lane/lane-one/journal: orphan block line one -> ${slug}`);
    expect(dry.stdout).toContain('dropped: current anchors 1, period markers unit 1, period markers lane 2, rhythm files unowned 0, duplicate rhythms 0 (total 4)');
    expect(treeState(join(sb, '.contexture'))).toBe(before);
    expect(backups(sb)).toEqual([]);

    const r = await run(sb, ['migrate']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    const blockGet = await run(sb, ['unit', 'get', `unit#u1/lane/lane-one/journal/${slug}`]);
    expect([blockGet.code, blockGet.stderr]).toEqual([0, '']);
    expect(blockGet.stdout).toContain('orphan block line one');
    expect(blockGet.stdout).toContain('orphan block line two');
    const oldBlockGet = await run(sb, ['unit', 'get', `unit#u1/lane/lane-one/journal/1970-01-01-${slug}`]);
    expect([oldBlockGet.code, oldBlockGet.stderr]).toEqual([0, '']);
    expect(oldBlockGet.stdout).toBe(blockGet.stdout);
    const blockRec = readFileSync(join(sb, RECORD_ROOT, 'u1/lane/lane-one/journal', `${slug}.md`), 'utf8');
    expect(blockRec).not.toContain('date:');
    expect(slug.startsWith('opaque-')).toBe(true);
    expect(slug).not.toContain('1970');
    const unitCheck = await run(sb, ['unit', 'check', 'u1']);
    expect([unitCheck.code, unitCheck.stderr]).toEqual([0, '']);
    const unitGet = await run(sb, ['unit', 'get', 'unit#u1']);
    expect([unitGet.code, unitGet.stderr]).toEqual([0, '']);
    expect(unitGet.stdout).toContain('@anchor A1 ("continues A0", attention: boot receipt; objective: keep it)');
    expect(unitGet.stdout).toContain('status: PAUSED');
    const scopeGet = await run(sb, ['unit', 'get', 'unit#u1/scope/blocked-task']);
    expect([scopeGet.code, scopeGet.stderr]).toEqual([0, '']);
    expect(scopeGet.stdout).toContain('STATUS: BLOCKED');
    const laneText = readFileSync(join(sb, RECORD_ROOT, 'u1/lane/lane-one.md'), 'utf8');
    for (const line of [
      '# recipe grammar: lane-one',
      'UNIT: storage (ACTIVE, A24)',
      'LANE: lane-one (carried note)',
      'GOAL ::',
      'REPORT (ctx lane report u l, the body on stdin; self-sufficient: the dispatcher reads only the report) ::',
      'BOUNDARY (hard rules) ::',
    ]) {
      expect(laneText).toContain(line);
    }
  });
});
