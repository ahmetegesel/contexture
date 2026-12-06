import { cpSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, expect } from 'vitest';
import { ctx } from '../support/ctx';
import { dataFile } from '../support/data-file';
import { lockPath, moveMarker } from '../support/drawer';
import { exec, type Run } from '../support/exec';
import { failingShells } from '../support/no-shell';
import { holdMove, moveToken } from '../support/locks';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { stage } from '../support/stage';
import { batchPayload } from '../support/store';
import { answer } from '../support/wire';


// The native storage piece's entries as their callers run them: no sh or awk starts on the
// storage path, and declarations and configuration read LF and CRLF alike while what the
// native code writes is LF.

const SCRIPTS = '.contexture/storage/scripts';
const POSIX_PART = join(ROOT, 'base/.contexture/storage/drivers/posix');
const RUN_MS = 180_000;
const CRLF = (lf: string): string => lf.replace(/\n/g, '\r\n');

const tool = (sb: string, name: string, args: readonly string[], input: string | Buffer = '', env: Record<string, string> = {}): Promise<Run> =>
  exec(join(sb, SCRIPTS, name), args, { cwd: sb, input, env: { CTX_ROOT: sb, ...env }, timeout: RUN_MS });

// a second native driver: the posix binary installed as a driver package of another name (it
// writes the same posix layout, so a move between the two holds keys on one side only)
function nativePackage(sb: string, name: string): void {
  cpSync(POSIX_PART, join(sb, '.contexture/extensions/storage/drivers', name), { recursive: true });
}

// a driver part copied under its own name into a sandbox, as the behavior test takes one
function part(name: string): string {
  const dir = join(sandbox(`part-${name}`), name);
  cpSync(POSIX_PART, dir, { recursive: true });
  return dir;
}

const ok = (r: Run, what: string): void => expect([r.code, r.stderr], what).toEqual([0, '']);


describe('declarations and configuration read LF and CRLF alike, and the native code writes LF', { concurrent: true }, () => {
  const NOTES = '# notes\nkey: <a>/<b>\nsuffix: .md\nroot: .contexture/notes\ndocument: <a>/<b> body body -\nfield: title: required line\n';

  it('a data file of CRLF lines answers as its LF form, and a put through it lands at the key\'s LF path', async () => {
    const sb = stage('posix', 'crlf-data');
    const file = dataFile(sb, 'modules', 'notes', NOTES);
    const lf = await tool(sb, 'store-data', ['notes']);
    writeFileSync(file, CRLF(NOTES));
    expect(readFileSync(file, 'utf8')).toContain('\r\n');
    const crlf = await tool(sb, 'store-data', ['notes']);
    ok(lf, 'store-data over LF');
    expect(crlf).toEqual(lf);
    ok(await tool(sb, 'driver-resolver', ['store.put', 'notes', 'a/b'], 'x\n'), 'store.put');
    expect(readdirSync(join(sb, '.contexture/notes/a'))).toEqual(['b.md']);
    expect(answer(await tool(sb, 'driver-resolver', ['store.list', 'notes']), 'store.list').keys).toEqual(['a/b']);
  });

  it.each([
    ['a plain install', 'notes', 'notes'],
    ['an install under an alias', 'journal', 'notes'],
  ])('an install record of CRLF lines reads its module line as its LF form (%s), so the declared root applies as the LF record has it', async (_name, installed, original) => {
    const sb = stage('posix', 'crlf-record');
    dataFile(sb, 'extensions', installed, NOTES);
    const record = join(sb, '.contexture/extensions/.state/pkg-notes.files');
    const lines = `package pkg-notes\nversion 1.0.0\nkind feature\nmodule ${installed} ${original}\n`;
    mkdirSync(join(sb, '.contexture/extensions/.state'), { recursive: true });
    writeFileSync(record, lines);
    const lf = await tool(sb, 'store-data', [installed]);
    ok(lf, 'store-data over an LF record');
    writeFileSync(record, CRLF(lines));
    expect(await tool(sb, 'store-data', [installed])).toEqual(lf);
    expect(lf.stdout).toContain(installed === original ? '.contexture/notes' : 'journal');
  });

  it('a kept declaration whose origin holds CRLF lines lists its package and module as its LF form', async () => {
    const sb = stage('posix', 'crlf-origin');
    const kept = join(sb, '.contexture/extensions/.state/retained/journal');
    mkdirSync(kept, { recursive: true });
    writeFileSync(join(kept, 'data'), NOTES);
    const origin = 'package pkg-notes\nversion 1.0.0\nmodule journal notes\n';
    writeFileSync(join(kept, 'origin'), origin);
    const lf = await tool(sb, 'store-data', ['--retained']);
    ok(lf, 'store-data --retained over an LF origin');
    expect(lf.stdout).toBe('journal\tpkg-notes\tnotes\n');
    const lfOne = await tool(sb, 'store-data', ['journal']);
    ok(lfOne, 'store-data journal over an LF origin');
    writeFileSync(join(kept, 'origin'), CRLF(origin));
    expect(await tool(sb, 'store-data', ['--retained'])).toEqual(lf);
    expect(await tool(sb, 'store-data', ['journal'])).toEqual(lfOne);
  });

  it('the storage configuration schema of CRLF lines answers as its LF form', async () => {
    const sb = stage('posix', 'crlf-schema');
    const schema = join(sb, '.contexture/storage/config');
    const read = async () => [await ctx(sb, 'config', 'schema', 'storage'), await ctx(sb, 'config', 'get', 'storage.driver'), await ctx(sb, 'store', 'config', 'get', 'driver')];
    const lf = await read();
    writeFileSync(schema, CRLF(readFileSync(schema, 'utf8')));
    expect(readFileSync(schema, 'utf8')).toContain('\r\n');
    const crlf = await read();
    for (const r of lf) ok(r, 'the LF schema');
    expect(lf[1]!.stdout).toBe('posix\n');
    expect(crlf).toEqual(lf);
  });

  it.each([
    ['config', 'storage.driver: fixture\n'],
    ['config', '# the store\nsession.storage.driver: fixture\n'],
    ['storage.conf', 'storage.driver: fixture\n'],
  ])('a workspace configuration (%s) of CRLF lines names the driver its LF form names: %j', async (name, lf) => {
    const sb = stage('fixture', 'crlf-config');
    const conf = join(sb, '.contexture', name);
    // a drawer keeps its configuration file; the storage.conf case names the driver there alone
    if (name !== 'config') writeFileSync(join(sb, '.contexture/config'), 'record.format: 1\n');
    const resolve = async () => [await tool(sb, 'driver-resolver', ['resolve']), await tool(sb, 'driver-resolver', ['store.list', 'store'])];
    writeFileSync(conf, lf);
    const asLf = await resolve();
    writeFileSync(conf, CRLF(lf));
    const asCrlf = await resolve();
    expect(asLf[0]!.stdout).toBe(`${join(sb, '.contexture/extensions/storage/drivers/fixture/driver')}\n`);
    for (const r of asLf) ok(r, 'the LF configuration');
    expect(asCrlf).toEqual(asLf);
  });

  it('a stored value keeps its carriage returns as opaque bytes', async () => {
    const sb = stage('posix', 'crlf-value');
    const value = Buffer.from('a\r\nb\r\n\r');
    ok(await tool(sb, 'driver-resolver', ['store.put', 'store', 'containers/c1'], value), 'store.put');
    const got = await tool(sb, 'driver-resolver', ['store.get', 'store', 'containers/c1']);
    expect([got.code, got.bytes.equals(value)]).toEqual([0, true]);
  });

});

