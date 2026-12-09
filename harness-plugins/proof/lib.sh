#!/bin/bash
# The shared machinery of the final proof set: one fresh sandbox workspace per
# item, the product commit at 85ed43bd even when the harness commits sit above
# it, the workspace volume watched at 2 GB, and every primary file copied out.
set -euo pipefail

PROOF_HOME=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
WORKTREE=$(cd "$PROOF_HOME/../.." && pwd)
COMMON=$(git -C "$WORKTREE" rev-parse --git-common-dir)
case "$COMMON" in
    /*) ;;
    *) COMMON="$WORKTREE/$COMMON" ;;
esac
MAIN=$(cd "$(dirname "$COMMON")" && pwd)
SCRATCH=${PROOF_SCRATCH:-$MAIN/.contexture/tmp/prove-it-at-real-weight}
SANDBOX=$SCRATCH/sandbox
OUT=$SANDBOX/out
PROOF_ARM=${PROOF_ARM:-two}
case "$PROOF_ARM" in
    one) DEFAULT_PRODUCT=610a7b9471932062060739303495cf901f17ec5d ;;
    two) DEFAULT_PRODUCT=$(git -C "$WORKTREE" rev-parse HEAD) ;;
    *) printf 'proof: PROOF_ARM must be one or two\n' >&2; exit 2 ;;
esac
PRODUCT_COMMIT=${PRODUCT_COMMIT:-$DEFAULT_PRODUCT}
PRODUCT_SHORT=${PRODUCT_COMMIT:0:12}
PROOF_CONFIG=$WORKTREE/harness-plugins/sandbox/overlay/harness-plugins-config.json
PROOF_UNIT=${PROOF_UNIT:-$(jq -r '.unit' "$PROOF_CONFIG")}
PROOF_LINE=${PROOF_LINE:-$(jq -r '.lineTokens' "$PROOF_CONFIG")}
PROOF_NATIVE=${PROOF_NATIVE:-$(jq -r '.nativeLineTokens' "$PROOF_CONFIG")}
export OCP_SANDBOX_SCRATCH=$SANDBOX
# The five caps are the proof's own named values, so the run's files name them.
export OCP_SANDBOX_WS_CAP=${OCP_SANDBOX_WS_CAP:-1g}
export OCP_SANDBOX_HOME_CAP=${OCP_SANDBOX_HOME_CAP:-1g}
export OCP_SANDBOX_OUT_CAP=${OCP_SANDBOX_OUT_CAP:-2g}
LOCK_DIR=
SERVICE_STARTED=${SERVICE_STARTED:-0}
ITEM_FINISHED=${ITEM_FINISHED:-0}

say() { printf 'proof: %s\n' "$*"; }
die() { printf 'proof: %s\n' "$*" >&2; exit 1; }

product_check() {
    [ "$PROOF_NATIVE" -ge "$((PROOF_LINE + 47500))" ] \
        || die "the native line $PROOF_NATIVE is below the line $PROOF_LINE plus the 47500 reserve"
    jq -e --arg unit "$PROOF_UNIT" --argjson line "$PROOF_LINE" --argjson native "$PROOF_NATIVE" \
        '.watchOnly == false and .unit == $unit and .lineTokens == $line and .nativeLineTokens == $native' \
        "$PROOF_CONFIG" >/dev/null || die "the proof configuration is not the proof's: $PROOF_CONFIG"
    if [ "$PROOF_ARM" = "two" ]; then
        git -C "$WORKTREE" merge-base --is-ancestor "$PRODUCT_COMMIT" HEAD \
            || die "the product commit $PRODUCT_SHORT is not an ancestor of HEAD"
        if ! git -C "$WORKTREE" diff --quiet "$PRODUCT_COMMIT" HEAD -- \
            harness-plugins/opencode/src \
            harness-plugins/opencode/hold \
            harness-plugins/opencode/config.json \
            harness-plugins/core/src; then
            git -C "$WORKTREE" diff --stat "$PRODUCT_COMMIT" HEAD -- \
                harness-plugins/opencode/src harness-plugins/opencode/hold \
                harness-plugins/opencode/config.json harness-plugins/core/src >&2 || true
            die "the product code differs from $PRODUCT_SHORT"
        fi
        [ -n "${PROOF_BUNDLE:-}" ] || say "arm two: the source bundle is the worktree HEAD"
    else
        [ -n "${PROOF_ARM_TREE:-}" ] && [ -f "$PROOF_ARM_TREE/arm.json" ] \
            || die "arm one needs PROOF_ARM_TREE with arm.json"
        jq -e --arg product "$PRODUCT_COMMIT" '.product == $product' "$PROOF_ARM_TREE/arm.json" >/dev/null \
            || die "the arm one tree is not the second version at $PRODUCT_SHORT"
        say "arm one: $(cat "$PROOF_ARM_TREE/arm.json")"
    fi
    [ -f "$PROOF_CONFIG" ] || die "the proof configuration is missing: $PROOF_CONFIG"
    say "product $PROOF_ARM at $PRODUCT_SHORT; unit $PROOF_UNIT; line $PROOF_LINE; native $PROOF_NATIVE"
}

rebuild_image() {
    local context=$SANDBOX/image
    local models=${OCP_SANDBOX_MODELS:-$HOME/.cache/opencode/models.json}
    [ -f "$models" ] || die "the model catalog cache is missing: $models"
    rm -rf "$context"
    mkdir -p "$context/assets" "$context/overlay"
    cp "$WORKTREE/harness-plugins/sandbox/Dockerfile" "$WORKTREE/harness-plugins/sandbox/sandbox-init.sh" "$WORKTREE/harness-plugins/sandbox/neutral-record.sh" "$context/"
    cp "$WORKTREE/harness-plugins/sandbox/overlay/AGENTS.workspace.md" \
        "$WORKTREE/harness-plugins/sandbox/overlay/opencode.json" \
        "$WORKTREE/harness-plugins/sandbox/overlay/harness-plugins-config.json" \
        "$WORKTREE/harness-plugins/sandbox/overlay/sandbox-guard.ts" "$context/overlay/"
    cp "$SANDBOX/assets/opencode-linux-arm64.tar.gz" \
        "$SANDBOX/assets/contexture-aarch64-unknown-linux-musl" "$context/assets/"
    cp "$models" "$context/models.json"
    docker build --platform linux/arm64 -t contexture-sandbox/opencode:2.4.1 "$context"
    say "the sandbox image was rebuilt from the current guard and overlay; the copy is untouched"
}

ensure_build() {
    if [ ! -f "$SANDBOX/source.bundle" ] || [ ! -d "$SANDBOX/record" ] \
        || [ ! -f "$SANDBOX/assets/opencode-linux-arm64.tar.gz" ] \
        || ! docker image inspect contexture-sandbox/opencode:2.4.1 >/dev/null 2>&1; then
        say "building the sandbox from nothing"
        "$WORKTREE/harness-plugins/sandbox/build.sh" --fresh
    elif [ "${PROOF_REBUILD_IMAGE:-0}" = "1" ]; then
        rebuild_image
    elif ! docker run --rm --entrypoint test contexture-sandbox/opencode:2.4.1 -f /opt/sandbox/overlay/harness-plugins-config.json >/dev/null 2>&1; then
        say "the image predates the proof configuration; rebuilding it"
        rebuild_image
    else
        say "the set's sandbox and heavy copy are present; reusing them"
    fi
    if [ -n "${PROOF_BUNDLE:-}" ]; then
        [ -f "$PROOF_BUNDLE" ] || die "the arm bundle is missing: $PROOF_BUNDLE"
        cp "$PROOF_BUNDLE" "$SANDBOX/source.bundle"
        say "source bundle replaced by the arm bundle: $(git -C "$WORKTREE" hash-object "$PROOF_BUNDLE" 2>/dev/null || echo external)"
    else
        rm -rf "$SCRATCH/product-wt"
        git -C "$WORKTREE" worktree add --detach "$SCRATCH/product-wt" "$PRODUCT_COMMIT" >/dev/null
        git -C "$SCRATCH/product-wt" bundle create "$SANDBOX/source.bundle" HEAD >/dev/null
        git -C "$WORKTREE" worktree remove --force "$SCRATCH/product-wt" >/dev/null
        say "source bundle pinned to $PRODUCT_SHORT"
    fi
}

proof_config_in_copy() {
    local copied
    copied=$("$WORKTREE/harness-plugins/sandbox/run.sh" exec \
        cat /sandbox/ws/harness-plugins/opencode/config.json 2>/dev/null) \
        || die "the sandbox copy has no plugin configuration"
    if [ "$copied" != "$(cat "$PROOF_CONFIG")" ]; then
        die "the sandbox copy does not carry the proof configuration"
    fi
    say "the sandbox copy carries the proof configuration"
}

write_proof_config() {
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec \
        cp /opt/sandbox/overlay/harness-plugins-config.json \
        /sandbox/ws/harness-plugins/opencode/config.json \
        || die "the proof configuration could not be written into the sandbox copy"
    proof_config_in_copy
}

fresh_workspace() {
    "$WORKTREE/harness-plugins/sandbox/run.sh" down >/dev/null 2>&1 || true
    docker volume rm -f ocp-sandbox-ws ocp-sandbox-home >/dev/null 2>&1 || true
    "$WORKTREE/harness-plugins/sandbox/run.sh" up
    local tries=90
    while [ "$tries" -gt 0 ]; do
        if "$WORKTREE/harness-plugins/sandbox/run.sh" exec test -f /sandbox/ws/.sandbox-ready >/dev/null 2>&1; then
            say "sandbox workspace ready"
            write_proof_config
            return 0
        fi
        tries=$((tries - 1))
        sleep 2
    done
    die "the sandbox workspace did not become ready"
}

begin_item() {
    ITEM_NAME=$1
    ITEM_DIR=$SCRATCH/$ITEM_NAME
    rm -rf "$ITEM_DIR"
    mkdir -p "$ITEM_DIR"
    : > "$ITEM_DIR/monitor.jsonl"
    {
        printf 'item: %s\n' "$ITEM_NAME"
        printf 'time: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
        printf 'product_commit: %s\n' "$PRODUCT_COMMIT"
        printf 'worktree_head: %s\n' "$(git -C "$WORKTREE" rev-parse HEAD)"
        printf 'worktree_branch: %s\n' "$(git -C "$WORKTREE" rev-parse --abbrev-ref HEAD)"
        printf 'scratch: %s\n' "$SCRATCH"
    } > "$ITEM_DIR/meta.txt"
    say "item $ITEM_NAME at $ITEM_DIR"
}

arm_lock() {
    local arm=$1
    local locks=$SCRATCH/locks
    local dir=$locks/$arm.lock
    local other pid
    mkdir -p "$locks"
    for other in "$locks"/*.lock; do
        [ -e "$other" ] || continue
        [ "$other" = "$dir" ] && continue
        pid=$(sed -n 's/^pid: //p' "$other/holder.txt" 2>/dev/null | head -1)
        if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
            die "another arm holds a live lock at $other (pid $pid)"
        fi
        say "removing the stale lock $other"
        rm -rf "$other"
    done
    if ! mkdir "$dir" 2>/dev/null; then
        pid=$(sed -n 's/^pid: //p' "$dir/holder.txt" 2>/dev/null | head -1)
        if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
            die "the $arm lock is held by live pid $pid"
        fi
        say "the $arm lock at $dir is stale; replacing it"
        rm -rf "$dir"
        mkdir "$dir"
    fi
    {
        printf 'pid: %s\n' "$$"
        printf 'host: %s\n' "$(hostname)"
        printf 'started: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
        printf 'worktree: %s\n' "$WORKTREE"
        printf 'head: %s\n' "$(git -C "$WORKTREE" rev-parse HEAD)"
        printf 'product: %s\n' "$PRODUCT_COMMIT"
    } > "$dir/holder.txt"
    LOCK_DIR=$dir
    cp "$dir/holder.txt" "$ITEM_DIR/lock-held.txt"
    say "lock $arm held alone at $dir"
}

arm_unlock() {
    if [ -n "${LOCK_DIR:-}" ]; then
        rm -rf "$LOCK_DIR"
        say "lock released: $LOCK_DIR"
        LOCK_DIR=
    fi
}

clear_evidence() {
    local start=$ITEM_DIR/evidence-at-start.txt
    mkdir -p "$OUT"
    {
        printf 'cleared_at: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
        printf 'out_before:\n'
        find "$OUT" -mindepth 1 -maxdepth 2 2>/dev/null | sort
    } > "$start"
    rm -rf "$OUT/replay"
    rm -f "$OUT/plugin.log" "$OUT/weight.json" "$OUT/guard.log" "$OUT/walls-os.jsonl"
    {
        printf 'out_after:\n'
        find "$OUT" -mindepth 1 -maxdepth 2 2>/dev/null | sort
        printf 'out_files_after: %s\n' "$(find "$OUT" -maxdepth 2 \( -name plugin.log -o -name weight.json -o -name replay -o -name guard.log \) 2>/dev/null | wc -l | tr -d ' ')"
        printf 'evidence_paths_after: %s\n' "$(find "$OUT" -maxdepth 2 \( -name plugin.log -o -name weight.json -o -name replay -o -name guard.log \) 2>/dev/null | wc -l | tr -d ' ')"
    } >> "$start"
    say "evidence cleared; the start reading is $start"
}

capture_walls() {
    local dir=$ITEM_DIR
    {
        printf 'workspace_cap: %s\n' "$OCP_SANDBOX_WS_CAP"
        printf 'home_cap: %s\n' "$OCP_SANDBOX_HOME_CAP"
        printf 'out_cap: %s\n' "$OCP_SANDBOX_OUT_CAP"
        printf 'temp_cap: 256m (compose tmpfs)\n'
        printf 'shm_cap: 256m (compose shm_size)\n'
        printf 'out_cap_file: %s\n' "$(cat "$SANDBOX/stores/out.cap" 2>/dev/null || echo missing)"
        docker volume inspect ocp-sandbox-ws --format 'ws_opts={{json .Options}}' 2>&1 || true
        docker volume inspect ocp-sandbox-home --format 'home_opts={{json .Options}}' 2>&1 || true
        docker inspect ocp-sandbox-agent-1 \
            --format 'readonly_rootfs={{.HostConfig.ReadonlyRootfs}} shm={{.HostConfig.ShmSize}} tmpfs={{json .HostConfig.Tmpfs}} cap_drop={{json .HostConfig.CapDrop}} security_opt={{json .HostConfig.SecurityOpt}}' 2>&1 || true
    } > "$dir/walls-host.txt"
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec sh -c '
        df -m /sandbox/ws /home/agent /out /tmp /dev/shm
        echo ---guard-sha256
        sha256sum /sandbox/ws/.opencode/plugins/sandbox-guard.ts 2>&1 || true
        echo ---guard-log-bytes
        wc -c /out/guard.log 2>/dev/null || echo "guard.log absent"
        echo ---permissions
        jq -r ".permissions | length" /sandbox/ws/opencode.json 2>&1 || true
        echo ---plugin-config
        cat /sandbox/ws/harness-plugins/opencode/config.json 2>&1 || true
    ' > "$dir/walls-inside.txt" 2>&1 || true
    say "the five caps, the guard, and the permissions read into $(basename "$dir")/walls-*.txt"
}

count_log() {
    local name=$1
    if [ -f "$OUT/plugin.log" ]; then
        jq -r "select(.event==\"$name\") | .event" "$OUT/plugin.log" 2>/dev/null | wc -l | tr -d ' '
    else
        printf '0'
    fi
}

wait_log() {
    local name=$1 want=$2 seconds=${3:-420}
    local start have
    start=$(date +%s)
    while true; do
        have=$(count_log "$name")
        [ "$have" -ge "$want" ] && return 0
        if [ "$(( $(date +%s) - start ))" -ge "$seconds" ]; then
            return 1
        fi
        sleep 2
    done
}

capture_seed() {
    {
        printf 'record_digest: %s\n' "$(sed -n 's/^record digest: //p' "$SANDBOX/record.digest" 2>/dev/null || echo missing)"
        printf 'record_copy_size: %s\n' "$(du -sh "$SANDBOX/record" 2>/dev/null | cut -f1)"
        printf 'source_bundle_commit: %s\n' "$PRODUCT_SHORT"
        printf 'image: %s\n' "$(docker image inspect contexture-sandbox/opencode:2.4.1 --format '{{.Id}}' 2>/dev/null || echo missing)"
    } > "$ITEM_DIR/seed.txt"
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec ctx unit entry list "$PROOF_UNIT" --json \
        > "$ITEM_DIR/entries-before.json" 2> "$ITEM_DIR/entries-before.err"
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec ctx unit load "$PROOF_UNIT" 1 \
        > "$ITEM_DIR/seed-page1.txt" 2> "$ITEM_DIR/seed-page1.err"
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec cat /sandbox/ws/harness-plugins/opencode/config.json \
        > "$ITEM_DIR/config.json" 2> "$ITEM_DIR/config.err" || true
}

stop_monitor() {
    if [ -n "${MONITOR_PID:-}" ]; then
        kill "$MONITOR_PID" 2>/dev/null || true
        wait "$MONITOR_PID" 2>/dev/null || true
        MONITOR_PID=
    fi
}

monitor_volume() {
    local mb
    while true; do
        mb=$(docker exec ocp-sandbox-agent-1 du -sm /sandbox/ws 2>/dev/null | awk '{print $1}') || true
        if [ -z "${mb:-}" ]; then
            break
        fi
        printf '{"time":"%s","workspace_mb":%s}\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$mb" >> "$ITEM_DIR/monitor.jsonl"
        if [ "$mb" -ge 2048 ]; then
            printf '{"time":"%s","stopped":true,"workspace_mb":%s}\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$mb" >> "$ITEM_DIR/monitor.jsonl"
            "$WORKTREE/harness-plugins/sandbox/run.sh" down >/dev/null 2>&1 || true
            break
        fi
        sleep 5
    done
}

start_monitor() {
    monitor_volume &
    MONITOR_PID=$!
    # The arm's own EXIT trap runs cleanup_arm, which stops the monitor and
    # releases the lock; a trap here must not replace it.
    trap 'stop_monitor' INT TERM
}

run_prompt() {
    local prompt_file=$1 title=$2
    cp "$prompt_file" "$ITEM_DIR/prompt.txt"
    rm -f "$OUT/plugin.log" "$OUT/weight.json"
    rm -rf "$OUT/replay"
    local start
    start=$(date +%s)
    local rc=0
    set +e
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode run --standalone --auto --format json \
        --title "$title" "$(cat "$prompt_file")" > "$ITEM_DIR/run.jsonl" 2> "$ITEM_DIR/run.err"
    rc=$?
    set -e
    printf '%s\n' "$rc" > "$ITEM_DIR/rc"
    printf '%s\n' "$(( $(date +%s) - start ))" > "$ITEM_DIR/elapsed-seconds"
    say "run rc=$rc in $(cat "$ITEM_DIR/elapsed-seconds")s"
    return 0
}

run_prompt_resume() {
    local prompt_file=$1 title=$2 sid=$3 tag=$4
    cp "$prompt_file" "$ITEM_DIR/prompt-$tag.txt"
    local start rc=0
    start=$(date +%s)
    set +e
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode run --standalone --auto --format json \
        --session "$sid" --title "$title" "$(cat "$prompt_file")" > "$ITEM_DIR/run-$tag.jsonl" 2> "$ITEM_DIR/run-$tag.err"
    rc=$?
    set -e
    printf '%s\n' "$rc" > "$ITEM_DIR/run-$tag.rc"
    printf '%s\n' "$(( $(date +%s) - start ))" > "$ITEM_DIR/run-$tag.elapsed-seconds"
    say "resume $tag rc=$rc in $(cat "$ITEM_DIR/run-$tag.elapsed-seconds")s"
    return 0
}

run_prompt_service() {
    local prompt_file=$1 title=$2
    cp "$prompt_file" "$ITEM_DIR/prompt.txt"
    local start rc=0
    start=$(date +%s)
    set +e
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode run --auto --format json \
        --title "$title" "$(cat "$prompt_file")" > "$ITEM_DIR/run.jsonl" 2> "$ITEM_DIR/run.err"
    rc=$?
    set -e
    printf '%s\n' "$rc" > "$ITEM_DIR/rc"
    printf '%s\n' "$(( $(date +%s) - start ))" > "$ITEM_DIR/elapsed-seconds"
    say "service run rc=$rc in $(cat "$ITEM_DIR/elapsed-seconds")s"
    return 0
}

run_prompt_service_resume() {
    local prompt_file=$1 sid=$2 tag=$3
    cp "$prompt_file" "$ITEM_DIR/prompt-$tag.txt"
    local start rc=0
    start=$(date +%s)
    set +e
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode run --auto --format json \
        --session "$sid" "$(cat "$prompt_file")" > "$ITEM_DIR/run-$tag.jsonl" 2> "$ITEM_DIR/run-$tag.err"
    rc=$?
    set -e
    printf '%s\n' "$rc" > "$ITEM_DIR/run-$tag.rc"
    printf '%s\n' "$(( $(date +%s) - start ))" > "$ITEM_DIR/run-$tag.elapsed-seconds"
    say "service resume $tag rc=$rc in $(cat "$ITEM_DIR/run-$tag.elapsed-seconds")s"
    return 0
}

start_service() {
    local out=$ITEM_DIR/service.txt
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec opencode service start > "$out" 2>&1 \
        || die "the background service did not start: $(cat "$out")"
    SERVICE_STARTED=1
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec opencode service status >> "$out" 2>&1 || true
    say "the background service started; its readings are $out"
}

export_session() {
    local file=$1 prefix=$2
    local ids="$ITEM_DIR/${prefix}session-ids.txt"
    jq -r 'select(.sessionID != null) | .sessionID' "$file" > "$ids" 2>/dev/null || true
    local id
    id=$(sed -n '1p' "$ids")
    if [ -z "$id" ] || [ "$id" = "null" ]; then
        say "no session id in $file"
        return 1
    fi
    printf '%s\n' "$id" > "$ITEM_DIR/${prefix}session-id.txt"
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode session export "$id" --standalone \
        > "$ITEM_DIR/${prefix}session.json" 2> "$ITEM_DIR/${prefix}session-export.err" || true
}

export_lane_session() {
    local lane_id
    lane_id=$(jq -r '[.messages[] | select(.type == "assistant") | .content[]? | select(.type == "tool" and .name == "subagent") | .state.metadata.sessionID] | last // empty' \
        "$ITEM_DIR/session.json" 2>/dev/null) || true
    if [ -z "${lane_id:-}" ] || [ "$lane_id" = "null" ]; then
        say "no lane session id in the parent export"
        return 1
    fi
    printf '%s\n' "$lane_id" > "$ITEM_DIR/lane-session-id.txt"
    "$WORKTREE/harness-plugins/sandbox/run.sh" opencode session export "$lane_id" --standalone \
        > "$ITEM_DIR/lane-session.json" 2> "$ITEM_DIR/lane-session-export.err" || true
    [ -f "$OUT/replay/$lane_id.json" ] && cp "$OUT/replay/$lane_id.json" "$ITEM_DIR/lane-replay.json" || true
    say "lane session $lane_id exported"
}

copy_evidence() {
    [ -f "$OUT/plugin.log" ] && cp "$OUT/plugin.log" "$ITEM_DIR/plugin.log" || true
    [ -f "$OUT/weight.json" ] && cp "$OUT/weight.json" "$ITEM_DIR/weight.json" || true
    [ -f "$OUT/guard.log" ] && cp "$OUT/guard.log" "$ITEM_DIR/guard.log" || true
    if [ -d "$OUT/replay" ]; then
        rm -rf "$ITEM_DIR/replay"
        cp -R "$OUT/replay" "$ITEM_DIR/replay"
    fi
}

capture_record() {
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec ctx unit entry list "$PROOF_UNIT" --json \
        > "$ITEM_DIR/entries-after.json" 2> "$ITEM_DIR/entries-after.err" || true
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec ctx unit list \
        > "$ITEM_DIR/final-state.txt" 2>&1 || true
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec ctx unit load "$PROOF_UNIT" 1 \
        > "$ITEM_DIR/load-page1.txt" 2>&1 || true
    "$WORKTREE/harness-plugins/sandbox/run.sh" exec ctx unit audit "$PROOF_UNIT" \
        > "$ITEM_DIR/audit.txt" 2>&1 || true
}

teardown_sandbox() {
    "$WORKTREE/harness-plugins/sandbox/run.sh" down >/dev/null 2>&1 || true
    docker volume rm -f ocp-sandbox-ws ocp-sandbox-home >/dev/null 2>&1 || true
}

cleanup_arm() {
    stop_monitor 2>/dev/null || true
    if [ "${SERVICE_STARTED:-0}" = "1" ]; then
        "$WORKTREE/harness-plugins/sandbox/run.sh" exec opencode service stop >/dev/null 2>&1 || true
        SERVICE_STARTED=0
    fi
    if [ "${ITEM_FINISHED:-0}" != "1" ]; then
        say "the arm did not finish; taking the sandbox down"
        teardown_sandbox
    fi
    arm_unlock
}

finish_item() {
    stop_monitor
    if [ "${SERVICE_STARTED:-0}" = "1" ]; then
        "$WORKTREE/harness-plugins/sandbox/run.sh" exec opencode service stop \
            > "$ITEM_DIR/service-stop.txt" 2>&1 || true
        SERVICE_STARTED=0
    fi
    teardown_sandbox
    docker ps -a --filter name=ocp-sandbox --format '{{.Names}} {{.Status}}' \
        > "$ITEM_DIR/containers-after.txt" 2>/dev/null || true
    docker volume ls --filter name=ocp-sandbox --format '{{.Name}}' \
        > "$ITEM_DIR/volumes-after.txt" 2>/dev/null || true
    {
        mount | grep -F "$OUT" 2>/dev/null || true
        hdiutil info 2>/dev/null | grep -F "out.sparseimage" || true
    } > "$ITEM_DIR/store-mount-after.txt" 2>/dev/null || true
    {
        pgrep -fl 'opencode run' 2>/dev/null || true
        pgrep -fl 'opencode service' 2>/dev/null || true
    } > "$ITEM_DIR/processes-after.txt" 2>/dev/null || true
    ITEM_FINISHED=1
    say "item $ITEM_NAME finished; containers: $(wc -l < "$ITEM_DIR/containers-after.txt" | tr -d ' '); processes: $(wc -l < "$ITEM_DIR/processes-after.txt" | tr -d ' ')"
}

