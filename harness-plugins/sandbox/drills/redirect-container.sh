#!/bin/bash
# Run the redirect and working-directory drill inside the built sandbox.
#
# It compiles drills/redirect-container.ts for linux/arm64 with the stub for
# OpenCode's plugin package, copies the binary into the running agent container,
# runs it as the agent with the guard's real /sandbox/ws and /out defaults, and
# copies the guard log back to the scratch folder. The sandbox must be up and
# ready; this drill starts nothing and only removes what it copied.
set -uo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
SANDBOX=$(cd "$HERE/.." && pwd)
WORKTREE=$(cd "$SANDBOX/../.." && pwd)
COMMON=$(git -C "$WORKTREE" rev-parse --git-common-dir)
case "$COMMON" in
    /*) ;;
    *) COMMON="$WORKTREE/$COMMON" ;;
esac
MAIN=$(cd "$(dirname "$COMMON")" && pwd)
SCRATCH=${OCP_SANDBOX_SCRATCH:-$MAIN/.contexture/tmp/opencode-compaction-plugin}
OUT=$SCRATCH/redirect-container
BIN=$OUT/redirect-container
SOURCE=$HERE/redirect-container.ts
TSCONFIG=$HERE/tsconfig.redirect.json
CONTAINER=ocp-sandbox-agent-1

say() { printf '%s\n' "container redirect: $*"; }
die() { printf 'container redirect: %s\n' "$*" >&2; exit 1; }

volume_cap() {
    docker volume inspect "$1" --format '{{index .Options "o"}}' 2>/dev/null \
        | sed -n 's/.*size=\([^,]*\).*/\1/p'
}

WS_CAP=${OCP_SANDBOX_WS_CAP:-}
HOME_CAP=${OCP_SANDBOX_HOME_CAP:-}
OUT_CAP=${OCP_SANDBOX_OUT_CAP:-}
[ -n "$WS_CAP" ] || WS_CAP=$(volume_cap ocp-sandbox-ws)
[ -n "$HOME_CAP" ] || HOME_CAP=$(volume_cap ocp-sandbox-home)
[ -n "$OUT_CAP" ] || OUT_CAP=$(cat "$SCRATCH/stores/out.cap" 2>/dev/null || true)
[ -n "$WS_CAP" ] || WS_CAP=1g
[ -n "$HOME_CAP" ] || HOME_CAP=1g
[ -n "$OUT_CAP" ] || OUT_CAP=2g
export OCP_SANDBOX_WS_CAP="$WS_CAP"
export OCP_SANDBOX_HOME_CAP="$HOME_CAP"
export OCP_SANDBOX_OUT_CAP="$OUT_CAP"

command -v bun >/dev/null 2>&1 || die "bun is missing on the host"
[ -f "$SOURCE" ] || die "the source is missing: $SOURCE"
[ -f "$TSCONFIG" ] || die "the tsconfig is missing: $TSCONFIG"
[ -f "$SCRATCH/source.bundle" ] && [ -d "$SCRATCH/record" ] \
    || die "the sandbox is not built; run $SANDBOX/build.sh"
docker ps --format '{{.Names}}' | grep -qx "$CONTAINER" \
    || die "the sandbox is not up; run $SANDBOX/run.sh up and wait for .sandbox-ready"
"$SANDBOX/run.sh" exec test -f /sandbox/ws/.sandbox-ready >/dev/null 2>&1 \
    || die "the sandbox workspace is not ready"

mkdir -p "$OUT"
say "compiling $SOURCE for linux/arm64"
bun build --compile --target=bun-linux-arm64 --tsconfig-override "$TSCONFIG" \
    "$SOURCE" --outfile "$BIN" || die "the compile failed"
docker cp "$BIN" "$CONTAINER:/out/redirect-container" || die "the copy failed"

"$SANDBOX/run.sh" exec /out/redirect-container > "$OUT/run.log" 2>&1
rc=$?
cat "$OUT/run.log"
docker cp "$CONTAINER:/out/guard.log" "$OUT/guard.log" >/dev/null 2>&1 || true
"$SANDBOX/run.sh" exec rm -f /out/redirect-container \
    /sandbox/ws/inside-container.txt /out/inside-container.txt \
    /sandbox/ws/inside-container-append.txt /out/inside-container-heredoc.txt \
    /sandbox/ws/cd-inside.txt /sandbox/ws/inline-container.txt \
    /sandbox/ws/eval-container.txt /sandbox/ws/env-container.txt \
    /sandbox/ws/env-u-container.txt /sandbox/ws/env-bare-container.txt \
    /sandbox/ws/env-i-container.txt /sandbox/ws/env-unset-container.txt \
    /sandbox/ws/builtin-eval-container.txt /sandbox/ws/shell-o-container.txt \
    /sandbox/ws/shell-ce-container.txt /sandbox/ws/shell-sh-e-container.txt \
    /sandbox/ws/shell-dd-container.txt \
    >/dev/null 2>&1 || true

[ "$rc" -eq 0 ] || die "the container drill failed; log at $OUT/run.log"
say "drill passed; guard log at $OUT/guard.log"
