#!/bin/bash
# Item 6: the rule test green at the product commit, and the suite beside it.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item6
product_check
cd "$WORKTREE"
printf '%s\n' "$(git rev-parse HEAD)" > "$ITEM_DIR/head.txt"
git diff --stat "$PRODUCT_COMMIT" HEAD -- harness-plugins/opencode/src harness-plugins/opencode/config.json \
    harness-plugins/core/src > "$ITEM_DIR/product-diff.txt" || true
git diff --stat "$PRODUCT_COMMIT" HEAD -- harness-plugins/opencode/test > "$ITEM_DIR/test-diff.txt" || true
git status --porcelain > "$ITEM_DIR/status.txt" || true
set +e
ctx run bun test harness-plugins/opencode/test/no-parse.test.ts > "$ITEM_DIR/rule-test.txt" 2>&1
printf '%s\n' "$?" > "$ITEM_DIR/rule-test.rc"
ctx run bun test harness-plugins > "$ITEM_DIR/suite.txt" 2>&1
printf '%s\n' "$?" > "$ITEM_DIR/suite.rc"
set -e
say "rule test rc=$(cat "$ITEM_DIR/rule-test.rc"), suite rc=$(cat "$ITEM_DIR/suite.rc")"
