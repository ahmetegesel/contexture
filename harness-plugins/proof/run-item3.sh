#!/bin/bash
# Item 3: a lane dispatched by the parent, its replay carrying the latest
# record, the brief after it, and no boot command of its own.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item3
product_check
ensure_build
fresh_workspace
capture_seed
start_monitor
run_prompt "$HERE/prompts/item3.txt" "prove item3 parent lane"
export_session "$ITEM_DIR/run.jsonl" "" || true
export_lane_session || true
copy_evidence
capture_record
finish_item
