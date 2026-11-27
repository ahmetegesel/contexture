# location.sh: the fixture driver's one place reader, sourced by the driver and by its
# lifecycle hooks (prepare, finish, cleanup), so all of them read one place. The fixture is a
# test double of the posix driver: every namespace's declared root (and fallback root) is kept
# below its place, a folder relative to the workspace root: the configuration's storage.root,
# else .contexture/fixture. No environment variable moves the place, so an ordinary write
# never lands where the configuration does not name it.

# fx_workspace: the nearest folder above the working folder holding a drawer, else the working
# folder
fx_workspace() {
  fw_curr=$PWD
  while [ -n "$fw_curr" ] && [ "$fw_curr" != "/" ]; do
    if [ -d "$fw_curr/.contexture" ]; then
      printf '%s\n' "$fw_curr"
      return 0
    fi
    fw_curr=${fw_curr%/*}
  done
  printf '%s\n' "$PWD"
}

# fx_place <workspace root>: the place, relative to the workspace root, with no trailing slash;
# rc 1 when the configured value is absolute or holds a . or .. segment, since the place must
# lie inside the workspace
fx_place() {
  fp_v=""
  if [ -f "$1/.contexture/config" ]; then
    fp_v=$(LC_ALL=C awk '
      {
        line = $0
        sub(/\r$/, "", line)
        if (line ~ /^[ \t]*$/ || line ~ /^[ \t]*#/) next
        if (!match(line, /[:=]/)) next
        k = substr(line, 1, RSTART - 1)
        gsub(/^[ \t]+|[ \t]+$/, "", k)
        if (k != "storage.root") next
        v = substr(line, RSTART + 1)
        sub(/^[ \t]+/, "", v)
        if (substr(v, 1, 1) == "\"" || substr(v, 1, 1) == "'"'"'") {
          q = substr(v, 1, 1)
          v = substr(v, 2)
          p = index(v, q)
          if (p > 0) v = substr(v, 1, p - 1)
        } else {
          p = index(v, "#")
          if (p > 0) v = substr(v, 1, p - 1)
          sub(/[ \t]+$/, "", v)
        }
        if (v != "") { print v; exit 0 }
      }' "$1/.contexture/config" 2>/dev/null)
  fi
  [ -n "$fp_v" ] || fp_v=.contexture/fixture
  while :; do
    case "$fp_v" in */) fp_v=${fp_v%/} ;; *) break ;; esac
  done
  case "/$fp_v/" in
    //*|*/../*|*/./*) return 1 ;;
  esac
  [ -n "$fp_v" ] || return 1
  printf '%s\n' "$fp_v"
}
