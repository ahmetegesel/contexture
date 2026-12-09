#!/bin/bash
# Item 7: the live side untouched; the readings, not a write.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item7
cd "$MAIN"
ctx run git -C "$MAIN" status -sb > "$ITEM_DIR/main-status.txt" 2>&1 || true
ctx run git -C "$MAIN" diff --stat > "$ITEM_DIR/main-diff-stat.txt" 2>&1 || true
ctx run git -C "$MAIN" status --porcelain > "$ITEM_DIR/main-status-porcelain.txt" 2>&1 || true
ctx run ctx unit task list portable-runtime > "$ITEM_DIR/live-tasks.txt" 2>&1 || true
ctx run ctx unit list > "$ITEM_DIR/live-units.txt" 2>&1 || true
ctx run ls -la "$MAIN/.opencode/plugins" > "$ITEM_DIR/live-plugins.txt" 2>&1 || true
ctx run shasum -a 256 "$MAIN/.opencode/plugins/deepseek-search.ts" > "$ITEM_DIR/live-plugins.sha256" 2>&1 || true
ctx run docker ps -a --filter name=ocp-sandbox --format '{{.Names}} {{.Status}}' > "$ITEM_DIR/containers.txt" 2>&1 || true
ctx run pgrep -fl 'opencode run' > "$ITEM_DIR/processes.txt" 2>&1 || true
say "live readings taken"
