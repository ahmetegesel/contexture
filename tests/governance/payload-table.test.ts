import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { expect } from 'vitest';
import { ANCHOR_REL, isCargoFile, isPlaced, PLACED } from '../support/native';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { atTop, git, kids, text } from './walk';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('sh');


const SHIPPED = 'base/.contexture/{storage,laws,modules/lane,modules/rhythm,modules/store,modules/unit,ONBOARDING.md}';

// the build's own configuration beside the manifest: cargo and clippy read it, and the payload
// ships none of it
const BUILD_CONFIGS: readonly string[] = ['base/clippy.toml'];

const rooted = atTop();

const declaration = (rel: string): string => text(join(ROOT, rel)).match(/base\/\.contexture\/\{[^}]*\}/)?.[0] ?? '';

function roots(decl: string): string[] {
  const [prefix, inner] = [decl.slice(0, decl.indexOf('{')), decl.slice(decl.indexOf('{') + 1, -1)];
  return inner.split(',').map((r) => prefix + r);
}

const under = (path: string, root: string) => path === root || path.startsWith(`${root}/`);

const guide = (): string => text(join(ROOT, 'docs/adoption.md'));

const stepOf = (heading: string, n: number): string => {
  const body = guide();
  const start = body.indexOf(`\n## ${heading}\n`);
  if (start < 0) return '';
  const end = body.indexOf('\n## ', start + 1);
  return body.slice(start, end < 0 ? undefined : end).match(new RegExp(`^${n}\\. .*$`, 'm'))?.[0] ?? '';
};

const updatingStep = (n: number): string => stepOf('Updating', n);

const listing = (tree: string): string => `git diff --name-only --no-renames --diff-filter=D <live-tag> <tag> -- ${tree}`;

const REMOVE_EMPTIED = 'while IFS= read -r p; do rm -f "$p"; rmdir -p "$(dirname "$p")" 2>/dev/null || :; done';

const loopAfterListing = (step: string, tree: string): string => {
  const head = `${listing(tree)} | `;
  const at = step.indexOf(head);
  if (at < 0) return '';
  const rest = step.slice(at + head.length);
  return rest.slice(0, rest.indexOf('`'));
};

const deleteListings = (body: string): string[] => body.match(/git diff [^`\n]*--diff-filter=D[^`\n]*/g) ?? [];

const guides = (): string[] => [...kids(join(ROOT, 'docs')).filter((p) => p.endsWith('.md')), join(ROOT, 'README.md')];

const COMPARE = 'diff -rq -x tmp base/.contexture .contexture';

const OWNED_FOLDERS = ['units', 'sessions', 'store', 'backups', 'rhythms', 'tmp'];

const compareLine = (): string => guide().split('\n').find((l) => l.startsWith(COMPARE)) ?? '';

const compareFilter = (): string => compareLine().slice(COMPARE.length).replace(/^\s*\|\s*/, '');

const plant = (root: string, files: Record<string, string>): void => {
  for (const [rel, body] of Object.entries(files)) {
    mkdirSync(dirname(join(root, rel)), { recursive: true });
    writeFileSync(join(root, rel), body);
  }
};

const compared = (cwd: string, command: string): string[] =>
  spawnSync('sh', ['-c', command], { cwd, encoding: 'utf8' }).stdout.split('\n').filter(Boolean).sort();

const compareReading = (): string => guide().split('\n').find((l) => l.startsWith('Each `Only in .contexture...` line')) ?? '';

const tagsAsked = (): string[] => (compareReading().match(/`git log --tags [^`]*`/g) ?? []).map((c) => c.slice(1, -1));

const shipped = (command: string, placeholder: string, path: string): string =>
  spawnSync('sh', ['-c', command.replace(placeholder, path)], { cwd: ROOT, encoding: 'utf8' }).stdout.trim();

const throughFilter = (filter: string, lines: string[]): string[] =>
  spawnSync('sh', ['-c', `printf '%s\\n' "$@" | ${filter || 'cat'}`, 'sh', ...lines], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean);

describe.concurrent('the Updating path', () => {
  it('step 8 deletes the catalog paths the range removed, or refreshes the catalog whole, since catalog meta moves no version', () => {
    const step = updatingStep(8);
    expect(step).toMatch(/^8\. Update the installed extensions: /);
    expect(step).toContain(listing('extensions/'));
    expect(step).toContain('git archive <tag> extensions/ | tar -x -C <your-repo>');
  });

  it.each([
    ['Payload classes and syncing', 3, 'base/'],
    ['Updating', 6, 'base/'],
    ['Updating', 8, 'extensions/'],
  ] as const)('%s step %i lists the removed %s paths with rename detection off and removes each folder the deletes empty', (heading, n, tree) => {
    const step = stepOf(heading, n);
    expect(step).toMatch(new RegExp(`^${n}\\. `));
    expect(step).toContain(`${listing(tree)} | `);
    expect(step).toContain(REMOVE_EMPTIED);
  });

  it('the step 6 removal loop ends rc 0, deleting every listed path, removing the folders it empties, and keeping a folder that still holds an entry', () => {
    const loop = loopAfterListing(updatingStep(6), 'base/');
    expect(loop).toContain('while IFS= read -r p');
    const tree = sandbox('removal-loop');
    mkdirSync(join(tree, 'gone/deep'), { recursive: true });
    mkdirSync(join(tree, 'kept'));
    for (const f of ['gone/deep/x', 'kept/y', 'kept/z']) writeFileSync(join(tree, f), '');
    const run = spawnSync('sh', ['-c', `printf '%s\\n' "$@" | ${loop}`, 'sh', 'base/gone/deep/x', 'base/kept/y'], { cwd: tree, encoding: 'utf8' });
    expect(run.status).toBe(0);
    expect(existsSync(join(tree, 'gone/deep/x'))).toBe(false);
    expect(existsSync(join(tree, 'kept/y'))).toBe(false);
    expect(existsSync(join(tree, 'gone'))).toBe(false);
    expect(existsSync(join(tree, 'kept/z'))).toBe(true);
  });

  it('no guide lists removed paths with rename detection on, which reports a moved file as a rename and leaves it off the list', () => {
    const found = guides().flatMap((p) => deleteListings(text(p)));
    expect(found.length).toBeGreaterThanOrEqual(3);
    expect(found.filter((c) => !c.includes('--no-renames'))).toEqual([]);
  });

  it('step 9 ensures the scratch drawer ignore line, after the whitelist in a deny-by-default workspace', () => {
    const step = updatingStep(9);
    expect(step).toMatch(/^9\. Compose the law layer: /);
    expect(step).toContain('the line `.contexture/tmp/`');
    expect(step).toContain('a standalone repository adds `.contexture/tmp/` to its ignore file');
    expect(step).toContain('a deny-by-default workspace adds it after its `!.contexture/**` whitelist line');
  });

  it('the deny-by-default block re-ignores the scratch drawer after the drawer whitelist', () => {
    const block = guide().match(/```\n\*\n!\.gitignore\n[\s\S]*?```/)?.[0].split('\n') ?? [];
    expect(block.indexOf('.contexture/tmp/')).toBeGreaterThan(block.indexOf('!.contexture/**'));
    expect(block.indexOf('!.contexture/**')).toBeGreaterThan(0);
  });

  it('the listing census flags a planted listing with rename detection on', () => {
    const planted = 'delete them (`git diff --name-only --diff-filter=D <live-tag> <tag> -- base/` lists them)';
    expect(deleteListings(planted).filter((c) => !c.includes('--no-renames'))).toHaveLength(1);
  });

  it('the payload compare prints a leftover module folder and the retired templates folder, and drops only the workspace-owned top folders, the catalog, and files', () => {
    const leftovers = ['Only in .contexture/modules: session', 'Only in .contexture/modules: lane', 'Only in .contexture: templates'];
    const owned = OWNED_FOLDERS.map((f) => `Only in .contexture: ${f}`);
    const files = ['catalog', 'config', 'storage.conf', '.DS_Store'].map((f) => `Only in .contexture: ${f}`);
    expect(compareFilter()).not.toBe('');
    expect(throughFilter(compareFilter(), [...leftovers, ...owned, ...files])).toEqual(leftovers);
  });

  it("the compare stays out of every scratch drawer on both sides and drops the store and backups folders, on the checkout operand and on a tag tree extracted under the scratch drawer, while every left only line and the workspace's own still print", () => {
    const line = compareLine();
    expect(line).toContain(`${COMPARE} | `);
    const payload = { ctx: 'same', 'modules/unit/verb': 'same' };
    const drawer = { 'modules/session/append': 'leftover', 'store/containers/x': 'record', 'backups/sweep-1/y': 'backup', 'ideas/rust-driver': 'idea' };

    const checkout = sandbox('compare-checkout');
    plant(join(checkout, 'base/.contexture'), { ...payload, 'modules/unit/planted': 'payload', 'tmp/base-only': 'x', 'tmp/shared': 'base', 'modules/unit/tmp/deep': 'base' });
    plant(join(checkout, '.contexture'), { ...payload, ...drawer, 'tmp/live-only': 'x', 'tmp/shared': 'live', 'modules/unit/tmp/deep': 'live' });
    expect(compared(checkout, 'diff -rq base/.contexture .contexture')).toContain('Only in base/.contexture/tmp: base-only');
    expect(compared(checkout, line)).toEqual(['Only in .contexture/modules: session', 'Only in .contexture: ideas', 'Only in base/.contexture/modules/unit: planted'].sort());

    const live = sandbox('compare-tag-tree');
    const tag = '.contexture/tmp/tag/base/.contexture';
    plant(join(live, tag), { ...payload, 'modules/unit/planted': 'payload', 'templates/recipe.md': 'retired', 'modules/unit/tmp/deep': 'tag' });
    plant(join(live, '.contexture'), { ...payload, ...drawer, 'tmp/other': 'x', 'modules/unit/tmp/deep': 'live' });
    const run = line.replace(' base/.contexture .contexture |', ` ${tag} .contexture |`);
    expect(run).not.toBe(line);
    expect(compared(live, `diff -rq ${tag} .contexture`)).toContain(`Files ${tag}/modules/unit/tmp/deep and .contexture/modules/unit/tmp/deep differ`);
    expect(compared(live, run)).toEqual(
      ['Only in .contexture/modules: session', `Only in ${tag}/modules/unit: planted`, `Only in ${tag}: templates`, 'Only in .contexture: ideas'].sort(),
    );
  });

  it("the compare's reading names the module data folder class: a module's data folder at the drawer's top prints and reads as the workspace's own by the tags", () => {
    expect(compareReading()).toContain("A module's data folder at the drawer's top, named by the module's installed name (`Only in .contexture: ideas` for the ideas module), prints and reads as the workspace's own by the tags");
  });

  it("the compare's reading names the -x requirement: a diff refusing the option prints nothing through the pipe, which reads like a clean compare", () => {
    const reading = compareReading();
    expect(reading).toContain('The `-x` option is outside POSIX `diff`: GNU diff and the BSD and macOS diff take it, while busybox diff has no `-x` and refuses it');
    expect(reading).toContain('read an empty compare as clean only when the diff printed no error line');
    const tree = sandbox('compare-refused');
    const payload = { ctx: 'same', 'modules/unit/verb': 'same' };
    plant(join(tree, 'base/.contexture'), payload);
    plant(join(tree, '.contexture'), { ...payload, 'modules/session/append': 'leftover' });
    const line = compareLine();
    expect(compared(tree, line)).toEqual(['Only in .contexture/modules: session']);
    const refused = line.replace(' -x tmp ', ' --no-such-option ');
    expect(refused).not.toBe(line);
    expect(compared(tree, refused)).toEqual([]);
  });

  it('the compare seeds the tag tree with extensions/modules when the drawer holds the extension root, so an installed package reads workspace owned and a leftover lane still reads a missed delete', () => {
    expect(guide()).toContain('if [ -d .contexture/extensions ]; then mkdir -p <tag-tree>/base/.contexture/extensions/modules; fi');
    const reading = compareReading();
    expect(reading).toContain('when the live drawer holds `.contexture/extensions`, seed the scratch tag-tree copy with `extensions/modules` before the diff');
    expect(reading).toContain('while a module folder under `extensions/modules` a tag shipped under `base/` still prints and reads a missed delete by the tags');
  });

  it('the seed makes the compare descend into the extension root: the unseeded diff hides the package overlay behind one line, the seeded one prints the package and the leftover lane', () => {
    const tree = sandbox('compare-seed');
    const tag = join(tree, 'tag');
    const live = join(tree, 'live/.contexture');
    mkdirSync(join(tag, 'base/.contexture'), { recursive: true });
    mkdirSync(join(live, 'extensions/modules/docs'), { recursive: true });
    mkdirSync(join(live, 'extensions/modules/lane'), { recursive: true });
    const diff = (): string[] =>
      spawnSync('sh', ['-c', `diff -rq '${join(tag, 'base/.contexture')}' '${live}'`], { encoding: 'utf8' }).stdout.split('\n').filter(Boolean);
    expect(diff()).toEqual([`Only in ${live}: extensions`]);
    mkdirSync(join(tag, 'base/.contexture/extensions/modules'), { recursive: true });
    expect(diff()).toEqual([`Only in ${live}/extensions/modules: docs`, `Only in ${live}/extensions/modules: lane`]);
  });

  it("the compare's reading tells a missed delete from the workspace's own by the tags: shipped under base/, or a module folder an extension shipped before v0.60", () => {
    const reading = compareReading();
    expect(reading).toContain('a printed path some tag shipped under `base/` is a missed delete (`git log --tags --format=%h -1 -- base/.contexture/<path>` names a commit');
    expect(reading).toContain("a folder under `.contexture/modules/` some tag shipped under an extension's `.contexture`, that extension's home from before v0.60 (`git log --tags --format=%h -1 -- 'plugins/*/.contexture/modules/<name>/*'` names a commit)");
    expect(reading).toContain("any other path, where both print nothing, is the workspace's own");
  });

  it.skipIf(!rooted)("the reading's tags commands name the leftovers and a pre v0.60 plugin home, and nothing for the workspace's own names", () => {
    const [base, plugin] = [tagsAsked().find((c) => c.includes('<path>')) ?? '', tagsAsked().find((c) => c.includes('<name>')) ?? ''];
    expect(base).not.toBe('');
    expect(plugin).not.toBe('');
    for (const path of ['modules/session', 'modules/lane', 'templates']) expect(shipped(base, '<path>', path)).toMatch(/^[0-9a-f]{4,}$/);
    expect(shipped(plugin, '<name>', 'docs')).toMatch(/^[0-9a-f]{4,}$/);
    for (const path of ['modules/feedback', 'setups', 'config', 'modules/docs']) expect(shipped(base, '<path>', path)).toBe('');
    for (const name of ['feedback', 'unit']) expect(shipped(plugin, '<name>', name)).toBe('');
  });
});

const topology = (name: 'standalone repo' | 'parent workspace'): string[] => {
  const lines = text(join(ROOT, 'base/.contexture/ONBOARDING.md')).split('\n');
  const start = lines.indexOf(`    ${name}:`);
  if (start < 0) return [];
  const end = lines.findIndex((l, i) => i > start && /^ {0,4}\S/.test(l));
  return lines.slice(start + 1, end < 0 ? undefined : end);
};

describe.concurrent("the adoption procedure's gitignore guidance", () => {
  it('a standalone repository ignores the scratch drawer', () => {
    expect(topology('standalone repo').some((l) => l.includes('always ignore the scratch drawer with the line .contexture/tmp/'))).toBe(true);
  });

  it('a deny-by-default workspace re-ignores the scratch drawer after the drawer whitelist', () => {
    const lines = topology('parent workspace');
    const whitelist = lines.indexOf('        !.contexture/**');
    expect(whitelist).toBeGreaterThan(0);
    expect(lines.findIndex((l) => l.includes('the line .contexture/tmp/ follows !.contexture/**'))).toBeGreaterThan(whitelist);
  });
});

const LF_BLOCK = [
  '# contexture: begin LF line endings',
  '.contexture/** text=auto eol=lf',
  '/AGENTS.md text=auto eol=lf',
  '/AGENTS.workspace.md text=auto eol=lf',
  '/AGENTS.local.md text=auto eol=lf',
  '/CLAUDE.md text=auto eol=lf',
  '/GEMINI.md text=auto eol=lf',
  '# contexture: end LF line endings',
];

describe.concurrent('the LF line endings setting', () => {
  // --no-index reads the ignore rules alone: by default git check-ignore skips a tracked path, so a removed whitelist line would read as not ignored
  const ignored = (cwd: string): number | null => git(cwd, 'check-ignore', '-q', '--no-index', '.gitattributes').status;

  it('the repository keeps its text LF through the root .gitattributes line and the marked LF block', () => {
    expect(text(join(ROOT, '.gitattributes'))).toBe(`* text=auto eol=lf\n${LF_BLOCK.join('\n')}\n`);
  });

  it.skipIf(!rooted)('the deny-by-default ignore file whitelists .gitattributes by its rules alone, and the instrument reads a tracked planted file without the line as ignored', () => {
    expect(ignored(ROOT)).toBe(1);
    const planted = sandbox('gitattributes-ignored');
    expect(git(planted, 'init', '-q').status).toBe(0);
    writeFileSync(join(planted, '.gitignore'), '*\n!.gitignore\n');
    writeFileSync(join(planted, '.gitattributes'), '* text=auto eol=lf\n');
    expect(git(planted, 'add', '-f', '.gitignore', '.gitattributes').status).toBe(0);
    expect(git(planted, 'check-ignore', '-q', '.gitattributes').status).toBe(1);
    expect(ignored(planted)).toBe(0);
    writeFileSync(join(planted, '.gitignore'), '*\n!.gitignore\n!.gitattributes\n');
    expect(ignored(planted)).toBe(1);
  });

  it('the adoption guide writes the marked LF block down once, every line text=auto, never a forced text', () => {
    const fences = guide().match(/```\n# contexture: begin LF line endings\n[\s\S]*?```/g) ?? [];
    expect(fences).toHaveLength(1);
    expect(fences[0]!.split('\n').slice(1, -1)).toEqual(LF_BLOCK);
  });

  it("the guide's scoped renormalize, written alike in both paragraphs, stages the covered CRLF files alone under core.autocrlf, where an unscoped one restages the project's own", () => {
    const commands = [...guide().matchAll(/`(git ls-files -z -- [^`]*\| git add --renormalize [^`]*)`/g)].map((m) => m[1]!);
    expect(commands).toHaveLength(2);
    expect(new Set(commands).size).toBe(1);
    const sb = sandbox('lf-renormalize');
    const crlf = 'a\r\nb\r\n';
    plant(sb, { 'AGENTS.md': crlf, '.contexture/config': crlf, 'src/main.c': crlf, 'sub/AGENTS.md': crlf });
    for (const args of [['init', '-q'], ['config', 'user.email', 't@t'], ['config', 'user.name', 't'], ['config', 'core.autocrlf', 'false'], ['add', '-A'], ['commit', '-qm', 'before'], ['config', 'core.autocrlf', 'true']]) {
      const r = git(sb, ...args);
      expect(r.status, `git ${args.join(' ')}: ${r.stderr}`).toBe(0);
    }
    writeFileSync(join(sb, '.gitattributes'), `${LF_BLOCK.join('\n')}\n`);
    const staged = (): string[] => git(sb, 'diff', '--cached', '--name-only').stdout.split('\n').filter(Boolean);
    const scoped = spawnSync('sh', ['-c', commands[0]!], { cwd: sb, encoding: 'utf8' });
    expect(scoped.status, scoped.stderr).toBe(0);
    expect(staged()).toEqual(['.contexture/config', 'AGENTS.md']);
    expect(git(sb, 'reset', '-q').status).toBe(0);
    expect(git(sb, 'add', '--renormalize', '.').status).toBe(0);
    expect(staged()).toContain('src/main.c');
  });

  it('every parent workspace whitelist names .gitattributes: the adoption block, the onboarding list, and the git package law', () => {
    const block = guide().match(/```\n\*\n!\.gitignore\n[\s\S]*?```/)?.[0].split('\n') ?? [];
    expect(block).toContain('!.gitattributes');
    expect(topology('parent workspace')).toContain('        !.gitattributes');
    const law = text(join(ROOT, 'extensions/git/.contexture/extensions/modules/git/laws'));
    expect(law.match(/whitelist shared files explicitly \(([^)]*)\)/)?.[1]?.split(', ')).toContain('.gitattributes');
  });
});

describe.concurrent("the corpus root move's adoption steps against the docs install hook", () => {
  const hook = (): string => text(join(ROOT, 'extensions/docs-discipline/rust/crates/docs/src/lifecycle.rs'));
  const paragraph = (lead: string): string => guide().split('\n').find((l) => l.startsWith(lead)) ?? '';

  it("[plugins-r2] the docs-discipline update step quotes only what the guard prints: each quoted phrase is the hook's own text", () => {
    const step = paragraph('4. Update `docs-discipline` (step 8): ');
    expect(step).not.toBe('');
    const phrases = step.split('`').filter((s, i) => i % 2 === 1 && s.includes(' ')).map((s) => s.split(' (')[0]!);
    expect(phrases.length).toBeGreaterThan(0);
    for (const p of phrases) expect(hook(), p).toContain(p);
  });

  it('[plugins-r2] the seed retirement paragraph says the hook it drops returns as the root move guard the plugin ships', () => {
    expect(hook()).toContain('corpus root move guard');
    expect(paragraph('Updating past the retirement of the docs conventions seed')).toContain('root move guard');
  });
});

describe.concurrent('the git package onboarding facts', () => {
  const readme = (): string => text(join(ROOT, 'extensions/git/README.md'));
  const needs = (): string => text(join(ROOT, 'extensions/docs-discipline/README.md'));

  it("[plugins-r6, plugins-o2] the git extension is a stated choice, never a default: its README installs it on the human's go at the act and names its uninstall", () => {
    expect(text(join(ROOT, 'extensions/git/manifest'))).toContain('# part: module modules/git');
    expect(readme()).toContain("on the human's go at the act");
    expect(readme()).toContain('never a default');
    expect(readme()).toContain('ctx extension install git');
    expect(readme()).toContain('ctx extension uninstall git');
  });

  it("[plugins-r6, plugins-o2] the docs dependency is a fact: the docs module's change-aware checks need git the tool, and the git package is independent of that module", () => {
    expect(needs()).toContain("git for the close gate's delta");
    expect(readme()).toContain('change-aware checks need git the tool');
    expect(readme()).toContain('independent of that module');
  });

  it('[plugins-r6, plugins-o2] the onboarding guide asks the git choice with no default and states the docs dependency fact', () => {
    const onboarding = text(join(ROOT, 'base/.contexture/ONBOARDING.md'));
    const adoption = text(join(ROOT, 'docs/adoption.md'));
    expect(onboarding.split('\n').find((l) => /^ {4}git: <.*no default/.test(l))).toBeDefined();
    expect(adoption.split('\n').find((l) => /^git +the git extension: .*no default/.test(l))).toBeDefined();
    expect(onboarding + adoption).toContain('change-aware checks need git');
  });
});

describe('the payload path tables', () => {
  it('the declaration is one string in adoption.md and the-engine.md', () => {
    expect(declaration('docs/the-engine.md')).toBe(declaration('docs/adoption.md'));
  });

  it("the drawer's runtime anchor reads as the runtime placement, never a payload path, and a tracked engine entry stays outside every declared root", () => {
    const declared = roots(SHIPPED);
    const outside = (p: string): boolean =>
      p !== 'base/AGENTS.md' && !BUILD_CONFIGS.includes(p) && !isCargoFile(p) && !declared.some((r) => under(p, r));
    expect(isPlaced(ANCHOR_REL)).toBe(true);
    expect(isPlaced(`${ANCHOR_REL}/nested`)).toBe(false);
    expect(outside(ANCHOR_REL), 'a tracked anchor names one machine binary').toBe(true);
    expect(outside('base/.contexture/ctx'), 'a tracked engine entry is the dev placement, never payload').toBe(true);
    expect(outside('base/.contexture/modules/unit/module')).toBe(false);
  });

  it('the declaration reads the shipped set', () => {
    expect(declaration('docs/adoption.md')).toBe(SHIPPED);
  });

  it("the workspace's own paths are one string in adoption.md and the-engine.md: the live workspace row names the root file, then every path of the workspace-owned row, each folder the compare drops among them", () => {
    const cell = (rel: string, cls: string): string => text(join(ROOT, rel)).split('\n').find((l) => l.startsWith(`| ${cls} | `))?.split(' | ')[1] ?? '';
    const owned = cell('docs/adoption.md', 'workspace-owned');
    for (const f of OWNED_FOLDERS) expect(owned).toContain(`\`.contexture/${f}/\``);
    expect(cell('docs/the-engine.md', 'live workspace')).toBe(`the untracked root: \`AGENTS.md\`, ${owned}`);
  });

  describe.skipIf(!rooted)('against git ls-files base/ (needs git and the repository top at the root)', () => {
    const tracked = rooted ? git(ROOT, 'ls-files', 'base/').stdout.split('\n').filter(Boolean) : [];
    const declared = roots(SHIPPED);

    it('git ls-files base/ returns the tracked set', () => {
      expect(tracked.length).toBeGreaterThan(0);
    });

    // the loader, the native ctx's Rust sources, and their tool configuration are the tracked base/ paths outside the payload roots
    const outside = (p: string): boolean => p !== 'base/AGENTS.md' && !BUILD_CONFIGS.includes(p) && !isCargoFile(p) && !declared.some((r) => under(p, r));

    it('every tracked base/ path sits under a declared root', () => {
      expect(tracked.filter(outside)).toEqual([]);
    });

    it('the instrument flags a path outside the declared roots', () => {
      expect(['base/.contexture/stray', 'base/.contexture/ctx', 'base/Cargo.toml', 'base/clippy.toml', 'base/crates/ctx/src/main.rs', 'base/cratesx'].filter(outside)).toEqual([
        'base/.contexture/stray',
        'base/.contexture/ctx',
        'base/cratesx',
      ]);
    });

    // --no-index reads the ignore rules alone, so the verdict holds for an output not built yet
    const ignoredByRules = (p: string): number | null => git(ROOT, 'check-ignore', '-q', '--no-index', p).status;

    it("git ignores the native build's output (cargo run inside base/ included) and each placed binary, and never a tracked Rust source", () => {
      for (const p of ['target/release/ctx', 'base/target/release/ctx', ...PLACED]) expect(ignoredByRules(p), p).toBe(0);
      const sources = tracked.filter(isCargoFile);
      expect(sources).toEqual(expect.arrayContaining(['base/Cargo.toml', 'base/Cargo.lock', 'base/crates/ctx/src/main.rs']));
      for (const p of sources) expect(ignoredByRules(p), p).toBe(1);
    });

    // a root the build places (the engine .contexture/ctx, the native binary) carries no tracked
    // file: the placed binary check above holds it
    it.each(declared.filter((r) => !isPlaced(r)))('the payload root %s carries tracked files', (root) => {
      expect(tracked.some((p) => p.startsWith(root))).toBe(true);
    });

    it('[modules-r1] the payload modules are exactly lane, rhythm, store, and unit; the run module is the binary\'s filters and the storage core is not a module', () => {
      const modules = new Set<string>();
      for (const p of tracked) {
        const parts = p.split('/');
        if (parts[1] === '.contexture' && parts[2] === 'modules' && parts.length > 4) modules.add(parts[3]);
        if (parts[1] === '.contexture' && parts[2] === 'extensions' && parts[3] === 'modules' && parts.length > 5) modules.add(parts[4]);
      }
      expect([...modules].sort()).toEqual(['lane', 'rhythm', 'store', 'unit']);
    });
  });
});
