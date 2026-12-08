# The phase 3 loader reference

The oracle for the loader's full mini-repository run: the shell pipeline at
1dcd1152 over `extensions/ast-doc-graph/tests/fixtures/mini-repo`, walk mode.
The files are the shell extractors' JSONL plus the full edge list and the
indexed-file hashes exported from the shell loader's SQLite database, never
hand-written.

```sh
cd <repository root>
FIXTURE=extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/loader-mini
MODULE=extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph
MINI=.contexture/tmp/graph-phase-3/oracle/mini

AST_DOC_GRAPH_TYPESCRIPT=<checkout>/tests/node_modules/typescript \
  bun "$MODULE/extractors/ts/extract-ts.ts" --project-root "$PWD/$MINI" \
  "$PWD/$MINI/src/cart/store.ts" "$PWD/$MINI/src/orders/price.ts" \
  "$PWD/$MINI/src/orders/validate.ts" \
  --out-symbols "$FIXTURE/symbols.jsonl" --out-edges <the run's edges.jsonl>
bun "$MODULE/extractors/docs/extract-docs.ts" --project-root "$PWD/$MINI" \
  --docs-root docs "$PWD/$MINI/docs/orders/order-flow.md" \
  --out-docs "$FIXTURE/docs.jsonl" --out-rules "$FIXTURE/rules.jsonl" \
  --out-pitfalls "$FIXTURE/pitfalls.jsonl"

# the shell pipeline through a drawer holding .contexture, with the mini repo
# as --repo-root; the loader database given to --db
sqlite3 -json <the run's graph.db> \
  "SELECT source,target,kind FROM edges ORDER BY rowid;" > edges.json
sqlite3 -json <the run's graph.db> \
  "SELECT file,hash FROM indexed_files ORDER BY file;" > indexed.json
# edges.json flattens to edges.jsonl, one object per line; indexed.json becomes
# {"file","hash","mode":"walk"} per line.

The counts at this HEAD: 6 symbols; 21 edges (CALLS 5, DEFINES 7, COVERS 6,
GOVERNS 2, WARNS 1); 1 doc, 2 rules, 1 pitfall; 4 indexed files.
