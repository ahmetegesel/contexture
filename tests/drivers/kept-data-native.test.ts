import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { it, describe, expect } from 'vitest';
import { dataFile } from '../support/data-file';
import { exec, type Run } from '../support/exec';
import { fileKey } from '../support/keys';
import { holdMove } from '../support/locks';
import { ROOT } from '../support/root';
import { sandbox } from '../support/sandbox';
import { DRIVERS, stage } from '../support/stage';
import { type Action, batchPayload, listAnswer } from '../support/store';
import { put } from '../support/tree';
import { answer, refused } from '../support/wire';


const STORE_DATA = join(ROOT, 'base/.contexture/storage/scripts/store-data');

// kept: a kept data declaration as the uninstaller writes it: the data file's bytes beside its
// origin (the package, version, and module <installed name> <original name> lines)
function kept(sb: string, ns: string, data: string, pkg = 'pkg-a', original = ns): string {
  const dir = join(sb, '.contexture/extensions/.state/retained', ns);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'data'), data);
  writeFileSync(join(dir, 'origin'), `package ${pkg}\nversion 1.0.0\nmodule ${ns} ${original}\n`);
  return join(dir, 'data');
}

function workspace(): string {
  const sb = sandbox('kept-data');
  mkdirSync(join(sb, '.contexture/modules'), { recursive: true });
  return sb;
}

const storeData = (sb: string, ...args: string[]): Promise<Run> => exec(STORE_DATA, args, { cwd: sb, env: { CTX_STORE_WORKSPACE: sb } });
const ROOTED = 'root: shared\nfallback_root: old-shared\nkey: <a>/<b>\n';
const SHADOW = (ns: string) => `store-data: the kept data of namespace '${ns}' is shadowed by a module of that name, so it is left out\n`;

describe.concurrent('store-data: the kept data tier', () => {
  it('[the-engine-r-cj0ey, modules-r10] answers a kept namespace after the two module roots, its declared root kept under its own name and its data file the kept copy', async () => {
    const sb = workspace();
    const file = kept(sb, 'memos', ROOTED);
    const r = await storeData(sb, 'memos', '--with-fallback');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n').slice(0, 11)).toEqual(['memos', 'shared', '', '<a>/<b>', fileKey(file), '', '', '', 'key', 'line', 'old-shared']);
  });

  it('[the-engine-r-cj0ey, modules-r15] an aliased kept namespace keeps its namespace as its root and no fallback root, read through its origin\'s module line', async () => {
    const sb = workspace();
    kept(sb, 'notebook', ROOTED, 'pkg-a', 'memos');
    const r = await storeData(sb, 'notebook', '--with-fallback');
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.split('\n').slice(0, 2)).toEqual(['notebook', 'notebook']);
    expect(r.stdout.split('\n')[10]).toBe('');
  });


  it('[the-engine-r-cj0ey] --list answers kept namespaces in the usual row shape, sorted with the module roots; a kept one a module root shadows is left out with one line, exiting 1', async () => {
    const sb = workspace();
    dataFile(sb, 'modules', 'alpha', 'key: <a>\n');
    kept(sb, 'beta', ROOTED);
    kept(sb, 'gamma', ROOTED, 'pkg-b', 'memos');
    const r = await storeData(sb, '--list');
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'alpha\talpha\nbeta\tshared\told-shared\ngamma\tgamma\n', '']);
    dataFile(sb, 'extensions', 'beta', 'key: <a>\n');
    const shadowed = await storeData(sb, '--list');
    expect([shadowed.code, shadowed.stdout, shadowed.stderr]).toEqual([1, 'alpha\talpha\nbeta\tbeta\ngamma\tgamma\n', SHADOW('beta')]);
  });

  it('[the-engine-r-cj0ey] --retained answers namespace, package, and original module name per kept declaration; a shadowed one and an unreadable origin are left out with one line each, exiting 1', async () => {
    const sb = workspace();
    expect(await storeData(sb, '--retained')).toMatchObject({ code: 0, stdout: '', stderr: '' });
    kept(sb, 'notebook', 'key: <a>\n', 'pkg-a', 'memos');
    kept(sb, 'docs', 'key: <a>\n', 'docs-discipline');
    const r = await storeData(sb, '--retained');
    expect([r.code, r.stdout, r.stderr]).toEqual([0, 'docs\tdocs-discipline\tdocs\nnotebook\tpkg-a\tmemos\n', '']);
    dataFile(sb, 'modules', 'docs', 'key: <a>\n');
    writeFileSync(join(sb, '.contexture/extensions/.state/retained/notebook/origin'), 'version 1.0.0\n');
    const left = await storeData(sb, '--retained');
    expect([left.code, left.stdout]).toEqual([1, '']);
    expect(left.stderr).toBe(`${SHADOW('docs')}store-data: the origin of the kept data of namespace 'notebook' cannot be read\n`);
    expect(await storeData(sb, '--retained', 'x')).toMatchObject({ code: 1, stdout: '', stderr: "store-data: unexpected argument 'x' (store-data --retained takes no argument)\n" });
  });

});

for (const driver of DRIVERS) {
}
