#!/bin/bash
# Build the arm-one bundle: the second version's product at 610a7b94, with this
# head's sandbox and proof layered on top. The bundle is a scratch repository
# under the lane's scratch, never a worktree of the closed unit.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
WORKTREE=$(cd "$HERE/../.." && pwd)
PRODUCT=610a7b9471932062060739303495cf901f17ec5d
SCRATCH=${PROOF_SCRATCH:-$WORKTREE/.contexture/tmp/model-proof}
TREE=${1:-$SCRATCH/arm-one-tree}
BUNDLE=${2:-$SCRATCH/arm-one.bundle}

rm -rf "$TREE"
mkdir -p "$TREE"
git -C "$WORKTREE" archive "$PRODUCT" | tar -x -C "$TREE"

rm -rf "$TREE/harness-plugins/sandbox" "$TREE/harness-plugins/proof"
cp -R "$WORKTREE/harness-plugins/sandbox" "$TREE/harness-plugins/sandbox"
cp -R "$WORKTREE/harness-plugins/proof" "$TREE/harness-plugins/proof"

HARNESS=$(git -C "$WORKTREE" rev-parse HEAD)
cat > "$TREE/arm.json" <<EOF
{"arm":"one","product":"$PRODUCT","harness":"$HARNESS","note":"the second version's product at 610a7b94 with the head's sandbox and proof"}
EOF

git -C "$TREE" init -q
git -C "$TREE" config user.email "proof@example.invalid"
git -C "$TREE" config user.name "proof"
git -C "$TREE" add -A
git -C "$TREE" commit --quiet -m "arm one: 610a7b94 with the head's sandbox and proof"
git -C "$TREE" bundle create "$BUNDLE" HEAD >/dev/null

printf 'arm one tree: %s\n' "$TREE"
printf 'arm one bundle: %s\n' "$BUNDLE"
printf 'product: %s\nharness: %s\n' "$PRODUCT" "$HARNESS"
git -C "$TREE" log --oneline -1
