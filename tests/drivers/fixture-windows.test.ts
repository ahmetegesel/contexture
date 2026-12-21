import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ctx } from '../support/ctx';
import { FIXTURE_PLACE, RECORD_ROOT } from '../support/drawer';
import { driverOp } from '../support/driver';
import { FIXTURE_NAMES, fixtureNames } from '../support/fixture';
import { stageFixture } from '../support/stage';
import { listAnswer, store } from '../support/store';
import { seam } from '../support/twin';
import { answer, refused } from '../support/wire';

// The thin second driver's hosted-row case. The full two-driver matrix stays on the local POSIX
// run by shard cost; this file proves the parts the hosted rows must carry: the built binary at
// its part path, its store seams, its twin seam, and the stage the resolver reads. It is
// unmarked on purpose, so the Windows rows run it on every triple; on POSIX it runs beside the
// full two-driver matrix.
const PART = '.contexture/extensions/storage/drivers/fixture';

describe('the Rust fixture driver on the hosted rows', () => {
  it('[plugins-r9] names the driver with the host suffix the resolver appends and the hooks exactly', () => {
    expect(fixtureNames('win32')).toEqual(['driver.exe', 'hooks/prepare', 'hooks/finish', 'hooks/cleanup']);
    expect(fixtureNames('darwin')).toEqual(['driver', 'hooks/prepare', 'hooks/finish', 'hooks/cleanup']);
  });

  it('[plugins-r9, the-engine-r23] the staged part holds the built binary and its three hooks, and the binary answers its card', async () => {
    const sb = stageFixture('fixture-hosted');
    const files = FIXTURE_NAMES.map((f) => join(sb, PART, f));
    for (const f of files) expect(existsSync(f), f).toBe(true);
    const binary = readFileSync(files[0]!);
    for (const f of files.slice(1)) expect(readFileSync(f).equals(binary), f).toBe(true);
    const card = answer(await driverOp(sb, 'fixture', 'capability'), 'capability');
    expect(card).toMatchObject({ driver: 'fixture', version: '5.0.0', contract: '5' });
  });

  it('[the-engine-r19, the-engine-r21] its own binary serves the store seams and lands below its place', async () => {
    const sb = stageFixture('fixture-seams');
    const s = store(sb, 'fixture');
    answer(await s.put('unit', 'storage/probe', 'probe\n'), 'store.put');
    expect((await s.list('unit')).stdout).toBe(listAnswer('unit', ['storage/probe']));
    expect((await s.get('unit', 'storage/probe')).stdout).toBe('probe\n');
    const scan = await s.scan('unit');
    answer(scan, 'store.scan');
    expect(JSON.parse(scan.stdout).items).toEqual([{ key: 'storage/probe', value_b64: Buffer.from('probe\n').toString('base64') }]);
    answer(await s.batch('unit', [{ action: 'put', key: 'storage/second', value: 'second\n' }]), 'store.batch');
    expect((await s.list('unit')).stdout).toBe(listAnswer('unit', ['storage/probe', 'storage/second']));
    expect(existsSync(join(sb, FIXTURE_PLACE, RECORD_ROOT, 'storage/probe.md'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'storage/probe.md'))).toBe(false);
  });

  it('[the-engine-r19] its twin seam refuses the batch with its one line', async () => {
    const sb = stageFixture('fixture-seam');
    seam(sb, 'fail-batch');
    refused(await store(sb, 'fixture').batch('unit', [{ action: 'put', key: 'storage/x', value: 'x\n' }]), 'store.batch', 2, 'ERR_STORAGE_WRITE', 'the twin refuses this batch');
  });

  it('[plugins-r4] the staged ctx resolves the fixture driver and writes the record below its place', async () => {
    const sb = stageFixture('fixture-stage');
    const boot = await ctx(sb, 'unit', 'bootstrap', 'probe-unit', 'a staged fixture');
    expect(boot.code, boot.stderr).toBe(0);
    const diag = await ctx(sb, 'unit', 'diagnose', '--json');
    expect(diag.code, diag.stderr).toBe(0);
    const resolved = JSON.parse(diag.stdout).driver;
    expect({ name: resolved.name, descriptor: resolved.descriptor.driver }).toEqual({ name: 'fixture', descriptor: 'fixture' });
    expect(existsSync(join(sb, FIXTURE_PLACE, RECORD_ROOT, 'probe-unit'))).toBe(true);
    expect(existsSync(join(sb, RECORD_ROOT, 'probe-unit'))).toBe(false);
  });
});
