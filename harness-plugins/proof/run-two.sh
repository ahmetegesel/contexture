#!/bin/bash
# Run two: a session is booted and left waiting, a compaction is requested from
# outside the loop through OpenCode's own API while it waits, and the next
# request opens with the new period's replay.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

begin_item run-two
arm_lock run-two
trap 'cleanup_arm' EXIT
product_check
ensure_build
fresh_workspace
capture_seed
clear_evidence
capture_walls
start_monitor
start_service
run_prompt_service "$HERE/prompts/run-two-a.txt" "prove run two waiting"
export_session "$ITEM_DIR/run.jsonl" "" || true
SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
[ -n "$SID" ] || die "run two has no session id"

PHASE=$(jq -r "select(.event==\"idle\" and .sessionID==\"$SID\") | .phase" "$OUT/plugin.log" 2>/dev/null | tail -1)
printf 'phase_before_outside_compaction: %s\n' "$PHASE" > "$ITEM_DIR/outside-compact-meta.txt"
case "$PHASE" in
    waiting|continued) ;;
    *)
        say "the loop is in phase ${PHASE:-unknown}, not waiting; the outside compaction would not be the proof's"
        exit 1
        ;;
esac

# The user's own compact command's interface at v2.4.1: the manual compaction
# inbox item through the session API, here from a second process while the loop
# waits. The first form is the operation; the second is its method and path.
if "$WORKTREE/harness-plugins/sandbox/run.sh" exec opencode api session.compact \
        --param "sessionID=$SID" --data '{}' > "$ITEM_DIR/outside-compact.txt" 2>&1; then
    printf 'form: session.compact\nrc: 0\n' >> "$ITEM_DIR/outside-compact-meta.txt"
else
    RC=$?
    printf 'form: session.compact\nrc: %s\n' "$RC" >> "$ITEM_DIR/outside-compact-meta.txt"
    say "the operation form failed; trying the method and path"
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec opencode api POST "/session/$SID/compact" \
        --data '{}' >> "$ITEM_DIR/outside-compact.txt" 2>&1 \
        || die "neither outside compaction form was accepted"
    printf 'form: POST /session/<id>/compact\nrc: 0\n' >> "$ITEM_DIR/outside-compact-meta.txt"
fi

wait_log compaction-ended 1 300 || die "the outside compaction did not end"
wait_log replay-built 2 120 || die "the outside compaction built no new period"
jq -r 'select(.event=="compaction-hook" or .event=="compaction-ended" or .event=="seal" or .event=="replay-built" or .event=="replay-placed") | [.time,.event,(.kind // .via // ""),(.period // ""),(.start // ""),(.sealed // ""),(.stamped // ""),(.noModelCall // "")] | @tsv' \
    "$OUT/plugin.log" | tail -12 > "$ITEM_DIR/outside-compact-events.txt"

run_prompt_service_resume "$HERE/prompts/run-two-b.txt" "$SID" "b"
export_session "$ITEM_DIR/run-b.jsonl" "" || true
copy_evidence
capture_record
finish_item
