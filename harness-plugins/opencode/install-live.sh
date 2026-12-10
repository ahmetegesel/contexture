#!/usr/bin/env sh
# Deploy a tested snapshot of the OpenCode plugin into .opencode/live-contexture
# and point .opencode/plugins/contexture.ts at that snapshot, keeping live
# sessions isolated from mid-edit changes in harness-plugins/.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$ROOT"

echo "Running harness-plugins test suite before deploying live snapshot..."
bun test harness-plugins

LIVE_DIR="$ROOT/.opencode/live-contexture"
NEXT_DIR="$ROOT/.opencode/live-contexture.next"
PREV_DIR="$ROOT/.opencode/live-contexture.prev"
PLUGIN_DIR="$ROOT/.opencode/plugins"
PLUGIN_ENTRY="$PLUGIN_DIR/contexture.ts"

rm -rf "$NEXT_DIR" "$PREV_DIR"
mkdir -p "$NEXT_DIR/core" "$NEXT_DIR/opencode" "$PLUGIN_DIR"

cp -R "$ROOT/harness-plugins/core/src" "$NEXT_DIR/core/src"
cp -R "$ROOT/harness-plugins/opencode/src" "$NEXT_DIR/opencode/src"
cp -R "$ROOT/harness-plugins/opencode/hold" "$NEXT_DIR/opencode/hold"

if [ -d "$LIVE_DIR" ]; then
  mv "$LIVE_DIR" "$PREV_DIR"
fi
mv "$NEXT_DIR" "$LIVE_DIR"
rm -rf "$PREV_DIR"

printf 'export { default } from "../live-contexture/opencode/src/index"\n' > "$PLUGIN_ENTRY"

echo "Deployed live plugin snapshot to .opencode/live-contexture"
echo "Updated .opencode/plugins/contexture.ts -> ../live-contexture/opencode/src/index"
echo "Restart OpenCode to load the updated snapshot."
