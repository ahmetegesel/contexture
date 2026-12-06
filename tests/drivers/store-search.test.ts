import { beforeAll, describe, expect, it } from 'vitest';
import { dataFile } from '../support/data-file';
import { fixtureOnly } from '../support/posix';
import { NEEDLE_ROWS, SEARCH_DATA, SEARCH_VALUES, row, searchAnswer } from '../support/search-fixture';
import { ALL_DRIVERS, FIXTURE_DRIVER_REASON, FIXTURE_SELECTED, stage } from '../support/stage';
import { store } from '../support/store';
import { answer } from '../support/wire';

const { describe: fixtureDescribe, it: fixtureIt } = fixtureOnly(FIXTURE_SELECTED, FIXTURE_DRIVER_REASON);

// the exact search rule, the one engine every driver answers, read through each driver's
// store.search over the values its own store holds
for (const driver of ALL_DRIVERS) {
  const d = driver === 'fixture' ? fixtureDescribe : describe;
  const i = driver === 'fixture' ? fixtureIt : it;
  d.concurrent(`the exact search rule on ${driver}`, () => {
    let sb: string;
    beforeAll(async () => {
      sb = stage(driver, 'store-search');
      for (const [ns, text] of Object.entries(SEARCH_DATA)) dataFile(sb, 'modules', ns, text);
      const s = store(sb, driver);
      for (const [ns, values] of Object.entries(SEARCH_VALUES)) for (const [key, value] of values) answer(await s.put(ns, key, value), 'store.put');
    });

    const exact = (ns: string, query: string, limit = 20) => store(sb, driver).search(ns, 'exact', String(limit), `query=${query}\n`);

    async function wants(ns: string, query: string, limit: number, line: string): Promise<void> {
      const r = await exact(ns, query, limit);
      expect([r.code, r.stderr]).toEqual([0, '']);
      expect(r.stdout).toBe(line);
    }

    i('[the-engine-r27, modules-r10] answers one row per entity and section over the document set, the first matching line, in bytewise key order', () =>
      wants('searchdoc', 'needle', 20, searchAnswer('searchdoc', 'needle', 3, NEEDLE_ROWS)));

    i('[the-engine-r27] applies the limit after the complete walk, and limit 0 answers every result', async () => {
      await wants('searchdoc', 'needle', 1, searchAnswer('searchdoc', 'needle', 3, NEEDLE_ROWS.slice(0, 1)));
      await wants('searchdoc', 'needle', 0, searchAnswer('searchdoc', 'needle', 3, NEEDLE_ROWS));
    });

    i('[the-engine-r27, modules-r10] answers two entities of one key and section as two rows, and the state as its own row', async () => {
      await wants('searchdoc', 'alpha', 20, searchAnswer('searchdoc', 'alpha', 1, [row('u1/backlog', 'task', 'alpha', 'backlog', '@task alpha')]));
      await wants('searchdoc', 'status', 20, searchAnswer('searchdoc', 'status', 3, [
        row('u1/backlog', 'task', 'alpha', 'backlog', 'TODO'),
        row('u1/backlog', 'task', 'beta', 'backlog', 'TODO'),
        row('u1/state', 'session', 'u1/state', 'state', 'status: ACTIVE'),
      ]));
    });

    i('[the-engine-r27] never matches a column-0 comment line', () => wants('searchdoc', 'period', 20, searchAnswer('searchdoc', 'period', 0, [])));

    i('[the-engine-r27] folds ASCII case', () => wants('searchdoc', 'NEEDLE IN', 20, searchAnswer('searchdoc', 'NEEDLE IN', 1, [NEEDLE_ROWS[1]])));

    i('[the-engine-r27, modules-r10] searches the flat form as one document in section body, its id the key', () =>
      wants('flatdoc', 'needle', 20, searchAnswer('flatdoc', 'needle', 1, [row('f1/x', 'document', 'f1/x', 'body', 'flat needle value')])));

    i('[the-engine-r27, modules-r10] searches a module with no search schema through the generic fallback', () =>
      wants('genericdoc', 'needle', 20, searchAnswer('genericdoc', 'needle', 1, [row('g1/x', 'document', 'g1/x', 'body', 'generic needle value')])));

    i('[the-engine-r27, modules-r10] matches the raw value of a flat JSON schema, never the extracted fields', () =>
      wants('jsondoc', 'needle', 20, searchAnswer('jsondoc', 'needle', 1, [row('j1/x', 'document', 'j1/x', 'body', '{"title":"Needle title","body":"body needle"}')])));

    i('[the-engine-r27] answers exact alone: the retired document derivation refuses rc 1 as an unregistered mode, printing nothing', async () => {
      const r = await store(sb, driver).search('flatdoc', 'docs', '20', 'query=f1/x\n');
      expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "store.search: error: mode 'docs' is not registered; registered modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n"]);
    });
  });
}
