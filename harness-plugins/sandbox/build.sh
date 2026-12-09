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
OUT_CAP=${OCP_SANDBOX_OUT_CAP:-2g}
ASSETS="$SCRATCH/assets"
IMAGE_CONTEXT="$SCRATCH/image"
TAG=contexture-sandbox/opencode:2.4.1

. "$HERE/stores.sh"

say() { printf '%s\n' "sandbox build: $*"; }
die() { printf 'sandbox build: %s\n' "$*" >&2; exit 1; }

mkdir -p "$SCRATCH" "$ASSETS" "$SCRATCH/out"

if [ "${1:-}" = "--fresh" ]; then
    say "removing the sandbox containers and volumes"
    docker rm -f ocp-sandbox-agent-1 ocp-sandbox-proxy-1 ocp-sandbox-proxy-go-1 >/dev/null 2>&1 || true
    docker volume rm -f ocp-sandbox-ws ocp-sandbox-home >/dev/null 2>&1 || true
    store_detach "$(store_mount "$SCRATCH")" || true
    if [ -f "$(store_image "$SCRATCH")" ] \
        && [ "$(cat "$(store_capfile "$SCRATCH")" 2>/dev/null)" != "$OUT_CAP" ]; then
        say "the output cap changed; resetting the output image"
        store_reset "$SCRATCH"
    fi
    rm -rf "$SCRATCH/record" "$SCRATCH/record.unit" "$SCRATCH/source.bundle" "$IMAGE_CONTEXT"
fi

store_ensure "$SCRATCH" "$OUT_CAP" || die "the output store could not be mounted at $SCRATCH/out"
say "output store: $OUT_CAP, mounted at $SCRATCH/out"

fetch() {
    local url=$1 dest=$2
    if [ -f "$dest" ]; then
        return
    fi
    say "fetching $(basename "$dest")"
    curl -fsSL "$url" -o "$dest"
}

fetch_verified() {
    local url=$1 sums=$2 name=$3 dest=$4
    fetch "$url" "$dest"
    fetch "$sums" "$ASSETS/$name.SHA256SUMS"
    (cd "$ASSETS" && grep " $name$" "$name.SHA256SUMS" | shasum -a 256 -c - >/dev/null) \
        || die "checksum mismatch for $name"
}

fetch_verified \
    "https://github.com/anomalyco/opencode/releases/download/v2.4.1/opencode-linux-arm64.tar.gz" \
    "https://github.com/anomalyco/opencode/releases/download/v2.4.1/SHA256SUMS" \
    "opencode-linux-arm64.tar.gz" "$ASSETS/opencode-linux-arm64.tar.gz"

fetch_verified \
    "https://github.com/ahmetegesel/contexture/releases/download/v0.92.0/contexture-aarch64-unknown-linux-musl" \
    "https://github.com/ahmetegesel/contexture/releases/download/v0.92.0/SHA256SUMS" \
    "contexture-aarch64-unknown-linux-musl" "$ASSETS/contexture-aarch64-unknown-linux-musl"
say "assets verified"

rm -f "$SCRATCH/source.bundle"
git -C "$WORKTREE" bundle create "$SCRATCH/source.bundle" HEAD >/dev/null
say "source bundle: $(git -C "$WORKTREE" rev-parse --short HEAD)"

rm -rf "$IMAGE_CONTEXT"
mkdir -p "$IMAGE_CONTEXT/assets" "$IMAGE_CONTEXT/overlay"
cp "$HERE/Dockerfile" "$HERE/sandbox-init.sh" "$HERE/neutral-record.sh" "$IMAGE_CONTEXT/"
cp "$HERE/overlay/AGENTS.workspace.md" "$HERE/overlay/opencode.json" \
    "$HERE/overlay/sandbox-guard.ts" "$HERE/overlay/harness-plugins-config.json" "$IMAGE_CONTEXT/overlay/"
cp "$ASSETS/opencode-linux-arm64.tar.gz" "$ASSETS/contexture-aarch64-unknown-linux-musl" \
    "$IMAGE_CONTEXT/assets/"
MODELS=${OCP_SANDBOX_MODELS:-$HOME/.cache/opencode/models.json}
[ -f "$MODELS" ] || die "the model catalog cache is missing: $MODELS"
cp "$MODELS" "$IMAGE_CONTEXT/models.json"

docker build --platform linux/arm64 -t "$TAG" "$IMAGE_CONTEXT"
say "image $TAG ready"

# The neutral record is built with ctx's own verbs inside the image, into a
# one-off workspace's drawer, and kept as the seed both arms copy in. It carries
# nothing about boots: neutral-record.sh refuses a record that names one.
if [ ! -d "$SCRATCH/record" ]; then
    RECORD_BUILD="$SCRATCH/record-build"
    rm -rf "$RECORD_BUILD"
    mkdir -p "$RECORD_BUILD"
    chmod 0777 "$RECORD_BUILD"
    docker run --rm --platform linux/arm64 -u agent -e HOME=/home/agent \
        -v "$RECORD_BUILD:/out" --entrypoint /usr/local/bin/neutral-record \
        "$TAG" /out
    [ -f "$RECORD_BUILD/record.digest" ] && [ -d "$RECORD_BUILD/record" ] \
        || die "the neutral record was not built"
    mv "$RECORD_BUILD/record" "$SCRATCH/record"
    mv "$RECORD_BUILD/record.digest" "$SCRATCH/record.digest"
    [ -f "$RECORD_BUILD/record.unit" ] && mv "$RECORD_BUILD/record.unit" "$SCRATCH/record.unit"
    rm -rf "$RECORD_BUILD"
fi
DIGEST=$(cat "$SCRATCH/record.digest" 2>/dev/null || echo missing)
say "neutral record seeded: $DIGEST"

say "workspace and home: tmpfs, ${OCP_SANDBOX_WS_CAP:-1g} and ${OCP_SANDBOX_HOME_CAP:-1g}; output: $OUT_CAP"
say "next: $HERE/run.sh up"
