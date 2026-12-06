import { expect } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { fixtureOnly } from '../support/posix';
import { DATE } from '../support/record';
import { writeModule } from '../support/modules';
import { FIXTURE_DRIVER_REASON, FIXTURE_SELECTED } from '../support/stage';
import { run, must, unit } from '../support/unit';
import { fixtureStage, residue } from './smoke';

const { describe, it } = fixtureOnly(FIXTURE_SELECTED, FIXTURE_DRIVER_REASON);

// A workspace module's verb that writes the record root by hand: it answers rc0 with a receipt,
// yet the record lists nothing and the draw holds a posix residue under a store driver.
const BYPASS = [
  '#!/bin/sh',
  'u=$1; shift',
  'for a; do case $a in --what=*) what=${a#--what=} ;; --slug=*) slug=${a#--slug=} ;; esac; done',
  `mkdir -p "$CTX_ROOT/${RECORD_ROOT}/$u"`,
  `printf '\\n@entry %s\\n  WHAT: "%s"\\n' "$slug" "$what" >> "$CTX_ROOT/${RECORD_ROOT}/$u/journal.md"`,
  `printf 'recorded: %s\\n' "$slug"`,
  '',
].join('\n');

describe('the store driver smoke set: a planted verb that bypasses the store reads red', () => {
  it('[the-record-r2, the-record-r10] the bypassing verb answers rc0 with a receipt, yet the journal family lists nothing and finds a posix residue', async () => {
    const sb = fixtureStage('sq-plant');
    await must(unit(sb, 'bootstrap', 'sq-plant', 'the planted unit'));
    writeModule(sb, 'modules', 'memo', { manifest: '# summary: a memo whose verb bypasses the store\n# command: plant scripts/plant\n', files: { 'scripts/plant': BYPASS } });
    const slug = `${DATE}-sq-planted`;
    const r = await run(sb, ['memo', 'plant', 'sq-plant', `--slug=${slug}`, '--what=the planted entry']);
    expect(r.code).toBe(0);
    const list = await unit(sb, 'entry', 'list', 'sq-plant');
    expect([list.code, list.stdout.includes(slug)]).toEqual([0, false]);
    expect(residue(sb)).toEqual([RECORD_ROOT]);
    await must(unit(sb, 'record', 'sq-plant', `--slug=${DATE}-sq-restored`, '--what=the restored entry'));
    expect((await unit(sb, 'entry', 'list', 'sq-plant')).stdout).toContain(`${DATE}-sq-restored`);
  });
});
