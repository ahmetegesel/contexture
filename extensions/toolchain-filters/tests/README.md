# tests: the extension's filter test material

Upstream only: the pairs ship with the extension under `extensions/toolchain-filters/`, but an adopting workspace carries no test material; the `tests/` folder lives with the extension, is never copied, and the upstream runner may invoke it. Read `tests/README.md` at the repository root first: it carries the full contract (why the pairs exist, how the harness works, how to maintain them).

- `<filter>-<case>.in` and `<filter>-<case>.expected`: the pairs for the extension's filters, one pair group per mode.
- `mechanics/compact-false-green.in` and `.expected`: a tsc capture for the notice-only false-green mechanics case.
- The Rust crate at `../rust/` carries the five modes; `cargo test --manifest-path extensions/toolchain-filters/rust/Cargo.toml` runs every pair through the built binary with the engine's clean input and `COMPACT_EXIT`, byte for byte.
- The vitest project `toolchain-filters` runs them (`bun run test:toolchain-filters` from the repository's `tests/`): `staged.ts` builds the crate once, stages the extension's module tree and the built host binary at `bin/toolchain-filter` into the sandbox, `pairs.test.ts` pipes each pair through `ctx run --filter=<filter>`, and `mechanics.test.ts` carries the ANSI strip and the notice-only false green.
- Roots: real vitest and jest captures, tsc and clang captures, pytest captures, and the extension's original cargo and go captures.
