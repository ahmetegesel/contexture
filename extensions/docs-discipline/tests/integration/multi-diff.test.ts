import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { exec, type Run } from '@support/exec';
import { holdMove } from '@support/locks';
import { fresh } from '@support/snapshot';
import { store } from '@support/store';
import { docs, putDocs, stageSeed } from '../support/corpus';
import { fixture, ID_SEED } from '../support/edit';
import { CTX } from '@support/ctx';

// The multi-doc verbs and the removal against the shell wrappers that served them: the same
// arguments on two copies of one corpus must answer the same bytes, the same exit code, and
// leave the same stored docs. The shell programs stay the oracle until phase F deletes them.
const MODULE_REL = '.contexture/extensions/modules/docs';
const KEYS = ['wtest/unit', 'wtest/conv', 'wtest/map'];

const read = (name: string): string => readFileSync(fixture(name), 'utf8');
const CORPUS = (): Record<string, string> => ({
  'wtest/unit': read('unit.md'),
  'wtest/conv': read('conv.md'),
  'wtest/map': read('map.md'),
});

interface Case {
  name: string;
  steps: string[][];
  env?: Record<string, string>;
  freeze?: boolean;
}

// The whole-corpus scope is compared natively only: the shell's docs_multi runs its batch
// encoder with the repo list still on stdin, and awk in batch mode drains that list, so a
// whole-corpus sweep whose first changed repo encodes a plan stops after that repo. The port
// follows the contract ("edit every doc of the scope") and the departure is named in the
// phase D report; the parity cases below stay on the scopes the shell answers correctly.
const CASES: Case[] = [
  {
    name: 'replace over one repo',
    steps: [['replace', 'wtest', '--old=invariant holds', '--new=invariant stands', '--count=2']],
  },
  {
    name: 'replace over one doc, dry',
    steps: [['replace', 'wtest', 'unit', '--old=Delegate the rest', '--new=Delegate the others', '--count=1', '--dry-run']],
  },
  {
    name: 'replace whose count is stale names the real count',
    steps: [['replace', 'wtest', 'unit', '--old=invariant holds', '--new=x', '--count=5']],
  },
  {
    name: 'replace that breaks the grammar names the audit and writes nothing',
    steps: [['replace', 'wtest', 'unit', '--old=@contract', '--new=@bogus', '--count=1']],
  },
  {
    name: 'replace with no hit and count zero says so',
    steps: [['replace', 'wtest', 'conv', '--old=no such text', '--new=x', '--count=0']],
  },
  {
    name: 'replace old equal to new refuses',
    steps: [['replace', '--old=same', '--new=same', '--count=1']],
  },
  {
    name: 'replace count not a number refuses',
    steps: [['replace', '--old=a', '--new=b', '--count=two']],
  },
  {
    name: 'replace a malformed repo refuses',
    steps: [['replace', 'bad repo', '--old=a', '--new=b', '--count=1']],
  },
  {
    name: 'replace an absent doc refuses',
    steps: [['replace', 'wtest', 'nosuch', '--old=a', '--new=b', '--count=1']],
  },
  {
    name: 'ids over one repo, dry',
    steps: [['ids', 'wtest', '--dry-run']],
    env: { DOCS_ID_SEED: ID_SEED },
  },
  {
    name: 'ids keys the repo and the rerun keys nothing',
    steps: [
      ['ids', 'wtest', '--dry-run'],
      ['ids', 'wtest'],
      ['ids', 'wtest'],
    ],
    env: { DOCS_ID_SEED: ID_SEED },
  },
  {
    name: 'ids a malformed repo refuses',
    steps: [['ids', 'bad repo']],
  },
  {
    name: 'remove dry prints the stored doc',
    steps: [['remove', 'wtest', 'unit', '--dry-run']],
  },
  {
    name: 'remove deletes the doc',
    steps: [['remove', 'wtest', 'unit']],
  },
  {
    name: 'remove an absent doc refuses',
    steps: [['remove', 'wtest', 'nosuch']],
  },
  {
    name: 'remove without both names prints its usage',
    steps: [['remove', 'wtest']],
  },
  {
    name: 'remove a malformed repo refuses',
    steps: [['remove', 'bad repo', 'unit']],
  },
  {
    name: 'the storage freeze refuses replace under its own name',
    steps: [['replace', 'wtest', 'unit', '--old=Delegate the rest', '--new=Delegate the others', '--count=1']],
    freeze: true,
  },
  {
    name: 'the storage freeze refuses ids under its own name',
    steps: [['ids', 'wtest']],
    freeze: true,
  },
  {
    name: 'the storage freeze refuses remove under its own name',
    steps: [['remove', 'wtest', 'unit']],
    freeze: true,
  },
];

let base: string;
beforeAll(async () => {
  base = await stageSeed('posix', 'multi-diff', (sb) => putDocs(sb, 'posix', CORPUS()));
  if (!existsSync(join(base, MODULE_REL, 'bin/docs'))) {
    throw new Error('the native docs program is not placed at the module: build extensions/docs-discipline/rust and copy it to bin/docs');
  }
});

function shell(sb: string, args: string[], env: Record<string, string>): Promise<Run> {
  return exec(join(sb, MODULE_REL, 'scripts', args[0] ?? ''), args.slice(1), {
    cwd: sb,
    env: {
      CTX_MODULE: 'docs',
      CTX_MODULE_DIR: join(sb, MODULE_REL),
      CTX_BIN: CTX,
      CTX_ROOT: sb,
      GIT_CEILING_DIRECTORIES: dirname(sb),
      ...env,
    },
  });
}

async function corpus(sb: string): Promise<Record<string, [number, string]>> {
  const out: Record<string, [number, string]> = {};
  for (const key of KEYS) {
    const r = await store(sb, 'posix').get('docs', key);
    out[key] = [r.code, r.stdout];
  }
  return out;
}

const norm = (r: Run): { code: number; stdout: string; stderr: string } => ({ code: r.code, stdout: r.stdout, stderr: r.stderr });

describe('the multi-doc verbs and the removal answer what the shell programs answer', { concurrent: true }, () => {
  it.for(CASES)('$name', async (c) => {
    const oracle = fresh(base);
    const native = fresh(base);
    const releaseOracle = c.freeze ? holdMove(oracle, 'fixture', 'live') : undefined;
    const releaseNative = c.freeze ? holdMove(native, 'fixture', 'live') : undefined;
    try {
      for (const args of c.steps) {
        const want = await shell(oracle, args, c.env ?? {});
        const got = await docs(native, args, { env: c.env ?? {} });
        expect(norm(got), `ctx docs ${args.join(' ')}`).toEqual(norm(want));
        expect(await corpus(native)).toEqual(await corpus(oracle));
      }
    } finally {
      releaseOracle?.();
      releaseNative?.();
    }
  });

  it('a whole-corpus ids reaches every repo, the shell stdin-drained sweep notwithstanding', async () => {
    const sb = fresh(base);
    const r = await docs(sb, ['ids', '--dry-run'], { env: { DOCS_ID_SEED: ID_SEED } });
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('docs ids: demo-orders/order-flow keyed 4');
    expect(r.stdout).toContain('docs ids: demo-web/cart-ui keyed 4');
    expect(r.stdout).toContain('docs ids: wtest/unit keyed 4');
    expect(r.stdout).toContain('ctx docs ids: dry run: 12 in 3 docs, nothing written');
  });

  it('a whole-corpus replace counts and rewrites every repo, not only the first changed one', async () => {
    const sb = fresh(base);
    const created = await docs(sb, ['new', 'otest', 'second', '--kind=structural', '--description=invariant holds here', '--sources=src/second/**', '--keywords=second']);
    expect(created.code, created.stderr).toBe(0);
    const r = await docs(sb, ['replace', '--old=invariant holds', '--new=invariant stands', '--count=3']);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toContain('3 replaced in 2 docs');
    const one = await store(sb, 'posix').get('docs', 'wtest/unit');
    const two = await store(sb, 'posix').get('docs', 'otest/second');
    expect(one.stdout).not.toContain('invariant holds');
    expect(two.stdout).not.toContain('invariant holds');
    expect(two.stdout).toContain('invariant stands');
  });

  // The shell's `test` cannot compare a count past its integer range: `[ total -ne count ]`
  // errors and reads false, so the wrapper skips its own exact-count check and writes. The
  // port follows the map's contract (a mismatch writes nothing) and refuses, so this case is
  // native only; the phase F changelog names the departure beside the whole-corpus sweep.
  it('a count past the shell integer range refuses and writes nothing', async () => {
    const sb = fresh(base);
    const before = await store(sb, 'posix').get('docs', 'wtest/unit');
    const r = await docs(sb, ['replace', 'wtest', 'unit', '--old=Delegate the rest', '--new=Delegate the others', '--count=99999999999999999999999']);
    expect(r.code, r.stderr).toBe(1);
    expect(r.stderr).toContain('1 occurrences in scope, --count says 99999999999999999999999; nothing written (ERR_INVALID_ARGUMENT)');
    const after = await store(sb, 'posix').get('docs', 'wtest/unit');
    expect(after.stdout).toBe(before.stdout);
  });

  // The cross-repo count check is phase D's own: a stale count refuses before the one batch
  // and leaves every touched repo as it was. The shell cannot answer this scope whole (the
  // stdin-drained sweep above), so the case is native only.
  it('a whole-corpus count mismatch across repos writes nothing and names every changed doc', async () => {
    const sb = fresh(base);
    const created = await docs(sb, ['new', 'otest', 'second', '--kind=structural', '--description=invariant holds here', '--sources=src/second/**', '--keywords=second']);
    expect(created.code, created.stderr).toBe(0);
    const beforeUnit = await store(sb, 'posix').get('docs', 'wtest/unit');
    const beforeSecond = await store(sb, 'posix').get('docs', 'otest/second');
    const r = await docs(sb, ['replace', '--old=invariant holds', '--new=invariant stands', '--count=5']);
    expect(r.code, r.stderr).toBe(1);
    expect(r.stderr).toContain('  otest/second: 1');
    expect(r.stderr).toContain('  wtest/unit: 2');
    expect(r.stderr).toContain('3 occurrences in scope, --count says 5; nothing written (ERR_INVALID_ARGUMENT)');
    const afterUnit = await store(sb, 'posix').get('docs', 'wtest/unit');
    const afterSecond = await store(sb, 'posix').get('docs', 'otest/second');
    expect(afterUnit.stdout).toBe(beforeUnit.stdout);
    expect(afterSecond.stdout).toBe(beforeSecond.stdout);
  });

  it('the native verb needs no shell program: with ids moved aside it still keys the corpus', async () => {
    const native = fresh(base);
    await exec('mv', [join(native, MODULE_REL, 'scripts', 'ids'), join(native, MODULE_REL, 'scripts', 'ids.away')], { cwd: native });
    const got = await docs(native, ['ids', 'wtest'], { env: { DOCS_ID_SEED: ID_SEED } });
    expect(got.code, got.stderr).toBe(0);
    expect(got.stdout).toContain('4 entries keyed');
  });
});
