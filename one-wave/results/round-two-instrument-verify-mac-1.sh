#!/bin/sh
# Cargo-side Mac verification at the trial head; every output saved raw.
set -u
OUT=$1
W=$2
cd "$W/base" || exit 9

run() {
  slug=$1
  shift
  "$@" > "$OUT/round-two-verify-$slug.out" 2> "$OUT/round-two-verify-$slug.err"
  rc=$?
  printf '%s\n' "$rc" > "$OUT/round-two-verify-$slug.rc"
  echo "$slug rc=$rc"
}

run fmt cargo fmt --all -- --check
run check-host cargo check --locked --workspace --all-targets
run clippy-host cargo clippy --locked --workspace --all-targets -- -D warnings
run check-windows cargo check --locked --workspace --all-targets --target x86_64-pc-windows-msvc
run clippy-windows cargo clippy --locked --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
run test-workspace cargo test --locked --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps > "$OUT/round-two-verify-doc.out" 2> "$OUT/round-two-verify-doc.err"
rc=$?
printf '%s\n' "$rc" > "$OUT/round-two-verify-doc.rc"
echo "doc rc=$rc"
cd "$W" || exit 9
cargo test --locked --manifest-path extensions/docs-discipline/rust/Cargo.toml > "$OUT/round-two-verify-docs-extension.out" 2> "$OUT/round-two-verify-docs-extension.err"
rc=$?
printf '%s\n' "$rc" > "$OUT/round-two-verify-docs-extension.rc"
echo "docs-extension rc=$rc"
