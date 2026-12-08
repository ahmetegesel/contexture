# The phase 2 edge corpus

The 10 docs under `docs/` cover the grammar's shapes and the extractor's quirks:
the path-form and repo-form doc ids, contract rules with parenthetical evidence
groups, `in` and `at` tails, an anchored path, a quoted set, a call form, an
excluded keyword, a qname, repeated statements and repeated header slugs, the
pitfall id strip, a bang pitfall inside and before any block, the severity and
type defaults, multiline description, detail, and consequence scalars, a list
continued across lines, `@dependency_rules` read as contract rules, and a
block whose entries precede the file's `@doc` line.

The docs, rules, and pitfalls are the current extractor's output, not a
hand-written golden:

```sh
cd <repository root>
FIXTURE=extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/docs
node extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/extractors/docs/extract-docs.ts \
  --project-root "$FIXTURE" --docs-root docs \
  --out-docs "$FIXTURE/reference/docs.jsonl" \
  --out-rules "$FIXTURE/reference/rules.jsonl" \
  --out-pitfalls "$FIXTURE/reference/pitfalls.jsonl"
```

Node 26 strips the TypeScript types natively; an older Node runs the shipped
`extract-docs.sh` wrapper, which finds a tsx binary. The counts at this HEAD are
10 docs, 28 rules, and 11 pitfalls. The comparator in
`crates/graph/src/compare_docs.rs` checks every id, every field, and every
occurrence exactly.
