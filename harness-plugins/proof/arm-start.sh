#!/bin/bash
# Start an arm's session in a fresh workspace and leave it up for bounded steps.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

ITEM=${PROOF_ITEM:?}
RUN_TIMEOUT=${PROOF_RUN_TIMEOUT:-1800}
ITEM_DIR=$SCRATCH/$ITEM

run_watch() {
    local out=$1 err=$2 rcfile=$3 seconds=$4; shift 4
    local pid waited=0 rc
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode "$@" > "$out" 2> "$err" &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$waited" -ge "$seconds" ]; then
            say "the start run passed ${seconds}s; stopping the turn"
            kill "$pid" 2>/dev/null || true
            sleep 2
            "$WORKTREE/harness-plugins/sandbox/run.sh" exec pkill -f 'opencode run' >/dev/null 2>&1 || true
            sleep 2
            kill -9 "$pid" 2>/dev/null || true
            wait "$pid" 2>/dev/null || true
            printf '124\n' > "$rcfile"
            return 124
        fi
        sleep 5
        waited=$((waited + 5))
    done
    set +e
    wait "$pid"
    rc=$?
    set -e
    printf '%s\n' "$rc" > "$rcfile"
    return 0
}

mapped() {
    [ -f "$OUT/plugin.log" ] && jq -e 'select(.event=="load-mapped")' "$OUT/plugin.log" >/dev/null 2>&1
}

begin_item "$ITEM"
arm_lock "$ITEM"
product_check
ensure_build
fresh_workspace
capture_seed
clear_evidence
capture_walls
start_monitor
printf '%s\n' "${MONITOR_PID:-}" > "$ITEM_DIR/monitor.pid"

run_watch "$ITEM_DIR/run.jsonl" "$ITEM_DIR/run.err" "$ITEM_DIR/rc" "$RUN_TIMEOUT" \
    run --standalone --auto --format json --title "model proof start" \
    "$(cat "$HERE/prompts/model-proof-arm.txt")" || true
cp "$HERE/prompts/model-proof-arm.txt" "$ITEM_DIR/prompt.txt"
export_session "$ITEM_DIR/run.jsonl" "" || true
SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
[ -n "$SID" ] || die "the start run has no session id"

MESSAGES=1
if ! mapped; then
    MESSAGES=2
    printf 'yes, load %s and continue its derived move.\n' "$PROOF_UNIT" > "$ITEM_DIR/prompt-yes.txt"
    run_watch "$ITEM_DIR/run-yes.jsonl" "$ITEM_DIR/run-yes.err" "$ITEM_DIR/run-yes.rc" "$RUN_TIMEOUT" \
        run --standalone --auto --format json --session "$SID" --title "model proof start yes" \
        "$(cat "$ITEM_DIR/prompt-yes.txt")" || true
fi
printf '%s\n' "$MESSAGES" > "$ITEM_DIR/messages.txt"
export_session "$ITEM_DIR/run.jsonl" "" || true
COUNT=$(jq -r 'select(.event=="compaction-hook" and .kind=="plugin") | 1' "$OUT/plugin.log" 2>/dev/null | wc -l | tr -d ' ')
printf 'start: session %s, messages %s, mapped %s, plugin compactions %s\n' "$SID" "$MESSAGES" "$(mapped && echo yes || echo no)" "$COUNT"
