# The docs discipline sample reference

The extension's own sample corpus, `extensions/docs-discipline/tests/sample`,
is the docs module's fixture set: 5 docs, 17 rules, and 3 pitfalls, the same
numbers the extension's `extract-docs.test.ts` asserts. The reference is the
current extractor's output over that root, so its doc ids read
`doc:<repo>:<slug>`:

```sh
cd <repository root>
FIXTURE=extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/docs-sample
SAMPLE=extensions/docs-discipline/tests/sample
node extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/extractors/docs/extract-docs.ts \
  --project-root "$SAMPLE" --docs-root docs \
  --out-docs "$FIXTURE/reference/docs.jsonl" \
  --out-rules "$FIXTURE/reference/rules.jsonl" \
  --out-pitfalls "$FIXTURE/reference/pitfalls.jsonl"
```

Node 26 strips the TypeScript types natively; an older Node runs the shipped
`extract-docs.sh` wrapper.
