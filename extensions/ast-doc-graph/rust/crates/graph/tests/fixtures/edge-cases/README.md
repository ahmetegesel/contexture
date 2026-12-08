# The phase 1 extractor edge-case corpus

The fixtures are small TypeScript and TSX sources, each aimed at one group of
the compiler API extractor's rules: export and default wrappers, class and
object members, constructor calls, variables, interfaces, aliases, enums,
JSDoc, signatures, call targets, line numbers, and ignored or empty files.

The reference JSONL is the current compiler API extractor's output over the
same fixtures, not a hand-written golden:

```sh
cd <this folder>
AST_DOC_GRAPH_TYPESCRIPT=<checkout>/tests/node_modules/typescript \
  bun <checkout>/extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/extractors/ts/extract-ts.ts \
  --project-root "$PWD" $(cat files.txt) \
  --out-symbols reference/symbols.jsonl --out-edges reference/edges.jsonl
```

Regenerating requires the tests' TypeScript package (6.0.3 at this HEAD). The
test `crates/graph/tests/edge_cases.rs` extracts each fixture and compares every
symbol field and the edge multiset exactly against this reference.
