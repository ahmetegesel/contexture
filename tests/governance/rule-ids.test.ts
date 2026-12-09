import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { ROOT } from '../support/root';
import { citations, coverage, reasonsTable, rustCitations } from '../support/rules';
import { sandbox } from '../support/sandbox';
import { put } from '../support/tree';

// the coverage reporter's two blind spots found by the move-record review and the install
// cluster: a grammar class read as an id, and the record crate's Rust ids invisible to the
// vitest title reader. The plant reads a Rust comment and a grammar class; the live read names
// the moved ids; the table stays the reason surface for ids no layer proves.
describe('the rule-id reader and the crate-side citations', () => {
  it('reads the bracket form and refuses a grammar class', () => {
    expect(citations('[the-record-r20] a case')).toEqual({ ids: ['the-record-r20'], offForm: [] });
    expect(citations('[a-z] [a-z0-9] grammar classes')).toEqual({ ids: [], offForm: [] });
  });

  it('reads the record crate\'s moved ids from its source comments', () => {
    const rust = rustCitations(ROOT);
    const ids = new Set(rust.map((c) => c.id));
    for (const id of ['the-record-r20', 'the-record-r7', 'the-record-r8', 'the-record-r11', 'the-record-r-ftait', 'the-record-p1', 'the-record-p4']) {
      expect(ids.has(id), id).toBe(true);
    }
    expect(rust.find((c) => c.id === 'the-record-r20')?.where).toContain('base/crates/record/tests/golden.rs');
    // the reporter names them crate-owned, not as a vitest pass
    const corpus = { root: ROOT, docs: [{ repo: 'workspace', slug: 'the-record', contract: ['the-record-r20'], responsibilities: [], pitfalls: [] }] };
    const result = coverage([], corpus, reasonsTable(''), [], rust);
    expect(result.crate['the-record-r20']).toBeDefined();
    expect(result.docs[0]?.crate).toEqual(['the-record-r20']);
    expect(result.docs[0]?.uncovered).toEqual([]);
    expect(result.tests['the-record-r20']).toBeUndefined();
  });

  it('a planted Rust comment reads one id and a grammar class reads none', () => {
    const dir = sandbox('rule-ids');
    mkdirSync(join(dir, 'base/crates/probe/tests'), { recursive: true });
    put(join(dir, 'base/crates/probe/tests/probe.rs'), '/// P1 [the-record-r20] a case\n// [a-z] a grammar class\n');
    expect(rustCitations(dir)).toEqual([{ id: 'the-record-r20', where: 'base/crates/probe/tests/probe.rs P1' }]);
  });

  it('the rule-reasons table is well formed beside the crate read', () => {
    const table = reasonsTable(readFileSync(join(ROOT, 'tests/support/rule-reasons.txt'), 'utf8'));
    expect(table.malformed).toEqual([]);
    expect(table.reasons.size).toBe(2);
  });
});
