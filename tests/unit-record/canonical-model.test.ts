import { describe, it } from 'vitest';
import { data } from '../support/data';
import { fresh } from '../support/snapshot';
import { holdsGoldens, verbBuilt, VU } from './goldens';

// the legacy fixture's 23 golden answers moved to the record crate's tests/golden.rs; this case
// stays outside because it proves the placed data program's argv, stdin payload and JSON bytes
describe.concurrent('the canonical data model through the unit data script', () => {
  it('TC76 [the-record-r20]: the verb-built unit answers the golden JSON of every item, the lists, the board, the load, and the lanes', async () => {
    const sb = fresh(await verbBuilt(VU));
    await holdsGoldens(VU, 'verb-u', (fn, args) => data(sb, fn, args));
  });
});
