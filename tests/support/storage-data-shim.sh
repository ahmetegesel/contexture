#!/bin/sh
# The launch log's storage-data shim, placed beside the resolver shim. The configuration hook and
# the store client find the storage core's sibling tools beside the resolver they are handed, so
# this wrapper answers that lookup for a logged call and runs the workspace's own store-data
# (CTX_ROOT, the folder the caller set) with the same arguments, streams, and exit code. Without a
# store-data under the workspace it prints the store client's own missing-reader line.
root=${CTX_ROOT:-}
if [ -z "$root" ]; then
  root=$(pwd)
fi
for c in "$root/.contexture/storage/scripts/store-data" "$root/base/.contexture/storage/scripts/store-data"; do
  if [ -x "$c" ]; then
    exec "$c" "$@"
  fi
done
printf 'store-data: error: the storage core data reader is not installed (ERR_DRIVER_NOT_FOUND)\n' >&2
exit 2
