#!/bin/bash
# One model-proof arm: a fresh sandbox workspace, the arm's bundle, the shared
# work prompt, and resume messages that name only the work until the session has
# taken thirty plugin compactions or the driver stops on a wall. The evidence is
# the exported session and the plugin log; the counts are recomputed later.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

TARGET=${PROOF_COMPACTIONS:-30}
MAX_MESSAGES=${PROOF_MAX_MESSAGES:-120}
DEADLINE_SECONDS=${PROOF_DEADLINE_SECONDS:-14400}
RUN_TIMEOUT=${PROOF_RUN_TIMEOUT:-3600}
ITEM=${PROOF_ITEM:-arm-$PROOF_ARM}
STARTED=$(date +%s)

plugin_compactions() {
    if [ -f "$OUT/plugin.log" ]; then
        jq -r 'select(.event=="compaction-hook" and .kind=="plugin") | 1' "$OUT/plugin.log" 2>/dev/null | wc -l | tr -d ' '
    else
        printf '0'
    fi
}

mapped() {
    [ -f "$OUT/plugin.log" ] && jq -e 'select(.event=="load-mapped")' "$OUT/plugin.log" >/dev/null 2>&1
}

run_watch() {
    local out=$1 err=$2 rcfile=$3 seconds=$4; shift 4
    local pid waited=0 rc
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode "$@" > "$out" 2> "$err" &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$waited" -ge "$seconds" ]; then
            say "the run passed ${seconds}s; stopping it"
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

run_watch "$ITEM_DIR/run.jsonl" "$ITEM_DIR/run.err" "$ITEM_DIR/rc" "$RUN_TIMEOUT" \
    run --standalone --auto --format json --title "model proof arm $PROOF_ARM" \
    "$(cat "$HERE/prompts/model-proof-arm.txt")" || true
cp "$HERE/prompts/model-proof-arm.txt" "$ITEM_DIR/prompt.txt"
say "initial run rc=$(cat "$ITEM_DIR/rc") in $(( $(date +%s) - STARTED ))s"

MESSAGE=1
while :; do
    COUNT=$(plugin_compactions)
    printf 'message %s: %s plugin compactions\n' "$MESSAGE" "$COUNT" >> "$ITEM_DIR/driver.log"
    if [ "$COUNT" -ge "$TARGET" ]; then
        say "target reached: $COUNT plugin compactions"
        break
    fi
    if [ "$MESSAGE" -ge "$MAX_MESSAGES" ]; then
        say "the message cap $MAX_MESSAGES is reached with $COUNT compactions"
        break
    fi
    NOW=$(date +%s)
    if [ "$((NOW - STARTED))" -ge "$DEADLINE_SECONDS" ]; then
        say "the deadline ${DEADLINE_SECONDS}s is reached with $COUNT compactions"
        break
    fi
    SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
    if [ -z "$SID" ]; then
        export_session "$ITEM_DIR/run.jsonl" "" || true
        SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
    fi
    [ -n "$SID" ] || die "the arm has no session id"
    MESSAGE=$((MESSAGE + 1))
    if mapped; then
        cp "$HERE/prompts/model-proof-resume.txt" "$ITEM_DIR/prompt-$MESSAGE.txt"
        run_watch "$ITEM_DIR/run-$MESSAGE.jsonl" "$ITEM_DIR/run-$MESSAGE.err" "$ITEM_DIR/run-$MESSAGE.rc" "$RUN_TIMEOUT" \
            run --standalone --auto --format json --session "$SID" --title "model proof arm $PROOF_ARM $MESSAGE" \
            "$(cat "$ITEM_DIR/prompt-$MESSAGE.txt")" || true
        say "resume $MESSAGE rc=$(cat "$ITEM_DIR/run-$MESSAGE.rc") with $(plugin_compactions) compactions"
    else
        printf 'yes, load %s and continue its derived move.\n' "$PROOF_UNIT" > "$ITEM_DIR/prompt-$MESSAGE.txt"
        run_watch "$ITEM_DIR/run-$MESSAGE.jsonl" "$ITEM_DIR/run-$MESSAGE.err" "$ITEM_DIR/run-$MESSAGE.rc" "$RUN_TIMEOUT" \
            run --standalone --auto --format json --session "$SID" --title "model proof arm $PROOF_ARM yes $MESSAGE" \
            "$(cat "$ITEM_DIR/prompt-$MESSAGE.txt")" || true
        say "yes $MESSAGE rc=$(cat "$ITEM_DIR/run-$MESSAGE.rc") with $(plugin_compactions) compactions"
    fi
done

printf '%s\n' "$MESSAGE" > "$ITEM_DIR/messages.txt"
export_session "$ITEM_DIR/run.jsonl" "" || true
copy_evidence
capture_record
{
    printf 'plugin compactions: %s\n' "$(plugin_compactions)"
    printf 'compaction hooks: %s\n' "$(count_log compaction-hook)"
    printf 'orders: %s\n' "$(count_log order-injected)"
    printf 'handoffs accepted: %s\n' "$(count_log handoff-accepted)"
    printf 'messages sent: %s\n' "$MESSAGE"
    printf 'elapsed seconds: %s\n' "$(( $(date +%s) - STARTED ))"
} > "$ITEM_DIR/counts-at-stop.txt"
finish_item
