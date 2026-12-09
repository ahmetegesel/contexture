#!/bin/bash
# Bundle a lane's primary files and write the checksum last, so the bundle is
# byte-stable: every copy and the manifest are in place before the checksum
# names them, and the checksum file never names itself. The recompute counts
# are written outside the bundle (RECOMPUTE_OUT), so a re-run never rewrites a
# bundled file.
set -euo pipefail

SRC=${1:?usage: bundle-task6.sh <lane scratch> <bundle dir>}
DEST=${2:?usage: bundle-task6.sh <lane scratch> <bundle dir>}

rm -rf "$DEST"
mkdir -p "$DEST"
for dir in "$SRC"/run-*; do
    [ -d "$dir" ] || continue
    cp -R "$dir" "$DEST/"
done
[ -d "$SRC/live" ] && cp -R "$SRC/live" "$DEST/live"
[ -f "$SRC/MANIFEST.txt" ] && cp "$SRC/MANIFEST.txt" "$DEST/MANIFEST.txt"

# The checksum is the last file written, and it does not name itself.
(cd "$DEST" && find . -type f -not -name bundle-files.sha256 -print0 \
    | sort -z | xargs -0 shasum -a 256 > bundle-files.sha256)

printf 'bundle: %s\n' "$DEST"
printf 'files: %s\n' "$(wc -l < "$DEST/bundle-files.sha256" | tr -d ' ')"
