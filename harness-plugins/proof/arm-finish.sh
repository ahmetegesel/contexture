#!/bin/bash
# Finish an arm after its bounded steps: export, copy the evidence, capture the
# record, and take the sandbox down. This is the only script of the three that
# removes the arm's volumes.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=lib.sh
source "$HERE/lib.sh"

ITEM=${PROOF_ITEM:?}
ITEM_NAME=$ITEM
SID=${PROOF_SESSION:-$(sed -n '1p' "$SCRATCH/$ITEM/session-id.txt" 2>/dev/null || true)}
ITEM_DIR=$SCRATCH/$ITEM
[ -n "$SID" ] || die "the arm has no session id"

if [ -f "$ITEM_DIR/monitor.pid" ]; then
    kill "$(cat "$ITEM_DIR/monitor.pid")" 2>/dev/null || true
fi
"$WORKTREE/harness-plugins/sandbox/run.sh" opencode session export "$SID" --standalone \
    > "$ITEM_DIR/session.json" 2> "$ITEM_DIR/session-export.err" || true
printf '%s\n' "$SID" > "$ITEM_DIR/session-id.txt"
copy_evidence
capture_record
{
    printf 'plugin compactions: %s\n' "$(count_log compaction-hook)"
    printf 'orders: %s\n' "$(count_log order-injected)"
    printf 'handoffs accepted: %s\n' "$(count_log handoff-accepted)"
    printf 'steps: %s\n' "$(cat "$ITEM_DIR/step-counter" 2>/dev/null || echo 0)"
} > "$ITEM_DIR/counts-at-stop.txt"
finish_item
rm -rf "$SCRATCH/locks/$ITEM.lock"
