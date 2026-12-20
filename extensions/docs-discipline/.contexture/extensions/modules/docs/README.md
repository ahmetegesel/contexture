# docs module: internals

The docs module ships with the docs-discipline extension. The package install
overlays this directory at `<workspace>/.contexture/extensions/modules/docs/`;
the engine discovers its eighteen verbs. The verbs, the four hooks and the
readiness check run as one std-only Rust binary, built from the extension's
`rust/` and installed from the six `# binary:` lines; the shell programs, the
IO helper and the eight awk engines retired with 1.14.0. This page is the
off-path maintainer map: it is not linked from the workspace's boot, laws, or
help.

## Layout

The folder is the standard module folder (`docs/modules.md`): `module` carries
the summary, the version, the eighteen command lines, the four hook lines, and
the description block the compose reads; `help/` carries one help file per
command; `laws` carries the docs laws, its layout clauses, its boot clause,
and its close clause; `data` is the storage declaration; `scripts/doc.grammar`
is the private grammar asset the write verbs and the audit enforce; `bin/docs`
is the installed binary, copied by the installer from the extension's
`rust/dist/<triple>/docs` and never tracked; the module ships no other program.

The crate is its own workspace under `extensions/docs-discipline/rust`:

| crate | modules |
|---|---|
| `docs-core` | `wire` (the doorway client, base64, the JSON line reader, the batch wire), `scratch`, `args`, `grammar`, `model`, `id`, `edit`, `audit`, `glob`, `query`, `entity`, `nudge`, `check`, `gate`, `delta`, `write`, `read`, `multi` |
| `docs` | the `docs` binary: one module per verb family, `env`, and `lifecycle` |

`wire` is the only module that spawns `ctx _data`; `delta` is the only one that
spawns git; `model` holds the one doc and key surface, shared by `edit` and
`audit`. The dependency posture is std only: base64, the JSON line scanner,
the batch wire, the glob rule and the id generator are in the crate, with no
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
| `read` | none: the stored bytes of one doc, or the selected docs' logical address and stored-byte sha256, through the doorway (`--hash`) |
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
- `wire` and its codec are the only modules that reach the corpus or compose a
  doc's path: it calls `ctx _data`, the private doorway a module's own programs
  use. The engine exports this module's installed name in `CTX_MODULE` and its
  folder in `CTX_MODULE_DIR`, so the doorway opens this module's own namespace
  and every storage gate, the uninstall answer, and the storage move cover it
  unchanged. One `ctx _data scan` per whole-corpus read brings every value into
  the module's scratch at `docs/<repo>/<slug>.md`; a write reads its repo
  through `ctx _data get --raw` (bytes and fingerprint in one call) and commits
  one conditioned `ctx _data batch`. Every view prints the logical address
  `docs/<repo>/<slug>.md`, whatever the caller's spelling and whatever the
  driver.
- The scratch: each verb stages its materialized corpus, staged delta and
  payloads in one folder inside the per-verb root the engine exports at
  dispatch (`CTX_SCRATCH_ROOT`) and removes it on exit; no run holds a lock
  across calls.

## Lifecycle

The four hook lines name `bin/docs lifecycle <kind>`:

- `task-landing`: on `CTX_ACT=start` with a unit and a task slug, calls the
  module's own `nudge <unit> --task=<slug>`, reached by its installed name, so
  an alias install nudges unchanged; the other task acts exit 0.
- `load-end`: calls `nudge <unit>` for the unit's in-progress tasks; no block
  mode, a failing nudge warns and never blocks.
- `install`: the readiness answer and the one-time corpus root move guard.
  It first reports the readiness answer the retired manifest probe line used
  to print: a partial answer (no git, or outside a repository) prints
  `warning: the extension's readiness probe answers partial: <line>
  (installing)` and the install continues; a ready answer prints nothing.
  When the configured driver answers a place folder through the private
  doorway, if the corpus index is empty and a doc whose first line is
  `@doc <kind> <slug>` still sits at `docs/<repo>/<slug>.md`, it names those
  repos and `docs/adoption.md` (Updating) and exits rc 1, so the installer
  stops with the overlay and its record in place; it seeds nothing; the same
  install after the move passes; a driver answering no folder or a doorway
  refusal skips the guard and the install exits 0, the readiness answer still
  printing and no driver-name query started.
- `uninstall`: requires `CTX_ROOT` and claims nothing about the corpus, which
  the core uninstaller keeps or deletes on the human's answer.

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

One read, one structural edit by `edit` against the grammar's `#%` schema, the
result audited over its repo in that read tree, the repo's key set re-listed,
then one conditioned `ctx _data batch` putting every doc read: each put carries
the fingerprint it was read at, the edited doc its new bytes, and a new doc
`--if-match=absent`, so the whole repo lands together or nothing does. A
conflict or a key set changed since the read retries from the read, bounded at
five; a create-only conflict refuses `ERR_ENTITY_EXISTS`; a refusal writes
nothing. The multi-doc verbs (`replace`, `ids`, `remove`) edit every doc of
their scope, audit every touched repo, check the replace count, and commit one
batch across every touched repo. Free text reaches the edit engine as its
bytes, never through a shell, so quotes and backslashes keep their bytes.

The grammar is line-oriented; the `#%` schema at its foot is parsed by hand.
`id` draws a new entry's id from a Lehmer generator, seeded from
`DOCS_ID_SEED` when set, else four bytes of `/dev/urandom`, else the process id
and the clock; a numbered id stays valid and `--id` takes either form.

## Tests

The extension's vitest project `docs-discipline` runs against the installed
binary. The crate's own tests hold the engines' behavior cases and the byte
goldens: `audit_cases`, `edit_cases`, `read_cases`, `check_cases`, plus the
bin's argument cases. The shell-text instruments (the single-door census, the grammar
agreement, the flag collision check, the glob-home check) retired with the awk
engines; the crate's module boundaries make the same rules structural, and the
governance censuses hold the payload. The integration suites stage a sandbox
under `.contexture/tmp` from the shipped copies, place the release binary at
the module's `bin/docs`, and drive every verb end to end under posix; the
crate's unit tests hand the driver's place answer (a folder, an alias, and no
folder), and the eight fixture-driven git path and guard cases retired for task
answer-the-place-of-data-at-the-private-door-alone; `fault/` proves the
storeless refusal.

## Needs

None beyond the ctx runtime: the binary and the grammar ride the extension, and
git is the optional tool the change-aware check and gate spawn. The extension
is not supported on Windows (WINDOWS_EXTENSIONS_OUT); the crate compiles and
lints for the Windows triples, and no runtime row is promised.
