import { existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { failingShells } from '../support/no-shell';
import { stage } from '../support/stage';
import { must, run, unit } from '../support/unit';

// The unit module's write verbs answer in process: a drawer whose builtin modules hold no script
// and no library file answers bootstrap, record, task, finding, objective, refs, reopen, stamp,
// and close, with a PATH whose sh, bash, and awk fail and log their names.
const D = '2026-09-27';

function removeScripts(sb: string): void {
  for (const module of readdirSync(join(sb, '.contexture/modules'))) {
    const dir = join(sb, '.contexture/modules', module);
    if (!statSync(dir).isDirectory()) continue;
    const scripts = join(dir, 'scripts');
    if (existsSync(scripts)) {
      for (const name of readdirSync(scripts)) {
        if (module === 'unit' && name === 'data') continue;
        rmSync(join(scripts, name), { force: true });
      }
    }
    rmSync(join(dir, 'lib'), { recursive: true, force: true });
  }
}

describe('the unit module writes answer in process with no script in the drawer', () => {
  it('every write verb answers under failing sh and awk shims, and starts neither', async () => {
    const sb = stage('posix', 'writes-native');
    await must(unit(sb, 'bootstrap', 'wn-u', 'a unit the writes answer', 'alpha'));
    await must(unit(sb, 'task', 'add', 'wn-u', 'wn-t1', '--objective=the open task', '--desc=a description'));
    await must(unit(sb, 'finding', 'add', 'wn-u', 'WN_FINDING', '--summary=the settled reading'));
    await must(unit(sb, 'record', 'wn-u', '--what=the entry the writes name', `--slug=${D}-wn-e1`, '--thread=the human'));
    removeScripts(sb);
    const shims = failingShells();
    const writes: readonly (readonly string[])[] = [
      ['bootstrap', 'wn-b', 'the second unit'],
      ['record', 'wn-u', '--what=an event answered in process', `--slug=${D}-wn-e2`, '--thread=none', '--group=wn'],
      ['record', 'wn-u', '--what=closes it', `--slug=${D}-wn-e3`, '--thread=none', `--closes=${D}-wn-e2 (done: the closer)'`],
      ['task', 'add', 'wn-u', 'wn-t2', '--objective=the second task'],
      ['task', 'update', 'wn-u', 'wn-t2', '--desc=the updated description'],
      ['task', 'start', 'wn-u', 'wn-t2'],
      ['task', 'complete', 'wn-u', 'wn-t2', '--evidence=the shims saw nothing'],
      ['task', 'reopen', 'wn-u', 'wn-t2'],
      ['task', 'drop', 'wn-u', 'wn-t2', '--reason=the case drops it'],
      ['task', 'list', 'wn-u'],
      ['task', 'show', 'wn-u', 'wn-t1'],
      ['finding', 'add', 'wn-u', 'WN_SECOND', '--summary=the second finding', '--supersedes=WN_FINDING'],
      ['finding', 'update', 'wn-u', 'WN_SECOND', '--summary=the updated reading'],
      ['finding', 'show', 'wn-u', 'WN_SECOND'],
      ['finding', 'list', 'wn-u'],
      ['finding', 'drop', 'wn-u', 'WN_SECOND'],
      ['objective', 'wn-u', 'the reworded objective'],
      ['refs', 'wn-u', 'wn-b'],
      ['task', 'complete', 'wn-u', 'wn-t1', '--evidence=the case completes it'],
      ['stamp', 'wn-u'],
      ['close', 'wn-u'],
      ['reopen', 'wn-u'],
    ];
    const expected: Record<string, string[]> = {
      'record': ['recorded entry: '],
      'objective': ['objective: "the reworded objective"'],
      'refs': ['ref_sessions: [wn-b]'],
      'stamp': ['transition: A1 -> A2'],
      'close': ['CLOSED: wn-u'],
      'reopen': ['REOPENED: wn-u'],
    };
    for (const argv of writes) {
      const r = await run(sb, ['unit', ...argv], { env: shims.env });
      expect([argv.join(' '), r.code], argv.join(' ')).toEqual([argv.join(' '), 0]);
      expect(r.stderr, argv.join(' ')).toBe('');
      for (const lead of expected[argv[0] ?? ''] ?? []) expect(r.stdout, argv.join(' ')).toContain(lead);
    }
    expect(shims.ran()).toEqual([]);
  }, 600_000);

  it('a refused write still refuses in process, its one line alone', async () => {
    const sb = stage('posix', 'writes-native-refuse');
    await must(unit(sb, 'bootstrap', 'wr-u', 'a unit the refusals answer'));
    removeScripts(sb);
    const shims = failingShells();
    const refusals: readonly (readonly string[])[] = [
      ['task', 'start', 'wr-u', 'nosuch'],
      ['bootstrap', 'wr-u', 'again'],
      ['objective', 'nosuch', 'a wording'],
      ['stamp', 'wr-u', 'a receipt text'],
      ['record', 'wr-u', '--what=x', '--ref=journal#j1'],
    ];
    for (const argv of refusals) {
      const r = await run(sb, ['unit', ...argv], { env: shims.env });
      expect([argv.join(' '), r.code, r.stdout], argv.join(' ')).toEqual([argv.join(' '), 1, '']);
      expect(r.stderr, argv.join(' ')).not.toBe('');
      expect(r.stderr, argv.join(' ')).not.toContain('sh: ');
    }
    expect(shims.ran()).toEqual([]);
  }, 600_000);
});
