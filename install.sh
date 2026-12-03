#!/bin/sh
# contexture fresh-workspace installer (POSIX /bin/sh, git-agnostic)
set -u
LC_ALL=C
export LC_ALL

REPO_URL=${CTX_INSTALL_REPO_URL:-"https://github.com/ahmetegesel/contexture"}
API_URL=${CTX_INSTALL_API_URL:-"https://api.github.com/repos/ahmetegesel/contexture"}

die() {
  rc=$1
  shift
  printf 'install.sh: %s\n' "$*" >&2
  exit "$rc"
}

usage() {
  cat <<'EOF'
usage: install.sh [options]

Fresh-workspace installer for contexture (git-agnostic, POSIX /bin/sh).
Handles fresh installs only; existing workspaces see docs/adoption.md#updating.
From v0.86.0 on it downloads the release's archive for this platform (macOS
arm64 or x86_64, Linux x86_64 or arm64) and checks it against the release's
SHA256SUMS; from v0.87.0 Windows x86_64 and arm64 under Git Bash, MSYS or
Cygwin are included; a v0.89.0 or later tag with no archive for this platform
installs from its source tarball. A pre-v0.89.0 tag uses that release's own
install.sh from its source tarball, never this one.

options:
  --non-interactive       Do not open /dev/tty; install core plus --extensions only
  --extensions=<list>     Comma-separated catalog extension names, or 'none'
  --plugins=<list>        The old name for --extensions, still accepted
  --tag=<vX.Y.Z>          Pin an exact native release tag (v0.86.0 or later; mutually exclusive with --from)
  --from=<path>           Install offline from a local directory or .tar.gz/.tar archive
                          (a directory must hold the ctx entry for this host,
                          ctx.exe on Windows, and the extensions/ catalog; a
                          pre-v0.89.0 tree uses that release's own installer)
  --dir=<path>            Target workspace directory (default: .)
  --dry-run               Print the resolved installation plan without writing files
  --help, -h              Print this usage message and exit

A failed install removes what it placed or leaves a stage note the next run
settles, so a rerun with a good source installs.
EOF
}

non_interactive=0
extensions_given=0
extensions_raw=""
extensions_flag="--extensions"
selected_extensions=""
tag_given=0
tag_arg=""
from_given=0
from_arg=""
target_arg="."
dry_run=0

while [ $# -gt 0 ]; do
  case "$1" in
    --help|-h)
      usage
      exit 0
      ;;
    --non-interactive)
      non_interactive=1
      shift
      ;;
    --dry-run)
      dry_run=1
      shift
      ;;
    --extensions=*)
      extensions_given=1
      extensions_flag="--extensions"
      extensions_raw=${1#--extensions=}
      shift
      ;;
    --extensions)
      [ $# -ge 2 ] || die 1 "--extensions requires a value"
      extensions_given=1
      extensions_flag="--extensions"
      extensions_raw=$2
      shift 2
      ;;
    --plugins=*)
      extensions_given=1
      extensions_flag="--plugins"
      extensions_raw=${1#--plugins=}
      shift
      ;;
    --plugins)
      [ $# -ge 2 ] || die 1 "--plugins requires a value"
      extensions_given=1
      extensions_flag="--plugins"
      extensions_raw=$2
      shift 2
      ;;
    --tag=*)
      tag_given=1
      tag_arg=${1#--tag=}
      shift
      ;;
    --tag)
      [ $# -ge 2 ] || die 1 "--tag requires a value"
      tag_given=1
      tag_arg=$2
      shift 2
      ;;
    --from=*)
      from_given=1
      from_arg=${1#--from=}
      shift
      ;;
    --from)
      [ $# -ge 2 ] || die 1 "--from requires a value"
      from_given=1
      from_arg=$2
      shift 2
      ;;
    --dir=*)
      target_arg=${1#--dir=}
      shift
      ;;
    --dir)
      [ $# -ge 2 ] || die 1 "--dir requires a value"
      target_arg=$2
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

validate_tag() {
  vt_val=$1
  case "$vt_val" in
    ""|-*|*/*|*..*|*[!A-Za-z0-9._+-]*)
      die 1 "invalid --tag '$vt_val'"
      ;;
  esac
}

parse_extensions_arg() {
  pa_raw=$1
  pa_flag=$2
  [ -n "$pa_raw" ] || die 1 "$pa_flag requires a non-empty value"
  if [ "$pa_raw" = "none" ]; then
    selected_extensions=""
    return 0
  fi
  if [ "$pa_raw" = "all" ]; then
    die 1 "$pa_flag=all is not supported (git has no default and a driver extension changes the storage driver; list extensions explicitly)"
  fi
  pa_rest=$pa_raw
  pa_out=""
  while :; do
    case "$pa_rest" in
      *,*)
        pa_tok=${pa_rest%%,*}
        pa_rest=${pa_rest#*,}
        pa_more=1
        ;;
      *)
        pa_tok=$pa_rest
        pa_rest=""
        pa_more=0
        ;;
    esac
    case "$pa_tok" in
      ""|.*|*[!A-Za-z0-9._-]*)
        die 1 "invalid extension name '$pa_tok' in $pa_flag"
        ;;
    esac
    if [ "$pa_tok" = "none" ] || [ "$pa_tok" = "all" ]; then
      die 1 "invalid extension name '$pa_tok' in $pa_flag"
    fi
    case " $pa_out " in
      *" $pa_tok "*) die 1 "duplicate extension '$pa_tok' in $pa_flag" ;;
    esac
    pa_out="${pa_out:+$pa_out }$pa_tok"
    [ "$pa_more" -eq 1 ] || break
  done
  selected_extensions=$pa_out
}

if [ "$tag_given" -eq 1 ] && [ "$from_given" -eq 1 ]; then
  die 1 "--tag and --from are mutually exclusive"
fi

if [ "$tag_given" -eq 1 ]; then
  [ -n "$tag_arg" ] || die 1 "--tag requires a non-empty value"
  validate_tag "$tag_arg"
fi

if [ "$from_given" -eq 1 ]; then
  [ -n "$from_arg" ] || die 1 "--from requires a non-empty path"
fi

if [ "$extensions_given" -eq 1 ]; then
  parse_extensions_arg "$extensions_raw" "$extensions_flag"
fi

[ -n "$target_arg" ] || die 1 "--dir requires a non-empty path"
[ -d "$target_arg" ] || die 1 "target directory does not exist: $target_arg"
target_dir=$(CDPATH= cd -- "$target_arg" 2>/dev/null && pwd) || die 2 "cannot enter target directory: $target_arg"
[ -w "$target_dir" ] || die 2 "target directory is not writable: $target_dir"

# Windows archives place ctx.exe at every placed path; Git Bash, MSYS and Cygwin are its hosts
windows_host=0
case "$(uname -s 2>/dev/null)" in
  MINGW*|MSYS*|CYGWIN*) windows_host=1 ;;
esac
ctx_rel=".contexture/ctx"
placed_exe=""
if [ "$windows_host" -eq 1 ]; then
  ctx_rel=".contexture/ctx.exe"
  placed_exe=".exe"
fi

# Fresh-workspace guard: either placed name means an installed copy on whatever host this is, so a
# shell era .contexture/ctx is refused on a ctx.exe host and a stray .contexture/ctx.exe is refused
# everywhere else.
for guard_rel in .contexture/ctx .contexture/ctx.exe; do
  if [ -e "$target_dir/$guard_rel" ] || [ -L "$target_dir/$guard_rel" ]; then
    printf 'install.sh: contexture is already installed in %s (%s exists).\n' "$target_dir" "$guard_rel" >&2
    printf 'install.sh: this installer handles fresh installs only; to update an existing workspace, see docs/adoption.md#updating (%s/blob/main/docs/adoption.md#updating).\n' "$REPO_URL" >&2
    exit 1
  fi
done

if [ -d "$target_dir/AGENTS.md" ]; then
  die 1 "AGENTS.md is a directory in $target_dir; cannot install"
fi

# Determine AGENTS.md disposition before any writes
agents_disp="install"
if [ -L "$target_dir/AGENTS.md" ]; then
  agents_disp="preserve"
elif [ -e "$target_dir/AGENTS.md" ]; then
  [ -f "$target_dir/AGENTS.md" ] || die 1 "AGENTS.md exists in $target_dir and is not a regular file"
  first_line=""
  IFS= read -r first_line < "$target_dir/AGENTS.md" || :
  case "$first_line" in
    "# contexture v"*) agents_disp="replace" ;;
    *) agents_disp="preserve" ;;
  esac
fi

# Resolve --from path to absolute before directory changes
from_kind=""
from_path=""
if [ -n "$from_arg" ]; then
  if [ -d "$from_arg" ]; then
    from_kind="dir"
    from_path=$(CDPATH= cd -- "$from_arg" 2>/dev/null && pwd) || die 2 "cannot enter --from directory: $from_arg"
    if [ ! -f "$from_path/base/$ctx_rel" ]; then
      case "$ctx_rel" in
        *.exe) other_rel=".contexture/ctx" ;;
        *) other_rel=".contexture/ctx.exe" ;;
      esac
      if [ -f "$from_path/base/$other_rel" ]; then
        die 2 "source directory holds base/$other_rel, not base/$ctx_rel for this host: $from_path"
      fi
      die 2 "source directory lacks base/$ctx_rel for this host: $from_path"
    fi
    if [ ! -d "$from_path/extensions" ]; then
      if [ -d "$from_path/plugins" ]; then
        die 2 "source directory predates the extension rename (v0.89.0): $from_path; install it with that release's own install.sh, then update to v0.89.0 or later"
      fi
      die 2 "source directory lacks extensions/: $from_path"
    fi
  elif [ -f "$from_arg" ]; then
    from_kind="archive"
    [ -r "$from_arg" ] || die 2 "archive is not readable: $from_arg"
    from_pdir=$(CDPATH= cd -- "$(dirname -- "$from_arg")" 2>/dev/null && pwd) || die 2 "cannot resolve archive directory: $from_arg"
    from_path="$from_pdir/$(basename -- "$from_arg")"
  else
    die 1 "--from path not found: $from_arg"
  fi
fi

# Dry-run extension manifest check when --from is a local directory
if [ "$dry_run" -eq 1 ] && [ "$from_kind" = "dir" ] && [ -n "$selected_extensions" ]; then
  for p in $selected_extensions; do
    [ -f "$from_path/extensions/$p/manifest" ] || die 1 "unknown catalog extension '$p' (not found in $from_path/extensions/$p/manifest)"
  done
fi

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
    die 2 "neither curl nor wget is available; install one or pass --from <path>"
  fi
}

fetch_url() {
  fu_url=$1
  detect_downloader
  if [ "$dl_tool" = "curl" ]; then
    curl -fsSL "$fu_url"
  else
    wget -q -O - "$fu_url"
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

pick_highest_semver() {
  awk '/^v[0-9]+\.[0-9]+\.[0-9]+$/ { print substr($0, 2) }' \
    | sort -t. -k1,1n -k2,2n -k3,3n \
    | awk '{ last = $0 } END { if (last != "") print "v" last }'
}

resolve_latest_tag() {
  detect_downloader
  rlt_tag=""

  # Tier 1: releases/latest redirect
  rlt_eff=""
  if [ "$dl_tool" = "curl" ]; then
    rlt_eff=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$REPO_URL/releases/latest" 2>/dev/null) || rlt_eff=""
  else
    rlt_eff=$(wget --spider -S "$REPO_URL/releases/latest" 2>&1 | awk '/^[ \t]*[Ll]ocation:[ \t]*/ { loc = $2 } END { sub(/\r$/, "", loc); print loc }') || rlt_eff=""
  fi
  case "$rlt_eff" in
    */releases/tag/v[0-9]*.[0-9]*.[0-9]*)
      rlt_cand=${rlt_eff##*/}
      rlt_tag=$(printf '%s\n' "$rlt_cand" | awk '/^v[0-9]+\.[0-9]+\.[0-9]+$/ { print; exit }')
      ;;
  esac
  if [ -n "$rlt_tag" ]; then
    printf '%s\n' "$rlt_tag"
    return 0
  fi

  # Tier 2: GitHub Tags API
  rlt_json=$(fetch_url "$API_URL/tags?per_page=100" 2>/dev/null) || rlt_json=""
  if [ -n "$rlt_json" ]; then
    rlt_tag=$(printf '%s\n' "$rlt_json" | awk '
      {
        s = $0
        while (match(s, /"name"[ \t]*:[ \t]*"v[0-9]+\.[0-9]+\.[0-9]+"/)) {
          m = substr(s, RSTART, RLENGTH)
          sub(/^"name"[ \t]*:[ \t]*"/, "", m)
          sub(/"$/, "", m)
          print m
          s = substr(s, RSTART + RLENGTH)
        }
      }
    ' | pick_highest_semver)
  fi
  if [ -n "$rlt_tag" ]; then
    printf '%s\n' "$rlt_tag"
    return 0
  fi

  # Tier 3: GitHub /tags HTML page
  rlt_html=$(fetch_url "$REPO_URL/tags" 2>/dev/null) || rlt_html=""
  if [ -n "$rlt_html" ]; then
    rlt_tag=$(printf '%s\n' "$rlt_html" | awk '
      {
        s = $0
        while (match(s, /\/releases\/tag\/v[0-9]+\.[0-9]+\.[0-9]+/)) {
          m = substr(s, RSTART + 14, RLENGTH - 14)
          print m
          s = substr(s, RSTART + RLENGTH)
        }
      }
    ' | pick_highest_semver)
  fi
  if [ -n "$rlt_tag" ]; then
    printf '%s\n' "$rlt_tag"
    return 0
  fi

  die 2 "failed to resolve latest release tag; pass --tag vX.Y.Z or --from <path>"
}

read_version_from_file() {
  rv_file=$1
  [ -f "$rv_file" ] || { printf 'unknown\n'; return 0; }
  rv_line=""
  IFS= read -r rv_line < "$rv_file" || :
  case "$rv_line" in
    "# contexture v"*)
      rv_rest=${rv_line#"# contexture "}
      printf '%s\n' "${rv_rest%%:*}"
      ;;
    *)
      printf 'unknown\n'
      ;;
  esac
}

# the platforms a release ships the native ctx for, each one archive named after its target triple
SHIPPED_TRIPLES="aarch64-apple-darwin, x86_64-apple-darwin, x86_64-unknown-linux-musl, aarch64-unknown-linux-musl, x86_64-pc-windows-msvc, aarch64-pc-windows-msvc"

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

# tag_has_assets <tag>: rc 0 for v0.86.0 and later, whose release carries the platform
# archives; an older tag, or one not shaped vMAJOR.MINOR..., ships its source tarball alone
tag_has_assets() {
  printf '%s\n' "$1" | awk -F. '
    { m = $1; sub(/^v/, "", m) }
    m ~ /^[0-9]+$/ && $2 ~ /^[0-9]+/ && (m + 0 > 0 || $2 + 0 >= 86) { found = 1 }
    END { exit(found ? 0 : 1) }
  '
}

# sha256_of <file>: the file's sha256 in hex, through sha256sum or shasum -a 256
# the archive goes in on stdin, so the tool prints the hash and a dash, never the file's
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

resolved_tag=""
source_desc=""
asset=""
if [ -n "$from_path" ]; then
  if [ "$from_kind" = "dir" ]; then
    resolved_tag=$(read_version_from_file "$from_path/base/AGENTS.md")
    source_desc="local directory $from_path ($resolved_tag)"
  else
    resolved_tag="archive"
    source_desc="local archive $from_path"
  fi
else
  if [ -n "$tag_arg" ]; then
    resolved_tag=$tag_arg
    source_desc="release tag $resolved_tag"
  else
    resolved_tag=$(resolve_latest_tag)
    source_desc="latest release tag $resolved_tag"
  fi
  if tag_has_assets "$resolved_tag"; then
    triple=$(platform_triple)
    if [ -z "$triple" ]; then
      die 1 "no release ships contexture for $(uname -s 2>/dev/null) $(uname -m 2>/dev/null) (from v0.86.0 on, the shipped platforms: $SHIPPED_TRIPLES); v0.85.0, the last shell release, runs on any POSIX shell: pass --tag=v0.85.0"
    fi
    asset="contexture-$triple.tar.gz"
    asset_url="$REPO_URL/releases/download/$resolved_tag/$asset"
    source_desc="$source_desc ($asset_url, checked against its SHA256SUMS)"
  else
    source_desc="$source_desc ($REPO_URL/archive/refs/tags/${resolved_tag}.tar.gz)"
  fi
fi

if [ "$dry_run" -eq 1 ]; then
  printf 'dry-run: fresh install plan\n'
  printf '  target: %s\n' "$target_dir"
  printf '  source: %s\n' "$source_desc"
  printf '  drawer: %s/.contexture/ (base payload + catalog at .contexture/catalog/)\n' "$target_dir"
  case "$agents_disp" in
    install) printf '  AGENTS.md: create %s/AGENTS.md\n' "$target_dir" ;;
    replace) printf '  AGENTS.md: replace existing contexture loader at %s/AGENTS.md\n' "$target_dir" ;;
    preserve) printf '  AGENTS.md: preserve existing %s/AGENTS.md; stage loader at .contexture/tmp/AGENTS.loader.md\n' "$target_dir" ;;
  esac
  printf '  compose: run %s compose -> %s/AGENTS.generated.md\n' "$ctx_rel" "$target_dir"
  if [ "$extensions_given" -eq 1 ]; then
    if [ -n "$selected_extensions" ]; then
      printf '  extensions: %s\n' "$selected_extensions"
    else
      printf '  extensions: none (core only)\n'
    fi
  elif [ "$non_interactive" -eq 1 ]; then
    printf '  extensions: none (core only; --non-interactive)\n'
  else
    printf '  extensions: interactive prompt via ctx extension catalog (or core only if non-TTY)\n'
  fi
  exit 0
fi

if [ -n "$asset" ] && ! command -v sha256sum >/dev/null 2>&1 && ! command -v shasum >/dev/null 2>&1; then
  die 2 "neither sha256sum nor shasum is available to check $asset; install one, or download it and its SHA256SUMS, check the sum, and pass --from <archive>"
fi

tty_open=0
if [ "$non_interactive" -eq 0 ] && [ "$extensions_given" -eq 0 ]; then
  isp_tty=${CTX_INSTALL_TTY:-/dev/tty}
  if ( : < "$isp_tty" ) 2>/dev/null; then
    tty_open=1
    exec 3<"$isp_tty"
    printf 'This will install contexture in %s (%s).\n' "$target_dir" "$source_desc"
    case "$agents_disp" in
      install)
        printf 'Adds: AGENTS.md (loader), AGENTS.generated.md (composed laws), and .contexture/ (runtime, builtins, extension catalog).\n'
        ;;
      replace)
        printf 'Updates: AGENTS.md (existing loader), AGENTS.generated.md (composed laws), and adds .contexture/ (runtime, builtins, extension catalog).\n'
        ;;
      preserve)
        printf 'Preserves existing AGENTS.md untouched (stages loader at .contexture/tmp/AGENTS.loader.md); adds .contexture/ and AGENTS.generated.md.\n'
        ;;
    esac
    printf 'No other project files are modified; optional extensions come next only if you select them.\n'
    while :; do
      printf 'Proceed? [Y/n]: '
      if ! IFS= read -r proceed_ans <&3; then
        exec 3<&-
        tty_open=0
        printf 'Installation cancelled.\n'
        exit 0
      fi
      proceed_ans=$(printf '%s' "$proceed_ans" | awk '{ gsub(/^[ \t]+|[ \t]+$/, ""); print }')
      case "$proceed_ans" in
        ""|y|Y|yes|YES|Yes)
          break
          ;;
        n|N|no|NO|No)
          exec 3<&-
          tty_open=0
          printf 'Installation cancelled.\n'
          exit 0
          ;;
        *)
          printf 'Please enter y or n.\n'
          ;;
      esac
    done
  fi
fi

# Track what this run creates so a failed install leaves the target installable: placed entries
# and root files go back out through the stage, and a pre-existing .contexture entry is copied to
# the stage before a merge or a replacement, then put back on failure. Every move out lands in
# the stage, so the drawer keeps exactly the entries it had and the next run starts clean.
had_dot_ctx=0
if [ -e "$target_dir/.contexture" ] || [ -L "$target_dir/.contexture" ]; then
  had_dot_ctx=1
fi
had_tmp=0
if [ -e "$target_dir/.contexture/tmp" ] || [ -L "$target_dir/.contexture/tmp" ]; then
  had_tmp=1
fi
pre_dotctx_names=""
if [ -d "$target_dir/.contexture" ]; then
  for pn in "$target_dir/.contexture"/*; do
    [ -e "$pn" ] || [ -L "$pn" ] || continue
    pre_dotctx_names="${pre_dotctx_names}${pn##*/}
"
  done
fi
stage_dir=""
installed_committed=0
cleanup_ran=0
saved_names=""
created_root_names=""

entry_preexisted() {
  case "
$pre_dotctx_names" in
    *"
$1
"*) return 0 ;;
  esac
  return 1
}

# The two placement lines the durable write census lists for the installer: a new entry moves in,
# and a saved one is merged over in place. Both are reused by the rollback, so the census reads
# the same two lines it already allows.
place_entry() {
    mv "$entry" "$target_dir/.contexture/$ename" || die 2 "cannot place the $ename entry in the workspace (check the workspace folder's permissions, then retry)"
}

merge_tree() {
    (umask 022 && cp -Rp "$entry/." "$target_dir/.contexture/$ename/") || die 2 "cannot place the $ename entry in the workspace (check the workspace folder's permissions, then retry)"
}

cleanup() {
  if [ "$cleanup_ran" -eq 1 ]; then
    return 0
  fi
  cleanup_ran=1
  if [ "${tty_open:-0}" -eq 1 ]; then
    exec 3<&- 2>/dev/null || :
    tty_open=0
  fi
  if [ "$installed_committed" -eq 0 ] && [ -n "$stage_dir" ] && [ -d "$stage_dir" ]; then
    # Every top-level entry this run created leaves the drawer for the stage; tmp stays until the
    # stage is gone, since the stage lives inside it.
    mkdir -p "$stage_dir/failed" 2>/dev/null || :
    if [ -d "$target_dir/.contexture" ]; then
      for cx in "$target_dir/.contexture"/*; do
        [ -e "$cx" ] || [ -L "$cx" ] || continue
        cxn=${cx##*/}
        [ "$cxn" = "tmp" ] && continue
        if [ "$had_dot_ctx" -eq 1 ] && entry_preexisted "$cxn"; then
          continue
        fi
        mv "$cx" "$stage_dir/failed/$cxn" 2>/dev/null || :
      done
    fi
    if [ -n "$saved_names" ]; then
      while IFS= read -r sn; do
        [ -n "$sn" ] || continue
        if [ -e "$target_dir/.contexture/$sn" ] || [ -L "$target_dir/.contexture/$sn" ]; then
          mv "$target_dir/.contexture/$sn" "$stage_dir/failed/$sn" 2>/dev/null || :
        fi
        entry="$stage_dir/keep/$sn"
        ename=$sn
        place_entry
      done <<EOF
$saved_names
EOF
    fi
    if [ -n "$created_root_names" ]; then
      while IFS= read -r cr; do
        [ -n "$cr" ] || continue
        [ -e "$target_dir/$cr" ] || [ -L "$target_dir/$cr" ] || continue
        mkdir -p "$stage_dir/failed/$(dirname -- "$cr")" 2>/dev/null || :
        mv "$target_dir/$cr" "$stage_dir/failed/$cr" 2>/dev/null || :
      done <<EOF
$created_root_names
EOF
    fi
  fi
  if [ -n "$stage_dir" ] && [ -d "$stage_dir" ]; then
    rm -rf "$stage_dir" 2>/dev/null || :
  fi
  if [ "$installed_committed" -eq 0 ]; then
    if [ "$had_tmp" -eq 0 ] && [ -d "$target_dir/.contexture/tmp" ]; then
      rm -rf "$target_dir/.contexture/tmp" 2>/dev/null || :
    fi
    if [ "$had_dot_ctx" -eq 0 ] && [ -d "$target_dir/.contexture" ]; then
      rmdir "$target_dir/.contexture" 2>/dev/null || :
    fi
  fi
}

trap cleanup EXIT
trap 'cleanup; exit 129' HUP
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

mkdir -p "$target_dir/.contexture/tmp" || die 2 "cannot create the installer's scratch folder under $target_dir (check its permissions, then retry)"

if command -v mktemp >/dev/null 2>&1; then
  stage_dir=$(mktemp -d "$target_dir/.contexture/tmp/install.$$.XXXXXX" 2>/dev/null) || stage_dir=""
fi
if [ -z "$stage_dir" ]; then
  si=0
  while [ "$si" -lt 100 ]; do
    scand="$target_dir/.contexture/tmp/install.$$.$si"
    if mkdir "$scand" 2>/dev/null; then
      stage_dir=$scand
      break
    fi
    si=$((si + 1))
  done
fi
[ -n "$stage_dir" ] || die 2 "cannot create the install staging folder under $target_dir (check permissions and free space, then retry)"

src_root=""
if [ "$from_kind" = "dir" ]; then
  src_root=$from_path
else
  archive=""
  if [ "$from_kind" = "archive" ]; then
    archive=$from_path
  elif [ -n "$asset" ]; then
    archive="$stage_dir/$asset"
    sums_url="$REPO_URL/releases/download/$resolved_tag/SHA256SUMS"
    download_file "$asset_url" "$archive" || die 2 "failed to download $asset_url"
    download_file "$sums_url" "$stage_dir/SHA256SUMS" || die 2 "failed to download $sums_url"
    want=$(awk -v n="$asset" '$2 == n || $2 == "*" n { print $1; exit }' "$stage_dir/SHA256SUMS")
    [ -n "$want" ] || die 2 "SHA256SUMS of $resolved_tag names no $asset ($sums_url)"
    got=$(sha256_of "$archive") || die 2 "cannot compute the sha256 of $asset"
    [ "$got" = "$want" ] || die 2 "checksum mismatch for $asset: SHA256SUMS of $resolved_tag says $want, the download is $got"
  else
    archive="$stage_dir/release.tar.gz"
    tarball_url="$REPO_URL/archive/refs/tags/${resolved_tag}.tar.gz"
    download_file "$tarball_url" "$archive" || die 2 "failed to download $tarball_url"
    [ -s "$archive" ] || die 2 "downloaded empty archive from $tarball_url"
  fi
  mkdir -p "$stage_dir/extract" || die 2 "cannot create extract directory"
  if gzip -t "$archive" 2>/dev/null; then
    (umask 022 && gzip -dc "$archive" | tar -xpf - -C "$stage_dir/extract") || die 2 "failed to extract archive: $archive"
  else
    (umask 022 && tar -xpf "$archive" -C "$stage_dir/extract") || die 2 "failed to extract archive: $archive"
  fi
  if [ -f "$stage_dir/extract/base/$ctx_rel" ]; then
    src_root="$stage_dir/extract"
  else
    match_count=0
    for xd in "$stage_dir/extract"/*; do
      [ -d "$xd" ] || continue
      if [ -f "$xd/base/$ctx_rel" ]; then
        src_root=$xd
        match_count=$((match_count + 1))
      fi
    done
    [ "$match_count" -eq 1 ] || die 2 "archive lacks valid contexture payload (base/$ctx_rel)"
  fi
  if [ ! -d "$src_root/extensions" ]; then
    if [ -d "$src_root/plugins" ]; then
      die 2 "source predates the extension rename (v0.89.0): a pre-v0.89.0 tag installs with that tag's own install.sh from its source tarball, or its platform archive, never this one"
    fi
    die 2 "archive lacks extensions/ catalog"
  fi
fi

[ -f "$src_root/base/AGENTS.md" ] || die 2 "source lacks base/AGENTS.md"
installed_version=$(read_version_from_file "$src_root/base/AGENTS.md")

# Stage payload in .contexture/tmp before landing into .contexture/
mkdir -p "$stage_dir/payload/.contexture" || die 2 "cannot create payload stage"
(umask 022 && cp -Rp "$src_root/base/.contexture/." "$stage_dir/payload/.contexture/") || die 2 "cannot stage base payload"
rm -rf "$stage_dir/payload/.contexture/tmp" "$stage_dir/payload/.contexture/laws/AGENTS.generated.md"
(umask 022 && cp -Rp "$src_root/extensions" "$stage_dir/payload/.contexture/catalog") || die 2 "cannot stage extension catalog"
for pdir in "$stage_dir/payload/.contexture/catalog"/*; do
  [ -d "$pdir/tests" ] && rm -rf "$pdir/tests"
done

# Move staged entries atomically into target .contexture/. A name the target already holds keeps
# its content: a dir is copied to the stage and the payload merged over it, a file is moved to the
# stage, so a failure puts the pre-existing entry back.
mkdir -p "$stage_dir/keep" "$stage_dir/failed" || die 2 "cannot create the install stage"

# The engine writes two entries the payload does not carry: the configuration and the installed
# extension tree. A pre-existing one is copied to the stage before the engine runs, so a failed
# extension install puts back the exact bytes it found; a fresh target has neither, so nothing is
# copied and the cost stays on the pre-existing case alone.
save_engine_entry() {
  se_name=$1
  [ -e "$target_dir/.contexture/$se_name" ] || [ -L "$target_dir/.contexture/$se_name" ] || return 0
  if [ -e "$stage_dir/payload/.contexture/$se_name" ]; then
    return 0
  fi
  cp -Rp "$target_dir/.contexture/$se_name" "$stage_dir/keep/$se_name" || die 2 "cannot back up the existing $se_name entry before replacing it (check the workspace folder's permissions, then retry)"
  saved_names="${saved_names}$se_name
"
}
save_engine_entry config
save_engine_entry extensions

for entry in "$stage_dir/payload/.contexture"/*; do
  [ -e "$entry" ] || continue
  ename=${entry##*/}
  if [ -e "$target_dir/.contexture/$ename" ] || [ -L "$target_dir/.contexture/$ename" ]; then
    if [ -d "$target_dir/.contexture/$ename" ] && [ ! -L "$target_dir/.contexture/$ename" ] && [ -d "$entry" ]; then
      cp -Rp "$target_dir/.contexture/$ename" "$stage_dir/keep/$ename" || die 2 "cannot back up the existing $ename entry before replacing it (check the workspace folder's permissions, then retry)"
      saved_names="${saved_names}$ename
"
      merge_tree
      rm -rf "$entry"
    else
      mv "$target_dir/.contexture/$ename" "$stage_dir/keep/$ename" || die 2 "cannot back up the existing $ename entry before replacing it (check the workspace folder's permissions, then retry)"
      saved_names="${saved_names}$ename
"
      place_entry
    fi
  else
    place_entry
  fi
done

# Verify executable mode bits survived transport and placement
[ -x "$target_dir/$ctx_rel" ] || die 2 "executable bit missing on $ctx_rel after install"
[ -x "$target_dir/.contexture/storage/drivers/posix/driver$placed_exe" ] || die 2 "executable bit missing on posix storage driver after install"
[ -x "$target_dir/.contexture/storage/scripts/driver-resolver$placed_exe" ] || die 2 "executable bit missing on driver-resolver after install"

# Place AGENTS.md or stage loader when a non-contexture AGENTS.md already exists. A file this run
# creates is removed on failure; a contexture loader it replaces is derived and stays current.
[ -f "$src_root/base/AGENTS.md" ] || die 2 "source lacks base/AGENTS.md"
case "$agents_disp" in
  install|replace)
    if [ "$agents_disp" = "install" ]; then
      created_root_names="${created_root_names}AGENTS.md
"
    fi
    cp -p "$src_root/base/AGENTS.md" "$target_dir/AGENTS.md" || die 2 "cannot write $target_dir/AGENTS.md"
    ;;
  preserve)
    created_root_names="${created_root_names}.contexture/tmp/AGENTS.loader.md
"
    cp -p "$src_root/base/AGENTS.md" "$target_dir/.contexture/tmp/AGENTS.loader.md" || die 2 "cannot stage the loader file in the installer's scratch folder under $target_dir (check permissions and free space, then retry)"
    ;;
esac

run_ctx() {
  (cd "$target_dir" && ./$ctx_rel "$@" 3<&-)
}

# The composed law layer is written by compose and by every extension install: record it as created
# when the target had none, so a failure takes it back out.
if [ ! -e "$target_dir/AGENTS.generated.md" ] && [ ! -L "$target_dir/AGENTS.generated.md" ]; then
  created_root_names="${created_root_names}AGENTS.generated.md
"
fi

# Compose generated law layer
run_ctx compose || exit $?

# Obtain deterministic catalog list from ctx extension catalog --names
catalog_names=$(run_ctx extension catalog --names) || exit $?

in_catalog() {
  ic_name=$1
  printf '%s\n' "$catalog_names" | awk -v t="$ic_name" '$0 == t { f = 1; exit } END { exit(f ? 0 : 1) }'
}

# Validate explicit --extensions names before installing any extension
if [ "$extensions_given" -eq 1 ] && [ -n "$selected_extensions" ]; then
  for p in $selected_extensions; do
    in_catalog "$p" || die 1 "unknown catalog extension '$p' (run $ctx_rel extension catalog to list available extensions)"
  done
fi

resolve_menu_token() {
  rmt_tok=$1
  case "$rmt_tok" in
    *[!0-9]*|"")
      if in_catalog "$rmt_tok"; then
        printf '%s\n' "$rmt_tok"
        return 0
      fi
      return 1
      ;;
    *)
      rmt_pick=$(printf '%s\n' "$catalog_names" | awk -v idx="$rmt_tok" 'NR == idx { print; exit }')
      if [ -n "$rmt_pick" ]; then
        printf '%s\n' "$rmt_pick"
        return 0
      fi
      return 1
      ;;
  esac
}

interactive_select_extensions() {
  isp_tty=${CTX_INSTALL_TTY:-/dev/tty}
  if [ "$tty_open" -eq 0 ]; then
    if ! ( : < "$isp_tty" ) 2>/dev/null; then
      printf 'install.sh: no interactive terminal; installing core only (pass --non-interactive to silence or --extensions=<list> to install extensions)\n' >&2
      selected_extensions=""
      return 0
    fi
  fi

  if [ -z "$catalog_names" ]; then
    if [ "$tty_open" -eq 1 ]; then
      exec 3<&-
      tty_open=0
    fi
    selected_extensions=""
    return 0
  fi

  printf '\n'
  printf 'Core is ready now: unit memory, subagent lanes, workflow rhythms, key-value store, and command compaction need no install.\n'
  printf 'Optional extensions add project capabilities (docs discipline, TypeScript graph, git rules, test filters, starter rhythms); pick below or press Enter for core only.\n'
  printf '\n'
  run_ctx extension catalog || exit $?
  printf '\n'
  printf '%s\n' "$catalog_names" | awk '{ printf "  %d) %s\n", NR, $0 }'
  printf '\n'

  if [ "$tty_open" -eq 0 ]; then
    exec 3<"$isp_tty"
    tty_open=1
  fi
  while :; do
    printf "Select extensions to install (names or numbers separated by commas/spaces, 'info <name>' for details, or Enter for core only): "
    if ! IFS= read -r isp_line <&3; then
      selected_extensions=""
      break
    fi
    isp_trimmed=$(printf '%s' "$isp_line" | awk '{ gsub(/^[ \t]+|[ \t]+$/, ""); print }')
    if [ -z "$isp_trimmed" ] || [ "$isp_trimmed" = "none" ]; then
      selected_extensions=""
      break
    fi

    # Handle 'info <name-or-number>' or '? <name-or-number>'
    isp_first=${isp_trimmed%%[ 	]*}
    if [ "$isp_first" = "info" ] || [ "$isp_first" = "?" ]; then
      isp_arg=$(printf '%s' "${isp_trimmed#"$isp_first"}" | awk '{ gsub(/^[ \t]+|[ \t]+$/, ""); print }')
      if [ -z "$isp_arg" ]; then
        printf 'Usage: info <extension-name-or-number>\n'
        continue
      fi
      if isp_target=$(resolve_menu_token "$isp_arg"); then
        printf '\n'
        run_ctx extension info "$isp_target" || :
        printf '\n'
      else
        printf "Unknown extension '%s'.\n" "$isp_arg"
      fi
      continue
    fi

    # Parse comma/space-separated selection without pathname glob expansion
    isp_norm=$(printf '%s' "$isp_trimmed" | tr ',' ' ')
    isp_cand=""
    isp_bad=""
    isp_had_f=0
    case $- in *f*) isp_had_f=1 ;; esac
    set -f
    for isp_tok in $isp_norm; do
      if isp_res=$(resolve_menu_token "$isp_tok"); then
        case " $isp_cand " in
          *" $isp_res "*) ;;
          *) isp_cand="${isp_cand:+$isp_cand }$isp_res" ;;
        esac
      else
        isp_bad=$isp_tok
        break
      fi
    done
    [ "$isp_had_f" -eq 1 ] || set +f

    if [ -n "$isp_bad" ]; then
      printf "Unknown extension selection '%s'; enter names or numbers from the list above.\n" "$isp_bad"
      continue
    fi
    if [ -z "$isp_cand" ]; then
      selected_extensions=""
      break
    fi

    isp_disp=$(printf '%s' "$isp_cand" | awk '{ gsub(/ /, ", "); print }')
    printf 'Install %s? [y/N]: ' "$isp_disp"
    if ! IFS= read -r isp_conf <&3; then
      selected_extensions=""
      break
    fi
    isp_conf=$(printf '%s' "$isp_conf" | awk '{ gsub(/^[ \t]+|[ \t]+$/, ""); print }')
    case "$isp_conf" in
      y|Y|yes|YES|Yes)
        selected_extensions=$isp_cand
        break
        ;;
      *)
        printf 'Selection cancelled.\n'
        ;;
    esac
  done
  exec 3<&-
  tty_open=0
}

if [ "$non_interactive" -eq 0 ] && [ "$extensions_given" -eq 0 ]; then
  interactive_select_extensions
fi

# extension_kind <name>: the extension kind its catalog manifest's # kind: line declares, read from
# .contexture/catalog/<name> first and extensions/<name> after, the order ctx extension resolves a
# catalog name in; prints nothing when no manifest is found.
extension_kind() {
  for pk_manifest in "$target_dir/.contexture/catalog/$1/manifest" "$target_dir/extensions/$1/manifest"; do
    [ -f "$pk_manifest" ] || continue
    awk '/^# kind:/ { sub(/^# kind:[ \t]*/, ""); sub(/[ \t]+$/, ""); print; exit }' "$pk_manifest"
    return 0
  done
}

# Driver extensions install first, the rest keeping their selection order: a driver extension's
# install moves the record into its driver, and a fresh workspace's posix record lists no key
# until a feature extension seeds one, so the move needs no answer for the old copy.
driver_extensions=""
other_extensions=""
for p in $selected_extensions; do
  if [ "$(extension_kind "$p")" = driver ]; then
    driver_extensions="${driver_extensions:+$driver_extensions }$p"
  else
    other_extensions="${other_extensions:+$other_extensions }$p"
  fi
done

installed_extensions=""
for p in $driver_extensions $other_extensions; do
  if run_ctx extension install "$p"; then
    installed_extensions="${installed_extensions:+$installed_extensions }$p"
  else
    inst_rc=$?
    if [ -n "$installed_extensions" ]; then
      printf 'install.sh: failed installing extension %s (previously installed: %s)\n' "$p" "$installed_extensions" >&2
    else
      printf 'install.sh: failed installing extension %s\n' "$p" >&2
    fi
    exit "$inst_rc"
  fi
done

# Compose and every selected extension finished: the install stands, so cleanup keeps it.
installed_committed=1

printf '\nContexture %s installed in %s\n' "$installed_version" "$target_dir"
printf '  catalog: .contexture/catalog/\n'
printf '  law layer: AGENTS.generated.md (composed)\n'
if [ -n "$installed_extensions" ]; then
  printf '  extensions installed: %s\n' "$installed_extensions"
  if [ -n "$driver_extensions" ]; then
    active_driver=$(run_ctx store config get driver 2>/dev/null) || active_driver=""
    printf '  storage driver: %s (its extension install moved the record into it)\n' "${active_driver:-unknown}"
  fi
else
  printf '  extensions installed: none (core only; run %s extension catalog to inspect)\n' "$ctx_rel"
fi

if [ "$agents_disp" = "preserve" ]; then
  printf '\nNOTICE: existing AGENTS.md was preserved untouched.\n'
  printf '  Contexture loader was staged at .contexture/tmp/AGENTS.loader.md.\n'
  printf '  Onboarding will migrate your existing rules into AGENTS.workspace.md and swap the loader into AGENTS.md;\n'
  printf '  start a fresh agent session once onboarding closes so the new loader boots on turn 1.\n'
fi

printf '\nNext steps:\n'
printf '  1. Prompt your AI agent to finish workspace setup:\n'
printf '     Guided (new to contexture; plain-English walkthrough, one confirmation, closing orientation):\n'
printf '       "Read .contexture/ONBOARDING.md and onboard this workspace in guided mode."\n'
printf '     Fast (already familiar; crisp plan, single confirmation, brief receipt):\n'
printf '       "Read .contexture/ONBOARDING.md and onboard this workspace in familiar mode."\n'
printf '  2. Once onboarding closes, start a fresh chat so your agent boots from AGENTS.md on turn 1.\n'
printf '  3. Inspect or add optional extensions anytime with: %s extension catalog\n' "$ctx_rel"
exit 0
