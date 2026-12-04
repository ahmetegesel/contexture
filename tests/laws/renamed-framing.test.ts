import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { blockClauses, compose, count, layer, moduleBlock } from '../support/laws';
import { addModule, newPkg, installPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { CTX } from '../support/ctx';

const sandbox = () => stage('posix', 'laws-renamed');

function renamedModule(pkg: string, module: string): void {
  addModule(pkg, module);
  put(
    join(pkg, '.contexture/extensions/modules', module, 'laws'),
    `@append @laws\n  ${module}-law: a renamed fixture law\n@append @subagents\n  ${module}-calls: a renamed fixture clause\n`,
  );
}

describe.concurrent('the composed framing of a renamed module', () => {
  it('[modules-r15, modules-r19] frames every clause of an automatically renamed module in each block and its @module header with both names', async () => {
    const sb = sandbox();
    put(join(sb, '.contexture/modules/docs/module'), '# summary: the workspace docs fixture\n');
    put(join(sb, '.contexture/modules/docs/laws'), '@append @laws\n  workspace-docs: a workspace law\n');
    const p = newPkg(sb, 'pkgdocs');
    renamedModule(p, 'docs');
    const r = await installPkg(sb, p);
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    const g = layer(sb);
    expect(moduleBlock(g, 'docs')).not.toContain('(module docs, originally');
    expect(count(g, /^ {2}workspace-docs: a workspace law$/)).toBe(1);
    expect(moduleBlock(g, 'pkgdocs-docs')).toMatch(/^ {2}\(module pkgdocs-docs, originally docs\)$/m);
    expect(moduleBlock(g, 'pkgdocs-docs')).toMatch(/^ {2}help: ctx pkgdocs-docs help$/m);
    expect(blockClauses(g, 'laws')).toContain('docs-law');
    expect(count(g, /^ {2}docs-law: a renamed fixture law \(module pkgdocs-docs, originally docs\)$/)).toBe(1);
    expect(count(g, /^ {2}docs-calls: a renamed fixture clause \(module pkgdocs-docs, originally docs\)$/)).toBe(1);
    expect(layer(sb)).not.toContain('sweep-consent: (module');
    const check = await compose(sb, '--check');
    expect([check.code, check.stderr]).toEqual([0, '']);
  });

  it('[modules-r15, modules-r19] frames an --as alias the same way, in every block its clauses reach', async () => {
    const sb = sandbox();
    const p = newPkg(sb, 'pkgnotes');
    renamedModule(p, 'notes');
    writeManifest(p);
    const r = await exec(CTX, ['extension', 'install', p, '--as=notes=notebook'], { cwd: sb });
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    const g = layer(sb);
    expect(moduleBlock(g, 'notebook')).toMatch(/^ {2}\(module notebook, originally notes\)$/m);
    expect(count(g, /^ {2}notes-law: a renamed fixture law \(module notebook, originally notes\)$/)).toBe(1);
    expect(count(g, /^ {2}notes-calls: a renamed fixture clause \(module notebook, originally notes\)$/)).toBe(1);
    expect(g).not.toContain('(module notebook, originally notes) (module');
    expect(readFileSync(join(sb, 'AGENTS.generated.md'), 'utf8')).toBe(g);
  });
});
