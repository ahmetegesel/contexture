#!/bin/bash
# Item 4: a lane whose result lands while the parent writes its handoff, and the
# parent's first post-compaction act on the delivery.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item4
product_check
ensure_build
fresh_workspace
capture_seed
start_monitor
run_prompt "$HERE/prompts/item4.txt" "prove item4 lane during handoff"
export_session "$ITEM_DIR/run.jsonl" "" || true
export_lane_session || true
copy_evidence
capture_record
finish_item
