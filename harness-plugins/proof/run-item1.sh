#!/bin/bash
# Item 1: three handoffs in one working turn at the heavy copy.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item1
product_check
ensure_build
fresh_workspace
capture_seed
start_monitor
run_prompt "$HERE/prompts/item1.txt" "prove item1 three handoffs"
export_session "$ITEM_DIR/run.jsonl" "" || true
copy_evidence
capture_record
finish_item
