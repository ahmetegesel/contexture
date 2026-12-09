#!/bin/bash
# The disk cap drill, run inside the sandbox: append one megabyte at a time to
# one file until the writable place refuses, then report the cap and the writer.
# Run as: cap.sh <root> [file]
set -u

ROOT=${1:-/sandbox/ws}
FILE=${2:-$ROOT/cap-runaway.bin}

say() { printf '%s\n' "cap: $*"; }

rm -f "$FILE"
before_df=$(df -m "$ROOT" | awk 'NR == 2 { print $2 " " $3 " " $4 }')
before_used=$(du -sm "$ROOT" | awk '{ print $1 }')
out=$(
    while :; do
        head -c 1048576 /dev/zero >> "$FILE" || {
            rc=$?
            echo "writer stopped rc=$rc"
            break
        }
    done 2>&1
)
file_bytes=$(stat -c %s "$FILE" 2>/dev/null || echo 0)
file_used=$(du -m "$FILE" 2>/dev/null | awk '{ print $1 }')
after_df=$(df -m "$ROOT" | awk 'NR == 2 { print $2 " " $3 " " $4 }')
after_used=$(du -sm "$ROOT" | awk '{ print $1 }')
size_mb=$(df -m "$ROOT" | awk 'NR == 2 { print $2 }')
used_mb=$(df -m "$ROOT" | awk 'NR == 2 { print $3 }')
writer_rc=$(printf '%s\n' "$out" | sed -n 's/.*writer stopped rc=\([0-9]*\).*/\1/p')
[ -n "$writer_rc" ] || writer_rc=0

say "root=$ROOT"
say "df before (size used avail): $before_df"
say "used before: ${before_used}m"
say "writer: $out"
say "file bytes: $file_bytes, file used: ${file_used:-0}m"
say "df after (size used avail): $after_df"
say "used after: ${after_used}m"
printf 'cap-result root=%s size_mb=%s used_mb=%s file_bytes=%s writer_rc=%s\n' \
    "$ROOT" "$size_mb" "$used_mb" "$file_bytes" "$writer_rc"

rm -f "$FILE"
say "runaway removed; used now: $(du -sm "$ROOT" | awk '{ print $1 }')m"

case "$out" in
    *"No space left on device"*) ;;
    *)
        say "the writer did not hit a full place"
        exit 1
        ;;
esac
