# The phase 0 reference corpus

The 61-file TypeScript corpus is the phase 0 set: every tracked `.ts`/`.tsx`
file under `extensions/` at 1dcd1152, listed repository-relative in
`files.txt`. The list is frozen; the port's own fixtures under
`extensions/ast-doc-graph/rust/` join no corpus. The symbols and edges are the
output of the current compiler API extractor, not a hand-written golden:

```sh
cd <repository root>
FIXTURE=extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/reference
AST_DOC_GRAPH_TYPESCRIPT=<checkout>/tests/node_modules/typescript \
  bun extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/extractors/ts/extract-ts.ts \
  --project-root "$PWD" $(cat "$FIXTURE/files.txt") \
  --out-symbols "$FIXTURE/symbols.jsonl" --out-edges "$FIXTURE/edges.jsonl"
```

Regenerating requires the tests' TypeScript package (6.0.3 at this HEAD). The
comparator in `crates/graph/src/compare.rs` checks every symbol key, every
field, and every edge exactly; the counts at this HEAD are 380 symbols and
1,309 edges.
