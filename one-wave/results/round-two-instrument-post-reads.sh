#!/bin/sh
# Post-migration reads on the migrated trial copy; every output saved raw.
set -u
OUT=$1
ROOT=$2
BIN=$3
cd "$ROOT" || exit 9
: > "$OUT/round-two-final-post-reads.txt"

run() {
  slug=$1
  shift
  env -u CTX_ROOT -u CTX_DIR CTX_CEILING_DIRECTORIES="$PWD" "$BIN" "$@" > "$OUT/round-two-final-post-$slug-stdout.txt" 2> "$OUT/round-two-final-post-$slug-stderr.txt"
  rc=$?
  printf '%s\n' "$rc" > "$OUT/round-two-final-post-$slug-rc.txt"
  out_bytes=$(wc -c < "$OUT/round-two-final-post-$slug-stdout.txt" | tr -d ' ')
  out_lines=$(wc -l < "$OUT/round-two-final-post-$slug-stdout.txt" | tr -d ' ')
  err_lines=$(wc -l < "$OUT/round-two-final-post-$slug-stderr.txt" | tr -d ' ')
  {
    printf '$ ctx %s\n' "$*"
    printf 'rc=%s stdout_bytes=%s stdout_lines=%s stderr_lines=%s\n' "$rc" "$out_bytes" "$out_lines" "$err_lines"
    if [ "$slug" = "docs-index" ]; then
      tail -n 1 "$OUT/round-two-final-post-$slug-stdout.txt" | sed 's/^/last_line=/'
    fi
    if [ "$slug" = "docs-read-hash-one" ]; then
      cat "$OUT/round-two-final-post-$slug-stdout.txt"
    fi
    if [ "$slug" = "unit-load-portable" ] || [ "$slug" = "unit-load-unified" ]; then
      head -n 1 "$OUT/round-two-final-post-$slug-stdout.txt"
    fi
    if [ "$slug" = "unit-list" ]; then
      head -n 14 "$OUT/round-two-final-post-$slug-stdout.txt"
    fi
  } >> "$OUT/round-two-final-post-reads.txt"
}

run docs-audit docs audit
run docs-index docs query --index
run docs-read-the-record docs read workspace the-record
run docs-read-hash-workspace docs read --hash workspace
run docs-read-hash-one docs read --hash workspace the-record
run store-get-detail store get detail/unified-ecosystem--build-the-record-as-pieces--20
run unit-get-store-detail unit get store#detail/unified-ecosystem--build-the-record-as-pieces--20
run unit-get-finding unit get one-wave-records-and-commands/finding/MASTER_HUB_ROUND_TRIP_RULE
run unit-load-portable unit load portable-runtime
run unit-load-unified unit load unified-ecosystem
run unit-list unit list
run unit-list-all unit list --all
run ideas-get ideas get apply-not-mirror
run ideas-list ideas list
run detail-help detail help
run detail-scope detail scope one-wave-records-and-commands report-the-fixes-and-hand-back-again
run detail-drift detail drift one-wave-records-and-commands
run extension-list extension list
run unit-audit unit audit one-wave-records-and-commands
