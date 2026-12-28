import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { FIXTURE_PLACE, RECORD_ROOT, declaredRoot, leaks, lockPath, moveMarker, plantLegacyUnitData } from '../support/drawer';
import { exec, launch, type Run } from '../support/exec';
import { holdMove, moveToken } from '../support/locks';
import { plantDriver } from '../support/planted';
import { alive } from '../support/procs';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { fresh, seedSteps } from '../support/snapshot';
import { type Action, batchPayload, listAnswer } from '../support/store';
import { put } from '../support/tree';
import { waitFor } from '../support/unit';
import { answer, unb64 } from '../support/wire';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('signals', 'exits');


const NAMESPACES = ['docs', 'notebook', 'rhythm', 'store', 'unit'] as const;
type Namespace = (typeof NAMESPACES)[number];
const DOCS_DATA = readFileSync(join(ROOT, 'extensions/docs-discipline/.contexture/extensions/modules/docs/data'), 'utf8');
const STORE_ROOT = declaredRoot(join(ROOT, 'base/.contexture/modules/store/data'));
const DOCS_ROOT = declaredRoot(join(ROOT, 'extensions/docs-discipline/.contexture/extensions/modules/docs/data'));
const KEPT = ", kept by package 'pkg-a'";
const MIB = 1024 * 1024;

const pad = (i: number): string => String(i).padStart(2, '0');
const ALL_BYTES = Buffer.from(Array.from({ length: 256 }, (_, i) => i));
const ARTIFACTS = ['state', 'backlog', 'knowledge', 'journal', 'lanes/l1/recipe', 'lanes/l1/journal', 'lanes/l1/report'];

function bytes(n: number, seed: number): Buffer {
  const b = Buffer.alloc(n);
  let x = seed >>> 0;
  for (let i = 0; i < n; i++) {
    x = (Math.imul(x, 1103515245) + 12345) >>> 0;
    b[i] = x >>> 24;
  }
  return b;
}

const SEED: Record<Namespace, Action[]> = {
  docs: Array.from({ length: 20 }, (_, i) => ({ action: 'put', key: `workspace/d${pad(i + 1)}`, value: `@doc d${i + 1}\n` })),
  notebook: Array.from({ length: 20 }, (_, i) => ({ action: 'put', key: `k${pad(i + 1)}/x`, value: `note ${i + 1}\n` })),
  rhythm: [],
  store: Array.from({ length: 20 }, (_, i) => ({ action: 'put', key: `containers/c${pad(i + 1)}`, value: `description: c${i + 1}\n` })),
  unit: ['u1', 'u2', 'u3'].flatMap((u) =>
    ARTIFACTS.map((a): Action => ({
      action: 'put',
      key: `${u}/${a}`,
      value: `${u}/${a}` === 'u1/lanes/l1/journal' ? '' : `${u}/${a}` === 'u2/knowledge' ? ALL_BYTES : `${u} ${a}\nline two\n`,
    })),
  ),
};
const COUNT: Record<Namespace, number> = { docs: 20, notebook: 20, rhythm: 0, store: 20, unit: 21 };

const resolver = (sb: string) => join(sb, '.contexture/storage/scripts/driver-resolver');
const rsv = (sb: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}): Promise<Run> =>
  exec(resolver(sb), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env } });
const engine = (sb: string) => join(sb, '.contexture/storage/scripts/store-move');

function configure(sb: string, driver?: string, place?: string): void {
  const lines = ['record.format: 1', driver && `storage.driver: ${driver}`, place && `storage.root: ${place}`].filter(Boolean);
  writeFileSync(join(sb, '.contexture/config'), lines.map((l) => `${l}\n`).join(''));
}

function configured(sb: string): string {
  const conf = join(sb, '.contexture/config');
  return (existsSync(conf) ? /^storage\.driver: *(\S+)/m.exec(readFileSync(conf, 'utf8'))?.[1] : undefined) ?? 'posix';
}

// freeze: the storage moving freeze the installer holds around a move command, taken by the test
// process for the command's target and source (a check's and a retire's target the configured
// driver), so the command's writes through a driver other than the configured one are the
// move's own; nothing when the command names no driver or a marker already stands
function freeze(sb: string, args: readonly string[]): () => void {
  const [cmd, a, b] = args;
  if (existsSync(lockPath(sb, moveMarker())) || a === undefined) return () => undefined;
  if (cmd === 'preflight' || cmd === 'copy') return b === undefined ? () => undefined : holdMove(sb, b, 'live', a);
  if (cmd === 'unwind') return holdMove(sb, a, 'live', configured(sb));
  if (cmd === 'check' || cmd === 'retire') return holdMove(sb, configured(sb), 'live', a);
  return () => undefined;
}

// move: one engine command run as the installer runs it, under its freeze with the holder's token
async function move(sb: string, args: readonly string[], env: Record<string, string> = {}): Promise<Run> {
  const held = existsSync(lockPath(sb, moveMarker()));
  const release = freeze(sb, args);
  try {
    return await exec(engine(sb), args, { cwd: sb, env: { CTX_ROOT: sb, ...(held ? {} : moveToken()), ...env }, timeout: 300_000 });
  } finally {
    release();
  }
}

// kept: the kept data declaration a package uninstall answered keep leaves
function kept(sb: string, ns: string, data: string): void {
  const dir = join(sb, '.contexture/extensions/.state/retained', ns);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'data'), data);
  writeFileSync(join(dir, 'origin'), `package pkg-a\nversion 1.0.0\nmodule ${ns} memos\n`);
}

// load: a batch written through the driver, the configuration naming it for the call alone,
// since a one off override reads only
async function load(sb: string, ns: string, actions: readonly Action[], driver = 'posix'): Promise<void> {
  if (actions.length === 0) return;
  const conf = join(sb, '.contexture/config');
  const saved = existsSync(conf) ? readFileSync(conf, 'utf8') : undefined;
  writeFileSync(conf, `${(saved ?? '').split('\n').filter((l) => l !== '' && !l.startsWith('storage.driver:')).map((l) => `${l}\n`).join('')}storage.driver: ${driver}\n`);
  try {
    answer(await rsv(sb, ['store.batch', ns], batchPayload(actions)), 'store.batch');
  } finally {
    if (saved === undefined) rmSync(conf);
    else writeFileSync(conf, saved);
  }
}

const snap = seedSteps('store-move', [
  {
    name: 'base',
    build: async (sb) => {
      configure(sb);
      plantLegacyUnitData(sb);
      dataFile(sb, 'extensions', 'docs', DOCS_DATA);
      kept(sb, 'notebook', 'key: <a>/<b>\n');
      for (const ns of NAMESPACES) await load(sb, ns, SEED[ns]);
    },
  },
  {
    name: 'big',
    from: 'base',
    build: async (sb) => load(sb, 'store', [{ action: 'put', key: 'containers/big', value: bytes(6 * MIB, 7) }]),
  },
  {
    name: 'wide',
    from: 'base',
    build: async (sb) =>
      load(sb, 'store', [
        { action: 'put', key: 'containers/v1', value: bytes(5 * MIB, 11) },
        { action: 'put', key: 'containers/v2', value: bytes(4 * MIB, 13) },
        ...Array.from({ length: 200 }, (_, i): Action => ({ action: 'put', key: `wide/w${String(i + 1).padStart(3, '0')}`, value: `w${i}\n` })),
      ]),
  },
], 'fixture');

async function scans(sb: string, driver?: string): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  for (const ns of NAMESPACES) {
    const r = await rsv(sb, [...(driver ? [`--driver=${driver}`] : []), 'store.scan', ns]);
    expect([r.code, r.stderr.replace(/^.*notice.*\n/gm, '')], `${ns} scan`).toEqual([0, '']);
    out[ns] = r.stdout;
  }
  return out;
}

async function listed(sb: string, driver: string, ns: string): Promise<string[]> {
  return answer(await rsv(sb, [`--driver=${driver}`, 'store.list', ns]), 'store.list').keys;
}

function copied(counts: Record<Namespace, number>): string {
  const lines = NAMESPACES.map((ns) => `${ns}: ${counts[ns]} keys copied, dumps equal${ns === 'notebook' ? KEPT : ''}\n`);
  const total = NAMESPACES.reduce((n, ns) => n + counts[ns], 0);
  return `${lines.join('')}copied ${total} keys in 5 namespaces\n`;
}

function checked(counts: Record<Namespace, number>): string {
  const lines = NAMESPACES.map((ns) => `${ns}: ${counts[ns]} keys, dumps equal through the configured driver${ns === 'notebook' ? KEPT : ''}\n`);
  const total = NAMESPACES.reduce((n, ns) => n + counts[ns], 0);
  return `${lines.join('')}checked ${total} keys in 5 namespaces\n`;
}

function refusal(r: Run, cmd: string, rc: number, code: string, message: string, details: readonly string[] = []): void {
  expect(r.code, `${cmd} rc [${r.stderr}]`).toBe(rc);
  const err = r.stderr.split('\n').filter((l) => !l.includes(': note: '));
  expect(err).toEqual([`store-move ${cmd}: error: ${message} (${code})`, ...details.map((d) => `  ${d}`), '']);
}

function pathless(sb: string, ...runs: Run[]): void {
  for (const r of runs) {
    for (const line of `${r.stdout}${r.stderr}`.split('\n')) {
      expect(line.includes(sb), `a line names the sandbox: ${line}`).toBe(false);
      expect(line.includes('.contexture'), `a line names the drawer: ${line}`).toBe(false);
      expect(leaks(line), `a line names a record path: ${line}`).toBe(false);
    }
  }
}

const runFolder = (sb: string) => join(sb, '.contexture/tmp/store-move');

describe('store-move between posix and the fixture driver', { concurrent: true }, () => {
  it('[the-engine-r-mov01] posix to the fixture driver and back over every namespace, an empty value, a kept namespace, and a 6 MiB value: each leg copies, checks after the switch, and retires the old copy, the way back reading byte equal and the backup restoring by one batch', { timeout: 600_000 }, async () => {
    const sb = fresh(await snap('big'));
    const before = await scans(sb, 'posix');
    const counts = { ...COUNT, store: 21 };

    let t = performance.now();
    const there = await move(sb, ['copy', 'posix', 'fixture']);
    const thereMs = performance.now() - t;
    expect([there.code, there.stdout, there.stderr]).toEqual([0, copied(counts), '']);
    configure(sb, 'fixture');
    const check = await move(sb, ['check', 'posix']);
    expect([check.code, check.stdout, check.stderr]).toEqual([0, checked(counts), '']);
    const retire = await move(sb, ['retire', 'posix', 'backup']);
    expect([retire.code, retire.stderr]).toEqual([0, '']);
    const stamp = /^retired 82 keys in 5 namespaces, backup stamped ([0-9]{8}-[0-9]{6}-[0-9]+)$/m.exec(retire.stdout)?.[1];
    expect(stamp, retire.stdout).toBeDefined();
    expect(retire.stdout.split('\n').slice(0, NAMESPACES.length)).toEqual(NAMESPACES.map((ns) => `${ns}: ${counts[ns]} keys retired${ns === 'notebook' ? KEPT : ''}`));
    for (const ns of NAMESPACES) expect(await listed(sb, 'posix', ns), `${ns} retired`).toEqual([]);
    const backup = join(sb, '.contexture/backups', `move-${stamp}`);
    for (const ns of NAMESPACES) {
      expect(readFileSync(join(backup, ns, 'scan'), 'utf8')).toBe(before[ns]);
      expect(readFileSync(join(backup, ns, 'count'), 'utf8')).toBe(`${counts[ns]}\n`);
    }

    t = performance.now();
    const back = await move(sb, ['copy', 'fixture', 'posix']);
    const backMs = performance.now() - t;
    expect([back.code, back.stdout, back.stderr]).toEqual([0, copied(counts), '']);
    configure(sb);
    const recheck = await move(sb, ['check', 'fixture']);
    expect([recheck.code, recheck.stdout, recheck.stderr]).toEqual([0, checked(counts), '']);
    const reretire = await move(sb, ['retire', 'fixture', 'delete']);
    expect([reretire.code, reretire.stderr]).toEqual([0, '']);
    expect(reretire.stdout.split('\n').slice(-2)).toEqual(['retired 82 keys in 5 namespaces, no backup kept', '']);
    for (const ns of NAMESPACES) expect(await listed(sb, 'fixture', ns), `${ns} retired`).toEqual([]);

    expect(await scans(sb, 'posix')).toEqual(before);
    expect(readdirSync(runFolder(sb)), 'the run keeps nothing once retired').toEqual([]);
    pathless(sb, there, check, retire, back, recheck, reretire);
    expect(thereMs, 'the copy into the fixture driver with a 6 MiB value').toBeLessThan(180_000);
    expect(backMs, 'the copy back into posix with a 6 MiB value').toBeLessThan(180_000);

    for (const ns of NAMESPACES) {
      const items: { key: string; value_b64: string }[] = JSON.parse(readFileSync(join(backup, ns, 'scan'), 'utf8')).items;
      await load(sb, ns, items.map((i) => ({ action: 'put', key: i.key, value: unb64(i.value_b64) })), 'fixture');
    }
    expect(await scans(sb, 'fixture')).toEqual(before);
  });

  it('[the-engine-r-mov01] preflight answers the count to copy per namespace and writes nothing: no target store, the source unchanged', async () => {
    const sb = fresh(await snap('base'));
    const before = await scans(sb, 'posix');
    const r = await move(sb, ['preflight', 'posix', 'fixture']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe(`${NAMESPACES.map((ns) => `${ns}: ${COUNT[ns]} keys to copy${ns === 'notebook' ? KEPT : ''}\n`).join('')}ready to copy 81 keys in 5 namespaces\n`);
    expect(existsSync(join(sb, FIXTURE_PLACE)), 'no target store is made').toBe(false);
    expect(await scans(sb, 'posix')).toEqual(before);
  });

  it.each([
    ['blind', 'the dumps differ; the counts differ (source list 20, source scan 20, written 20, target scan 0, target list 0)', Array.from({ length: 20 }, (_, i) => `containers/c${pad(i + 1)}: missing in the target`)],
    ['dropping', 'the dumps differ; the counts differ (source list 20, source scan 20, written 20, target scan 19, target list 19)', ['containers/c01: missing in the target']],
    ['corrupting', 'the dumps differ', ['containers/c01: the value differs']],
    ['adding', 'the dumps differ; the counts differ (source list 20, source scan 20, written 21, target scan 21, target list 21)', ['zz/extra: extra in the target']],
  ] as const)('[the-engine-r-mov01] the %s target fails the verify rc 2, the diagnosis naming each key from the two dumps, the namespaces before it copied', async (plant, why, details) => {
    const sb = fresh(await snap('base'));
    plantDriver(sb, plant, plant, 'fixture', 'store');
    const r = await move(sb, ['copy', 'posix', plant]);
    expect(r.stdout).toBe(`docs: 20 keys copied, dumps equal\nnotebook: 20 keys copied, dumps equal${KEPT}\nrhythm: 0 keys copied, dumps equal\n`);
    refusal(r, 'copy', 2, 'ERR_STORAGE_WRITE', `the copy of namespace 'store' fails: ${why}`, details);
    pathless(sb, r);
  });

  it('[the-engine-r-mov01] a scan blind source (its list holding keys, its scan none) passes the dump compare and fails the counts', async () => {
    const sb = fresh(await snap('base'));
    plantDriver(sb, 'scanblind', 'scanblind', 'posix', 'store');
    const r = await move(sb, ['copy', 'scanblind', 'fixture']);
    refusal(r, 'copy', 2, 'ERR_STORAGE_WRITE', "the copy of namespace 'store' fails: the counts differ (source list 20, source scan 0, written 0, target scan 0, target list 0)");
  });

  it('[the-engine-r-mov01] a wholly blind source (list and scan empty) fails on its storage health reading the store present, before any write', async () => {
    const sb = fresh(await snap('base'));
    plantDriver(sb, 'allblind', 'allblind', 'posix', 'store');
    const r = await move(sb, ['copy', 'allblind', 'fixture']);
    expect(r.stdout).toBe('');
    refusal(r, 'copy', 2, 'ERR_STORAGE_READ', 'the source lists no key of a namespace whose store its storage health reads present, so it cannot be read whole', ['store']);
    expect(existsSync(join(sb, FIXTURE_PLACE))).toBe(false);
  });

  it('[the-engine-r-mov01] a target already holding keys refuses rc 1 ERR_ENTITY_EXISTS naming each namespace\'s count, nothing written', async () => {
    const sb = fresh(await snap('base'));
    await load(sb, 'docs', [{ action: 'put', key: 'workspace/old', value: 'old\n' }], 'fixture');
    await load(sb, 'unit', [{ action: 'put', key: 'u9/state', value: 'old\n' }, { action: 'put', key: 'u9/backlog', value: 'old\n' }], 'fixture');
    const r = await move(sb, ['copy', 'posix', 'fixture']);
    expect(r.stdout).toBe('');
    refusal(r, 'copy', 1, 'ERR_ENTITY_EXISTS', 'the target already holds keys and a move never merges, counted below', ['docs: 1 keys', 'unit: 2 keys']);
    expect(await listed(sb, 'fixture', 'store')).toEqual([]);
    expect(await listed(sb, 'fixture', 'docs')).toEqual(['workspace/old']);
  });

  it('[the-engine-r-mov01] a source key outside the core key rule and one outside the document rules refuse rc 1, each named on its own line', async () => {
    const sb = fresh(await snap('base'));
    await load(sb, 'unit', [{ action: 'put', key: 'u1/other', value: 'x\n' }]);
    plantDriver(sb, 'listing', 'listing', 'posix', 'docs');
    const r = await move(sb, ['preflight', 'listing', 'fixture']);
    expect(r.stdout).toBe('');
    refusal(r, 'preflight', 1, 'ERR_INVALID_ARGUMENT', 'the source holds keys the move cannot carry, named below; rename or remove them and run again', [
      "docs: 'zz/Bad Key' is outside the key rule",
      "unit: 'u1/other' is outside the namespace's document rules",
    ]);
  });

  it('[the-engine-r-mov01, the-engine-r-lf7vr] a posix source holding refused keys refuses rc 1 by counts, each namespace pointing to its sweep or to the human\'s own act; a killed writer\'s temp is only noted', async () => {
    const sb = fresh(await snap('base'));
    put(join(sb, RECORD_ROOT, 'u1', 'bad name.md'), 'x\n');
    put(join(sb, STORE_ROOT, 'containers', 'bad name'), 'x\n');
    put(join(sb, DOCS_ROOT, 'workspace', 'bad name.md'), 'x\n');
    put(join(sb, STORE_ROOT, 'containers', '.c05Ab12Cd'), 'half\n');
    const r = await move(sb, ['preflight', 'posix', 'fixture']);
    expect(r.stdout).toBe('');
    refusal(r, 'preflight', 1, 'ERR_INVALID_ARGUMENT', "the source's posix store holds keys the move cannot carry, counted below; clear them and run again", [
      "docs: refused keys 1, keys outside the document rules 0; no sweep serves this namespace, so clearing them is the human's own act",
      'store: refused keys 1, keys outside the document rules 0; preview the sweep with ctx store check --leftovers --sweep --dry-run',
      'unit: refused keys 1, keys outside the document rules 0; preview the sweep with ctx unit migrate --sweep --dry-run --all',
    ]);
    expect(r.stderr).toContain("store-move preflight: note: store: the source's posix store also holds remnants 1 (5 bytes) beside its records; the move leaves them in place\n");
    pathless(sb, r);
  });

  it('[the-engine-r-mov01] a killed writer\'s temp in an empty suffix namespace is never copied', async () => {
    const sb = fresh(await snap('base'));
    put(join(sb, STORE_ROOT, 'containers', '.c05Ab12Cd'), 'half\n');
    const r = await move(sb, ['copy', 'posix', 'fixture']);
    expect([r.code, r.stdout]).toEqual([0, copied(COUNT)]);
    expect(await listed(sb, 'fixture', 'store')).toEqual(SEED.store.map((a) => a.key));
  });

  it('[the-engine-r-mov01] a namespace named like the preflight\'s own findings (blind, keys, left, say, target) preflights and copies as any other', async () => {
    const sb = fresh(await snap('base'));
    const names = ['blind', 'keys', 'left', 'say', 'target'];
    for (const ns of names) {
      dataFile(sb, 'modules', ns, 'key: <a>\n');
      await load(sb, ns, [{ action: 'put', key: 'a1', value: `${ns}\n` }]);
    }
    const all = [...NAMESPACES, ...names].sort();
    const n = (ns: string): number => (names.includes(ns) ? 1 : COUNT[ns as Namespace]);
    const keptBy = (ns: string): string => (ns === 'notebook' ? KEPT : '');
    const pre = await move(sb, ['preflight', 'posix', 'fixture']);
    expect([pre.code, pre.stdout, pre.stderr]).toEqual([0, `${all.map((ns) => `${ns}: ${n(ns)} keys to copy${keptBy(ns)}\n`).join('')}ready to copy 86 keys in 10 namespaces\n`, '']);
    const r = await move(sb, ['copy', 'posix', 'fixture']);
    expect([r.code, r.stdout, r.stderr]).toEqual([0, `${all.map((ns) => `${ns}: ${n(ns)} keys copied, dumps equal${keptBy(ns)}\n`).join('')}copied 86 keys in 10 namespaces\n`, '']);
  });

  it.each([
    [{ CTX_STORAGE_CUSTOM_PATH: 'elsewhere' }, 'CTX_STORAGE_CUSTOM_PATH'],
    [{ CTX_STORAGE_DRIVER: 'fixture', CTX_STORAGE_MOVE: '1' }, 'CTX_STORAGE_DRIVER'],
  ])('[the-engine-r-mov01] a storage variable other than the token refuses every command rc 1, named, before any read', async (env, name) => {
    const sb = fresh(await snap('base'));
    for (const args of [['preflight', 'posix', 'fixture'], ['copy', 'posix', 'fixture'], ['check', 'posix'], ['unwind', 'fixture'], ['retire', 'posix', 'delete']]) {
      refusal(await move(sb, args, env), args[0], 1, 'ERR_INVALID_ARGUMENT',
        `the environment sets ${name}; a storage variable other than the move's token can point a driver elsewhere, so unset it and run again`);
    }
    expect(existsSync(join(sb, FIXTURE_PLACE))).toBe(false);
  });

  it('[the-engine-r-mov01, the-engine-r-cj0ey] a namespace listing that leaves a module out refuses rc 2 quoting the reader\'s first reason', async () => {
    const sb = fresh(await snap('base'));
    dataFile(sb, 'modules', 'broken', 'key: <a>\nbogus: x\n');
    const r = await move(sb, ['copy', 'posix', 'fixture']);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toMatch(/^store-move copy: error: the namespace listing left a module out: .*bogus.* \(ERR_STORAGE_READ\)\n$/);
  });

  it('[the-engine-r-mov01] check catches a source write that slipped in after the copy, naming the key', async () => {
    const sb = fresh(await snap('base'));
    expect((await move(sb, ['copy', 'posix', 'fixture'])).code).toBe(0);
    await load(sb, 'store', [{ action: 'put', key: 'containers/late', value: 'late\n' }]);
    configure(sb, 'fixture');
    const r = await move(sb, ['check', 'posix']);
    expect(r.stdout).toBe(`docs: 20 keys, dumps equal through the configured driver\nnotebook: 20 keys, dumps equal through the configured driver${KEPT}\nrhythm: 0 keys, dumps equal through the configured driver\n`);
    refusal(r, 'check', 2, 'ERR_STORAGE_WRITE',
      "the check of namespace 'store' fails: the dumps differ; the counts differ (source list 21, source scan 21, copied 20, configured driver scan 20, configured driver list 20)",
      ['containers/late: missing in the target']);
  });

  it('[the-engine-r-mov01] check catches a target the configured driver resolves elsewhere, and refuses while the configured driver is still the source', async () => {
    const sb = fresh(await snap('base'));
    expect((await move(sb, ['copy', 'posix', 'fixture'])).code).toBe(0);
    refusal(await move(sb, ['check', 'posix']), 'check', 1, 'ERR_INVALID_ARGUMENT', "the configured driver is still the source 'posix'; switch the storage driver before the check");
    configure(sb, 'fixture', '.contexture/tmp/elsewhere');
    const r = await move(sb, ['check', 'posix']);
    expect(r.stdout).toBe('');
    expect(r.code).toBe(2);
    expect(r.stderr.split('\n')[0]).toBe(
      "store-move check: error: the check of namespace 'docs' fails: the dumps differ; the counts differ (source list 20, source scan 20, copied 20, configured driver scan 0, configured driver list 0) (ERR_STORAGE_WRITE)");
    expect(r.stderr.split('\n').filter((l) => l.endsWith(': missing in the target'))).toHaveLength(20);
  });

  it('[the-engine-r-mov01] once the check passes the unwind refuses, and a retire given the run\'s stamp writes into that one backup beside what the run already put there, a rerun in the same run writing it again', { timeout: 300_000 }, async () => {
    const sb = fresh(await snap('base'));
    expect((await move(sb, ['copy', 'posix', 'fixture'])).code).toBe(0);
    configure(sb, 'fixture');
    expect((await move(sb, ['check', 'posix'])).code).toBe(0);
    refusal(await move(sb, ['unwind', 'fixture']), 'unwind', 1, 'ERR_INVALID_ARGUMENT', "this run holds a passed check of the source 'posix', so the configured driver holds the record; finish the old copy step with store-move retire instead");
    const stamp = '20261126-101010-4242';
    const bk = join(sb, `.contexture/backups/move-${stamp}`);
    put(join(bk, '@other/kept'), 'a part the run backed up first\n');
    put(join(bk, 'unit/scan'), 'a partial scan a stopped retire left\n');
    const r = await move(sb, ['retire', 'posix', 'backup', stamp]);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n').slice(-2)).toEqual([`retired 81 keys in 5 namespaces, backup stamped ${stamp}`, '']);
    expect(readFileSync(join(bk, '@other/kept'), 'utf8')).toBe('a part the run backed up first\n');
    expect(readFileSync(join(bk, 'unit/count'), 'utf8')).toBe('21\n');
    expect(readFileSync(join(bk, 'unit/scan'), 'utf8')).toContain('"namespace":"unit"');
    expect(readdirSync(join(sb, '.contexture/backups'))).toEqual([`move-${stamp}`]);
    for (const ns of NAMESPACES) expect(await listed(sb, 'posix', ns), `${ns} retired`).toEqual([]);
  });

  it('[the-engine-r-mov01] check and retire refuse a run that holds no copy or no passed check', async () => {
    const sb = fresh(await snap('base'));
    configure(sb, 'fixture');
    refusal(await move(sb, ['check', 'posix']), 'check', 1, 'ERR_INVALID_ARGUMENT', "this run holds no copy from 'posix'; run store-move copy in the same run first");
    refusal(await move(sb, ['retire', 'posix', 'backup']), 'retire', 1, 'ERR_INVALID_ARGUMENT', "this run holds no passed check of the source 'posix'; run store-move check first");
    expect(await listed(sb, 'posix', 'unit')).toHaveLength(21);
  });

  it('[the-engine-r-mov01] unwind deletes exactly the keys the run wrote, sparing a key it did not write, and refuses a driver that is not the run\'s target', async () => {
    const sb = fresh(await snap('base'));
    expect((await move(sb, ['copy', 'posix', 'fixture'])).code).toBe(0);
    await load(sb, 'unit', [{ action: 'put', key: 'zz/kept', value: 'mine\n' }], 'fixture');
    refusal(await move(sb, ['unwind', 'posix']), 'unwind', 1, 'ERR_INVALID_ARGUMENT', "this run wrote into 'fixture', not 'posix'; unwind the run's own target");
    expect(await listed(sb, 'posix', 'unit')).toHaveLength(21);
    const r = await move(sb, ['unwind', 'fixture']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout).toBe(`${NAMESPACES.map((ns) => `${ns}: ${COUNT[ns]} keys unwound\n`).join('')}unwound 81 keys in 5 namespaces\n`);
    for (const ns of ['docs', 'notebook', 'store']) expect(await listed(sb, 'fixture', ns)).toEqual([]);
    expect(await listed(sb, 'fixture', 'unit')).toEqual(['zz/kept']);
    expect((await move(sb, ['unwind', 'fixture'])).stdout).toBe('unwound 0 keys in 0 namespaces\n');
    expect(await scans(sb, 'posix')).toEqual(await scans(fresh(await snap('base')), 'posix'));
  });

  it('[the-engine-r-mov01] a refused batch stops the copy rc 2 naming the namespace and the keys written so far, and the unwind leaves every target namespace listing no key', async () => {
    const sb = fresh(await snap('wide'));
    plantDriver(sb, 'refusing', 'refusing', 'fixture', 'store');
    const r = await move(sb, ['copy', 'posix', 'refusing']);
    expect(r.stdout).toBe(`docs: 20 keys copied, dumps equal\nnotebook: 20 keys copied, dumps equal${KEPT}\nrhythm: 0 keys copied, dumps equal\n`);
    refusal(r, 'copy', 2, 'ERR_STORAGE_WRITE', "copying namespace 'store' stopped after 21 of 222 keys were written: the planted refusal");
    expect(await listed(sb, 'fixture', 'store')).toHaveLength(21);
    const u = await move(sb, ['unwind', 'refusing']);
    expect([u.code, u.stdout, u.stderr]).toEqual([0, 'docs: 20 keys unwound\nnotebook: 20 keys unwound\nrhythm: 0 keys unwound\nstore: 21 keys unwound\nunit: 0 keys unwound\nunwound 61 keys in 5 namespaces\n', '']);
    for (const ns of NAMESPACES) expect(await listed(sb, 'fixture', ns), ns).toEqual([]);
  });

  it('[the-engine-r-mov01] the copy writes in batches of at most 200 actions and 8 MiB of values, a value that does not fit opening its own batch', async () => {
    const sb = fresh(await snap('wide'));
    const dir = plantDriver(sb, 'counting', 'counting', 'fixture', 'store');
    const r = await move(sb, ['copy', 'posix', 'counting']);
    expect(r.code).toBe(2);
    const log = readFileSync(join(dir, 'log'), 'utf8').trim().split('\n').map((l) => l.split(' ').map(Number));
    expect(log.map(([n]) => n)).toEqual([21, 200, 1]);
    for (const [n, b] of log) expect(n === 1 || b <= 8 * MIB, `a batch of ${n} actions holds ${b} bytes`).toBe(true);
    expect(log[0][1]).toBeGreaterThan(5 * MIB);
    expect(log[1][1]).toBeGreaterThan(4 * MIB);
  });

  it('[the-engine-r-mov01] the run folder exported as CTX_SCRATCH_ROOT keeps the written keys across commands: an unwind in another run folder finds nothing, in the run\'s own it empties the target', async () => {
    const sb = fresh(await snap('base'));
    const run = sandbox('move-run');
    const other = sandbox('move-other');
    expect((await move(sb, ['copy', 'posix', 'fixture'], { CTX_SCRATCH_ROOT: run })).code).toBe(0);
    expect(readdirSync(run).sort()).toEqual([...NAMESPACES.map((ns) => `copied.${ns}`), 'move', ...NAMESPACES.map((ns) => `written.${ns}`)].sort());
    expect(readFileSync(join(run, 'written.docs'), 'utf8')).toBe(SEED.docs.map((a) => `${a.key}\n`).join(''));
    expect((await move(sb, ['unwind', 'fixture'], { CTX_SCRATCH_ROOT: other })).stdout).toBe('unwound 0 keys in 0 namespaces\n');
    expect(await listed(sb, 'fixture', 'docs')).toHaveLength(20);
    expect((await move(sb, ['unwind', 'fixture'], { CTX_SCRATCH_ROOT: run })).stdout).toContain('unwound 81 keys in 5 namespaces\n');
    for (const ns of NAMESPACES) expect(await listed(sb, 'fixture', ns)).toEqual([]);
  });

  it('[the-engine-r-mov01, the-engine-r-mvf01] under a held freeze the copy refuses without the token and the whole move runs with it: copy, check, and retire', async () => {
    const sb = fresh(await snap('base'));
    const release = holdMove(sb, 'fixture', 'live', 'posix');
    try {
      const no = await move(sb, ['copy', 'posix', 'fixture']);
      expect(no.stdout).toBe('');
      refusal(no, 'copy', 2, 'ERR_STORAGE_WRITE', "copying namespace 'docs' stopped after 0 of 20 keys were written: storage is being moved to another driver; retry after the move ends");
      expect((await move(sb, ['unwind', 'fixture'], moveToken())).code).toBe(0);
      const r = await move(sb, ['copy', 'posix', 'fixture'], moveToken());
      expect([r.code, r.stdout]).toEqual([0, copied(COUNT)]);
      configure(sb, 'fixture');
      expect((await move(sb, ['check', 'posix'], moveToken())).code).toBe(0);
      const retire = await move(sb, ['retire', 'posix', 'delete'], moveToken());
      expect([retire.code, retire.stderr]).toEqual([0, '']);
      for (const ns of NAMESPACES) expect(await listed(sb, 'posix', ns)).toEqual([]);
      expect(await listed(sb, 'fixture', 'unit')).toHaveLength(21);
    } finally {
      release();
    }
  });

  it.each([['SIGHUP', 129], ['SIGINT', 130], ['SIGTERM', 143]] as const)('[the-engine-r-mov01] a %s stops the batch in flight at once, removes the work folder, and keeps the written keys for the unwind, its caller holding stdin open', async (sig, code) => {
    const sb = fresh(await snap('base'));
    const dir = plantDriver(sb, 'hanging', 'hanging', 'fixture', 'docs');
    holdMove(sb, 'hanging', 'live', 'posix');
    const run = launch(engine(sb), ['copy', 'posix', 'hanging'], { cwd: sb, input: null, env: { CTX_ROOT: sb, ...moveToken() }, timeout: 60_000 });
    expect(await waitFor(() => existsSync(join(dir, 'pid')), 30_000)).toBe(true);
    const pid = Number(readFileSync(join(dir, 'pid'), 'utf8'));
    run.signal(sig);
    const r = await run.result;
    expect([r.code, r.stdout]).toEqual([code, '']);
    // the signal's stop is immediate in process; the wait's bound is load safe, and the 60 s
    // exec bound above is the hang guard
    expect(await waitFor(() => !alive(pid), 30_000), 'the batch in flight is stopped').toBe(true);
    expect(readdirSync(runFolder(sb)).filter((n) => n.startsWith('work.'))).toEqual([]);
    expect(readFileSync(join(runFolder(sb), 'written.docs'), 'utf8')).toBe(SEED.docs.map((a) => `${a.key}\n`).join(''));
  });

  it('[the-engine-r-mov01] arguments: a command, its drivers, and the retire answer are checked rc 1 before anything is read', async () => {
    const sb = fresh(await snap('base'));
    const cases: [string[], string, string][] = [
      [[], 'store-move', 'takes a command: preflight, copy, check, unwind, or retire'],
      [['move', 'a', 'b'], 'store-move', "unknown command 'move' (preflight, copy, check, unwind, or retire)"],
      [['copy', 'posix'], 'store-move copy', 'takes <source> <target>'],
      [['check'], 'store-move check', 'takes <source>'],
      [['unwind', 'a', 'b'], 'store-move unwind', 'takes <target>'],
      [['retire', 'posix'], 'store-move retire', 'takes <source> <backup|delete> [<stamp>] [--rescan]'],
      [['retire', 'posix', 'keep'], 'store-move retire', "the answer is backup or delete, not 'keep'"],
      [['retire', 'posix', 'delete', '20261126-101010-7', '--rescan'], 'store-move retire', '--rescan retires a source no passed check covers, so it keeps a backup: the answer is backup'],
      [['retire', 'posix', 'backup', 'soon'], 'store-move retire', "malformed stamp 'soon' (YYYYmmdd-HHMMSS-<pid>)"],
      [['retire', 'posix', 'backup', '20261126-101010-0'], 'store-move retire', "malformed stamp '20261126-101010-0' (YYYYmmdd-HHMMSS-<pid>)"],
      [['copy', 'posix', '../x'], 'store-move copy', "malformed driver name '../x'"],
      [['preflight', 'posix', 'posix'], 'store-move preflight', "the source and the target are both 'posix'"],
    ];
    for (const [args, label, message] of cases) {
      const r = await move(sb, args);
      expect([r.code, r.stdout, r.stderr], args.join(' ')).toEqual([1, '', `${label}: error: ${message} (ERR_INVALID_ARGUMENT)\n`]);
    }
    const r = await move(sb, ['copy', 'posix', 'nosuch']);
    expect([r.code, r.stdout]).toEqual([2, '']);
    expect(r.stderr).toMatch(/^store-move copy: error: the storage driver 'nosuch' cannot be used: [^/]* \(ERR_DRIVER_NOT_FOUND\)\n$/);
  });
});
