import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { beforeAll, describe, expect, it } from 'vitest';
import { driverPath } from '@support/driver';
import { launch } from '@support/exec';
import { holdMove } from '@support/locks';
import { sandbox } from '@support/sandbox';
import type { Driver } from '@support/stage';
import { fresh } from '@support/snapshot';
import { store } from '@support/store';
import { docs, putDocs, stageSeed } from '../support/corpus';
import { fixture } from '../support/edit';
import { CTX } from '@support/ctx';

const BARRIER_CARD = '{"driver":"barrier","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a substring"}],"optional":["store"]}';

// the batch barrier: a blocking extension driver holds the first store.batch until the test
// writes the release file, forwarding the same args and stdin to the real posix driver, so
// writer one has read and waits at its commit; writer two's batch (and writer one's retry)
// pass, and the conflict is deterministic
const barrier = (sb: string): { hold: string; release: () => void } => {
  const dir = sandbox('write-race-barrier');
  const hold = join(dir, 'hold');
  const release = join(dir, 'release');
  const real = driverPath(sb, 'posix');
  const ext = join(sb, '.contexture/extensions/storage/drivers/barrier');
  mkdirSync(ext, { recursive: true });
  writeFileSync(join(ext, 'driver'), [
    '#!/bin/sh',
    'case "$1" in',
    `  capability) printf '%s\\n' '${BARRIER_CARD}'; exit 0 ;;`,
    '  store.batch|record.batch)',
    `    if [ ! -e "${hold}" ]; then`,
    `      : > "${hold}"`,
    '      n=0',
    `      while [ ! -e "${release}" ] && [ "$n" -lt 600 ]; do sleep 0.1; n=$((n + 1)); done`,
    '    fi',
    '    ;;',
    'esac',
    `exec "${real}" "$@"`,
    '',
  ].join('\n'), { mode: 0o755 });
  const config = join(sb, '.contexture/config');
  const text = readFileSync(config, 'utf8');
  writeFileSync(config, text.endsWith('\n') ? `${text}storage.driver: barrier\n` : `${text}\nstorage.driver: barrier\n`);
  return { hold, release: () => writeFileSync(release, '') };
};

async function waitFor(path: string): Promise<void> {
  const t0 = performance.now();
  while (!existsSync(path)) {
    if (performance.now() - t0 > 60_000) throw new Error(`the writer never reached the batch: ${path}`);
    await new Promise((r) => setTimeout(r, 20));
  }
}

const DRIVERS: Driver[] = ['posix'];

describe('the docs write pipeline commits one conditioned batch and retries it', { concurrent: true }, () => {
  it.for(DRIVERS)('[modules-r9, docs-module-r18] two concurrent writers of one doc both land through the retry: neither edit is lost (%s)', async (driver) => {
    const seed = await stageSeed(driver, `wrace-${driver}`, (sb) => putDocs(sb, driver, { 'wtest/unit': readFileSync(fixture('unit.md'), 'utf8') }));
    const sb = fresh(seed, 'copy');
    const gate = barrier(sb);
    const env = { GIT_CEILING_DIRECTORIES: dirname(sb) };
    const one = launch(CTX, ['docs', 'header', 'wtest', 'unit', '--add-keyword=race-alpha'], { cwd: sb, env }).result;
    await waitFor(gate.hold);
    const two = launch(CTX, ['docs', 'header', 'wtest', 'unit', '--add-keyword=race-beta'], { cwd: sb, env }).result;
    const b = await two;
    gate.release();
    const a = await one;
    expect([a.code, a.stderr, b.code, b.stderr]).toEqual([0, '', 0, '']);
    const doc = (await store(sb, driver).get('docs', 'wtest/unit')).stdout;
    expect(doc).toContain('race-alpha');
    expect(doc).toContain('race-beta');
  });

  it.for(DRIVERS)('[docs-module-r18, docs-module-r23] two concurrent creators of one slug: exactly one lands, the other refuses ERR_ENTITY_EXISTS (%s)', async (driver) => {
    const seed = await stageSeed(driver, `wrace-create-${driver}`, (sb) => putDocs(sb, driver, { 'wtest/unit': readFileSync(fixture('unit.md'), 'utf8') }));
    const sb = fresh(seed, 'copy');
    const gate = barrier(sb);
    const env = { GIT_CEILING_DIRECTORIES: dirname(sb) };
    const create = (who: string) =>
      launch(CTX, ['docs', 'new', 'wtest', 'racer', '--kind=structural', `--description=written by ${who}`, '--sources=src/racer/**', '--keywords=racer'], { cwd: sb, env }).result;
    const one = create('one');
    await waitFor(gate.hold);
    const two = create('two');
    const b = await two;
    gate.release();
    const a = await one;
    const runs = [a, b];
    const landed = runs.filter((r) => r.code === 0);
    const refused = runs.filter((r) => r.code !== 0);
    expect([landed.length, refused.length]).toEqual([1, 1]);
    expect([refused[0]?.code, refused[0]?.stdout]).toEqual([1, '']);
    expect(refused[0]?.stderr).toBe('ctx docs new: wtest/racer already exists (ERR_ENTITY_EXISTS)\n');
    const winner = (await store(sb, driver).get('docs', 'wtest/racer')).stdout;
    expect(winner).toMatch(/description: "written by (one|two)"/);
  });

  it.for(DRIVERS)('[docs-module-r18, docs-module-r23] two concurrent write creators of one slug: the loser words the conflict with --replace (%s)', async (driver) => {
    const seed = await stageSeed(driver, `wrace-write-${driver}`, (sb) => putDocs(sb, driver, { 'wtest/unit': readFileSync(fixture('unit.md'), 'utf8') }));
    const sb = fresh(seed, 'copy');
    const gate = barrier(sb);
    const env = { GIT_CEILING_DIRECTORIES: dirname(sb) };
    const body = (who: string) =>
      `@doc structural racer2\n  repo: wtest\n  description: "written by ${who}"\n  sources: [src/racer2/**]\n  keywords: [racer2]\n`;
    const create = (who: string) => launch(CTX, ['docs', 'write', 'wtest', 'racer2'], { cwd: sb, env, input: body(who) }).result;
    const one = create('one');
    await waitFor(gate.hold);
    const two = create('two');
    const b = await two;
    gate.release();
    const a = await one;
    expect([a.code, b.code]).toEqual([1, 0]);
    expect(a.stdout).toBe('');
    expect(a.stderr).toBe('ctx docs write: wtest/racer2 already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)\n');
    const winner = (await store(sb, driver).get('docs', 'wtest/racer2')).stdout;
    expect(winner).toMatch(/description: "written by two"/);
  });
});

// a write that changes a doc or adds one refuses while storage is being moved, under the
// freeze's message and code, and writes nothing
const MOVING = (verb: string) =>
  `ctx docs ${verb}: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n`;
const WRITES: readonly [verb: string, args: string[]][] = [
  ['new', ['new', 'wtest', 'held', '--kind=structural', '--description=held back', '--sources=src/held/**', '--keywords=held']],
  ['header', ['header', 'wtest', 'unit', '--add-keyword=held']],
  ['remove', ['remove', 'wtest', 'unit', '--reason=held']],
  ['replace', ['replace', 'wtest', 'unit', '--old=Delegate the rest', '--new=Delegate the others', '--count=1']],
  ['ids', ['ids', 'wtest']],
];

describe('every docs write refuses while storage is being moved', { concurrent: true }, () => {
  let wtest: string;
  beforeAll(async () => {
    wtest = await stageSeed('posix', 'wrace-freeze', (sb) => putDocs(sb, 'posix', { 'wtest/unit': readFileSync(fixture('unit.md'), 'utf8') }));
  });

  it.for(WRITES)('[the-engine-r-mvf01, docs-module-r18] ctx docs %s refuses rc 2 under its own name with the freeze\'s message and code, nothing written', async ([verb, args]) => {
    const sb = fresh(wtest);
    const before = (await store(sb, 'posix').get('docs', 'wtest/unit')).stdout;
    holdMove(sb, 'fixture', 'live');
    const r = await docs(sb, args);
    expect([r.code, r.stdout, r.stderr]).toEqual([2, '', MOVING(verb)]);
    expect((await store(sb, 'posix').get('docs', 'wtest/unit')).stdout).toBe(before);
    expect((await store(sb, 'posix').get('docs', 'wtest/held')).code).not.toBe(0);
  });
});
