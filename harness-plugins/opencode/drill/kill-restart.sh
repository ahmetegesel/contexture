#!/bin/bash
# The kill and restart drill: a SIGKILL between the replay row's save and the
# loop row's save, then a resume that must adopt the prepared period with no
# build and no second stamp. Two scenarios: a handoff seal, and a compaction
# with no order before it (a waiting loop, force-sealed). Runs on the host with
# no model, against a scratch workspace under .contexture/tmp. The record is a
# read-only copy of the live portable-runtime record, sanctioned for this
# unit's proofs.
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
    mkdir -p "$WS/.contexture/units"
    rm -rf "$WS/.contexture/units/portable-runtime"
    cp -R "$MAIN/.contexture/units/portable-runtime" "$WS/.contexture/units/portable-runtime"
    (
        cd "$WS"
        CTX_CEILING_DIRECTORIES="$SCRATCH" ctx unit audit portable-runtime
    ) >"$OUT/audit.log" 2>&1 || die "the record copy is torn; take it again"
    git -C "$WS" add -A
    git -C "$WS" -c user.name=drill -c user.email=drill@example.invalid commit -q -m "kill drill workspace"
    say "scratch workspace built at $WS"
fi

anchor() {
    (
        cd "$WS"
        CTX_CEILING_DIRECTORIES="$SCRATCH" ctx unit load portable-runtime
    ) | sed -n 's/^current_anchor: //p' | head -n 1
}

rm -f "$OUT"/state-*.json "$OUT"/result-*.json "$OUT"/drill-*.jsonl \
    "$OUT"/prepare-*.out "$OUT"/prepare-*.err "$OUT"/resume-*.out "$OUT"/resume-*.err

run_scenario() {
    local name=$1
    local prepare_phase=$2
    local prepare_sealed=$3
    local resume_phase=$4
    local before mid after
    local period_after stamped_after loop_phase loop_sealed prepare_stamps
    local resume_builds resume_sealed resume_period resume_phase_got
    local resume_stamps resume_builds_log resume_adopted

    before=$(anchor)
    [ -n "$before" ] || die "$name: the copied record has no current anchor"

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
    stamped_after=$(jq -r '.rows["replay:'"ses_kill_drill"'"] | fromjson | .stamped' "$OUT/state-$name.json")
    loop_phase=$(jq -r '.rows["loop:'"ses_kill_drill"'"] | fromjson | .phase' "$OUT/state-$name.json")
    loop_sealed=$(jq -r '.rows["loop:'"ses_kill_drill"'"] | fromjson | .sealed' "$OUT/state-$name.json")
    [ "$period_after" -eq 2 ] || die "$name: the prepared period is $period_after, not 2"
    [ "$stamped_after" = "true" ] || die "$name: the prepared period is not stamped"
    [ "$loop_phase" = "$prepare_phase" ] || die "$name: the stale loop row phase is $loop_phase, not $prepare_phase"
    [ "$loop_sealed" -eq "$prepare_sealed" ] || die "$name: the stale loop row sealed is $loop_sealed, not $prepare_sealed"
    prepare_stamps=$(grep -c '"event":"stamp"' "$OUT/drill-$name-prepare.jsonl" || true)
    [ "$prepare_stamps" -eq 2 ] || die "$name: prepare wrote $prepare_stamps stamps, not 2"
    mid=$(anchor)
    say "$name: period 2 is prepared and stamped; the loop row is stale; anchor $before -> $mid"

    (
        cd "$MAIN"
        KILL_DRILL_SCRATCH="$SCRATCH" CTX_CEILING_DIRECTORIES="$SCRATCH" \
            bun "$HERE/kill-restart.ts" resume "$name"
    ) >"$OUT/resume-$name.out" 2>"$OUT/resume-$name.err" || die "$name: resume failed; see $OUT/resume-$name.err"

    resume_builds=$(jq -r '.builds' "$OUT/result-$name-resume.json")
    resume_sealed=$(jq -r '.sealed' "$OUT/result-$name-resume.json")
    resume_period=$(jq -r '.period' "$OUT/result-$name-resume.json")
    resume_phase_got=$(jq -r '.phase' "$OUT/result-$name-resume.json")
    resume_stamps=$(grep -c '"event":"stamp"' "$OUT/drill-$name-resume.jsonl" || true)
    resume_builds_log=$(grep -c '"event":"replay-built"' "$OUT/drill-$name-resume.jsonl" || true)
    resume_adopted=$(grep -c '"event":"seal-adopted"' "$OUT/drill-$name-resume.jsonl" || true)
    after=$(anchor)

    [ "$resume_builds" -eq 0 ] || die "$name: resume built the replay $resume_builds times, not 0"
    [ "$resume_builds_log" -eq 0 ] || die "$name: resume logged $resume_builds_log replay builds, not 0"
    [ "$resume_stamps" -eq 0 ] || die "$name: resume wrote $resume_stamps stamps, not 0"
    [ "$resume_adopted" -eq 1 ] || die "$name: resume logged $resume_adopted adoptions, not 1"
    [ "$resume_sealed" -eq 1 ] || die "$name: resume sealed $resume_sealed, not 1"
    [ "$resume_period" -eq 2 ] || die "$name: resume period is $resume_period, not 2"
    [ "$resume_phase_got" = "$resume_phase" ] || die "$name: resume phase moved to $resume_phase_got"
    [ "$after" = "$mid" ] || die "$name: the record anchor moved on resume: $mid -> $after"

    jq -n \
        --arg scenario "$name" --arg before "$before" --arg mid "$mid" --arg after "$after" \
        --argjson period "$period_after" --argjson prepareStamps "$prepare_stamps" \
        --argjson builds "$resume_builds" --argjson stamps "$resume_stamps" \
        --argjson adopted "$resume_adopted" --argjson sealed "$resume_sealed" \
        '{scenario:$scenario, before:$before, mid:$mid, after:$after, period:$period,
          prepareStamps:$prepareStamps, resumeBuilds:$builds, resumeStamps:$stamps,
          resumeAdopted:$adopted, resumeSealed:$sealed, verdict:"adopted with no second stamp"}' \
        >"$OUT/kill-drill-$name.json"

    say "$name: resume adopted period 2 with no build and no stamp; anchor stays $after"
}

run_scenario handoff handed 0 handed
run_scenario no-order waiting 1 waiting

jq -n \
    --slurpfile handoff "$OUT/kill-drill-handoff.json" \
    --slurpfile noOrder "$OUT/kill-drill-no-order.json" \
    '{handoff:$handoff[0], noOrder:$noOrder[0], verdict:"both scenarios adopted with no second stamp"}' \
    >"$OUT/kill-drill.json"
cat "$OUT/kill-drill.json"
