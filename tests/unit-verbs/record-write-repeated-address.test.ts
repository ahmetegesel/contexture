import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, sep } from 'node:path';
import { describe, expect, it } from 'vitest';
import { exec } from '../support/exec';
import { writeModule } from '../support/modules';
import { stage } from '../support/stage';
import { run } from '../support/unit';

// The private door's whole request: a request that names one record address twice, whether two
// record items or a record item and a removal, refuses whole at parse time with one line naming
// the repeated address and both item numbers, lands nothing, and writes no trace. A request of
// two different addresses still lands.

const DATA = ['# the notes module\'s own drawer', 'root: .contexture/notes', 'key: <id>', 'field: what: required block', 'field: why: optional line', ''].join('\n');

const tag = (sb: string, ns = 'notes'): Record<string, string> => ({ CTX_MODULE: ns, CTX_MODULE_DIR: join(sb, `.contexture/modules/${ns}`) });

function declaration(ns: string, name: string, fields: readonly string[]): string {
  const lines = [
    `module: "${ns}"`,
    'parent: ""',
    `name: "${name}"`,
    `description: "a ${name} in ${ns}"`,
    'minting: "given"',
    ...fields.map((f) => `fields: ${JSON.stringify(f)}`),
    '_born: "2026-12-25T09:00:00.000000Z"',
    '_changed: "2026-12-25T09:00:00.000000Z"',
    '_change: "not_said"',
    '_version: "1"',
  ];
  return `${lines.join('\n')}\n`;
}

async function seedNoteDecl(sb: string, ns = 'notes') {
  const r = await exec(join(sb, '.contexture/storage/scripts/driver-resolver'), ['record.put', ns, '_decl/note'], {
    cwd: sb,
    input: declaration(ns, 'note', ['what: required block', 'why: optional line']),
    env: { CTX_ROOT: sb },
  });
  expect(r.code, r.stderr).toBe(0);
}

function write(sb: string, wire: string) {
  return run(sb, ['_data', 'record-write'], { input: wire, env: tag(sb) });
}

function stored(root: string): string[] {
  if (!existsSync(root)) return [];
  return readdirSync(root, { recursive: true })
    .map(String)
    .filter((p) => !statSync(join(root, p)).isDirectory())
    .map((p) => p.split(sep).join('/'))
    .sort();
}

describe.concurrent('ctx _data record-write: a repeated address in one request', () => {
  it('refuses two record items or a record and a removal naming one address whole, naming the address and item numbers, landing nothing and writing no trace', async () => {
    const sb = stage('posix', 'rw-repeat');
    writeModule(sb, 'modules', 'notes', { manifest: '# summary: a module with a drawer of its own\n# data-format: 1', files: { data: DATA } });
    await seedNoteDecl(sb);
    const root = join(sb, '.contexture/notes');
    const created = await write(sb, 'item=record\ncontainer=note\naddress=m2\nif-version=absent\nwhat ::\n  first value\n');
    expect([created.code, created.stderr]).toEqual([0, '']);
    expect(JSON.parse(created.stdout)).toMatchObject({ key: 'm2', state: 'created', version: 1, trace: '' });
    const before = readFileSync(join(root, 'm2'), 'utf8');
    expect(before).toContain('what ::\n  first value\n');
    expect(before).toContain('_version: "1"\n');
    expect(stored(root)).toEqual(['_decl/note', 'm2']);
    expect(existsSync(join(root, '_trace'))).toBe(false);

    const twoRecords = 'item=record\ncontainer=note\naddress=m2\nif-version=1\nwhy=first attempt\nwhat ::\n  second value\nitem=record\ncontainer=note\naddress=m2\nif-version=1\nwhy=second attempt\nwhat ::\n  third value\n';
    const refusedTwo = await write(sb, twoRecords);
    expect([refusedTwo.code, refusedTwo.stdout, refusedTwo.stderr]).toEqual([
      1,
      '',
      "record.write: error: item 2: address 'm2' repeats item 1 (ERR_INVALID_ARGUMENT)\n",
    ]);
    expect(readFileSync(join(root, 'm2'), 'utf8')).toBe(before);
    expect(stored(root)).toEqual(['_decl/note', 'm2']);

    const withRemoval = 'item=record\ncontainer=note\naddress=m2\nif-version=1\nwhat ::\n  fourth value\nitem=remove\ncontainer=note\naddress=m2\nreason=let go\n';
    const refusedMixed = await write(sb, withRemoval);
    expect([refusedMixed.code, refusedMixed.stdout, refusedMixed.stderr]).toEqual([
      1,
      '',
      "record.write: error: item 2: address 'm2' repeats item 1 (ERR_INVALID_ARGUMENT)\n",
    ]);
    expect(readFileSync(join(root, 'm2'), 'utf8')).toBe(before);
    expect(stored(root)).toEqual(['_decl/note', 'm2']);
    expect(existsSync(join(root, '_trace'))).toBe(false);
    const read = await run(sb, ['_data', 'record-get', 'm2'], { env: tag(sb) });
    expect([read.code, read.stderr]).toEqual([0, '']);
    expect(read.stdout).toBe(before);

    // control: one request naming two different addresses lands both
    const distinct = 'item=record\ncontainer=note\naddress=m3\nif-version=absent\nwhat ::\n  third record\nitem=record\ncontainer=note\naddress=m4\nif-version=absent\nwhat ::\n  fourth record\n';
    const both = await write(sb, distinct);
    expect([both.code, both.stderr]).toEqual([0, '']);
    expect(both.stdout.trimEnd().split('\n').map((l) => JSON.parse(l))).toMatchObject([
      { key: 'm3', state: 'created', version: 1, trace: '' },
      { key: 'm4', state: 'created', version: 1, trace: '' },
    ]);
    expect(stored(root)).toEqual(['_decl/note', 'm2', 'm3', 'm4']);
  });
});
