# docs-io.sh: the docs module's one door to the corpus (sourced by every verb; never run,
# so it carries no summary line and discovery ignores it). It and its private
# docs-codec.awk are the only files of the module that reach the corpus or compose a doc's
# path: the verbs and their engines receive the paths it hands them.
#
# The corpus is reached through ctx _data, the private doorway a module's own programs use:
# the engine names this module in CTX_MODULE and its folder in CTX_MODULE_DIR, so the
# doorway opens this module's own namespace and every storage gate, the uninstall answer,
# and the storage move cover it unchanged. Reads use one ctx _data scan (or list) decoded by
# the module's own docs-codec.awk into the verb's scratch at docs/<repo>/<slug>.md; writes
# read the repo's docs and their fingerprints through ctx _data get --raw, audit the repo in
# that tree, and commit one conditioned ctx _data batch that puts every doc read, so the
# whole repo lands together or the write retries. No driver parses a doc.
#
# The display rule: every doc path a verb prints is the logical address
# docs/<repo>/<slug>.md, whatever the caller's spelling and whatever the driver. Scratch
# lives in one folder inside the per-verb root the engine exports (CTX_SCRATCH_ROOT), under
# the workspace's .contexture/tmp when the verb runs undispatched (the system temp only when
# the drawer cannot be written), and is removed on exit.

DOCS_VERB=""
DOCS_MODULE=""
DOCS_ROOT=""
DOCS_ROOT_P=""
DOCS_CTX=""
DOCS_SCRATCH=""
DOCS_MOUNT=""
DOCS_KEYS=""
DOCS_ALL=""
DOCS_CD=0
DOCS_PATHS=""
DOCS_ERR=""
DOCS_SINCE_REV=""
DOCS_LOADED=""
DOCS_WTREE=""
DOCS_WKEYS=""
DOCS_WFPS=""
DOCS_PLAN=""
DOCS_WIRE=""
DOCS_READ_FP=""
DOCS_RETRIES=5

# docs_io_init <scripts dir> <verb>: the module's installed name (its folder's, so an
# install under an alias names itself), the workspace root as the verbs resolve it
# (DOCS_WORKSPACE_ROOT, then CTX_ROOT, then the walk up to the .contexture drawer's
# parent), and the ctx runtime the private data doorway runs through (CTX_BIN when the
# engine exported it, else the runtime at the workspace root).
docs_io_init() {
  DOCS_MODULE=${1%/*}
  DOCS_MODULE=${DOCS_MODULE##*/}
  DOCS_VERB="ctx $DOCS_MODULE $2"
  DOCS_DIR=$1
  di_root=""
  di_p=$1
  while [ "$di_p" != "/" ] && [ "${di_p##*/}" != ".contexture" ]; do di_p=${di_p%/*}; done
  [ "${di_p##*/}" = ".contexture" ] && di_root=${di_p%/*}
  [ -n "$di_root" ] || di_root=$(CDPATH= cd -- "$1/../../.." && pwd)
  DOCS_ROOT="${DOCS_WORKSPACE_ROOT:-${CTX_ROOT:-$di_root}}"
  DOCS_ROOT_P=$(CDPATH= cd -- "$DOCS_ROOT" 2>/dev/null && pwd) || DOCS_ROOT_P=""
  DOCS_CTX=""
  if [ -n "${CTX_BIN:-}" ] && [ -x "$CTX_BIN" ]; then
    DOCS_CTX=$CTX_BIN
  elif [ -x "$DOCS_ROOT/.contexture/ctx" ]; then
    DOCS_CTX=$DOCS_ROOT/.contexture/ctx
  fi
  return 0
}

# docs_require: the doorway is available to this program, else rc 2 naming the need. The
# storage capability itself is checked by the first ctx _data call, whose refusal is the
# resolver's own, so a driver without the store contract reads exactly as it does there.
docs_require() {
  if [ -z "$DOCS_CTX" ]; then
    printf '%s: no ctx runtime serves the module (need: ctx at the workspace root) (ERR_DRIVER_NOT_FOUND)\n' "$DOCS_VERB" >&2
    return 2
  fi
  if [ -z "$DOCS_ROOT_P" ]; then
    printf '%s: the workspace root is not a folder (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" >&2
    return 2
  fi
  if [ -z "${CTX_MODULE:-}" ] || [ -z "${CTX_MODULE_DIR:-}" ]; then
    printf '%s: ctx did not start this program for a module (need: CTX_MODULE and CTX_MODULE_DIR) (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" >&2
    return 2
  fi
  return 0
}

# docs_data <operation>...: one call at the private doorway; the caller redirects its
# answers and its stdin. The engine exports the caller tag and folder, so the doorway opens
# this module's own namespace and nothing else.
docs_data() {
  "$DOCS_CTX" _data "$@"
}

# docs_refuse <rc> <err file>: the doorway's or the storage layer's first refusal line as
# the verb's own, its function prefix stripped
docs_refuse() {
  dr_rc=$1
  dr_line=$(head -n 1 "$2" 2>/dev/null)
  if [ -n "$dr_line" ]; then
    case "$dr_line" in
      *": error: "*) dr_line=${dr_line#*: error: } ;;
    esac
    printf '%s: %s\n' "$DOCS_VERB" "$dr_line" >&2
  fi
  return "$dr_rc"
}

docs_io_cleanup() {
  if [ -n "$DOCS_SCRATCH" ]; then
    rm -rf "$DOCS_SCRATCH"
    DOCS_SCRATCH=""
  fi
  return 0
}

# docs_scratch: the verb's scratch folder, made once, removed on exit: one folder of its own
# inside the per-verb root the engine exports at dispatch (CTX_SCRATCH_ROOT), so a SIGKILL
# that skips the removal leaves it to the next dispatch's sweep; the drawer's scratch when
# no root is exported (an undispatched run), the system temp only when the drawer cannot be
# written
docs_scratch() {
  [ -n "$DOCS_SCRATCH" ] && return 0
  ds_base="${TMPDIR:-/tmp}"
  if [ -n "${CTX_SCRATCH_ROOT:-}" ] && mkdir -p "$CTX_SCRATCH_ROOT" 2>/dev/null && [ -d "$CTX_SCRATCH_ROOT" ] && [ -w "$CTX_SCRATCH_ROOT" ]; then
    ds_base=$CTX_SCRATCH_ROOT
  elif [ -d "$DOCS_ROOT/.contexture" ] && mkdir -p "$DOCS_ROOT/.contexture/tmp" 2>/dev/null && [ -w "$DOCS_ROOT/.contexture/tmp" ]; then
    ds_base="$DOCS_ROOT/.contexture/tmp"
  fi
  if ! DOCS_SCRATCH=$(mktemp -d "$ds_base/docs-io.XXXXXX" 2>/dev/null); then
    DOCS_SCRATCH=""
    printf '%s: cannot make its scratch folder (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
    return 2
  fi
  trap 'docs_io_cleanup' EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 143' TERM
  return 0
}

# docs_list_all: DOCS_ALL, every key of this module's namespace in the store's order,
# through one ctx _data list; rc 2 with the doorway's or the storage layer's line
docs_list_all() {
  docs_scratch || return 2
  docs_data list > "$DOCS_SCRATCH/all.json" 2> "$DOCS_SCRATCH/all.err"
  dl_rc=$?
  if [ "$dl_rc" -ne 0 ]; then
    DOCS_ALL=""
    docs_refuse "$dl_rc" "$DOCS_SCRATCH/all.err"
    return "$dl_rc"
  fi
  if ! DOCS_ALL=$(LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=keys < "$DOCS_SCRATCH/all.json" 2> "$DOCS_SCRATCH/codec.err"); then
    cat "$DOCS_SCRATCH/codec.err" >&2
    DOCS_ALL=""
    return 2
  fi
  return 0
}

# docs_repo_list <repo>: that repo's keys, one per line, through one ctx _data list with the
# repo's prefix; rc 2 with the refusal
docs_repo_list() {
  docs_data list "$1/" > "$DOCS_SCRATCH/repo.json" 2> "$DOCS_SCRATCH/repo.err"
  rl_rc=$?
  if [ "$rl_rc" -ne 0 ]; then
    docs_refuse "$rl_rc" "$DOCS_SCRATCH/repo.err"
    return "$rl_rc"
  fi
  LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=keys < "$DOCS_SCRATCH/repo.json"
}

# docs_load: the whole corpus once per verb through one ctx _data scan, decoded by the
# module's own docs-codec.awk into DOCS_MOUNT/docs/<repo>/<slug>.md; DOCS_ALL and DOCS_KEYS
# then hold the keys. A script failure is the module's own (rc 2); a store refusal is the
# storage layer's, under the verb's name
docs_load() {
  [ -n "$DOCS_LOADED" ] && return 0
  docs_scratch || return 2
  DOCS_MOUNT="$DOCS_SCRATCH/corpus"
  rm -rf "$DOCS_MOUNT"
  mkdir -p "$DOCS_MOUNT/docs" || {
    printf '%s: cannot make its corpus scratch (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
    return 2
  }
  docs_data scan > "$DOCS_SCRATCH/scan.json" 2> "$DOCS_SCRATCH/scan.err"
  dl_rc=$?
  if [ "$dl_rc" -ne 0 ]; then
    docs_refuse "$dl_rc" "$DOCS_SCRATCH/scan.err"
    return "$dl_rc"
  fi
  if ! LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=items < "$DOCS_SCRATCH/scan.json" > "$DOCS_SCRATCH/scan.map" 2> "$DOCS_SCRATCH/codec.err"; then
    cat "$DOCS_SCRATCH/codec.err" >&2
    printf '%s: cannot read the corpus answer (ERR_STORAGE_READ)\n' "$DOCS_VERB" >&2
    return 2
  fi
  dl_tab=$(printf '\t')
  while IFS="$dl_tab" read -r dl_k dl_b; do
    [ -n "$dl_k" ] || continue
    mkdir -p "$DOCS_MOUNT/docs/${dl_k%/*}" || {
      printf '%s: cannot stage the corpus (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
      return 2
    }
  done < "$DOCS_SCRATCH/scan.map"
  if ! LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=decode -v mount="$DOCS_MOUNT" < "$DOCS_SCRATCH/scan.map" 2> "$DOCS_SCRATCH/codec.err"; then
    cat "$DOCS_SCRATCH/codec.err" >&2
    printf '%s: cannot stage the corpus (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
    return 2
  fi
  DOCS_ALL=$(cut -f1 "$DOCS_SCRATCH/scan.map")
  DOCS_KEYS=$DOCS_ALL
  DOCS_LOADED=1
  return 0
}

# docs_keys [<repo>]: DOCS_KEYS holds one <repo>/<slug> per line in the store's bytewise
# order (the scan keeps the store's order); rc 1 for a repo the corpus lacks (quiet: the
# verb names it), rc 2 when the doorway fails (its line kept)
docs_keys() {
  docs_load || return $?
  if [ -n "${1:-}" ]; then
    DOCS_KEYS=$(printf '%s\n' "$DOCS_ALL" | DOCS_SEL="$1/" awk 'NF && index($0, ENVIRON["DOCS_SEL"]) == 1')
    [ -n "$DOCS_KEYS" ] && return 0
    return 1
  fi
  DOCS_KEYS=$DOCS_ALL
  return 0
}

# docs_select <repo>: DOCS_KEYS narrowed from the whole list (DOCS_ALL, one scan per verb)
# to that repo's docs, the order kept; rc 1 when the corpus holds none
docs_select() {
  DOCS_KEYS=$(printf '%s\n' "$DOCS_ALL" | DOCS_SEL="$1/" awk 'NF && index($0, ENVIRON["DOCS_SEL"]) == 1')
  [ -n "$DOCS_KEYS" ] && return 0
  return 1
}

docs_key_valid() {
  case "$1" in
    ""|[!A-Za-z0-9]*|*[!A-Za-z0-9._-]*) return 1 ;;
  esac
  return 0
}

# docs_materialize: the selected docs are already in DOCS_MOUNT from the one scan; kept as
# the name the read paths share
docs_materialize() {
  docs_load || return $?
  return 0
}

# docs_corpus [<repo>]: the whole corpus (or one repo's docs) for a verb that reads it as
# data (query, gate): require, list, get into scratch; DOCS_PATHS lists the relative
# logical addresses docs/<key>.md under DOCS_MOUNT. rc 1 leaves DOCS_ERR=repo (an absent
# repo) or DOCS_ERR=empty (an empty corpus) for the verb to word
docs_corpus() {
  DOCS_ERR=""
  docs_require || return 2
  docs_scratch || return 2
  if docs_keys ${1:+"$1"}; then
    :
  else
    dc_rc=$?
    [ "$dc_rc" -eq 1 ] && DOCS_ERR=repo
    return "$dc_rc"
  fi
  if [ -z "$DOCS_KEYS" ]; then
    DOCS_ERR=empty
    return 1
  fi
  docs_materialize || return $?
  DOCS_PATHS="$DOCS_SCRATCH/paths"
  : > "$DOCS_PATHS"
  printf '%s\n' "$DOCS_KEYS" | while IFS= read -r dc_k; do
    [ -n "$dc_k" ] && printf 'docs/%s.md\n' "$dc_k"
  done > "$DOCS_PATHS"
  DOCS_CD=1
  return 0
}

docs_not_a_doc() {
  printf '%s: not a corpus doc: %s (name a repo, docs/<repo>/<slug>.md, or docs/*/*.md)\n' "$DOCS_VERB" "$1" >&2
  return 1
}

# docs_args <bare 0|1> <cwd 0|1> [<corpus argument>...]: the corpus a verb was handed,
# resolved to engine paths in DOCS_PATHS (one per line). Forms: a repo name (its docs);
# docs/<repo>/<slug>.md with any prefix (the doc at that address); the patterns
# docs/*/*.md and docs/<repo>/*.md with any prefix, filtered by the store's list when the
# shell left them literal; no argument: the whole corpus when <bare> is 1, none otherwise.
# The corpus is materialized once into the module's scratch; relative logical addresses are
# handed to an engine that runs inside it (DOCS_CD=1), absolute scratch paths when the verb
# keeps its cwd (<cwd> 1, the nudge). Every view prints the logical address. rc 1 names a
# doc, a repo, or an argument the corpus does not hold; rc 2 a store failure.
docs_args() {
  da_bare=$1
  da_cwd=$2
  shift 2
  docs_require || return 2
  docs_scratch || return 2
  docs_keys || return $?
  DOCS_ALL=$DOCS_KEYS
  DOCS_PATHS="$DOCS_SCRATCH/paths"
  : > "$DOCS_PATHS"
  : > "$DOCS_SCRATCH/selected"
  DOCS_CD=1
  [ "$da_cwd" -eq 1 ] && DOCS_CD=0
  if [ $# -eq 0 ]; then
    [ "$da_bare" -eq 1 ] || return 0
    printf '%s\n' "$DOCS_ALL" > "$DOCS_SCRATCH/selected"
  fi
  for da_a in "$@"; do
    case "$da_a" in
      */*|*.md)
        da_s=${da_a##*/}
        case "$da_a" in */*) da_rest=${da_a%/*} ;; *) da_rest="" ;; esac
        da_r=${da_rest##*/}
        case "$da_rest" in */*) da_up=${da_rest%/*} ;; *) da_up="" ;; esac
        da_d=${da_up##*/}
        [ "$da_d" = "docs" ] && [ -n "$da_r" ] || { docs_not_a_doc "$da_a"; return 1; }
        if [ "$da_r" = "*" ] && [ "$da_s" = "*.md" ]; then
          printf '%s\n' "$DOCS_ALL" >> "$DOCS_SCRATCH/selected"
        elif [ "$da_s" = "*.md" ] && docs_key_valid "$da_r"; then
          if docs_select "$da_r"; then
            :
          else
            da_rc=$?
            [ "$da_rc" -eq 1 ] && printf '%s: no such repo: %s\n' "$DOCS_VERB" "$da_r" >&2
            return "$da_rc"
          fi
          printf '%s\n' "$DOCS_KEYS" >> "$DOCS_SCRATCH/selected"
        else
          da_slug=${da_s%.md}
          if [ "$da_slug" = "$da_s" ] || ! docs_key_valid "$da_r" || ! docs_key_valid "$da_slug"; then
            docs_not_a_doc "$da_a"
            return 1
          fi
          if ! printf '%s\n' "$DOCS_ALL" | grep -qxF -- "$da_r/$da_slug"; then
            printf '%s: no such doc: %s/%s\n' "$DOCS_VERB" "$da_r" "$da_slug" >&2
            return 1
          fi
          printf '%s\n' "$da_r/$da_slug" >> "$DOCS_SCRATCH/selected"
        fi
        ;;
      *)
        docs_key_valid "$da_a" || { docs_not_a_doc "$da_a"; return 1; }
        if docs_select "$da_a"; then
          :
        else
          da_rc=$?
          [ "$da_rc" -eq 1 ] && printf '%s: no such repo: %s\n' "$DOCS_VERB" "$da_a" >&2
          return "$da_rc"
        fi
        printf '%s\n' "$DOCS_KEYS" >> "$DOCS_SCRATCH/selected"
        ;;
    esac
  done
  DOCS_KEYS=$(awk 'NF' "$DOCS_SCRATCH/selected")
  if [ -z "$DOCS_KEYS" ]; then
    printf '%s: the corpus is empty\n' "$DOCS_VERB" >&2
    return 1
  fi
  docs_materialize || return $?
  docs_args_emit
  return 0
}

# docs_args_emit: DOCS_KEYS appended to DOCS_PATHS, relative logical addresses inside the
# materialized scratch (DOCS_CD=1) or absolute scratch paths for a verb that keeps its cwd
docs_args_emit() {
  printf '%s\n' "$DOCS_KEYS" | while IFS= read -r de_k; do
    [ -n "$de_k" ] || continue
    if [ "$DOCS_CD" -eq 1 ]; then
      printf 'docs/%s.md\n' "$de_k" >> "$DOCS_PATHS"
    else
      printf '%s/docs/%s.md\n' "$DOCS_MOUNT" "$de_k" >> "$DOCS_PATHS"
    fi
  done
  return 0
}

# docs_file_form <argument>: rc 0 when the argument is spelled as a file (a slash or a .md
# suffix), 1 when it is a bare word (a unit or a repo)
docs_file_form() {
  case "$1" in
    */*|*.md) return 0 ;;
  esac
  return 1
}

# docs_no_display: the verb prints no doc path (the nudge), so no display work is due
docs_no_display() {
  return 0
}

# docs_task_files <unit> [<slug>...]: the named tasks' blocks through ctx unit get,
# or with none the unit's IN_PROGRESS tasks (backlog order) through ctx unit task list;
# each block verbatim (task show's text view drops REFS) in its own scratch file:
# DOCS_TASKS lists the files one path per line, empty when no task is active, so a
# scratch path holding a space never splits; the unit verbs' rc and messages pass through
docs_task_files() {
  DOCS_TASKS=""
  tf_ctx=""
  if [ -x "$DOCS_ROOT/.contexture/ctx" ]; then
    tf_ctx="$DOCS_ROOT/.contexture/ctx"
  elif [ -n "${CTX_BIN:-}" ] && [ -x "$CTX_BIN" ]; then
    tf_ctx=$CTX_BIN
  fi
  if [ -z "$tf_ctx" ]; then
    printf '%s: no ctx runtime at the workspace root (need: .contexture/ctx) (ERR_DRIVER_NOT_FOUND)\n' "$DOCS_VERB" >&2
    return 2
  fi
  docs_scratch || return 2
  tf_unit=$1
  shift
  tf_slugs=""
  if [ "$#" -gt 0 ]; then
    for tf_slug in "$@"; do
      tf_slugs="$tf_slugs$tf_slug
"
    done
  else
    if tf_list=$( (unset CTX_DIR; cd "$DOCS_ROOT" && exec "$tf_ctx" unit task list "$tf_unit" --status=progress < /dev/null) ); then
      :
    else
      return $?
    fi
    tf_slugs=$(printf '%s\n' "$tf_list" | awk '$1 == "[IN_PROGRESS]" { s = $2; sub(/:$/, "", s); print s }')
  fi
  [ -n "$tf_slugs" ] || return 0
  tf_n=0
  while IFS= read -r tf_slug; do
    [ -n "$tf_slug" ] || continue
    tf_n=$((tf_n + 1))
    if (unset CTX_DIR; cd "$DOCS_ROOT" && exec "$tf_ctx" unit get "$tf_unit/task/$tf_slug" < /dev/null) > "$DOCS_SCRATCH/task-$tf_n"; then
      DOCS_TASKS="$DOCS_TASKS$DOCS_SCRATCH/task-$tf_n
"
    else
      return $?
    fi
  done <<EOF
$tf_slugs
EOF
  return 0
}

# docs_head: the workspace's git HEAD (a full commit id), or none outside a repository
docs_head() {
  dh_h=$(git -C "$DOCS_ROOT" rev-parse --verify -q HEAD 2>/dev/null) || dh_h=""
  [ -n "$dh_h" ] || dh_h=none
  printf '%s\n' "$dh_h"
}

# docs_since_rev <rev>: DOCS_SINCE_REV, the commit <rev> names in the workspace root's
# repository (the base of a --since window); rc 1 naming the need outside a repository with
# a commit, or naming an unknown revision
docs_since_rev() {
  DOCS_SINCE_REV=""
  if [ "$(docs_head)" = none ]; then
    printf '%s: --since needs the workspace to be a git repository with a commit\n' "$DOCS_VERB" >&2
    return 1
  fi
  if ! DOCS_SINCE_REV=$(git -C "$DOCS_ROOT" rev-parse --verify -q "$1^{commit}" 2>/dev/null); then
    DOCS_SINCE_REV=""
    printf '%s: unknown revision: %s\n' "$DOCS_VERB" "$1" >&2
    return 1
  fi
  return 0
}

# docs_delta_stage: the status-prefixed delta on stdin copied into the verb's scratch, so the
# verb can tell an empty delta (docs_delta_empty) and the check engine reads it by name
# (DOCS_DELTA_ARG, its change_file relative to the corpus scratch it runs in), never from
# its stdin; the file carries the delta, so the stage may close a pipeline; rc 2 when the
# scratch cannot hold it
DOCS_DELTA_ARG="change_file=../delta"
docs_delta_stage() {
  docs_scratch || return 2
  cat > "$DOCS_SCRATCH/delta" || return 2
  return 0
}

# docs_delta_empty: rc 0 when the staged delta carries no path, 1 when it carries one
docs_delta_empty() {
  awk 'NF { n = 1; exit } END { exit n }' "$DOCS_SCRATCH/delta"
}

# docs_delta_decode [<prefix> [<left-out list>]]: a status-prefixed delta on stdin, every path
# git quoted (a "..." field: a non-ASCII byte as an octal escape under core.quotePath, a quote
# or a backslash escaped) decoded to its bytes, so the check reads it as its plain twin; a
# plain line passes byte for byte. A field whose escapes name a control character (a tab, a
# newline, a byte below 040 or 0177) cannot ride a status line: it is left out and its
# spelling, after <prefix>, lands in the scratch list docs_delta_unread names (or the
# left-out list given); a rename with one such side keeps its other side (A for the new path,
# D for the old), a copy its new one
docs_delta_decode() {
  DOCS_DECODE_PFX="${1:-}" DOCS_UNREAD="${2:-$DOCS_SCRATCH/unread}" LC_ALL=C awk '
    BEGIN {
      BS = sprintf("%c", 92); DQ = sprintf("%c", 34)
      PFX = ENVIRON["DOCS_DECODE_PFX"]; UNREAD = ENVIRON["DOCS_UNREAD"]
      for (i = 0; i < 8; i++) OCT[i ""] = i
    }
    function unq(f,    n, i, c, v, k, o) {
      n = length(f)
      if (n < 2 || substr(f, 1, 1) != DQ || substr(f, n, 1) != DQ) return f
      o = ""
      i = 2
      while (i < n) {
        c = substr(f, i++, 1)
        if (c != BS) { o = o c; continue }
        c = substr(f, i, 1)
        if (c == DQ || c == BS) { o = o c; i++; continue }
        v = 0
        for (k = 0; k < 3 && i < n; k++) {
          c = substr(f, i, 1)
          if (!(c in OCT)) break
          v = v * 8 + OCT[c]
          i++
        }
        if (k == 0 || v < 32 || v == 127 || v > 255) { BAD = 1; return f }
        o = o sprintf("%c", v)
      }
      return o
    }
    function unread(f) { print PFX f >> UNREAD }
    {
      st = ""
      rest = $0
      if (match(rest, /^[MADRCU?!][0-9]*[ \t]+/)) { st = substr(rest, 1, RLENGTH); rest = substr(rest, RLENGTH + 1) }
      c = substr(st, 1, 1)
      t = index(rest, "\t")
      if ((c == "R" || c == "C") && t > 0) {
        a = substr(rest, 1, t - 1); b = substr(rest, t + 1)
        BAD = 0; da = unq(a); ba = BAD
        BAD = 0; db = unq(b); bb = BAD
        if (ba) unread(a)
        if (bb) unread(b)
        if (ba && !bb) print "A\t" db
        else if (bb && !ba && c == "R") print "D\t" da
        else if (!ba && !bb) print st da "\t" db
        next
      }
      BAD = 0; d = unq(rest)
      if (BAD) { unread(rest); next }
      print st d
    }'
}

# docs_delta_unread <label>: the notice on stderr naming the delta paths docs_delta_decode
# left out, one line after <label>; nothing when it left none out
docs_delta_unread() {
  [ -s "$DOCS_SCRATCH/unread" ] || return 0
  DOCS_NOTICE_LABEL=$1 awk '
    { s = s (NR > 1 ? ", " : "") $0 }
    END { printf "%s %d delta path(s) hold a control character (a tab, a newline) that a status line cannot carry; the check does not read them: %s\n", ENVIRON["DOCS_NOTICE_LABEL"], NR, s }' "$DOCS_SCRATCH/unread" >&2
}

# docs_corpus_root: DOCS_CORPUS_ROOT, the workspace relative folder this module's own
# declaration names, through ctx _data root: the folder where git sees the corpus when the
# built in posix layout keeps it as files, empty under an external driver, whose layout is
# not the drawer's. docs at the default declaration, so every translation below is the
# identity there. rc 2 with the doorway's line when the root cannot be answered, never a
# guessed folder.
docs_corpus_root() {
  DOCS_CORPUS_ROOT=""
  docs_scratch || return 2
  docs_data root > "$DOCS_SCRATCH/root.json" 2> "$DOCS_SCRATCH/root.err"
  cr_rc=$?
  if [ "$cr_rc" -ne 0 ]; then
    docs_refuse "$cr_rc" "$DOCS_SCRATCH/root.err"
    return "$cr_rc"
  fi
  DOCS_CORPUS_ROOT=$(LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=field -v field=root < "$DOCS_SCRATCH/root.json")
  if [ -z "$DOCS_CORPUS_ROOT" ]; then
    # an external driver keeps no corpus file in the drawer, so the empty answer names no
    # git path: the absolute sentinel never matches a workspace relative path, and every
    # corpus doc counts untracked, as a store corpus does
    DOCS_CORPUS_ROOT="/.no-corpus"
  fi
  return 0
}

# DOCS_CORPUS_AWK: corpus(p), 1 when a git path names a corpus doc, a path under the declared
# root (DOCS_CR in the environment, the root and a slash) whose logical address is
# docs/<repo>/<slug>.md, the one rule the untracked half and the trackedness count share;
# logical(p) maps a path under the declared root to its logical address; both read a path
# git quoted for a double quote in it (git does even under core.quotePath=false) as its bytes
# through git_path(p), which leaves a path holding any other escape as git spelled it
DOCS_CORPUS_AWK='
function git_path(p,   n, o, i, c, q, b) {
  q = sprintf("%c", 34); b = sprintf("%c", 92); n = length(p)
  if (n < 2 || substr(p, 1, 1) != q || substr(p, n, 1) != q) return p
  o = ""
  for (i = 2; i < n; i++) {
    c = substr(p, i, 1)
    if (c == b) { c = substr(p, ++i, 1); if (c != q && c != b) return p }
    o = o c
  }
  return o
}
function logical(p,   r) {
  p = git_path(p)
  r = ENVIRON["DOCS_CR"]
  if (r != "" && index(p, r) == 1) return "docs/" substr(p, length(r) + 1)
  return p
}
function corpus(p) { p = git_path(p); return index(p, ENVIRON["DOCS_CR"]) == 1 && logical(p) ~ /^docs\/[^\/]+\/[^\/]+\.md$/ }
'

# docs_untracked_half: the workspace root's untracked files (git ls-files --others on stdin)
# as A lines, the corpus docs (under the declared root) left out: an untracked doc cannot
# ride a tracked delta, whether git ignores it or not, so the check reads its claimants
# untracked
docs_untracked_half() {
  DOCS_CR="${DOCS_CORPUS_ROOT:-docs}/" awk "$DOCS_CORPUS_AWK"'
    $0 != "" && !corpus($0) { print "A\t" $0 }'
}

# docs_delta_shebangs: the governed set's first-line read, on this side so no engine line
# opens a code path. Every extensionless path of the staged delta (a non-empty basename with
# no dot after its first character; both sides of a rename) that is a readable regular file
# under the workspace root, never a symbolic link (git keeps a link as its target path, and
# its target may lie outside the root), its path free of a .. segment, lands in the scratch
# list as shebang<TAB><path> when its first line starts with #!, plain<TAB><path> otherwise;
# the check engine reads the list by name from DOCS_SHEBANG_LIST, and a path left out
# (deleted, absent, a folder, a link) counts only when a header source lists it exactly.
# Under --drift the first line is the working tree's copy.
docs_delta_shebangs() {
  DOCS_SHEBANG_LIST="$DOCS_SCRATCH/shebangs"
  export DOCS_SHEBANG_LIST
  awk '
    { gsub(/^[[:space:]]+|[[:space:]]+$/, "") }
    $0 == "" { next }
    /^[MADRCU?!][0-9]*[[:space:]]+/ {
      rn = (substr($0, 1, 1) == "R")
      sub(/^[MADRCU?!][0-9]*[[:space:]]+/, "")
      if (rn) { split($0, rp, /[[:space:]]+/); path(rp[1]); path(rp[2]); next }
    }
    { path($0) }
    function path(p,    b) {
      b = p
      sub(/.*\//, "", b)
      if (b != "" && substr(b, 2) !~ /[.]/) print p
    }' "$DOCS_SCRATCH/delta" | while IFS= read -r ds_p; do
    case "/$ds_p/" in */../*) continue ;; esac
    [ -f "$DOCS_ROOT/$ds_p" ] && [ ! -h "$DOCS_ROOT/$ds_p" ] && [ -r "$DOCS_ROOT/$ds_p" ] || continue
    ds_l=""
    IFS= read -r ds_l < "$DOCS_ROOT/$ds_p" || :
    case "$ds_l" in
      '#!'*) printf 'shebang\t%s\n' "$ds_p" ;;
      *) printf 'plain\t%s\n' "$ds_p" ;;
    esac
  done > "$DOCS_SHEBANG_LIST"
}

# docs_children [root]: the child repositories the gate scans and the dead glob universe
# lists, one prefix per line: the folders under DOCS_PRODUCT_REPOS_DIR (default projects)
# when that folder exists and is not the root itself, else the root's direct children (a
# shell glob, so a dot folder is never scanned); a child is a folder holding a .git folder
# (a linked worktree or a submodule, whose .git is a file, is none), its prefix
# <product folder>/<name> or <name>. With root, the flat form (no product folder) lists the
# workspace root first as . when it is a repository
docs_children() {
  dc_dir="${DOCS_PRODUCT_REPOS_DIR:-projects}"
  dc_base=""
  if [ -d "$DOCS_ROOT/$dc_dir" ] && [ "$dc_dir" != "." ]; then
    dc_base="$dc_dir/"
  elif [ "${1:-}" = root ] && [ -e "$DOCS_ROOT/.git" ]; then
    printf '.\n'
  fi
  for dc_p in "$DOCS_ROOT/$dc_base"*; do
    if [ -d "$dc_p/.git" ]; then
      printf '%s\n' "$dc_base${dc_p##*/}"
    fi
  done
  return 0
}

# docs_universe_repo <prefix>: one repository's lines of the dead glob universe (. names the
# workspace root): listed<TAB><prefix> and a path<TAB><path> line per path of git's
# non-ignored working tree (ls-files -co --exclude-standard minus ls-files -d, both with
# core.quotePath=false and decoded as the delta is, so a path holding a control character is
# left out), relative to the repository and under its prefix, a nested repository's or
# worktree's <dir>/ line dropped; unlisted<TAB><prefix> alone when git lists nothing there
# (no work tree of its own: git's discovery stops at the folder, so an enclosing repository
# never lists it)
docs_universe_repo() {
  du_dir="$DOCS_ROOT/$1"
  du_pfx="$1/"
  if [ "$1" = . ]; then
    du_dir=$DOCS_ROOT
    du_pfx=""
  fi
  du_ceil=$(CDPATH= cd -- "$du_dir/.." 2>/dev/null && pwd) || du_ceil=""
  if [ -z "$du_ceil" ] ||
    ! GIT_CEILING_DIRECTORIES=$du_ceil git -C "$du_dir" -c core.quotePath=false ls-files -co --exclude-standard > "$DOCS_SCRATCH/universe.co" 2>/dev/null ||
    ! GIT_CEILING_DIRECTORIES=$du_ceil git -C "$du_dir" -c core.quotePath=false ls-files -d > "$DOCS_SCRATCH/universe.d" 2>/dev/null; then
    printf 'unlisted\t%s\n' "$1"
    return 0
  fi
  printf 'listed\t%s\n' "$1"
  docs_delta_decode "" /dev/null < "$DOCS_SCRATCH/universe.d" > "$DOCS_SCRATCH/universe.gone"
  docs_delta_decode "" /dev/null < "$DOCS_SCRATCH/universe.co" |
    DOCS_UNIVERSE_GONE="$DOCS_SCRATCH/universe.gone" DOCS_UNIVERSE_PFX=$du_pfx awk '
      BEGIN { f = ENVIRON["DOCS_UNIVERSE_GONE"]; while ((getline l < f) > 0) gone[l] = 1; close(f) }
      $0 != "" && $0 !~ /\/$/ && !($0 in gone) { print "path\t" ENVIRON["DOCS_UNIVERSE_PFX"] $0 }'
}

# docs_delta_universe <label> [skip]: the path universe the check judges a glob source
# against, drawn only when the staged delta deletes a path (a D line or a rename): the
# workspace root's and each child repository's lines (docs_universe_repo, the children
# docs_children lists), then the delta's deleted and renamed-away paths removed and its
# added and renamed-to paths added (an added path stays even when the delta also deletes
# it). The universe is always the working tree, whatever delta was staged. DOCS_UNIVERSE_LIST
# names the scratch list, empty when none is drawn, so an inherited value never reaches the
# engine; DOCS_UNIVERSE_LABEL carries <label>, the engine's notice label for the candidates
# of a repository git lists nothing for. skip (the gate's --drift, whose incoming tree is not
# listed) draws none and names the skip in a notice under <label>
docs_delta_universe() {
  DOCS_UNIVERSE_LIST=""
  DOCS_UNIVERSE_LABEL=$1
  export DOCS_UNIVERSE_LIST DOCS_UNIVERSE_LABEL
  awk '{ sub(/^[[:space:]]+/, "") } /^[DR][0-9]*[[:space:]]/ { n = 1; exit } END { exit !n }' "$DOCS_SCRATCH/delta" || return 0
  if [ "${2:-}" = skip ]; then
    printf '%s --drift skips the dead glob test: the incoming tree is not listed, so a glob source that claimed a deleted path is not judged\n' "$1" >&2
    return 0
  fi
  {
    docs_universe_repo .
    docs_children | while IFS= read -r du_child; do
      docs_universe_repo "$du_child"
    done
  } > "$DOCS_SCRATCH/universe.raw"
  DOCS_UNIVERSE_LIST="$DOCS_SCRATCH/universe"
  DOCS_UNIVERSE_DELTA="$DOCS_SCRATCH/delta" awk '
    BEGIN {
      f = ENVIRON["DOCS_UNIVERSE_DELTA"]
      while ((getline l < f) > 0) {
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", l)
        if (!match(l, /^[MADRCU?!][0-9]*[[:space:]]+/)) continue
        st = substr(l, 1, 1)
        l = substr(l, RLENGTH + 1)
        if (st == "R") { split(l, rp, /[[:space:]]+/); gone[rp[1]] = 1; added[rp[2]] = 1 }
        else if (st == "D") gone[l] = 1
        else if (st == "A") added[l] = 1
      }
      close(f)
    }
    substr($0, 1, 5) == "path\t" {
      p = substr($0, 6)
      if ((p in gone) && !(p in added)) next
      seen[p] = 1
    }
    { print }
    END { for (p in added) if (!(p in seen)) print "path\t" p }' "$DOCS_SCRATCH/universe.raw" > "$DOCS_UNIVERSE_LIST"
}

# docs_corpus_untracked: DOCS_UNTRACKED counts the materialized corpus docs the root's
# repository does not track at the declared root (ignored or not; every doc outside a
# repository, and every doc a store driver holds, since no file lives there) and
# DOCS_NDOCS counts them all; the declared root reaches git as a literal pathspec
docs_corpus_untracked() {
  git -C "$DOCS_ROOT" -c core.quotePath=false ls-files -- ":(literal)${DOCS_CORPUS_ROOT:-docs}" > "$DOCS_SCRATCH/tracked" 2>/dev/null || : > "$DOCS_SCRATCH/tracked"
  DOCS_UNTRACKED=$(DOCS_TRACKED="$DOCS_SCRATCH/tracked" DOCS_CR="${DOCS_CORPUS_ROOT:-docs}/" awk "$DOCS_CORPUS_AWK"'
    BEGIN { f = ENVIRON["DOCS_TRACKED"]; while ((getline l < f) > 0) t[logical(l)] = 1; close(f) }
    !($0 in t) { n++ }
    END { print n + 0 }' "$DOCS_PATHS")
  DOCS_NDOCS=$(awk 'END { print NR }' "$DOCS_PATHS")
  return 0
}

# docs_git_env: an engine that runs inside the scratch still probes the workspace's git
# repository (the check's trackedness test) by its root, never by a scratch path
docs_git_env() {
  DOCS_GIT_ROOT="$DOCS_ROOT"
  export DOCS_GIT_ROOT
  return 0
}

# docs_engine_run <command>...: the engine in the materialized corpus scratch, so every
# path it prints is the relative logical address docs/<repo>/<slug>.md
docs_engine_run() {
  ( docs_git_env; cd "$DOCS_MOUNT" || exit 2; "$@" )
}

# docs_exec <command>...: the command over DOCS_PATHS (appended) as the verb's last act;
# inside the materialized scratch for relative logical addresses, or from the verb's cwd
# for a caller that keeps it (the nudge). The scratch goes on exit.
docs_exec() {
  while IFS= read -r de_p; do
    set -- "$@" "$de_p"
  done < "$DOCS_PATHS"
  if [ "$DOCS_CD" -eq 1 ]; then
    ( docs_git_env; cd "$DOCS_MOUNT" || exit 2; "$@" )
    exit $?
  fi
  "$@"
  exit $?
}

# docs_exec_tasks <command>: the command over DOCS_TASKS (one task file per line) and
# DOCS_PATHS (appended) per file as the verb's last act, one engine run per task; exits on
# the first failure. A line is one path whole, so a scratch path holding a space never
# splits. The scratch goes on exit.
docs_exec_tasks() {
  et_cmd=$1
  shift
  while IFS= read -r et_task; do
    [ -n "$et_task" ] || continue
    set -- "$et_task"
    while IFS= read -r de_p; do
      set -- "$@" "$de_p"
    done < "$DOCS_PATHS"
    if [ "$DOCS_CD" -eq 1 ]; then
      ( docs_git_env; cd "$DOCS_MOUNT" || exit 2; "$et_cmd" "$@" < /dev/null ) || exit $?
    else
      "$et_cmd" "$@" < /dev/null || exit $?
    fi
  done <<EOF
$DOCS_TASKS
EOF
  exit 0
}

# ---------------------------------------------------------------------------------------
# The write side (ctx docs new, write, header, rule, pitfall, entry, section, replace,
# remove, ids, and query --entry). Every write runs one pipeline: the arguments parsed and
# refused early (an unknown flag); the repo's docs and fingerprints read through ctx _data
# (one list, one get --raw per key); one structural edit by docs-edit.awk against the
# grammar's #% schema (the module's grammar asset), which refuses what the schema refuses
# (an unknown field, an enum value outside its set, a missing required field, a duplicate
# key or id, a missing address, a newline in a one-line field, a carriage return); the
# result audited by docs-audit.awk over its whole repo in that read tree (errors name
# docs/<repo>/<slug>.md); the repo's key set re-listed; then one conditioned ctx _data
# batch putting every doc read, retried bounded on a conflict. A refusal at any step writes
# nothing. --dry-run stops before the batch and prints the changed lines.

DOCS_NA=0
DOCS_NP=0
DOCS_AFTER=""
DOCS_FIRST=0
DOCS_REMOVE=0
DOCS_ID=""
DOCS_DRY=0
DOCS_REPLACE=0
DOCS_KIND=""
DOCS_OLD=""
DOCS_HAS_OLD=0
DOCS_NEW=""
DOCS_HAS_NEW=0
DOCS_COUNT=""
DOCS_STDIN_FIELD=""
DOCS_FLAGS=""

# docs_template: the grammar asset inside the module (scripts/doc.grammar): the schema
# the write verbs and the audit enforce, private to the module, never a shared drawer file
docs_template() {
  DOCS_TEMPLATE="$DOCS_DIR/doc.grammar"
  if [ ! -f "$DOCS_TEMPLATE" ]; then
    printf '%s: the corpus grammar asset scripts/doc.grammar is missing; reinstall the docs module (ERR_DRIVER_NOT_FOUND)\n' "$DOCS_VERB" >&2
    return 2
  fi
  export DOCS_TEMPLATE
  return 0
}

# docs_act <set|unset|add|remove> <field> <value>: one field action for the edit engine,
# carried in the environment (free text never through awk -v)
docs_act() {
  DOCS_NA=$((DOCS_NA + 1))
  eval "EDIT_A_$DOCS_NA=\$1 EDIT_F_$DOCS_NA=\$2 EDIT_V_$DOCS_NA=\$3"
  export "EDIT_A_$DOCS_NA" "EDIT_F_$DOCS_NA" "EDIT_V_$DOCS_NA"
  EDIT_NA=$DOCS_NA
  export EDIT_NA
}

docs_bad_flag() {
  printf '%s: unknown option: %s (flags: %s) (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$1" "$DOCS_FLAGS" >&2
  return 1
}

# docs_parse <controls> <fields 0|1> [<argument>...]: positionals into DOCS_P1..DOCS_P<n>
# (DOCS_NP); the control flags the verb takes (<controls>, space separated: after first
# remove id dry-run replace kind old new count stdin) into DOCS_*; with <fields> 1 every
# other --<field>=<value> (a control the verb does not take among them, as entry's --kind
# for a component), --add-<field>=<item>, --remove-<field>=<item>, and
# --unset=<field> into a field action (dashes read as underscores; the engine refuses a
# field the block does not carry); anything else refuses rc 1 naming the verb's flags
docs_parse() {
  dp_ok=" $1 "
  dp_fields=$2
  shift 2
  for dp_a in "$@"; do
    dp_c=""
    case "$dp_a" in
      --after=*) dp_c=after ;;
      --first) dp_c=first ;;
      --remove) dp_c=remove ;;
      --id=*) dp_c=id ;;
      --dry-run) dp_c=dry-run ;;
      --replace) dp_c=replace ;;
      --kind=*) dp_c=kind ;;
      --old=*) dp_c=old ;;
      --new=*) dp_c=new ;;
      --count=*) dp_c=count ;;
      --stdin=*) dp_c=stdin ;;
    esac
    case "$dp_ok" in
      *" $dp_c "*) ;;
      *) dp_c="" ;;
    esac
    if [ -n "$dp_c" ]; then
      case "$dp_c" in
        after) DOCS_AFTER=${dp_a#--after=} ;;
        first) DOCS_FIRST=1 ;;
        remove) DOCS_REMOVE=1 ;;
        id) DOCS_ID=${dp_a#--id=} ;;
        dry-run) DOCS_DRY=1 ;;
        replace) DOCS_REPLACE=1 ;;
        kind) DOCS_KIND=${dp_a#--kind=} ;;
        old) DOCS_OLD=${dp_a#--old=}; DOCS_HAS_OLD=1 ;;
        new) DOCS_NEW=${dp_a#--new=}; DOCS_HAS_NEW=1 ;;
        count) DOCS_COUNT=${dp_a#--count=} ;;
        stdin) DOCS_STDIN_FIELD=$(printf '%s' "${dp_a#--stdin=}" | tr - _) ;;
      esac
      continue
    fi
    case "$dp_a" in
      --*)
        [ "$dp_fields" -eq 1 ] || { docs_bad_flag "$dp_a"; return 1; }
        case "$dp_a" in
          --*=*) ;;
          *) docs_bad_flag "$dp_a"; return 1 ;;
        esac
        dp_n=${dp_a%%=*}
        dp_n=${dp_n#--}
        dp_v=${dp_a#*=}
        dp_act=set
        case "$dp_n" in
          unset) dp_act=unset; dp_n=$dp_v; dp_v="" ;;
          add-?*) dp_act=add; dp_n=${dp_n#add-} ;;
          remove-?*) dp_act=remove; dp_n=${dp_n#remove-} ;;
        esac
        case "$dp_n" in
          ""|*[!a-z0-9_-]*) docs_bad_flag "$dp_a"; return 1 ;;
        esac
        dp_n=$(printf '%s' "$dp_n" | tr - _)
        # a verb's singular spellings (header: --add-source for the sources list)
        for dp_al in ${DOCS_ALIASES:-}; do
          [ "${dp_al%%=*}" = "$dp_n" ] && dp_n=${dp_al#*=}
        done
        docs_act "$dp_act" "$dp_n" "$dp_v"
        ;;
      *)
        DOCS_NP=$((DOCS_NP + 1))
        eval "DOCS_P$DOCS_NP=\$dp_a"
        ;;
    esac
  done
  return 0
}

# docs_stdin_value: the --stdin=<field> value read raw from stdin (quotes, backslashes, and
# newlines kept) into a set action; the value itself stays in a scratch file the edit engine
# reads as its payload operand (EDIT_STDIN_N names the action it fills), never in the
# environment, so a body of any size meets no argument or environment limit
docs_stdin_value() {
  [ -n "$DOCS_STDIN_FIELD" ] || return 0
  case "$DOCS_STDIN_FIELD" in
    *[!a-z0-9_]*) docs_bad_flag "--stdin=$DOCS_STDIN_FIELD"; return 1 ;;
  esac
  docs_scratch || return 2
  DOCS_PAYLOAD="$DOCS_SCRATCH/payload"
  cat > "$DOCS_PAYLOAD" || return 2
  docs_act set "$DOCS_STDIN_FIELD" ""
  EDIT_STDIN_N=$DOCS_NA
  export EDIT_STDIN_N
}

# docs_payload: the verb's stdin saved raw into scratch (a whole doc, a section block);
# DOCS_PAYLOAD names the file
docs_payload() {
  if [ -t 0 ]; then
    printf '%s: the content comes on stdin (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" >&2
    return 1
  fi
  docs_scratch || return 2
  DOCS_PAYLOAD="$DOCS_SCRATCH/payload"
  cat > "$DOCS_PAYLOAD" || return 2
}

# docs_noeol <file>: rc 0 when a non-empty file lacks its final newline
docs_noeol() {
  [ -s "$1" ] || return 1
  [ "$(tail -c 1 "$1" | wc -l | tr -d ' ')" -eq 0 ]
}

# docs_read_doc <repo> <slug> <file>: the stored doc into <file> through ctx _data get
# --raw, whose first line is the fingerprint and whose bytes follow exactly; DOCS_READ_FP
# keeps the fingerprint, so the write pipeline reads bytes and condition in one call. rc 1
# names an absent doc.
docs_read_doc() {
  docs_data get "$1/$2" --raw > "$3.raw" 2> "$DOCS_SCRATCH/read.err"
  dr_rc=$?
  if [ "$dr_rc" -eq 0 ]; then
    DOCS_READ_FP=$(sed -n '1s/^fingerprint: //p' "$3.raw")
    tail -n +2 "$3.raw" > "$3"
    rm -f "$3.raw"
    return 0
  fi
  if [ "$dr_rc" -eq 1 ]; then
    printf '%s: no such doc: %s/%s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$1" "$2" >&2
  else
    docs_refuse "$dr_rc" "$DOCS_SCRATCH/read.err"
  fi
  return "$dr_rc"
}

# docs_id_seed: the seed of a new id's draw, fresh per engine run: DOCS_ID_SEED when set (a
# whole number, so a test gets stable ids), else four bytes of /dev/urandom, else the
# process id beside the clock
docs_id_seed() {
  if [ -n "${DOCS_ID_SEED:-}" ]; then
    printf '%s\n' "$DOCS_ID_SEED"
    return 0
  fi
  di_seed=$(od -An -N4 -tu4 /dev/urandom 2> /dev/null | tr -dc '0-9')
  [ -n "$di_seed" ] || di_seed="$$$(date +%H%M%S)"
  printf '%s\n' "$di_seed"
}

# docs_engine <op> <repo> <slug> <doc file> <out file>: the edit engine over one doc with
# the request exported; its note (or refusal) lands in <out file>.note; rc 0, 1 a refusal,
# 2 the engine's own failure
docs_engine() {
  EDIT_VERB=$DOCS_VERB
  EDIT_OP=$1
  EDIT_REPO=$2
  EDIT_SLUG=$3
  EDIT_NOEOL=0
  docs_noeol "$4" && EDIT_NOEOL=1
  EDIT_KIND=$DOCS_KIND
  EDIT_AFTER=$DOCS_AFTER
  EDIT_FIRST=$DOCS_FIRST
  EDIT_REMOVE=$DOCS_REMOVE
  EDIT_ID=$DOCS_ID
  EDIT_DRY=$DOCS_DRY
  EDIT_OLD=$DOCS_OLD
  EDIT_NEW=$DOCS_NEW
  EDIT_NA=$DOCS_NA
  EDIT_SEED=""
  case $1 in entry|ids) EDIT_SEED=$(docs_id_seed) ;; esac
  export EDIT_VERB EDIT_OP EDIT_REPO EDIT_SLUG EDIT_NOEOL EDIT_KIND EDIT_BLOCK EDIT_KEY EDIT_AFTER EDIT_FIRST EDIT_REMOVE EDIT_ID EDIT_DRY EDIT_OLD EDIT_NEW EDIT_NA EDIT_SEED
  if awk -f "$DOCS_DIR/docs-edit.awk" part=1 "$DOCS_TEMPLATE" part=2 "$4" part=3 "${DOCS_PAYLOAD:-/dev/null}" > "$5" 2> "$5.note"; then
    return 0
  else
    dn_rc=$?
  fi
  cat "$5.note" >&2
  [ "$dn_rc" -eq 1 ] && return 1
  return 2
}

# docs_grammar_check <repo>: the audit engine over the repo's docs in the write tree the
# read staged, the edited doc already in its place (the canonical addresses in its
# messages); rc 1 prints the audit's lines and the refusal
docs_grammar_check() {
  if (cd "$DOCS_WTREE" && set -- docs/"$1"/*.md && [ -f "$1" ] && exec awk -f "$DOCS_DIR/docs-audit.awk" "$@") 2> "$DOCS_SCRATCH/audit.err"; then
    return 0
  fi
  cat "$DOCS_SCRATCH/audit.err" >&2
  printf '%s: the result fails the grammar audit of repo %s; nothing written (ERR_SCHEMA_VIOLATION)\n' "$DOCS_VERB" "$1" >&2
  return 1
}

# docs_repo_read <repo>: the repo's docs and their fingerprints through the doorway: one
# ctx _data list names the keys, then one ctx _data get --raw per key reads its bytes and
# its fingerprint in one call, staged at DOCS_WTREE/docs/<key>.md with key<TAB>fingerprint in
# DOCS_WFPS and the read key set in DOCS_SCRATCH/repo.keys. A doc that vanishes between the
# list and its read refuses as the read does. rc 2 on a doorway failure.
docs_repo_read() {
  docs_scratch || return 2
  DOCS_WTREE="$DOCS_SCRATCH/write"
  rm -rf "$DOCS_WTREE"
  mkdir -p "$DOCS_WTREE/docs/$1" || {
    printf '%s: cannot make its write scratch (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
    return 2
  }
  DOCS_WFPS="$DOCS_SCRATCH/fps"
  : > "$DOCS_WFPS"
  if ! docs_repo_list "$1" > "$DOCS_SCRATCH/repo.keys"; then
    return 2
  fi
  while IFS= read -r wr_k; do
    [ -n "$wr_k" ] || continue
    mkdir -p "$DOCS_WTREE/docs/${wr_k%/*}" || {
      printf '%s: cannot stage the repo (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
      return 2
    }
    docs_data get "$wr_k" --raw > "$DOCS_SCRATCH/raw" 2> "$DOCS_SCRATCH/read.err"
    wr_rc=$?
    if [ "$wr_rc" -ne 0 ]; then
      if [ "$wr_rc" -eq 1 ]; then
        printf '%s: no such doc: %s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$wr_k" >&2
      else
        docs_refuse "$wr_rc" "$DOCS_SCRATCH/read.err"
      fi
      return "$wr_rc"
    fi
    wr_fp=$(sed -n '1s/^fingerprint: //p' "$DOCS_SCRATCH/raw")
    if [ -z "$wr_fp" ]; then
      printf '%s: cannot read the fingerprint of %s (ERR_STORAGE_READ)\n' "$DOCS_VERB" "$wr_k" >&2
      return 2
    fi
    tail -n +2 "$DOCS_SCRATCH/raw" > "$DOCS_WTREE/docs/$wr_k.md"
    printf '%s\t%s\n' "$wr_k" "$wr_fp" >> "$DOCS_WFPS"
  done < "$DOCS_SCRATCH/repo.keys"
  DOCS_WKEYS=$(cat "$DOCS_SCRATCH/repo.keys")
  return 0
}

# docs_fp <key>: the fingerprint the read took, from DOCS_WFPS
docs_fp() {
  awk -F '\t' -v k="$1" '$1 == k { print $2; exit }' "$DOCS_WFPS"
}

# docs_plan_put <key> <condition> <file>, docs_plan_del <key> <condition>: one action of the
# conditioned batch the write commits
docs_plan_put() {
  printf 'put\t%s\t%s\t%s\n' "$1" "$2" "$3" >> "$DOCS_PLAN"
}

docs_plan_del() {
  printf 'delete\t%s\t%s\t\n' "$1" "$2" >> "$DOCS_PLAN"
}

# docs_encode_plan <plan file>: append the plan's actions, encoded by docs-codec.awk, to
# DOCS_WIRE, so a multi-repo write builds one batch while each repo's tree is still in place
docs_encode_plan() {
  if ! LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=batch -v batch_plan="$1" >> "$DOCS_WIRE" 2> "$DOCS_SCRATCH/codec.err"; then
    cat "$DOCS_SCRATCH/codec.err" >&2
    printf '%s: cannot build the batch (ERR_STORAGE_WRITE)\n' "$DOCS_VERB" >&2
    return 2
  fi
  return 0
}

# docs_commit_wire: the wire as one conditioned ctx _data batch, applied together; returns
# 0 landed, 75 a conflict or an entity-exists refusal (the caller decides whether the write
# retries), else the storage layer's refusal under the verb's name
docs_commit_wire() {
  docs_data batch < "$DOCS_WIRE" > "$DOCS_SCRATCH/batch.out" 2> "$DOCS_SCRATCH/batch.err"
  dc_rc=$?
  if [ "$dc_rc" -eq 0 ]; then
    return 0
  fi
  dc_line=$(head -n 1 "$DOCS_SCRATCH/batch.err")
  case "$dc_line" in
    *"(ERR_CONFLICT)"*) return 75 ;;
    *"(ERR_ENTITY_EXISTS)"*) return 76 ;;
  esac
  docs_refuse "$dc_rc" "$DOCS_SCRATCH/batch.err"
  return "$dc_rc"
}

# docs_commit: the one-repo plan as one conditioned batch
docs_commit() {
  docs_scratch || return 2
  DOCS_WIRE="$DOCS_SCRATCH/wire"
  : > "$DOCS_WIRE"
  docs_encode_plan "$DOCS_PLAN" || return $?
  docs_commit_wire
}

# docs_delete_one <key> <condition>: one conditioned ctx _data delete; returns 0 landed,
# 75 a conflict, else the refusal under the verb's name
docs_delete_one() {
  docs_data delete "$1" --if-match="$2" > /dev/null 2> "$DOCS_SCRATCH/store.err"
  dd_rc=$?
  if [ "$dd_rc" -eq 0 ]; then
    return 0
  fi
  case "$(head -n 1 "$DOCS_SCRATCH/store.err")" in
    *"(ERR_CONFLICT)"*) return 75 ;;
  esac
  docs_refuse "$dd_rc" "$DOCS_SCRATCH/store.err"
  return "$dd_rc"
}

# docs_say <repo> <slug> <note file>: the verb's line (docs <verb>: <repo>/<slug> <note>)
# and, on a dry run, the changed lines after it
docs_say() {
  DOCS_SAY_PFX="${DOCS_VERB#ctx }: " DOCS_SAY_DOC="$1/$2" awk 'NR == 1 { print ENVIRON["DOCS_SAY_PFX"] ENVIRON["DOCS_SAY_DOC"] " " $0; next } { print }' "$3"
}

docs_keys_ok() {
  docs_key_valid "$1" || { printf '%s: malformed repo: %s (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$1" >&2; return 1; }
  docs_key_valid "$2" || { printf '%s: malformed slug: %s (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$2" >&2; return 1; }
  return 0
}

# docs_edit <op> <repo> <slug>: the one-doc write pipeline (new, write, header, rule, entry,
# section). Each attempt reads the repo's docs and fingerprints, edits, audits the repo,
# re-lists its keys, and commits one batch putting every doc it read; a conflict or a key
# set changed since the read retries the attempt from the read, bounded. A create-only
# conflict refuses ERR_ENTITY_EXISTS; no lock is held across calls.
docs_edit() {
  docs_keys_ok "$2" "$3" || return 1
  docs_require || return 2
  docs_scratch || return 2
  docs_template || return 2
  dd_try=0
  while :; do
    dd_try=$((dd_try + 1))
    docs_edit_attempt "$@"
    dd_rc=$?
    case "$dd_rc" in
      75)
        if [ "$dd_try" -ge "$DOCS_RETRIES" ]; then
          printf '%s: the corpus kept changing; retry (ERR_CONFLICT)\n' "$DOCS_VERB" >&2
          return 1
        fi
        ;;
      *) return "$dd_rc" ;;
    esac
  done
}

docs_edit_attempt() {
  da_op=$1
  da_repo=$2
  da_slug=$3
  da_key="$da_repo/$da_slug"
  docs_repo_read "$da_repo" || return $?
  da_exists=0
  grep -qxF -- "$da_key" "$DOCS_SCRATCH/repo.keys" && da_exists=1
  da_old="$DOCS_WTREE/docs/$da_key.md"
  da_new="$DOCS_SCRATCH/new"
  : > "$da_new"
  da_create=0
  da_cond=""
  case "$da_op" in
    new)
      if [ "$da_exists" -eq 1 ]; then
        printf '%s: %s/%s already exists (ERR_ENTITY_EXISTS)\n' "$DOCS_VERB" "$da_repo" "$da_slug" >&2
        return 1
      fi
      da_create=1
      da_cond=absent
      ;;
    write)
      if [ "$da_exists" -eq 1 ]; then
        if [ "$DOCS_REPLACE" -ne 1 ]; then
          printf '%s: %s/%s already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)\n' "$DOCS_VERB" "$da_repo" "$da_slug" >&2
          return 1
        fi
        da_cond=$(docs_fp "$da_key")
      else
        if [ "$DOCS_REPLACE" -eq 1 ]; then
          printf '%s: no such doc: %s/%s; --replace rewrites an existing doc (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$da_repo" "$da_slug" >&2
          return 1
        fi
        da_create=1
        da_cond=absent
      fi
      ;;
    *)
      if [ "$da_exists" -ne 1 ]; then
        printf '%s: no such doc: %s/%s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$da_repo" "$da_slug" >&2
        return 1
      fi
      da_cond=$(docs_fp "$da_key")
      ;;
  esac
  case "$da_op" in
    write)
      docs_engine write "$da_repo" "$da_slug" "$DOCS_PAYLOAD" "$da_new" || return $?
      ;;
    new)
      : > "$DOCS_SCRATCH/empty"
      docs_engine new "$da_repo" "$da_slug" "$DOCS_SCRATCH/empty" "$da_new" || return $?
      ;;
    *)
      docs_engine "$da_op" "$da_repo" "$da_slug" "$da_old" "$da_new" || return $?
      ;;
  esac
  if [ "$da_exists" -eq 1 ] && cmp -s "$da_old" "$da_new"; then
    printf '%s: %s/%s unchanged (nothing written)\n' "${DOCS_VERB#ctx }" "$da_repo" "$da_slug"
    return 0
  fi
  if [ "$DOCS_DRY" -eq 1 ]; then
    docs_say "$da_repo" "$da_slug" "$da_new.note"
    printf '%s: dry run, nothing written\n' "$DOCS_VERB"
    return 0
  fi
  # the edited doc (or the new one) takes its place in the audit tree
  cp "$da_new" "$da_old" || return 2
  docs_grammar_check "$da_repo" || return 1
  # the key set must be the one read: a create or a delete since then retries the attempt
  if ! docs_repo_list "$da_repo" > "$DOCS_SCRATCH/repo.now"; then
    return 2
  fi
  if ! cmp -s "$DOCS_SCRATCH/repo.keys" "$DOCS_SCRATCH/repo.now"; then
    return 75
  fi
  DOCS_PLAN="$DOCS_SCRATCH/plan"
  : > "$DOCS_PLAN"
  while IFS= read -r da_k; do
    [ -n "$da_k" ] || continue
    if [ "$da_k" = "$da_key" ]; then
      docs_plan_put "$da_k" "$da_cond" "$da_old"
    else
      docs_plan_put "$da_k" "$(docs_fp "$da_k")" "$DOCS_WTREE/docs/$da_k.md"
    fi
  done < "$DOCS_SCRATCH/repo.keys"
  if [ "$da_create" -eq 1 ]; then
    docs_plan_put "$da_key" absent "$da_old"
  fi
  docs_commit
  da_rc=$?
  if [ "$da_rc" -eq 76 ]; then
    if [ "$da_op" = new ]; then
      printf '%s: %s/%s already exists (ERR_ENTITY_EXISTS)\n' "$DOCS_VERB" "$da_repo" "$da_slug" >&2
    else
      printf '%s: %s/%s already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)\n' "$DOCS_VERB" "$da_repo" "$da_slug" >&2
    fi
    return 1
  fi
  [ "$da_rc" -eq 0 ] || return "$da_rc"
  docs_say "$da_repo" "$da_slug" "$da_new.note"
  return 0
}

# docs_show <repo> <slug> <block>/<key>: the addressed entry's raw lines (query --entry)
docs_show() {
  docs_keys_ok "$1" "$2" || return 1
  case "$3" in
    */?*) ;;
    *) printf '%s: --entry takes <block>/<key> (got %s) (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$3" >&2; return 1 ;;
  esac
  EDIT_BLOCK=${3%%/*}
  EDIT_KEY=${3#*/}
  docs_require || return 2
  docs_scratch || return 2
  docs_template || return 2
  docs_read_doc "$1" "$2" "$DOCS_SCRATCH/old" || return $?
  docs_engine show "$1" "$2" "$DOCS_SCRATCH/old" "$DOCS_SCRATCH/new" || return $?
  cat "$DOCS_SCRATCH/new"
}

# docs_get <repo> <slug> <key>: one entity's stored lines (the get verb): the doc read
# through ctx _data get, then the entity engine behind the grammar asset (the block shapes
# and keys); rc 1 names an absent doc or entity, rc 2 a storage or engine failure
docs_get() {
  docs_keys_ok "$1" "$2" || return 1
  docs_require || return 2
  docs_scratch || return 2
  docs_template || return 2
  docs_read_doc "$1" "$2" "$DOCS_SCRATCH/doc" || return $?
  if DE_MODE=get DE_KEY=$3 awk -f "$DOCS_DIR/docs-entity.awk" part=1 "$DOCS_TEMPLATE" part=2 "$DOCS_SCRATCH/doc" > "$DOCS_SCRATCH/entity"; then
    cat "$DOCS_SCRATCH/entity"
    return 0
  else
    dg_rc=$?
  fi
  if [ "$dg_rc" -eq 3 ]; then
    printf "%s: no entity '%s' in %s/%s (ERR_ENTITY_NOT_FOUND)\n" "$DOCS_VERB" "$3" "$1" "$2" >&2
    return 1
  fi
  printf '%s: the entity engine failed (rc %s) (ERR_STORAGE_READ)\n' "$DOCS_VERB" "$dg_rc" >&2
  return 2
}

# docs_read_addr <argument>: rc 0 and RD_REPO/RD_SLUG when the argument is a doc's logical
# address docs/<repo>/<slug>.md (any prefix the caller put before the docs component, the
# parse docs_args shares, so a repo named docs reads too); rc 1 otherwise
docs_read_addr() {
  case "$1" in
    *docs/*.md) ;;
    *) return 1 ;;
  esac
  ra_s=${1##*/}
  ra_rest=${1%/*}
  ra_r=${ra_rest##*/}
  case "$ra_rest" in */*) ra_up=${ra_rest%/*} ;; *) ra_up="" ;; esac
  ra_d=${ra_up##*/}
  [ "$ra_d" = "docs" ] && [ -n "$ra_r" ] || return 1
  ra_slug=${ra_s%.md}
  [ "$ra_slug" != "$ra_s" ] || return 1
  docs_key_valid "$ra_r" && docs_key_valid "$ra_slug" || return 1
  RD_REPO=$ra_r
  RD_SLUG=$ra_slug
  return 0
}

# docs_read_key <repo> <slug>: rc 0 when the repo's list names the doc, 1 when it does not,
# 2 on a doorway failure; a repo with no doc refuses the repo under the caller's word
docs_read_key() {
  if ! docs_repo_list "$1" > "$DOCS_SCRATCH/repo.keys"; then
    return 2
  fi
  grep -qxF -- "$1/$2" "$DOCS_SCRATCH/repo.keys" && return 0
  return 1
}

# docs_read_bytes <repo> <slug>: exactly the stored bytes on stdout, through one ctx _data
# get; rc 1 names an absent doc, 2 a storage failure
docs_read_bytes() {
  docs_keys_ok "$1" "$2" || return 1
  docs_data get "$1/$2" > "$DOCS_SCRATCH/doc" 2> "$DOCS_SCRATCH/read.err"
  rb_rc=$?
  if [ "$rb_rc" -ne 0 ]; then
    if [ "$rb_rc" -eq 1 ]; then
      printf '%s: no such doc: %s/%s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$1" "$2" >&2
    else
      docs_refuse "$rb_rc" "$DOCS_SCRATCH/read.err"
    fi
    return "$rb_rc"
  fi
  cat "$DOCS_SCRATCH/doc"
}

# docs_read_hash <keys>: one line per key, docs/<key>.md<TAB><the core sha256 of the stored
# bytes>, through one ctx _data get --fingerprint call; a key gone since the list is left
# out. rc 2 on a doorway failure
docs_read_hash() {
  if [ -z "$1" ]; then
    return 0
  fi
  rh_keys=$1
  set --
  while IFS= read -r rh_k; do
    [ -n "$rh_k" ] || continue
    set -- "$@" "$rh_k"
  done <<EOF
$rh_keys
EOF
  docs_data get "$@" --fingerprint > "$DOCS_SCRATCH/fp.json" 2> "$DOCS_SCRATCH/fp.err"
  rh_rc=$?
  if [ "$rh_rc" -ne 0 ]; then
    docs_refuse "$rh_rc" "$DOCS_SCRATCH/fp.err"
    return "$rh_rc"
  fi
  rh_tab=$(printf '\t')
  LC_ALL=C awk -f "$DOCS_DIR/docs-codec.awk" -v mode=fingerprints < "$DOCS_SCRATCH/fp.json" |
    while IFS="$rh_tab" read -r rh_k rh_fp; do
      [ -n "$rh_k" ] && [ "$rh_fp" != absent ] || continue
      printf 'docs/%s.md\t%s\n' "$rh_k" "$rh_fp"
    done
  return 0
}

# docs_read <arguments>: the read verb. A doc named by <repo> <slug> or by its logical
# address docs/<repo>/<slug>.md prints exactly its stored bytes; --hash prints one line per
# selected doc, the logical address and the core sha256 of its stored bytes. No lock, no
# engine, no projection.
docs_read() {
  rv_hash=0
  rv_n=0
  for rv_a in "$@"; do
    case "$rv_a" in
      --hash)
        rv_hash=1
        ;;
      -*)
        printf '%s: unknown option: %s (usage: ctx docs read <repo> <slug> | docs/<repo>/<slug>.md [--hash]) (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$rv_a" >&2
        return 1
        ;;
      *)
        rv_n=$((rv_n + 1))
        eval "rv_p$rv_n=\$rv_a"
        ;;
    esac
  done
  docs_require || return 2
  docs_scratch || return 2
  if [ "$rv_hash" -eq 1 ]; then
    case "$rv_n" in
      0)
        docs_list_all || return $?
        if [ -z "$DOCS_ALL" ]; then
          printf '%s: the corpus is empty\n' "$DOCS_VERB" >&2
          return 1
        fi
        docs_read_hash "$DOCS_ALL"
        ;;
      1)
        if docs_read_addr "$rv_p1"; then
          docs_read_key "$RD_REPO" "$RD_SLUG" || {
            rv_rc=$?
            [ "$rv_rc" -eq 1 ] && printf '%s: no such doc: %s/%s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$RD_REPO" "$RD_SLUG" >&2
            return "$rv_rc"
          }
          docs_read_hash "$RD_REPO/$RD_SLUG"
        else
          docs_key_valid "$rv_p1" || {
            printf '%s: not a doc address: %s (name docs/<repo>/<slug>.md or a repo) (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$rv_p1" >&2
            return 1
          }
          rv_keys=$(docs_repo_list "$rv_p1" 2> "$DOCS_SCRATCH/repo.err")
          rv_rc=$?
          if [ "$rv_rc" -ne 0 ]; then
            return 2
          fi
          if [ -z "$rv_keys" ]; then
            printf '%s: no such repo: %s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$rv_p1" >&2
            return 1
          fi
          docs_read_hash "$rv_keys"
        fi
        ;;
      2)
        docs_keys_ok "$rv_p1" "$rv_p2" || return 1
        docs_read_key "$rv_p1" "$rv_p2" || {
          rv_rc=$?
          [ "$rv_rc" -eq 1 ] && printf '%s: no such doc: %s/%s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$rv_p1" "$rv_p2" >&2
          return "$rv_rc"
        }
        docs_read_hash "$rv_p1/$rv_p2"
        ;;
      *)
        printf '%s: --hash takes a repo or a doc, not %s arguments (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$rv_n" >&2
        return 1
        ;;
    esac
    return 0
  fi
  case "$rv_n" in
    2)
      docs_read_bytes "$rv_p1" "$rv_p2"
      ;;
    1)
      if docs_read_addr "$rv_p1"; then
        docs_read_bytes "$RD_REPO" "$RD_SLUG"
      else
        printf '%s: not a doc address: %s (name <repo> <slug> or docs/<repo>/<slug>.md) (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$rv_p1" >&2
        return 1
      fi
      ;;
    *)
      printf '%s: the read names one doc (<repo> <slug> or docs/<repo>/<slug>.md) or asks --hash (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" >&2
      return 1
      ;;
  esac
}

# docs_search_refuse <message>: one search refusal line, rc 1
docs_search_refuse() {
  printf '%s: %s (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$1" >&2
  return 1
}

# docs_search "<term>" [--repo=<repo>] [--type=<t>] [--mode=<m>] [--limit=N] [--json]: the
# search verb: the shared flags in the --flag=value form only, then the entity engine over
# the materialized corpus (or one repo's docs). The docs search answers exact alone, the
# storage contract's one mode: a direct call naming another mode refuses
# naming exact, while under the ctx search fan-out (CTX_SEARCH_FANOUT=1) it falls back to
# exact, which its answer's mode says; a type the module does not hold refuses on a direct
# call and answers zero hits under the fan-out. Zero hits is an answer, rc 0.
docs_search() {
  ds_q=""; ds_qset=0; ds_repo=""; ds_type=""; ds_mode=exact; ds_limit=20; ds_json=0
  for ds_a in "$@"; do
    case "$ds_a" in
      --repo=*) ds_repo=${ds_a#--repo=} ;;
      --type=*) ds_type=${ds_a#--type=} ;;
      --mode=*) ds_mode=${ds_a#--mode=} ;;
      --limit=*) ds_limit=${ds_a#--limit=} ;;
      --json) ds_json=1 ;;
      -*) docs_search_refuse "unknown option '$ds_a' (the --flag=value forms: --repo=, --type=, --mode=, --limit=, and --json)"; return 1 ;;
      *)
        if [ "$ds_qset" -eq 1 ]; then docs_search_refuse "unexpected argument '$ds_a' (one query)"; return 1; fi
        ds_q=$ds_a; ds_qset=1
        ;;
    esac
  done
  if [ "$ds_qset" -eq 0 ]; then
    echo "Usage: ctx docs search \"<term>\" [--repo=<repo>] [--type=<type>] [--mode=exact] [--limit=N] [--json]" >&2
    return 1
  fi
  ds_cr=$(printf '\r')
  case "$ds_q" in *"$ds_cr"*) docs_search_refuse "a carriage return in the query"; return 1 ;; esac
  case "$ds_q" in *"
"*) docs_search_refuse "a newline in the query (one line)"; return 1 ;; esac
  case "$ds_q" in *[![:space:]]*) ;; *) docs_search_refuse "empty query"; return 1 ;; esac
  case "$ds_limit" in ""|*[!0-9]*|0*) docs_search_refuse "--limit takes a positive whole number: '$ds_limit'"; return 1 ;; esac
  ds_none=0
  case "$ds_type" in
    ""|rule|responsibility|contract|pitfall|caveat|entry|doc) ;;
    *)
      if [ "${CTX_SEARCH_FANOUT:-}" = 1 ]; then ds_none=1
      else docs_search_refuse "unknown type '$ds_type' (rule, responsibility, contract, pitfall, caveat, entry, doc)"; return 1
      fi
      ;;
  esac
  case "$ds_mode" in
    exact) ;;
    ""|[!a-z]*|*[!a-z0-9_-]*) docs_search_refuse "malformed mode '$ds_mode'"; return 1 ;;
    *)
      if [ "${CTX_SEARCH_FANOUT:-}" = 1 ]; then ds_mode=exact
      else
        printf "%s: mode '%s' cannot be answered by the docs search; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n" "$DOCS_VERB" "$ds_mode" >&2
        return 1
      fi
      ;;
  esac
  if [ -n "$ds_repo" ] && ! docs_key_valid "$ds_repo"; then docs_search_refuse "malformed repo: $ds_repo"; return 1; fi
  docs_template || return 2
  if docs_corpus "$ds_repo"; then
    :
  else
    ds_rc=$?
    case "$DOCS_ERR" in
      repo) printf '%s: no such repo: %s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$ds_repo" >&2; return 1 ;;
      empty) ds_none=1 ;;
      *) return "$ds_rc" ;;
    esac
  fi
  set --
  if [ "$ds_none" -eq 0 ]; then
    while IFS= read -r ds_p; do
      set -- "$@" "$ds_p"
    done < "$DOCS_PATHS"
  fi
  DE_MODE=search DE_QUERY=$ds_q DE_TYPE=$ds_type DE_LIMIT=$ds_limit DE_JSON=$ds_json DE_MODULE=$DOCS_MODULE
  export DE_MODE DE_QUERY DE_TYPE DE_LIMIT DE_JSON DE_MODULE
  if [ "$#" -eq 0 ]; then
    awk -f "$DOCS_DIR/docs-entity.awk" part=1 "$DOCS_TEMPLATE" part=2 /dev/null
  else
    docs_engine_run awk -f "$DOCS_DIR/docs-entity.awk" part=1 "$DOCS_TEMPLATE" part=2 "$@"
  fi
}

# docs_remove_doc <repo> <slug>: one conditioned ctx _data delete of the doc, retried
# bounded on a conflict; a dry run prints the verb's line and the stored doc whole, then
# writes nothing
docs_remove_doc() {
  docs_keys_ok "$1" "$2" || return 1
  docs_require || return 2
  docs_scratch || return 2
  dx_try=0
  while :; do
    dx_try=$((dx_try + 1))
    docs_remove_attempt "$@"
    dx_rc=$?
    case "$dx_rc" in
      75)
        if [ "$dx_try" -ge "$DOCS_RETRIES" ]; then
          printf '%s: the corpus kept changing; retry (ERR_CONFLICT)\n' "$DOCS_VERB" >&2
          return 1
        fi
        ;;
      *) return "$dx_rc" ;;
    esac
  done
}

docs_remove_attempt() {
  dx_repo=$1
  dx_slug=$2
  dx_key="$dx_repo/$dx_slug"
  docs_repo_read "$dx_repo" || return $?
  if ! grep -qxF -- "$dx_key" "$DOCS_SCRATCH/repo.keys"; then
    printf '%s: no such doc: %s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$dx_key" >&2
    return 1
  fi
  if [ "$DOCS_DRY" -eq 1 ]; then
    printf 'docs remove: %s removed\n' "$dx_key"
    cat "$DOCS_WTREE/docs/$dx_key.md"
    printf '%s: dry run, nothing written\n' "$DOCS_VERB"
    return 0
  fi
  docs_delete_one "$dx_key" "$(docs_fp "$dx_key")" || return $?
  printf 'docs remove: %s removed\n' "$dx_key"
  return 0
}

# docs_multi <op> [<repo> [<slug>]]: the multi-doc pipeline (replace, ids). Every doc of the
# scope is edited from the docs and fingerprints read, the counts checked (replace: the total
# must equal --count, else each doc's count is printed and nothing written), every touched
# repo audited in its tree, then one conditioned batch putting every doc of every touched
# repo is committed; a conflict or a repo key set changed since the read retries the whole
# attempt, bounded. Nothing lands on a refusal and no lock is held across calls.
docs_multi() {
  docs_require || return 2
  docs_scratch || return 2
  docs_template || return 2
  dm_try=0
  while :; do
    dm_try=$((dm_try + 1))
    docs_multi_attempt "$@"
    dm_rc=$?
    case "$dm_rc" in
      75)
        if [ "$dm_try" -ge "$DOCS_RETRIES" ]; then
          printf '%s: the corpus kept changing; retry (ERR_CONFLICT)\n' "$DOCS_VERB" >&2
          return 1
        fi
        ;;
      *) return "$dm_rc" ;;
    esac
  done
}

docs_multi_attempt() {
  dm_op=$1
  shift
  dm_repo=""
  dm_slug=""
  if [ "$#" -ge 1 ] && [ -n "${1:-}" ]; then dm_repo=$1; fi
  if [ "$#" -ge 2 ] && [ -n "${2:-}" ]; then dm_slug=$2; fi
  docs_list_all || return $?
  DOCS_KEYS=$DOCS_ALL
  if [ -n "$dm_repo" ]; then
    docs_key_valid "$dm_repo" || { printf '%s: malformed repo: %s (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$dm_repo" >&2; return 1; }
    if ! docs_select "$dm_repo"; then
      printf '%s: no such repo: %s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$dm_repo" >&2
      return 1
    fi
  fi
  if [ -n "$dm_slug" ]; then
    docs_key_valid "$dm_slug" || { printf '%s: malformed slug: %s (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$dm_slug" >&2; return 1; }
    if ! printf '%s\n' "$DOCS_KEYS" | grep -qxF -- "$dm_repo/$dm_slug"; then
      printf '%s: no such doc: %s/%s (ERR_ENTITY_NOT_FOUND)\n' "$DOCS_VERB" "$dm_repo" "$dm_slug" >&2
      return 1
    fi
    DOCS_KEYS="$dm_repo/$dm_slug"
  fi
  if [ -z "$DOCS_KEYS" ]; then
    printf '%s: the corpus is empty\n' "$DOCS_VERB" >&2
    return 1
  fi
  dm_tab=$(printf '\t')
  : > "$DOCS_SCRATCH/counts"
  : > "$DOCS_SCRATCH/notes"
  : > "$DOCS_SCRATCH/repos"
  : > "$DOCS_SCRATCH/touched"
  DOCS_WIRE="$DOCS_SCRATCH/wire"
  : > "$DOCS_WIRE"
  DOCS_PLAN="$DOCS_SCRATCH/plan"
  dm_total=0
  dm_n=0
  # the repos this scope names, in corpus order
  printf '%s\n' "$DOCS_KEYS" | awk -F/ '{ print $1 }' | awk '!seen[$0]++' > "$DOCS_SCRATCH/repos"
  while IFS= read -r dm_r; do
    [ -n "$dm_r" ] || continue
    dm_n=$((dm_n + 1))
    docs_repo_read "$dm_r" || return $?
    cp "$DOCS_SCRATCH/repo.keys" "$DOCS_SCRATCH/keys.$dm_n"
    cp "$DOCS_WFPS" "$DOCS_SCRATCH/fps.$dm_n"
    : > "$DOCS_PLAN"
    : > "$DOCS_SCRATCH/new.repo"
    dm_changed=0
    while IFS= read -r dm_k; do
      [ -n "$dm_k" ] || continue
      case "$dm_k" in "$dm_r"/*) ;; *) continue ;; esac
      dm_i=$((dm_i + 1))
      dm_old="$DOCS_WTREE/docs/$dm_k.md"
      dm_new="$DOCS_SCRATCH/m$dm_i.new"
      docs_engine "$dm_op" "$dm_r" "${dm_k#*/}" "$dm_old" "$dm_new" || return $?
      dm_c=$(awk 'NR == 1 { print $NF + 0; exit }' "$dm_new.note")
      dm_total=$((dm_total + dm_c))
      if [ "$dm_c" -gt 0 ]; then
        printf '%s\t%s\t%s\n' "$dm_k" "$dm_c" "$dm_i" >> "$DOCS_SCRATCH/counts"
        printf '%s\n' "$dm_k" >> "$DOCS_SCRATCH/new.repo"
        dm_changed=1
      fi
    done <<EOF
$DOCS_KEYS
EOF
    if [ "$dm_changed" -eq 1 ]; then
      printf '%s\n' "$dm_r" >> "$DOCS_SCRATCH/touched"
      while IFS= read -r dm_k; do
        [ -n "$dm_k" ] || continue
        dm_idx=$(awk -F '\t' -v k="$dm_k" '$1 == k { print $3; exit }' "$DOCS_SCRATCH/counts")
        dm_new="$DOCS_SCRATCH/m$dm_idx.new"
        cp "$dm_new" "$DOCS_WTREE/docs/$dm_k.md" || return 2
      done < "$DOCS_SCRATCH/new.repo"
      docs_grammar_check "$dm_r" || return 1
      # this repo's plan, while its tree and fingerprints are in place
      while IFS= read -r dm_k; do
        [ -n "$dm_k" ] || continue
        docs_plan_put "$dm_k" "$(docs_fp "$dm_k")" "$DOCS_WTREE/docs/$dm_k.md"
      done < "$DOCS_SCRATCH/keys.$dm_n"
      docs_encode_plan "$DOCS_PLAN" || return $?
    fi
  done < "$DOCS_SCRATCH/repos"
  if [ "$dm_op" = replace ] && [ "$dm_total" -ne "$DOCS_COUNT" ]; then
    awk -F '\t' '{ print "  " $1 ": " $2 }' "$DOCS_SCRATCH/counts" >&2
    printf '%s: %s occurrences in scope, --count says %s; nothing written (ERR_INVALID_ARGUMENT)\n' "$DOCS_VERB" "$dm_total" "$DOCS_COUNT" >&2
    return 1
  fi
  dm_docs=$(awk 'END { print NR }' "$DOCS_SCRATCH/counts")
  if [ "$DOCS_DRY" -eq 1 ]; then
    while IFS=$dm_tab read -r dm_k dm_c dm_idx; do
      [ -n "$dm_k" ] || continue
      docs_say "${dm_k%/*}" "${dm_k#*/}" "$DOCS_SCRATCH/m$dm_idx.new.note"
    done < "$DOCS_SCRATCH/counts"
    printf '%s: dry run: %s in %s docs, nothing written\n' "$DOCS_VERB" "$dm_total" "$dm_docs"
    return 0
  fi
  if [ "$dm_docs" -eq 0 ]; then
    case "$dm_op" in
      replace) printf '%s: %s replaced in 0 docs\n' "${DOCS_VERB#ctx }" "$dm_total" ;;
      ids) printf '%s: %s entries keyed\n' "${DOCS_VERB#ctx }" "$dm_total" ;;
    esac
    return 0
  fi
  # every touched repo's key set must be the one read
  dm_n=0
  while IFS= read -r dm_r; do
    [ -n "$dm_r" ] || continue
    dm_n=$((dm_n + 1))
    grep -qxF -- "$dm_r" "$DOCS_SCRATCH/touched" || continue
    if ! docs_repo_list "$dm_r" > "$DOCS_SCRATCH/keys.now"; then
      return 2
    fi
    if ! cmp -s "$DOCS_SCRATCH/keys.$dm_n" "$DOCS_SCRATCH/keys.now"; then
      return 75
    fi
  done < "$DOCS_SCRATCH/repos"
  docs_commit_wire
  dm_rc=$?
  if [ "$dm_rc" -eq 76 ]; then
    printf '%s: a doc was created while the batch was forming; retry (ERR_CONFLICT)\n' "$DOCS_VERB" >&2
    return 1
  fi
  [ "$dm_rc" -eq 0 ] || return "$dm_rc"
  while IFS=$dm_tab read -r dm_k dm_c dm_idx; do
    [ -n "$dm_k" ] || continue
    docs_say "${dm_k%/*}" "${dm_k#*/}" "$DOCS_SCRATCH/m$dm_idx.new.note" | awk 'NR == 1'
  done < "$DOCS_SCRATCH/counts"
  case "$dm_op" in
    replace) printf '%s: %s replaced in %s docs\n' "${DOCS_VERB#ctx }" "$dm_total" "$dm_docs" ;;
    ids) printf '%s: %s entries keyed\n' "${DOCS_VERB#ctx }" "$dm_total" ;;
  esac
  return 0
}
