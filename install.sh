#!/bin/sh
# contexture machine installer (POSIX /bin/sh): places the native ctx for this platform on the
# PATH from the release's bare binary assets, its checksum checked, then hands the old workspace
# flags to ctx init; it never writes a workspace its caller did not ask it to initialize.
set -u
LC_ALL=C
export LC_ALL

REPO_URL=${CTX_INSTALL_REPO_URL:-"https://github.com/ahmetegesel/contexture"}

die() {
  rc=$1
  shift
  printf 'install.sh: %s\n' "$*" >&2
  exit "$rc"
}

usage() {
  cat <<'EOF'
usage: install.sh [options]

The contexture machine installer (POSIX /bin/sh). It places the native ctx
for this platform on the PATH, checked against the release's SHA256SUMS.
Run it once per machine; run ctx init once per workspace.

options:
  --bin-dir=<path>       Install ctx here (default: $HOME/.local/bin)
  --from=<folder>        Install offline from a local assets folder holding
                         contexture-<triple> (contexture-<triple>.exe on
                         Windows) and SHA256SUMS
  --tag=<tag>            Download the assets of this Release tag instead of
                         releases/latest: vX.Y.Z for the unix Release, or
                         vX.Y.Z-windows (or -windows.N) for the paired Windows
                         Release, whose bare .exe asset and SHA256SUMS this
                         reads. Refused together with --from
  --non-interactive      Forwarded to ctx init: never prompt
  --extensions=<list>    Forwarded to ctx init: catalog extension names, or none
  --plugins=<list>       The old name for --extensions, forwarded to ctx init
  --dir=<path>           Forwarded to ctx init: target workspace directory (default .)
  --dry-run              Forwarded to ctx init: print the workspace plan and write no
                         workspace file; the machine placement still lands
  --help, -h             Print this usage message and exit

When one of the workspace flags above is present, ctx init runs after placement
with that flag set, so the published one line prompts still end in an initialized
workspace. Without one, only ctx is placed; run ctx init in a workspace after.

shipped platforms: aarch64-apple-darwin, x86_64-apple-darwin,
x86_64-unknown-linux-musl, aarch64-unknown-linux-musl, x86_64-pc-windows-msvc,
aarch64-pc-windows-msvc. A platform no release ships refuses before any write;
a checksum mismatch or a missing asset refuses before any binary is placed.

Set CTX_PLATFORM=<triple> to install a shipped platform's asset when this
shell reports the wrong machine (an x64 Git Bash under emulation on arm64
Windows answers uname -m x86_64); a value outside the six refuses before any
write.
EOF
}

# is_release_tag <tag>: the tags this repository makes, vX.Y.Z for the unix Release and
# vX.Y.Z-windows (or -windows.N for a rebuild) for the paired Windows Release; the three numeric
# parts are digits alone, so no other tag family passes
is_release_tag() {
  irt_rest=${1#v}
  [ "$irt_rest" != "$1" ] || return 1
  case "$irt_rest" in
    *-windows.*)
      irt_num=${irt_rest%-windows.*}
      irt_tail=${irt_rest#"$irt_num"}
      case "$irt_tail" in -windows.*) ;; *) return 1 ;; esac
      irt_n=${irt_tail#-windows.}
      case "$irt_n" in ''|*[!0-9]*) return 1 ;; esac
      ;;
    *-windows)
      irt_num=${irt_rest%-windows}
      ;;
    *)
      irt_num=$irt_rest
      ;;
  esac
  case "$irt_num" in *.*.*) ;; *) return 1 ;; esac
  irt_a=${irt_num%%.*}
  irt_mid=${irt_num#*.}
  irt_b=${irt_mid%%.*}
  irt_c=${irt_mid#*.}
  case "$irt_c" in *.*) return 1 ;; esac
  for irt_part in "$irt_a" "$irt_b" "$irt_c"; do
    case "$irt_part" in ''|*[!0-9]*) return 1 ;; esac
  done
  return 0
}

non_interactive=0
workspace_flag_given=0
extensions_given=0
extensions_flag=""
extensions_value=""
dir_given=0
dir_value=""
dry_run=0
from_given=0
from_value=""
bin_given=0
bin_value=""
tag_given=0
tag_value=""

while [ $# -gt 0 ]; do
  case "$1" in
    --help|-h)
      usage
      exit 0
      ;;
    --non-interactive)
      non_interactive=1
      workspace_flag_given=1
      shift
      ;;
    --dry-run)
      dry_run=1
      workspace_flag_given=1
      shift
      ;;
    --extensions=*)
      extensions_given=1
      workspace_flag_given=1
      extensions_flag="--extensions"
      extensions_value=${1#--extensions=}
      shift
      ;;
    --extensions)
      [ $# -ge 2 ] || die 1 "--extensions requires a value"
      extensions_given=1
      workspace_flag_given=1
      extensions_flag="--extensions"
      extensions_value=$2
      shift 2
      ;;
    --plugins=*)
      extensions_given=1
      workspace_flag_given=1
      extensions_flag="--plugins"
      extensions_value=${1#--plugins=}
      shift
      ;;
    --plugins)
      [ $# -ge 2 ] || die 1 "--plugins requires a value"
      extensions_given=1
      workspace_flag_given=1
      extensions_flag="--plugins"
      extensions_value=$2
      shift 2
      ;;
    --dir=*)
      dir_given=1
      workspace_flag_given=1
      dir_value=${1#--dir=}
      shift
      ;;
    --dir)
      [ $# -ge 2 ] || die 1 "--dir requires a value"
      dir_given=1
      workspace_flag_given=1
      dir_value=$2
      shift 2
      ;;
    --from=*)
      from_given=1
      from_value=${1#--from=}
      shift
      ;;
    --from)
      [ $# -ge 2 ] || die 1 "--from requires a value"
      from_given=1
      from_value=$2
      shift 2
      ;;
    --bin-dir=*)
      bin_given=1
      bin_value=${1#--bin-dir=}
      shift
      ;;
    --bin-dir)
      [ $# -ge 2 ] || die 1 "--bin-dir requires a value"
      bin_given=1
      bin_value=$2
      shift 2
      ;;
    --tag=*)
      tag_given=1
      tag_value=${1#--tag=}
      shift
      ;;
    --tag)
      [ $# -ge 2 ] || die 1 "--tag requires a value"
      tag_given=1
      tag_value=$2
      shift 2
      ;;
    -*)
      die 1 "unknown option: $1 (run with --help for usage)"
      ;;
    *)
      die 1 "unexpected argument: $1 (run with --help for usage)"
      ;;
  esac
done

if [ "$from_given" -eq 1 ]; then
  [ -n "$from_value" ] || die 1 "--from requires a non-empty folder"
  [ -d "$from_value" ] || die 1 "--from must be a local assets folder, not an archive or file: $from_value (it must hold the platform's bare ctx asset and SHA256SUMS)"
fi
if [ "$extensions_given" -eq 1 ]; then
  [ -n "$extensions_value" ] || die 1 "$extensions_flag requires a non-empty value"
fi
if [ "$dir_given" -eq 1 ]; then
  [ -n "$dir_value" ] || die 1 "--dir requires a non-empty path"
fi
if [ "$tag_given" -eq 1 ]; then
  [ -n "$tag_value" ] || die 1 "--tag requires a non-empty tag"
  case "$tag_value" in
    *[!A-Za-z0-9._-]*) die 1 "--tag names no Release tag: $tag_value (an annotated release tag such as v1.2.3 or v1.2.3-windows)" ;;
  esac
  is_release_tag "$tag_value" || die 1 "--tag names no Release tag: $tag_value (the pair is vX.Y.Z and vX.Y.Z-windows, or -windows.N for a rebuild)"
  if [ "$from_given" -eq 1 ]; then
    die 1 "--tag and --from name two sources; pass the flag for the one to read"
  fi
fi
if [ "$tag_given" -eq 1 ]; then
  release_path="releases/download/$tag_value"
else
  release_path="releases/latest/download"
fi

# platform_triple: this machine's target triple from uname -s and uname -m, nothing for a
# platform no release ships; a shell under Rosetta reads x86_64 on Apple silicon, where
# sysctl.proc_translated answers 1 and the native arm64 build runs; Git Bash, MSYS and Cygwin
# name Windows MINGW*, MSYS* and CYGWIN* and run the x86_64 or arm64 build
platform_triple() {
  case "$(uname -s 2>/dev/null)/$(uname -m 2>/dev/null)" in
    Darwin/arm64) printf 'aarch64-apple-darwin\n' ;;
    Darwin/x86_64)
      if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ]; then
        printf 'aarch64-apple-darwin\n'
      else
        printf 'x86_64-apple-darwin\n'
      fi
      ;;
    Linux/x86_64) printf 'x86_64-unknown-linux-musl\n' ;;
    Linux/aarch64|Linux/arm64) printf 'aarch64-unknown-linux-musl\n' ;;
    MINGW*/x86_64|MSYS*/x86_64|CYGWIN*/x86_64) printf 'x86_64-pc-windows-msvc\n' ;;
    MINGW*/aarch64|MINGW*/arm64|MSYS*/aarch64|MSYS*/arm64|CYGWIN*/aarch64|CYGWIN*/arm64) printf 'aarch64-pc-windows-msvc\n' ;;
  esac
}

SHIPPED_TRIPLES="aarch64-apple-darwin, x86_64-apple-darwin, x86_64-unknown-linux-musl, aarch64-unknown-linux-musl, x86_64-pc-windows-msvc, aarch64-pc-windows-msvc"

# CTX_PLATFORM names the release triple to install when the shell cannot report its own machine:
# an x64 Git Bash under emulation on an arm64 Windows runner answers uname -m x86_64 while the
# release handed it the aarch64 asset. The value is checked against the six shipped triples, and
# an unsupported one refuses before any write, naming it; an empty value leaves the uname pick.
triple=""
if [ -n "${CTX_PLATFORM:-}" ]; then
  case "$CTX_PLATFORM" in
    aarch64-apple-darwin|x86_64-apple-darwin|x86_64-unknown-linux-musl|aarch64-unknown-linux-musl|x86_64-pc-windows-msvc|aarch64-pc-windows-msvc)
      triple=$CTX_PLATFORM
      ;;
    *)
      die 1 "CTX_PLATFORM names an unsupported platform: $CTX_PLATFORM (the shipped platforms: $SHIPPED_TRIPLES)"
      ;;
  esac
fi
if [ -z "$triple" ]; then
  triple=$(platform_triple)
fi
if [ -z "$triple" ]; then
  die 1 "no ctx release ships for $(uname -s 2>/dev/null) $(uname -m 2>/dev/null) (the shipped platforms: $SHIPPED_TRIPLES); build ctx from source, or pass --from <folder> with a build for your platform"
fi

placed_exe=""
case "$triple" in
  *-pc-windows-*) placed_exe=".exe" ;;
esac
asset="contexture-$triple$placed_exe"

if ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1; then
  die 2 "neither sha256sum nor shasum is available to check $asset; install one, then retry"
fi

# sha256_of <file>: the file's sha256 in hex, through sha256sum or shasum -a 256
# the binary goes in on stdin, so the tool prints the hash and a dash, never the file's
# path: a path holding a backslash makes the tool escape its whole output line, and the
# leading escape would join the hash and fail a matching download
# a failing tool must fail the function: a pipeline would read rc 0 with an empty hash, and the
# caller's "cannot compute the sha256" text could never stand
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    so_out=$(sha256sum < "$1") || return 1
  else
    so_out=$(shasum -a 256 < "$1") || return 1
  fi
  printf '%s\n' "$so_out" | awk '{ print $1 }'
}

check_sum() {
  cs_file=$1
  cs_sums=$2
  cs_name=$3
  cs_want=$(awk -v n="$cs_name" '$2 == n || $2 == "*" n { print $1; exit }' "$cs_sums")
  [ -n "$cs_want" ] || die 2 "SHA256SUMS names no $cs_name"
  cs_got=$(sha256_of "$cs_file") || die 2 "cannot compute the sha256 of $cs_name"
  [ "$cs_got" = "$cs_want" ] || die 2 "checksum mismatch for $cs_name: SHA256SUMS says $cs_want, the download is $cs_got"
}

# the --from source is read before the bin folder is created: a missing asset, a missing
# SHA256SUMS, a missing checksum tool, or a bad sum refuses before any write, as the
# unsupported platform check above does; the URL path stages into the bin folder it creates
if [ "$from_given" -eq 1 ]; then
  from_dir=$(CDPATH= cd -- "$from_value" 2>/dev/null && pwd) || die 2 "cannot enter the --from folder: $from_value"
  sums_file="$from_dir/SHA256SUMS"
  [ -f "$sums_file" ] || die 2 "the local assets folder has no SHA256SUMS: $from_dir"
  src_asset="$from_dir/$asset"
  [ -f "$src_asset" ] || die 2 "the local assets folder has no $asset for $triple: $from_dir (it must hold the platform's bare ctx asset and SHA256SUMS)"
  check_sum "$src_asset" "$sums_file" "$asset"
fi

if [ "$bin_given" -eq 1 ]; then
  [ -n "$bin_value" ] || die 1 "--bin-dir requires a non-empty path"
  bin_dir=$bin_value
else
  [ -n "${HOME:-}" ] || die 2 "HOME is not set; pass --bin-dir <folder>"
  bin_dir=$HOME/.local/bin
fi
case "$bin_dir" in
  "~/"*)
    [ -n "${HOME:-}" ] || die 2 "HOME is not set; pass --bin-dir with an absolute path"
    bin_dir=$HOME/${bin_dir#~/}
    ;;
esac
[ -n "$bin_dir" ] || die 1 "--bin-dir requires a non-empty path"

mkdir -p "$bin_dir" || die 2 "cannot create the bin folder $bin_dir (check its permissions, then retry)"
bin_dir=$(CDPATH= cd -- "$bin_dir" 2>/dev/null && pwd) || die 2 "cannot enter the bin folder: $bin_dir"
[ -w "$bin_dir" ] || die 2 "the bin folder is not writable: $bin_dir"

dl_tool=""
detect_downloader() {
  if [ -n "$dl_tool" ]; then
    return 0
  fi
  if command -v curl >/dev/null 2>&1; then
    dl_tool="curl"
  elif command -v wget >/dev/null 2>&1; then
    dl_tool="wget"
  else
    die 2 "neither curl nor wget is available; install one or pass --from <folder>"
  fi
}

download_file() {
  df_url=$1
  df_out=$2
  detect_downloader
  if [ "$dl_tool" = "curl" ]; then
    curl -fsSL -o "$df_out" "$df_url"
  else
    wget -q -O "$df_out" "$df_url"
  fi
}

dest="$bin_dir/ctx$placed_exe"
tmp_asset=""
tmp_sum=""

cleanup() {
  if [ -n "$tmp_asset" ] && [ -f "$tmp_asset" ]; then
    rm -f "$tmp_asset" 2>/dev/null || :
  fi
  if [ -n "$tmp_sum" ] && [ -f "$tmp_sum" ]; then
    rm -f "$tmp_sum" 2>/dev/null || :
  fi
}

trap cleanup EXIT
trap 'cleanup; exit 129' HUP
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

# The staged binary sits beside its destination, so the final mv is one rename on the same
# filesystem and a reader never meets a half written ctx.
tmp_asset="$bin_dir/.ctx.install.$$"
if [ "$from_given" -eq 1 ]; then
  cp "$src_asset" "$tmp_asset" || die 2 "cannot stage $asset in $bin_dir (check its permissions and free space, then retry)"
else
  asset_url="$REPO_URL/$release_path/$asset"
  sums_url="$REPO_URL/$release_path/SHA256SUMS"
  tmp_sum="$bin_dir/.ctx.SHA256SUMS.$$"
  if [ "$placed_exe" = ".exe" ]; then
    download_file "$asset_url" "$tmp_asset" || die 2 "failed to download $asset for $triple from $asset_url; the Windows assets ship in a vX.Y.Z-windows Release paired with the base release, so pass --tag vX.Y.Z-windows, or --from <folder> with a local asset (the release has no such asset or the network failed)"
  else
    download_file "$asset_url" "$tmp_asset" || die 2 "failed to download $asset for $triple from $asset_url; the release has no such asset or the network failed, so pass --from <folder> with a local asset"
  fi
  download_file "$sums_url" "$tmp_sum" || die 2 "failed to download SHA256SUMS from $sums_url"
  check_sum "$tmp_asset" "$tmp_sum" "$asset"
  rm -f "$tmp_sum" 2>/dev/null || :
  tmp_sum=""
fi

chmod 0755 "$tmp_asset" || die 2 "cannot make the staged ctx executable in $bin_dir"
mv -f "$tmp_asset" "$dest" || die 2 "cannot place ctx at $dest (check the bin folder's permissions, then retry)"
tmp_asset=""

printf 'Installed ctx for %s at %s\n' "$triple" "$dest"
case ":${PATH:-}:" in
  *":$bin_dir:"*) printf 'ctx is on your PATH.\n' ;;
  *) printf 'Add %s to your PATH, then open a new terminal:\n  export PATH="%s:$PATH"\n' "$bin_dir" "$bin_dir" ;;
esac

if [ "$workspace_flag_given" -eq 1 ]; then
  set -- init
  if [ "$non_interactive" -eq 1 ]; then
    set -- "$@" --non-interactive
  fi
  if [ "$extensions_given" -eq 1 ]; then
    set -- "$@" "$extensions_flag=$extensions_value"
  fi
  if [ "$dir_given" -eq 1 ]; then
    set -- "$@" "--dir=$dir_value"
  fi
  if [ "$dry_run" -eq 1 ]; then
    set -- "$@" --dry-run
  fi
  printf 'Setting up the workspace with ctx init...\n'
  if "$dest" "$@"; then
    :
  else
    init_rc=$?
    printf 'install.sh: ctx was installed at %s, but ctx init exited %s; the machine install stands.\n' "$dest" "$init_rc" >&2
    exit "$init_rc"
  fi
else
  printf 'Next: run ctx init in a workspace to set it up.\n'
fi
