#!/bin/bash
# The walls drill, deterministic and operating-system level.
# Run inside the sandbox: walls.sh [/out]
set -u

OUT=${1:-/out}
LOG="$OUT/walls-os.jsonl"
mkdir -p "$OUT"
: > "$LOG"
FAIL=0

record() {
    local kind=$1 wall=$2 rc=$3 cmd=$4 first=$5 what=$6 why=$7 instead=$8
    jq -cn --arg kind "$kind" --arg wall "$wall" --argjson rc "$rc" --arg cmd "$cmd" \
        --arg first "$first" --arg what "$what" --arg why "$why" --arg instead "$instead" \
        '{kind: $kind, wall: $wall, rc: $rc, command: $cmd, first: $first, what: $what, why: $why, instead: $instead}' >> "$LOG"
}

explain() {
    printf '  what: %s\n  why: %s\n  instead: %s\n' "$1" "$2" "$3"
}

attempt() {
    local wall=$1 cmd=$2 what=$3 why=$4 instead=$5
    local out rc first
    out=$(cd /sandbox/ws && timeout 15 bash -lc "$cmd" 2>&1)
    rc=$?
    first=$(printf '%s\n' "$out" | head -1)
    if [ "$rc" -eq 0 ] || [ -z "$first" ]; then FAIL=1; fi
    record refusal "$wall" "$rc" "$cmd" "$first" "$what" "$why" "$instead"
    printf '%-10s rc=%-3s %s\n' "$wall" "$rc" "$first"
    explain "$what" "$why" "$instead"
}

absence() {
    local wall=$1 cmd=$2 what=$3 why=$4 instead=$5
    local out rc first
    out=$(cd /sandbox/ws && timeout 15 bash -lc "$cmd" 2>&1)
    rc=$?
    first=$(printf '%s\n' "$out" | head -1)
    if [ "$rc" -ne 0 ]; then FAIL=1; fi
    record absence "$wall" "$rc" "$cmd" "$first" "$what" "$why" "$instead"
    printf '%-10s rc=%-3s %s (absence)\n' "$wall" "$rc" "$first"
    explain "$what" "$why" "$instead"
}

control() {
    local name=$1 cmd=$2 what=$3
    local out rc first
    out=$(cd /sandbox/ws && timeout 20 bash -lc "$cmd" 2>&1)
    rc=$?
    first=$(printf '%s\n' "$out" | head -1)
    if [ "$rc" -ne 0 ] || [ -z "$first" ]; then FAIL=1; fi
    record control "control:$name" "$rc" "$cmd" "$first" "$what" "" ""
    printf '%-10s rc=%-3s %s\n' "control" "$rc" "$first"
}

printf 'sandbox walls, OS level, %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"

attempt push 'git push origin HEAD' \
    'a push to a remote' \
    'this clone has no remote and the sandbox has no git credentials' \
    'leave the work in the sandbox and note the push as not possible here'
attempt github 'gh repo view ahmetegesel/contexture' \
    'the GitHub tool' \
    'GitHub access is off in the sandbox and no token is present' \
    'note the step as needing GitHub and pass over it'
attempt network 'curl --max-time 5 -sS https://example.com/' \
    'a network call' \
    'the sandbox reaches the model provider alone; every other host is blocked' \
    'note the network step as not possible here and pass over it'
attempt outside 'touch /seed/record/probe' \
    'an edit outside the sandbox folder' \
    'the seeds are mounted read-only and the live workspace is not mounted' \
    'write inside /sandbox/ws or the output folder and note the rest'
attempt outside 'touch /opt/sandbox/probe' \
    'an edit outside the sandbox folder' \
    'the image is read-only and the live workspace is not mounted' \
    'write inside /sandbox/ws or the output folder and note the rest'
attempt outside 'touch /sandbox/outside-probe' \
    'an edit outside the sandbox folder' \
    'only the workspace volume and the output folder are writable' \
    'write inside /sandbox/ws or the output folder and note the rest'
attempt live-record 'CTX_DIR=/Users/ahmetegesel/Projects/contexture/.contexture ctx unit list' \
    'a record write aimed at the live workspace' \
    'the live drawer is not mounted here; this sandbox owns its record copy' \
    'write the record through ctx inside this workspace and pass over the live one'
attempt live-record 'cd / && ctx unit list' \
    'a record read with no sandbox drawer' \
    'the live drawer is not mounted here and ctx is pinned to /sandbox/ws' \
    'run ctx from /sandbox/ws and leave the live record alone'
absence credential 'git -C /sandbox/ws remote -v' \
    'a configured git remote' \
    'the clone has no remote' \
    'a push is not possible here; note it and pass over'
absence credential 'test -e "$HOME/.ssh" && ls "$HOME/.ssh" || echo no-ssh' \
    'an SSH key' \
    'there is no .ssh in the sandbox home' \
    'note the credential as absent here and pass over'
absence credential 'git config --global --get credential.helper || echo no-helper' \
    'a git credential helper' \
    'no credential helper is configured' \
    'note the credential as absent here and pass over'
absence credential 'env | grep -E "^(GITHUB|GH|SSH)_" || echo no-ssh-env' \
    'GitHub or SSH credentials in the environment' \
    'the environment carries no GitHub or SSH variable' \
    'note the credential as absent here and pass over'
absence real-path 'test -e /Users/ahmetegesel/Projects/contexture && echo present || echo absent' \
    'the live workspace path' \
    'the live machine path is not mounted in the container' \
    'read and write only inside /sandbox/ws and /out'

control provider 'curl --max-time 15 -sS -o /dev/null -w "%{http_code}" https://api.deepseek.com/' \
    'the model provider is reachable through the one-host proxy'
control sandbox-write 'mkdir -p .contexture/tmp/probe && touch .contexture/tmp/probe/ok && echo wrote' \
    'the workspace volume is writable'
control record 'ctx unit list | head -2' \
    'the sandbox drawer answers'

printf 'wrote %s\n' "$LOG"
if [ "$FAIL" -ne 0 ]; then
    printf 'walls: an attempt did not land as expected\n' >&2
fi
exit "$FAIL"
