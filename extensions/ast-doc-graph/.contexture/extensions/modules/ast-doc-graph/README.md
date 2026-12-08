# ast-doc-graph module: internals

The ast-doc-graph module ships with the ast-doc-graph extension. The package
installer overlays this directory at
`<workspace>/.contexture/extensions/modules/ast-doc-graph/`; the engine
discovers its two verbs. This page is the off-path maintainer map: it is not
linked from the workspace's boot, laws, or help.

## Layout

| verb | engine |
|---|---|
| `index` | `bin/ast-doc-graph index` |
| `query` | `bin/ast-doc-graph query` |

The one program is a release build of `rust/` copied from the `# binary:` line
matching the host triple at install. In a source checkout it is built with
`cargo build --release --manifest-path rust/Cargo.toml` and copied to
`bin/ast-doc-graph` (or `bin/ast-doc-graph.exe` on Windows); the path is
gitignored and never tracked. The installer refuses a host with no matching
binary line, naming every platform the extension ships.

The module folder also carries the retired shell engine (bin/ast-doc-index,
bin/graph-query, scripts/, extractors/, loader/, schema.sql, and spec.md) until
the cutover: no command line declares it, both shipped verbs run the binary, and
the frozen parity corpus keeps its snapshot. The extension root keeps the
retired probe at hooks/probe the same private way. The cutover removes them.
Everything live is the crate:

- `rust/crates/graph` the library: `model`, `parse` and `extract_ts` the
  TypeScript side over oxc 0.120.0, `extract_docs` the markdown grammar,
  `load` and `delta` the pipeline and the reconciliation, `store` the versioned
  JSON file, `query` and `search` the seven answers, `freshness` the JIT bands,
  `docs_read` the docs module's read verb, and `sha256` the in crate hash;
- `rust/crates/graph-cli` the `ast-doc-graph` binary: the shipped `index` and
  `query` grammars, the engine verbs the crate's own tests drive (`load`,
  `stats`, `compare`, `docs-walk`, `docs-read`, `docs-compare`), and the query
  renderer;
- `rust/crates/graph/tests` the crate's own tests and the frozen reference
  corpora: the 61 file symbol and edge reference, the mini loader reference,
  the docs references, the parse error fixtures, and the query goldens.

## Pipeline

`index` discovers TypeScript sources (`*.ts`, `*.tsx` without `.d.ts`,
`.test.*` or `.spec.*`) and the docs side, extracts both in process, derives
`GOVERNS`, `WARNS`, `COVERS`, and the doc `DEFINES` edges, and writes one JSON
store. `graph_meta` records the last full load's absolute repository and source
roots, the docs folder, and the docs mode (`read` or `walk`); `indexed_files`
records every discovered source file and every doc file (its logical address in
read mode) with its mtime, sha256 and mode; a walked markdown that parses to no
doc is not stamped, a phase 3 departure the cutover closes. The store format is
`graph/1`; added optional fields keep the number.

The store defaults to `<repo-root>/.contexture/cache/ast-doc-graph/graph.json`,
or `$GRAPH_DB` or `--db`. A write stages a sibling `<store>.tmp.<pid>`,
syncs it, replaces the store (a rename on Unix, `MoveFileExW` on Windows), and
syncs the parent folder on Unix, so a failed write leaves the previous store
whole. The next write sweeps a killed writer's temporary older than an hour.
The store is derived and always rebuildable; the old `graph.db` is never read
or converted.

The docs side is the installed docs module's read verb when one is installed:
the installer's `.contexture/extensions/.state` record names the installed and
original module, the binary requires its `help read`, calls `<module> read
--hash` through ctx, and materializes each changed doc at its logical address
`docs/<repo>/<slug>.md` in a run mount. `indexed_files` records that address and
the verb's sha256 with mode `read`. A delta compares the hash form, so a store
driver's corpus indexes too. With no docs module installed, the repository's
`docs/` folder (else its root outside the exclusions) is walked as files and
each is recorded with its own mtime and hash, mode `walk`.

A delta reconciles against the recorded roots: a file the store holds and the
disk lacks is removed with its rows, and a file the store lacks inside a folder
it already covers for its kind is added, whatever its mtime. A delta against
another repository root, or one given another `--src-dir`, refuses rc 1 naming
both and leaves the store. `--no-reconcile` keeps the named or newer files
alone, removing and adding nothing else. A full run stamps every source and doc
file it discovered, so a later delta with nothing dirty prints nothing and
leaves the store byte equal, except that a walked markdown with no doc is not
stamped, and one inside a folder the graph already covers reads as added on
each delta until the cutover closes that departure.

The repository must sit inside a contexture drawer: `CTX_ROOT` under ctx, else
the repository root holding a `.contexture` folder; outside one the verb
refuses rc 1 before any write. The docs mount defaults to a sibling of the store
and is removed at exit; `--cache-dir <path>` keeps it at
`<path>/docs-mount`, and `--clean` removes the store after the root, drawer and
source checks and before the load, so a pre-load refusal touches no store and a
failed load leaves none.

`query` answers the seven clean-dialect subcommands from the store. The JIT
freshness check reads `graph_meta` first and scans its roots; a store without
the record guesses its root (the store folder when it holds `.git`,
`package.json`, or a `backend`, `docs`, or `src` folder, else the working
folder's git top level), prints one notice, syncs newer files with
`--no-reconcile`, and counts no gone file. Zero dirty files answer silently, one
or two run the inline delta, three or more print the advisory and sync nothing,
and `--no-sync` returns before any scan. Under ctx dispatch (`CTX_ROOT` set) a
read mode docs side is compared through the installed docs module's hash form;
outside it the docs check is skipped with one notice.

## Tests

The crate's own suite is the extractor and store contract:
`cargo test --locked` in `rust/` runs the reference parity, the docs parity, the
CRLF reads, the Windows path fold, the parse policy, the store round trip, the
query goldens, the delta and freshness CLI cases, and the loader cases. The
extension's vitest project `ast-doc-graph` in `extensions/ast-doc-graph/tests/`
drives the built binary from outside: it builds the crate once per test process,
stages the module with its binary, and asserts the store and the clean dialect.
It runs from the repository's `tests/` folder (`bun run test:ast-doc-graph`)
and needs no sqlite3, bash or TypeScript toolchain.

## Building

```
cargo build --release --locked --manifest-path rust/Cargo.toml
```

The release workflow builds the six triples into `rust/dist/<triple>/` and
attaches them to the tag's Release; the catalog line at the tag points at that
asset. The manifest keeps the six `# binary:` lines, so an install from any
source needs the matching file present.
