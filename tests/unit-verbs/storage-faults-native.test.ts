import { chmodSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect, describe, it } from 'vitest';
import { data } from '../support/data';
import { launch } from '../support/exec';
import { RECORD_ROOT, lockPath, unitLock } from '../support/drawer';
import { holdLock, holdMove, sleepShim } from '../support/locks';
import { FILE_MODE, ROOT_USER, chmodPlant } from '../support/plants';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, must, run, seedUnit, unit, unitChecksum, waitFor } from '../support/unit';
import { refused } from '../support/wire';
import { CTX } from '../support/ctx';


const scratch = (sb: string): string[] => readdirSync(join(sb, '.contexture/tmp')).filter((f) => f !== 'locks').sort();
const added = (sb: string, before: readonly string[]): string[] => scratch(sb).filter((f) => !before.includes(f));
const RESIDUE = /^(backlog|knowledge|state|journal|payload|rec)\./;
const CEILING_MS = 60_000;
// A held lock is refused after about 60 s: the record's wait is a 60 s wall clock, and a host
// that stretches a 100 ms sleep reaches it later, so the bound leaves room for the wait, never
// for a hang.
const LOCK_WAIT_MS = 300_000;

describe.concurrent('the unit verbs under storage faults: a read-only store, an interrupt, a killed writer, a held lock', () => {
  let sb0: string;
  // the picture of an untouched copy, taken once: every copy is a byte copy of the seed, so a
  // refusing case compares its own copy's picture after the refusal against this one
  let untouched: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      await seedUnit(sb, 'w-unit', 'storage failure unit');
      await must(unit(sb, 'task', 'add', 'w-unit', 'w-a', '--objective=Task A'));
      await must(unit(sb, 'task', 'add', 'w-unit', 'w-b', '--objective=Task B'));
      await must(unit(sb, 'finding', 'add', 'w-unit', 'W_ONE', '--summary=One'));
      await must(createLane(sb, 'w-unit', 'w-lane'));
    }, 'posix', 'faults');
    untouched = await unitChecksum(fresh(sb0), 'w-unit', ['w-lane']);
  });

  it('the picture taken once is the picture of every untouched copy, and a write that lands changes it', async () => {
    const sb = fresh(sb0);
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).toBe(untouched);
    await must(lane(sb, 'record', 'w-unit', 'w-lane', '--what=a write that lands'));
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).not.toBe(untouched);
  });





















































  it('KR-b [the-engine-r18]: a live holder still refuses the next writer rc 2 ERR_STORAGE_LOCKED (the wait under the sleep shim)', async () => {
    const sb = fresh(sb0);
    holdLock(sb, unitLock('w-unit'), 'live');
    const r = await run(sb, ['unit', 'task', 'complete', 'w-unit', 'w-a', '--evidence=never lands'], { env: sleepShim(), timeout: LOCK_WAIT_MS });
    expect(r.code).toBe(2);
    expect(r.stdout + r.stderr).toContain('ERR_STORAGE_LOCKED');
  });

  it('[the-engine-r-mvf01, the-engine-r21]: while storage is being moved, a unit write and a lane write refuse rc 2 under their own labels with the freeze\'s message and code, every view unchanged', async () => {
    const sb = fresh(sb0);
    holdMove(sb, 'fixture', 'live');
    const moving = 'storage is being moved to another driver; retry after the move ends';
    refused(await unit(sb, 'task', 'add', 'w-unit', 'w-c', '--objective=Task C'), 'task.add', 2, 'ERR_STORAGE_LOCKED', moving);
    refused(await unit(sb, 'record', 'w-unit', '--what=never lands'), 'entry.record', 2, 'ERR_STORAGE_LOCKED', moving);
    refused(await lane(sb, 'record', 'w-unit', 'w-lane', '--what=never lands'), 'lane.record', 2, 'ERR_STORAGE_LOCKED', moving);
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).toBe(untouched);
  });

















































  it('[the-record-r9, the-engine-r21] a lane document whose batch the storage layer refuses leaves the report as it was and no scratch behind', async () => {
    const sb = fresh(sb0);
    const before = scratch(sb);
    const r = await data(sb, 'lane.write_report', ['w-unit', 'w-lane'], 'never lands\n', wrapResolver(sb, 'store.batch', 'silent'));
    refused(r, 'lane.write_report', 2, 'ERR_STORAGE_WRITE', 'the storage layer batch failed');
    expect(await unitChecksum(sb, 'w-unit', ['w-lane'])).toBe(untouched);
    expect(added(sb, before)).toEqual([]);
  });

  it('[the-record-r9, the-engine-r21] a session.create whose existence probe cannot be read refuses rc 2 and leaves the unit it names whole', async () => {
    const sb = fresh(sb0);
    const r = await data(sb, 'session.create', ['w-unit'], 'objective=a second unit\nattention=fresh unit\n', wrapResolver(sb, 'store.list', 'silent'));
    expect(await unitChecksum(sb, 'w-unit', ['w-lane']), `rc ${r.code} [${r.stderr}]`).toBe(untouched);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toMatch(/^session\.create: error: [^\n]+ \(ERR_STORAGE_READ\)\n$/);
  });

  it('[the-record-r9, the-engine-r21] a task.add whose fetched backlog cannot be read refuses rc 2 and never reads the backlog as absent', async () => {
    const sb = fresh(sb0);
    const r = await data(sb, 'task.add', ['w-unit', 'w-c'], 'objective=Task C\n', wrapResolver(sb, 'store.get', 'silent'));
    expect(await unitChecksum(sb, 'w-unit', ['w-lane']), `rc ${r.code} [${r.stderr}]`).toBe(untouched);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toMatch(/^task\.add: error: [^\n]+ \(ERR_STORAGE_READ\)\n$/);
  });
































  // The six encoder cases (an od that fails, truncates, or overflows while the shell staged a
  // value as base64) retire with the shell's encoder: the native batch carries the value bytes,
  // so there is no od and no store-b64 to fault. The behavior they proved, a payload the storage
  // layer cannot take lands nothing and names the function, is the case above and the batch
  // rows below, each read red under a resolver that refuses.
});

const READ_ROWS: readonly [string, string[], string][] = [
  ['state', ['unit', 'list'], 'session.active'],
  ['state', ['unit', 'load', 'r-unit'], 'session.load'],
  ['state', ['unit', 'board', 'r-unit'], 'session.board'],
  ['state', ['unit', 'search', 'probe', '--unit=r-unit'], 'session.active'],
  ['journal', ['unit', 'load', 'r-unit'], 'session.load'],
  ['journal', ['unit', 'board', 'r-unit'], 'session.board'],
];

const LOCKED = "the storage layer's namespace 'unit' is locked (60 s timeout)";

const STORE_ROWS: readonly [string, string[], string, string, string][] = [
  ['store.get', ['unit', 'board', 'r-unit'], 'session.board', 'ERR_STORAGE_READ', 'the storage layer read failed'],
  ['store.list', ['unit', 'list'], 'session.active', 'ERR_STORAGE_READ', 'the storage layer list failed'],
  ['store.batch', ['unit', 'record', 'r-unit', '--what=never lands'], 'entry.record', 'ERR_STORAGE_WRITE', 'the storage layer batch failed'],
];

type WrapMode = 'silent' | 'foreign' | 'before';

function wrapResolver(sb: string, call: string, mode: WrapMode): Record<string, string> {
  const path = join(sb, 'wrapper-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'if [ "$1" = "$WRAP_CALL" ]; then',
    '  case "$WRAP_MODE" in',
    '    silent) exit 2 ;;',
    `    foreign) printf 'probe: a foreign line naming %s\\n' "$WRAP_NAMED" >&2; exit 2 ;;`,
    `    before) printf 'probe: a foreign line naming %s\\n' "$WRAP_NAMED" >&2 ;;`,
    '  esac',
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: FILE_MODE });
  return { CTX_STORE_RESOLVER: path, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver'), WRAP_CALL: call, WRAP_MODE: mode, WRAP_NAMED: join(sb, RECORD_ROOT) };
}

// a resolver that waits for a file before the named call, so a test can read the unit lock's
// pid while the verb holds it, then lets the call through
function holdResolver(sb: string, call: string, go: string): Record<string, string> {
  const path = join(sb, 'hold-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'if [ "$1" = "$WRAP_CALL" ]; then',
    '  while [ ! -e "$WRAP_GO" ]; do sleep 0.01; done',
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: FILE_MODE });
  return { CTX_STORE_RESOLVER: path, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver'), WRAP_CALL: call, WRAP_GO: go };
}

// a resolver whose batch gains one more action after the record composed it, a key the storage
// core refuses, so the stage is complete and the commit cannot be
function lossyResolver(sb: string): Record<string, string> {
  const path = join(sb, 'lossy-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'if [ "$1" = "store.batch" ]; then',
    '  t="$WRAP_TMP/held.batch"',
    '  cat > "$t"',
    `  printf 'action=put\\nkey=a bad key\\nvalue_b64=QQ==\\n' >> "$t"`,
    '  exec "$REAL_RESOLVER" "$@" < "$t"',
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: FILE_MODE });
  return { CTX_STORE_RESOLVER: path, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver'), WRAP_TMP: sb };
}

// a resolver that refuses the named call with its own line and code, as the storage layer does
function saidResolver(sb: string, call: string, line: string): Record<string, string> {
  const path = join(sb, 'said-resolver');
  writeFileSync(path, [
    '#!/bin/sh',
    'if [ "$1" = "$WRAP_CALL" ]; then',
    `  printf '%s\\n' "$WRAP_LINE" >&2; exit 2`,
    'fi',
    'exec "$REAL_RESOLVER" "$@"',
    '',
  ].join('\n'), { mode: FILE_MODE });
  return { CTX_STORE_RESOLVER: path, REAL_RESOLVER: join(sb, '.contexture/storage/scripts/driver-resolver'), WRAP_CALL: call, WRAP_LINE: line };
}

describe.concurrent('a record function whose store call refuses: its own one line, carrying the store\'s message and code', () => {
  let snap: string;
  // the picture of an untouched copy, taken once, as above
  let untouched: string;
  beforeAll(async () => {
    snap = await seed(async (sb) => {
      await seedUnit(sb, 'r-unit', 'store refusal unit');
      await must(unit(sb, 'record', 'r-unit', '--what=a seeded entry'));
    }, 'posix', 'store-refusal');
    untouched = await unitChecksum(fresh(snap), 'r-unit');
  });
















  it("[the-engine-r21] a storage refusal that carries its own line and code reaches the function's line alone, never twice", async () => {
    const sb = fresh(snap);
    const said = `store.batch: error: ${LOCKED} (ERR_STORAGE_LOCKED)`;
    refused(await run(sb, ['unit', 'record', 'r-unit', '--what=never lands'], { env: saidResolver(sb, 'store.batch', said) }), 'entry.record', 2, 'ERR_STORAGE_LOCKED', LOCKED);
    expect(await unitChecksum(sb, 'r-unit')).toBe(untouched);
  });

  for (const mode of ['silent', 'foreign'] as const) {
    for (const [call, argv, fn, code, fallback] of STORE_ROWS) {
      const said = mode === 'silent' ? 'prints nothing' : 'prints only a foreign line naming a folder';
      it(`[the-engine-r21] a ${call} that ${said} refuses ctx ${argv.join(' ')} with the ${fn} line carrying the call's fixed message and code, the unit unchanged`, async () => {
        const sb = fresh(snap);
        refused(await run(sb, argv, { env: wrapResolver(sb, call, mode) }), fn, 2, code, fallback);
        expect(await unitChecksum(sb, 'r-unit')).toBe(untouched);
      });
    }
  }






});
