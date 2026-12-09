#!/bin/bash
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
WORKTREE=$(cd "$HERE/../.." && pwd)
COMMON=$(git -C "$WORKTREE" rev-parse --git-common-dir)
case "$COMMON" in
    /*) ;;
    *) COMMON="$WORKTREE/$COMMON" ;;
esac
MAIN=$(cd "$(dirname "$COMMON")" && pwd)
SCRATCH=${OCP_SANDBOX_SCRATCH:-$MAIN/.contexture/tmp/opencode-compaction-plugin}
WS_CAP=${OCP_SANDBOX_WS_CAP:-1g}
HOME_CAP=${OCP_SANDBOX_HOME_CAP:-1g}
OUT_CAP=${OCP_SANDBOX_OUT_CAP:-2g}
COMPOSE="$HERE/compose.yml"
TAG=contexture-sandbox/opencode:2.4.1

. "$HERE/stores.sh"

say() { printf '%s\n' "sandbox run: $*"; }
die() { printf 'sandbox run: %s\n' "$*" >&2; exit 1; }

[ -f "$SCRATCH/source.bundle" ] && [ -d "$SCRATCH/record" ] \
    || die "the sandbox is not built; run $HERE/build.sh"
docker image inspect "$TAG" >/dev/null 2>&1 || die "the image is missing; run $HERE/build.sh"

compose() {
    docker compose -f "$COMPOSE" --project-directory "$SCRATCH" "$@"
}

export_store() {
    export OCP_SANDBOX_WS_CAP="$WS_CAP"
    export OCP_SANDBOX_HOME_CAP="$HOME_CAP"
    export OCP_SANDBOX_OUT_CAP="$OUT_CAP"
    export OCP_SANDBOX_OUT_STORE="$(store_mount "$SCRATCH")"
}

ensure_store() {
    store_ensure "$SCRATCH" "$OUT_CAP" || die "the output store is not ready at $SCRATCH/out"
    export_store
}

app_key() {
    local db="$HOME/.local/share/opencode/opencode.db"
    [ -f "$db" ] || return 0
    command -v sqlite3 >/dev/null 2>&1 || return 0
    sqlite3 -readonly "$db" \
        "SELECT json_extract(value, '\$.key') FROM credential WHERE integration_id = 'opencode-go' AND active = 1 ORDER BY time_updated DESC LIMIT 1" \
        2>/dev/null || true
}

auth_key() {
    jq -r '."opencode-go".key // empty' "$HOME/.local/share/opencode/auth.json" 2>/dev/null || true
}

load_key() {
    if [ -n "${OPENCODE_API_KEY:-}" ]; then
        return 0
    fi
    OPENCODE_API_KEY=$(app_key)
    if [ -z "$OPENCODE_API_KEY" ]; then
        OPENCODE_API_KEY=$(auth_key)
    fi
    export OPENCODE_API_KEY
}

model_key() {
    [ -n "${OPENCODE_API_KEY:-}" ] \
        || die "no opencode-go key in the app credential store or the live auth store"
}

load_key

case "${1:-}" in
    up)
        model_key >/dev/null
        ensure_store
        compose up -d
        say "up; the first start builds the sandbox workspace (ws $WS_CAP, home $HOME_CAP, out $OUT_CAP)"
        ;;
    down)
        export_store
        compose down
        store_detach "$(store_mount "$SCRATCH")" || die "the output store is busy; retry the detach"
        ;;
    exec)
        shift
        ensure_store
        compose exec -T -u agent agent "$@"
        ;;
    opencode)
        shift
        ensure_store
        compose exec -T -u agent -w /sandbox/ws agent opencode "$@"
        ;;
    run)
        shift
        model_key >/dev/null
        ensure_store
        compose run --rm -T agent "$@"
        ;;
    logs)
        export_store
        compose logs --no-color -f agent
        ;;
    *)
        cat <<EOF
usage: run.sh <command>
  up                 start the sandbox container
  down               stop it, detach the output store, keep the stores
  exec <cmd...>      run one command in the sandbox as the agent
  opencode <args...> run the pinned OpenCode in /sandbox/ws
  run <cmd...>       run a one-off command through compose run
  logs               follow the container log

the caps come from OCP_SANDBOX_WS_CAP (1g), OCP_SANDBOX_HOME_CAP (1g),
and OCP_SANDBOX_OUT_CAP (2g); the output store is a fixed-size APFS image.
EOF
        exit 1
        ;;
esac
