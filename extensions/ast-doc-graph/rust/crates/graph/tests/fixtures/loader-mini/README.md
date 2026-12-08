# The phase 3 loader reference

The oracle for the loader's full mini-repository run: the shell pipeline at
1dcd1152 over `extensions/ast-doc-graph/tests/fixtures/mini-repo`, walk mode,
frozen before the 1.8.0 cutover. The files are the shell extractors' JSONL plus
the full edge list and the indexed-file hashes exported from the shell loader's
SQLite database, never hand-written. The shell engine and its SQLite store
retired with the cutover; the files here are the frozen parity reference, and
the port's own tests (loader.rs) read them.

The counts at this HEAD: 6 symbols; 21 edges (CALLS 5, DEFINES 7, COVERS 6,
GOVERNS 2, WARNS 1); 1 doc, 2 rules, 1 pitfall; 4 indexed files.
