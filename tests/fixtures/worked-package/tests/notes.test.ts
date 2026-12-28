import { cpSync, existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { ctx, ctxIn } from '../../../support/ctx';
import { extPath, install, out, recordPath, uninstall } from '../../../support/packages';
import { ROOT } from '../../../support/root';
import { fresh, seed } from '../../../support/snapshot';
import { stage } from '../../../support/stage';

const PACKAGE = join(ROOT, 'tests/fixtures/worked-package');
const pkgIn = (sb: string): string => join(sb, 'catalog/worked-package');

function catalog(sb: string): string {
  cpSync(PACKAGE, pkgIn(sb), { recursive: true });
  return pkgIn(sb);
}

let installed: string;
beforeAll(async () => {
  installed = await seed(async (sb) => {
    expect((await install(sb, catalog(sb))).code).toBe(0);
  }, 'posix', 'worked-installed');
});

describe.concurrent('the worked example package: notes, from manifest to uninstall', () => {
  it('[modules-r18] the module and package manifests validate and read as authored', async () => {
    const sb = stage('posix', 'worked-manifests');
    const p = catalog(sb);
    const mod = join(p, '.contexture/extensions/modules/notes/module');
    expect((await ctx(sb, '_module', mod, 'validate')).code).toBe(0);
    expect(out(await ctx(sb, '_module', mod, 'summary'))).toBe('the worked example notes module: put, show, and keys over the module store');
    expect(out(await ctx(sb, '_module', mod, 'commands'))).toBe('keys scripts/keys\nput scripts/put\nshow scripts/show');
    expect(out(await ctx(sb, '_module', mod, 'hooks'))).toBe('install sh {module}/install');
    expect((await ctx(sb, '_module', mod, 'description')).stdout).toContain('worked example');
    expect(out(await ctx(sb, '_module', mod, 'version'))).toBe('0.1.2');
    expect((await ctx(sb, '_package', join(p, 'manifest'), 'validate')).code).toBe(0);
    expect(out(await ctx(sb, '_package', join(p, 'manifest'), 'version'))).toBe('0.1.2');
    expect(out(await ctx(sb, '_package', join(p, 'manifest'), 'kind'))).toBe('feature');
    expect(out(await ctx(sb, '_package', join(p, 'manifest'), 'parts'))).toBe('module modules/notes');
  });

  it('[modules-r18] the worked package teaches only the public way: its program calls ctx _data and sources no storage library', () => {
    const script = readFileSync(join(PACKAGE, '.contexture/extensions/modules/notes/scripts/notes'), 'utf8');
    expect(script).toContain('_data');
    expect(script).not.toContain('storage/scripts');
    expect(script).not.toContain('store_put');
    expect(script).not.toContain('store_get');
    expect(script).not.toContain('store_list');
    const module = readFileSync(join(PACKAGE, '.contexture/extensions/modules/notes/module'), 'utf8');
    expect(module).not.toContain('storage/scripts');
  });

  it('[modules-r18, modules-r13] the install lands the module, its laws, data, and part hook, lists it, and the hook seeds the welcome note through the verb', async () => {
    const sb = stage('posix', 'worked-install');
    const r = await install(sb, catalog(sb));
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('installed worked-package');
    for (const f of ['module', 'laws', 'data', 'install', 'declarations/note']) expect(existsSync(extPath(sb, `modules/notes/${f}`))).toBe(true);
    expect(readFileSync(join(sb, 'notes/_decl/note'), 'utf8')).toContain('module: "notes"');
    expect(existsSync(join(sb, '.contexture/rhythms/worked-package'))).toBe(false);
    expect((await ctx(sb, 'help')).stdout).toContain('the worked example notes module');
    expect((await ctx(sb, 'notes', 'help', 'put')).stdout).toContain('save a note from stdin');
    expect(r.stdout).toContain('seeded the welcome note');
    expect((await ctx(sb, 'notes', 'show', 'welcome/readme')).stdout).toContain('A note reaches the module store through the notes verbs');
  });

  it('[modules-r18, modules-r15] an install under an alias runs the module unchanged: the hook seeds the welcome note through the alias, and the verbs store under the alias\'s namespace', async () => {
    const sb = stage('posix', 'worked-alias');
    const r = await ctx(sb, 'extension', 'install', '--as=notes=memo', catalog(sb));
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|unknown|fail/);
    expect(r.stdout).toContain('seeded the welcome note');
    expect((await ctx(sb, 'memo', 'show', 'welcome/readme')).stdout).toContain('A note reaches the module store through the notes verbs');
    expect(JSON.parse((await ctx(sb, 'memo', 'keys')).stdout)).toEqual({ namespace: 'memo', keys: ['welcome/readme'] });
    expect(readFileSync(join(sb, 'memo/_decl/note'), 'utf8')).toContain('module: "memo"');
  });

  it('[modules-r18] the verbs put, show, and list notes over the posix store and refuse a malformed key', async () => {
    const sb = fresh(installed);
    const put = await ctxIn(sb, 'the first test note\n', 'notes', 'put', 'demo/first');
    expect(put.code).toBe(0);
    expect(put.stdout).toBe('saved demo/first\n');
    expect(out(await ctx(sb, 'notes', 'show', 'demo/first'))).toBe('the first test note');
    const keys = (await ctx(sb, 'notes', 'keys')).stdout;
    expect(keys).toContain('"demo/first"');
    expect(keys).toContain('"welcome/readme"');
    expect(existsSync(join(sb, 'notes/demo/first'))).toBe(true);
    expect(readFileSync(join(sb, 'notes/demo/first'), 'utf8')).toMatch(/^text ::\n  the first test note\n_born: ".*"\n_changed: ".*"\n_change: "not_said"\n_version: "1"\n$/);
    const bad = await ctxIn(sb, 'x\n', 'notes', 'put', 'demo');
    expect(bad.code).toBe(1);
    expect(bad.stderr).toContain('ERR_INVALID_ARGUMENT');
  });

  it('[modules-r18] a re-install never overwrites a present note', async () => {
    const sb = fresh(installed);
    expect((await ctxIn(sb, 'an edited welcome\n', 'notes', 'put', 'welcome/readme')).code).toBe(0);
    const r = await install(sb, pkgIn(sb));
    expect(r.code).toBe(0);
    expect(r.stdout).toContain('already present; left unchanged');
    expect(out(await ctx(sb, 'notes', 'show', 'welcome/readme'))).toBe('an edited welcome');
  });

  it('[modules-r18] the uninstall asks for the notes, keeps them on --keep-data while the module and its record go, and the re-install brings the module back over them', async () => {
    const sb = fresh(installed);
    expect((await ctxIn(sb, 'the first test note\n', 'notes', 'put', 'demo/first')).code).toBe(0);
    const asked = await uninstall(sb, pkgIn(sb));
    expect(asked.code).toBe(1);
    expect(asked.stderr).toContain('leaves its data: notes (2 keys)');
    const kept = await uninstall(sb, pkgIn(sb), '--keep-data');
    expect(kept.code).toBe(0);
    expect(kept.stdout).toContain('kept the data of notes (2 keys); install worked-package again to use it');
    expect(existsSync(extPath(sb, 'modules/notes/module'))).toBe(false);
    expect(existsSync(recordPath(sb, 'worked-package'))).toBe(false);
    expect(readFileSync(join(sb, 'notes/demo/first'), 'utf8')).toMatch(/^text ::\n  the first test note\n/);
    expect(existsSync(join(sb, 'notes/_decl/note'))).toBe(true);
    expect((await ctx(sb, 'notes', 'show', 'demo/first')).code).toBe(1);
    expect((await install(sb, pkgIn(sb))).code).toBe(0);
    expect(out(await ctx(sb, 'notes', 'show', 'demo/first'))).toBe('the first test note');
    expect((await uninstall(sb, pkgIn(sb), '--delete-data')).code).toBe(0);
    expect(existsSync(join(sb, 'notes/_decl/note'))).toBe(false);
    expect(existsSync(join(sb, 'notes/demo/first'))).toBe(false);
  });
});
