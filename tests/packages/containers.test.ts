import { cpSync, existsSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec, type Run } from '../support/exec';
import { addModule, extPath, install, newPkg, recordText, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put, treeState } from '../support/tree';

const sandbox = () => stage('posix', 'pkg-containers');
const say = (sb: string, args: string[], env: Record<string, string> = {}): Promise<Run> => exec('./.contexture/ctx', args, { cwd: sb, env });
const store = (sb: string, args: string[], input = ''): Promise<Run> => exec('./.contexture/ctx', ['store', ...args], { cwd: sb, input });
const installAs = (sb: string, pkg: string, ...flags: string[]): Promise<Run> => exec('./.contexture/ctx', ['extension', 'install', pkg, ...flags], { cwd: sb, timeout: 600_000 });

const NOTES = 'description: "the notes container"\nminting: "generated"\nfields: "title: required line"\nfields: "body: optional block"\n';
const OWNER = (name: string): string => `owner: "${name}"`;

// notesPkg: an extension carrying one module and one container declared by its manifest, the
// declaration file at the extension folder, outside its tree
function notesPkg(sb: string, name: string, container = 'notes', file = 'containers/notes', declaration = NOTES): string {
  const p = newPkg(sb, name);
  addModule(p, `${name}-tool`);
  put(join(p, file), declaration);
  writeManifest(p, '1.0.0', [], [], [[container, file]]);
  return p;
}

const getText = async (sb: string, container: string): Promise<string> => (await store(sb, ['get', `containers/${container}`])).stdout;

describe.concurrent('extension containers: the manifest line, the declaration, and the owner', () => {
  it('[CONTAINER_PART] install declares the container with the extension as owner, get prints the owner line only when set, and the install record carries the pair', async () => {
    const sb = sandbox();
    const p = notesPkg(sb, 'pkg-notes');
    const r = await install(sb, p);
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    expect(await getText(sb, 'notes')).toBe(`${NOTES}${OWNER('pkg-notes')}\n`);
    expect(recordText(sb, 'pkg-notes')).toMatch(/^container notes notes$/m);
    const plain = await store(sb, ['put', 'containers/plain', '--description=a plain container', '--minting=given']);
    expect(plain.code).toBe(0);
    expect(await getText(sb, 'plain')).toBe('description: "a plain container"\nminting: "given"\n');
    const help = await say(sb, ['help', '--all']);
    expect(help.stdout).not.toContain('_store');
  });

  it('[CONTAINER_PART, store-r2] the container works through the ctx store verbs: a record writes, reads, and lists under the declared fields', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-notes'))).code).toBe(0);
    const putOne = await store(sb, ['put', 'notes', '--title=first', '--stdin=body'], 'the body\n');
    expect(putOne.code).toBe(0);
    expect(putOne.stdout.trim()).toMatch(/^\d{4}-\d{2}-\d{2}-[a-z0-9]{5}$/);
    const id = putOne.stdout.trim();
    expect(await store(sb, ['get', `notes/${id}`])).toMatchObject({ code: 0, stdout: expect.stringContaining('title: "first"') });
    const list = await store(sb, ['list', 'notes']);
    expect([list.code, list.stdout]).toEqual([0, `${id} | title: first\n`]);
    expect(existsSync(join(sb, '.contexture/store/notes', id))).toBe(true);
    expect((await store(sb, ['delete', `notes/${id}`])).code).toBe(0);
    const declaration = await getText(sb, 'notes');
    expect(declaration).toContain(`retired: "${id}"\n`);
    expect(declaration).toContain(OWNER('pkg-notes'));
  });

  it('[CONTAINER_PART] a user set or delete of an owned declaration refuses naming the owner, and the owner is a store kept field on put', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-notes'))).code).toBe(0);
    const set = await store(sb, ['set', 'containers/notes', '--description=changed']);
    expect([set.code, set.stderr]).toEqual([1, "store set: error: container 'notes' is owned by extension 'pkg-notes' (a user write cannot change it; its extension declares it) (ERR_SCHEMA_VIOLATION)\n"]);
    const del = await store(sb, ['delete', 'containers/notes']);
    expect([del.code, del.stderr]).toEqual([1, "store delete: error: container 'notes' is owned by extension 'pkg-notes' (a user write cannot delete it; its extension answers for it) (ERR_SCHEMA_VIOLATION)\n"]);
    expect(await getText(sb, 'notes')).toBe(`${NOTES}${OWNER('pkg-notes')}\n`);
    const kept = await store(sb, ['put', 'containers/mine', '--description=x', '--minting=given', '--owner=me']);
    expect([kept.code, kept.stderr]).toEqual([1, "store put: error: field 'owner' is not declared (the store keeps it) (ERR_SCHEMA_VIOLATION)\n"]);
    expect((await store(sb, ['put', 'containers/plain', '--description=x', '--minting=given'])).code).toBe(0);
    const keptSet = await store(sb, ['set', 'containers/plain', '--owner=me']);
    expect([keptSet.code, keptSet.stderr]).toEqual([1, "store set: error: field 'owner' is not declared (the store keeps it) (ERR_SCHEMA_VIOLATION)\n"]);
  });

  it('[AUTO_RENAME_ON_CLASH, CONTAINER_PART] a live name clash folded ASCII case refuses asking for --as=container:, never renaming, and writes nothing', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-first', 'notes'))).code).toBe(0);
    const second = notesPkg(sb, 'pkg-second', 'Notes');
    const before = treeState(extPath(sb));
    const r = await install(sb, second);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe("extension-install: container name 'Notes' is taken by extension 'pkg-first'; install it under another name: --as=container:Notes=<alias>\n");
    expect(treeState(extPath(sb))).toBe(before);
    expect((await store(sb, ['get', 'containers/pkg-second-Notes'])).code).toBe(1);
    expect((await store(sb, ['get', 'containers/pkg-second-notes'])).code).toBe(1);
    expect(await getText(sb, 'notes')).toBe(`${NOTES}${OWNER('pkg-first')}\n`);
    const plain = await store(sb, ['put', 'containers/taken', '--description=a workspace container', '--minting=given']);
    expect(plain.code).toBe(0);
    const third = notesPkg(sb, 'pkg-third', 'taken');
    const w = await install(sb, third);
    expect([w.code, w.stderr]).toEqual([1, "extension-install: container name 'taken' is taken as a workspace container; install it under another name: --as=container:taken=<alias>\n"]);
    expect(await getText(sb, 'taken')).toBe('description: "a workspace container"\nminting: "given"\n');
    const aliased = notesPkg(sb, 'pkg-alias', 'alias-source');
    const takenAlias = await installAs(sb, aliased, '--as=container:alias-source=taken');
    expect([takenAlias.code, takenAlias.stderr]).toEqual([1, "extension-install: container name 'taken' is taken as a workspace container; choose another alias: --as=container:alias-source=<alias>\n"]);
    expect((await store(sb, ['get', 'containers/alias-source'])).code).toBe(1);
  });

  it('[CONTAINER_PART] --as=container:<name>=<alias> installs the container under the alias, the extension line records it, and a fresh clone reproduces it', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-first', 'notes'))).code).toBe(0);
    const second = notesPkg(sb, 'pkg-second', 'notes');
    const r = await installAs(sb, second, '--as=container:notes=notes-two');
    expect(r.code).toBe(0);
    expect(r.stderr).not.toMatch(/error|refus/);
    expect(await getText(sb, 'notes-two')).toBe(`${NOTES}${OWNER('pkg-second')}\n`);
    expect(await getText(sb, 'notes')).toBe(`${NOTES}${OWNER('pkg-first')}\n`);
    expect(recordText(sb, 'pkg-second')).toMatch(/^container notes-two notes$/m);
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('extension.pkg-second: ./catalog/pkg-second --as=container:notes=notes-two');
    const clone = stage('posix', 'pkg-containers-clone');
    cpSync(second, join(clone, 'catalog/pkg-second'), { recursive: true });
    const line = readFileSync(join(sb, '.contexture/config'), 'utf8').split('\n').find((l) => l.startsWith('extension.pkg-second:'))!;
    put(join(clone, '.contexture/config'), `${line}\n`);
    const bare = await exec('./.contexture/ctx', ['extension', 'install'], { cwd: clone });
    expect(bare.code).toBe(0);
    expect(bare.stderr).not.toMatch(/error|refus/);
    expect(recordText(clone, 'pkg-second')).toMatch(/^container notes-two notes$/m);
    expect((await store(clone, ['get', 'containers/notes-two'])).stdout).toBe(`${NOTES}${OWNER('pkg-second')}\n`);
  });

  it('[CONTAINER_PART] a re-install without --as keeps the recorded alias, and an update changes the declaration forward keeping the owner', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-first', 'notes'))).code).toBe(0);
    const second = notesPkg(sb, 'pkg-second', 'notes');
    expect((await installAs(sb, second, '--as=container:notes=notes-two')).code).toBe(0);
    expect((await install(sb, second)).code).toBe(0);
    expect(existsSync(join(sb, '.contexture/store/containers/notes-two'))).toBe(true);
    expect((await store(sb, ['get', 'containers/notes-two'])).stdout).toBe(`${NOTES}${OWNER('pkg-second')}\n`);
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('extension.pkg-second: ./catalog/pkg-second --as=container:notes=notes-two');
    put(join(second, 'containers/notes'), 'description: "the notes container"\nminting: "generated"\nfields: "title: required line"\nfields: "body: optional block"\nfields: "tags: optional line list"\n');
    expect((await install(sb, second)).code).toBe(0);
    expect(await getText(sb, 'notes-two')).toBe('description: "the notes container"\nminting: "generated"\nfields: "title: required line"\nfields: "body: optional block"\nfields: "tags: optional line list"\nowner: "pkg-second"\n');
  });

  it('[CONTAINER_PART] a re-install keeps the recorded container alias and refuses a different one, naming the recorded name and writing nothing', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-first', 'notes'))).code).toBe(0);
    const second = notesPkg(sb, 'pkg-second', 'notes');
    expect((await installAs(sb, second, '--as=container:notes=notes-two')).code).toBe(0);
    expect((await installAs(sb, second, '--as=container:notes=notes-two')).code).toBe(0);
    const before = treeState(extPath(sb));
    const r = await installAs(sb, second, '--as=container:notes=notes-three');
    expect(r.code).toBe(1);
    expect(r.stderr).toBe("extension-install: container 'notes' is installed as 'notes-two' (a container name is not changed in place: --as=container:notes=notes-two keeps it)\n");
    expect(treeState(extPath(sb))).toBe(before);
    expect(await getText(sb, 'notes-two')).toBe(`${NOTES}${OWNER('pkg-second')}\n`);
    expect((await store(sb, ['get', 'containers/notes-three'])).code).toBe(1);
    expect(readFileSync(join(sb, '.contexture/config'), 'utf8')).toContain('--as=container:notes=notes-two');
  });

  it('[store-r8, CONTAINER_PART] a dropped declaration name is free: another extension takes it with its owner', async () => {
    const sb = sandbox();
    expect((await store(sb, ['put', 'containers/free', '--description=old', '--minting=given'])).code).toBe(0);
    expect((await store(sb, ['delete', 'containers/free'])).code).toBe(0);
    expect(await getText(sb, 'free')).toBe('description: "old"\nminting: "given"\nstate: "dropped"\n');
    expect((await install(sb, notesPkg(sb, 'pkg-free', 'free'))).code).toBe(0);
    expect(await getText(sb, 'free')).toBe('description: "the notes container"\nminting: "generated"\nfields: "title: required line"\nfields: "body: optional block"\nowner: "pkg-free"\n');
  });

  it('[CONTAINER_PART] the native store internal entry writes the owner and counts records: own refuses without the installer tag and for an owner a live declaration lacks', async () => {
    const sb = sandbox();
    expect((await install(sb, notesPkg(sb, 'pkg-notes'))).code).toBe(0);
    expect((await store(sb, ['put', 'notes', '--title=one'])).code).toBe(0);
    expect((await store(sb, ['put', 'notes', '--title=two'])).code).toBe(0);
    const count = await say(sb, ['_store', 'count', 'notes']);
    expect([count.code, count.stdout, count.stderr]).toEqual([0, '2\n', '']);
    put(join(sb, 'decl.txt'), NOTES);
    const ungated = await say(sb, ['_store', 'own', 'direct', 'pkg-direct', 'decl.txt']);
    expect([ungated.code, ungated.stderr]).toEqual([1, 'ctx _store: error: own answers the extension installer alone (CTX_EXTENSION_INSTALL names no extension) (ERR_INVALID_ARGUMENT)\n']);
    const own = await say(sb, ['_store', 'own', 'direct', 'pkg-direct', 'decl.txt'], { CTX_EXTENSION_INSTALL: 'pkg-direct' });
    expect([own.code, own.stdout, own.stderr]).toEqual([0, '', '']);
    expect(await getText(sb, 'direct')).toBe(`${NOTES}${OWNER('pkg-direct')}\n`);
    expect((await say(sb, ['_store', 'count', 'direct'])).stdout).toBe('0\n');
    const taken = await say(sb, ['_store', 'own', 'notes', 'pkg-direct', 'decl.txt'], { CTX_EXTENSION_INSTALL: 'pkg-direct' });
    expect([taken.code, taken.stderr]).toEqual([1, "ctx _store: error: container 'notes' is owned by extension 'pkg-notes' (choose another name: --as=container:notes=<alias>) (ERR_SCHEMA_VIOLATION)\n"]);
    const bad = await say(sb, ['_store', 'own', 'direct', 'pkg-direct', 'missing.txt'], { CTX_EXTENSION_INSTALL: 'pkg-direct' });
    expect([bad.code, bad.stderr]).toEqual([1, 'ctx _store: error: no container declaration at missing.txt (ERR_INVALID_ARGUMENT)\n']);
    const reserved = await say(sb, ['_store', 'own', 'containers', 'pkg-direct', 'decl.txt'], { CTX_EXTENSION_INSTALL: 'pkg-direct' });
    expect([reserved.code, reserved.stderr]).toEqual([1, "ctx _store: error: the container name 'containers' is the store's reserved name (ERR_INVALID_ARGUMENT)\n"]);
    const malformed = await say(sb, ['_store', 'own', 'bad/name', 'pkg-direct', 'decl.txt'], { CTX_EXTENSION_INSTALL: 'pkg-direct' });
    expect([malformed.code, malformed.stderr]).toEqual([1, "ctx _store: error: malformed container name 'bad/name' (letters, digits, underscore, and dash, starting with a letter or digit) (ERR_INVALID_ARGUMENT)\n"]);
    const mismatch = await say(sb, ['_store', 'own', 'direct', 'pkg-direct', 'decl.txt'], { CTX_EXTENSION_INSTALL: 'pkg-other' });
    expect([mismatch.code, mismatch.stderr]).toEqual([1, "ctx _store: error: own answers the extension installer alone (CTX_EXTENSION_INSTALL names 'pkg-other', not the owner 'pkg-direct') (ERR_INVALID_ARGUMENT)\n"]);
  });

  it('[CONTAINER_PART] a container the store refuses after the overlay leaves the overlay and record in place, and the next install declares it', async () => {
    const sb = sandbox();
    const p = notesPkg(sb, 'pkg-con', 'con');
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toContain("the container 'con' was not declared");
    expect(r.stderr).toContain('run the install again');
    expect(r.stderr).toContain('the overlay and its record are in place');
    expect(recordText(sb, 'pkg-con')).toMatch(/^container con con$/m);
    expect(existsSync(join(sb, '.contexture/extensions/modules/pkg-con-tool/module'))).toBe(true);
    const conf = join(sb, '.contexture/config');
    expect(existsSync(conf) ? readFileSync(conf, 'utf8') : '').not.toContain('extension.pkg-con');
    expect((await store(sb, ['get', 'containers/con'])).code).toBe(1);
    writeManifest(p, '1.0.0', [], [], [['notes', 'containers/notes']]);
    const again = await install(sb, p);
    expect(again.code, again.stderr).toBe(0);
    expect(await getText(sb, 'notes')).toBe(`${NOTES}${OWNER('pkg-con')}\n`);
    expect(recordText(sb, 'pkg-con')).toMatch(/^container notes notes$/m);
    expect(readFileSync(conf, 'utf8')).toContain('extension.pkg-con:');
  });

  it('[CONTAINER_PART] a malformed declaration file refuses at install before any write, naming the file and the line', async () => {
    const sb = sandbox();
    const p = notesPkg(sb, 'pkg-bad', 'bad', 'containers/bad', 'description: "x"\nminting: "sometimes"\n');
    const before = treeState(extPath(sb));
    const r = await install(sb, p);
    expect(r.code).toBe(1);
    expect(r.stderr).toBe("extension-install: the container declaration 'containers/bad': field 'minting': 'sometimes' is not one of given|generated\n");
    expect(treeState(extPath(sb))).toBe(before);
    const missing = notesPkg(sb, 'pkg-missing', 'gone', 'containers/gone');
    rmSync(join(missing, 'containers/gone'));
    const m = await install(sb, missing);
    expect(m.code).toBe(1);
    expect(m.stderr).toContain("the container declaration file 'containers/gone' is missing from the extension folder");
  });
});
