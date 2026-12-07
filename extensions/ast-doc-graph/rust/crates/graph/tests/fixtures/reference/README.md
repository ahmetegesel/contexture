# The phase 0 reference corpus

The 61-file TypeScript corpus is every tracked `.ts`/`.tsx` file under
`extensions/` in the repository checkout, listed repository-relative in
`files.txt`. The symbols and edges are the output of the current compiler API
extractor, not a hand-written golden:

```sh
cd <repository root>
AST_DOC_GRAPH_TYPESCRIPT=<checkout>/tests/node_modules/typescript \
  bun extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/extractors/ts/extract-ts.ts \
  --project-root "$PWD" $(cat files.txt) \
  --out-symbols symbols.jsonl --out-edges edges.jsonl
```

Regenerating requires the tests' TypeScript package (6.0.3 at the phase 0
HEAD). The comparator in `crates/graph/src/compare.rs` checks every symbol key,
every field, and every edge exactly; the counts at this HEAD are 380 symbols
and 1,309 edges.
