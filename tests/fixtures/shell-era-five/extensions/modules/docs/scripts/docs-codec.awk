# docs-codec.awk: the docs module's own answer decoder and encoder for the private data
# doorway. The extension carries it so the corpus path needs no storage core decoder: the
# scan and list answers arrive as JSON, the scan's values as base64, and a conditioned
# batch is written back with base64 values. Run under LC_ALL=C, so a byte is one character.
#
# Modes (mode= in the environment):
#   items        the scan answer on stdin -> one key<TAB>base64 value per line
#   keys         the list answer on stdin -> one key per line
#   decode       key<TAB>base64 lines on stdin -> the bytes at $DOCS_MOUNT/docs/<key>.md
#   field        one JSON line on stdin -> the named string field's value (DOCS_FIELD)
#   fingerprints one JSON line per key on stdin -> key<TAB>fingerprint (absent kept)
#   batch        a plan file ($DOCS_PLAN: op<TAB>key<TAB>condition<TAB>path) -> the
#                storage batch wire on stdout, each put's value encoded
#
# The answers it reads are the storage layer's fixed shapes: a key holds no quote,
# backslash, or control character (the key rule refuses them), and a base64 value holds
# none either, so a single pass over the quoted fields is exact.

BEGIN {
  B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
  for (i = 0; i < 256; i++) ORD[sprintf("%c", i)] = i
  for (i = 1; i <= 64; i++) VAL[substr(B64, i, 1)] = i - 1
  MD = mode
  if (MD != "items" && MD != "keys" && MD != "decode" && MD != "field" && MD != "fingerprints" && MD != "batch") exit 2
}

# b64enc_out: the bytes of s as base64 on stdout, no line breaks, in bounded chunks so a
# large doc costs no growing string
function b64enc_out(s,   n, i, c1, c2, c3, chunk) {
  n = split(s, CH, ""); chunk = ""
  for (i = 1; i <= n; i += 3) {
    c1 = ORD[CH[i]]
    c2 = (i + 1 <= n) ? ORD[CH[i + 1]] : 0
    c3 = (i + 2 <= n) ? ORD[CH[i + 2]] : 0
    chunk = chunk substr(B64, int(c1 / 4) + 1, 1) \
                  substr(B64, (c1 % 4) * 16 + int(c2 / 16) + 1, 1)
    chunk = chunk ((i + 1 <= n) ? substr(B64, (c2 % 16) * 4 + int(c3 / 64) + 1, 1) : "=")
    chunk = chunk ((i + 2 <= n) ? substr(B64, (c3 % 64) + 1, 1) : "=")
    if (length(chunk) >= 240) { printf "%s", chunk; chunk = "" }
  }
  if (chunk != "") printf "%s", chunk
}

# b64dec_out: the bytes a base64 string names, written to path in bounded chunks
function b64dec_out(s, path,   n, i, ch3, ch4, c1, c2, c3, c4, chunk) {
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

# slurp: a file whole, newlines kept, read with a record separator no doc holds
function slurp(path,   save, data) {
  save = RS; RS = "\001"; data = ""
  if ((getline data < path) < 0) data = ""
  close(path); RS = save
  return data
}

# jstr: the value of "<name>":"..." in s, the fixed escapes decoded and an escaped quote
# never taken for the closing one (a root may hold a double quote)
function jstr(s, name,   p, r, i, c, v) {
  p = index(s, "\"" name "\":\"")
  if (p == 0) return ""
  r = substr(s, p + length(name) + 4)
  v = ""
  for (i = 1; i <= length(r); i++) {
    c = substr(r, i, 1)
    if (c == "\"") break
    if (c != "\\") { v = v c; continue }
    i++
    c = substr(r, i, 1)
    if (c == "n") v = v "\n"
    else if (c == "t") v = v "\t"
    else if (c == "r") v = v "\r"
    else if (c == "b") v = v "\b"
    else if (c == "f") v = v "\f"
    else v = v c
  }
  return v
}

MD == "items" {
  s = $0
  while ((p = index(s, "{\"key\":\"")) > 0) {
    s = substr(s, p + 8)
    q = index(s, "\""); key = substr(s, 1, q - 1); s = substr(s, q + 1)
    p = index(s, "\"value_b64\":\"")
    if (p == 0) continue
    s = substr(s, p + 13)
    q = index(s, "\"")
    print key "\t" substr(s, 1, q - 1)
  }
  next
}

MD == "keys" {
  s = $0
  p = index(s, "\"keys\":[")
  if (p == 0) exit 1
  s = substr(s, p + 8)
  while (match(s, /"[^"]*"/)) {
    print substr(s, RSTART + 1, RLENGTH - 2)
    s = substr(s, RSTART + RLENGTH)
  }
  next
}

MD == "decode" {
  t = index($0, "\t")
  if (t == 0) next
  key = substr($0, 1, t - 1)
  b = substr($0, t + 1)
  if (key == "") next
  b64dec_out(b, mount "/docs/" key ".md")
  next
}

MD == "field" {
  print jstr($0, field)
  next
}

MD == "fingerprints" {
  s = $0
  p = index(s, "{\"key\":\"")
  if (p == 0) next
  s = substr(s, p + 8)
  q = index(s, "\""); key = substr(s, 1, q - 1)
  print key "\t" jstr(s, "fingerprint")
  next
}

END {
  if (MD != "batch") exit 0
  plan = batch_plan
  while ((getline line < plan) > 0) {
    t1 = index(line, "\t"); op = substr(line, 1, t1 - 1); r1 = substr(line, t1 + 1)
    t2 = index(r1, "\t"); key = substr(r1, 1, t2 - 1); r2 = substr(r1, t2 + 1)
    t3 = index(r2, "\t"); cond = substr(r2, 1, t3 - 1); path = substr(r2, t3 + 1)
    printf "action=%s\nkey=%s\nif-match=%s\n", op, key, cond
    if (op == "put") {
      printf "value_b64="
      b64enc_out(slurp(path))
      printf "\n"
    }
  }
  close(plan)
  exit 0
}
