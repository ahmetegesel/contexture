#!/bin/bash
# One bounded step of an arm's session: send the work prompt once, wait for the
# turn (a hard cap), export the session, and copy the plugin evidence. The
# sandbox stays up and the session stays in its volumes, so a step that hits the
# cap is resumed by the next call instead of losing the run.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

ITEM=${PROOF_ITEM:?}
SID=${PROOF_SESSION:?}
PROMPT=${PROOF_PROMPT:-$HERE/prompts/model-proof-resume.txt}
RUN_TIMEOUT=${PROOF_RUN_TIMEOUT:-2700}
ITEM_DIR=$SCRATCH/$ITEM
mkdir -p "$ITEM_DIR"

run_watch() {
    local out=$1 err=$2 rcfile=$3 seconds=$4; shift 4
    local pid waited=0 rc
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode "$@" > "$out" 2> "$err" &
    pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$waited" -ge "$seconds" ]; then
            say "the step passed ${seconds}s; stopping the turn"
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

N=$(cat "$ITEM_DIR/step-counter" 2>/dev/null || printf '0')
N=$((N + 1))
printf '%s\n' "$N" > "$ITEM_DIR/step-counter"
cp "$PROMPT" "$ITEM_DIR/prompt-step-$N.txt"

run_watch "$ITEM_DIR/run-step-$N.jsonl" "$ITEM_DIR/run-step-$N.err" "$ITEM_DIR/run-step-$N.rc" "$RUN_TIMEOUT" \
    run --standalone --auto --format json --session "$SID" --title "model proof step $N" \
    "$(cat "$ITEM_DIR/prompt-step-$N.txt")" || true

"$WORKTREE/harness-plugins/sandbox/run.sh" opencode session export "$SID" --standalone \
    > "$ITEM_DIR/session.json" 2> "$ITEM_DIR/session-export.err" || true
"$WORKTREE/harness-plugins/sandbox/run.sh" exec cat /out/plugin.log > "$ITEM_DIR/plugin.log" 2>/dev/null || true
if [ -d "$OUT/replay" ]; then
    rm -rf "$ITEM_DIR/replay"
    cp -R "$OUT/replay" "$ITEM_DIR/replay"
fi
COUNT=$(jq -r 'select(.event=="compaction-hook" and .kind=="plugin") | 1' "$ITEM_DIR/plugin.log" 2>/dev/null | wc -l | tr -d ' ')
HELD=$(jq -r 'select(.event=="guard-held") | 1' "$ITEM_DIR/plugin.log" 2>/dev/null | wc -l | tr -d ' ')
printf 'step %s: rc=%s plugin compactions=%s guard-held=%s session bytes=%s\n' \
    "$N" "$(cat "$ITEM_DIR/run-step-$N.rc" 2>/dev/null || echo none)" "$COUNT" "$HELD" "$(wc -c < "$ITEM_DIR/session.json")"
