# ast-doc-graph: the AST and documentation graph extension

The ast-doc-graph extension connects code syntax and documentation: it extracts
TypeScript AST symbols and call graphs, parses docs-discipline rules and
pitfalls, links them into one graph, and answers symbol, caller, callee, search,
rule, pitfall, and stats queries over it. One prebuilt Rust binary does the
whole job, so a host needs no bash, no sqlite3, and no TypeScript toolchain.

Two ctx verbs drive it: `ctx ast-doc-graph index` builds or updates the graph,
and `ctx ast-doc-graph query` reads it.

## What it is

The graph has two sides that share one store. The code side parses TypeScript
with oxc 0.120.0 pinned exactly: functions, methods, classes, object members,
signatures, docstrings, and call edges. The docs side parses the docs-discipline
corpus: units, contract rules, pitfalls, and their evidence. The loader derives
three semantic edge kinds from the evidence and the units' source globs:
`GOVERNS` (a rule to the symbols it governs), `WARNS` (a pitfall to the symbols
it warns about), and `COVERS` (a unit to the files and symbols its sources
cover), beside the raw `CALLS` and `DEFINES` edges. A query then walks the graph
instead of a grep sweep.

| piece | what it is |
|---|---|
| `manifest` | the extension declaration: one module part and the six platform binary lines |
| `.contexture/extensions/modules/ast-doc-graph/module` | the two command lines: `index bin/ast-doc-graph index` and `query bin/ast-doc-graph query` |
| `.contexture/extensions/modules/ast-doc-graph/help/` | the verb tables; `help/query` declares the seven subcommands as sections |
| `rust/` | the crate's own workspace: the `graph` library and the `graph-cli` binary |
| `tests/` | the extension's vitest project, driving the built binary from outside |
| `README.md` | this guide |
| `.contexture/extensions/modules/ast-doc-graph/README.md` | the off-path module map for maintainers |

## Install

Install from a catalog or a folder on the human's go at the act:

```sh
ctx extension install ast-doc-graph
```

The installer validates the manifest, copies the module part, copies the
`# binary:` file matching the host from `rust/dist/<triple>/` to
`bin/ast-doc-graph` with mode 755, records every installed path, and recomposes
the law layer. A host triple with no binary line refuses before any write,
naming every platform the extension ships. There is no probe and no declared
need: the shipped binary is the whole runtime, and the install's matching-binary
check is the readiness test. The extension ships the six release triples through
the tag's Release archive (the shared extension binary shape); a source checkout
builds its own copy for tests and development (see Building).

Uninstall with `ctx extension uninstall ast-doc-graph` on the same go. The
extension keeps no namespace data of its own beyond the derived cache, so the
keep or delete answer covers only the installed files' record.

## Store

The graph is one derived, versioned JSON file at
`<repo-root>/.contexture/cache/ast-doc-graph/graph.json`, overridden by `$GRAPH_DB`
or `--db`. The format is `graph/1`; added optional fields keep the number, and
a store whose format is not `graph/1` refuses, naming the store and the number.
The old sqlite `graph.db` is ignored and rebuilt, never converted: run one full
index after updating. The store is always rebuildable from the sources and the
docs corpus; adding it to `.gitignore` is the recommended posture.

## index

```sh
# a full index of the repository, rebuilding the store
ctx ast-doc-graph index --repo-root . --clean

# an incremental index: the named files, else every dirty file
ctx ast-doc-graph index --repo-root . --delta
ctx ast-doc-graph index --repo-root . --delta src/orders/price.ts docs/orders/order-flow.md
```

Options: `--repo-root <path>` (default the working folder), `--src-dir <dir>`
(default the repository root; recorded by a full run, and a delta given another
refuses), `--db <path>`, `--drawer <path>` (the workspace holding the install
record, default `CTX_ROOT` or the repository root), `--cache-dir <path>` (keeps
the read mode's materialized corpus at `<path>/docs-mount`), `--clean` (removes
the store before the load, so a failed load leaves none), `--delta`,
`--no-reconcile`, `--file <path>` (repeatable), and positional files. `--clean`
with `--delta` refuses in one line.

A full run discovers the TypeScript sources under the source root with the
standard exclusion folders pruned (`node_modules`, `.git`, `.contexture`,
`tests`, `.worktrees`, build outputs, and the rest), extracts them, walks or
reads the docs side, derives the edges, and writes the store atomically. It
prints `@graph_loaded` with `DATABASE`, `FORMAT`, `MODE` (`read` or `walk`),
`MODULE` in read mode, `SOURCES`, `SYMBOLS`, `EDGES` and the kind lines, `DOCS`,
`RULES`, `PITFALLS`, and `INDEXED_FILES`.

A delta re-reads only the named files, else those newer than the store, plus the
reconciliation's added and removed files; it removes the old rows with their
inbound and outbound edges, re-derives the semantic edges, restamps
`indexed_files`, and prints the delta summary. A delta against another
repository root, or one given another `--src-dir`, refuses rc 1 naming both and
leaves the store. `--no-reconcile` keeps the named or newer files alone,
removing and adding nothing else (the query's refresh of a store whose root is
unknown uses it).

The index runs inside a contexture drawer: under ctx the drawer is `CTX_ROOT`,
so `--repo-root` may name any repository; a direct run needs a repository root
that holds its own `.contexture` folder. Outside one the verb refuses rc 1
before any write.

## Docs side

With a docs module installed, the index finds it through the installer's
`.contexture/extensions/.state` record (installed and original names), requires
its `help read`, and takes every doc's logical address `docs/<repo>/<slug>.md`
and sha256 from `ctx <module> read --hash`; it materializes each changed doc's
bytes into the run mount and records the address and hash in `indexed_files`
with mode `read`. A delta compares the hash form, so a corpus edit counts as
dirty even under a store driver, and a doc the read verb no longer returns
leaves the graph. With no docs module installed, the repository's `docs/` folder,
else the repository root outside the exclusion folders, is walked as files and
each doc file's own mtime and hash are recorded, mode `walk`; a walked markdown
that parses to no doc is not stamped, and one inside a covered folder reads as
added on each delta, a named departure the phase 7 cutover closes. A child
repository of a drawer indexes the drawer's corpus at the logical addresses, its
own code beside it.

## query

```sh
ctx ast-doc-graph query symbol CascadeCore.startSession
ctx ast-doc-graph query callers CascadeCore.startSession --depth 3
ctx ast-doc-graph query callees CascadeCore.calculateLevenshtein --depth 2
ctx ast-doc-graph query search "locked fog"
ctx ast-doc-graph query rules CascadeCore.getNextPhase
ctx ast-doc-graph query pitfalls CascadeCore.calculateLevenshtein
ctx ast-doc-graph query stats
```

Every answer is the clean dialect: `@symbol`, `@callers`, `@callees`,
`@governing_docs`, `@governing_rules`, `@associated_pitfalls`, `@rules`,
`@pitfalls`, `@search_results`, `@doc_matches`, `@symbol_matches`, and
`@graph_stats`, two spaces per row and four per detail, with the score printed
to three places. `search` scans docs, rules, and pitfalls with a BM25 rank, then
symbols; every whitespace term must match. `symbol` resolves an exact qualified
name, then an exact id, then an exact bare name, and prints the callers and
callees at `--depth` (default 5), the governing docs and rules, and the
associated pitfalls. `rules` and `pitfalls` without a symbol match the target
text against the edge targets literally. A miss prints the target and
`status: NOT_FOUND` rc 1; an unknown subcommand refuses rc 1 naming the seven;
`--help`, `-h`, and no argument print the usage rc 0.

The JIT freshness check reads the store's `graph_meta` and scans its roots: no
dirty file answers silently, one or two run the inline delta, three or more
print the advisory and sync nothing, and `--no-sync` skips the scan. A query on
a store whose recorded repository root is absent prints one notice and answers
as it stands; a store without the record guesses its root, prints one notice,
and syncs newer files without removing any. Under ctx dispatch (`CTX_ROOT` set)
a read mode docs side is compared through the installed docs module's hash form;
outside it the docs check is skipped with one notice while the code side still
checks.

## Limits and status

- Static call graph: direct invocations, method calls on identifiers, and
  property access calls; dynamic calls, indirect callbacks, and reflection are
  not statically resolvable.
- Parser: the binary parses with oxc 0.120.0 and needs no TypeScript package.
  The retired shell extractor read TypeScript through the compiler API's
  `createSourceFile`; that path stays in the frozen parity corpus and no longer
  runs.
- Syntax errors: a file with a syntax error contributes the parser's recovered
  rows (none on a fatal error) with no diagnostic, as the compiler API
  extractor behaves; the rest of the index proceeds.
- Search order: the port's tie order is the store order, while the shell's was
  the SQLite doclist order; the result set and the clean dialect are the
  contract, and no parity case exercises a tie. A match field longer than the
  12 token snippet window yields a different excerpt placement than SQLite's
  FTS5; the result set, order, and scores match.
- Docs corpus grammar: a rule or pitfall block met before any `@doc` line is
  skipped with one warning naming its file and its count; the rest of the
  corpus indexes. A doc with no parseable unit leaves no row.
- Windows: the six triples include x86_64 and aarch64 msvc. The binary folds
  path separators to `/` in the store, reads LF and CRLF alike, and replaces
  the store with `MoveFileExW`; both msvc target checks compile and lint the
  binary here, while the extension's Windows runtime rows and the six archives
  are the release's proof; the shell extensions' Windows scope does not apply
  because this extension's runtime is the binary.
- The live workspace's drawer is not installed to by this extension's tests;
  a scratch workspace proves the install.
- The module still carries the retired shell engine as private, undeclared
  files until the cutover, and the extension root keeps the retired
  `hooks/probe` the same way: no declared command, hook or probe reaches them,
  and the shipped verbs always run the binary. The next release removes them
  with the parity corpus's snapshot.
- The loader and freshness notices and the query usage still name the retired
  `ast-doc-index` and `graph-query`; the phase 7 cutover renames them with the
  store wording.
- No em dashes and no spaced hyphens in any shipped text.

## Building and tests

```sh
cargo build --release --locked --manifest-path rust/Cargo.toml
cargo test --locked --manifest-path rust/Cargo.toml

cd tests && bun run test:ast-doc-graph
```

The release workflow builds the six triples into `rust/dist/<triple>/` and
attaches the per tag archive to the Release; the catalog line at the tag points
at that asset, and no binary is tracked in git. The extension's vitest project
builds the debug binary once per test process, stages the module with it, and
drives `index` and `query` from outside over scratch repositories, including the
live docs module install, the CRLF sources and docs, and the Windows path
addresses. The tests live with the extension, never in a workspace.

## Files in this extension (provenance)

| file | provenance |
|---|---|
| `manifest` | authored: the extension declaration, six binary lines |
| `.contexture/extensions/modules/ast-doc-graph/module` | authored: the two command lines |
| `.contexture/extensions/modules/ast-doc-graph/help/index`, `help/query` | authored: the verb tables |
| `.contexture/extensions/modules/ast-doc-graph/README.md` | authored: the maintainer map |
| `rust/crates/graph` | authored: the ported extractors, loader, store, queries, freshness, and docs reader |
| `rust/crates/graph-cli` | authored: the shipped CLI and the engine verbs |
| `rust/crates/graph/tests` | authored: the crate's suite and the frozen reference corpora |
| `tests/` | authored: the extension's vitest project |
| `README.md` | authored: this guide |
