import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { versionOf } from '../support/laws';
import { TRIPLES } from '../support/release';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { atTop, git, text } from './walk';

type Step = { uses?: string; run?: string; if?: string };
type Job = {
  'runs-on'?: string;
  needs?: string | string[];
  if?: string;
  permissions?: Record<string, string>;
  env?: Record<string, string>;
  strategy?: { matrix?: { include?: Record<string, string>[]; os?: string[] } };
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
// cross built there), x86_64 musl on an x86_64 Ubuntu runner, aarch64 musl on an arm64 one
const RUNNER: Record<string, RegExp> = {
  'aarch64-apple-darwin': /^macos-(latest|1[4-9]|[2-9]\d)$/,
  'x86_64-apple-darwin': /^macos-(latest|1[4-9]|[2-9]\d)$/,
  'x86_64-unknown-linux-musl': /^ubuntu-(latest|\d+\.\d+)$/,
  'aarch64-unknown-linux-musl': /^ubuntu-\d+\.\d+-arm$/,
};

function platforms(w: Workflow): string[] {
  const legs = w.jobs?.build?.strategy?.matrix?.include ?? [];
  const named = legs.map((l) => l.triple ?? '');
  const out = [...named].sort().join(' ') === [...TRIPLES].sort().join(' ') ? [] : [`the build legs ${named.join(' ')} are not the shipped triples`];
  for (const l of legs) if (!RUNNER[l.triple ?? '']?.test(l.runner ?? '')) out.push(`${l.triple} builds on ${l.runner}`);
  if (w.jobs?.build?.['runs-on'] !== '${{ matrix.runner }}') out.push('the build job runs on another runner than its leg names');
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
  return out;
}

function permissions(w: Workflow): string[] {
  const out: string[] = [];
  if (JSON.stringify(w.permissions) !== JSON.stringify({ contents: 'read' })) out.push('the workflow token is not read only');
  if (JSON.stringify(w.jobs?.publish?.permissions) !== JSON.stringify({ contents: 'write' })) out.push('the publish job cannot write the Release');
  for (const [name, job] of Object.entries(w.jobs ?? {})) if (name !== 'publish' && job.permissions) out.push(`the job ${name} raises its token`);
  return out;
}

function draftThenPublish(w: Workflow): string[] {
  const out: string[] = [];
  const publish = w.jobs?.publish;
  const needs = [publish?.needs ?? []].flat();
  if (!needs.includes('build')) out.push('the publish job waits for no build');
  const r = runs(publish);
  const create = r.findIndex((s) => /gh release create \S+ --draft\b/.test(s) && s.includes('dist/*/contexture-*.tar.gz') && /\bSHA256SUMS$/.test(s.trim()));
  const edit = r.findIndex((s) => /gh release edit \S+ --draft=false/.test(s));
  if (create < 0) out.push('no step makes a draft Release with every archive and SHA256SUMS attached');
  if (edit < 0) out.push('no step publishes the draft');
  if (create >= 0 && edit >= 0 && edit < create) out.push('the Release is published before its draft holds the assets');
  if (r.filter((s) => s.includes('gh release create')).length !== 1) out.push('a Release is made other than once as a draft');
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
  return TRIPLES.flatMap((t) => {
    const line = body.split('\n').find((l) => l.includes(`${t}`)) ?? '';
    const said = line.includes('): unverified') ? 'unverified' : line.includes('): verified') ? 'verified' : '';
    const owed = t === 'aarch64-apple-darwin' ? 'verified' : 'unverified';
    return said === owed ? [] : [`the Release notes do not name ${t} ${owed}`];
  });
}

function legs(w: Workflow): string[] {
  const out: string[] = [];
  const branches = (w.on?.push as { branches?: string[] } | null)?.branches ?? [];
  for (const b of ['main', 'unit/portable-runtime']) if (!branches.includes(b)) out.push(`no leg runs on a push to ${b}`);
  if (!w.on || !('pull_request' in w.on)) out.push('no leg runs on a pull request');
  const os = w.jobs?.suite?.strategy?.matrix?.os ?? [];
  if (!os.some((o) => o.startsWith('macos-')) || !os.some((o) => o.startsWith('ubuntu-'))) out.push('the legs are not macOS and Linux');
  if (os.some((o) => o.includes('windows'))) out.push('a Windows leg runs before its release');
  const r = runs(w.jobs?.suite);
  if (!r.some((s) => s.startsWith('cargo test'))) out.push('no leg runs cargo test');
  if (!r.some((s) => s.includes('vitest run'))) out.push('no leg runs the vitest projects');
  if (JSON.stringify(w.permissions) !== JSON.stringify({ contents: 'read' })) out.push('the test token is not read only');
  return out;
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

  it('builds the four shipped triples, each on its runner, and no Windows asset', () => {
    expect(platforms(w)).toEqual([]);
    expect(JSON.stringify(w).includes('windows')).toBe(false);
  });

  it('null check: a dropped triple, a Linux arm64 leg on an x86_64 runner, and a Windows leg read red', () => {
    expect(platforms(plant(w, (c) => c.jobs!.build!.strategy!.matrix!.include!.pop()))).not.toEqual([]);
    expect(platforms(plant(w, (c) => (c.jobs!.build!.strategy!.matrix!.include!.find((l) => l.triple === 'aarch64-unknown-linux-musl')!.runner = 'ubuntu-latest')))).not.toEqual([]);
    expect(platforms(plant(w, (c) => c.jobs!.build!.strategy!.matrix!.include!.push({ triple: 'x86_64-pc-windows-msvc', runner: 'windows-latest' })))).not.toEqual([]);
  });

  it('runs on a v* tag, and dispatched builds only by default: the archives as run artifacts, no Release', () => {
    expect(buildOnly(w)).toEqual([]);
  });

  it('null check: a dispatch without the build_only input, a publish gate ignoring it, and a build with no artifact read red', () => {
    expect(buildOnly(plant(w, (c) => delete (c.on!.workflow_dispatch as { inputs?: unknown }).inputs))).not.toEqual([]);
    expect(buildOnly(plant(w, (c) => (c.jobs!.publish!.if = "startsWith(github.ref, 'refs/tags/v')")))).not.toEqual([]);
    expect(buildOnly(plant(w, (c) => (c.jobs!.build!.steps = steps(c.jobs!.build).filter((s) => !s.uses?.startsWith('actions/upload-artifact@')))))).not.toEqual([]);
  });

  it('holds a read only token, raised to contents: write in the publish job alone', () => {
    expect(permissions(w)).toEqual([]);
  });

  it('null check: a publish job left read only, and a build job raising its token, read red', () => {
    expect(permissions(plant(w, (c) => (c.jobs!.publish!.permissions = { contents: 'read' })))).not.toEqual([]);
    expect(permissions(plant(w, (c) => (c.jobs!.build!.permissions = { contents: 'write' })))).not.toEqual([]);
  });

  it('after every build, makes the Release a draft with every archive and SHA256SUMS attached, then publishes it', () => {
    expect(draftThenPublish(w)).toEqual([]);
  });

  it('null check: the publish before the draft, a Release made public at once, and a publish job needing no build read red', () => {
    const swapped = plant(w, (c) => {
      const s = c.jobs!.publish!.steps!;
      const at = s.findIndex((x) => x.run?.includes('gh release create'));
      [s[at], s[at + 1]] = [s[at + 1]!, s[at]!];
    });
    expect(draftThenPublish(swapped)).not.toEqual([]);
    expect(draftThenPublish(plant(w, (c) => c.jobs!.publish!.steps!.forEach((s) => (s.run = s.run?.replace(' --draft ', ' ')))))).not.toEqual([]);
    expect(draftThenPublish(plant(w, (c) => delete c.jobs!.publish!.needs))).not.toEqual([]);
  });

  it('names macOS arm64 verified and the other three unverified in the Release notes', () => {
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
});

describe.concurrent('the hosted test workflow', () => {
  const w = read(TEST);

  it('runs cargo test and every vitest project on macOS and Linux, on pushes to main and unit/portable-runtime and on pull requests, with a read only token', () => {
    expect(legs(w)).toEqual([]);
  });

  it('null check: no pull request trigger, a Linux leg dropped, and the vitest step dropped read red', () => {
    expect(legs(plant(w, (c) => delete c.on!.pull_request))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.jobs!.suite!.strategy!.matrix!.os = ['macos-latest'])))).not.toEqual([]);
    expect(legs(plant(w, (c) => (c.jobs!.suite!.steps = steps(c.jobs!.suite).filter((s) => !s.run?.includes('vitest')))))).not.toEqual([]);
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
