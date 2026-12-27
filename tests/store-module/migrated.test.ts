import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { RECORD_ROOT } from '../support/drawer';
import { run } from '../support/unit';
import { snapshot, store } from './support';

const DECL = 'module: "store"\nparent: ""\nname: "detail"\ndescription: "details"\nminting: "given"\nfields: "of: required line"\nfields: "body: optional block"\n_born: "2026-12-26T09:00:00.000000Z"\n_changed: "2026-12-26T09:00:00.000000Z"\n_change: "not_said"\n_version: "1"\n';
const D1 = 'of: "store#x"\nbody ::\n  hello\n_change: "not_said"\n_version: "1"\n';

const plant = (sb: string, path: string, body: string): void => {
  const full = join(sb, path);
  mkdirSync(join(full, '..'), { recursive: true });
  writeFileSync(full, body);
};

let sandbox: () => string;
beforeAll(async () => {
  sandbox = await snapshot('store-migrated', async (sb) => {
    plant(sb, '.contexture/store/_decl/detail', DECL);
    plant(sb, '.contexture/store/detail/d1', D1);
    // a migrated drawer carries the unit module's record declarations, so ctx unit get runs the
    // record path and forwards store# addresses to the store's get
    plant(sb, join(RECORD_ROOT, '_decl/unit/scope.md'), DECL);
  });
});

describe.concurrent('the store over migrated store declarations', () => {
  it('migrated detail record get, list, and unit get store# forwarding answer from the _decl declaration', async () => {
    const sb = sandbox();
    const got = await store(sb, ['get', 'detail/d1']);
    expect([got.code, got.stdout, got.stderr]).toEqual([0, D1, '']);
    const listed = await store(sb, ['list', 'detail']);
    expect([listed.code, listed.stdout, listed.stderr]).toEqual([0, 'd1 | of: store#x | _change: not_said | _version: 1\n', '']);
    const forwarded = await run(sb, ['unit', 'get', 'store#detail/d1']);
    expect([forwarded.code, forwarded.stdout, forwarded.stderr]).toEqual([0, D1, '']);
  });

  it('store list containers and get containers/detail read the migrated declaration record whole', async () => {
    const sb = sandbox();
    const listed = await store(sb, ['list', 'containers']);
    expect([listed.code, listed.stdout, listed.stderr]).toEqual([0, 'detail | description: details | minting: given\n', '']);
    const json = await store(sb, ['list', 'containers', '--json']);
    expect(json.code).toBe(0);
    const parsed = JSON.parse(json.stdout) as { container: string; total: number; records: { id: string; address: string; record: { description: string; fields: string[] } }[] };
    expect(parsed.total).toBe(1);
    expect(parsed.records[0]?.id).toBe('detail');
    expect(parsed.records[0]?.address).toBe('store#containers/detail');
    expect(parsed.records[0]?.record.description).toBe('details');
    expect(parsed.records[0]?.record.fields).toEqual(['of: required line', 'body: optional block']);
    const got = await store(sb, ['get', 'containers/detail']);
    expect([got.code, got.stdout, got.stderr]).toEqual([0, DECL, '']);
  });

  it('migrated record put, set, check, search, delete, and the declaration forward change behave', async () => {
    const sb = sandbox();
    const put = await store(sb, ['put', 'detail/d2', '--of=store#y', '--stdin=body'], 'world\n');
    expect([put.code, put.stdout, put.stderr]).toEqual([0, 'd2\n', '']);
    const set = await store(sb, ['set', 'detail/d2', '--of=store#z']);
    expect([set.code, set.stdout, set.stderr]).toEqual([0, 'd2\n', '']);
    const got = await store(sb, ['get', 'detail/d2']);
    expect(got.code).toBe(0);
    expect(got.stdout).toContain('of: "store#z"\n');
    expect(got.stdout).toContain('body ::\n  world\n');
    expect(got.stdout).toContain('_change: "not_said"\n_version: "2"\n');
    const check = await store(sb, ['check', 'detail']);
    expect([check.code, check.stdout, check.stderr]).toEqual([0, '', '']);
    const search = await store(sb, ['search', 'world', '--json']);
    expect(search.code).toBe(0);
    const rows = JSON.parse(search.stdout) as { total: number; rows: { container: string; id: string }[] };
    expect(rows.total).toBe(1);
    expect(rows.rows[0]?.container).toBe('detail');
    expect(rows.rows[0]?.id).toBe('d2');
    const del = await store(sb, ['delete', 'detail/d2', '--why=cleanup']);
    expect([del.code, del.stdout, del.stderr]).toEqual([0, 'd2\n', '']);
    const gone = await store(sb, ['get', 'detail/d2']);
    expect([gone.code, gone.stderr]).toEqual([0, '']);
    expect(gone.stdout).toMatch(/^store#detail\/d2: removed\n  why: cleanup\n  at: \d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z\n$/);
    const again = await store(sb, ['put', 'detail/d2', '--of=store#w', '--stdin=body'], 'x\n');
    expect([again.code, again.stdout, again.stderr]).toEqual([1, '', "store put: error: id 'd2' is retired in container 'detail' (a deleted id is never handed out again) (ERR_ENTITY_EXISTS)\n"]);
    const change = await store(sb, ['set', 'containers/detail', '--description=details2']);
    expect([change.code, change.stdout, change.stderr]).toEqual([0, 'detail\n', '']);
    const decl = await store(sb, ['get', 'containers/detail']);
    expect(decl.code).toBe(0);
    expect(decl.stdout).toContain('description: "details2"\n');
    expect(decl.stdout).toContain('_version: "2"\n');
  });

  it('a new container declared on a migrated drawer lands as a declaration record at _decl/<name> and list containers shows it', async () => {
    const sb = sandbox();
    const put = await store(sb, ['put', 'containers/fresh', '--description=the fresh container', '--minting=given', '--add-fields=what: required line']);
    expect([put.code, put.stdout, put.stderr]).toEqual([0, 'fresh\n', '']);
    const decl = readFileSync(join(sb, '.contexture/store/_decl/fresh'), 'utf8');
    expect(decl).toContain('module: "store"\nparent: ""\nname: "fresh"\n');
    expect(decl).toContain('description: "the fresh container"\nminting: "given"\nfields: "what: required line"\n');
    expect(decl).toMatch(/_born: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_changed: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_change: "not_said"\n_version: "1"\n/);
    expect(existsSync(join(sb, '.contexture/store/containers/fresh'))).toBe(false);
    const listed = await store(sb, ['list', 'containers']);
    expect([listed.code, listed.stderr]).toEqual([0, '']);
    expect(listed.stdout).toContain('fresh | description: the fresh container | minting: given\n');
    const got = await store(sb, ['get', 'containers/fresh']);
    expect([got.code, got.stdout, got.stderr]).toEqual([0, decl, '']);
  });

  it('dropping a migrated declaration removes its records, marks the declaration dropped, and answers its records removed', async () => {
    const sb = sandbox();
    const dropped = await store(sb, ['delete', 'containers/detail', '--why=drop cleanup']);
    expect([dropped.code, dropped.stdout, dropped.stderr]).toEqual([0, 'detail\n', '']);
    const decl = await store(sb, ['get', 'containers/detail']);
    expect(decl.code).toBe(0);
    expect(decl.stdout).toContain('state: "dropped"\n');
    const gone = await store(sb, ['get', 'detail/d1']);
    expect([gone.code, gone.stderr]).toEqual([0, '']);
    expect(gone.stdout).toMatch(/^store#detail\/d1: removed\n  why: drop cleanup\n  at: \d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z\n$/);
    const droppedList = await store(sb, ['list', 'containers', '--dropped']);
    expect([droppedList.code, droppedList.stdout, droppedList.stderr]).toEqual([0, 'detail | description: details | minting: given\n', '']);
  });

  it('a migrated retired id answers retired before the migration and matches ctx unit get store#address', async () => {
    const sb = sandbox();
    const why = 'retired before the migration';
    const at = '2026-12-26T09:00:00.000000Z';
    plant(sb, '.contexture/store/_trace/detail/gone/removed', `removed: "true"\nwhy: "${why}"\nat: "${at}"\n`);
    const expected = `store#detail/gone: removed\n  why: ${why}\n  at: ${at}\n`;
    const got = await store(sb, ['get', 'detail/gone']);
    expect([got.code, got.stdout, got.stderr]).toEqual([0, expected, '']);
    const gotJson = await store(sb, ['get', 'detail/gone', '--json']);
    expect([gotJson.code, gotJson.stderr]).toEqual([0, '']);
    expect(JSON.parse(gotJson.stdout)).toEqual({ address: 'store#detail/gone', container: 'detail', name: 'gone', status: 'removed', why, at });
    const forwarded = await run(sb, ['unit', 'get', 'store#detail/gone']);
    expect([forwarded.code, forwarded.stdout, forwarded.stderr]).toEqual([0, expected, '']);
    const forwardedJson = await run(sb, ['unit', 'get', 'store#detail/gone', '--json']);
    expect([forwardedJson.code, forwardedJson.stderr]).toEqual([0, '']);
    expect(JSON.parse(forwardedJson.stdout)).toEqual({ address: 'store#detail/gone', container: 'detail', name: 'gone', status: 'removed', why, at });
  });

  it('a dropped migrated declaration declared again continues its version and keeps old traces, and a later drop succeeds', async () => {
    const sb = sandbox();
    const firstDrop = await store(sb, ['delete', 'containers/detail', '--why=drop one']);
    expect([firstDrop.code, firstDrop.stdout, firstDrop.stderr]).toEqual([0, 'detail\n', '']);
    const traceOne = join(sb, '.contexture/store/_trace/_decl/detail/1');
    expect(existsSync(traceOne)).toBe(true);
    const firstTrace = readFileSync(traceOne, 'utf8');
    const again = await store(sb, ['put', 'containers/detail', '--description=again', '--minting=given', '--add-fields=what: required line']);
    expect([again.code, again.stdout, again.stderr]).toEqual([0, 'detail\n', '']);
    const redeclared = readFileSync(join(sb, '.contexture/store/_decl/detail'), 'utf8');
    expect(redeclared).toContain('description: "again"\n');
    expect(redeclared).not.toContain('state: "dropped"\n');
    expect(redeclared).toMatch(/_born: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_changed: "\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{6}Z"\n_change: "not_said"\n_version: "2"\n/);
    expect(readFileSync(traceOne, 'utf8')).toBe(firstTrace);
    expect(existsSync(join(sb, '.contexture/store/_trace/_decl/detail/2'))).toBe(false);
    const secondDrop = await store(sb, ['delete', 'containers/detail', '--why=drop two']);
    expect([secondDrop.code, secondDrop.stdout, secondDrop.stderr]).toEqual([0, 'detail\n', '']);
    const droppedAgain = readFileSync(join(sb, '.contexture/store/_decl/detail'), 'utf8');
    expect(droppedAgain).toContain('state: "dropped"\n');
    expect(droppedAgain).toContain('_version: "3"\n');
    expect(readFileSync(traceOne, 'utf8')).toBe(firstTrace);
    expect(existsSync(join(sb, '.contexture/store/_trace/_decl/detail/2'))).toBe(true);
    const listed = await store(sb, ['list', 'containers', '--dropped']);
    expect([listed.code, listed.stderr]).toEqual([0, '']);
    expect(listed.stdout).toContain('detail | description: again | minting: given\n');
    const got = await store(sb, ['get', 'containers/detail']);
    expect(got.code).toBe(0);
    expect(got.stdout).toContain('state: "dropped"\n');
    expect(got.stdout).toContain('_version: "3"\n');
  });
});
