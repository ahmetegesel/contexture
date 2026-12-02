import { createHash } from 'node:crypto';
import { beforeAll, describe, expect, it } from 'vitest';
import { fresh, seed } from '@support/snapshot';
import type { Driver } from '@support/stage';
import { store } from '@support/store';
import { addModule, docs, putDocs } from '../support/corpus';

const EOL = '@doc capability with-eol\n  repo: wtest\n  description: "ends with a newline"\n  sources: [src/x.sh]\n  keywords: [read]\n';
const NOEOL = '@doc capability no-eol\n  repo: wtest\n  description: "no final newline"\n  sources: [src/y.sh]';
const sha = (s: string | Buffer): string => createHash('sha256').update(s).digest('hex');

const DRIVERS: Driver[] = ['posix', 'fixture'];

describe('ctx docs read: the stored bytes at the logical address and the hash only form', { concurrent: true }, () => {
  const seeds = new Map<Driver, string>();
  beforeAll(async () => {
    for (const driver of DRIVERS) {
      seeds.set(driver, await seed(async (sb) => {
        addModule(sb);
        await putDocs(sb, driver, { 'wtest/unit': EOL, 'wtest/noeol': NOEOL, 'other/one': EOL });
      }, driver, `read-doc-${driver}`));
    }
  });

  it.for(DRIVERS)('[docs-module-r27] a doc read by <repo> <slug> prints exactly its stored bytes, a no-EOL doc included (%s)', async (driver) => {
    for (const [slug, want] of [['unit', EOL], ['noeol', NOEOL]] as const) {
      const r = await docs(fresh(seeds.get(driver)!), ['read', 'wtest', slug]);
      expect([r.code, r.stdout, r.stderr]).toEqual([0, want, '']);
    }
  });

  it.for(DRIVERS)('[docs-module-r27] the logical address docs/<repo>/<slug>.md names the same bytes, whatever prefix the caller put before docs/ (%s)', async (driver) => {
    for (const address of ['docs/wtest/unit.md', 'a/b/docs/wtest/unit.md']) {
      const r = await docs(fresh(seeds.get(driver)!), ['read', address]);
      expect([address, r.code, r.stdout]).toEqual([address, 0, EOL]);
    }
  });

  it.for(DRIVERS)('[docs-module-r27, docs-module-r28] --hash answers every doc at its logical address with the sha256 of its stored bytes (%s)', async (driver) => {
    const sb = fresh(seeds.get(driver)!);
    const r = await docs(sb, ['read', '--hash']);
    expect([r.code, r.stderr]).toEqual([0, '']);
    expect(r.stdout.trimEnd().split('\n').sort()).toEqual([
      `docs/other/one.md\t${sha(EOL)}`,
      `docs/wtest/noeol.md\t${sha(NOEOL)}`,
      `docs/wtest/unit.md\t${sha(EOL)}`,
    ]);
  });

  it.for(DRIVERS)('[docs-module-r28] --hash narrows to a repo and to a doc (%s)', async (driver) => {
    const sb = fresh(seeds.get(driver)!);
    const repo = await docs(sb, ['read', '--hash', 'wtest']);
    expect(repo.code).toBe(0);
    expect(repo.stdout).not.toContain('other/one');
    expect(repo.stdout).toContain(`docs/wtest/unit.md\t${sha(EOL)}`);
    const one = await docs(sb, ['read', '--hash', 'wtest', 'unit']);
    expect([one.code, one.stdout]).toEqual([0, `docs/wtest/unit.md\t${sha(EOL)}\n`]);
  });

  it.for(DRIVERS)('[docs-module-r27] null check: a changed byte changes the bytes and the hash (%s)', async (driver) => {
    const sb = fresh(seeds.get(driver)!);
    const changed = EOL.replace('ends with a newline', 'ends with a newline!');
    await store(sb, driver).put('docs', 'wtest/unit', changed).then((r) => expect(r.code).toBe(0));
    const bytes = await docs(sb, ['read', 'wtest', 'unit']);
    expect(bytes.stdout).toBe(changed);
    expect(bytes.stdout).not.toBe(EOL);
    const hash = await docs(sb, ['read', '--hash', 'wtest', 'unit']);
    expect(hash.stdout).toContain(sha(changed));
    expect(hash.stdout).not.toContain(sha(EOL));
  });

  it.for(DRIVERS)('[docs-module-r27] refuses a missing doc, a missing repo, and a bare invocation (%s)', async (driver) => {
    const sb = fresh(seeds.get(driver)!);
    const missing = await docs(sb, ['read', 'wtest', 'nosuch']);
    expect([missing.code, missing.stdout, missing.stderr]).toEqual([1, '', 'ctx docs read: no such doc: wtest/nosuch (ERR_ENTITY_NOT_FOUND)\n']);
    const repo = await docs(sb, ['read', '--hash', 'nosuch']);
    expect([repo.code, repo.stderr]).toEqual([1, 'ctx docs read: no such repo: nosuch (ERR_ENTITY_NOT_FOUND)\n']);
    const bare = await docs(sb, ['read']);
    expect([bare.code, bare.stdout]).toEqual([1, '']);
    expect(bare.stderr).toContain('the read names one doc');
  });

  it.for(DRIVERS)('[docs-module-r27] an empty corpus refuses --hash rc 1, never an empty success (%s)', async (driver) => {
    const empty = await seed(async (sb) => addModule(sb), driver, `read-empty-${driver}`);
    const r = await docs(fresh(empty), ['read', '--hash']);
    expect([r.code, r.stdout, r.stderr]).toEqual([1, '', 'ctx docs read: the corpus is empty\n']);
  });

  it.for(DRIVERS)('[docs-module-r27] a repo named docs is addressable in every form (%s)', async (driver) => {
    const own = await seed(async (sb) => {
      addModule(sb);
      await putDocs(sb, driver, { 'docs/odd': EOL });
    }, driver, `read-doc-repo-docs-${driver}`);
    const direct = await docs(fresh(own), ['read', 'docs', 'odd']);
    expect([direct.code, direct.stdout]).toEqual([0, EOL]);
    const address = await docs(fresh(own), ['read', 'docs/docs/odd.md']);
    expect([address.code, address.stdout]).toEqual([0, EOL]);
    const hash = await docs(fresh(own), ['read', '--hash', 'docs/docs/odd.md']);
    expect([hash.code, hash.stdout]).toEqual([0, `docs/docs/odd.md\t${sha(EOL)}\n`]);
  });
});
