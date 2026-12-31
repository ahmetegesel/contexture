#!/bin/bash
# The kill and restart drill: a SIGKILL between the replay row's save and the
# loop row's save, then a resume that must adopt the prepared period on the
# record hash with no build and no stamp. Two scenarios: a handoff seal, and a
# compaction with no order before it (a waiting loop, force-sealed). Runs on
# the host with no model, against a scratch workspace at record format 2 under
# .contexture/tmp, made by the ctx on PATH (the proof task's released ctx).
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
WORKTREE=$(cd "$HERE/../../.." && pwd)
COMMON=$(git -C "$WORKTREE" rev-parse --git-common-dir)
case "$COMMON" in
    /*) ;;
    *) COMMON="$WORKTREE/$COMMON" ;;
esac
MAIN=$(cd "$(dirname "$COMMON")" && pwd)
SCRATCH=${KILL_DRILL_SCRATCH:-$MAIN/.contexture/tmp/build-the-fallbacks/kill-drill}
WS="$SCRATCH/ws"
OUT="$SCRATCH/out"

say() { printf 'kill drill: %s\n' "$*"; }
die() { printf 'kill drill: %s\n' "$*" >&2; exit 1; }

if [ "${1:-}" = "--fresh" ]; then
    rm -rf "$SCRATCH"
fi
mkdir -p "$OUT" "$WS"

if [ ! -d "$WS/.contexture" ]; then
    git -C "$WS" init -q
    (
        cd "$WS"
        CTX_CEILING_DIRECTORIES="$SCRATCH" ctx init --non-interactive --extensions=none
    ) >"$OUT/init.log" 2>&1 || die "ctx init refused; see $OUT/init.log"
    (
        cd "$WS"
        CTX_CEILING_DIRECTORIES="$SCRATCH" ctx unit begin portable-runtime \
            --objective="Kill drill scratch unit"
    ) >"$OUT/unit.log" 2>&1 || die "the scratch unit could not be begun; see $OUT/unit.log"
    git -C "$WS" add -A
    git -C "$WS" -c user.name=drill -c user.email=drill@example.invalid commit -q -m "kill drill workspace"
    say "scratch workspace built at $WS"
fi

record_hash() {
    local dir="$OUT/record-hash"
    rm -rf "$dir"
    mkdir -p "$dir"
    local page=1
    while :; do
        local file="$dir/page-$page.out"
        if [ "$page" -eq 1 ]; then
            if ! (
                cd "$WS"
                CTX_CEILING_DIRECTORIES="$SCRATCH" ctx unit load portable-runtime
            ) >"$file" 2>/dev/null; then
                return 1
            fi
        else
            if ! (
                cd "$WS"
                CTX_CEILING_DIRECTORIES="$SCRATCH" ctx unit load portable-runtime "$page"
            ) >"$file" 2>/dev/null; then
                rm -f "$file"
                break
            fi
        fi
        page=$((page + 1))
    done
    [ "$page" -gt 1 ] || return 1
    local index=1
    while [ "$index" -lt "$page" ]; do
        cat "$dir/page-$index.out"
        index=$((index + 1))
    done | if command -v shasum >/dev/null 2>&1; then shasum -a 256; else sha256sum; fi | awk '{print $1}'
}

rm -f "$OUT"/state-*.json "$OUT"/result-*.json "$OUT"/drill-*.jsonl \
    "$OUT"/prepare-*.out "$OUT"/prepare-*.err "$OUT"/resume-*.out "$OUT"/resume-*.err

run_scenario() {
    local name=$1
    local prepare_phase=$2
    local prepare_sealed=$3
    local resume_phase=$4
    local before mid after
    local period_after loop_phase loop_sealed prepare_stamps
    local row_version row_stamped row_anchor row_hash
    local resume_builds resume_sealed resume_period resume_phase_got
    local resume_stamps resume_builds_log resume_adopted resume_hash

    before=$(record_hash) || die "$name: the scratch record cannot be loaded"

    set +e
    (
        cd "$MAIN"
        KILL_DRILL_SCRATCH="$SCRATCH" CTX_CEILING_DIRECTORIES="$SCRATCH" \
            bun "$HERE/kill-restart.ts" prepare "$name"
    ) >"$OUT/prepare-$name.out" 2>"$OUT/prepare-$name.err"
    local prepare_rc=$?
    set -e
    [ "$prepare_rc" -eq 137 ] || die "$name: the kill did not land: prepare rc $prepare_rc, not 137"
    say "$name: prepare killed at $prepare_rc after the replay row's save"

    period_after=$(jq -r '.rows["replay:'"ses_kill_drill"'"] | fromjson | .period' "$OUT/state-$name.json")
    row_version=$(jq -r '.rows["replay:'"ses_kill_drill"'"] | fromjson | .version' "$OUT/state-$name.json")
    row_hash=$(jq -r '.rows["replay:'"ses_kill_drill"'"] | fromjson | .recordHash' "$OUT/state-$name.json")
    row_stamped=$(jq -r '.rows["replay:'"ses_kill_drill"'"] | fromjson | has("stamped")' "$OUT/state-$name.json")
    row_anchor=$(jq -r '.rows["replay:'"ses_kill_drill"'"] | fromjson | has("anchor")' "$OUT/state-$name.json")
    loop_phase=$(jq -r '.rows["loop:'"ses_kill_drill"'"] | fromjson | .phase' "$OUT/state-$name.json")
    loop_sealed=$(jq -r '.rows["loop:'"ses_kill_drill"'"] | fromjson | .sealed' "$OUT/state-$name.json")
    [ "$period_after" -eq 2 ] || die "$name: the prepared period is $period_after, not 2"
    [ "$row_version" -eq 2 ] || die "$name: the prepared replay row is version $row_version, not 2"
    [ "$row_stamped" = "false" ] || die "$name: the prepared replay row still carries stamped"
    [ "$row_anchor" = "false" ] || die "$name: the prepared replay row still carries anchor"
    [ -n "$row_hash" ] || die "$name: the prepared replay row has no recordHash"
    [ "$row_hash" = "$before" ] || die "$name: the prepared row recordHash $row_hash does not match the record $before"
    [ "$loop_phase" = "$prepare_phase" ] || die "$name: the stale loop row phase is $loop_phase, not $prepare_phase"
    [ "$loop_sealed" -eq "$prepare_sealed" ] || die "$name: the stale loop row sealed is $loop_sealed, not $prepare_sealed"
    prepare_stamps=$(grep -c '"event":"stamp"' "$OUT/drill-$name-prepare.jsonl" || true)
    [ "$prepare_stamps" -eq 0 ] || die "$name: prepare wrote $prepare_stamps stamps, not 0"
    mid=$(record_hash) || die "$name: the record cannot be loaded after prepare"
    [ "$mid" = "$before" ] || die "$name: the record moved during prepare: $before -> $mid"
    say "$name: period 2 is prepared with record hash $mid; the loop row is stale; no stamp written"

    (
        cd "$MAIN"
        KILL_DRILL_SCRATCH="$SCRATCH" CTX_CEILING_DIRECTORIES="$SCRATCH" \
            bun "$HERE/kill-restart.ts" resume "$name"
    ) >"$OUT/resume-$name.out" 2>"$OUT/resume-$name.err" || die "$name: resume failed; see $OUT/resume-$name.err"

    resume_builds=$(jq -r '.builds' "$OUT/result-$name-resume.json")
    resume_sealed=$(jq -r '.sealed' "$OUT/result-$name-resume.json")
    resume_period=$(jq -r '.period' "$OUT/result-$name-resume.json")
    resume_phase_got=$(jq -r '.phase' "$OUT/result-$name-resume.json")
    resume_hash=$(jq -r '.recordHash' "$OUT/result-$name-resume.json")
    resume_stamps=$(grep -c '"event":"stamp"' "$OUT/drill-$name-resume.jsonl" || true)
    resume_builds_log=$(grep -c '"event":"replay-built"' "$OUT/drill-$name-resume.jsonl" || true)
    resume_adopted=$(grep -c '"event":"seal-adopted"' "$OUT/drill-$name-resume.jsonl" || true)
    after=$(record_hash) || die "$name: the record cannot be loaded after resume"

    [ "$resume_builds" -eq 0 ] || die "$name: resume built the replay $resume_builds times, not 0"
    [ "$resume_builds_log" -eq 0 ] || die "$name: resume logged $resume_builds_log replay builds, not 0"
    [ "$resume_stamps" -eq 0 ] || die "$name: resume wrote $resume_stamps stamps, not 0"
    [ "$resume_adopted" -eq 1 ] || die "$name: resume logged $resume_adopted adoptions, not 1"
    [ "$resume_sealed" -eq 1 ] || die "$name: resume sealed $resume_sealed, not 1"
    [ "$resume_period" -eq 2 ] || die "$name: resume period is $resume_period, not 2"
    [ "$resume_phase_got" = "$resume_phase" ] || die "$name: resume phase moved to $resume_phase_got"
    [ "$resume_hash" = "$before" ] || die "$name: resume recordHash $resume_hash does not match $before"
    [ "$after" = "$mid" ] || die "$name: the record moved on resume: $mid -> $after"

    jq -n \
        --arg scenario "$name" --arg before "$before" --arg mid "$mid" --arg after "$after" \
        --arg preparedHash "$row_hash" --arg resumeHash "$resume_hash" \
        --argjson version "$row_version" \
        --argjson period "$period_after" --argjson prepareStamps "$prepare_stamps" \
        --argjson builds "$resume_builds" --argjson stamps "$resume_stamps" \
        --argjson adopted "$resume_adopted" --argjson sealed "$resume_sealed" \
        '{scenario:$scenario, recordBefore:$before, recordMid:$mid, recordAfter:$after,
          preparedRecordHash:$preparedHash, resumeRecordHash:$resumeHash, version:$version,
          period:$period, prepareStamps:$prepareStamps, resumeBuilds:$builds, resumeStamps:$stamps,
          resumeAdopted:$adopted, resumeSealed:$sealed, verdict:"adopted on the record hash with no build and no stamp"}' \
        >"$OUT/kill-drill-$name.json"

    say "$name: resume adopted period 2 on the record hash with no build and no stamp; record stays $after"
}

run_scenario handoff handed 0 handed
run_scenario no-order waiting 1 waiting

jq -n \
    --slurpfile handoff "$OUT/kill-drill-handoff.json" \
    --slurpfile noOrder "$OUT/kill-drill-no-order.json" \
    '{handoff:$handoff[0], noOrder:$noOrder[0], verdict:"both scenarios adopted on the record hash with no build and no stamp"}' \
    >"$OUT/kill-drill.json"
cat "$OUT/kill-drill.json"
