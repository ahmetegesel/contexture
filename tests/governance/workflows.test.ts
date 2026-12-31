import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { projectsOf } from '../support/areas';
import { versionOf } from '../support/laws';
import { TRIPLES, UNIX_TRIPLES, WINDOWS_TRIPLES } from '../support/release';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { atTop, git, text } from './walk';

type Step = { name?: string; uses?: string; run?: string; if?: string; 'timeout-minutes'?: number; env?: Record<string, string>; with?: Record<string, unknown> };
type Job = {
  'runs-on'?: string;
  'timeout-minutes'?: number;
  needs?: string | string[];
  if?: string;
  permissions?: Record<string, string>;
  env?: Record<string, string>;
  defaults?: { run?: { shell?: string } };
  strategy?: { 'max-parallel'?: number; matrix?: { include?: Record<string, string | number | boolean>[]; os?: string[] } };
  steps?: Step[];
};
type Workflow = { on?: Record<string, Record<string, unknown> | null>; permissions?: Record<string, string>; jobs?: Record<string, Job> };

const RELEASE = '.github/workflows/release.yml';
const TEST = '.github/workflows/test.yml';

// a workflow read as data through bun's YAML reader: bun is the suite's own runner, and no YAML
// package is a dependency; a file that is not YAML refuses (the reader's error is caught and
// exits 1, since bun 1.3.13 ends rc 0 with no output when it escapes after a read of stdin)
const READER = 'try { process.stdout.write(JSON.stringify(Bun.YAML.parse(require("node:fs").readFileSync(0, "utf8")))) } catch (e) { console.error(e.message); process.exit(1) }';

function parse(body: string): Workflow {
  const r = spawnSync('bun', ['-e', READER], { input: body, encoding: 'utf8' });
  if (r.status !== 0 || r.stdout === '') throw new Error(`not YAML: ${r.error ?? r.stderr}`);
  return JSON.parse(r.stdout) as Workflow;
}

const read = (rel: string): Workflow => parse(text(join(ROOT, rel)));
const steps = (job: Job | undefined): Step[] => job?.steps ?? [];
const runs = (job: Job | undefined): string[] => steps(job).map((s) => s.run ?? '');
const plant = (w: Workflow, edit: (c: Workflow) => void): Workflow => {
  const c = structuredClone(w);
  edit(c);
  return c;
};

// the actions a workflow may use: GitHub's own, and bun's setup, each at a pinned major version
const ACTIONS = ['actions/checkout@v7', 'actions/upload-artifact@v7', 'actions/download-artifact@v8', 'oven-sh/setup-bun@v2'];

// each shipped triple's build runner: the apple ones on a macOS arm64 runner (the x86_64 one
// cross built there), x86_64 musl on an x86_64 Ubuntu runner, aarch64 musl on an arm64 one, and
// the Windows ones on their own Windows runners
const RUNNER: Record<string, RegExp> = {
  'aarch64-apple-darwin': /^macos-(latest|1[4-9]|[2-9]\d)$/,
  'x86_64-apple-darwin': /^macos-(latest|1[4-9]|[2-9]\d)$/,
  'x86_64-unknown-linux-musl': /^ubuntu-(latest|\d+\.\d+)$/,
  'aarch64-unknown-linux-musl': /^ubuntu-\d+\.\d+-arm$/,
  'x86_64-pc-windows-msvc': /^windows-latest$/,
  'aarch64-pc-windows-msvc': /^windows-11-arm$/,
};

// the unix build legs: the two Linux triples in the build job and the two apple triples in one
// macos job that runs one architecture at a time (max-parallel 1) and builds ctx and the three
// extension binaries together, each uploading its ctx and extension dist artifacts
function platforms(w: Workflow): string[] {
  const out: string[] = [];
  const build = w.jobs?.build;
  const macos = w.jobs?.macos;
  if (!macos) return ['no macos job builds the apple triples'];
  const b = build?.strategy?.matrix?.include ?? [];
  const m = macos.strategy?.matrix?.include ?? [];
  const legs = [...b, ...m];
  const named = legs.map((l) => String(l.triple ?? ''));
  if ([...named].sort().join(' ') !== [...UNIX_TRIPLES].sort().join(' ')) out.push(`the build and macos legs ${named.join(' ')} are not the unix triples`);
  for (const l of legs) if (!RUNNER[String(l.triple ?? '')]?.test(String(l.runner ?? ''))) out.push(`${l.triple} builds on ${l.runner}`);
  for (const [name, job] of [['build', build], ['macos', macos]] as const) {
    if (job?.['runs-on'] !== '${{ matrix.runner }}') out.push(`the ${name} job runs on another runner than its leg names`);
    if (!(job?.if ?? '').includes("!contains(github.ref_name, '-windows')")) out.push(`the ${name} job runs on a -windows tag`);
  }
  if (macos.defaults?.run?.shell !== 'bash') out.push('the macos job shell is not bash');
  if (macos['timeout-minutes'] !== 60) out.push(`the macos job timeout is ${macos['timeout-minutes'] ?? 'unset'}, not 60`);
  if (macos.strategy?.['max-parallel'] !== 1) out.push('the macos job does not run one architecture at a time (max-parallel 1)');
  const smoking = m.filter((l) => l.smoke === true).map((l) => String(l.triple ?? ''));
  if (smoking.join(' ') !== 'aarch64-apple-darwin') out.push(`the macos rows smoke ${smoking.join(' ') || 'nothing'}, not aarch64-apple-darwin alone`);
  const r = steps(macos);
  const body = r.map((s) => s.run ?? '').join('\n');
  if (!body.includes('cargo build --release --locked --manifest-path base/Cargo.toml --target ${{ matrix.triple }}')) out.push('the macos job builds no ctx with the matrix target');
  if (!r.some((s) => (s.run ?? '').includes('bun run release:archive ${{ matrix.triple }}') && (s.run ?? '').includes('../dist'))) out.push('the macos job assembles no ctx archive');
  if (!body.includes('cp "target/${{ matrix.triple }}/release/ctx" "dist/contexture-${{ matrix.triple }}"')) out.push('the macos job places no bare unix binary');
  const smoke = r.findIndex((s) => (s.run ?? '').includes('bun run smoke:archive'));
  if (smoke < 0) out.push('the macos job runs no archive smoke');
  else if (r[smoke]!.if !== 'matrix.smoke') out.push('the macos smoke does not run on the smoking row alone');
  if (!r.some((s) => s.uses?.startsWith('actions/upload-artifact@') && s.with?.name === 'contexture-${{ matrix.triple }}')) out.push('the macos job uploads no ctx dist');
  for (const crate of ['docs-discipline', 'ast-doc-graph', 'toolchain-filters']) {
    if (!body.includes(`extensions/${crate}/rust/Cargo.toml`)) out.push(`the macos job builds no ${crate}`);
  }
  if (!body.includes('rust/dist/')) out.push('the macos job stages no extension manifest dist path');
  if (!r.some((s) => s.uses?.startsWith('actions/upload-artifact@') && s.with?.name === 'extension-dist-${{ matrix.triple }}')) out.push('the macos job uploads no extension dist');
  return out;
}

// the Windows archives line: the two Windows triples on their runners, with no cargo test, in the
// linear order build ctx, assemble the archive, place the bare .exe with its sum, run the machine
// smoke, and upload, on a -windows tag or a dispatch alone; the main tag never runs the job, and the
// tag check strips the -windows suffix so the tag names the base version; a guard reads the base
// tag's tree and refuses an extensions/ difference
function windowsArchive(w: Workflow): string[] {
  const out: string[] = [];
  const job = w.jobs?.windows;
  if (!job) return ['no windows job builds the Windows archives'];
  if (job['runs-on'] !== '${{ matrix.runner }}') out.push('the windows job runs on another runner than its leg names');
  if (job.defaults?.run?.shell !== 'bash') out.push('the windows job shell is not bash');
  const rows = job.strategy?.matrix?.include ?? [];
  const named = rows.map((l) => String(l.triple ?? ''));
  if ([...named].sort().join(' ') !== [...WINDOWS_TRIPLES].sort().join(' ')) out.push(`the windows legs ${named.join(' ')} are not the Windows triples`);
  for (const l of rows) if (!RUNNER[String(l.triple ?? '')]?.test(String(l.runner ?? ''))) out.push(`${l.triple} builds on ${l.runner}`);
  const cond = job.if ?? '';
  if (!cond.includes("contains(github.ref_name, '-windows')")) out.push('the windows job runs on no -windows tag');
  if (!cond.includes("github.event_name == 'workflow_dispatch'")) out.push('the windows job is left out of a dispatch');
  const all = steps(job);
  const r = runs(job);
  if (r.some((s) => /^\s*cargo test\b/.test(s))) out.push('the windows job runs a cargo test');
  const build = r.findIndex((s) => s.startsWith('cargo build --release --locked'));
  const archive = r.findIndex((s) => s.includes('bun run release:archive ${{ matrix.triple }}') && s.includes('ctx.exe'));
  const bare = r.findIndex(
    (s) =>
      s.includes('cp "target/${{ matrix.triple }}/release/ctx.exe" "dist/contexture-${{ matrix.triple }}.exe"') &&
      (s.includes('sha256sum "contexture-${{ matrix.triple }}.exe" >> SHA256SUMS') || s.includes('shasum -a 256 "contexture-${{ matrix.triple }}.exe" >> SHA256SUMS')),
  );
  const smoke = r.findIndex((s) => s.includes('bun run smoke:archive'));
  const upload = all.findIndex((s) => s.uses?.startsWith('actions/upload-artifact@'));
  if (build < 0) out.push('the windows job builds no release binary');
  if (archive < 0) out.push('the windows job assembles no ctx.exe archive');
  if (bare < 0) out.push('the windows job places no bare .exe with its sum');
  if (smoke < 0) out.push('the windows job runs no archive smoke');
  if (upload < 0) out.push('the windows job uploads no archive');
  if (upload >= 0 && build >= 0 && archive >= 0 && bare >= 0 && smoke >= 0 && !(build < archive && archive < bare && bare < smoke && smoke < upload))
    out.push('the windows job steps are not build, archive, bare asset with its sum, machine smoke, upload in that order');
  const body = r.join('\n');
  if (!body.includes('tag=${tag%-windows}') && !body.includes('%-windows')) out.push('the windows tag check does not strip the -windows suffix');
  if (!body.includes('refs/tags/v$version')) out.push('the windows guard names no base tag');
  if (!body.includes('git diff --quiet')) out.push('the windows guard diffs no extensions tree');
  if (!steps(job).some((s) => String(s.with?.['fetch-depth']) === '0')) out.push('the windows job fetches no history for the base tag');
  return out;
}

// the Windows Release: its own publish job, gated on both Windows rows and the smoke, created
// with --latest=false so releases/latest stays the unix Release, its own SHA256SUMS over its five
// files, and the notes naming the base Release and the tagged install
function windowsRelease(w: Workflow): string[] {
  const out: string[] = [];
  const job = w.jobs?.['publish-windows'];
  if (!job) return ['no publish-windows job makes the Windows Release'];
  const needs = [job.needs ?? []].flat();
  if (!needs.includes('windows')) out.push('the Windows Release waits for no windows job');
  if (needs.includes('build')) out.push('the Windows Release waits on the unix build');
  const gate = job.if ?? '';
  if (!gate.includes("contains(github.ref_name, '-windows')")) out.push('the Windows Release runs off a -windows tag');
  if (!gate.includes("needs.windows.result == 'success'")) out.push('the Windows Release ignores the windows rows');
  if (!gate.includes("!inputs.build_only")) out.push('the Windows Release ignores the build_only input');
  const r = runs(job);
  const create = r.findIndex((s) => /gh release create \S+ --draft\b/.test(s));
  const edit = r.findIndex((s) => /gh release edit \S+ --draft=false/.test(s));
  if (create < 0) out.push('no step makes the Windows draft Release');
  if (edit < 0) out.push('no step publishes the Windows draft');
  if (create >= 0 && edit >= 0 && edit < create) out.push('the Windows Release is published before its draft holds the assets');
  if (create >= 0 && !/\s--latest=false\b/.test(r[create]!)) out.push('the Windows Release is made latest');
  if (r.filter((s) => s.includes('gh release create')).length !== 1) out.push('a Windows Release is made other than once as a draft');
  if (!r.some((s) => s.includes('sha256sum -c'))) out.push('the Windows Release checks no sums');
  if (!r.some((s) => s.includes('dist/*/contexture-*.tar.gz') && s.includes('bare/*') && /\bSHA256SUMS$/.test(s.trim()))) out.push('the Windows Release attaches no archives, bare .exe assets and SHA256SUMS');
  const notes = r.join('\n');
  for (const t of WINDOWS_TRIPLES) if (!notes.includes(t)) out.push(`the Windows Release notes name no ${t}`);
  if (!notes.includes('hosted tested')) out.push('the Windows Release notes call no asset hosted tested');
  if (!notes.includes('unverified on a real Windows machine')) out.push('the Windows Release notes call no asset unverified on a real machine');
  if (!notes.includes('-Tag')) out.push('the Windows Release notes name no -Tag install');
  if (!notes.includes('--tag')) out.push('the Windows Release notes name no --tag install');
  return out;
}

// the main Release: the unix build and the extension archives, never the windows job; its notes
// name the paired Windows Release and tell a workspace at record format 1 how it moves with
// ctx migrate at this release, and it is the latest Release (no --latest=false)
function mainRelease(w: Workflow): string[] {
  const out: string[] = [];
  const job = w.jobs?.publish;
  if (!job) return ['no publish job makes the main Release'];
  const needs = [job.needs ?? []].flat();
  if (!needs.includes('build')) out.push('the main Release waits for no build');
  if (needs.includes('windows')) out.push('the main Release waits on Windows');
  if (!needs.includes('extensions-archive')) out.push('the main Release waits for no extension archives');
  if (!needs.includes('macos')) out.push('the main Release waits for no macos job');
  const gate = job.if ?? '';
  if (!gate.includes("!contains(github.ref_name, '-windows')")) out.push('the main Release can run on a -windows tag');
  if (!gate.includes("needs.build.result == 'success'")) out.push('the main Release ignores the unix build');
  if (!gate.includes("needs.extensions-archive.result == 'success'")) out.push('the main Release ignores the extension archives');
  if (!gate.includes("needs.macos.result == 'success'")) out.push('the main Release ignores the macos rows');
  const r = runs(job);
  const create = r.findIndex((s) => /gh release create \S+ --draft\b/.test(s));
  if (create >= 0 && /\s--latest=false\b/.test(r[create]!)) out.push('the main Release is made not latest');
  if (!r.some((s) => s.includes('extension-dist/*.tar.gz'))) out.push('the main Release attaches no extension archive');
  const notes = r.join('\n') + '\n' + (job.env?.NOTES ?? '');
  if (!notes.includes('-windows')) out.push('the main Release notes name no paired Windows Release');
  const flat = notes.replace(/\s+/g, ' ');
  const formatSentence = flat.split(/\.(?:\s|$)/).find((s) => s.includes('record format 1')) ?? '';
  if (!formatSentence.includes('record format 1 moves to record format 2 with ctx migrate') || !formatSentence.includes('docs/adoption.md'))
    out.push('the main Release notes carry no sentence that a workspace at record format 1 moves to record format 2 with ctx migrate and where its path is told in docs/adoption.md');
  return out;
}

function buildOnly(w: Workflow): string[] {
  const out: string[] = [];
  if (JSON.stringify(w.on?.push) !== JSON.stringify({ tags: ['v*'] })) out.push('the release runs on another push than a v* tag');
  const input = (w.on?.workflow_dispatch as { inputs?: Record<string, { type?: string; default?: unknown }> } | null)?.inputs?.build_only;
  if (input?.type !== 'boolean' || input.default !== true) out.push('the dispatch takes no build_only input defaulting to true');
  const gate = w.jobs?.publish?.if ?? '';
  if (!gate.includes("startsWith(github.ref, 'refs/tags/v')") || !gate.includes('!inputs.build_only')) out.push('the publish job runs whatever the ref and the build_only input');
  const build = steps(w.jobs?.build);
  if (!build.some((s) => s.run?.includes('bun run release:archive ${{ matrix.triple }}'))) out.push('the build legs run no assembly script');
  if (!build.some((s) => s.uses?.startsWith('actions/upload-artifact@') && s.if === undefined)) out.push('the build legs upload no run artifact on every run');
  const macos = steps(w.jobs?.macos);
  if (!macos.some((s) => s.run?.includes('bun run release:archive ${{ matrix.triple }}'))) out.push('the macos legs run no assembly script');
  if (!macos.some((s) => s.uses?.startsWith('actions/upload-artifact@') && s.if === undefined)) out.push('the macos legs upload no run artifact on every run');
  return out;
}

function permissions(w: Workflow): string[] {
  const out: string[] = [];
  if (JSON.stringify(w.permissions) !== JSON.stringify({ contents: 'read' })) out.push('the workflow token is not read only');
  for (const name of ['publish', 'publish-windows']) {
    if (JSON.stringify(w.jobs?.[name]?.permissions) !== JSON.stringify({ contents: 'write' })) out.push(`the ${name} job cannot write the Release`);
  }
  for (const [name, job] of Object.entries(w.jobs ?? {})) if (!['publish', 'publish-windows'].includes(name) && job.permissions) out.push(`the job ${name} raises its token`);
  return out;
}

// each Release is made once as a draft with every asset and its SHA256SUMS attached, then
// published; the main tag's Release and the Windows tag's Release keep the same order
function draftThenPublish(w: Workflow): string[] {
  const out: string[] = [];
  const check = (name: string): void => {
    const job = w.jobs?.[name];
    if (!job) {
      out.push(`no ${name} job makes its Release`);
      return;
    }
    const r = runs(job);
    const create = r.findIndex((s) => /gh release create \S+ --draft\b/.test(s) && /\bSHA256SUMS$/.test(s.trim()));
    const edit = r.findIndex((s) => /gh release edit \S+ --draft=false/.test(s));
    if (create < 0) out.push(`no step makes the ${name} draft Release with every asset and SHA256SUMS attached`);
    if (edit < 0) out.push(`no step publishes the ${name} draft`);
    if (create >= 0 && edit >= 0 && edit < create) out.push(`the ${name} Release is published before its draft holds the assets`);
    if (r.filter((s) => s.includes('gh release create')).length !== 1) out.push(`the ${name} job makes a Release other than once as a draft`);
  };
  check('publish');
  check('publish-windows');
  return out;
}

// the extension archives: the extensions job builds the three crates for the Linux and Windows
// triples and the macos job builds them beside ctx for the two apple triples, the assemble job
// waits on both, tars each extension folder with its declared parts and its six staged triples,
// and the main Release attaches the three and its sums cover them (EXTENSION_BINARY_SHAPE, option 1)
function extensionArchives(w: Workflow): string[] {
  const out: string[] = [];
  const job = w.jobs?.extensions;
  if (!job) return ['no extensions job builds the extension binaries'];
  const rows = job.strategy?.matrix?.include ?? [];
  const named = [...new Set(rows.map((l) => String(l.triple ?? '')))];
  const nonApple = TRIPLES.filter((t) => !t.includes('-apple-'));
  if ([...named].sort().join(' ') !== [...nonApple].sort().join(' ')) out.push(`the extensions legs ${named.join(' ')} are not the Linux and Windows triples`);
  for (const l of rows) if (!RUNNER[String(l.triple ?? '')]?.test(String(l.runner ?? ''))) out.push(`the extensions ${l.triple} builds on ${l.runner}`);
  const r = runs(job).join('\n');
  for (const crate of ['docs-discipline', 'ast-doc-graph', 'toolchain-filters']) {
    if (!r.includes(`extensions/${crate}/rust/Cargo.toml`)) out.push(`the extensions job builds no ${crate}`);
  }
  if (!steps(job).some((s) => s.uses?.startsWith('actions/upload-artifact@') && s.with?.name === 'extension-dist-${{ matrix.triple }}')) out.push('the extensions job uploads no per-triple dist');
  if (!r.includes('rust/dist/')) out.push('the extensions job stages no manifest dist path');
  const macos = w.jobs?.macos;
  if (!macos) out.push('no macos job builds the apple extension binaries');
  else {
    const mr = runs(macos).join('\n');
    for (const crate of ['docs-discipline', 'ast-doc-graph', 'toolchain-filters']) {
      if (!mr.includes(`extensions/${crate}/rust/Cargo.toml`)) out.push(`the macos job builds no ${crate}`);
    }
    if (!steps(macos).some((s) => s.uses?.startsWith('actions/upload-artifact@') && s.with?.name === 'extension-dist-${{ matrix.triple }}')) out.push('the macos job uploads no per-triple extension dist');
    if (!mr.includes('rust/dist/')) out.push('the macos job stages no manifest dist path');
  }
  const assemble = w.jobs?.['extensions-archive'];
  if (!assemble) {
    out.push('no assemble job packs the extension archives');
    return out;
  }
  const needs = [assemble.needs ?? []].flat();
  if (!needs.includes('extensions')) out.push('the assemble job waits for no extensions job');
  if (!needs.includes('macos')) out.push('the assemble job waits for no macos job');
  const gate = assemble.if ?? '';
  if (!gate.includes("needs.extensions.result == 'success'")) out.push('the assemble job ignores the extensions rows');
  if (!gate.includes("needs.macos.result == 'success'")) out.push('the assemble job ignores the macos rows');
  const ar = runs(assemble).join('\n');
  for (const ext of ['docs-discipline', 'ast-doc-graph', 'toolchain-filters']) if (!ar.includes(ext)) out.push(`the assemble job packs no ${ext}`);
  if (!ar.includes('tar -czf')) out.push('the assemble job tars no extension archive');
  if (!ar.includes('cp -R "extensions/$ext/.contexture"')) out.push('the assemble job copies no payload tree');
  if (!ar.includes('SHA256SUMS.extensions')) out.push('the assemble job writes no extension sums');
  if (!steps(assemble).some((s) => s.uses?.startsWith('actions/download-artifact@') && s.with?.pattern === 'extension-dist-*')) out.push('the assemble job reads no per-triple dists');
  const publish = runs(w.jobs?.publish).join('\n');
  if (!publish.includes('SHA256SUMS.extensions')) out.push('the main Release sums cover no extension archive');
  if (!publish.includes('extensions/catalog')) out.push('the main Release checks no catalog line at the tag');
  return out;
}

// the bare binary each leg places beside its archive, the asset install.sh downloads by name:
// the build and windows jobs copy it under the version free name and append its sum, the
// publish job collects bare/ and attaches it, and install.sh names the same family
function bareAssets(w: Workflow): string[] {
  const out: string[] = [];
  const build = runs(w.jobs?.build).join('\n');
  if (!build.includes('cp "target/${{ matrix.triple }}/release/ctx" "dist/contexture-${{ matrix.triple }}"')) out.push('the build job places no bare unix binary');
  if (!build.includes('sha256sum "contexture-${{ matrix.triple }}" >> SHA256SUMS') && !build.includes('shasum -a 256 "contexture-${{ matrix.triple }}" >> SHA256SUMS')) out.push('the build job writes no bare unix sum');
  const macos = runs(w.jobs?.macos).join('\n');
  if (!macos.includes('cp "target/${{ matrix.triple }}/release/ctx" "dist/contexture-${{ matrix.triple }}"')) out.push('the macos job places no bare unix binary');
  if (!macos.includes('sha256sum "contexture-${{ matrix.triple }}" >> SHA256SUMS') && !macos.includes('shasum -a 256 "contexture-${{ matrix.triple }}" >> SHA256SUMS')) out.push('the macos job writes no bare unix sum');
  const windows = runs(w.jobs?.windows).join('\n');
  if (!windows.includes('cp "target/${{ matrix.triple }}/release/ctx.exe" "dist/contexture-${{ matrix.triple }}.exe"')) out.push('the windows job places no bare .exe');
  if (!windows.includes('sha256sum "contexture-${{ matrix.triple }}.exe" >> SHA256SUMS') && !windows.includes('shasum -a 256 "contexture-${{ matrix.triple }}.exe" >> SHA256SUMS')) out.push('the windows job writes no bare .exe sum');
  const publish = runs(w.jobs?.publish).join('\n');
  if (!publish.includes('cp "$f" bare/')) out.push('the publish job collects no bare binary');
  if (!publish.includes('bare/*')) out.push('the Release attaches no bare binary');
  const installer = text(join(ROOT, 'install.sh'));
  if (!installer.includes('asset="contexture-$triple$placed_exe"')) out.push('install.sh names no bare asset');
  if (!installer.includes('placed_exe=".exe"')) out.push('install.sh names no Windows suffix');
  return out;
}

function actions(w: Workflow): string[] {
  return Object.values(w.jobs ?? {})
    .flatMap((j) => steps(j).map((s) => s.uses))
    .filter((u): u is string => u !== undefined && !ACTIONS.includes(u))
    .map((u) => `the action ${u} is not a pinned first party one`);
}

function notes(w: Workflow): string[] {
  const body = w.jobs?.publish?.env?.NOTES ?? '';
  return UNIX_TRIPLES.flatMap((t) => {
    const line = body.split('\n').find((l) => l.includes(`${t}`)) ?? '';
    const said = line.includes('): unverified') ? 'unverified' : line.includes('): verified') ? 'verified' : '';
    const owed = t === 'aarch64-apple-darwin' ? 'verified' : 'unverified';
    return said === owed ? [] : [`the Release notes do not name ${t} ${owed}`];
  });
}

function legs(w: Workflow): string[] {
  const out: string[] = [];
  const on = w.on ?? {};
  if (!('pull_request' in on)) out.push('no leg runs on a pull request');
  const extra = Object.keys(on).filter((k) => k !== 'pull_request');
  if (extra.length > 0) out.push(`the test workflow starts on ${extra.join(', ')} besides a pull request`);
  if ('push' in on) out.push('a push starts the hosted test workflow');
  const os = w.jobs?.suite?.strategy?.matrix?.os ?? [];
  if (os.some((o) => o.startsWith('macos-'))) out.push('the suite matrix runs a macOS row, dropped from the hosted workflow: macOS on ARM is verified on this Mac alone');
  if (os.length !== 1 || !os[0]?.startsWith('ubuntu-')) out.push(`the suite matrix runs ${os.join(', ') || 'nothing'}, not the Linux row alone`);
  if (os.some((o) => o.includes('windows'))) out.push('the suite matrix runs Windows beside Linux');
  const r = runs(w.jobs?.suite);
  if (!r.some((s) => s.startsWith('cargo clippy'))) out.push('the Linux suite runs no cargo clippy');
  if (!r.some((s) => s.startsWith('cargo test'))) out.push('the Linux suite runs no cargo test');
  if (!r.some((s) => s.includes('bunx vitest run'))) out.push('the Linux suite runs no vitest projects');
  if (!r.some((s) => s.includes('bun run build:native'))) out.push('the Linux suite builds no ctx');
  if (!r.some((s) => s.includes('bun install --frozen-lockfile'))) out.push('the Linux suite installs no test tooling');
  const allRuns = Object.values(w.jobs ?? {}).flatMap((j) => runs(j));
  const every = allRuns.join('\n');
  if (/cargo fmt|rustfmt/.test(every)) out.push('a hosted row runs the format check');
  if (every.includes('test:harness-plugins') || every.includes('bun test harness-plugins')) out.push("a hosted row runs the plugin's bun suite");
  if (every.includes('release:archive')) out.push('a hosted row assembles an archive');
  if (every.includes('smoke:archive')) out.push('a hosted row runs the machine smoke');
  const suiteRustup = r.filter((s) => s.includes('rustup')).join('\n');
  if (!suiteRustup.includes('rustup component add clippy')) out.push('the Linux suite installs no clippy component');
  if (/rustfmt/.test(suiteRustup)) out.push('the Linux suite installs the rustfmt component');
  const win = w.jobs?.windows;
  if (!win) out.push('no Windows leg runs');
  else {
    if (win['runs-on'] !== '${{ matrix.runner }}') out.push('the Windows leg runs on another runner than its leg names');
    const named = [...new Set((win.strategy?.matrix?.include ?? []).map((l) => String(l.triple ?? '')))];
    if ([...named].sort().join(' ') !== [...WINDOWS_TRIPLES].sort().join(' ')) out.push(`the Windows legs ${named.join(' ')} are not the Windows triples`);
  }
  if (JSON.stringify(w.permissions) !== JSON.stringify({ contents: 'read' })) out.push('the test token is not read only');
  return out;
}

// the components each hosted row installs: clippy alone on Linux, and clippy alone on Windows
// shard two, where the lint runs; shard one installs no extra component and no row installs rustfmt
function toolchainComponents(w: Workflow): string[] {
  const out: string[] = [];
  const suite = steps(w.jobs?.suite)
    .filter((s) => s.run?.includes('rustup'))
    .map((s) => s.run ?? '')
    .join('\n');
  if (!suite.includes('rustup component add clippy')) out.push('the Linux suite installs no clippy component');
  if (/rustfmt/.test(suite)) out.push('the Linux suite installs the rustfmt component');
  const win = steps(w.jobs?.windows)
    .filter((s) => s.run?.includes('rustup'))
    .map((s) => s.run ?? '')
    .join('\n');
  if (!win.includes('rustup component add clippy')) out.push('the Windows rows install no clippy component');
  if (/rustfmt/.test(win)) out.push('the Windows rows install the rustfmt component');
  if (!/if \[ "\$\{\{ matrix\.shard \}\}" = "2" \][^\n]*\n\s*rustup component add clippy/.test(win))
    out.push('the Windows rows install clippy on every shard, not shard 2 alone');
  return out;
}

// the Windows vitest split: the 14 native-core projects in four scripts over two shards, and every
// project runs one test per file at a time on Windows (tests/vitest.config.mts): at 06e7898e the
// 16-way in-file pool left no headroom for the x64 host swing and group B crossed on 16 tests in
// 10 files, 2,961 s against d65b9664's 754.94 s on the same 1,492 cases, every failure a timeout
// at the 180 s child or 240 s test bound. The measured wall (run 47895869641 at 4ae0f0c9) was
// 55.9 minutes, unit-verbs binding at 22.1, so each triple runs two shards: shard one
// unit-verbs plus the rest of group A (carrying packages) at 30 and 30 minutes, shard two
// unit-record plus the rest of group B (without packages) at 20 and 30, the job 45; cargo
// clippy, the locked release build, cargo test, the bare asset, its checksum and the PowerShell
// step ride shard two alone, shard one builds through build:native and nothing more, and the
// local test:windows selection is unchanged. After the seventh hosted rerun's PR x64-2 host slowdown
// (migrate 836.278 s, data-lock-race 607.147 s with one 242.759 s round, catalog-metadata-native
// 605.908 s with one case cut at the 240 s guard, group B still unfinished at 1,800 s) packages
// moved from group B to group A and group A was raised from 10 to 30 minutes
const WIN_PROJECTS = ['harness', 'drivers', 'unit-record', 'unit-verbs', 'governance', 'filters', 'engine', 'hooks', 'laws', 'packages', 'base', 'store-module', 'integration', 'driver-smoke'];
const WIN_GROUPS: Readonly<Record<string, readonly string[]>> = {
  'test:windows:unit-verbs': ['unit-verbs'],
  'test:windows:a': ['harness', 'drivers', 'filters', 'hooks', 'laws', 'base', 'packages'],
  'test:windows:unit-record': ['unit-record'],
  'test:windows:b': ['governance', 'engine', 'store-module', 'integration', 'driver-smoke'],
};
const WIN_STEP_MINUTES: Readonly<Record<string, number>> = {
  'test:windows:unit-verbs': 30,
  'test:windows:a': 30,
  'test:windows:unit-record': 20,
  'test:windows:b': 30,
};
const WIN_SHARDS: Readonly<Record<number, readonly string[]>> = {
  1: ['test:windows:unit-verbs', 'test:windows:a'],
  2: ['test:windows:unit-record', 'test:windows:b'],
};
const WIN_ONCE_SHARD = 2;
const WIN_JOB_MINUTES = 45;

function windowsScripts(): Record<string, string> {
  return (JSON.parse(text(join(ROOT, 'tests/package.json'))) as { scripts?: Record<string, string> }).scripts ?? {};
}

function projectSelection(script: string): string[] {
  return [...script.matchAll(/--project\s+(\S+)/g)].map((m) => m[1]!);
}

function windowsSplit(w: Workflow, s: Record<string, string> = windowsScripts()): string[] {
  const out: string[] = [];
  const local = projectSelection(s['test:windows'] ?? '');
  if (local.length !== WIN_PROJECTS.length) out.push(`the local test:windows selection carries ${local.length} projects, not 14`);
  if ([...local].sort().join(' ') !== [...WIN_PROJECTS].sort().join(' ')) out.push('the local test:windows selection is not the 14 native-core projects');
  const names = Object.keys(WIN_GROUPS);
  const scripts = Object.keys(s).filter((k) => k.startsWith('test:windows:')).sort();
  if (scripts.join(' ') !== [...names].sort().join(' ')) out.push(`the Windows split scripts are ${scripts.join(' ') || 'none'}, not ${names.join(' ')}`);
  const union: string[] = [];
  for (const [name, expected] of Object.entries(WIN_GROUPS)) {
    const list = projectSelection(s[name] ?? '');
    if (list.length !== expected.length) out.push(`${name} carries ${list.length} projects, not ${expected.length}`);
    const repeated = [...new Set(list.filter((p, i) => list.indexOf(p) !== i))];
    if (repeated.length > 0) out.push(`${name} repeats ${repeated.join(', ')}`);
    const unknown = [...new Set(list.filter((p) => !WIN_PROJECTS.includes(p)))];
    if (unknown.length > 0) out.push(`${name} names ${unknown.join(', ')} outside the 14`);
    const absent = expected.filter((p) => !list.includes(p));
    if (absent.length > 0) out.push(`${name} misses ${absent.join(', ')}`);
    const added = [...new Set(list.filter((p) => !expected.includes(p)))];
    if (added.length > 0) out.push(`${name} adds ${added.join(', ')}`);
    union.push(...list);
  }
  const missing = WIN_PROJECTS.filter((p) => !union.includes(p));
  const extra = [...new Set(union.filter((p) => !WIN_PROJECTS.includes(p)))];
  if (union.length !== WIN_PROJECTS.length || missing.length > 0 || extra.length > 0) {
    out.push(`the groups' union is not the 14: ${union.length} slots, missing ${missing.join(', ') || 'none'}, extra ${extra.join(', ') || 'none'}`);
  }
  const shardScripts = Object.values(WIN_SHARDS).flat();
  for (const name of names) {
    const at = shardScripts.filter((x) => x === name).length;
    if (at !== 1) out.push(`the four split scripts must run in exactly one shard: ${name} runs in ${at}`);
  }
  const strayShard = shardScripts.filter((x) => !names.includes(x));
  if (strayShard.length > 0) out.push(`the shards name ${strayShard.join(', ')} outside the split scripts`);
  const shardUnion = Object.values(WIN_SHARDS).flatMap((list) => list.flatMap((name) => projectSelection(s[name] ?? '')));
  const shardMissing = WIN_PROJECTS.filter((p) => !shardUnion.includes(p));
  const shardExtra = [...new Set(shardUnion.filter((p) => !WIN_PROJECTS.includes(p)))];
  if (shardMissing.length > 0 || shardExtra.length > 0) out.push(`the shards' union is not the 14: missing ${shardMissing.join(', ') || 'none'}, extra ${shardExtra.join(', ') || 'none'}`);

  const job = w.jobs?.windows;
  const all = steps(job);
  if (job?.['timeout-minutes'] !== WIN_JOB_MINUTES) out.push(`the Windows job's timeout is ${job?.['timeout-minutes'] ?? 'unset'}, not ${WIN_JOB_MINUTES}`);
  const rows = job?.strategy?.matrix?.include ?? [];
  const seen: string[] = [];
  for (const row of rows) {
    const triple = String(row.triple ?? '');
    const shard = Number(row.shard);
    if (!WINDOWS_TRIPLES.includes(triple)) out.push(`the Windows matrix names ${triple} outside the Windows triples`);
    else if (!(shard in WIN_SHARDS)) out.push(`the Windows matrix names shard ${row.shard} for ${triple}`);
    else {
      const key = `${triple} shard ${shard}`;
      if (seen.includes(key)) out.push(`the Windows matrix repeats ${key}`);
      seen.push(key);
      if (!RUNNER[triple]?.test(String(row.runner ?? ''))) out.push(`${triple} shard ${shard} runs on ${row.runner}`);
    }
  }
  const wantRows = WINDOWS_TRIPLES.length * Object.keys(WIN_SHARDS).length;
  if (seen.length !== wantRows) out.push(`the Windows matrix carries ${seen.length} valid rows, not ${wantRows}`);
  for (const triple of WINDOWS_TRIPLES) for (const shard of Object.keys(WIN_SHARDS)) {
    if (!seen.includes(`${triple} shard ${shard}`)) out.push(`the Windows matrix misses ${triple} shard ${shard}`);
  }
  const build = all.findIndex((x) => x.run?.includes('bun run build:native'));
  const vitest = all.filter((x) => /(^|\s)test:windows/.test(x.run ?? ''));
  if (vitest.length !== names.length) out.push(`the Windows job runs ${vitest.length} vitest steps, not ${names.length}`);
  const vitestAt: number[] = [];
  for (const [shard, list] of Object.entries(WIN_SHARDS)) {
    let last = -1;
    for (const name of list) {
      const at = all.findIndex((x) => x.run === `bun run ${name}`);
      if (at < 0) {
        out.push(`the Windows job runs no ${name} step`);
        continue;
      }
      vitestAt.push(at);
      const step = all[at]!;
      if (step.if !== `matrix.shard == ${shard}`) out.push(`the ${name} step does not run on shard ${shard} alone`);
      if (step['timeout-minutes'] !== WIN_STEP_MINUTES[name]) out.push(`the ${name} step's timeout is ${step['timeout-minutes'] ?? 'unset'}, not ${WIN_STEP_MINUTES[name]}`);
      if (step.env?.VITEST_DRIVERS !== 'posix') out.push(`the ${name} step does not select VITEST_DRIVERS=posix`);
      if (build >= 0 && at < build) out.push(`the ${name} step runs before the binary is built and placed`);
      if (last >= 0 && at < last) out.push(`the shard ${shard} steps are out of order: ${list.join(', ')}`);
      last = at;
    }
  }
  // the lint, the locked release build and cargo test run once for each triple, on shard two alone
  const cargoSteps = all.filter((x) => /^cargo /.test(x.run ?? ''));
  if (cargoSteps.some((x) => x.if !== `matrix.shard == ${WIN_ONCE_SHARD}`)) out.push(`a Windows cargo step runs on a shard other than ${WIN_ONCE_SHARD}`);
  const once: readonly (readonly [string, RegExp])[] = [
    ['the lint', /^cargo clippy /],
    ['the locked release build', /^cargo build --release --locked /],
    ['cargo test', /^cargo test --locked /],
  ];
  const onceAt: number[] = [];
  for (const [label, pattern] of once) {
    const hits = all.filter((x) => pattern.test(x.run ?? ''));
    if (hits.length !== 1) {
      out.push(`the Windows job runs ${label} ${hits.length} times, not once`);
      continue;
    }
    const at = all.indexOf(hits[0]!);
    if (hits[0]!.if !== `matrix.shard == ${WIN_ONCE_SHARD}`) out.push(`${label} does not run on shard ${WIN_ONCE_SHARD} alone`);
    onceAt.push(at);
  }
  let onceOrdered = true;
  let lastOnce = -1;
  for (const at of onceAt) {
    if (lastOnce >= 0 && at < lastOnce) onceOrdered = false;
    lastOnce = at;
  }
  if (onceAt.length === once.length && !onceOrdered) {
    out.push('the Windows once-per-triple cargo steps are out of order: the lint, the locked release build, cargo test');
  }
  const firstVitest = vitestAt.length > 0 ? Math.min(...vitestAt) : -1;
  if (onceAt.length === once.length && firstVitest >= 0 && onceAt.some((at) => at > firstVitest)) out.push('a Windows cargo step runs after the vitest steps');
  // the bare asset, its checksum and the PowerShell step ride shard two alone, after the release build
  const bare = all.filter((x) => (x.run ?? '').includes('cp target/release/ctx.exe') && (x.run ?? '').includes('dist/contexture-${{ matrix.triple }}.exe'));
  const bareAt = bare.length === 1 ? all.indexOf(bare[0]!) : -1;
  if (bare.length !== 1) out.push(`the Windows job places the bare asset ${bare.length} times, not once`);
  else {
    if (bare[0]!.if !== `matrix.shard == ${WIN_ONCE_SHARD}`) out.push(`the bare asset does not run on shard ${WIN_ONCE_SHARD} alone`);
    if (!(bare[0]!.run ?? '').includes('mkdir -p dist')) out.push('placing the bare asset creates no dist folder');
  }
  const sums = all.filter((x) => (x.run ?? '').includes('cd dist && sha256sum "contexture-${{ matrix.triple }}.exe" > SHA256SUMS'));
  const sumsAt = sums.length === 1 ? all.indexOf(sums[0]!) : -1;
  if (sums.length !== 1) out.push(`the Windows job writes the installer checksums ${sums.length} times, not once`);
  else if (sums[0]!.if !== `matrix.shard == ${WIN_ONCE_SHARD}`) out.push(`the installer checksums are not written on shard ${WIN_ONCE_SHARD} alone`);
  const ps = all.filter((x) => (x.run ?? '').includes('install.ps1'));
  const psAt = ps.length === 1 ? all.indexOf(ps[0]!) : -1;
  if (ps.length !== 1) out.push(`the Windows job runs the PowerShell installer ${ps.length} times, not once`);
  else if (ps[0]!.if !== `matrix.shard == ${WIN_ONCE_SHARD}`) out.push(`the PowerShell installer does not run on shard ${WIN_ONCE_SHARD} alone`);
  if (bareAt >= 0 && sumsAt >= 0 && sumsAt < bareAt) out.push('the installer checksums are written before the bare asset is placed');
  if (sumsAt >= 0 && psAt >= 0 && psAt < sumsAt) out.push('the PowerShell installer runs before the installer checksums are written');
  if (psAt >= 0 && onceAt.length === once.length && onceAt.some((at) => at > psAt)) out.push('a Windows cargo step runs after the PowerShell installer');
  if (psAt >= 0 && firstVitest >= 0 && psAt < firstVitest) out.push('the PowerShell installer runs before the vitest steps');
  if (all.some((x) => (x.run ?? '').includes('release:archive'))) out.push('the Windows test rows assemble an archive');
  if (all.some((x) => (x.run ?? '').includes('smoke:archive'))) out.push('the Windows test rows run the machine smoke');
  if (all.some((x) => /cargo fmt|rustfmt/.test(x.run ?? ''))) out.push('the Windows test rows run the format check');
  if (all.some((x) => /test:harness-plugins|bun test harness-plugins/.test(x.run ?? ''))) out.push("the Windows test rows run the plugin's bun suite");
  return out;
}

// the root toolchain pin and the workflows that carry it: the standard's 1.93 toolchain with
// rustfmt, clippy, and the Windows target, installed and defaulted in every job that runs cargo
const TOOLCHAIN = 'rust-toolchain.toml';
const X86_WINDOWS = 'x86_64-pc-windows-msvc';

function toolchainPin(body: string): string[] {
  const out: string[] = [];
  const list = (key: string): string[] => {
    const m = new RegExp(`^${key}\\s*=\\s*\\[([^\\]]*)\\]$`, 'm').exec(body)?.[1] ?? '';
    return [...m.matchAll(/"([^"]+)"/g)].map((x) => x[1]!);
  };
  const channel = /^channel\s*=\s*"([^"]+)"$/m.exec(body)?.[1];
  if (channel !== '1.93') out.push(`the root ${TOOLCHAIN} pins ${channel ?? 'no channel'}, not 1.93`);
  for (const c of ['rustfmt', 'clippy']) if (!list('components').includes(c)) out.push(`the root ${TOOLCHAIN} names no ${c} component`);
  if (!list('targets').includes(X86_WINDOWS)) out.push(`the root ${TOOLCHAIN} names no ${X86_WINDOWS} target`);
  return out;
}

function toolchainChannels(w: Workflow): string[] {
  const out: string[] = [];
  let cargo = 0;
  for (const [name, job] of Object.entries(w.jobs ?? {})) {
    if (!steps(job).some((s) => s.run?.includes('cargo '))) continue;
    cargo += 1;
    const body = runs(job).filter((s) => s.includes('rustup')).join('\n');
    if (!body.includes('rustup toolchain install 1.93')) out.push(`the ${name} job installs no 1.93 toolchain`);
    if (!body.includes('rustup default 1.93')) out.push(`the ${name} job defaults to no 1.93 toolchain`);
    if (/\b(stable|beta|nightly)\b/.test(body)) out.push(`the ${name} job names a channel other than 1.93`);
  }
  if (cargo === 0) out.push('no job runs cargo');
  return out;
}

function releaseToolchainTargets(w: Workflow): string[] {
  return ['build', 'windows', 'extensions', 'macos'].flatMap((name) => {
    const body = runs(w.jobs?.[name]).filter((s) => s.includes('rustup')).join('\n');
    return body.includes('rustup toolchain install 1.93 --profile minimal --target ${{ matrix.triple }}')
      ? []
      : [`the ${name} job installs its matrix triple onto no 1.93 toolchain`];
  });
}

// the version a tag must name, read from the index the ship breath stages: base/Cargo.toml's
// workspace version against each workspace package base/Cargo.lock pins (the workflows build
// --locked, so a bump the staged lock lacks fails every leg) and the loader's and the core law
// source's headers (ctx --version and the loader name one version)
function stagedVersionDrift(root: string): string[] {
  const show = (rel: string): string => git(root, 'show', `:${rel}`).stdout;
  const want = /^\[workspace\.package\]\n(?:.*\n)*?version = "([^"]+)"$/m.exec(show('base/Cargo.toml'))?.[1];
  if (!want) return ['the staged base/Cargo.toml names no workspace version'];
  const members = show('base/Cargo.lock')
    .split('\n[[package]]\n')
    .slice(1)
    .filter((b) => !/^source = /m.test(b))
    .map((b) => [/^name = "([^"]+)"$/m.exec(b)?.[1], /^version = "([^"]+)"$/m.exec(b)?.[1]] as const);
  const out = members.length === 0 ? ['the staged base/Cargo.lock pins no workspace package'] : [];
  for (const [name, v] of members) if (v !== want) out.push(`the staged base/Cargo.lock pins ${name} ${v}, base/Cargo.toml says ${want}`);
  for (const rel of ['base/AGENTS.md', 'base/.contexture/laws/core.md']) {
    const v = versionOf(show(rel));
    if (v !== want) out.push(`the staged ${rel} names v${v}, base/Cargo.toml says ${want}`);
  }
  return out;
}

describe.concurrent('the release workflow', () => {
  it.skipIf(!atTop())('the staged base/Cargo.toml, base/Cargo.lock, loader, and core law source name one version, the one a tag must carry', () => {
    expect(stagedVersionDrift(ROOT)).toEqual([]);
    expect(runs(read(RELEASE).jobs?.build).some((s) => s.startsWith('cargo build --release --locked'))).toBe(true);
  });

  it('null check: a bump staged without the lock the build rewrites, or without the headers, reads red, and only the staged files count', () => {
    const planted = sandbox('version-drift');
    expect(git(planted, 'init', '-q').status).toBe(0);
    const files = ['base/Cargo.toml', 'base/Cargo.lock', 'base/AGENTS.md', 'base/.contexture/laws/core.md'];
    for (const rel of files) {
      mkdirSync(join(planted, rel, '..'), { recursive: true });
      writeFileSync(join(planted, rel), text(join(ROOT, rel)));
    }
    const bump = (rel: string, from: RegExp): void => writeFileSync(join(planted, rel), text(join(planted, rel)).replace(from, (m) => m.replace(/\d+\.\d+\.\d+/, '9.9.9')));
    const stage = (...rels: string[]): void => expect(git(planted, 'add', ...rels).status).toBe(0);
    stage(...files);
    expect(stagedVersionDrift(planted)).toEqual([]);
    bump('base/Cargo.toml', /^version = "[^"]+"$/m);
    stage('base/Cargo.toml');
    for (const rel of ['base/Cargo.lock', 'base/AGENTS.md']) bump(rel, rel.endsWith('.lock') ? /^version = "[^"]+"$/gm : /^# contexture v\d+\.\d+\.\d+/);
    expect(stagedVersionDrift(planted).filter((d) => d.includes('Cargo.lock')).length).toBeGreaterThan(0);
    stage('base/Cargo.lock', 'base/AGENTS.md');
    expect(stagedVersionDrift(planted)).toEqual([`the staged base/.contexture/laws/core.md names v${versionOf(text(join(ROOT, 'base/.contexture/laws/core.md')))}, base/Cargo.toml says 9.9.9`]);
    bump('base/.contexture/laws/core.md', /^# contexture v\d+\.\d+\.\d+/);
    stage('base/.contexture/laws/core.md');
    expect(stagedVersionDrift(planted)).toEqual([]);
  });

  const w = read(RELEASE);

  it('builds the four unix triples, the six extension triples, and the two Windows triples on their own runners, each line gated to its tag', () => {
    expect(platforms(w)).toEqual([]);
    expect(windowsArchive(w)).toEqual([]);
    expect(extensionArchives(w)).toEqual([]);
  });

  it('null check: a dropped unix triple, a Linux arm64 leg on an x86_64 runner, a Windows triple in the archive job, and a build running on a -windows tag read red', () => {
    expect(platforms(plant(w, (c) => c.jobs!.build!.strategy!.matrix!.include!.pop()))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.build!.strategy!.matrix!.include!.find((l) => l.triple === 'aarch64-unknown-linux-musl')!.runner = 'ubuntu-latest')))).not.toEqual([]);
    expect(platforms(plant(w, (c) => c.jobs!.build!.strategy!.matrix!.include!.push({ triple: 'x86_64-pc-windows-msvc', runner: 'windows-latest' })))).not.toEqual([]);
    expect(platforms(plant(w, (c) => delete c.jobs!.build!.if))).not.toEqual([]);
    expect(platforms(plant(w, (c) => delete c.jobs!.macos))).not.toEqual([]);
    expect(platforms(plant(w, (c) => c.jobs!.macos!.strategy!.matrix!.include!.pop()))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.strategy!.matrix!.include!.find((l) => l.triple === 'x86_64-apple-darwin')!.runner = 'ubuntu-latest')))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.strategy!['max-parallel'] = 2)))).not.toEqual([]);
    expect(platforms(plant(w, (c) => delete c.jobs!.macos!.if))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('cargo build --release --locked --manifest-path base/Cargo.toml')))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('release:archive')))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('cp "target/')))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('smoke:archive')))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => delete c.jobs!.macos!.steps!.find((s) => s.run?.includes('smoke:archive'))!.if))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('extensions/toolchain-filters/rust/Cargo.toml')))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('rust/dist/')))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => s.with?.name !== 'contexture-${{ matrix.triple }}'))))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => s.with?.name !== 'extension-dist-${{ matrix.triple }}'))))).not.toEqual([]);
  });

  it('makes the Windows archives on a -windows tag or a dispatch alone, with no cargo test, the strip, the base tag guard, and build, archive, bare asset with its sum, machine smoke, upload in that order', () => {
    expect(windowsArchive(w)).toEqual([]);
  });

  it('null check: no windows job, a row on another runner, a cargo test brought back, an upload before the smoke, a missing build, archive or smoke, a main tag running it, and a dropped strip, guard or fetch read red', () => {
    expect(windowsArchive(plant(w, (c) => delete c.jobs!.windows))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.strategy!.matrix!.include![0]!.runner = 'macos-latest')))).not.toEqual([]);
    expect(
      windowsArchive(
        plant(w, (c) => {
          c.jobs!.windows!.steps!.unshift({ name: 'cargo test', run: 'cargo test --locked --manifest-path base/Cargo.toml' });
        }),
      ),
    ).not.toEqual([]);
    expect(
      windowsArchive(
        plant(w, (c) => {
          const s = c.jobs!.windows!.steps!;
          const at = s.findIndex((x) => x.run?.includes('smoke:archive'));
          const up = s.findIndex((x) => x.uses?.startsWith('actions/upload-artifact@'));
          [s[at], s[up]] = [s[up]!, s[at]!];
        }),
      ),
    ).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((s) => !s.run?.includes('cargo build --release --locked')))))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((s) => !s.run?.includes('release:archive')))))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((s) => !s.run?.includes('smoke:archive')))))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => delete c.jobs!.windows!.if))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((s) => !s.run?.includes('%-windows')))))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((s) => !s.run?.includes('git diff --quiet')))))).not.toEqual([]);
    expect(windowsArchive(plant(w, (c) => (c.jobs!.windows!.steps!.find((s) => s.uses?.startsWith('actions/checkout@'))!.with = {})))).not.toEqual([]);
  });

  it('makes the Windows assets their own Release, only on both green rows, with --latest=false and its own SHA256SUMS', () => {
    expect(windowsRelease(w)).toEqual([]);
  });

  it('null check: a Windows Release waiting on the build, off its tag, without both rows, latest, without sums or a tagged install line reads red', () => {
    expect(windowsRelease(plant(w, (c) => delete c.jobs!['publish-windows']))).not.toEqual([]);
    expect(windowsRelease(plant(w, (c) => (c.jobs!['publish-windows']!.needs = 'build')))).not.toEqual([]);
    expect(windowsRelease(plant(w, (c) => (c.jobs!['publish-windows']!.if = "startsWith(github.ref, 'refs/tags/v') && !inputs.build_only")))).not.toEqual([]);
    expect(windowsRelease(plant(w, (c) => (c.jobs!['publish-windows']!.if = "always() && contains(github.ref_name, '-windows') && (github.event_name == 'push' || !inputs.build_only)")))).not.toEqual([]);
    expect(windowsRelease(plant(w, (c) => (c.jobs!['publish-windows']!.steps!.forEach((s) => (s.run = s.run?.replace(' --latest=false', ''))))))).not.toEqual([]);
    expect(windowsRelease(plant(w, (c) => (c.jobs!['publish-windows']!.steps = steps(c.jobs!['publish-windows']).filter((s) => !s.run?.includes('sha256sum -c')))))).not.toEqual([]);
    expect(windowsRelease(plant(w, (c) => (c.jobs!['publish-windows']!.steps = steps(c.jobs!['publish-windows']).filter((s) => !s.run?.includes('-Tag')))))).not.toEqual([]);
  });

  it('makes the main Release the unix one, never waiting on Windows, latest, its notes naming the paired Windows Release and telling a record format 1 workspace how it moves with ctx migrate in docs/adoption.md', () => {
    expect(mainRelease(w)).toEqual([]);
  });

  it('null check: a main Release needing Windows, off a -windows tag, ignoring the archives, made not latest, missing the paired line, or dropping the record format 1 sentence reads red', () => {
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.needs = ['build', 'windows'])))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.needs = ['build'])))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.needs = ['build', 'extensions-archive'])))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.if = "always() && startsWith(github.ref, 'refs/tags/v') && needs.build.result == 'success'")))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.if = "always() && startsWith(github.ref, 'refs/tags/v') && !contains(github.ref_name, '-windows') && (github.event_name == 'push' || !inputs.build_only) && needs.build.result == 'success'")))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.if = "always() && startsWith(github.ref, 'refs/tags/v') && !contains(github.ref_name, '-windows') && (github.event_name == 'push' || !inputs.build_only) && needs.build.result == 'success' && needs.extensions-archive.result == 'success'")))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.steps!.forEach((s) => (s.run = s.run?.replace(' --draft ', ' --draft --latest=false '))))))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.steps = steps(c.jobs!.publish).filter((s) => !s.run?.includes('extension-dist/*.tar.gz')))))).not.toEqual([]);
    expect(mainRelease(plant(w, (c) => (c.jobs!.publish!.steps = steps(c.jobs!.publish).filter((s) => !s.run?.includes('%s-windows')))))).not.toEqual([]);
    expect(
      mainRelease(
        plant(w, (c) => {
          c.jobs!.publish!.env!.NOTES = c.jobs!.publish!.env!.NOTES!.replace('A workspace at record format 1 moves to record format 2 with ctx migrate at this release; its path is told in docs/adoption.md. ', '');
        }),
      ),
    ).not.toEqual([]);
  });

  it('builds, packs and attaches the three extension archives with their six triples, and the catalog at the tag points at them', () => {
    expect(extensionArchives(w)).toEqual([]);
  });

  it('null check: a dropped extensions job or triple, a missing crate, tar, part or sums, and a publish without the sums or the catalog check read red', () => {
    expect(extensionArchives(plant(w, (c) => delete c.jobs!.extensions))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => c.jobs!.extensions!.strategy!.matrix!.include!.pop()))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!.extensions!.strategy!.matrix!.include![0]!.runner = 'macos-latest')))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!.extensions!.steps = steps(c.jobs!.extensions).filter((s) => !s.run?.includes('extensions/docs-discipline/rust/Cargo.toml')))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => delete c.jobs!.macos))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('extensions/ast-doc-graph/rust/Cargo.toml')))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => s.with?.name !== 'extension-dist-${{ matrix.triple }}'))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => delete c.jobs!['extensions-archive']))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!['extensions-archive']!.needs = [])))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!['extensions-archive']!.needs = ['extensions'])))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!['extensions-archive']!.if = "always() && !contains(github.ref_name, '-windows') && needs.extensions.result == 'success'")))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!['extensions-archive']!.steps = steps(c.jobs!['extensions-archive']).filter((s) => !s.run?.includes('tar -czf')))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!['extensions-archive']!.steps = steps(c.jobs!['extensions-archive']).filter((s) => !s.run?.includes('.contexture"')))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!['extensions-archive']!.steps = steps(c.jobs!['extensions-archive']).filter((s) => !s.run?.includes('SHA256SUMS.extensions')))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!.publish!.steps = steps(c.jobs!.publish).filter((s) => !s.run?.includes('SHA256SUMS.extensions')))))).not.toEqual([]);
    expect(extensionArchives(plant(w, (c) => (c.jobs!.publish!.steps = steps(c.jobs!.publish).filter((s) => !s.run?.includes('extensions/catalog')))))).not.toEqual([]);
  });

  it('runs on a v* tag, and dispatched builds only by default: the archives as run artifacts, no Release', () => {
    expect(buildOnly(w)).toEqual([]);
  });

  it('null check: a dispatch without the build_only input, a publish gate ignoring it, and a build with no artifact read red', () => {
    expect(buildOnly(plant(w, (c) => delete (c.on!.workflow_dispatch as { inputs?: unknown }).inputs))).not.toEqual([]);
    expect(buildOnly(plant(w, (c) => (c.jobs!.publish!.if = "startsWith(github.ref, 'refs/tags/v')")))).not.toEqual([]);
    expect(buildOnly(plant(w, (c) => (c.jobs!.build!.steps = steps(c.jobs!.build).filter((s) => !s.uses?.startsWith('actions/upload-artifact@')))))).not.toEqual([]);
    expect(buildOnly(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('bun run release:archive')))))).not.toEqual([]);
    expect(buildOnly(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.uses?.startsWith('actions/upload-artifact@')))))).not.toEqual([]);
  });

  it('holds a read only token, raised to contents: write in the two publish jobs alone', () => {
    expect(permissions(w)).toEqual([]);
  });

  it('null check: a publish job left read only, the Windows publish read only, and a build job raising its token read red', () => {
    expect(permissions(plant(w, (c) => (c.jobs!.publish!.permissions = { contents: 'read' })))).not.toEqual([]);
    expect(permissions(plant(w, (c) => (c.jobs!['publish-windows']!.permissions = { contents: 'read' })))).not.toEqual([]);
    expect(permissions(plant(w, (c) => (c.jobs!.build!.permissions = { contents: 'write' })))).not.toEqual([]);
  });

  it('makes each Release a draft with every archive and SHA256SUMS attached, then publishes it', () => {
    expect(draftThenPublish(w)).toEqual([]);
  });

  it('null check: a publish before its draft, a Release made public at once, and a Release made twice read red in either job', () => {
    for (const name of ['publish', 'publish-windows'] as const) {
      const swapped = plant(w, (c) => {
        const s = c.jobs![name]!.steps!;
        const at = s.findIndex((x) => x.run?.includes('gh release create'));
        [s[at], s[at + 1]] = [s[at + 1]!, s[at]!];
      });
      expect(draftThenPublish(swapped), name).not.toEqual([]);
      expect(draftThenPublish(plant(w, (c) => c.jobs![name]!.steps!.forEach((s) => (s.run = s.run?.replace(' --draft ', ' '))))), name).not.toEqual([]);
      expect(
        draftThenPublish(
          plant(w, (c) => {
            c.jobs![name]!.steps!.push({ run: 'gh release create "$GITHUB_REF_NAME" --draft --verify-tag --title x --notes-file NOTES.md y SHA256SUMS', if: 'false' });
          }),
        ),
        name,
      ).not.toEqual([]);
    }
  });

  it('names macOS arm64 verified and the other three unverified in the main Release notes', () => {
    expect(notes(w)).toEqual([]);
  });

  it('null check: notes calling an untested platform verified read red', () => {
    expect(notes(plant(w, (c) => (c.jobs!.publish!.env!.NOTES = c.jobs!.publish!.env!.NOTES!.replace('static): unverified', 'static): verified'))))).not.toEqual([]);
  });

  it('install.sh picks among exactly the triples the workflow builds', () => {
    const body = text(join(ROOT, 'install.sh'));
    const shipped = body.match(/^SHIPPED_TRIPLES="([^"]*)"$/m)?.[1]?.split(', ') ?? [];
    expect([...shipped].sort()).toEqual([...TRIPLES].sort());
    for (const t of TRIPLES) expect(body).toContain(`printf '${t}\\n'`);
  });

  it('places and publishes the bare binary install.sh downloads, under the same names', () => {
    expect(bareAssets(w)).toEqual([]);
  });

  it('null check: a dropped bare copy, sum, or attach reads red', () => {
    expect(bareAssets(plant(w, (c) => (c.jobs!.build!.steps = steps(c.jobs!.build).filter((s) => !s.run?.includes('cp "target/')))))).not.toEqual([]);
    expect(bareAssets(plant(w, (c) => (c.jobs!.build!.steps = steps(c.jobs!.build).filter((s) => !s.run?.includes('sha256sum "contexture-')))))).not.toEqual([]);
    expect(bareAssets(plant(w, (c) => (c.jobs!.macos!.steps = steps(c.jobs!.macos).filter((s) => !s.run?.includes('cp "target/')))))).not.toEqual([]);
    expect(bareAssets(plant(w, (c) => c.jobs!.macos!.steps!.forEach((s) => (s.run = s.run?.replace(/sha256sum "contexture-\$\{\{ matrix\.triple \}\}" >> SHA256SUMS/g, ':').replace(/shasum -a 256 "contexture-\$\{\{ matrix\.triple \}\}" >> SHA256SUMS/g, ':')))))).not.toEqual([]);
    expect(bareAssets(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((s) => !s.run?.includes('ctx.exe')))))).not.toEqual([]);
    expect(bareAssets(plant(w, (c) => (c.jobs!.publish!.steps = steps(c.jobs!.publish).filter((s) => !s.run?.includes('bare/')))))).not.toEqual([]);
    expect(bareAssets(plant(w, (c) => (c.jobs!.publish!.steps = steps(c.jobs!.publish).filter((s) => !s.run?.includes('bare/*')))))).not.toEqual([]);
  });
});

describe.concurrent('the hosted test workflow', () => {
  const w = read(TEST);

  it('starts on a pull request alone with no retired branch name, runs clippy, cargo test, build:native and every vitest project on Linux alone, and keeps clippy, the locked release build, cargo test, the bare asset, its sums and the PowerShell installer once per triple on Windows shard two, with a read only token', () => {
    expect(legs(w)).toEqual([]);
    expect(toolchainComponents(w)).toEqual([]);
    const body = text(join(ROOT, TEST));
    expect(body).not.toContain(['unit', 'portable-runtime'].join('/'));
    const head = body.split('\n').slice(0, 8).join('\n');
    expect(head).toContain('Linux alone');
    expect(head).toContain('the hosted macOS row is dropped');
  });

  it('null check: a push trigger or another trigger brought back, no pull request trigger, a Linux leg dropped, a macOS row brought back, the Windows job dropped, the vitest step dropped, a format check, the plugin suite, an archive assembly or the machine smoke added, and rustfmt or a missing clippy component read red', () => {
    expect(legs(plant(w, (c) => delete c.on!.pull_request))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.on!.push = { branches: ['main'] })))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.on!.workflow_dispatch = null)))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.jobs!.suite!.strategy!.matrix!.os = ['macos-latest'])))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.jobs!.suite!.strategy!.matrix!.os = ['macos-latest', 'ubuntu-latest'])))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.jobs!.suite!.strategy!.matrix!.os = ['ubuntu-latest', 'macos-latest'])))).not.toEqual([]);
    expect(legs(plant(w, (c) => delete c.jobs!.windows))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.jobs!.suite!.steps = steps(c.jobs!.suite).filter((s) => !s.run?.includes('vitest')))))).not.toEqual([]);
    expect(legs(plant(w, (c) => c.jobs!.suite!.steps!.push({ name: 'cargo fmt', run: 'cargo fmt --all --check --manifest-path base/Cargo.toml' })))).not.toEqual([]);
    expect(legs(plant(w, (c) => (steps(c.jobs!.windows).find((s) => s.run?.startsWith('cargo clippy'))!.run = 'cargo fmt --all --check --manifest-path base/Cargo.toml')))).not.toEqual([]);
    expect(legs(plant(w, (c) => c.jobs!.suite!.steps!.push({ name: "the plugin's tests", run: 'bun test harness-plugins' })))).not.toEqual([]);
    expect(legs(plant(w, (c) => c.jobs!.windows!.steps!.push({ name: 'assemble the archive', run: 'bun run release:archive x y z', if: 'matrix.shard == 2' })))).not.toEqual([]);
    expect(legs(plant(w, (c) => c.jobs!.windows!.steps!.push({ name: 'smoke', run: 'bun run smoke:archive ../dist/x', if: 'matrix.shard == 2' })))).not.toEqual([]);
    expect(toolchainComponents(plant(w, (c) => (steps(c.jobs!.suite).find((s) => s.run?.includes('rustup toolchain'))!.run = (steps(c.jobs!.suite).find((s) => s.run?.includes('rustup toolchain'))!.run ?? '').replace('rustup component add clippy', 'rustup component add rustfmt'))))).not.toEqual([]);
    expect(toolchainComponents(plant(w, (c) => (steps(c.jobs!.suite).find((s) => s.run?.includes('rustup toolchain'))!.run = (steps(c.jobs!.suite).find((s) => s.run?.includes('rustup toolchain'))!.run ?? '').replace('rustup component add clippy', ''))))).not.toEqual([]);
    expect(toolchainComponents(plant(w, (c) => (steps(c.jobs!.windows).find((s) => s.run?.includes('rustup toolchain'))!.run = (steps(c.jobs!.windows).find((s) => s.run?.includes('rustup toolchain'))!.run ?? '').replace('if [ "${{ matrix.shard }}" = "2" ]; then', 'if true; then'))))).not.toEqual([]);
    expect(toolchainComponents(plant(w, (c) => (steps(c.jobs!.windows).find((s) => s.run?.includes('rustup toolchain'))!.run = (steps(c.jobs!.windows).find((s) => s.run?.includes('rustup toolchain'))!.run ?? '').replace('rustup component add clippy', 'rustup component add rustfmt'))))).not.toEqual([]);
  });

  it('splits the Windows native core suite into two shards per triple, unit-verbs 30 minutes and the rest of A 30 on shard one, unit-record 20 and the rest of B 30 on shard two, their union the 14 exactly, with clippy, the locked release build, cargo test, the bare asset, its sums and the PowerShell installer on shard two alone, no archive, smoke, format check or plugin suite, the job 45, the local selection unchanged', () => {
    expect(windowsSplit(w)).toEqual([]);
  });

  it('null check: a dropped or duplicated project, a lost local project, an extra group, a missing, duplicated or extra step, a changed shard, timeout, job bound, matrix row, once-per-triple step, bare asset, checksum, PowerShell step or order read red', () => {
    const s = windowsScripts();
    expect(windowsSplit(w, { ...s, 'test:windows:unit-verbs': '' })).not.toEqual([]);
    expect(windowsSplit(w, { ...s, 'test:windows:a': `${s['test:windows:a'] ?? ''} --project unit-verbs` })).not.toEqual([]);
    expect(windowsSplit(w, { ...s, 'test:windows:a': (s['test:windows:a'] ?? '').replace(' --project filters', '') })).not.toEqual([]);
    expect(windowsSplit(w, { ...s, 'test:windows:b': `${s['test:windows:b'] ?? ''} --project engine` })).not.toEqual([]);
    expect(
      windowsSplit(w, {
        ...s,
        'test:windows:a': (s['test:windows:a'] ?? '').replace(' --project packages', ''),
        'test:windows:b': `${s['test:windows:b'] ?? ''} --project packages`,
      }),
    ).not.toEqual([]);
    expect(windowsSplit(w, { ...s, 'test:windows': (s['test:windows'] ?? '').replace(' --project filters', '') })).not.toEqual([]);
    expect(windowsSplit(w, { ...s, 'test:windows:c': 'vitest run --project unit-verbs' })).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => x.run !== 'bun run test:windows:unit-verbs'))))).not.toEqual([]);
    expect(
      windowsSplit(
        plant(w, (c) => {
          const at = c.jobs!.windows!.steps!.findIndex((x) => x.run === 'bun run test:windows:b');
          c.jobs!.windows!.steps!.splice(at + 1, 0, { run: 'bun run test:windows' });
        }),
      ),
    ).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:a')!['timeout-minutes'] = 6)))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:unit-verbs')!['timeout-minutes'] = 24)))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:unit-record')!['timeout-minutes'] = 15)))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:b')!['timeout-minutes'] = 18)))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!['timeout-minutes'] = 30)))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:b')!.env = {})))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:unit-record')!.if = 'matrix.shard == 1')))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => x.run === 'bun run test:windows:a')!.if))).not.toEqual([]);
    expect(
      windowsSplit(
        plant(w, (c) => {
          const all = c.jobs!.windows!.steps!;
          const verbs = all.findIndex((x) => x.run === 'bun run test:windows:unit-verbs');
          const a = all.findIndex((x) => x.run === 'bun run test:windows:a');
          [all[verbs], all[a]] = [all[a]!, all[verbs]!];
        }),
      ),
    ).not.toEqual([]);
    expect(
      windowsSplit(
        plant(w, (c) => {
          const all = c.jobs!.windows!.steps!;
          const a = all.findIndex((x) => x.run === 'bun run test:windows:a');
          const b = all.findIndex((x) => x.run === 'bun run test:windows:b');
          [all[a], all[b]] = [all[b]!, all[a]!];
        }),
      ),
    ).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => c.jobs!.windows!.strategy!.matrix!.include!.pop()))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => c.jobs!.windows!.strategy!.matrix!.include!.push({ triple: 'x86_64-pc-windows-msvc', runner: 'windows-latest', shard: 3 })))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.strategy!.matrix!.include![2]!.runner = 'macos-latest')))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => x.run?.startsWith('cargo clippy'))!.if))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => x.run?.startsWith('cargo clippy'))!.if = 'matrix.shard == 1')))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => !x.run?.startsWith('cargo clippy')))))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => x.run?.startsWith('cargo build --release --locked'))!.if))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => !x.run?.startsWith('cargo build --release --locked')))))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => x.run?.startsWith('cargo test --locked'))!.if))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => !x.run?.startsWith('cargo test --locked')))))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => (x.run ?? '').includes('install.ps1'))!.if))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (steps(c.jobs!.windows).find((x) => (x.run ?? '').includes('install.ps1'))!.if = 'matrix.shard == 1')))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => !(x.run ?? '').includes('install.ps1')))))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => c.jobs!.windows!.steps!.push({ run: 'bun run release:archive x y z', if: 'matrix.shard == 2' })))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => c.jobs!.windows!.steps!.push({ run: 'bun run smoke:archive ../dist/x', if: 'matrix.shard == 2' })))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => c.jobs!.windows!.steps!.push({ run: 'cargo fmt --all --check', if: 'matrix.shard == 2' })))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => (x.run ?? '').includes('cp target/release/ctx.exe'))!.if))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => !(x.run ?? '').includes('cp target/release/ctx.exe')))))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => delete steps(c.jobs!.windows).find((x) => (x.run ?? '').includes('cd dist && sha256sum'))!.if))).not.toEqual([]);
    expect(windowsSplit(plant(w, (c) => (c.jobs!.windows!.steps = steps(c.jobs!.windows).filter((x) => !(x.run ?? '').includes('cd dist && sha256sum')))))).not.toEqual([]);
  });
});

describe.concurrent('the toolchain pin', () => {
  const pin = text(join(ROOT, TOOLCHAIN));
  const release = read(RELEASE);
  const test = read(TEST);

  it('the root rust-toolchain.toml pins 1.93 with rustfmt, clippy, and the x86_64-pc-windows-msvc target', () => {
    expect(toolchainPin(pin)).toEqual([]);
  });

  it.skipIf(!atTop())('the pin is a tracked, whitelisted root file, and a pin-only change selects the governance project that reads it', () => {
    expect(git(ROOT, 'ls-files', TOOLCHAIN).stdout.trim()).toBe(TOOLCHAIN);
    expect(git(ROOT, 'check-ignore', '-q', '--no-index', TOOLCHAIN).status).toBe(1);
    expect(projectsOf(TOOLCHAIN)).toContain('governance');
    const planted = sandbox('toolchain-ignored');
    expect(git(planted, 'init', '-q').status).toBe(0);
    writeFileSync(join(planted, TOOLCHAIN), pin);
    writeFileSync(join(planted, '.gitignore'), text(join(ROOT, '.gitignore')).replace(/^!rust-toolchain\.toml\n/m, ''));
    expect(git(planted, 'check-ignore', '-q', '--no-index', TOOLCHAIN).status).toBe(0);
    writeFileSync(join(planted, '.gitignore'), text(join(ROOT, '.gitignore')));
    expect(git(planted, 'check-ignore', '-q', '--no-index', TOOLCHAIN).status).toBe(1);
  });

  it('null check: a changed channel, a missing component, and a missing target read red', () => {
    expect(toolchainPin(pin.replace('channel = "1.93"', 'channel = "1.92"'))).not.toEqual([]);
    expect(toolchainPin(pin.replace('"rustfmt", ', ''))).not.toEqual([]);
    expect(toolchainPin(pin.replace('targets = ["x86_64-pc-windows-msvc"]', 'targets = []'))).not.toEqual([]);
  });

  it.each([
    ['release', release],
    ['test', test],
  ])('the %s workflow installs and defaults to the 1.93 toolchain in every cargo job', (_name, w) => {
    expect(toolchainChannels(w)).toEqual([]);
  });

  it('null check: a workflow left on stable, and a workflow that drops the 1.93 default, read red', () => {
    expect(
      toolchainChannels(
        plant(release, (c) => {
          const step = c.jobs!.build!.steps!.find((s) => s.run?.includes('rustup toolchain install'))!;
          step.run = step.run!.replace('rustup toolchain install 1.93', 'rustup toolchain install stable');
        }),
      ),
    ).not.toEqual([]);
    expect(
      toolchainChannels(
        plant(test, (c) => {
          const step = c.jobs!.suite!.steps!.find((s) => s.run?.includes('rustup default'))!;
          step.run = step.run!.replace('rustup default 1.93', 'rustup default stable');
        }),
      ),
    ).not.toEqual([]);
  });

  it('the release workflow installs each matrix triple onto the 1.93 toolchain', () => {
    expect(releaseToolchainTargets(release)).toEqual([]);
  });

  it('null check: a release leg without its target on the toolchain reads red', () => {
    expect(
      releaseToolchainTargets(
        plant(release, (c) => {
          const step = c.jobs!.build!.steps!.find((s) => s.run?.includes('rustup toolchain install'))!;
          step.run = step.run!.replace(' --target ${{ matrix.triple }}', '');
        }),
      ),
    ).not.toEqual([]);
    expect(
      releaseToolchainTargets(
        plant(release, (c) => {
          const step = c.jobs!.macos!.steps!.find((s) => s.run?.includes('rustup toolchain install'))!;
          step.run = step.run!.replace(' --target ${{ matrix.triple }}', '');
        }),
      ),
    ).not.toEqual([]);
  });
});

describe.concurrent('every workflow', () => {
  it.each([RELEASE, TEST])('%s uses only pinned first party actions', (rel) => {
    expect(actions(read(rel))).toEqual([]);
  });

  it('null check: a third party action and an unpinned one read red, and a file that is not YAML refuses', () => {
    const w = read(RELEASE);
    expect(actions(plant(w, (c) => c.jobs!.build!.steps!.push({ uses: 'someone/setup-rust@v1' })))).not.toEqual([]);
    expect(actions(plant(w, (c) => c.jobs!.build!.steps!.push({ uses: 'actions/checkout@main' })))).not.toEqual([]);
    expect(() => parse('on: [unclosed\n')).toThrow('not YAML');
  });

  it.skipIf(!atTop())('the deny-by-default ignore file whitelists .github by its rules alone, and the instrument reads a planted file without the lines as ignored', () => {
    expect(git(ROOT, 'check-ignore', '-q', '--no-index', RELEASE).status).toBe(1);
    const planted = sandbox('github-ignored');
    expect(git(planted, 'init', '-q').status).toBe(0);
    mkdirSync(join(planted, '.github/workflows'), { recursive: true });
    writeFileSync(join(planted, RELEASE), 'name: x\n');
    writeFileSync(join(planted, '.gitignore'), text(join(ROOT, '.gitignore')).replace(/^!\.github\/.*\n/gm, ''));
    expect(git(planted, 'check-ignore', '-q', '--no-index', RELEASE).status).toBe(0);
    writeFileSync(join(planted, '.gitignore'), text(join(ROOT, '.gitignore')));
    expect(git(planted, 'check-ignore', '-q', '--no-index', RELEASE).status).toBe(1);
  });
});
