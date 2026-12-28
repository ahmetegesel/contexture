import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, expect } from 'vitest';
import { CASE_SKIP_REASONS, caseSkip } from '../support/posix';
import { unitLock } from '../support/drawer';
import { holdLock } from '../support/locks';
import { pictureBefore, unitPicture } from '../support/picture';
import { ROOT } from '../support/root';
import { fresh, seed } from '../support/snapshot';
import { createLane, lane, must, run, seedUnit, unit } from '../support/unit';

// the seed installs the docs extension and drives its binary; the shipped extension's runtime is
// out of scope on Windows, so the whole file takes the one named skip there
const { describe, it } = caseSkip(CASE_SKIP_REASONS.extensions);

const D = '2026-09-27';
const U = 'e3-unit';
const refs = (...r: string[]): string[] => r.map((v) => `--ref=${v}`);
const UNITS = [{ unit: U, lanes: ['e3-lane'] }];
const freshBefore = pictureBefore(UNITS);

describe.concurrent('the full address refs on every write path through the verbs', () => {
  let sb0: string;
  // the picture of an untouched copy, taken once: every copy is a byte copy of the seed, so a
  // refusing case compares its own copy's picture after the refusal against this one
  let untouched: string;
  beforeAll(async () => {
    sb0 = await seed(async (sb) => {
      cpSync(join(ROOT, 'extensions/docs-discipline/.contexture'), join(sb, '.contexture'), { recursive: true });
      // the installer writes a module's declaration files as _decl records in its namespace; the
      // raw copy of the extension tree leaves them out, so plant them as an install would
      const declDir = join(ROOT, 'extensions/docs-discipline/.contexture/extensions/modules/docs/declarations');
      for (const name of readdirSync(declDir)) {
        const body = readFileSync(join(declDir, name));
        const parent = /^parent: "([^"]*)"/m.exec(body.toString('utf8'))?.[1] ?? '';
        const dest = join(sb, '.contexture/docs/_decl', ...(parent ? [parent, `${name}.md`] : [`${name}.md`]));
        mkdirSync(join(dest, '..'), { recursive: true });
        copyFileSync(join(declDir, name), dest);
      }
      // the source tree carries no installed binary: place the suite's release build at the path
      // the manifest names, as the installer does
      const docsBin = join(ROOT, 'extensions/docs-discipline/rust/target/release/docs');
      if (!existsSync(docsBin)) throw new Error('the docs binary is not built: the suite global setup builds it, or run cargo build --release in extensions/docs-discipline/rust');
      mkdirSync(join(sb, '.contexture/extensions/modules/docs/bin'), { recursive: true });
      copyFileSync(docsBin, join(sb, '.contexture/extensions/modules/docs/bin/docs'));
      await must(run(sb, ['docs', 'new', 'workspace', 'the-record', '--kind=structural', '--description=the record doc', '--sources=base/x', '--keywords=record']));
      await must(run(sb, ['store', 'put', 'containers/notes', '--description=the notes', '--minting=given', '--add-fields=text: optional line']));
      await must(run(sb, ['store', 'put', 'notes/n1', '--text=one']));
      await seedUnit(sb, U, 'end review checks');
      await must(unit(sb, 'record', U, '--what=the target', `--slug=${D}-e3-t`));
      await must(unit(sb, 'finding', 'add', U, 'E3_ONE', '--summary=one'));
      await must(unit(sb, 'task', 'add', U, 'e3-task', '--objective=a task'));
      await must(createLane(sb, U, 'e3-lane'));
    }, 'posix', 'input-refs');
    untouched = await freshBefore(sb0);
  });

  it('the picture taken once is the picture of every untouched copy, and a write that lands changes it', async () => {
    const sb = fresh(sb0);
    expect(await unitPicture(sb, U, ['e3-lane'])).toBe(untouched);
    await must(lane(sb, 'record', U, 'e3-lane', '--what=a write that lands'));
    expect(await unitPicture(sb, U, ['e3-lane'])).not.toBe(untouched);
  });

  it('E3-d [the-record-r9]: the checks run before the unit lock: a write of eight refs, one dangling, refuses while a live writer holds the lock, and a write of eight good refs lands once it is released', async () => {
    const sb = fresh(sb0);
    const eight = [`unit#${U}/entry/${D}-e3-t`, `unit#${U}/task/e3-task`, `unit#${U}/finding/E3_ONE`, `unit#${U}/lane/e3-lane/recipe`, 'store#notes/n1', 'docs#workspace/the-record/header', 'file#.contexture/config', 'file#./.contexture/config#dispatch'];
    const release = holdLock(sb, unitLock(U), 'live');
    try {
      const t0 = Date.now();
      const r = await unit(sb, 'record', U, '--what=held', ...refs(...eight.slice(0, 7), `unit#${U}/entry/${D}-nope`));
      expect([r.code, r.stderr]).toEqual([1, `record: error: ref 'unit#${U}/entry/${D}-nope': target not found (ERR_ENTITY_NOT_FOUND)\n`]);
      // below the product's 60 s unit lock wait and far above an immediate refusal: a check that
      // ran after the lock would wait out the held lock and read red here, and host load cannot
      // stretch an immediate refusal that far
      expect(Date.now() - t0).toBeLessThan(50_000);
      const pending = unit(sb, 'record', U, '--what=eight refs', `--slug=${D}-e8`, ...refs(...eight));
      await new Promise((res) => setTimeout(res, 300));
      release();
      expect((await pending).code).toBe(0);
    } finally {
      release();
    }
    expect((await unit(sb, 'entry', 'show', U, `${D}-e8`)).stdout.split('\n').filter((l) => l.startsWith('  REF: '))).toHaveLength(8);
  });
});
