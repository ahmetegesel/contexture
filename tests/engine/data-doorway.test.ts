import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { expect } from 'vitest';
import { exec } from '../support/exec';
import { addModule, installPkg, newPkg, writeManifest } from '../support/packages';
import { stage } from '../support/stage';
import { put } from '../support/tree';
import { run, unit } from '../support/unit';
import { posixOnly } from '../support/posix';
const { describe, it } = posixOnly('modes');


// ctx _data, the private doorway a module's own programs reach their drawer through: answered
// before discovery and named in no help or law, the caller known by CTX_MODULE and its folder by
// CTX_MODULE_DIR, the namespace its own data file's, and every operation at the storage core's
// resolver, so every gate, the uninstall answer, and the storage move cover the drawer. The
// condition-race case retired under the retire rule to the file driver's own Rust test
// base/crates/storage/tests/posix_conditions.rs::a_conditional_put_holds_the_namespace_lock_while_its_stdin_is_held_open,
// and the case kept here proves a hook fired by another module's verb writes its own drawer with
// its own tag.

describe.concurrent('ctx _data: the coverage the drawer inherits', () => {
  it('proves a non shell extension: a Node load-end hook fired by ctx unit load writes its own drawer with its own tag', async () => {
    const sb = stage('posix', 'data-hook');
    const pkg = newPkg(sb, 'pkg-noded');
    addModule(pkg, 'noded', true);
    const dir = join(pkg, '.contexture/extensions/modules/noded');
    put(join(dir, 'module'), '# summary: a node extension with a drawer\n# hook: load-end node {module}/hooks/end.mjs\n# data-format: 1\n');
    put(join(dir, 'data'), 'root: .contexture/noded\nkey: <id>\n');
    put(
      join(dir, 'hooks', 'end.mjs'),
      [
        '#!/usr/bin/env node',
        "import { spawnSync } from 'node:child_process';",
        "import { writeFileSync } from 'node:fs';",
        "const bin = process.env.CTX_BIN;",
        "const wire = `item=record\\ncontainer=note\\naddress=hook-note\\ntext ::\\n  hook body from ${process.env.CTX_MODULE}\\n`;",
        "const r = spawnSync(bin, ['_data', 'record-write'], { input: wire, encoding: 'utf8' });",
        "writeFileSync('hook.json', JSON.stringify({ module: process.env.CTX_MODULE, dir: process.env.CTX_MODULE_DIR, code: r.status, stderr: r.stderr, stdout: r.stdout }));",
        '',
      ].join('\n'),
      0o755,
    );
    writeManifest(pkg, '1.0.0', ['node']);
    const installed = await installPkg(sb, pkg, '1.0.0', ['node']);
    expect(installed.code, installed.stderr).toBe(0);
    const declaration = [
      'module: "noded"',
      'parent: ""',
      'name: "note"',
      'description: "a note in noded"',
      'minting: "given"',
      'fields: "text: required block"',
      'remove: "never"',
      '_born: "2026-12-25T09:00:00.000000Z"',
      '_changed: "2026-12-25T09:00:00.000000Z"',
      '_change: "not_said"',
      '_version: "1"',
      '',
    ].join('\n');
    const seeded = await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['record.put', 'noded', '_decl/note'], {
      cwd: sb,
      input: declaration,
      env: { CTX_ROOT: sb },
    });
    expect(seeded.code, seeded.stderr).toBe(0);
    expect((await unit(sb, 'bootstrap', 'demo', 'a unit to load')).code).toBe(0);
    const first = await unit(sb, 'load', 'demo');
    const last = 1 + Number(/\((\d+) pages? remain\)/.exec(first.stdout)?.[1] ?? 0);
    const load = await unit(sb, 'load', 'demo', String(last));
    expect([load.code, load.stdout.includes('LOAD COMPLETE')]).toEqual([0, true]);
    const noted = JSON.parse(readFileSync(join(sb, 'hook.json'), 'utf8'));
    expect(noted.code, JSON.stringify(noted)).toBe(0);
    expect(noted).toMatchObject({ module: 'noded', dir: join(resolve(sb), '.contexture/extensions/modules/noded') });
    const answered = JSON.parse(noted.stdout);
    expect(answered).toMatchObject({ key: 'hook-note', version: 1, trace: '' });
    expect(['created', 'unchanged']).toContain(answered.state);
    const back = await run(sb, ['_data', 'record-get', 'hook-note'], { env: { CTX_MODULE: 'noded', CTX_MODULE_DIR: join(sb, '.contexture/extensions/modules/noded') } });
    expect(back.code, back.stderr).toBe(0);
    expect(back.stdout).toContain('text ::\n  hook body from noded\n');
  });
});
