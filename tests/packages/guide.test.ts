import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { stage } from '../support/stage';
import { treeState } from '../support/tree';
import { CTX } from '../support/ctx';

const TOPICS = ['blocks', 'patterns', 'formats', 'example', 'names', 'docs'] as const;

const guide = (sb: string, ...args: string[]) => exec(CTX, ['extension', 'guide', ...args], { cwd: sb });

describe.concurrent('ctx extension guide: the built-in authoring text in layers', () => {
  it('[the-engine-r22] no topic prints the stance and the topic list, and every topic prints its own layer, read only', async () => {
    const sb = stage('posix', 'guide-layers');
    const before = treeState(sb);
    for (const args of [[], ['blocks'], ['patterns'], ['formats'], ['example'], ['names'], ['docs']]) {
      const r = await guide(sb, ...args);
      expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
      expect(r.stdout.length).toBeGreaterThan(200);
    }
    const stance = await guide(sb);
    expect(stance.stdout).toContain("ctx extension guide: the agent's stance");
    expect(stance.stdout).toContain('topics:');
    for (const topic of TOPICS) expect(stance.stdout).toContain(`  ${topic}  `);
    expect(stance.stdout).toContain('read one: ctx extension guide <topic>');
    expect((await guide(sb, 'blocks')).stdout).toContain('Containers and records');
    expect((await guide(sb, 'patterns')).stdout).toContain('The shared notebook');
    expect((await guide(sb, 'patterns')).stdout).toContain('carries its source as a ref');
    expect((await guide(sb, 'formats')).stdout).toContain('The extension manifest');
    expect((await guide(sb, 'example')).stdout).toContain('ctx extension guide: the Go bookmarks example');
    expect((await guide(sb, 'names')).stdout).toContain('<extension>-<module>');
    expect((await guide(sb, 'names')).stdout).toContain('memo-bookmarks');
    expect((await guide(sb, 'names')).stdout).not.toContain('bookmarks-bookmarks');
    expect((await guide(sb, 'names')).stdout).toContain("A module's own law lives beside its module");
    expect((await guide(sb, 'names')).stdout).toContain('notes. and con pass the module name rule and can fail on Windows');
    expect((await guide(sb, 'blocks')).stdout).toContain(
      "upgrade runs in ctx migrate when the module's data-format rises",
    );
    expect((await guide(sb, 'docs')).stdout).toContain('docs/modules.md');
    expect(treeState(sb)).toBe(before);
  });

  it('[the-engine-r22] prints formats shaped as the compose and rhythm grammars read them', async () => {
    const sb = stage('posix', 'guide-formats-shape');
    const formats = (await guide(sb, 'formats')).stdout;
    expect(formats).toContain('  @append @laws\n    bookmarks-one-home:');
    expect(formats).toContain('  @rhythm bookmarks-flow\n    use when: a link is saved or reviewed');
    expect(formats).toContain('    activation: propose');
    expect(formats).toContain('# part: rhythms rhythms');
    expect(formats).toContain('usage: ctx bookmarks add bulk <file>');
    expect(formats).toContain('# part: driver storage/drivers/<name>');
    expect(formats).toContain('# hook: upgrade scripts/upgrade');
    expect(formats).toContain('ctx migrate compares the manifest');
    expect(formats).toContain('the next ctx migrate runs the hook again');
    expect(formats).toContain('writes only inside its scratch');
  });

  it('[the-engine-r22] an unknown topic and a second argument refuse rc 1, and the help prints the usage', async () => {
    const sb = stage('posix', 'guide-refuse');
    const before = treeState(sb);
    const unknown = await guide(sb, 'nosuch');
    expect([unknown.code, unknown.stdout]).toEqual([1, '']);
    expect(unknown.stderr).toContain("extension guide: unknown topic 'nosuch' (blocks, patterns, formats, example, names, or docs)");
    expect(unknown.stderr).toContain('usage: ctx extension guide [<topic>]');
    const extra = await guide(sb, 'blocks', 'names');
    expect([extra.code, extra.stdout]).toEqual([1, '']);
    expect(extra.stderr).toContain('usage: ctx extension guide [<topic>]');
    for (const flag of ['--help', '-h']) {
      const r = await guide(sb, flag);
      expect([r.code, r.stderr]).toEqual([0, '']);
      expect(r.stdout).toContain('usage: ctx extension guide [<topic>]');
    }
    expect(treeState(sb)).toBe(before);
  });
});
