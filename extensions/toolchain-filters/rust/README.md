# toolchain-filter: the extension's stream filters in Rust

One std-only program carries the extension's five filters. The mode is the first argument:

```text
toolchain-filter cargo-test
toolchain-filter compiler-errors
toolchain-filter go-test
toolchain-filter pytest
toolchain-filter vitest
```

The program reads the captured, ANSI-stripped stream on stdin, reads the wrapped command's exit
code from `COMPACT_EXIT`, and writes the shortened stream on stdout. It reproduces the extension's
original five awk filters byte for byte, including the fail-safe fallbacks and the
`compiler-errors` false-green notice.

## Build

The crate is its own workspace with its own `Cargo.lock` and `target/`, so the base workspace's
build and lockfile never see it. From the repository root:

```sh
cargo build --release --manifest-path extensions/toolchain-filters/rust/Cargo.toml
cargo test --manifest-path extensions/toolchain-filters/rust/Cargo.toml
```

The manifest declares one source file per released triple. Build the triple, then place the
binary at the path its `# binary:` line names:

```sh
cargo build --release --manifest-path extensions/toolchain-filters/rust/Cargo.toml --target aarch64-apple-darwin
mkdir -p extensions/toolchain-filters/rust/dist/aarch64-apple-darwin
cp extensions/toolchain-filters/rust/target/aarch64-apple-darwin/release/toolchain-filter \
   extensions/toolchain-filters/rust/dist/aarch64-apple-darwin/toolchain-filter
```

The six release triples and their source paths:

| Triple | Source file |
|---|---|
| `aarch64-apple-darwin` | `dist/aarch64-apple-darwin/toolchain-filter` |
| `x86_64-apple-darwin` | `dist/x86_64-apple-darwin/toolchain-filter` |
| `x86_64-unknown-linux-musl` | `dist/x86_64-unknown-linux-musl/toolchain-filter` |
| `aarch64-unknown-linux-musl` | `dist/aarch64-unknown-linux-musl/toolchain-filter` |
| `x86_64-pc-windows-msvc` | `dist/x86_64-pc-windows-msvc/toolchain-filter.exe` |
| `aarch64-pc-windows-msvc` | `dist/aarch64-pc-windows-msvc/toolchain-filter.exe` |

A triple the local toolchain cannot link is still checked with `cargo check --target <triple>`
when its standard library target is installed. A musl build needs a musl linker; the Windows msvc
builds need the MSVC linker. `dist/` is build output and ignored, so a release carries the
matching binaries by the route its shipping decision names.

## Install shape

The extension manifest installs the matching file at
`.contexture/extensions/modules/toolchain-filters/bin/toolchain-filter`, one installed path for
every platform, and the module declares the five filters as:

```text
# filter: cargo-test bin/toolchain-filter cargo-test
# filter: compiler-errors bin/toolchain-filter compiler-errors
# filter: go-test bin/toolchain-filter go-test
# filter: pytest bin/toolchain-filter pytest
# filter: vitest bin/toolchain-filter vitest
```

The engine resolves a program with a slash relative to the module folder, so the installed binary
is the program and the mode is its argument. The installer copies the binary with mode 755 and
writes its ignore line at the extension root, so the machine's binary never enters git.
