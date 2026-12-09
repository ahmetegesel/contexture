#!/bin/bash
# The output store: one fixed-size APFS image mounted under the scratch folder.
#
# The workspace and home volumes are capped by their tmpfs size in compose.yml.
# The output folder must stay readable on the host after the container stops, so
# it cannot be tmpfs; this helper gives it a disk image whose filesystem is the
# cap. Sourced by build.sh and run.sh, never run on its own.
set -u

store_image() { printf '%s/stores/out.sparseimage\n' "$1"; }
store_mount() { printf '%s/out\n' "$1"; }
store_capfile() { printf '%s/stores/out.cap\n' "$1"; }

store_attached() {
    mount | grep -F " on $1 " >/dev/null 2>&1
}

store_fail() {
    local err=$1
    if [ -s "$err" ]; then
        cat "$err" >&2
    fi
    rm -f "$err"
}

store_ensure() {
    local scratch=$1 cap=$2 image mount capfile err
    image=$(store_image "$scratch")
    mount=$(store_mount "$scratch")
    capfile=$(store_capfile "$scratch")
    mkdir -p "$scratch/stores" "$mount"
    if [ -f "$image" ] && [ "$(cat "$capfile" 2>/dev/null)" != "$cap" ]; then
        printf 'sandbox store: the output image is not sized %s; run build.sh --fresh to change the cap\n' "$cap" >&2
        return 1
    fi
    if store_attached "$mount"; then
        chmod 0777 "$mount"
        return 0
    fi
    if [ ! -f "$image" ]; then
        command -v hdiutil >/dev/null 2>&1 || {
            printf 'sandbox store: hdiutil is missing; the output cap cannot be built\n' >&2
            return 1
        }
        err="$scratch/stores/create.err"
        if ! hdiutil create -size "$cap" -fs APFS -type SPARSE -volname ocp-sandbox-out \
            "$image" >/dev/null 2>"$err"; then
            store_fail "$err"
            return 1
        fi
        rm -f "$err"
        printf '%s\n' "$cap" > "$capfile"
    fi
    err="$scratch/stores/attach.err"
    if ! hdiutil attach -nobrowse -mountpoint "$mount" "$image" >/dev/null 2>"$err"; then
        store_fail "$err"
        return 1
    fi
    rm -f "$err"
    chmod 0777 "$mount"
}

store_detach() {
    local mount=$1
    if store_attached "$mount"; then
        hdiutil detach "$mount" >/dev/null 2>&1 || return 1
    fi
}

store_reset() {
    local scratch=$1
    store_detach "$(store_mount "$scratch")" || true
    rm -f "$(store_image "$scratch")" "$(store_capfile "$scratch")"
}
