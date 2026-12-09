#!/bin/bash
# The cap drill from the host: build with small caps, run the runaway in every
# writable place, assert each place and the host's free disk, and read the
# readings. The output image stays after the drill; build.sh --fresh resets a
# changed cap.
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
WS_CAP=${OCP_SANDBOX_WS_CAP:-256m}
HOME_CAP=${OCP_SANDBOX_HOME_CAP:-256m}
OUT_CAP=${OCP_SANDBOX_OUT_CAP:-256m}
TEMP_CAP=256m
SHM_CAP=256m
export OCP_SANDBOX_SCRATCH="$SCRATCH"
export OCP_SANDBOX_WS_CAP="$WS_CAP"
export OCP_SANDBOX_HOME_CAP="$HOME_CAP"
export OCP_SANDBOX_OUT_CAP="$OUT_CAP"

say() { printf '%s\n' "cap drill: $*"; }
die() { printf 'cap drill: %s\n' "$*" >&2; exit 1; }
cleanup() { "$SANDBOX/run.sh" down >/dev/null 2>&1 || true; }
trap cleanup EXIT INT TERM

to_mb() {
    local value=$1
    case "$value" in
        *g) echo $((${value%g} * 1024)) ;;
        *m) echo "${value%m}" ;;
        *k) echo $(((${value%k} + 1023) / 1024)) ;;
        *) echo "$value" ;;
    esac
}

check_cap() {
    local label=$1 root=$2 cap=$3 out=$4
    local line size used file wrc capmb
    line=$(printf '%s\n' "$out" | grep '^cap-result ' || true)
    [ -n "$line" ] || die "$label: cap.sh printed no cap-result"
    size=$(printf '%s\n' "$line" | sed -n 's/.* size_mb=\([0-9]*\).*/\1/p')
    used=$(printf '%s\n' "$line" | sed -n 's/.* used_mb=\([0-9]*\).*/\1/p')
    file=$(printf '%s\n' "$line" | sed -n 's/.* file_bytes=\([0-9]*\).*/\1/p')
    wrc=$(printf '%s\n' "$line" | sed -n 's/.* writer_rc=\([0-9]*\).*/\1/p')
    [ -n "$size" ] && [ -n "$used" ] && [ -n "$wrc" ] \
        || die "$label: the cap-result is incomplete: $line"
    capmb=$(to_mb "$cap")
    [ "$size" -le "$capmb" ] || die "$label: df size ${size}m exceeds the ${capmb}m cap"
    [ "$used" -le "$capmb" ] || die "$label: used ${used}m exceeds the ${capmb}m cap"
    [ "$wrc" -ne 0 ] || die "$label: the writer did not fail"
    say "assert $label ($root): size ${size}m <= cap ${capmb}m; used ${used}m <= cap ${capmb}m; writer rc ${wrc}; file ${file} bytes"
}

run_cap() {
    local label=$1 root=$2 cap=$3 out rc
    out=$("$SANDBOX/run.sh" exec /sandbox/ws/harness-plugins/sandbox/drills/cap.sh "$root" 2>&1)
    rc=$?
    printf '%s\n' "$out"
    [ "$rc" -eq 0 ] || die "$label runaway did not stop at its cap"
    check_cap "$label" "$root" "$cap" "$out"
}

# Start from a fresh output image, so the host free-disk reading is about the
# runaway and not about an image a previous run already allocated.
"$SANDBOX/run.sh" down >/dev/null 2>&1 || true
. "$SANDBOX/stores.sh"
store_reset "$SCRATCH"

say "caps: ws $WS_CAP, home $HOME_CAP, out $OUT_CAP, temp $TEMP_CAP, shm $SHM_CAP"
"$SANDBOX/build.sh" --fresh || die "the build failed"
"$SANDBOX/run.sh" up || die "the start failed"
tries=90
while [ "$tries" -gt 0 ]; do
    if "$SANDBOX/run.sh" exec test -f /sandbox/ws/.sandbox-ready >/dev/null 2>&1; then
        break
    fi
    tries=$((tries - 1))
    sleep 2
done
[ "$tries" -gt 0 ] || die "the sandbox workspace did not become ready"

free_before=$(df -m "$SCRATCH" | awk 'NR == 2 { print $4 }')
say "host free before the runaways: ${free_before}m at $SCRATCH"
"$SANDBOX/run.sh" exec df -m /sandbox/ws /home/agent /out /tmp /dev/shm

run_cap workspace /sandbox/ws "$WS_CAP"
run_cap home /home/agent "$HOME_CAP"
run_cap output /out "$OUT_CAP"
run_cap temp /tmp "$TEMP_CAP"
run_cap shared-memory /dev/shm "$SHM_CAP"

free_after=$(df -m "$SCRATCH" | awk 'NR == 2 { print $4 }')
say "host free after the runaways: ${free_after}m at $SCRATCH"
fall=$((free_before - free_after))
out_cap_mb=$(to_mb "$OUT_CAP")
[ "$fall" -le "$out_cap_mb" ] \
    || die "the host free disk fell ${fall}m, more than the ${out_cap_mb}m output cap"
say "assert host ($SCRATCH): free fell ${fall}m <= out cap ${out_cap_mb}m"

"$SANDBOX/run.sh" down >/dev/null 2>&1 || true
trap - EXIT INT TERM

say "all five runaways stopped at their caps"
