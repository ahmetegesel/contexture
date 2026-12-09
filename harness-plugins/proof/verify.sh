#!/bin/bash
# The final proof's verifier entry: recompute every number from the primary
# files of the seven items.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
WORKTREE=$(cd "$HERE/../.." && pwd)
COMMON=$(git -C "$WORKTREE" rev-parse --git-common-dir)
case "$COMMON" in
    /*) ;;
    *) COMMON="$WORKTREE/$COMMON" ;;
esac
MAIN=$(cd "$(dirname "$COMMON")" && pwd)
SCRATCH=${PROOF_SCRATCH:-$MAIN/.contexture/tmp/prove-it-at-real-weight}
PRODUCT_COMMIT=${PRODUCT_COMMIT:-85ed43bd647aced1b72f7475ee2ddae761c9d9fe}
PROOF_ROOT=$SCRATCH PROOF_WORKTREE=$WORKTREE PRODUCT_COMMIT=$PRODUCT_COMMIT bun "$HERE/verify.ts"
