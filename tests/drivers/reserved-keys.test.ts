import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { dataFile } from '../support/data-file';
import { lockPath, moveMarker, placed } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { fileKey } from '../support/keys';
import { holdMove, moveToken } from '../support/locks';
import { caseSkip, CASE_SKIP_REASONS, fixtureOnly } from '../support/posix';
import { ALL_DRIVERS, FIXTURE_DRIVER_REASON, FIXTURE_SELECTED, type Driver, stage } from '../support/stage';
import { type Action, listAnswer, store } from '../support/store';
import { put } from '../support/tree';
import { answer, refused } from '../support/wire';

const { describe: fixtureDescribe, it: fixtureIt } = fixtureOnly(FIXTURE_SELECTED, FIXTURE_DRIVER_REASON);

// the namespace every case writes: a declared root, a suffix, and keys of any depth, so a key's
// last segment is a file name before the suffix and every other segment a folder name
const NS = 'winkeys';
const ROOT_DIR = 'winkeys-root';
const DATA = `root: ${ROOT_DIR}\nsuffix: .md\nkey: <p...>\n`;

const NAMES = ['con', 'prn', 'aux', 'nul', ...Array.from({ length: 10 }, (_, i) => `com${i}`), ...Array.from({ length: 10 }, (_, i) => `lpt${i}`)];
const mixed = (s: string): string => [...s].map((c, i) => (i % 2 === 0 ? c.toUpperCase() : c)).join('');
const NEIGHBORS = ['console', 'nul2', 'comx', 'com10', 'lpt', 'lpt10', 'com', 'auxiliary', 'x.con', 'con_', 'con-1', 'prn9'];

const why = (key: string, segment: string): string =>
  `key '${key}' holds segment '${segment}', which Windows cannot store as a file name (a reserved device name or a trailing dot)`;

function staged(driver: Driver, label: string): string {
  const sb = stage(driver, label);
  dataFile(sb, 'modules', NS, DATA);
  return sb;
}

// planted: a key stored before the rule, written where the driver keeps it, as an older engine left it
function planted(sb: string, driver: Driver, key: string, value: string): void {
  put(join(sb, placed(driver, ROOT_DIR), `${key}.md`), value);
}

const files = (sb: string, driver: Driver): string[] => {
  const root = join(sb, placed(driver, ROOT_DIR));
  return existsSync(root) ? readdirSync(root, { recursive: true }).map(String).map(fileKey).sort() : [];
};

const rsv = (sb: string, args: readonly string[], input: string | Buffer = ''): Promise<Run> =>
  exec(join(sb, '.contexture/storage/scripts/driver-resolver'), args, { cwd: sb, input, env: { CTX_ROOT: sb } });

for (const driver of ALL_DRIVERS) {
  const d = driver === 'fixture' ? fixtureDescribe : describe;
  const i = driver === 'fixture' ? fixtureIt : it;
  d(`keys Windows cannot store as file names on ${driver}`, { concurrent: true }, () => {
    i.for(NAMES)(
      '[the-engine-r-kvr01] store.put refuses a new key whose segment is %s in lower, upper, and mixed case, before a suffix, and as a middle segment, rc 1 naming the segment and writing nothing',
      async (name) => {
        const sb = staged(driver, `reserved-${name}`);
        const s = store(sb, driver);
        const keys: [string, string][] = [
          [`n/${name}`, name],
          [`n/${name.toUpperCase()}`, name.toUpperCase()],
          [`n/${mixed(name)}`, mixed(name)],
          [`n/${mixed(name)}.txt`, `${mixed(name)}.txt`],
          [`n/${name}/x`, name],
        ];
        for (const [key, segment] of keys) refused(await s.put(NS, key, 'v\n'), 'store.put', 1, 'ERR_INVALID_ARGUMENT', why(key, segment));
        expect(await s.list(NS)).toMatchObject({ code: 0, stdout: listAnswer(NS, []) });
        expect(files(sb, driver), 'nothing written').toEqual([]);
      },
    );

    i('[the-engine-r-kvr01] store.put refuses a new segment ending in a dot, last or in the middle, and a reserved name with a suffix in the middle', async () => {
      const sb = staged(driver, 'reserved-dot');
      const s = store(sb, driver);
      for (const [key, segment] of [
        ['t/note.', 'note.'],
        ['t/v1.2./x', 'v1.2.'],
        ['t/a..', 'a..'],
        ['t/AUX.log/x', 'AUX.log'],
      ] as const) {
        refused(await s.put(NS, key, 'v\n'), 'store.put', 1, 'ERR_INVALID_ARGUMENT', why(key, segment));
      }
      expect(files(sb, driver), 'nothing written').toEqual([]);
    });

    i('[the-engine-r-kvr01] the neighbors of the reserved names pass: each is written, read back, and listed', async () => {
      const sb = staged(driver, 'reserved-neighbors');
      const s = store(sb, driver);
      for (const n of NEIGHBORS) answer(await s.put(NS, `n/${n}`, `${n}\n`), 'store.put');
      for (const n of NEIGHBORS) expect((await s.get(NS, `n/${n}`)).stdout).toBe(`${n}\n`);
      expect((await s.list(NS)).stdout).toBe(listAnswer(NS, NEIGHBORS.map((n) => `n/${n}`).sort()));
    });

    i('[the-engine-r-kvr01] store.batch refuses a put action holding a new reserved segment with its action line, rc 1, and writes none of its actions', async () => {
      const sb = staged(driver, 'reserved-batch');
      const s = store(sb, driver);
      const actions: Action[] = [
        { action: 'put', key: 'ok/a', value: 'a\n' },
        { action: 'put', key: 'b/Com7.md', value: 'b\n' },
      ];
      refused(await s.batch(NS, actions), 'store.batch', 1, 'ERR_INVALID_ARGUMENT', `action 2 (put 'b/Com7.md'): ${why('b/Com7.md', 'Com7.md')}`);
      refused(await s.batch(NS, [{ action: 'put', key: 'ok/a', value: 'a\n' }, { action: 'put', key: 'c/trail./x', value: 'c\n' }]), 'store.batch', 1, 'ERR_INVALID_ARGUMENT', `action 2 (put 'c/trail./x'): ${why('c/trail./x', 'trail.')}`);
      expect(files(sb, driver), 'nothing written').toEqual([]);
    });

    i('[the-engine-r-kvr01] through the resolver the refusal reads the same line, and a stored reserved key still writes', async () => {
      const sb = staged(driver, 'reserved-resolver');
      planted(sb, driver, 'old/prn', 'old\n');
      refused(await rsv(sb, ['store.put', NS, 'new/PRN'], 'v\n'), 'store.put', 1, 'ERR_INVALID_ARGUMENT', why('new/PRN', 'PRN'));
      answer(await rsv(sb, ['store.put', NS, 'old/prn'], 'new\n'), 'store.put');
      expect(readFileSync(join(sb, placed(driver, ROOT_DIR), 'old/prn.md'), 'utf8')).toBe('new\n');
      refused(await rsv(sb, ['store.batch', NS], `action=put\nkey=new/lpt3\nvalue_b64=eA==\n`), 'store.batch', 1, 'ERR_INVALID_ARGUMENT', `action 1 (put 'new/lpt3'): ${why('new/lpt3', 'lpt3')}`);
    });

    i('[the-engine-r-kvr01] a stored reserved key stays readable, listable, scannable, writable by put and batch, and deletable, and a new key under a stored reserved folder writes', async () => {
      const sb = staged(driver, 'reserved-stored');
      const s = store(sb, driver);
      planted(sb, driver, 'old/con', 'c\n');
      planted(sb, driver, 'old/nul.txt', 'n\n');
      planted(sb, driver, 'old/Lpt1/state', 's\n');
      const stored = ['old/Lpt1/state', 'old/con', 'old/nul.txt'];

      expect((await s.list(NS)).stdout).toBe(listAnswer(NS, stored));
      expect((await s.get(NS, 'old/con')).stdout).toBe('c\n');
      expect(answer(await s.scan(NS), 'store.scan').items.map((i: { key: string }) => i.key)).toEqual(stored);

      answer(await s.put(NS, 'old/con', 'c2\n'), 'store.put');
      answer(await s.put(NS, 'old/Lpt1/single', 'one\n'), 'store.put');
      answer(await s.batch(NS, [
        { action: 'put', key: 'old/nul.txt', value: 'n2\n' },
        { action: 'put', key: 'old/Lpt1/journal', value: 'j\n' },
      ]), 'store.batch');
      expect((await s.get(NS, 'old/con')).stdout).toBe('c2\n');
      expect((await s.get(NS, 'old/nul.txt')).stdout).toBe('n2\n');
      expect((await s.list(NS, 'old/Lpt1/')).stdout).toBe(listAnswer(NS, ['old/Lpt1/journal', 'old/Lpt1/single', 'old/Lpt1/state']));

      answer(await s.batch(NS, [
        { action: 'delete', key: 'old/Lpt1/journal' },
        { action: 'delete', key: 'old/Lpt1/single' },
        { action: 'delete', key: 'old/Lpt1/state' },
        { action: 'put', key: 'old/Lpt1/again', value: 'a\n' },
      ]), 'store.batch');
      expect((await s.list(NS, 'old/Lpt1/')).stdout).toBe(listAnswer(NS, ['old/Lpt1/again']));

      answer(await s.del(NS, 'old/con'), 'store.delete');
      refused(await s.put(NS, 'old/con', 'back\n'), 'store.put', 1, 'ERR_INVALID_ARGUMENT', why('old/con', 'con'));
      expect((await s.list(NS)).stdout).toBe(listAnswer(NS, ['old/Lpt1/again', 'old/nul.txt']));
    });

    // NTFS strips a trailing dot from a path, so the key cannot exist there: the stored behavior
    // is proved on the hosts that can hold it and skipped by name on Windows
    const { it: trailingIt } = caseSkip(CASE_SKIP_REASONS.trailingDot);
    trailingIt('[the-engine-r-kvr01] a stored trailing-dot key stays readable, listable, writable and deletable', async () => {
      const sb = staged(driver, 'reserved-stored-dot');
      const s = store(sb, driver);
      planted(sb, driver, 'old/trail./x', 't\n');
      expect((await s.list(NS)).stdout).toBe(listAnswer(NS, ['old/trail./x']));
      expect((await s.get(NS, 'old/trail./x')).stdout).toBe('t\n');
      answer(await s.put(NS, 'old/trail./x', 't2\n'), 'store.put');
      expect((await s.get(NS, 'old/trail./x')).stdout).toBe('t2\n');
      answer(await s.del(NS, 'old/trail./x'), 'store.delete');
      expect((await s.list(NS)).stdout).toBe(listAnswer(NS, []));
    });

    i('[the-engine-r-kvr01] a batch writes a new key below a stored reserved folder it never listed, while a new reserved run below or beside that folder refuses', async () => {
      const sb = staged(driver, 'reserved-spelling');
      const s = store(sb, driver);
      planted(sb, driver, 'u/aux/state', 's\n');
      answer(await s.batch(NS, [{ action: 'put', key: 'u/aux/lanes/l/recipe', value: 'r\n' }]), 'store.batch');
      refused(await s.batch(NS, [{ action: 'put', key: 'u/aux/nul/x', value: 'x\n' }]), 'store.batch', 1, 'ERR_INVALID_ARGUMENT', `action 1 (put 'u/aux/nul/x'): ${why('u/aux/nul/x', 'nul')}`);
      refused(await s.put(NS, 'v/aux/state', 's\n'), 'store.put', 1, 'ERR_INVALID_ARGUMENT', why('v/aux/state', 'aux'));
    });
  });
}

describe('the storage move carries stored reserved keys', { concurrent: true }, () => {
  const engine = (sb: string) => join(sb, '.contexture/storage/scripts/store-move');
  const configure = (sb: string, driver?: string): void => writeFileSync(join(sb, '.contexture/config'), driver ? `storage.driver: ${driver}\n` : '');

  // move: one engine command under the freeze the installer holds, carrying the holder's token
  async function move(sb: string, args: readonly string[], target: string, source: string): Promise<Run> {
    const release = holdMove(sb, target, 'live', source);
    try {
      return await exec(engine(sb), args, { cwd: sb, env: { CTX_ROOT: sb, ...moveToken() }, timeout: 300_000 });
    } finally {
      release();
    }
  }

  const scan = async (sb: string, driver: string): Promise<string> => {
    const r = await rsv(sb, [`--driver=${driver}`, 'store.scan', NS]);
    expect([r.code, r.stderr]).toEqual([0, '']);
    return r.stdout;
  };

  fixtureIt('[the-engine-r-kvr01, the-engine-r-mov01] a stored reserved key moves from posix to the fixture driver and back byte equal, the move\'s own writes passing the rule', { timeout: 600_000 }, async () => {
    const sb = stage('fixture', 'reserved-move');
    dataFile(sb, 'modules', NS, DATA);
    configure(sb);
    planted(sb, 'posix', 'm/con', 'c\n');
    planted(sb, 'posix', 'm/Aux/state', 'a\n');
    planted(sb, 'posix', 'm/plain', 'p\n');
    const before = await scan(sb, 'posix');
    expect(JSON.parse(before).items.map((i: { key: string }) => i.key)).toEqual(['m/Aux/state', 'm/con', 'm/plain']);

    const there = await move(sb, ['copy', 'posix', 'fixture'], 'fixture', 'posix');
    expect([there.code, there.stderr], there.stdout).toEqual([0, '']);
    configure(sb, 'fixture');
    expect((await move(sb, ['check', 'posix'], 'fixture', 'posix')).code).toBe(0);
    expect((await move(sb, ['retire', 'posix', 'delete'], 'fixture', 'posix')).code).toBe(0);
    expect(await scan(sb, 'fixture')).toBe(before);
    expect(files(sb, 'posix'), 'the old copy retired').toEqual([]);

    const back = await move(sb, ['copy', 'fixture', 'posix'], 'posix', 'fixture');
    expect([back.code, back.stderr], back.stdout).toEqual([0, '']);
    configure(sb);
    expect((await move(sb, ['check', 'fixture'], 'posix', 'fixture')).code).toBe(0);
    expect((await move(sb, ['retire', 'fixture', 'delete'], 'posix', 'fixture')).code).toBe(0);
    expect(await scan(sb, 'posix')).toBe(before);
    expect(files(sb, 'fixture')).toEqual([]);
  });

  async function moveSkip(driver: 'posix' | 'fixture'): Promise<void> {
    const other = driver === 'posix' ? 'fixture' : 'posix';
    const sb = stage('fixture', `reserved-skip-${driver}`);
    dataFile(sb, 'modules', NS, DATA);
    const refusedNew = async (env: Record<string, string>): Promise<void> =>
      refused(await store(sb, driver, env).put(NS, 'k/nul', 'v\n'), 'store.put', 1, 'ERR_INVALID_ARGUMENT', why('k/nul', 'nul'));
    await refusedNew(moveToken());
    const dead = holdMove(sb, driver, 'dead', other);
    try {
      await refusedNew({ CTX_STORAGE_MOVE: readFileSync(join(lockPath(sb, moveMarker()), 'pid'), 'utf8').trim() });
    } finally {
      dead();
    }
    const elsewhere = holdMove(sb, other, 'live', driver);
    try {
      await refusedNew(moveToken());
    } finally {
      elsewhere();
    }
    const release = holdMove(sb, driver, 'live', other);
    try {
      await refusedNew({ CTX_STORAGE_MOVE: '1' });
      answer(await store(sb, driver, moveToken()).put(NS, 'k/nul', 'v\n'), 'store.put');
      answer(await store(sb, driver, moveToken()).batch(NS, [{ action: 'put', key: 'k/Com3/x', value: 'x\n' }]), 'store.batch');
    } finally {
      release();
    }
    expect(files(sb, driver)).toEqual(['k', 'k/Com3', 'k/Com3/x.md', 'k/nul.md']);
  }

  it('[the-engine-r-kvr01] the move\'s skip on posix needs a live holder\'s token toward that driver: no marker, a dead holder\'s token, another token, or a marker naming the other driver refuses the new reserved key', () => moveSkip('posix'));

  fixtureIt('[the-engine-r-kvr01] the move\'s skip on fixture needs a live holder\'s token toward that driver: no marker, a dead holder\'s token, another token, or a marker naming the other driver refuses the new reserved key', () => moveSkip('fixture'));
});
