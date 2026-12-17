import { existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { failingShells } from '../support/no-shell';
import { placedName } from '../support/native';
import { ROOT } from '../support/root';
import { stage } from '../support/stage';
import { createLane, must, run, unit } from '../support/unit';

// The unit module's read verbs answer in process: a drawer whose builtin modules hold no script
// and no library file answers load, board, audit, entry, get, list, refs-to, search, and refresh,
// with a PATH whose sh, bash, and awk fail and log their names. The record data program the
// search fans out to stays: it is the binary itself at its placed path.
const D = '2026-09-27';

function removeScripts(sb: string): void {
  for (const module of readdirSync(join(sb, '.contexture/modules'))) {
    const dir = join(sb, '.contexture/modules', module);
    if (!statSync(dir).isDirectory()) continue;
    const scripts = join(dir, 'scripts');
    if (existsSync(scripts)) {
      for (const name of readdirSync(scripts)) {
        if (module === 'unit' && (name === 'data' || name === placedName('data'))) continue;
        rmSync(join(scripts, name), { force: true });
      }
    }
    rmSync(join(dir, 'lib'), { recursive: true, force: true });
  }
}

const rhythmLine = (text: string): string => text.split('\n').filter((l) => !l.startsWith('rhythm ')).join('\n');

describe('the unit module reads answer in process with no script in the drawer', () => {
  it('every read verb answers under failing sh and awk shims, and starts neither', async () => {
    const sb = stage('posix', 'reads-native');
    await must(unit(sb, 'bootstrap', 'rn-u', 'a unit the reads answer'));
    await must(unit(sb, 'task', 'add', 'rn-u', 'rn-t1', '--objective=the open task'));
    await must(unit(sb, 'finding', 'add', 'rn-u', 'RN_FINDING', '--summary=the settled reading'));
    await must(unit(sb, 'record', 'rn-u', `--what=the entry the reads name`, `--slug=${D}-rn-e1`, '--thread=the human'));
    await must(unit(sb, 'bootstrap', 'rn-b', 'the unit that refs rn-u'));
    await must(unit(sb, 'record', 'rn-b', '--what=a referrer', `--slug=${D}-rn-b1`, '--thread=none', '--ref=unit#rn-u/task/rn-t1'));
    await must(createLane(sb, 'rn-u', 'rn-lane'));
    await must(run(sb, ['lane', 'report', 'rn-u', 'rn-lane'], { input: 'VERDICT :: done\nFINDINGS :: the reading answered in process\n' }));
    const reads: readonly (readonly string[])[] = [
      ['load', 'rn-u'],
      ['board', 'rn-u'],
      ['audit', 'rn-u'],
      ['entry', 'show', 'rn-u', `${D}-rn-e1`],
      ['entry', 'list', 'rn-u'],
      ['entry', 'closure', 'rn-u', `${D}-rn-e1`],
      ['get', `rn-u/entry/${D}-rn-e1`],
      ['get', 'rn-u/lane/rn-lane/report'],
      ['get', 'rn-u/lane/rn-lane/journal', '--json'],
      ['list'],
      ['list', '--all'],
      ['refs-to', 'rn-u'],
      ['search', 'entry'],
      ['refresh', 'rn-u'],
    ];
    const before: string[] = [];
    for (const argv of reads) {
      const r = await must(run(sb, ['unit', ...argv]));
      before.push(r.stdout);
    }
    removeScripts(sb);
    const shims = failingShells();
    for (const [i, argv] of reads.entries()) {
      const r = await run(sb, ['unit', ...argv], { env: shims.env });
      const same = argv[0] === 'board' || argv[0] === 'refresh' ? rhythmLine(before[i]!) : before[i]!;
      expect([argv.join(' '), r.code, r.stderr, rhythmLine(r.stdout)]).toEqual([argv.join(' '), 0, '', same]);
      expect(r.stdout.length).toBeGreaterThan(0);
    }
    expect(shims.ran()).toEqual([]);
  }, 600_000);

  it('a read of a unit the drawer lacks still refuses in process', async () => {
    const sb = stage('posix', 'reads-native-miss');
    removeScripts(sb);
    const shims = failingShells();
    const r = await run(sb, ['unit', 'load', 'nowhere'], { env: shims.env });
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', 'ERROR: missing state: unit nowhere\n']);
    expect(shims.ran()).toEqual([]);
  }, 120_000);

  it('the binary is the drawer\'s read engine, not a script: the moved verb files are gone', () => {
    for (const verb of ['load', 'board', 'audit', 'entry', 'get', 'list']) {
      expect(existsSync(join(ROOT, 'base/.contexture/modules/unit/scripts', verb))).toBe(false);
    }
  });
});
