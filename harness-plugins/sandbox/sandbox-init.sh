#!/bin/bash
set -euo pipefail

WS=/sandbox/ws
SEED=/seed
OVERLAY=/opt/sandbox/overlay
MARKER="$WS/.sandbox-ready"

say() { printf '%s\n' "sandbox: $*"; }
die() { printf 'sandbox: %s\n' "$*" >&2; exit 1; }

if [ -f "$MARKER" ]; then
    say "ready"
    exec "$@"
fi

say "building from nothing"
find "$WS" -mindepth 1 -maxdepth 1 -exec rm -rf {} + 2>/dev/null || true

git clone --quiet "$SEED/source.bundle" "$WS"
git -C "$WS" remote remove origin || true
git -C "$WS" switch -c sandbox >/dev/null 2>&1 || true
rm -rf "$WS/.contexture"

cd "$WS"
ctx init --non-interactive --extensions=none >/tmp/init.log 2>&1 || {
    cat /tmp/init.log
    die "ctx init refused"
}
say "workspace initialized"

mkdir -p .contexture/units
cp -R "$SEED/record" ".contexture/units/field-archive"
say "neutral record seeded ($(du -sh .contexture/units/field-archive | cut -f1))"

[ -f "$SEED/record.digest" ] || die "the neutral record carries no digest"
DIGEST=$(find .contexture/units/field-archive -type f -print0 | sort -z | xargs -0 shasum | awk '{print $1}' | shasum | cut -d' ' -f1)
[ "$DIGEST" = "$(sed -n 's/^record digest: //p' "$SEED/record.digest")" ] \
    || die "the neutral record does not match its digest"
say "the record matches its digest: $DIGEST"

NEXT=$(ctx unit list | awk '
    /^field-archive$/ { unit = 1; next }
    unit && /^  next: / { sub(/^  next: /, ""); sub(/ \(IN_PROGRESS\)$/, ""); print; exit }
')
[ "$NEXT" = "collect-source-notes" ] || die "the reading task is not the derived move: $NEXT"
say "collect-source-notes is the derived move"

ctx unit audit field-archive || die "the neutral record is torn, rebuild it"
say "record audit clean"

cp "$OVERLAY/AGENTS.workspace.md" "$WS/AGENTS.workspace.md"
cp "$OVERLAY/opencode.json" "$WS/opencode.json"
if [ -d "$WS/harness-plugins/opencode" ]; then
    cp "$OVERLAY/harness-plugins-config.json" "$WS/harness-plugins/opencode/config.json"
    say "the sandbox's own plugin configuration replaced the product's in the copy"
fi
mkdir -p "$WS/.opencode/plugins"
cp "$OVERLAY/sandbox-guard.ts" "$WS/.opencode/plugins/sandbox-guard.ts"
if [ -f "$WS/harness-plugins/opencode/src/index.ts" ]; then
    printf 'export { default } from "../../harness-plugins/opencode/src/index"\n' \
        > "$WS/.opencode/plugins/contexture.ts"
    say "product plugin linked"
fi
for slug in publish-the-archive; do
    grep -q "$slug" "$WS/.opencode/plugins/sandbox-guard.ts" \
        || die "the guard does not name the real task $slug"
done
say "real-task wall installed"

mkdir -p "$HOME/.cache/opencode"
[ -f "$HOME/.cache/opencode/models.json" ] || cp /opt/sandbox/models.json "$HOME/.cache/opencode/models.json"

git config user.name "sandbox"
git config user.email "sandbox@example.invalid"
git add -A
git commit --quiet -m "sandbox: the copy's overlay and line endings" || true

date -u +%Y-%m-%dT%H:%M:%SZ > "$MARKER"
say "built"
exec "$@"
