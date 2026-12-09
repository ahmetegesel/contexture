#!/bin/bash
# Item 2: a brand new session with the message first and one round trip for its
# unit, then a period after a compaction with the boot first.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item item2
product_check
ensure_build
fresh_workspace
capture_seed
start_monitor
run_prompt "$HERE/prompts/item2.txt" "prove item2 new session and after compaction"
export_session "$ITEM_DIR/run.jsonl" "" || true
copy_evidence
capture_record
finish_item
