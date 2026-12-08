import { cpSync, mkdirSync, symlinkSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '@support/exec';
import { sandbox } from '@support/sandbox';
import { docsRepo, miniRepo, readStore, rules, stageModule, symbolsOf } from '../support/graph';

const EXE = process.platform === 'win32' ? '.exe' : '';

const placements: [string, (sb: string) => string][] = [
  ['through a symbolic link', (sb) => {
    stageModule(join(sb, 'target'));
    symlinkSync(join(sb, 'target', '.contexture/extensions/modules/ast-doc-graph'), join(sb, 'ast-doc-graph'));
    return join(sb, 'ast-doc-graph');
  }],
  ['under a folder whose name holds a space', (sb) => {
    mkdirSync(join(sb, 'a folder'));
    const module = stageModule(join(sb, 'a folder'));
    return module;
  }],
  ['under a non-ASCII folder', (sb) => {
    mkdirSync(join(sb, 'çalışma'));
    const module = stageModule(join(sb, 'çalışma'));
    return module;
  }],
];

const runPlaced = (module: string, repo: string, ...args: string[]) =>
  exec(join(module, 'bin', `ast-doc-graph${EXE}`), ['index', '--repo-root', repo, ...args], { cwd: repo });

describe('the module runs wherever it sits', { concurrent: true }, () => {
  it.each(placements)('[ast-doc-graph-r13] a module reached %s indexes a docs-only repository', async (_where, place) => {
    const module = place(sandbox('guard-module'));
    const repo = docsRepo('guard-docs');
    const r = await runPlaced(module, repo, '--clean');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('DOCS: 1');
    expect(rules(readStore(repo)).length).toBe(2);
  });

  it.each(placements)('[ast-doc-graph-r13] a module reached %s indexes the mini repository symbols', async (_where, place) => {
    const module = place(sandbox('guard-mini'));
    const repo = miniRepo('guard-mini-repo');
    const r = await runPlaced(module, repo, '--clean');
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('SYMBOLS: ');
    expect(symbolsOf(readStore(repo), 'validateCart').length).toBe(1);
  });
});
