# The mini repository doc reference

The code graph's mini repository, `extensions/ast-doc-graph/tests/fixtures/mini-repo`,
carries one doc, `docs/orders/order-flow.md`, with 2 rules and 1 pitfall. Its
reference is the current extractor's output over that root:

```sh
cd <repository root>
FIXTURE=extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/docs-mini
MINI=extensions/ast-doc-graph/tests/fixtures/mini-repo
node extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/extractors/docs/extract-docs.ts \
  --project-root "$MINI" --docs-root docs \
  --out-docs "$FIXTURE/reference/docs.jsonl" \
  --out-rules "$FIXTURE/reference/rules.jsonl" \
  --out-pitfalls "$FIXTURE/reference/pitfalls.jsonl"
```

Node 26 strips the TypeScript types natively; an older Node runs the shipped
`extract-docs.sh` wrapper.
