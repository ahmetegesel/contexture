#!/bin/sh
# usage: mkcopy.sh <dest-root> <ctx-binary> <workspace-root>
set -e
SRC=$3
DEST=$1
BIN=$2
rm -rf "$DEST"
mkdir -p "$DEST/.contexture"
for d in units docs store ideas modules extensions rhythms laws config storage ONBOARDING.md; do
  cp -R "$SRC/.contexture/$d" "$DEST/.contexture/$d"
done
ln -s "$BIN" "$DEST/.contexture/runtime"
