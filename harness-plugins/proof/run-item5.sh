#!/bin/bash
# Item 5: a handoff never made, one repeat, OpenCode's own compaction and model
# summary, and the fresh replay after it.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item5
product_check
ensure_build
fresh_workspace
capture_seed
start_monitor
run_prompt "$HERE/prompts/item5.txt" "prove item5 native fallback"
export_session "$ITEM_DIR/run.jsonl" "" || true
copy_evidence
capture_record
finish_item
