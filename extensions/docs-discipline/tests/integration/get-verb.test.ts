import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { CTX } from '@support/ctx';
import { exec } from '@support/exec';
import { fresh } from '@support/snapshot';
import { must, unit } from '@support/unit';
import { docs, putDocs, SAMPLE, stageSeed } from '../support/corpus';

const OPERATIONAL = readFileSync(join(SAMPLE, 'docs/demo-orders/operational.md'), 'utf8').split('\n');

let staged: string;
beforeAll(async () => {
  staged = await stageSeed('posix', 'get-verb');
});

describe('ctx docs get', { concurrent: true }, () => {
  it('[docs-module-r-98mvk, docs-module-r-yyfxd] a search row read line pasted unquoted into a POSIX shell prints the entry its argv form prints', async () => {
    const sb = fresh(staged);
    const rows = JSON.parse((await docs(sb, ['search', 'Install dependencies', '--json'])).stdout).rows as { id: string; read: string }[];
    expect(rows.map((r) => r.id)).toEqual(['run/Install%20dependencies']);
    const pasted = await exec('sh', ['-c', rows[0].read], { cwd: sb, env: { PATH: `${dirname(CTX)}:${process.env.PATH ?? ''}`, GIT_CEILING_DIRECTORIES: dirname(sb) } });
    const argv = await docs(sb, ['get', 'demo-orders/operational/run/Install%20dependencies']);
    expect([pasted.code, pasted.stdout, pasted.stderr]).toEqual([0, argv.stdout, '']);
  });

  it('[docs-module-r5, docs-module-r21, docs-module-r-98mvk] one key form across get, query --entry, and entry: the encoded key a row prints answers each verb as the natural key does', async () => {
    const sb = fresh(staged);
    const natural = await docs(sb, ['query', 'demo-orders', 'operational', '--entry', 'run/Install dependencies']);
    const encoded = await docs(sb, ['query', 'demo-orders', 'operational', '--entry', 'run/Install%20dependencies']);
    expect([encoded.code, encoded.stdout, encoded.stderr]).toEqual([0, natural.stdout, '']);
    expect(natural.stdout).toBe(
      '  - step: "Install dependencies"\n    evidence: "package.json"\n    detail: "Run `npm install` at the repository root. `.nvmrc` pins Node 20, so switch to it before installing."\n',
    );
    void OPERATIONAL;
    const w = await docs(sb, ['entry', 'demo-orders', 'operational', 'run', 'Install%20dependencies', '--evidence=package-lock.json']);
    expect([w.code, w.stderr]).toEqual([0, '']);
    const got = await docs(sb, ['get', 'demo-orders/operational/run/Install%20dependencies']);
    expect(got.stdout.split('\n').slice(0, 2)).toEqual(['  - step: "Install dependencies"', '    evidence: "package-lock.json"']);
  });

  it('[the-record-r-hxgfj, docs-module-r-98mvk] a REF naming an encoded docs address passes the write time check through ctx docs get, and one naming a missing encoded key refuses', async () => {
    const sb = fresh(staged);
    await must(unit(sb, 'bootstrap', 'keys-demo', 'the encoded docs refs'));
    const ok = await unit(sb, 'record', 'keys-demo', '--what=an encoded docs ref', '--ref=docs#demo-orders/operational/run/Install%20dependencies');
    expect([ok.code, ok.stderr]).toEqual([0, '']);
    const missing = await unit(sb, 'record', 'keys-demo', '--what=a missing encoded docs ref', '--ref=docs#demo-orders/operational/run/Install%20nothing');
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([1, '', "record: error: ref 'docs#demo-orders/operational/run/Install%20nothing': target not found (ERR_ENTITY_NOT_FOUND)\n"]);
  });

  it('[docs-module-r-98mvk] an entry keyed by more than one token answers only its encoded key: its natural spelling, never an address, refuses', async () => {
    const r = await docs(fresh(staged), ['get', 'demo-orders/operational/run/Install dependencies']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', "ctx docs get: no entity 'run/Install dependencies' in demo-orders/operational (ERR_ENTITY_NOT_FOUND)\n"]);
  });

  it('[docs-module-r-98mvk] colliding renamed entry keys each answer their own record by shown key and never another record', async () => {
    const sb = fresh(staged);
    await putDocs(sb, 'posix', {
      'demo-orders/collide': '@doc capability collide\n  repo: demo-orders\n  description: "Colliding keys"\n  sources: [src/**]\n  keywords: [collide]\n\n@dependencies\n  - target: a b\n    nature: internal\n    why: "one"\n  - target: a-b\n    nature: internal\n    why: "two"\n',
    });
    const first = await docs(sb, ['get', 'demo-orders/collide/dependencies/a%20b']);
    expect([first.code, first.stderr]).toEqual([0, '']);
    expect(first.stdout).toBe('  - target: "a b"\n    nature: internal\n    why: "one"\n');
    const second = await docs(sb, ['get', 'demo-orders/collide/dependencies/a-b']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    expect(second.stdout).toBe('  - target: a-b\n    nature: internal\n    why: "two"\n');
    const missing = await docs(sb, ['get', 'demo-orders/collide/dependencies/missing']);
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([1, '', "ctx docs get: no entity 'dependencies/missing' in demo-orders/collide (ERR_ENTITY_NOT_FOUND)\n"]);
    const removed = await docs(sb, ['entry', 'demo-orders', 'collide', 'dependencies', 'a-b', '--remove', '--reason=gone']);
    expect([removed.code, removed.stderr]).toEqual([0, '']);
    const old = await docs(sb, ['get', 'demo-orders/collide/dependencies/a-b']);
    expect([old.code, old.stdout, old.stderr]).toEqual([1, '', "ctx docs get: no entity 'dependencies/a-b' in demo-orders/collide (removed: gone) (ERR_ENTITY_NOT_FOUND)\n"]);
    const kept = await docs(sb, ['get', 'demo-orders/collide/dependencies/a%20b']);
    expect([kept.code, kept.stderr]).toEqual([0, '']);
    expect(kept.stdout).toBe('  - target: "a b"\n    nature: internal\n    why: "one"\n');
  });

  it('[docs-module-r-98mvk] a removed non-colliding entry answers removed and why at its old address', async () => {
    const sb = fresh(staged);
    await putDocs(sb, 'posix', {
      'demo-orders/remtest': '@doc capability remtest\n  repo: demo-orders\n  description: "Removed entry answers"\n  sources: [src/**]\n  keywords: [remtest]\n\n@dependencies\n  - target: core\n    nature: internal\n    why: "one"\n\n@see_also\n  - ref: other-doc\n    why: "neighbor"\n',
    });
    const removed = await docs(sb, ['entry', 'demo-orders', 'remtest', 'dependencies', 'core', '--remove', '--reason=gone neighbor']);
    expect([removed.code, removed.stderr]).toEqual([0, '']);
    const old = await docs(sb, ['get', 'demo-orders/remtest/dependencies/core']);
    expect([old.code, old.stdout, old.stderr]).toEqual([1, '', "ctx docs get: no entity 'dependencies/core' in demo-orders/remtest (removed: gone neighbor) (ERR_ENTITY_NOT_FOUND)\n"]);
  });

  it('[docs-module-r-98mvk] collided removed entries answer their own reason and refuse when two removals collide', async () => {
    const sb = fresh(staged);
    await putDocs(sb, 'posix', {
      'demo-orders/collide2': '@doc capability collide2\n  repo: demo-orders\n  description: "Colliding removed keys"\n  sources: [src/**]\n  keywords: [collide]\n\n@dependencies\n  - target: a b\n    nature: internal\n    why: "one"\n  - target: a-b\n    nature: internal\n    why: "two"\n',
    });
    const second = await docs(sb, ['entry', 'demo-orders', 'collide2', 'dependencies', 'a-b', '--remove', '--reason=second gone']);
    expect([second.code, second.stderr]).toEqual([0, '']);
    const oldSecond = await docs(sb, ['get', 'demo-orders/collide2/dependencies/a-b']);
    expect([oldSecond.code, oldSecond.stdout, oldSecond.stderr]).toEqual([1, '', "ctx docs get: no entity 'dependencies/a-b' in demo-orders/collide2 (removed: second gone) (ERR_ENTITY_NOT_FOUND)\n"]);
    const first = await docs(sb, ['entry', 'demo-orders', 'collide2', 'dependencies', 'a%20b', '--remove', '--reason=first gone']);
    expect([first.code, first.stderr]).toEqual([0, '']);
    const ambiguous = await docs(sb, ['get', 'demo-orders/collide2/dependencies/a-b']);
    expect([ambiguous.code, ambiguous.stdout, ambiguous.stderr]).toEqual([1, '', "ctx docs get: no entity 'dependencies/a-b' in demo-orders/collide2 (ERR_ENTITY_NOT_FOUND)\n"]);
  });

  it.each([
    ['an absent entity', 'demo-orders/order-flow/order-flow-p9', "ctx docs get: no entity 'order-flow-p9' in demo-orders/order-flow (ERR_ENTITY_NOT_FOUND)\n"],
    ['an absent doc', 'demo-orders/nodoc/header', 'ctx docs get: no such doc: demo-orders/nodoc (ERR_ENTITY_NOT_FOUND)\n'],
    ['a path without a key', 'demo-orders/order-flow', "ctx docs get: malformed path 'demo-orders/order-flow' (<repo>/<slug>/<key>) (ERR_INVALID_ARGUMENT)\n"],
    ['a malformed repo', 'demo orders/order-flow/header', 'ctx docs get: malformed repo: demo orders (ERR_INVALID_ARGUMENT)\n'],
    ['a flag', '--json', "ctx docs get: unknown option '--json' (ctx docs get <repo>/<slug>/<key>) (ERR_INVALID_ARGUMENT)\n"],
  ])('[docs-module-r-98mvk] refuses %s rc 1 with one line, nothing on stdout', async (_, path, line) => {
    const r = await docs(fresh(staged), ['get', path]);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', line]);
  });

  it('[docs-module-r4] a sole --help or -h prints the table ctx docs help get prints rc 0, and the table names the path forms', async () => {
    const sb = fresh(staged);
    const help = await docs(sb, ['help', 'get']);
    expect(help.code).toBe(0);
    for (const flag of ['--help', '-h']) {
      const r = await docs(sb, ['get', flag]);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, help.stdout, '']);
    }
    expect(help.stdout).toContain('ctx docs get <repo>/<slug>/<key>');
    expect(help.stdout).toContain('every ASCII byte outside letters, digits, and - _ . / : , + @ is written %XX in uppercase hex');
    expect(help.stdout).toContain('(workspace/system-map/components/store%20module)');
    const bare = await docs(sb, ['get']);
    expect([bare.code, bare.stderr]).toEqual([1, 'Usage: ctx docs get <repo>/<slug>/<key>\n']);
  });
});
