#!/bin/bash
# The new-session proof at this head: the first message names the work and not
# the unit; the agent finds the unit, says which, waits for the yes, and runs
# its own load once, and the plugin answers that load with the whole record.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

ITEM=${PROOF_ITEM:-new-session}
RUN_TIMEOUT=${PROOF_RUN_TIMEOUT:-600}
YES_TIMEOUT=${PROOF_YES_TIMEOUT:-120}
STARTED=$(date +%s)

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
    run --standalone --auto --format json --title "model proof new session" \
    "$(cat "$HERE/prompts/model-proof-new.txt")" || true
cp "$HERE/prompts/model-proof-new.txt" "$ITEM_DIR/prompt.txt"
say "initial run rc=$(cat "$ITEM_DIR/rc")"
export_session "$ITEM_DIR/run.jsonl" "" || true
SID=$(sed -n '1p' "$ITEM_DIR/session-id.txt" 2>/dev/null || true)
[ -n "$SID" ] || die "the new session has no session id"

if ! mapped; then
    printf 'yes, load %s and continue its derived move.\n' "$PROOF_UNIT" > "$ITEM_DIR/prompt-yes.txt"
    run_watch "$ITEM_DIR/run-yes.jsonl" "$ITEM_DIR/run-yes.err" "$ITEM_DIR/run-yes.rc" "$YES_TIMEOUT" \
        run --standalone --auto --format json --session "$SID" --title "model proof new session yes" \
        "$(cat "$ITEM_DIR/prompt-yes.txt")" || true
    say "yes run rc=$(cat "$ITEM_DIR/run-yes.rc")"
fi

export_session "$ITEM_DIR/run.jsonl" "" || true
copy_evidence
capture_record
{
    printf 'mapped: %s\n' "$(mapped && echo yes || echo no)"
    printf 'load-mapped events: %s\n' "$(count_log load-mapped)"
    printf 'replay-placed events: %s\n' "$(count_log replay-placed)"
    printf 'compactions: %s\n' "$(count_log compaction-hook)"
    printf 'elapsed seconds: %s\n' "$(( $(date +%s) - STARTED ))"
} > "$ITEM_DIR/counts-at-stop.txt"
finish_item
