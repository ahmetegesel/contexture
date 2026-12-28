import { spawnSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { seed } from '@support/snapshot';
import { CTX } from '@support/ctx';
import { addModule, docs } from '../support/corpus';

const BIN_SUFFIX = process.platform === 'win32' ? '.exe' : '';

const DOCS: Record<string, string> = {
  'm1/dupblock': '@doc capability dupblock\n  repo: m1\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n\n@see_also\n  - ref: one\n    why: "one"\n\n@see_also\n  - ref: two\n    why: "two"\n',
  'm2/dupkey': '@doc capability dupkey\n  repo: m2\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature: internal\n    why: "one"\n  - target: core\n    nature: internal\n    why: "two"\n',
  'm3/missing': '@doc capability missing\n  repo: m3\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature: internal\n',
  'm4/outside': '@doc capability outside\n  repo: m4\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n\n@pitfalls\n  - id: outside-p1\n    summary: "s"\n    class: bug\n    severity: urgent\n    trigger: "t"\n    consequence: "c"\n    evidence: "sym"\n',
  'm5/shape': '@doc capability shape\n  repo: m5\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature ::\n      internal\n    why: "ok"\n',
  'm6/headerrepo': '@doc capability headerrepo\n  repo: other\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n',
  'm7/unknownfield': '@doc capability unknownfield\n  repo: m7\n  description: "A doc"\n  sources: [src/**]\n  keywords: [demo]\n  bogus: "kept"\n\n@dependencies\n  - target: core\n    nature: internal\n    why: "ok"\n    flavor: "extra"\n',
  'm8/notes': 'not a doc\n',
};

const envOf = (sb: string): NodeJS.ProcessEnv => ({
  ...process.env,
  CTX_ROOT: sb,
  CTX_MODULE: 'docs',
  CTX_MODULE_DIR: join(sb, '.contexture/extensions/modules/docs'),
  CTX_BIN: CTX,
  LC_ALL: 'C',
  GIT_CEILING_DIRECTORIES: dirname(sb),
});

async function oldCopy(): Promise<string> {
  return seed(async (sb) => {
    addModule(sb);
    for (const [key, text] of Object.entries(DOCS)) {
      const [repo, slug] = key.split('/');
      mkdirSync(join(sb, '.contexture/docs', repo), { recursive: true });
      writeFileSync(join(sb, '.contexture/docs', repo, `${slug}.md`), text);
    }
  }, 'posix', 'migration-failover-old');
}

async function migrationCopy(): Promise<string> {
  return seed(async (sb) => {
    addModule(sb);
    for (const [key, text] of Object.entries(DOCS)) {
      const [repo, slug] = key.split('/');
      mkdirSync(join(sb, '.contexture/docs', repo), { recursive: true });
      writeFileSync(join(sb, '.contexture/docs', repo, `${slug}.md`), text);
    }
    const bin = join(sb, '.contexture/extensions/modules/docs/bin', `docs${BIN_SUFFIX}`);
    const upgrade = spawnSync(bin, ['lifecycle', 'upgrade'], {
      cwd: sb,
      env: envOf(sb),
      encoding: 'utf8',
    });
    if (upgrade.status !== 0) throw new Error(`upgrade rc ${upgrade.status}: ${upgrade.stderr}`);
    expect(upgrade.stderr).toContain('duplicate block name');
    expect(upgrade.stderr).toContain('required field');
    for (const key of Object.keys(DOCS)) {
      if (key === 'm8/notes') continue;
      const [repo, slug] = key.split('/');
      rmSync(join(sb, '.contexture/docs', repo, `${slug}.md`), { force: true });
    }
    const lines = upgrade.stdout.split('\n');
    for (let i = 0; i < lines.length; ) {
      if (lines[i] !== 'item=record') {
        i += 1;
        continue;
      }
      i += 1;
      let address = '';
      while (i < lines.length && /^(container|address|if-version|how|why|part|unit|scope|reason)=/.test(lines[i] ?? '')) {
        const header = lines[i] ?? '';
        if (header.startsWith('address=')) address = header.slice('address='.length);
        i += 1;
      }
      const content: string[] = [];
      while (i < lines.length && lines[i] !== 'item=record') {
        content.push(lines[i] ?? '');
        i += 1;
      }
      const file = join(sb, '.contexture/docs', `${address}.md`);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, `${content.join('\n').replace(/\n*$/, '\n')}_change: "not_said"\n_version: "1"\n`);
    }
  }, 'posix', 'migration-failover');
}

const readDoc = async (sb: string, repo: string, slug: string): Promise<string> => {
  const r = await docs(sb, ['read', repo, slug]);
  expect(r.code, r.stderr).toBe(0);
  return r.stdout;
};

describe('ruling one: a doc that does not fit lands as it stands, the audit names it, and docs commands put it right', { concurrent: false }, () => {
  it('converts, lands, audits, and fixes every kind', async () => {
    const sb = await migrationCopy();
    const expectedIssues = [
      "docs#m1/dupblock: duplicate block name '@see_also' merged: one block holds both blocks' entries; fix: ctx docs remove m1 dupblock --reason=\"fix duplicate block @see_also\" && ctx docs write m1 dupblock < <doc>",
      'docs#m2/dupkey/dependencies/core: duplicate key \'core\' in container \'dependencies\' appears twice; fix: ctx docs write m2 dupkey --replace --reason="fix duplicate key core" < <doc>',
      "docs#m3/missing/dependencies/core: required field 'why' is missing in container 'dependencies'; fix: ctx docs entry m3 missing dependencies core --why=restored",
      "docs#m4/outside/pitfalls/outside-p1: field 'severity' value 'urgent' is outside one-of low|medium|high|critical; fix: ctx docs pitfall m4 outside outside-p1 --severity=low",
      "docs#m5/shape/dependencies/core: field 'nature' is stored as a block, declared line; fix: ctx docs entry m5 shape dependencies core --nature=internal",
      "docs#m6/headerrepo: the header names repo 'other', the address names 'm6'; kept the address; fix: ctx docs remove m6 headerrepo --reason=\"fix header repo\" && ctx docs write m6 headerrepo < <doc>",
      "docs#m7/unknownfield: field 'bogus' is not in the grammar; kept as original text; fix: ctx docs remove m7 unknownfield --reason=\"drop the unknown field bogus\" && ctx docs write m7 unknownfield < <doc>",
      "docs#m7/unknownfield/dependencies/core: field 'flavor' is not in the grammar; kept as original text; fix: ctx docs remove m7 unknownfield --reason=\"drop the unknown field flavor\" && ctx docs write m7 unknownfield < <doc>",
      'docs#m8/notes: file under the corpus root is not a doc; left in place',
    ];
    const before = await docs(sb, ['audit']);
    expect(before.code).toBe(1);
    for (const issue of expectedIssues) expect(before.stderr).toContain(issue);
    expect(before.stderr).not.toContain('edit the old doc');

    const dupBlock = await readDoc(sb, 'm1', 'dupblock');
    expect(dupBlock.match(/@see_also/g)?.length).toBe(1);
    expect(dupBlock).toContain('ref: two');
    expect(dupBlock).toContain('ref: one');
    const dupKey = await readDoc(sb, 'm2', 'dupkey');
    expect(dupKey.match(/target: core/g)?.length).toBe(2);
    expect(await readDoc(sb, 'm3', 'missing')).not.toContain('why:');
    expect(await readDoc(sb, 'm4', 'outside')).toContain('severity: urgent');
    expect(await readDoc(sb, 'm5', 'shape')).toContain('nature ::');
    const headerRepo = await readDoc(sb, 'm6', 'headerrepo');
    expect(headerRepo).toContain('repo: m6');
    expect(headerRepo).not.toContain('repo: other');
    const unknown = await readDoc(sb, 'm7', 'unknownfield');
    expect(unknown).not.toContain('bogus');
    expect(unknown).not.toContain('flavor');

    const fixes: Array<[string, string[], string?]> = [
      ['dupblock', ['write', 'm1', 'dupblock'], 'fix duplicate block @see_also'],
      ['missing', ['entry', 'm3', 'missing', 'dependencies', 'core', '--why=restored']],
      ['outside', ['pitfall', 'm4', 'outside', 'outside-p1', '--severity=low']],
      ['shape', ['entry', 'm5', 'shape', 'dependencies', 'core', '--nature=internal']],
      ['headerrepo', ['write', 'm6', 'headerrepo'], 'fix header repo'],
      ['unknownfield', ['write', 'm7', 'unknownfield'], 'drop the unknown field bogus'],
    ];
    const dupText = await readDoc(sb, 'm2', 'dupkey');
    const fixedDup = dupText
      .replace('\n  - target: core\n    nature: internal\n    why: "two"\n', '\n');
    const removeDup = await docs(sb, ['write', 'm2', 'dupkey', '--replace', '--reason=fix duplicate key core'], { input: fixedDup });
    expect([removeDup.code, removeDup.stderr]).toEqual([0, '']);
    expect((await readDoc(sb, 'm2', 'dupkey')).match(/target: core/g)?.length).toBe(1);
    for (const [slug, args, removeReason] of fixes) {
      const repo = args[1];
      let input = '';
      if (args[0] === 'write') input = await readDoc(sb, repo, slug);
      if (removeReason !== undefined) {
        const removed = await docs(sb, ['remove', repo, slug, `--reason=${removeReason}`]);
        expect([removed.code, removed.stderr], `remove ${slug}`).toEqual([0, '']);
      }
      const r = await docs(sb, args, { input });
      expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
    }
    const after = await docs(sb, ['audit']);
    expect(after.code).toBe(1);
    for (const issue of expectedIssues.slice(0, 8)) expect(after.stderr).not.toContain(issue);
    expect(after.stderr).toContain('docs#m8/notes: file under the corpus root is not a doc; left in place');
    expect(after.stderr).toContain('docs-audit: FAILED with 1 error(s)');
    expect(await readDoc(sb, 'm4', 'outside')).toContain('severity: low');
    expect(await readDoc(sb, 'm3', 'missing')).toContain('why: "restored"');
    expect((await readDoc(sb, 'm5', 'shape')).match(/nature ::/g)).toBeNull();
  });

  it('dry-runs the docs upgrade preview with the issues named and writes nothing', async () => {
    const sb = await oldCopy();
    const bin = join(sb, '.contexture/extensions/modules/docs/bin', `docs${BIN_SUFFIX}`);
    const preview = spawnSync(bin, ['lifecycle', 'upgrade'], {
      cwd: sb,
      env: { ...envOf(sb), CTX_MIGRATE_DRY_RUN: '1' },
      encoding: 'utf8',
    });
    expect(preview.status).toBe(0);
    expect(preview.stdout).toBe('');
    expect(preview.stderr).toContain("duplicate block name '@see_also' merged");
    expect(preview.stderr).toContain('ctx docs pitfall m4 outside outside-p1 --severity=low');
    expect(preview.stderr).toContain('docs#m8/notes: file under the corpus root is not a doc; left in place');
    expect(preview.stderr).toContain('docs upgrade: conversion counts:');
    expect(preview.stderr).toContain('drops: comments');
    expect(preview.stderr).toContain('renames:');
    expect(preview.stderr).toContain('docs#m2/dupkey/dependencies/core -> m2/dupkey/dependencies/core-2');
    expect(preview.stderr).toContain('untouched non-doc files:');
    expect(preview.stderr).toContain('      m8/notes');
    expect(preview.stderr).not.toContain('edit the old doc');
    const read = spawnSync(CTX, ['docs', 'read', 'm1', 'dupblock'], { cwd: sb, env: envOf(sb), encoding: 'utf8' });
    expect(read.status).toBe(1);
  });

  it('names a nested non-doc file under the corpus root in the dry run preview and the audit', async () => {
    const sb = await seed(async (dir) => {
      addModule(dir);
      mkdirSync(join(dir, '.contexture/docs/zz/sub'), { recursive: true });
      writeFileSync(join(dir, '.contexture/docs/zz/sub/notes.md'), 'not a doc\n');
    }, 'posix', 'migration-nested-nondoc');
    const bin = join(sb, '.contexture/extensions/modules/docs/bin', `docs${BIN_SUFFIX}`);
    const preview = spawnSync(bin, ['lifecycle', 'upgrade'], {
      cwd: sb,
      env: { ...envOf(sb), CTX_MIGRATE_DRY_RUN: '1' },
      encoding: 'utf8',
    });
    expect(preview.status).toBe(0);
    expect(preview.stderr).toContain('docs#zz/sub/notes: file under the corpus root is not a doc; left in place');
    const audit = await docs(sb, ['audit']);
    expect(audit.code).toBe(1);
    expect(audit.stderr).toContain('docs#zz/sub/notes: file under the corpus root is not a doc; left in place');
    expect(audit.stderr).toContain('docs-audit: FAILED with 1 error(s)');
  });
});
