# idea.awk: the ideas module's private record reader and doorway answer decoder (no summary
# line; the ideas worker runs it, never ctx). A record is the unit record dialect the storage
# layer's field validator writes: a line field NAME: "value" (the payload escape: backslash,
# newline, tab, carriage return), a list one such line per item, a block NAME :: with its body
# indented two spaces. The record comes on stdin; the environment selects the work:
#
#   REC_MODE=unesc                       the one input line unescaped, with no newline added
#   REC_MODE=values  REC_ARG=<field>     each value of the field unescaped, one per line
#   REC_MODE=text    REC_ARG=<id>        one line: the id, then each line field and its
#                                        values, block fields left out
#   REC_MODE=json    REC_ARG=<names>     the record as one JSON object, the named fields
#                                        always lists, any other field a list when repeated
#   REC_MODE=fields                      the doorway's fields answer as one field line each
#   REC_MODE=effective REC_DECL=<file>   the record with the declaration's static defaults
#                                        filled and its declared fields first
#   REC_MODE=scan    REC_OUT=<folder>    the scan answer's items decoded: each value written
#                                        to <folder>/r.<n>, one "<n><TAB><key>" line each
#   REC_MODE=rows                        the doorway's search answer mapped to the shared
#                                        search rows: ROWS_OWNER, ROWS_CONTAINER, and
#                                        ROWS_TYPE name them, ROWS_LIMIT rows shown,
#                                        ROWS_QUERY echoed, ROWS_FORMAT json or text
#
# BWK awk, mawk, gawk, and busybox awk: every escape is written by concatenation, never by a
# sub or gsub replacement.

function unesc(s,    out, i, n, c, d) {
  out = ""
  n = length(s)
  for (i = 1; i <= n; i++) {
    c = substr(s, i, 1)
    if (c == "\\" && i < n) {
      d = substr(s, i + 1, 1)
      if (d == "\\") { out = out "\\"; i++; continue }
      if (d == "n") { out = out "\n"; i++; continue }
      if (d == "t") { out = out "\t"; i++; continue }
      if (d == "r") { out = out "\r"; i++; continue }
    }
    out = out c
  }
  return out
}

function resc(s,    out, i, n, c) {
  out = ""
  n = length(s)
  for (i = 1; i <= n; i++) {
    c = substr(s, i, 1)
    if (c == "\\") out = out "\\" "\\"
    else if (c == "\n") out = out "\\" "n"
    else if (c == "\t") out = out "\\" "t"
    else if (c == "\r") out = out "\\" "r"
    else out = out c
  }
  return out
}

function jesc(s,    out, i, n, c) {
  if (!JT) { for (i = 1; i < 32; i++) JORD[sprintf("%c", i)] = i; JT = 1 }
  out = ""
  n = length(s)
  for (i = 1; i <= n; i++) {
    c = substr(s, i, 1)
    if (c == "\\") out = out "\\" "\\"
    else if (c == "\"") out = out "\\" "\""
    else if (c == "\n") out = out "\\" "n"
    else if (c == "\t") out = out "\\" "t"
    else if (c == "\r") out = out "\\" "r"
    else if (c in JORD) out = out sprintf("\\u%04x", JORD[c])
    else out = out c
  }
  return "\"" out "\""
}

# jdecode: the JSON string starting after its opening quote; JUSED is the characters consumed
# up to and including the closing quote. The storage layer's jesc escapes backslash, quote,
# newline, tab, carriage return, and a control byte as \u00xx.
function jdecode(r,    out, i, n, c, d, h) {
  out = ""
  n = length(r)
  for (i = 1; i <= n; i++) {
    c = substr(r, i, 1)
    if (c == "\"") { JUSED = i; return out }
    if (c != "\\") { out = out c; continue }
    i++
    c = substr(r, i, 1)
    if (c == "n") out = out "\n"
    else if (c == "t") out = out "\t"
    else if (c == "r") out = out "\r"
    else if (c == "b") out = out sprintf("%c", 8)
    else if (c == "f") out = out sprintf("%c", 12)
    else if (c == "u") {
      h = 0
      for (d = 1; d <= 4; d++) { i++; h = h * 16 + HEX[substr(r, i, 1)] }
      out = out sprintf("%c", h)
    }
    else out = out c
  }
  JUSED = n
  return out
}

# jfield: the value of "<name>":"..." in s, "" when absent
function jfield(s, name,    p) {
  p = index(s, "\"" name "\":\"")
  if (p == 0) return ""
  return jdecode(substr(s, p + length(name) + 4))
}

# jarray: the quoted strings of "<name>":[...] in s, into A, the count returned
function jarray(s, name, A,    p, r, i, v, n) {
  p = index(s, "\"" name "\":[")
  if (p == 0) return 0
  r = substr(s, p + length(name) + 4)
  n = 0
  while (length(r) > 0) {
    while (length(r) > 0 && substr(r, 1, 1) != "\"") {
      if (substr(r, 1, 1) == "]") return n
      r = substr(r, 2)
    }
    if (length(r) == 0) return n
    v = jdecode(substr(r, 2))
    r = substr(r, 2 + JUSED)
    A[++n] = v
  }
  return n
}

function named(n) { return n != "" && index(" " NAMES " ", " " n " ") > 0 }

function emit_field(f,    j) {
  if (KIND[f] == "block") {
    print f " ::"
    for (j = 1; j <= BN[f]; j++) print "  " BL[f, j]
  } else {
    for (j = 1; j <= N[f]; j++) print f ": \"" resc(V[f, j]) "\""
  }
}

function read_decl(path,    l, c, name, p, d) {
  while ((getline l < path) > 0) {
    c = index(l, ":")
    if (c < 2) continue
    name = substr(l, 1, c - 1)
    DECL[++DN] = name
    DECL_SET[name] = 1
    p = index(l, " default ")
    if (p > 0) {
      d = substr(l, p + 9)
      if (d != "today") DEF[name] = d
    }
  }
  close(path)
}

function b64dec_out(s, path,    n, i, ch3, ch4, c1, c2, c3, c4, chunk) {
  n = split(s, CH, ""); chunk = ""
  for (i = 1; i <= n; i += 4) {
    ch3 = CH[i + 2]; ch4 = CH[i + 3]
    c1 = VAL[CH[i]]; c2 = VAL[CH[i + 1]]
    c3 = (ch3 == "=" || ch3 == "") ? 0 : VAL[ch3]
    c4 = (ch4 == "=" || ch4 == "") ? 0 : VAL[ch4]
    chunk = chunk sprintf("%c", c1 * 4 + int(c2 / 16))
    if (ch3 != "=" && ch3 != "") chunk = chunk sprintf("%c", (c2 % 16) * 16 + int(c3 / 4))
    if (ch4 != "=" && ch4 != "") chunk = chunk sprintf("%c", (c3 % 4) * 64 + c4)
    if (length(chunk) >= 240) { printf "%s", chunk > path; chunk = "" }
  }
  if (chunk != "") printf "%s", chunk > path
  close(path)
}

function scan_line(s,    p, q, key, b) {
  while ((p = index(s, "{\"key\":\"")) > 0) {
    s = substr(s, p + 8)
    q = index(s, "\""); key = substr(s, 1, q - 1); s = substr(s, q + 1)
    p = index(s, "\"value_b64\":\"")
    if (p == 0) continue
    s = substr(s, p + 13)
    q = index(s, "\""); b = substr(s, 1, q - 1); s = substr(s, q + 1)
    SN++
    b64dec_out(b, OUT "/r." SN)
    print SN "\t" key
  }
}

function rows_json(s,    p, r, key, snip, total, shown, out, lim, json, own, con, typ, i) {
  lim = ENVIRON["ROWS_LIMIT"] + 0
  json = (ENVIRON["ROWS_FORMAT"] == "json")
  own = ENVIRON["ROWS_OWNER"]
  con = ENVIRON["ROWS_CONTAINER"]
  typ = ENVIRON["ROWS_TYPE"]
  total = 0
  p = index(s, "\"total_matches\":")
  if (p > 0) {
    r = substr(s, p + 16); total = r + 0
  }
  p = index(s, "\"results\":[")
  r = (p > 0) ? substr(s, p + 11) : ""
  shown = 0; out = ""
  while ((p = index(r, "{\"key\":\"")) > 0) {
    r = substr(r, p + 8)
    key = jdecode(r)
    r = substr(r, 1 + JUSED)
    p = index(r, "\"snippet\":\"")
    if (p == 0) break
    snip = jdecode(substr(r, p + 11))
    sub(/^ +/, "", snip)
    r = substr(r, p + 11 + JUSED)
    p = index(r, "}")
    if (p > 0) r = substr(r, p + 1)
    if (index(key, "/")) continue
    if (shown >= lim) continue
    shown++
    if (json) out = out (shown > 1 ? "," : "") "{\"module\":" jesc(own) ",\"container\":" jesc(con) ",\"type\":" jesc(typ) ",\"id\":" jesc(key) ",\"address\":" jesc(own "#" key) ",\"snippet\":" jesc(snip) ",\"read\":" jesc("ctx " own " get " key) "}"
    else out = out "  " typ " " own "#" key ": " snip "\n"
  }
  if (json) { printf "{\"query\":%s,\"mode\":\"exact\",\"total\":%d,\"rows\":[%s]}\n", jesc(ENVIRON["ROWS_QUERY"]), total, out; return }
  printf "search \"%s\": %d %s, %d shown\n%s", ENVIRON["ROWS_QUERY"], total, (total == 1 ? "match" : "matches"), shown, out
  print "read one: ctx " own " get <id> (the address after " own "#)"
}

BEGIN {
  MODE = ENVIRON["REC_MODE"]
  NAMES = ENVIRON["REC_ARG"]
  OUT = ENVIRON["REC_OUT"]
  BL[0, 0] = ""
  cur = ""
  nf = 0
  for (i = 0; i < 256; i++) ORD[sprintf("%c", i)] = i
  B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
  for (i = 1; i <= 64; i++) VAL[substr(B64, i, 1)] = i - 1
  for (i = 0; i < 10; i++) HEX[i] = i
  for (i = 0; i < 6; i++) { HEX[sprintf("%c", 97 + i)] = 10 + i; HEX[sprintf("%c", 65 + i)] = 10 + i }
  if (MODE == "effective") read_decl(ENVIRON["REC_DECL"])
}

{
  if (MODE == "unesc") { printf "%s", unesc($0); next }
  if (MODE == "fields") { FIELDS_JSON = FIELDS_JSON $0; next }
  if (MODE == "rows") { rows_json($0); next }
  if (MODE == "scan") { scan_line($0); next }
  line = $0
  if (cur != "" && substr(line, 1, 2) == "  ") {
    BN[cur]++
    BL[cur, BN[cur]] = substr(line, 3)
    BODY[cur] = (BN[cur] > 1 ? BODY[cur] "\n" : "") substr(line, 3)
    next
  }
  if (line ~ /^[a-z][a-z0-9_-]* ::$/) {
    cur = substr(line, 1, length(line) - 3)
    if (!(cur in KIND)) { ORD[++nf] = cur; KIND[cur] = "block"; BODY[cur] = ""; BN[cur] = 0 }
    next
  }
  cur = ""
  c = index(line, ": \"")
  if (c < 2) next
  field = substr(line, 1, c - 1)
  if (!(field in KIND)) { ORD[++nf] = field; KIND[field] = "line"; N[field] = 0 }
  V[field, ++N[field]] = unesc(substr(line, c + 3, length(line) - c - 3))
}

END {
  if (MODE == "unesc") exit 0
  if (MODE == "rows" || MODE == "scan") exit 0
  if (MODE == "fields") {
    n = jarray(FIELDS_JSON, "fields", FL)
    for (i = 1; i <= n; i++) print FL[i]
    exit 0
  }
  if (MODE == "values") {
    f = NAMES
    if (KIND[f] == "block") { if (BN[f] > 0) print BODY[f] }
    else for (j = 1; j <= N[f]; j++) print V[f, j]
    exit 0
  }
  if (MODE == "effective") {
    for (k = 1; k <= DN; k++) {
      f = DECL[k]
      if (KIND[f] != "") emit_field(f)
      else if (f in DEF) print f ": \"" resc(DEF[f]) "\""
    }
    for (k = 1; k <= nf; k++) {
      f = ORD[k]
      if (!(f in DECL_SET)) emit_field(f)
    }
    exit 0
  }
  if (MODE == "json") {
    out = ""
    for (k = 1; k <= nf; k++) {
      f = ORD[k]
      out = out (out == "" ? "" : ",") jesc(f) ":"
      if (KIND[f] == "block") out = out jesc(BODY[f])
      else if (named(f) || N[f] > 1) {
        item = ""
        for (j = 1; j <= N[f]; j++) item = item (j > 1 ? "," : "") jesc(V[f, j])
        out = out "[" item "]"
      } else out = out jesc(V[f, 1])
    }
    printf "{%s}", out
    exit 0
  }
  if (MODE == "text") {
    out = NAMES
    for (k = 1; k <= nf; k++) {
      f = ORD[k]
      if (KIND[f] == "block") continue
      item = ""
      for (j = 1; j <= N[f]; j++) item = item (j > 1 ? ", " : "") V[f, j]
      out = out " | " f ": " item
    }
    print out
    exit 0
  }
  printf "idea.awk: error: unknown mode '%s' (ERR_INVALID_ARGUMENT)\n", MODE > "/dev/stderr"
  exit 1
}
