import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { PRERELEASE } from '../support/probe';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';
import { atTop, git } from './walk';

type Verdict = { plugin: string; red: boolean; line: string };
type Check = { need?: string; verdicts: Verdict[] };
type Mention = { kind: 'comment' | 'quiet' | 'read' | 'unread'; line: string; reads: string[] };

const lines = (s: string): string[] => s.split('\n').filter(Boolean);

function run(root: string, ...args: string[]): string {
  const r = git(root, ...args);
  if (r.status !== 0) throw new Error(`git ${args.join(' ')} in ${root}: rc ${r.status}: ${r.stderr}`);
  return r.stdout;
}

const probe = (root: string, ...args: string[]): string | undefined => {
  const r = git(root, ...args);
  return r.status === 0 ? r.stdout : undefined;
};

const READ = /\$(?:\{CTX_EXTENSION_ROOT(?::-)?\}|CTX_EXTENSION_ROOT)\/([\w.-]+(?:\/[\w.-]+)*)(?![\w./$-])/g;
const GUARD = /\$\{CTX_EXTENSION_ROOT:-\}(?!"?\/)/g;

function census(body: string): Mention[] {
  return lines(body)
    .filter((line) => line.includes('CTX_EXTENSION_ROOT'))
    .map((line): Mention => {
      if (/^\s*#/.test(line)) return { kind: 'comment', line, reads: [] };
      const reads: string[] = [];
      const rest = line
        .replace(/'[^']*'/g, '')
        .replace(READ, (_m, path: string) => {
          reads.push(path);
          return '';
        })
        .replace(GUARD, '');
      const kind = rest.includes('CTX_EXTENSION_ROOT') ? 'unread' : reads.length ? 'read' : 'quiet';
      return { kind, line, reads };
    });
}

function readers(root: string, plugin = '*'): string[] {
  const r = git(root, 'grep', '--cached', '-l', '-F', 'CTX_EXTENSION_ROOT', '--', `:(glob)extensions/${plugin}/.contexture/**`, `:(glob)extensions/${plugin}/hooks/**`, ':(exclude,glob)**/*.md');
  if (r.status === 1) return [];
  if (r.status !== 0) throw new Error(`git grep in ${root}: rc ${r.status}: ${r.stderr}`);
  return lines(r.stdout);
}

function extras(root: string, plugin: string): string[] {
  const reads = readers(root, plugin).flatMap((f) => census(run(root, 'show', `:${f}`)).flatMap((m) => m.reads));
  return [...new Set(reads)].sort().map((p) => `extensions/${plugin}/${p}`);
}

const version = (manifest: string | undefined): string | undefined => manifest?.match(/^# version: [ \t]*(\S+)[ \t]*$/m)?.[1];

const triple = (v: string): number[] | undefined => (/^\d+\.\d+\.\d+$/.test(v) ? v.split('.').map(Number) : undefined);

function greater(a: string, b: string): boolean {
  const [x, y] = [triple(a), triple(b)];
  if (!x || !y) return false;
  const i = x.findIndex((n, k) => n !== y[k]);
  return i >= 0 && x[i] > y[i];
}

function shown(paths: string[]): string {
  const head = paths.slice(0, 5).join(', ');
  return paths.length > 5 ? `${head} (and ${paths.length - 5} more)` : head;
}

// the repository folder's rename: tags older than v0.89.0 keep the pre rename spelling, plugins/
const RENAME = [0, 89, 0] as const;

const tagParts = (tag: string): number[] | undefined => {
  const m = /^v(\d+)\.(\d+)\.(\d+)(?:-|$)/.exec(tag);
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : undefined;
};

const atLeast = (v: readonly number[], floor: readonly number[]): boolean => {
  for (let i = 0; i < floor.length; i++) if ((v[i] ?? 0) !== (floor[i] ?? 0)) return (v[i] ?? 0) > (floor[i] ?? 0);
  return true;
};

// spell: a current path's spelling at a tag: extensions/ reads as plugins/ before the rename
export function spell(path: string, tag: string): string {
  const v = tagParts(tag);
  if (v && atLeast(v, RENAME)) return path;
  return path.startsWith('extensions/') ? `plugins/${path.slice('extensions/'.length)}` : path;
}

const other = (path: string): string => (path.startsWith('extensions/') ? `plugins/${path.slice('extensions/'.length)}` : path);

type Spelling = (path: string, tag: string) => string;

// the tracked content of a package folder at a ref, or in the index, by its path relative to the
// folder: the payload compare reads past the rename without rename detection's noise
function treeEntries(root: string, ref: string, dir: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const line of lines(run(root, 'ls-tree', '-r', ref, '--', dir))) {
    const [meta, path] = line.split('\t');
    if (path && meta) out.set(path.slice(dir.length + 1), meta.split(' ')[2] ?? '');
  }
  return out;
}

function indexEntries(root: string, dir: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const line of lines(run(root, 'ls-files', '-s', '--', dir))) {
    const [meta, path] = line.split('\t');
    if (path && meta) out.set(path.slice(dir.length + 1), meta.split(' ')[1] ?? '');
  }
  return out;
}

function changedPayload(root: string, plugin: string, first: string): string[] {
  const current = `extensions/${plugin}`;
  const atTag = spell(current, first);
  const [tag, index] = [treeEntries(root, first, atTag), indexEntries(root, current)];
  const extra = new Set(extras(root, plugin).map((p) => p.slice(current.length + 1)));
  const payload = (rel: string): boolean => rel.startsWith('.contexture/') || rel.startsWith('hooks/') || extra.has(rel);
  const rels = [...new Set([...tag.keys(), ...index.keys()])].filter(payload);
  return rels.filter((rel) => tag.get(rel) !== index.get(rel)).sort().map((rel) => `${current}/${rel}`);
}

function verdict(root: string, tag: string, manifest: string, spelling: Spelling = spell): Verdict {
  const plugin = manifest.split('/')[1]!;
  const green = (line: string): Verdict => ({ plugin, red: false, line });
  const red = (line: string): Verdict => ({ plugin, red: true, line });
  const now = version(probe(root, 'show', `:${manifest}`));
  const path = spelling(manifest, tag);
  const then = version(probe(root, 'show', `${tag}:${path}`));
  if (!now) return red(`${plugin}: ${manifest} carries no version line in the index`);
  if (!then) {
    const twin = other(path);
    if (twin !== path && probe(root, 'show', `${tag}:${twin}`) !== undefined) {
      return red(`${plugin}: ${path} is absent at ${tag} while ${twin} exists; the pre rename spelling mapping is missing`);
    }
    return green(`${plugin} ${now}: absent at ${tag}`);
  }
  if (now !== then) {
    return greater(now, then) ? green(`${plugin} ${now}: bumped from ${then} at ${tag}`) : red(`${plugin} ${now} in the index is not a greater x.y.z than ${then} at ${tag}`);
  }
  const names = [...new Set([manifest, other(manifest)])];
  const before = (c: string): string | undefined => names.map((n) => version(probe(root, 'show', `${c}^:${n}`))).find((v) => v !== undefined);
  const commit = lines(run(root, 'log', '--format=%H', '-G^# version:', tag, '--', ...names)).find((c) => before(c) !== now);
  const first = commit ? lines(run(root, 'tag', '--list', 'v[0-9]*', '--contains', commit, '--merged', tag, '--sort=v:refname'))[0] : undefined;
  if (!first) return red(`${plugin} ${now}: no release tag holds the commit that set it`);
  const paths = changedPayload(root, plugin, first);
  if (!paths.length) return green(`${plugin} ${now}: payload unchanged since ${first}`);
  return red(`${plugin} ${now} first shipped in ${first}, and its payload changed since: ${shown(paths)}; bump extensions/${plugin}/manifest`);
}

function check(root: string, spelling: Spelling = spell): Check {
  if (probe(root, 'rev-parse', '--is-shallow-repository')?.trim() === 'true') return { need: 'a full clone, not a shallow one (git fetch --unshallow)', verdicts: [] };
  const tag = probe(root, 'describe', '--tags', '--abbrev=0', '--match', 'v[0-9]*')?.trim();
  if (!tag) return { need: 'a release tag reachable from HEAD (git fetch --tags)', verdicts: [] };
  const manifests = lines(run(root, 'ls-files', '--', ':(glob)extensions/*/manifest'));
  return { verdicts: manifests.map((m) => verdict(root, tag, m, spelling)) };
}

const summary = (c: Check): string => c.need ?? (c.verdicts.filter((v) => v.red).map((v) => v.line).join(' | ') || 'green');

const real: Check = atTop() ? check(ROOT) : { need: 'git and the repository top at the root', verdicts: [] };

describe.skipIf(real.need !== undefined && !PRERELEASE)(`the plugin versions on the tracked tree${real.need ? ` (needs ${real.need})` : ''}`, () => {
  it('[plugins-r11] the check has what it needs, since a skipped check proves nothing in the pre-release set', () => {
    expect(real.need).toBeUndefined();
  });

  it('[plugins-r11] every catalog plugin with a manifest gets a verdict', () => {
    const plugins = catalog(ROOT);
    expect(plugins.length).toBeGreaterThan(4);
    expect(real.verdicts.map((v) => v.plugin)).toEqual(plugins);
  });

  it('[plugins-r11] a plugin whose payload changed since the release that first shipped its version bumps that version', () => {
    expect(real.verdicts.filter((v) => v.red).map((v) => v.line)).toEqual([]);
  });

  it('[plugins-r11] the payload scripts, which inherit a part hook environment, name the extension folder only as a guard, a comment, quoted text, or a literal read', () => {
    const mentions = readers(ROOT).flatMap((f) => census(run(ROOT, 'show', `:${f}`)));
    // the docs shell programs were the last tracked payload scripts that read the extension
    // folder; they retired with the binary, so no tracked script is left to census. A future
    // shell payload is still caught by the unit cases below and by this walk.
    expect(mentions).toEqual([]);
    expect(extras(ROOT, 'docs-discipline')).toEqual([]);
  });
});

describe.concurrent('the extension folder census', () => {
  it('[plugins-r11] a planted literal read yields its path, braced, bare, or behind the empty default guard', () => {
    expect(census('cp "$CTX_EXTENSION_ROOT/docs/extra.md" "$CTX_ROOT/x"').map((m) => [m.kind, m.reads])).toEqual([['read', ['docs/extra.md']]]);
    expect(census('seed=${CTX_EXTENSION_ROOT}/seed/a.md').map((m) => [m.kind, m.reads])).toEqual([['read', ['seed/a.md']]]);
    expect(census('seed=${CTX_EXTENSION_ROOT:-}/seed/b.md').map((m) => [m.kind, m.reads])).toEqual([['read', ['seed/b.md']]]);
  });

  it('[plugins-r11] a guard, a comment, and quoted text read no path', () => {
    const body = ['# the installer exports CTX_EXTENSION_ROOT', 'if [ -z "${CTX_EXTENSION_ROOT:-}" ]; then', "  echo 'CTX_EXTENSION_ROOT is not set' >&2"].join('\n');
    expect(census(body).map((m) => m.kind)).toEqual(['comment', 'quiet', 'quiet']);
  });

  it('[plugins-r11] a read the census cannot name reads unread', () => {
    expect(census('cp "$CTX_EXTENSION_ROOT/$name" .').map((m) => m.kind)).toEqual(['unread']);
    expect(census('cd "$CTX_EXTENSION_ROOT"').map((m) => m.kind)).toEqual(['unread']);
    expect(census('cp "${CTX_EXTENSION_ROOT:-}"/docs/seed.md .').map((m) => m.kind)).toEqual(['unread']);
  });
});

const MODULE_PART = /^# part: module (\S+)$/gm;

function lockstep(root: string, plugin: string): Verdict {
  const green = (line: string): Verdict => ({ plugin, red: false, line });
  const red = (line: string): Verdict => ({ plugin, red: true, line });
  const manifest = readFileSync(join(root, 'extensions', plugin, 'manifest'), 'utf8');
  const parts = [...manifest.matchAll(MODULE_PART)].map((m) => m[1]);
  if (parts.length !== 1) return green(`${plugin}: ${parts.length} module parts, outside the lockstep`);
  const file = `extensions/${plugin}/.contexture/extensions/${parts[0]}/module`;
  if (!existsSync(join(root, file))) return red(`${plugin}: its module part names ${file}, which is absent`);
  const pv = version(manifest);
  const mv = version(readFileSync(join(root, file), 'utf8'));
  if (!mv) return green(`${plugin}: ${file} carries no version line, exempt`);
  if (mv !== pv) return red(`${plugin}: ${file} reads ${mv} while its manifest reads ${pv}; a single-module package moves both together`);
  return green(`${plugin} ${pv}: the module file moves with its manifest`);
}

const catalog = (root: string): string[] => readdirSync(join(root, 'extensions')).filter((p) => existsSync(join(root, 'extensions', p, 'manifest'))).sort();

describe.concurrent('the single-module version lockstep', () => {
  it('[plugins-r11] every catalog package with one module part and a versioned module file holds the module version equal to its manifest', () => {
    const verdicts = catalog(ROOT).map((p) => lockstep(ROOT, p));
    expect(verdicts.filter((v) => v.red).map((v) => v.line)).toEqual([]);
    expect(verdicts.find((v) => v.plugin === 'docs-discipline')?.line).toMatch(/^docs-discipline \S+: the module file moves with its manifest$/);
    expect(verdicts.find((v) => v.plugin === 'ast-doc-graph')?.line).toBe('ast-doc-graph: extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/module carries no version line, exempt');
  });

  it('[plugins-r11] a planted mismatch reads red; a versionless module file, a second module part, and a blank-padded equal version read green', () => {
    const root = sandbox('plugin-lockstep');
    const pkg = (name: string, manifestBody: string, modules: Record<string, string>): void => {
      put(join(root, 'extensions', name, 'manifest'), manifestBody);
      for (const [path, body] of Object.entries(modules)) put(join(root, 'extensions', name, '.contexture/extensions', path, 'module'), body);
    };
    const one = (v: string, part = 'modules/m'): string => `# summary: s\n# version: ${v}\n# kind: feature\n# part: module ${part}\n`;
    pkg('apart', one('1.0.1'), { 'modules/m': '# summary: m\n# version: 1.0.0\n' });
    pkg('plain', one('1.0.1'), { 'modules/m': '# summary: m\n' });
    pkg('twin', `${one('1.0.1')}# part: module modules/n\n`, { 'modules/m': '# summary: m\n# version: 1.0.0\n', 'modules/n': '# summary: n\n# version: 1.0.0\n' });
    pkg('padded', one('1.0.1\t'), { 'modules/m': '# summary: m\n# version:  1.0.1 \n' });
    pkg('lost', one('1.0.1', 'modules/gone'), {});
    expect(catalog(root).map((p) => lockstep(root, p))).toEqual([
      { plugin: 'apart', red: true, line: 'apart: extensions/apart/.contexture/extensions/modules/m/module reads 1.0.0 while its manifest reads 1.0.1; a single-module package moves both together' },
      { plugin: 'lost', red: true, line: 'lost: its module part names extensions/lost/.contexture/extensions/modules/gone/module, which is absent' },
      { plugin: 'padded', red: false, line: 'padded 1.0.1: the module file moves with its manifest' },
      { plugin: 'plain', red: false, line: 'plain: extensions/plain/.contexture/extensions/modules/m/module carries no version line, exempt' },
      { plugin: 'twin', red: false, line: 'twin: 2 module parts, outside the lockstep' },
    ]);
  });
});

const IDENTITY = { GIT_AUTHOR_NAME: 'suite', GIT_AUTHOR_EMAIL: 'suite@example.invalid', GIT_COMMITTER_NAME: 'suite', GIT_COMMITTER_EMAIL: 'suite@example.invalid' };

function repository(label: string) {
  const dir = sandbox(label);
  const env = { ...process.env, ...IDENTITY, GIT_CEILING_DIRECTORIES: dirname(dir) };
  const sh = (...args: string[]): string => {
    const r = spawnSync('git', ['-C', dir, '-c', 'commit.gpgsign=false', '-c', 'tag.gpgsign=false', ...args], { encoding: 'utf8', env });
    if (r.status !== 0) throw new Error(`git ${args.join(' ')}: rc ${r.status}: ${r.stderr}`);
    return r.stdout;
  };
  const write = (rel: string, body: string): string => put(join(dir, rel), body);
  sh('init', '-q', '-b', 'main');
  return { dir, env, sh, write };
}

const MODULE = 'extensions/demo/.contexture/extensions/modules/demo/module';
const manifest = (v: string): string => `# summary: demo\n# version: ${v}\n# kind: feature\n# part: module modules/demo\n`;

describe('the ship breath states in a sandbox repository', () => {
  it('[plugins-r11] each state reads its verdict from the index against the release that first shipped the version', () => {
    const { dir, env, sh, write } = repository('plugin-versions');
    write('extensions/demo/manifest', manifest('1.0.0'));
    write(MODULE, '# summary: demo\n');
    write('extensions/demo/.contexture/extensions/modules/demo/install', '#!/bin/sh\nseed=$CTX_EXTENSION_ROOT/docs/seed.md\nsh "$CTX_ROOT/.contexture/extensions/modules/demo/scripts/seed"\n');
    write('extensions/demo/.contexture/extensions/modules/demo/scripts/seed', '#!/bin/sh\ncp "$CTX_EXTENSION_ROOT/docs/extra.md" "$CTX_ROOT/extra.md"\n');
    write('extensions/demo/docs/seed.md', 'seed\n');
    write('extensions/demo/docs/extra.md', 'extra\n');
    write('extensions/demo/README.md', 'readme\n');
    const states: [string, string][] = [];
    const note = (state: string): void => {
      states.push([state, summary(check(dir))]);
    };
    const stage = (): void => {
      sh('add', '-A');
    };

    sh('add', '-A');
    sh('commit', '-q', '-m', 'one');
    sh('tag', '-a', 'v0.89.1', '-m', 'v0.89.1');
    note('tagged');
    write('extensions/demo/README.md', 'readme, changed\n');
    stage();
    note('an extension-root README change staged');
    write('extensions/demo/docs/seed.md', 'seed, changed\n');
    stage();
    note('a hook-applied seed change staged');
    sh('reset', '-q', '--hard');
    write('extensions/demo/docs/extra.md', 'extra, changed\n');
    stage();
    note('a change staged to a file a script the hook runs applies');
    sh('reset', '-q', '--hard');
    write('extensions/demo/hooks/probe', '#!/bin/sh\nexit 0\n');
    stage();
    note('an extension-level hook change staged with the version unchanged');
    sh('reset', '-q', '--hard');
    write(MODULE, '# summary: demo, changed\n');
    note('a payload edit left unstaged');
    stage();
    note('a payload change staged with the version unchanged');
    write('extensions/demo/manifest', manifest('1.0.1'));
    stage();
    note('the bump staged');
    sh('commit', '-q', '-m', 'two');
    note('committed');
    sh('tag', '-a', 'v0.89.2', '-m', 'v0.89.2');
    note('tagged again');
    write(MODULE, '# summary: demo, changed again\n');
    stage();
    note('changed again after the tag');
    write('extensions/demo/manifest', manifest('1.0.0'));
    stage();
    note('a lower version staged');
    sh('reset', '-q', '--hard');
    write('extensions/demo/manifest', manifest('1.0.2'));
    stage();
    note('a bump with no payload change staged');
    sh('reset', '-q', '--hard');
    write('extensions/fresh/manifest', manifest('1.0.0'));
    write('extensions/fresh/.contexture/extensions/modules/fresh/module', '# summary: fresh\n');
    stage();
    note('a plugin absent at the tag staged');
    sh('reset', '-q', '--hard');
    write(MODULE, '# summary: demo, released unbumped\n');
    write('extensions/demo/manifest', manifest('1.0.1 '));
    stage();
    sh('commit', '-q', '-m', 'three');
    sh('tag', '-a', 'v0.89.3', '-m', 'v0.89.3');
    note('released unbumped, the version line touched and its value kept');

    const shallow = sandbox('plugin-versions-shallow');
    const clone = spawnSync('git', ['clone', '-q', '--depth', '1', `file://${dir}`, shallow], { encoding: 'utf8', env });
    expect(clone.status, clone.stderr).toBe(0);
    states.push(['a shallow clone', summary(check(shallow))]);

    const bare = repository('plugin-versions-untagged');
    bare.write('extensions/demo/manifest', manifest('1.0.0'));
    bare.sh('add', '-A');
    bare.sh('commit', '-q', '-m', 'one');
    states.push(['no release tag', summary(check(bare.dir))]);

    expect(states).toEqual([
      ['tagged', 'green'],
      ['an extension-root README change staged', 'green'],
      ['a hook-applied seed change staged', 'demo 1.0.0 first shipped in v0.89.1, and its payload changed since: extensions/demo/docs/seed.md; bump extensions/demo/manifest'],
      ['a change staged to a file a script the hook runs applies', 'demo 1.0.0 first shipped in v0.89.1, and its payload changed since: extensions/demo/docs/extra.md; bump extensions/demo/manifest'],
      ['an extension-level hook change staged with the version unchanged', 'demo 1.0.0 first shipped in v0.89.1, and its payload changed since: extensions/demo/hooks/probe; bump extensions/demo/manifest'],
      ['a payload edit left unstaged', 'green'],
      ['a payload change staged with the version unchanged', `demo 1.0.0 first shipped in v0.89.1, and its payload changed since: ${MODULE}; bump extensions/demo/manifest`],
      ['the bump staged', 'green'],
      ['committed', 'green'],
      ['tagged again', 'green'],
      ['changed again after the tag', `demo 1.0.1 first shipped in v0.89.2, and its payload changed since: ${MODULE}; bump extensions/demo/manifest`],
      ['a lower version staged', 'demo 1.0.0 in the index is not a greater x.y.z than 1.0.1 at v0.89.2'],
      ['a bump with no payload change staged', 'green'],
      ['a plugin absent at the tag staged', 'green'],
      ['released unbumped, the version line touched and its value kept', `demo 1.0.1 first shipped in v0.89.2, and its payload changed since: ${MODULE}; bump extensions/demo/manifest`],
      ['a shallow clone', 'a full clone, not a shallow one (git fetch --unshallow)'],
      ['no release tag', 'a release tag reachable from HEAD (git fetch --tags)'],
    ]);
  });

  it('[plugins-r11] maps a current path to its pre rename spelling at a tag older than v0.89.0 and to the current spelling at v0.89.0 and later', () => {
    expect(spell('extensions/demo/manifest', 'v0.88.0')).toBe('plugins/demo/manifest');
    expect(spell('extensions/demo/docs/seed.md', 'v0.87.0')).toBe('plugins/demo/docs/seed.md');
    expect(spell('extensions/demo/manifest', 'v0.89.0')).toBe('extensions/demo/manifest');
    expect(spell('extensions/demo/manifest', 'v0.91.0')).toBe('extensions/demo/manifest');
    expect(spell('extensions/demo/manifest', 'v0.96.0-windows')).toBe('extensions/demo/manifest');
    expect(spell('extensions/demo/manifest', 'v0.88.0-windows')).toBe('plugins/demo/manifest');
    expect(spell('extensions/demo/manifest', 'nightly')).toBe('plugins/demo/manifest');
  });

  it('[plugins-r11] reads a version and a payload across the rename at an older tag, and reads red when the mapping is missing', () => {
    const { dir, sh, write } = repository('plugin-versions-mapping');
    const oldManifest = 'plugins/demo/manifest';
    const oldModule = 'plugins/demo/.contexture/extensions/modules/demo/module';
    write(oldManifest, manifest('1.0.0'));
    write(oldModule, '# summary: demo\n');
    write('plugins/demo/.contexture/extensions/modules/demo/scripts/seed', '#!/bin/sh\ncp "$CTX_EXTENSION_ROOT/docs/seed.md" "$CTX_ROOT/seed.md"\n');
    write('plugins/demo/docs/seed.md', 'seed\n');
    sh('add', '-A');
    sh('commit', '-q', '-m', 'before the rename');
    sh('tag', '-a', 'v0.88.0', '-m', 'v0.88.0');
    sh('mv', 'plugins', 'extensions');
    sh('commit', '-q', '-m', 'the rename');
    expect(summary(check(dir))).toBe('green');
    expect(summary(check(dir, (p: string) => p))).toBe('demo: extensions/demo/manifest is absent at v0.88.0 while plugins/demo/manifest exists; the pre rename spelling mapping is missing');
    write('extensions/demo/docs/seed.md', 'seed, changed\n');
    sh('add', '-A');
    expect(summary(check(dir))).toBe('demo 1.0.0 first shipped in v0.88.0, and its payload changed since: extensions/demo/docs/seed.md; bump extensions/demo/manifest');
  });

  it('[plugins-r11] the shown paths stop at five and count the rest; a version line reads as the installer reads it; a greater version compares x.y.z numerically', () => {
    expect(shown(['a', 'b', 'c', 'd', 'e', 'f', 'g'])).toBe('a, b, c, d, e (and 2 more)');
    expect(version('# summary: demo\n# version: \t1.0.0\t\n# kind: feature\n')).toBe('1.0.0');
    expect(greater('1.10.0', '1.9.9')).toBe(true);
    expect(greater('1.0.0', '1.0.0')).toBe(false);
    expect(greater('2.0', '1.0.0')).toBe(false);
  });
});
