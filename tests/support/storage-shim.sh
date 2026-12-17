#!/bin/sh
# The launch log's storage shim. tests/support/exec.ts puts it in front of the drawer's resolver
# through the resolver's own variable (CTX_STORE_RESOLVER) only when CTX_TEST_CALL_LOG names a
# folder, so a logged run records for each product call the storage calls that call made: each
# operation's name in order, and for a batch the number of writes it carries. The shim writes its
# line to the per-call file STORAGE_SHIM_LOG and then runs the real resolver of the workspace the
# call names (CTX_ROOT, the folder the store client set; the shell's own folder when it is empty)
# with the same arguments, stdin, streams, and exit code. Its own path is one fixed path under the
# run root, so the environment a hook or a stored file captures carries no per-run path. With no
# log there is nothing to write and it is never placed; a call whose test names a resolver or a
# store root of another kind than the drawer's own is left alone, while the data helper's calls,
# naming the drawer's own resolver and the sandbox as their root, are covered. The line is written
# before the real resolver runs, so a call killed mid-write still shows the operation it attempted.
log=${STORAGE_SHIM_LOG:-}
root=${CTX_ROOT:-}
if [ -z "$root" ]; then
  root=$(pwd)
fi
real=
for c in "$root/.contexture/storage/scripts/driver-resolver" "$root/base/.contexture/storage/scripts/driver-resolver"; do
  if [ -x "$c" ]; then
    real=$c
    break
  fi
done
if [ -z "$real" ]; then
  # no resolver under the workspace the call names: answer as a resolver that is not installed,
  # the line the loop's own missing-resolver path prints
  printf '%s: error: the storage core resolver is not installed (ERR_DRIVER_NOT_FOUND)\n' "$1" >&2
  exit 2
fi
if [ -n "$log" ]; then
  if [ "$1" = "store.batch" ]; then
    # the batch payload is the driver's own grammar: one action= line per write. It is held in a
    # file beside the line so the real resolver reads the very same bytes and a large batch is
    # never held in a shell variable
    tmp="$log.in.$$"
    cat > "$tmp"
    writes=$(grep -c '^action=' "$tmp" 2>/dev/null || true)
    printf '%s %s\n' "$1" "${writes:-0}" >> "$log"
    "$real" "$@" < "$tmp"
    rc=$?
    rm -f "$tmp"
    exit "$rc"
  fi
  printf '%s\n' "$1" >> "$log"
fi
exec "$real" "$@"
