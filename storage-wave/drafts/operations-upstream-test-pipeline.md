# corpus draft for the workspace operations test step: the upstream test pipeline

Target: `workspace/operations` test entry `Run the upstream test pipeline` (detail field).

Reason: the release gate's exact chain is now `bun run test:harness-plugins && cargo test --locked
--manifest-path ../base/Cargo.toml && bun run test:extensions && bun support/run-set.ts fast
--ceiling && bun support/run-set.ts heavy --ceiling && VITEST_PRERELEASE=1 vitest run`; the
hosted test legs run fmt, clippy, cargo test, the harness-plugins bun suite, and every vitest
project on Linux alone (the hosted macOS row is dropped; macOS on ARM is verified on this Mac alone), and on Windows run fmt, clippy, a release build and cargo test and
the native core's 14 projects in four steps on each of the x64 and arm64 triples; the product
runs with the builtin modules and the storage front door answering in process; and the native
behavior test is 96 unconditional plus 8 conditional store.cond steps (104 declared). Only the
detail changes; `step` and `evidence` stay as stored.

The full step-six-to-head docs check also names `storage-wave/gate.ts` uncovered by any doc
(a source added by the storage wave's step seven, already changed at head); the same operations
doc takes the glob so the coverage is clean after landing.

Exact verb forms after landing:

```
ctx docs header workspace operations --add-source="storage-wave/**"
ctx docs entry workspace operations test "Run the upstream test pipeline" --stdin=detail < storage-wave/drafts/operations-upstream-test-pipeline.detail.txt
```

After applying, run `ctx docs audit` and `ctx docs check --since=<base>` from the main checkout.
