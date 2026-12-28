import { describe, expect, it } from 'vitest';
import { stage } from '../support/stage';
import { unit } from '../support/unit';
import { plantUnitDeclarations } from './records-inputs';

const fresh = (label: string): string => {
  const sb = stage('posix', `search-refers-scope-${label}`);
  plantUnitDeclarations(sb);
  return sb;
};

const ok = async (sb: string, ...args: string[]): Promise<string> => {
  const r = await unit(sb, ...args);
  expect([r.code, r.stderr], args.join(' ')).toEqual([0, '']);
  return r.stdout;
};

const seedSearch = async (sb: string): Promise<void> => {
  await ok(sb, 'begin', 'a-open', '--objective=An active unit');
  await ok(sb, 'note', 'add', 'a-open', '--what=zscope marker in the open unit');
  await ok(sb, 'begin', 'c-shut', '--objective=A closed unit');
  await ok(sb, 'note', 'add', 'c-shut', '--what=zscope marker in the closed unit');
  await ok(sb, 'close', 'c-shut', '--outcome=Closed for the scope case');
};

describe.concurrent('ctx unit search and refers read only the units in scope', () => {
  it('search active finds the active unit and leaves the closed unit out', async () => {
    const sb = fresh('active');
    await seedSearch(sb);
    const out = await ok(sb, 'search', 'zscope');
    expect(out).toBe(
      "search a-open for 'zscope':\n  unit#a-open/note/n1 [in front]: zscope marker in the open unit\n",
    );
    expect(out).not.toContain('c-shut');
  });

  it('search --unit answers the named closed unit alone', async () => {
    const sb = fresh('unit');
    await seedSearch(sb);
    const out = await ok(sb, 'search', 'zscope', '--unit=c-shut');
    expect(out).toContain("search c-shut for 'zscope':\n");
    expect(out).toContain('unit#c-shut/note/n1');
    expect(out).toContain('zscope marker in the closed unit');
    expect(out).not.toContain('a-open');
  });

  it('search --all searches every unit including the closed one', async () => {
    const sb = fresh('all');
    await seedSearch(sb);
    const out = await ok(sb, 'search', 'zscope', '--all');
    expect(out).toContain("search a-open for 'zscope':\n  unit#a-open/note/n1");
    expect(out).toContain('zscope marker in the open unit');
    expect(out).toContain('unit#c-shut/note/n1');
    expect(out).toContain('zscope marker in the closed unit');
  });

  it('refers reads the active units by default and every unit with --all', async () => {
    const sb = fresh('refers');
    await ok(sb, 'begin', 'a-open', '--objective=An active unit');
    await ok(
      sb,
      'finding',
      'settle',
      'a-open',
      'TARGET',
      '--statement=The target finding',
      '--reason=Grounded for the refers scope case',
    );
    await ok(
      sb,
      'note',
      'add',
      'a-open',
      '--what=The open note points at the target',
      '--ref=unit#a-open/finding/TARGET',
    );
    await ok(sb, 'begin', 'c-shut', '--objective=A closed unit');
    await ok(
      sb,
      'note',
      'add',
      'c-shut',
      '--what=The closed note points at the target',
      '--ref=unit#a-open/finding/TARGET',
    );
    await ok(sb, 'close', 'c-shut', '--outcome=Closed for the refers case');
    expect(await ok(sb, 'refers', 'unit#a-open/finding/TARGET')).toBe(
      'what refers to unit#a-open/finding/TARGET:\n  unit#a-open/note/n1\n',
    );
    expect(await ok(sb, 'refers', 'unit#a-open/finding/TARGET', '--all')).toBe(
      'what refers to unit#a-open/finding/TARGET:\n  unit#a-open/note/n1\n  unit#c-shut/note/n1\n',
    );
  });
});
