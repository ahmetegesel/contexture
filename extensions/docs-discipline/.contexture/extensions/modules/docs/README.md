# docs module: internals

The docs module ships with the docs-discipline extension, version 1.16.1
declaring data format 2. The package install overlays this directory at
`<workspace>/.contexture/extensions/modules/docs/`; the engine discovers its
eighteen verbs. The verbs, the five hooks (scope-in-hand, load-end, install,
uninstall, upgrade), and the readiness check run as one std-only Rust binary,
built from the extension's `rust/` and installed from the six `# binary:`
lines; the shell programs, the IO helper and the eight awk engines retired with
1.14.0. This page is the off-path maintainer map: it is not linked from the
workspace's boot, laws, or help.

## Layout

The folder is the standard module folder (`docs/modules.md`): `module` carries
the summary, version 1.16.1, data format 2, the eighteen command lines, the
five hook lines, and the description block the compose reads;
`declarations/` carries the 25 container declaration records the installer
writes into the docs namespace; `help/` carries one help file per command;
`laws` carries the docs laws, its layout clauses, its boot clause, and its
close clause; `data` is the storage declaration (`root: .contexture/docs`,
`suffix: .md`, `key: <repo>/<path...>`); `scripts/doc.grammar` is the private
grammar asset the write verbs and the audit enforce; `bin/docs` is the
installed binary, copied by the installer from the extension's
`rust/dist/<triple>/docs` and never tracked; the module ships no other program.

The crate is its own workspace under `extensions/docs-discipline/rust`:

| crate | modules |
|---|---|
| `docs-core` | `address` (logical addresses, the widened renaming rule, and old-address normalization), `args`, `assembly` (printing a doc from its records), `audit`, `check`, `convert` (the old-corpus conversion and its counts), `corpus` (record reads, the repo snapshot, staging), `declarations` (the 25 shipped containers), `delta`, `edit` (the kept structural edit engine), `editargs`, `entity`, `glob`, `grammar`, `json`, `model`, `multi` (whole-corpus replace, ids, and remove), `nudge`, `query`, `records` (the stored record codec and mechanical fields), `scratch`, `sha256`, `split` (markdown to records and the rename of an edited doc), `wire` (the doorway client, base64, the answer readers), and `write` (the one-doc write pipeline) |
| `docs` | the `docs` binary: `audit`, `check`, `env`, `gate`, `get`, `lifecycle`, `main`, `nudge`, `query`, `read`, `search`, `select`, and `writes` |

`wire` is the only module that spawns `ctx _data`; `delta` is the only one that
spawns git; `model` holds the one doc and key surface, shared by `edit` and
`audit`. The dependency posture is std only: base64, the JSON answer readers,
sha256, the glob rule, and the generated-id draw are in the crate, with no
serde, base64, regex or git crate and no build dependency.

## The verbs and their modules

| verb | module |
|---|---|
| `audit` | `audit` |
| `check` | `check` over `glob` and `delta` |
| `gate` | `gate` over `audit` and `check` |
| `query` | `query` over `glob` (`--entry`: `edit`); the retired `--search` form refuses naming `search` |
| `get` | `entity` over one doc read through the doorway, behind the grammar |
| `search` | `entity` over the materialized corpus, behind the grammar |
| `read` | `corpus`, `assembly`, `sha256`: the doc printed from its records, or the selected docs' logical address and printed-doc sha256 (`--hash`) |
| `nudge` | `nudge` |
| `new`, `write`, `header`, `rule`, `pitfall`, `entry`, `section`, `replace`, `ids` | `edit` (the structural edit), then `audit` (the grammar check); the write pipeline is `write` and `multi` |
| `remove` | one conditioned delete through the doorway (`--dry-run` prints the stored doc whole and writes nothing) |
| (every verb) | the binary; `wire` is the one door to the corpus |

- `glob` is the one home of the header-source glob rule the check and the
  owner query share (`split_sources`, `glob_to_regex`, `source_matches`, and
  the specificity helpers `source_literal`, `source_wildcards`,
  `source_beats`). A source claims a path when the path equals it or matches it
  as a glob. `query --file` names the claimant whose best claiming source is
  the most specific: the longest literal part before its first wildcard (`*` or
  `{`; a source without one counts its whole length), then the fewest
  wildcards, then the earlier doc in corpus order (the store's bytewise key
  order); a child repository's doc strips a `projects/<repo>/` or `<repo>/`
  prefix when present, while a workspace doc reads the path as given, so a root
  folder named `workspace` keeps its name.
- `gate` carries the whole close-gate logic: the git aggregation, the
  `--since` range, the drift warnings, the delta notices, and the self-planted
  eight-scenario matrix.
- `wire` and its codec are the only modules that reach the corpus: they call
  `ctx _data`, the private doorway a module's own programs use. The engine
  exports this module's installed name in `CTX_MODULE` and its folder in
  `CTX_MODULE_DIR`, so the doorway opens this module's own namespace. The
  corpus is declared records (`doc`, `member_source`, `rule`, the 21 list
  entry containers, and `repo_version`): reads list the repo's prefix once and
  batch their `_data get` calls under the argument budget (one `_data scan`
  fallback when the keys outgrow it), assemble each doc in grammar block order
  with entries by name, and ask `record-get` for a removed answer; a write
  reads its repo records and `repo_version` in one prefix listing and one
  batched read, runs the kept edit and audit engines, splits the edited doc
  back into whole changed records and removals with the required reason,
  conditions the list on the repo version, and lands one
  `_data record-write` list, retried bounded on a conflict. A whole-corpus
  `replace` or `ids` lists the store once, groups keys by repo, reads every
  repo's records in one batched get (or scan fallback), and lands one combined
  record-write list across all changed docs and repo version records. The
  upgrade hook reads the old format-1 corpus through `_data scan`, converts it
  with no mechanical times, and prints one record-write list per doc on stdout
  for migrate to land. Every view prints the logical address
  `docs/<repo>/<slug>.md`.
- The scratch: each verb stages its materialized corpus, staged delta and
  payloads in one folder inside the per-verb root the engine exports at
  dispatch (`CTX_SCRATCH_ROOT`) and removes it on exit; no run holds a lock
  across calls.

## Lifecycle

The five hook lines name `bin/docs lifecycle <kind>`:

- `scope-in-hand`: calls `nudge <unit> --task=<CTX_SCOPE>` for the scope that
  came in hand, reading its scopes as JSON data; a voice and no veto.
- `load-end`: calls `nudge <unit>` for the unit's scopes in hand, reading them
  as JSON data through the kept `ctx unit task list <unit> --status=progress
  --json` and `ctx unit get ... --json` reads; no printed text parse.
- `install`: the readiness answer and the one-time corpus root move guard.
  It first reports the readiness answer the retired manifest probe line used
  to print; a ready answer prints nothing. When the configured driver answers
  a place folder through the private doorway, it reads the install record's
  data format behind its manifest's: an unconverted corpus prints one line
  saying `ctx migrate` is owed and accepts the install; a converted corpus
  runs the index query and the old-place guard as before.
- `uninstall`: requires `CTX_ROOT` and claims nothing about the corpus, which
  the core uninstaller keeps or deletes on the human's answer.
- `upgrade`: `ctx migrate`'s extension-data-format step; reads the old
  format-1 corpus through `_data scan`, converts it, names each piece that did
  not fit with what is off and the docs command that puts it right after
  migration on stderr, and prints one record-write request list per doc on
  stdout for migrate to land; the conversion passes over every doc and never
  stops the migration.

The readiness check is the binary's own `lifecycle probe` mode, never a
manifest `# probe:` line: a probe line takes one program with no arguments and
resolves it against the extension source root before the overlay, so a
prebuilt binary cannot answer it. The install hook carries the answer to the
user; the probe mode prints the same three answers for a direct read. The
binary is always runnable; git is the optional tool the check and gate spawn,
and their refusal names it.

## The check and the gate

- The delta: git, under every driver. No driver keeps a change log, so
  `check` and every gate form read the delta from git: a driver answering no
  place (a store keeping no corpus file, the sentinel `/.no-corpus`) reads
  every claimant untracked, and a changed governed file whose claimants are
  all untracked reports `UNTRACKED CLAIMANT` and the process-owned clean, its
  reconciliation the docs-drift flow's; where a driver answers a folder, a doc
  under that declared folder rides git only when the workspace tracks the
  corpus there.
- The governed set: the code extensions of `CODE_EXT_RE` (`awk` among them)
  and every extensionless file whose first line starts with `#!`, plus a
  depth-1 `docs/*.md` a doc claims; the generated and test exclusions apply
  first. The first line is read by the verb under the workspace root, never by
  the engine, so a folder in the delta never fails the check; a path the verb
  cannot vouch for counts only when a header source lists it exactly.
- The dead sources: a deleted file a header source lists exactly, and a glob
  source that claimed a deleted path and no longer matches any file. The
  universe is the workspace root's and each child repository's non-ignored
  working tree, drawn only when the delta deletes a path; a repository git
  lists nothing for is named in a notice and left unjudged; `--drift` skips
  the test with a notice.
- A doc rides a delta at the start of a delta path, at its path under the
  corpus's declared folder (the git halves), or at its logical address
  `docs/<repo>/<slug>.md` in a caller's list (`--stdin` and the check's
  stdin). A path that merely ends in that shape is code, never a doc touch.
- The gate's forms: the default working-tree delta, `--since=<rev>`, `--drift`,
  `--stdin`, and `--test-matrix`; the notices and warnings go to stderr,
  stdout and the exit code stay the check's.

## The write pipeline

A write reads its repo's records and `repo_version` in one prefix listing and
one batched read (about one to three program starts with the landing), runs
one structural edit by `edit` against the grammar's `#%` schema, audits the
result over its repo in that read tree, splits the edited doc back into whole
records through `split`, and lands one list of changed whole records and
removals with their required reason through the private door's
`ctx _data record-write`: the shared logic fills mechanical fields, checks
every record and reference, traces each change in place, and builds the
driver's batch. The list is conditioned on the repo version record's
`_version` (`if-version=absent` creates the version record at 1); a conflict
retries the whole attempt from the read, bounded at five; a create-only
conflict refuses `ERR_ENTITY_EXISTS`; a refusal writes nothing. The multi-doc
verbs (`replace`, `ids`, `remove`) edit every doc of their scope, audit every
touched repo, check the replace count, and land one combined record-write list
across every touched repo. Free text reaches the edit engine as its bytes,
never through a shell, so quotes and backslashes keep their bytes.

The grammar is line-oriented; the `#%` schema at its foot is parsed by hand.
A keyless entry's generated id is drawn from a Lehmer generator, seeded from
`DOCS_ID_SEED` when set, else four bytes of `/dev/urandom`, else the process id
and the clock; a numbered id stays valid and `--id` takes either form.

## Tests

The extension's vitest project `docs-discipline` runs against the installed
binary. The crate's own tests hold the records codec, declarations, address
mapping, split and convert, assembly, the engines' behavior cases and byte
goldens: `address_cases`, `assembly_cases`, `audit_cases`, `check_cases`,
`declaration_cases`, `edit_cases`, `json_cases`, `read_cases`,
`record_shape_cases`, `records_cases`, and the bin's argument cases. The
shell-text instruments (the single-door census, the grammar agreement, the
flag collision check, the glob-home check) retired with the awk engines; the
crate's module boundaries make the same rules structural, and the governance
censuses hold the payload. The integration suites stage a sandbox under
`.contexture/tmp` from the shipped copies, place the release binary at the
module's `bin/docs`, and drive every verb end to end under posix, including the
launch-count wrapper proving at most three program starts per write and a
whole-corpus replace or ids; the crate's unit tests hand the driver's place
answer (a folder, an alias, and no folder), and the eight fixture-driven git
path and guard cases retired for task
answer-the-place-of-data-at-the-private-door-alone; `fault/` proves the
storeless refusal.

## Needs

None beyond the ctx runtime: the binary and the grammar ride the extension, and
git is the optional tool the change-aware check and gate spawn. The extension
is not supported on Windows (WINDOWS_EXTENSIONS_OUT); the crate compiles and
lints for the Windows triples, and no runtime row is promised.
