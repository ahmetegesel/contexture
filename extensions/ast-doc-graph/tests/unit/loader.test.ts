import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { sandbox } from '@support/sandbox';
import { docs, edgesOf, hasSymbol, index, readStore, rules, touch, writeConfiguration, writeFiles } from '../support/graph';

const docFor = (slug: string, sources: string[], evidence = 'workHere', id = '') =>
  [
    `@doc structural ${slug}`,
    '  repo: workspace',
    `  description: "${slug} probe"`,
    `  sources: [${sources.join(', ')}]`,
    id ? `  id: ${id}` : '',
    '@contract',
    `  - rule: "${slug} holds"`,
    `    evidence: "${evidence}"`,
    '',
  ]
    .filter((line) => line !== '')
    .join('\n');

const fn = (name: string) => `export function ${name}(): number {\n  return 1;\n}\n`;

function repoWith(label: string, files: Record<string, string>): string {
  const repo = sandbox(label);
  writeConfiguration(repo);
  return writeFiles(repo, files);
}

describe('the glob and doc id rules through the binary', { concurrent: true }, () => {
  it.each<[string, string[], boolean]>([
    ['src/order/validate.ts', ['src/order/**'], true],
    ['src/order/deep/validate.ts', ['src/**/validate.ts'], true],
    ['src/order/validate.ts', ['src/*.ts'], false],
    ['./src/a.ts', ['src/a.ts'], true],
    ['src/cart/a.ts', ['src/cart/'], true],
    ['src/cart/a.ts', ['src/order/**'], false],
  ])('[ast-doc-graph-r9] a doc source %j covers %s: %s', async (file, sources, want) => {
    const repo = repoWith('loader-glob', {
      [file]: fn('workHere'),
      'docs/workspace/globs.md': docFor('globs', sources),
    });
    const r = await index(repo, ['--clean']);
    expect(r.code, r.stderr).toBe(0);
    const covers = edgesOf(readStore(repo), 'COVERS').map((e) => e.target);
    const covered = covers.includes(`sym:${file.replace(/^\.\//, '')}:workHere`);
    expect(covered, covers.join(' ')).toBe(want);
  });

  it('[ast-doc-graph-r6] a doc file gives its unit the repo and slug ids the file path names', async () => {
    const repo = repoWith('loader-ids', {
      'src/order/validate.ts': fn('workHere'),
      'docs/demo-orders/order-flow.md': docFor('order-flow', ['src/order/**']),
    });
    expect((await index(repo, ['--clean'])).code).toBe(0);
    const unit = docs(readStore(repo))[0];
    expect([unit.id, unit.repo, unit.file]).toEqual(['doc:demo-orders:order-flow', 'workspace', 'docs/demo-orders/order-flow.md']);
  });

  it('[ast-doc-graph-r6] a doc whose header id differs from its file name keeps the header id with its file', async () => {
    const repo = repoWith('loader-header', {
      'src/order/validate.ts': fn('workHere'),
      'docs/guide.md': docFor('user-guide', ['src/order/**']),
    });
    expect((await index(repo, ['--clean'])).code).toBe(0);
    const unit = docs(readStore(repo))[0];
    expect([unit.id, unit.file]).toEqual(['doc:workspace:user-guide', 'docs/guide.md']);
  });

  it('[ast-doc-graph-r1] a bare delta adds an unindexed file inside a covered folder and removes a gone one', async () => {
    const repo = repoWith('loader-reconcile', {
      'src/a.ts': fn('keepWork'),
      'src/gone.ts': fn('goneWork'),
      'docs/workspace/one.md': docFor('one', ['src/**']),
    });
    expect((await index(repo, ['--clean'])).code).toBe(0);
    rmSync(join(repo, 'src/gone.ts'));
    writeFiles(repo, { 'src/new/b.ts': fn('newWork') });
    touch(repo, 'src/a.ts', '\n');
    const r = await index(repo, ['--delta']);
    expect(r.code, r.stderr).toBe(0);
    expect(hasSymbol(repo, 'newWork')).toBe(true);
    expect(hasSymbol(repo, 'goneWork')).toBe(false);
    expect(hasSymbol(repo, 'keepWork')).toBe(true);
  });

  it('[ast-doc-graph-r1] a unit two files hold stays while one of them remains', async () => {
    const repo = repoWith('loader-shared', {
      'src/a.ts': fn('workHere'),
      'docs/one.md': docFor('shared', ['src/**']),
      'docs/two.md': docFor('shared', ['src/**']),
    });
    expect((await index(repo, ['--clean'])).code).toBe(0);
    expect(docs(readStore(repo)).length).toBe(1);
    rmSync(join(repo, 'docs/two.md'));
    expect((await index(repo, ['--delta'])).code).toBe(0);
    expect(docs(readStore(repo)).map((d) => d.id)).toEqual(['doc:workspace:shared']);
    rmSync(join(repo, 'docs/one.md'));
    expect((await index(repo, ['--delta'])).code).toBe(0);
    expect(docs(readStore(repo))).toEqual([]);
  });

  it('[ast-doc-graph-r9] a bare evidence name is disambiguated by the doc sources, while a qualified name links its own symbol', async () => {
    const repo = repoWith('loader-evidence', {
      'src/cart/store.ts': 'export class CartStore {\n  save(): void {}\n}\n',
      'src/order/store.ts': 'export class OrderStore {\n  save(): void {}\n}\n',
      'docs/workspace/cart.md': docFor('cart', ['src/cart/**'], 'save'),
    });
    expect((await index(repo, ['--clean'])).code).toBe(0);
    const store = readStore(repo);
    const governed = edgesOf(store, 'GOVERNS').map((e) => e.target);
    expect(governed).toEqual(['sym:src/cart/store.ts:CartStore.save']);
    expect(rules(store).length).toBe(1);
  });
});
