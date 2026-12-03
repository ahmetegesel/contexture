# docs module: internals

The docs module ships with the docs-discipline extension. The package install
overlays this directory at `<workspace>/.contexture/extensions/modules/docs/`;
the engine discovers its eighteen verbs. This page is the off-path maintainer
map: it is not linked from the workspace's boot, laws, or help.

## Layout

The folder is the standard module folder (`docs/modules.md`): `module` carries the summary, the version, the eighteen command lines, the two point hook lines, the install and uninstall lifecycle lines, and the description block the compose reads; `help/` carries one help file per command; `laws` carries the docs laws, its layout clauses, its boot clause, and its close clause; `data` is the storage declaration; `install` and `uninstall` are the lifecycle programs (install writes no corpus doc and, a temporary guard of the one time root move, refuses while the corpus is empty and a corpus written at the old root still sits in the repository's docs folder; uninstall claims nothing about the corpus, which the core uninstaller keeps or deletes on the human's answer); `scripts/` holds the verb programs, their private engines, and the private grammar asset `doc.grammar`; `hooks/` holds the two handler programs the unit module's points run: `task-landing` nudges a task that starts, `load-end` nudges the unit's in-progress tasks; both call `ctx docs nudge` and carry no block mode; this README is off-path.

| verb | engine |
|---|---|
| `audit` | `scripts/docs-audit.awk` |
| `check` | `scripts/docs-check.awk` behind `scripts/docs-glob.awk` |
| `query` | `scripts/docs-query.awk` behind `scripts/docs-glob.awk` (`--entry`: `scripts/docs-edit.awk`); the retired `--search` form refuses naming `search` |
| `get` | `scripts/docs-entity.awk` over the one doc read through `docs-io.sh`, behind the grammar asset (the block shapes and keys) |
| `read` | none: the stored bytes of one doc, or every selected doc's logical address and stored-byte sha256, through `docs-io.sh` and the private data doorway (`--hash`) |
| `search` | `scripts/docs-entity.awk` over the materialized corpus (or one repo's docs), behind the grammar asset; the arguments parse in `docs-io.sh` (`docs_search`) |
| `nudge` | `scripts/docs-nudge.awk` |
| `gate` | self-contained; uses `scripts/docs-audit.awk`, and `scripts/docs-check.awk` behind `scripts/docs-glob.awk` |
| `new`, `write`, `header`, `rule`, `pitfall`, `entry`, `section`, `replace`, `ids` | `scripts/docs-edit.awk` (the edit), then `scripts/docs-audit.awk` (the grammar check) |
| `remove` | none: one conditioned delete through `docs-io.sh` (`--dry-run` prints the stored doc whole and writes nothing) |
| (every verb) | `scripts/docs-io.sh`, sourced: the one door to the corpus |

- The `.awk` engines, `docs-io.sh`, `doc.grammar`, the install and uninstall
  programs, the hook programs, and the public verb programs carry no
  `# summary:` line: the manifest declares the verbs, hooks, and lifecycle
  lines, and discovery ignores every undeclared file. `doc.grammar` is the
  corpus grammar asset the write verbs and the audit enforce; it rides inside
  the module and is never a shared drawer file.
- `docs-glob.awk` is the one home of the header-source glob rule the check
  and the owner query share (`split_sources`, `glob_to_regex`,
  `source_matches`, and the specificity helpers `source_literal`,
  `source_wildcards`, `source_beats`); `check`, `gate`, and `query` load it
  ahead of their engine with a second `awk -f` (POSIX awk concatenates the
  programs), so the check engine runs on the `awk` the PATH names and neither
  engine runs alone. A source claims a path when the path equals it or
  matches it as a glob. `query --file` reads every doc and names the
  claimant whose best claiming source is the most specific: the longest
  literal part before its first wildcard (`*` or `{`; a source without one
  counts its whole length), then the fewest wildcards, then the earlier doc
  in corpus order (the store's bytewise key order); for a child repository's
  doc it strips a `projects/<repo>/` or `<repo>/` prefix when present and
  keeps the path as given otherwise, while the check skips such a doc's path
  that carries no prefix; a workspace doc reads the path as given, as the
  check does, so a root folder named `workspace` keeps its name in the path.
  Without a repo argument the claimants span repos, so the engine
  ranks each claimant's best source with the prefix it stripped prepended as
  literal text (a child repository's exact source beats a workspace glob);
  one repo's docs strip the same prefix, so a one-repo answer is unchanged.
- `gate` carries the whole close-gate logic (git aggregation, the `--since`
  range, drift warnings, the delta notices, and the self-planted
  eight-scenario matrix); the other four verbs are thin
  wrappers over their engine: audit, check, and nudge hand it the corpus paths
  `docs-io.sh` resolved from their arguments, and query drives it with parsed
  options over the helper's paths.
- `docs-io.sh` and its private `scripts/docs-codec.awk` are the only files of the
  module that reach the corpus or compose a doc's path: the helper hands the codec
  the key it decodes, and the codec stages `docs/<repo>/<slug>.md` under the
  helper's mount (the extension's census, `tests/census.awk` run by
  `tests/static/census.test.ts`, holds every other script there). The helper
  calls `ctx _data`, the private doorway a module's own programs use: the
  engine exports this module's installed name in `CTX_MODULE` and its folder in
  `CTX_MODULE_DIR`, so the doorway opens this module's own namespace and every
  storage gate, the uninstall answer, and the storage move cover it unchanged.
  One `ctx _data scan` per verb brings every value, decoded by the module's own
  `scripts/docs-codec.awk` (the scan and list JSON, the base64, and the
  conditioned batch wire) into the module's scratch at
  `docs/<repo>/<slug>.md`; no driver parses a doc and no mount is materialized
  by a driver. A write reads its repo through `ctx _data get --raw` (bytes and
  fingerprint in one call) and commits one conditioned `ctx _data batch`.
  Every view prints the logical address
  `docs/<repo>/<slug>.md`, whatever the caller's spelling and whatever the
  driver; the old display-path mapping and the draft-path refusal retire
  because the stored bytes are what a verb reads. Every call runs from the
  workspace root with its own stdin. `docs_scratch` makes the verb's
  scratch once, one `docs-io.*` folder inside the per-verb root the engine
  exports at dispatch (`CTX_SCRATCH_ROOT`, as the unit verbs and the drivers
  use it), so a SIGKILLed verb's folder goes with the next dispatch's sweep of
  dead roots; an undispatched run (no root exported) stages under
  `.contexture/tmp`, the system temp only when the drawer cannot be written;
  the folder is removed on exit, a hangup, interrupt, or terminate exiting
  through that removal.
- The staged delta: `docs_delta_stage` copies a verb's status-prefixed delta
  from its stdin into the scratch (`delta`, beside the materialized corpus)
  and may close a pipeline, since the file carries the delta;
  `docs_delta_empty` tells an empty delta before the check, and the check
  engine reads the file by name (`DOCS_DELTA_ARG`, its `change_file` relative
  to the corpus scratch it runs in), never from its own stdin. `check` and
  every gate form (the default, `--since`, `--stdin`, and `--drift`) stage
  their delta this way, and the governed set's shebang list is drawn from the
  same staged file before the engine runs. `docs_since_rev`
  resolves a `--since=<rev>` base for the gate (rc 1 for an unknown revision or
  a root outside a repository with a commit), and `docs_corpus_untracked`
  counts the corpus docs the root's repository does not track at the corpus's
  declared folder (`git ls-files`, ignored or not; every doc a store driver
  holds, since no file lives there).
- The declared folder: `docs_corpus_root` reads this module's own declaration
  through `ctx _data root` into `DOCS_CORPUS_ROOT`, `.contexture/docs` at the
  shipped declaration (the drawer, beside the other modules' data) and the
  alias under an alias install, and refuses rc 2 with the doorway's line
  when the root cannot be answered, never a guessed folder. Under an external
  driver the doorway answers empty, whose layout is not the drawer's; the
  helper then uses the absolute sentinel `/.no-corpus`, which no workspace
  relative git path matches, so every corpus doc reads untracked, as a store
  corpus does. `DOCS_CORPUS_AWK`
  holds the one translation pair, `logical()` (a path under the declared
  folder to its logical address `docs/<repo>/<slug>.md`) and `corpus()` (a
  git path under the declared folder naming a doc), which
  `docs_untracked_half` and `docs_corpus_untracked` share; `check` and the
  gate pass the folder to the engine as `-v corpus_root=`, and
  `claimant_is_tracked` probes git for a claimant at that folder. Both git
  calls pass the folder as a literal pathspec (`:(literal)`), the probe inside
  single quotes, so a folder holding glob characters, a quote, or a dollar sign
  reaches git as its own bytes; both translation functions first read a path
  git quoted for a double quote in it (`git_path()`, since git quotes one even
  under `core.quotePath=false`) as its bytes, so the tracked count and the
  untracked half see every doc under such a folder. At `docs` every
  translation is the identity.
- The quoted paths: every gate git call runs with `core.quotePath=false`, so a
  non-ASCII path arrives as its bytes. `docs_delta_decode` (under `LC_ALL=C`)
  decodes every path git still quotes (a `"..."` field: octal escapes, an
  escaped quote or backslash) before the stage: `check` and `--stdin` decode
  the caller's delta, the gate each repository's git output before its
  `projects/<repo>/` or `<repo>/` prefix lands. A field whose escapes name a
  control character (a tab, a newline, a byte below 040 or 0177) cannot ride
  a status line: it is left out (a rename keeps its other side as `A` or `D`,
  a copy its new side) and its spelling lands in the scratch list `unread`,
  which `docs_delta_unread` names in one `[GATE NOTICE]` or `[CHECK NOTICE]`
  line on stderr; a plain line passes byte for byte.
- The nudge's unit form nudges the named tasks (`--task=<slug>`, repeatable), or
  with none every IN_PROGRESS task in backlog order: each slug's block is read
  through `ctx unit task list <unit> --status=progress` and `ctx unit get
  <unit>/task/<slug>` (the text view of task show drops REFS, which the engine
  scores) into its own scratch file, and the engine runs once per task, so a
  unit with two in-progress tasks prints two blocks; a named task is nudged
  whatever its status (the force). The backlog-file form keeps its one-backlog
  first-IN_PROGRESS read, names repos alone, and refuses `--task`; a record
  artifact is read through its unit, never as a file, so the unit form is the
  way to nudge the record's own tasks. The foreign-root guard retires with the
  storage library's root list it read: the doorway opens this module's own
  namespace alone, so no other module's declaration is consulted.
- The write verbs run one pipeline in `docs-io.sh`: the arguments parsed
  (`docs_parse`: the verb's control flags, every other `--<field>=` as a field
  action, a control another verb takes included, so `ctx docs entry` sets a
  component's kind with `--kind` while `ctx docs new` keeps `--kind` as the
  doc kind; a field action is carried in the environment as `EDIT_A_<n>`, `EDIT_F_<n>`,
  `EDIT_V_<n>`, a `--stdin=<field>` value kept in a scratch file the engine reads as its payload operand, so a body of any size meets no environment limit); the repo's docs and their fingerprints read through one `ctx _data list` and one `ctx _data get --raw` per key (bytes and fingerprint in one call); one edit by `docs-edit.awk`
  (operands `part=1 <scripts/doc.grammar> part=2 <doc> part=3 <payload>`; only
  the grammar's `#%` schema lines are read; the request through the environment,
  never `awk -v`; the whole new doc on stdout, the note or the refusal on
  stderr, rc 1 on a refusal); the result audited by `docs-audit.awk` over its
  repo in that read tree (errors name
  `docs/<repo>/<slug>.md`); the repo's key set re-listed; then one `ctx _data batch` putting every doc read, each
  conditioned on its fingerprint, the edited doc on its new bytes and a new doc
  on `--if-match=absent`. A conflict from any condition, or a key set changed
  since the read, retries the attempt from the read, bounded at five; a
  create-only conflict refuses `ERR_ENTITY_EXISTS`. Nothing lands on a refusal
  and no lock is held across calls. A result equal to the stored doc writes
  nothing. `replace` and
  `ids` run the edit over every doc of their scope, check the counts
  (replace: the total must equal `--count`), audit every touched repo in its
  read tree, then commit one batch over every touched repo, retried whole on a
  conflict. The grammar asset resolves beside the module
   (`$DOCS_DIR/doc.grammar`), never from `CTX_ROOT`; the extension's module copy
   carries it in the suite sandbox, so no separate staging exists.
- `docs-edit.awk` addresses what the schema names: an entry by its key (the
  id of an id-keyed block, the first field's value, `<from>><to>` for
  data_flow, `<direction>:<key>` for edges, or `#<N>`), a rule by
  `<category>/<rule-slug>`, a block by name; a new entry's id is
  `<slug>-<letter>-<token>`, the token five characters of `0-9a-z` from a
  Lehmer generator (16807 modulo 2147483647, exact in every awk's doubles, so a
  seed draws the same token on every awk, which `rand()` does not), drawn
  again while the doc or the run already holds it; the IO helper seeds each
  engine run that can mint an id (`entry`, `ids`) with `DOCS_ID_SEED` when set,
  else four bytes of `/dev/urandom`, else the process id beside the clock,
  passed as `EDIT_SEED`, which the engine reads as 0 unless it is a whole
  number, so no seed leaves the generator outside its states; a numbered id
  `<slug>-<letter><N>` stays valid and `--id` takes either form; a field an
  entry lacks lands at its schema position; a text value with a newline renders as a block scalar and
  a field written as one keeps that form; every untouched line passes byte for
  byte, and a doc without a final newline keeps it so.
- Each verb's `help/<verb>` file carries the `summary:`, `usage:`, and `help:`
  lines; `ctx docs help` and `ctx docs help <verb>` render them. Help is
  engine-owned: a sole `--help` or `-h` after a verb prints that table rc 0,
  and a bare `help` is the verb's slot value (`ctx docs search help` searches it).
- A bare `check` or `nudge` refuses loudly instead of reading standard input
  as an empty corpus; a bare `audit` reads the whole corpus through the
  driver.
- The delta source: git, under every driver. No driver keeps a change log
  (the storage contract describes posix exactly), so `check` and every gate
  form read the delta from git, and a store driver, which keeps no corpus
  file, reads every claimant untracked: a changed governed file whose
  claimants are all untracked reports `UNTRACKED CLAIMANT` and the
  process-owned clean, its reconciliation the docs-drift flow's, exactly as
  posix with an untracked corpus. The retired `ctx docs changes` verb meets the
  engine's unknown verb refusal.
- Split by source: in the deltas the gate builds from git (the default form,
  `--since`, `--drift`) a doc rides only at its path under the declared
  folder, so a tracked adopter file at a doc's logical address elsewhere is an
  ordinary file; in a caller's list (the check verb's stdin, `gate --stdin`)
  the logical spelling rides too, since agents and people name docs by their
  logical address. The engine takes the source as `-v logical_rides=1`
  (callers' lists) or none (git's halves); at `docs` the two spellings
  coincide.
- The gate's delta: the default form reads the working tree (the workspace
  root's `git diff`, `git diff --cached`, and untracked files, plus each child
  repository's), so a clean tree hands the check an empty delta and proves
  the audit half alone; the gate then prints `[GATE NOTICE] the delta is
  empty (a clean tree)` on stderr. `--since=<rev>` (the default form only)
  proves a committed range: the root's half becomes `git diff --name-status
  <rev>` (from `<rev>` to the working tree, rename lines as git prints them)
  plus the untracked files, the child repositories keep their working delta
  (a notice names them). Git carries the corpus half only where the workspace
  tracks the corpus at its declared folder; an untracked corpus rides no
  delta, whether git ignores it (the corpus-untracked law's posture) or not,
  since `docs_untracked_half` leaves the corpus docs under the declared folder
  out of the root's untracked files; every governed file's claimants then read
  untracked and the check reports `UNTRACKED CLAIMANT` with a process-owned
  clean, and under `--since` a notice names that limit (the corpus docs `git
  ls-files` does not list). An empty range prints its own notice. The notices
  go to stderr; stdout and the exit code stay the check's.
- The governed set: the check governs the code extensions of `CODE_EXT_RE`
  (`awk` among them) and every extensionless file (a non-empty basename with
  no dot after its first character) whose first line starts with `#!`, plus a
  depth-1 `docs/*.md` a doc claims; `EXCLUDE_RE` applies first, and an
  extensionless file without a shebang stays out. The first line is read on
  the shell side: `docs_delta_shebangs` walks the staged delta (both sides of
  a rename), reads each extensionless path that is a readable regular file
  under the workspace root (`[ -f ]` and never a symbolic link, which git keeps
  as its target path and whose target may lie outside the root; the first line
  by `IFS= read -r`; a path with a `..` segment is skipped), and writes the
  scratch list `shebangs` (one `shebang` or `plain` line per path) that the
  engine reads by name from `DOCS_SHEBANG_LIST`, so no engine line opens a code
  path and a folder in the delta never fails the engine. A path the list
  cannot vouch for (deleted, absent, a folder such as a submodule, an embedded
  repository's `<dir>/` line, a symbolic link) counts only when a claiming doc
  lists it exactly. `check` and every
  gate form draw the list from the delta they staged; under `--drift` the
  first line is the working tree's copy, so an incoming new script reads
  ungoverned until it lands; the gate's `--test-matrix` keeps the extension
  rule alone.
- The dead sources: a deleted file a header source lists exactly, and a glob
  source that claimed a deleted path (by the glob rule, never by equality,
  even when the same doc lists the path exactly) and no longer matches any
  file. `process_doc_sources` keeps testing every source of a deleted path and
  records each such glob once per doc (`claim_glob`); `judge_globs` reads the
  scratch list `universe` by name from `DOCS_UNIVERSE_LIST` (one `listed` or
  `unlisted` line per repository, `.` the workspace root, and one `path` line
  per path), beside the shebang list, so no engine line lists a tree. The
  verb draws it (`docs_delta_universe`, called beside `docs_delta_shebangs` by
  `check` and every gate form but the matrix) only when the staged delta holds
  a `D` or `R` line, and always sets the variable, empty when nothing is
  drawn, so an inherited value never reaches the engine; the matrix clears
  both scratch lists; an absent or empty list skips the test, which keeps the
  engine tests and the gate's matrix as they were.
  Each repository's listing (`docs_universe_repo`: the root, then the
  children `docs_children` lists, the same discovery the gate's three loops
  read) is `git ls-files -co --exclude-standard` minus `git ls-files -d`, both
  with `core.quotePath=false`, under `GIT_CEILING_DIRECTORIES` set to the
  folder's parent, and decoded by `docs_delta_decode`, relative to the
  repository and under its prefix, a nested repository's or worktree's
  `<dir>/` line dropped; a repository git lists nothing for (a folder with no
  `.git` of its own, even inside an enclosing repository) reads `unlisted`.
  The delta's deleted and renamed-away paths leave the list and its added and
  renamed-to paths join it, so the universe is always the working tree. A
  child repository's doc reads the paths under its `projects/<repo>/` or
  `<repo>/` prefix, stripped; a workspace doc reads every path. A candidate's
  repository is the child its deleted path lies in (a child's doc) or the
  child its glob's literal head lies in (a workspace doc), else the root; an
  unlisted one is named on stderr under `DOCS_UNIVERSE_LABEL` (`[CHECK
  NOTICE]` or `[GATE NOTICE]`), a listed one with no surviving match prints
  one `DEAD SOURCE` line per doc and glob and counts once. The prefilter
  `source_prefix` (in `docs-glob.awk`) never rejects a path the glob rule
  accepts. `--drift` sets `GATE_DRIFT` and skips the test with a notice.
- The doc touch: a corpus doc rides a delta at the start of a delta path, at
  its path under the declared folder, or at its logical address
  `docs/<repo>/<slug>.md` in a caller's list.
  A path that merely ends in that shape (a test sample, a child repository's
  own guides under its `projects/<repo>/` or `<repo>/` prefix) is code to the check, never a doc touch: it freshens no
  claimant and triggers no blanket.
- What a clean verdict cannot see: coverage is glob membership over the
  header sources, so a broad glob (`extensions/**`, `tests/**`) covers every path
  under it and the check never names the glob that matched; and under
  posix a riding doc whose slug is `architecture` or `overview`
  freshens every claimed file of its repo, and any riding doc of the
  workspace repo freshens every claimed file of every repo; the slug and the
  repo decide, never the doc kind. Both print `FRESH (BLANKET)` and an
  `ARCH-COVERED` count in the body, while the verdict line and the exit code
  read as a real clean. The check's output stays as it is; a reader who needs
  ownership reads the owning doc of each changed path and checks that its own
  claimant rode the delta.

## Workspace root

The instruments resolve the workspace root in this order:

1. `DOCS_WORKSPACE_ROOT` (explicit override);
2. `CTX_ROOT` (exported by the engine at dispatch);
3. standalone: walk up from the script to the `.contexture` drawer's parent.

`docs-io.sh` resolves it once for every verb and hands the same root to the
private data doorway (the engine runs the call from that root with `CTX_ROOT`),
so the corpus the driver serves and the root the verb reports agree. The
doorway's resolver and its answers need no library or decoder from the core:
the module's own `scripts/docs-codec.awk` reads them. The calls use the module
folder the engine exports, so the docs module works under the modules root and
the extension root alike; the grammar asset is the one path resolved beside
the module. The gate's git
aggregation reads from that root; the corpus reads go through the driver
(under posix the corpus is `<root>/.contexture/docs/<repo>/<slug>.md`, the
docs namespace's declared root; the repository's own `docs/` folder belongs to
people and is never read as the corpus).
`DOCS_PRODUCT_REPOS_DIR` (default `projects/`) selects the multi-repo product
directory, read by `docs_children` for the gate's scans and the check's dead
glob universe alike.

## Grammar and sample

- The corpus grammar: `scripts/doc.grammar`, a private asset inside the module;
  the write verbs and the audit enforce it, and no agent-facing surface points
  at a shared template. The suite stages the module whole, carrying the asset.
- The docs discipline's own rules ride the module's `laws` (the output rules)
  and the two rhythms (the authoring and drift procedures); the module seeds
  no conventions doc, and a workspace that keeps rules of its own writes them
  through `ctx docs new` and `ctx docs rule` (under posix a doc lands under
  `.contexture/docs/<repo>/`).
- The install hook is the one time root move guard alone: under posix, when the
  corpus is empty while a corpus doc written at the old root (a
  `docs/<repo>/<slug>.md` whose first line is the `@doc` line naming its own
  slug) still sits in the repository's docs folder, it exits rc 1 naming those
  repos and `docs/adoption.md` (Updating), so the installer stops rc 2 with the
  overlay and its record in place; the same install after the move passes. The
  guard reads the corpus only through `ctx docs query --index`, never runs under
  a store driver, and leaves with the idea `retire-docs-root-move-guard`.
- The extension's `tests/sample/` corpus is reference data only: five fictional
  docs (a workspace conventions doc among them, which the rule cases read)
  plus a demo backlog used by the nudge walk and the tests. It is never copied
  into a workspace.

## Tests

The extension's tests are the vitest project `docs-discipline` in
`extensions/docs-discipline/tests/`, run from the repository's `tests/` folder
(`bun run test:docs-discipline`; `tests/README.md` there describes the
harness). Every test stages a sandbox under the workspace's `.contexture/tmp/`
from the shipped copies alone: the runtime, the unit and lane modules, and the
storage core from `base/`, this module (its grammar asset riding inside it)
from the extension, and under a store driver the test suite's fixture driver part
with `storage.driver: fixture`; the engines run under the system awk. The logic runs
once, on posix. `unit/` drives each engine alone over files: `docs-edit.awk`
against the `tests/write/` goldens (every success byte for byte, every
refusal) and the opaque ids under a fixed seed (the draw, the draw again past
an id the doc holds, a seed that is not a whole number drawing as 0, `--id`
in either form and the shapes it refuses, an opaque key, `ids` keeping every id present), `docs-audit.awk` (an opaque
id's duplicate across the repo among its cases), `docs-query.awk` and
`docs-nudge.awk` against
committed expected output under `unit/expected/` (regenerated with
`DOCS_WRITE_EXPECTED=1` and read by hand), the owner rule of `query --file`
over the `tests/fixtures/owner` corpus (an exact later source over a broad
earlier glob, a narrower later glob, the fewer wildcards, the corpus-order
tie, a repo prefix, a substring that claims nothing, and without a repo
argument a child repository's exact source over a workspace glob and a
workspace doc's exact child path over the child's glob, and a workspace doc
reading a `workspace/` path as given, as the check reads it UNCOVERED),
`docs-check.awk` over the gate
matrix's eight scenarios, the twelve capture deltas, the git delta's blanket
and untracked claimant, the doc touch at the start of a delta path under the
declared folder and in a caller's list, and the governed set over a
planted shebang list (the shebang script, the `.awk` engine, the plain file,
the exclusions first, a claimed script's `STALE DOC`, a deleted path listed
exactly, after a broader glob of the same doc too, the folder and `<dir>/`
lines), and the dead glob test over a planted universe list (one line per doc
and glob with its count, the glob beside the exact line of the same doc in
either source order, a
listed survivor, an unrelated glob never tested, an absent or empty list
skipped, the prefilter's optional character, a child doc's stripped prefix,
a workspace doc's union, and the unlisted root and child named in the
notice),
and the pure helpers of `docs-io.sh` (`docs_children` over the product folder,
the flat form, `DOCS_PRODUCT_REPOS_DIR`, and the gate reading it in its three
loops). `static/` runs the single-door census
(`tests/census.awk` over `tests/census-allow.txt`, with three planted
bypasses), the grammar agreement check (`tests/grammar-agreement.awk`, with
two plants), the flag collision check (`tests/flag-collision.awk`: every
grammar field named like a value control stays settable through each field
verb that does not take that control, the by-design id pairs of `entry` and
`pitfall` allowed, with four plants), the one home of the glob rule (only
`docs-glob.awk` defines its functions), and the package shape. `integration/` drives the verbs end to
end: one success per write verb with its stored bytes, the opaque ids
(`DOCS_ID_SEED` and its draw again, a removed highest id never handed out
again, two unseeded adds drawing apart, either form named by `--id`,
addressed, and refused a second time), `remove --dry-run`
printing the doc and writing nothing, the write pipeline's
refusals leaving the stored doc unchanged, a dispatched verb SIGKILLed while
it holds its scratch leaving nothing after the next dispatch, the read verbs
and their misses,
the check verb's shebang read under the workspace root from a working folder
elsewhere, the check verb over a plain quoted git delta (a non-ASCII path, a
quote and a backslash, the control-character notice with a rename's readable
side), the unit-form nudge against the backlog-file form, the nudge's named
tasks and in-progress default (the force, the empty default, an unknown task's
refusal), the handler files on the unit's points (a task add prints no nudge, a
start one, complete, reopen, and drop none, a load's last page the in-progress
tasks, and a failing nudge warns without blocking), the part hooks,
and the gate (the matrix with an empty `TMPDIR` watch, the git mode in a
workspace with its own repository, a shebang script in the default delta,
the clean-tree notice, the drift warnings, `--drift`
over a bare remote, the quoted paths in every form (a non-ASCII path at the
root and in a child repository, a quote and a backslash path beside a tab
path's notice, a quoted `--stdin` delta, an incoming non-ASCII path under
`--drift`), an unignored untracked corpus in the working delta, and `--since`
over a committed range: STALE for a code-only commit, FRESH with the doc in
the commit, a rename's dead source and uncovered new path, an ignored
corpus's untracked claimant with its notice, an unignored untracked corpus
read the same way, a committed non-ASCII change's STALE, an empty range, a
child repository's working delta with its notice, and the refusals), and the
dead glob test end to end in git sandboxes (`integration/dead-globs`: the
check verb's verdict and its survivors, tracked, untracked, added, and
renamed to, never an ignored file or a deletion still in the index, quoted
survivors, an inherited list never reaching the engine, a parent workspace
whose root is no work tree with a listed child and a broken one, a root
inside an enclosing repository that ignores it read unlisted, a custom
product folder the check and the gate share, a nested repository's `<dir>/`
line, and the gate's default, `--since`, `--stdin`, notice, and `--drift`
skip, an inherited list reaching neither `--drift` nor the matrix). `fault/` configures a planted driver that declares no store, so
every read verb refuses rc 2 with the doorway's line naming the missing store family. `integration/corpus-root.test.ts` installs the module plainly, its
corpus in the drawer, and under an alias, its corpus under `kb`, each: a
tracked corpus's STALE and FRESH, an untracked corpus's process-owned clean,
the check over a stdin delta naming a doc by its path there and by its logical
address, an untracked doc beside a tracked claimant, the `--since` untracked
count, an adopter file at a doc's logical address read as an ordinary file in
the gate's git halves, and a foreign module's unreadable data file not refusing
the gate or the check; a declared folder holding a dollar sign and glob brackets reaching
git as its own bytes; and one holding a double quote, which git quotes in the
paths it lists, keeping the `--since` count and the untracked half true. `integration/root-move.test.ts` proves the drawer root
beside an adopter's own docs folder (a tracked guide and nested pages never
read as docs, keys, or strays) and the one time move with its install hook
guard: an update before the move refused with the overlay in place and the old
place untouched, the move then the same install passing with
the index and every projection equal, the move first keeping every doc byte,
the move form refusing an existing target, a fresh install beside pages that
are no corpus docs passing and seeding nothing, two planted repos named, and a
store driver never refusing. `store/` keeps the
cases under a store driver, the fixture driver: the corpus written through `ctx docs write` with the
docs folder removed and read back unchanged through `ctx docs write --replace
--dry-run`, the gate on the git path (a code change alone reading `UNTRACKED
CLAIMANT` and the process-owned clean with the same lines posix prints, a doc
written through the store never riding, the `--since` notice, `--stdin`), and a
parity smoke of the read verbs against the engines' expected output. Needs: POSIX
awk and sh, `base/` beside `extensions/`, and git.

## The gate's matrix

`ctx docs gate --test-matrix` builds its fixtures in the verb's own scratch
(`docs_scratch`: inside the per-verb root when dispatched, removed on exit),
plants a local repository inside them for the claimant trackedness probe,
writes nothing outside them, and exercises the check over eight self-planted
scenarios; the suite points `TMPDIR` at an empty watch folder and proves it
stays empty. The default gate run aggregates the live git delta (workspace root
plus every child repository), with the store's corpus half under a store
driver; `--since=<rev>` aggregates the root's committed range from `<rev>` to
the working tree instead; `--drift` evaluates the incoming remote delta; `--stdin` takes a piped
name-status list. The matrix runs the engine in its git mode on every driver
(its fixture is files by construction).
