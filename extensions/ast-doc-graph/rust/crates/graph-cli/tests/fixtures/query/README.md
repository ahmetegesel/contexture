# The phase 4 query goldens
#
# Every `.out`/`.rc` pair is the shell `graph-query` at 2a08c17f answering the
# same command over the same rows, captured under `.contexture/tmp/graph-phase-4`
# from a SQLite database seeded out of the frozen fixtures:
#
#   mini   `extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/loader-mini/*.jsonl`, the shell
#          loader's mini-repository reference (6 symbols, 21 edges, 1 doc,
#          2 rules, 1 pitfall).
#   corpus `.../fixtures/reference/{symbols,edges}.jsonl`, the 61-file
#          reference (380 symbols, 1,309 edges), no docs side.
#
# The set is the phase's full oracle proof: all 39 cases (24 mini, 15 corpus)
# plus the phase 4 review's operator case (a mini query whose uppercase AND
# makes the shell's prefix query an FTS5 syntax error, so it answers from the
# whole-query phrase), 25 mini and 15 corpus. The only edit is the stats
# DATABASE line, replaced with `<store>` so the golden does not carry the
# oracle's scratch path. The tests run the Rust query verb over the JSON store
# the Rust loader writes and compare byte for byte, including the search order
# and scores: the port reproduces FTS5's BM25 with the 1e-6
# inverse-document-frequency floor, and the shell's inert OR retry means the
# symbol scan is AND only.
#
# The shell command per case was:
#   graph-query <args> --db <db> --no-sync
# and the Rust command is:
#   ast-doc-graph query <args> --db <store> --no-sync
