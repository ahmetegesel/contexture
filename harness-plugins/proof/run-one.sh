#!/bin/bash
# Run one: one session reaches five record orders, five accepted handoffs, and
# five plugin compactions with the fixed summary and no model call, then stops
# after the fifth continuation's one more note.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

ITEM=${PROOF_ITEM:-run-one}
begin_item "$ITEM"
arm_lock "$ITEM"
trap 'cleanup_arm' EXIT
product_check
ensure_build
fresh_workspace
capture_seed
clear_evidence
capture_walls
start_monitor
run_prompt "$HERE/prompts/run-one.txt" "prove run one five handoffs"

SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
if [ -z "$SID" ]; then
    export_session "$ITEM_DIR/run.jsonl" "" || true
    SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
fi

# The old limit was on a session, not a turn: if the model ended its turn before
# the fifth order, send the next message into the same session, at most three.
MESSAGE=1
while [ -n "$SID" ] && [ "$(count_log order-injected)" -lt 5 ] && [ "$MESSAGE" -lt 8 ]; do
    MESSAGE=$((MESSAGE + 1))
    say "the session ended with $(count_log order-injected) orders; sending message $MESSAGE into $SID"
    run_prompt_resume "$HERE/prompts/run-one-continue.txt" "prove run one continue $MESSAGE" "$SID" "message-$MESSAGE"
done

printf '%s\n' "$MESSAGE" > "$ITEM_DIR/messages.txt"
printf 'orders: %s\nhandoffs accepted: %s\ncompactions: %s\n' \
    "$(count_log order-injected)" "$(count_log handoff-accepted)" "$(count_log compaction-hook)" \
    > "$ITEM_DIR/counts-at-stop.txt"
export_session "$ITEM_DIR/run.jsonl" "" || true
copy_evidence
capture_record
finish_item
