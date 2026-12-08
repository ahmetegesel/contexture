import { existsSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { FALLBACK_ROOT, RECORD_ROOT } from '../support/drawer';
import { exec } from '../support/exec';
import { fileKey } from '../support/keys';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';
import { text, walk } from './walk';

const AWKREPL = join(ROOT, 'tests/governance/awkrepl.awk');
const AWKSPLIT = join(ROOT, 'tests/governance/awksplit.awk');
const IDEAS = join(ROOT, '.contexture/modules/ideas');
const PROSE = /\.(ts|js|json|md|py|sql)$/;
const escaped = (s: string): string => s.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
const SKIPPED = new RegExp(`/(node_modules|fixtures)(/|$)|/(\\.contexture/tmp|${escaped(RECORD_ROOT)}|${escaped(FALLBACK_ROOT)})(/|$)`);

function censusFiles(root = ROOT): string[] {
  const plugins = readdirSync(join(root, 'extensions')).sort();
  const roots = [
    join(root, 'base/.contexture'),
    join(root, '.contexture/modules/ideas'),
    ...plugins.flatMap((p) => [join(root, 'extensions', p, '.contexture'), join(root, 'extensions', p, 'hooks')]),
    join(root, 'tests'),
  ];
  const skip = (p: string) => SKIPPED.test(`/${fileKey(relative(root, p))}`) || PROSE.test(p);
  const installer = join(root, 'install.sh');
  return [...roots.flatMap((r) => walk(r, skip)), ...(existsSync(installer) ? [installer] : [])];
}

const census = (files: readonly string[]) => exec('awk', ['-f', AWKREPL, ...files], { cwd: sandbox('awk-census'), input: '' });
const splitCensus = (files: readonly string[]) => exec('awk', ['-f', AWKSPLIT, ...files], { cwd: sandbox('split-census'), input: '' });

// the line numbers an awk census names: the path before the number may hold a drive colon on
// Windows, so read the number by its own `:<n>: ` shape, never by splitting at the first colon
const found = (out: string): string[] =>
  out
    .split('\n')
    .filter((l) => /:\d+: /.test(l))
    .map((l) => /:(\d+): /.exec(l)![1]!);

describe.concurrent('the awk replacement census: no sub or gsub replacement carries a backslash before another character', () => {
  it('[modules-r8] the shipped awk and sh files, the plugin module copies, and the suites read clean', async () => {
    const files = censusFiles();
    const withSub = files.filter((f) => text(f).includes('sub('));
    expect(files.length).toBeGreaterThan(97);
    // the floor drops with the machine installer's tag parsing (it reads the release's sums
    // directly and keeps no substitution-heavy resolver) and the docs module's eight awk engines
    // and shell helper, and the fixture driver\x27s library, retired with the binary; the real awk\n    // and sh set stands at 4
    expect(withSub.length).toBeGreaterThanOrEqual(4);
    const r = await census(withSub);
    expect(r.code).toBe(0);
    expect(r.stdout).toBe('');
  });

  it('[modules-r8] the exclusions match paths inside the repository, so a repository under a .contexture/tmp folder still reads its files', () => {
    const root = sandbox('census-root');
    const kept = ['base/.contexture/modules/m/scripts/v.sh', 'extensions/p/.contexture/x.awk', 'tests/lib.sh'];
    const skipped = ['base/.contexture/tmp/t.awk', join('base', RECORD_ROOT, 'u/s.sh'), join('base', FALLBACK_ROOT, 'u/s.sh'), 'tests/fixtures/f.awk', 'tests/node_modules/n.sh', 'tests/notes.md'];
    for (const f of [...kept, ...skipped]) put(join(root, f), 'x\n');
    expect(fileKey(root)).toContain('/.contexture/tmp/');
    expect(censusFiles(root).map((f) => fileKey(relative(root, f)))).toEqual(kept);
  });

  it('[modules-r8] an unportable replacement planted in an extension file reads red through the extensions/ walk', async () => {
    const root = sandbox('awk-extension-plant');
    const rel = 'extensions/probe/.contexture/extensions/modules/probe/scripts/v.sh';
    const line = String.raw`  gsub(/"/, "\\\"", s)`;
    put(join(root, rel), `#!/bin/sh\n${line}\n`);
    const files = censusFiles(root);
    expect(files.map((f) => fileKey(relative(root, f)))).toContain(rel);
    const r = await census(files.filter((f) => text(f).includes('sub(')));
    expect(found(r.stdout)).toEqual(['2']);
  });

  it('[modules-r8] the census reads the three planted unportable forms and none of the four portable ones', async () => {
    const plant = put(
      join(sandbox('awk-plant'), 'plant.awk'),
      [
        String.raw`  gsub(/"/, "\\\"", s)`,
        String.raw`  gsub(/\t/, "\\t", s); x = 1`,
        String.raw`  sub(/a/, "\\n")`,
        String.raw`  gsub(/\\/, "\\\\", s)`,
        String.raw`  gsub(/b/, "\\&", s)`,
        String.raw`  gsub(/c/, "\034", s)`,
        String.raw`  gsub(/\./, "[.]", s)`,
        '',
      ].join('\n'),
    );
    const r = await census([plant]);
    expect(found(r.stdout)).toEqual(['1', '2', '3']);
  });
});

describe.concurrent('the awk split census: no split separator is a one character string other than a single space or a newline', () => {
  it('[modules-r8] the shipped awk and sh files, the plugin module copies, the ideas module, and the suites read clean', async () => {
    const files = censusFiles();
    const withSplit = files.filter((f) => text(f).includes('split('));
    expect(files.length).toBeGreaterThan(97);
    // the floor follows the seven record awk files, the three verb scripts, the three run
    // filters, and the docs module's eight awk engines and its shell helper, all deleted with
    // their native replacements; the real awk and sh set stands at 5
    expect(withSplit.length).toBeGreaterThanOrEqual(4);
    const r = await splitCensus(withSplit);
    expect(r.code).toBe(0);
    expect(r.stdout).toBe('');
  });

  it.skipIf(!existsSync(IDEAS))('[modules-r8] the scanned set holds the ideas module, so a widening that walks nothing reads red', () => {
    expect(censusFiles()).toContain(join(IDEAS, 'data'));
  });

  it('[modules-r8] the census reads the ten planted one character separators and none of the nine portable ones', async () => {
    const plant = put(
      join(sandbox('split-plant'), 'plant.awk'),
      [
        String.raw`  n = split(substr(s, 2, 3), a, "/")`,
        String.raw`  n = split(s, a, "\t")`,
        String.raw`  n = split(s, a, ".")`,
        String.raw`  n = split(s, a, ","); x = 1`,
        String.raw`  n = split(s, a, "-")`,
        String.raw`  n = split(s, a, "|")`,
        String.raw`  n = split(s, a, "\\")`,
        String.raw`  n = split(s, a, "\"")`,
        String.raw`  n = split(s, a, "'\''")`,
        String.raw`  n = split(s, a, "\057")`,
        String.raw`  n = split(s, a, " ")`,
        String.raw`  n = split(s, a, "\n")`,
        String.raw`  n = split(s, a, "\012")`,
        String.raw`  n = split(s, a, /\//)`,
        String.raw`  split("", a)`,
        String.raw`  n = split(s, a)`,
        String.raw`  n = split(s, a, sep)`,
        String.raw`  n = split(s, a, "::")`,
        String.raw`  n = split(s, a, "[" SQ "]")`,
        '',
      ].join('\n'),
    );
    const r = await splitCensus([plant]);
    expect(found(r.stdout)).toEqual(['1', '2', '3', '4', '5', '6', '7', '8', '9', '10']);
  });
});
