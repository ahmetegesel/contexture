# docs-discipline: the corpus-first documentation extension

The docs-discipline extension packages a typed-block documentation corpus that
agents read before code, a `docs` module whose read verbs index, project,
read, check, nudge, and gate it and whose write verbs change it block by block, each write schema-checked and audited
before it is stored, and a close gate that fails when a code change lands
without its doc update. The eighteen verbs, the five hook lines (scope-in-hand, load-end, install,
uninstall, upgrade), and the readiness check run as one std-only Rust binary,
version 1.16.1 declaring data format 2, installed prebuilt for the six release
triples and declared through the extension's six `# binary:` lines; the only
host tool it spawns is git, for the change-aware check and gate. The corpus is
held as declared records over the configured storage driver (doc, member_source,
rule, entry, and repo_version records in the docs namespace), read and written
through the private record door: no runtime, no network, no vendor glue. Adopt it when agents working in your
repositories should consult a corpus instead of rediscovering the codebase by
grep.

## What it is

The mechanism in one paragraph: every repository gets unit docs addressed
`docs/<repo>/<slug>.md` written per the docs module's grammar (a private
asset inside the module, enforced by the write verbs), and the workspace gets its own docs addressed
`docs/workspace/<slug>.md` (the map, and the workspace's own conventions when it keeps one); the configured
storage driver holds them as declared records (the doc, member_source, rule, entry,
and repo_version containers in the docs namespace, beside the other modules' data,
so the repository's own `docs/` folder belongs to people; a store driver package's
driver in its own storage; driver extensions are off until the storage move is
reworked, so a driver extension's install refuses at either record format) and every
verb reaches them through it; the write verbs
change a doc block by block; `ctx docs search` finds the entities a term names and `ctx docs get` prints one; `ctx docs query` serves the index, the projections, the lookups, and the
rule and pitfall views; `ctx docs check` compares a git change delta against
the corpus (coverage, freshness, and dead sources: a deleted file a doc still
lists exactly, or a glob source a deletion left matching no file in the
working tree); `ctx docs gate` runs the audit
and the check as one close check; `ctx docs nudge` extracts a scope's
intent and injects the matched docs, the top pitfalls, and (on setup verbs) the
owning repo's run, build, and test targets; in the unit form, when the corpus
holds `workspace/conventions`, one line leads the output naming the workspace
conventions, their summary, and the read command that serves it.

| verb | what it is | engine (private) |
|---|---|---|
| `ctx docs query` | the retrieval CLI: index, projection, section, owner (the most specific claimant by the check's own glob rule), rules, pitfalls, edges; `--entry <block>/<key>` prints one entry's raw lines, the key as written or in the encoded form a search row prints; the retired `--search` form refuses naming `ctx docs search` | the binary (the `query` module over `glob` and `edit`) |
| `ctx docs search` | the entity search: `"<term>"` by the shared exact rule (a case-insensitive substring of one line), one row per matching entity, every keyed entry its own entity under its encoded key and every other line on the doc's header entity (module, container, type, id, address, snippet, read; the module, the address owner, and the read name the module's installed name, `docs` unless it is installed under an alias, as its install hook and its unit hooks reach its verbs by that name), `--repo=`, `--type=`, `--mode=exact`, `--limit=` (default 20), `--json` answering `{query, mode, total, rows}`; zero hits is rc 0; the word `help` is a query like any other, alone or with arguments after it, as `ctx search` hands it; a query cannot begin with a dash, which reads as a flag and refuses (no end of options marker, a stated limit) | the binary (the `entity` module over the grammar) |
| `ctx docs get` | one corpus entity whole by its path `<repo>/<slug>/<key>` (an entry's id, `rule/<category>/<rule-slug>`, `<block>/<key>` for another keyed entry, or `header`, whose blocks render in grammar block order with entries by name from the doc, member_source, rule, and entry records), its stored lines quotes kept; the read a search row names. The key rides encoded: every ASCII byte outside letters, digits, and `- _ . / : , + @` is written `%XX` in uppercase hex, every other byte kept, so an address is one token and its read runs pasted into a shell unquoted (`ctx docs get workspace/system-map/components/store%20module`); a key spelled as one token with no percent sign also answers that spelling, the address written before the encoding | the binary (the `entity` module over the grammar) |
| `ctx docs read` | the doc printed from its records at the logical address: `<repo> <slug>` or `docs/<repo>/<slug>.md` prints the assembled doc (blocks in grammar block order, entries by name) and nothing else; `--hash` prints one line per selected doc, `docs/<repo>/<slug>.md<TAB><sha256 of the printed doc>`, selecting the whole corpus, a repo, or one doc; the hash is computed in docs-core from the printed doc | the binary (no engine) |
| `ctx docs audit` | the grammar and integrity audit: header, blocks, indentation, rule fields, the pitfall required fields and class/severity enums, symbol-only evidence, duplicate ids | the binary (the `audit` module) |
| `ctx docs check` | the change check: coverage, freshness, and dead sources (a deleted file a header source lists exactly, or a glob that claimed a deleted path and matches no file of the working tree after the delta) over a status-prefixed delta | the binary (the `check` module over `glob` and `delta`) |
| `ctx docs gate` | the close gate: audit then check over the aggregated working-tree delta (a committed range with `--since=<rev>`, or the incoming remote delta with `--drift`), plus a self-planted eight-scenario matrix | self-contained |
| `ctx docs nudge` | the scope nudge: reads scopes in hand as JSON data through `ctx unit task list <unit> --status=progress --json` and `ctx unit get ... --json`, printing matched docs, top pitfalls, forced setup targets, and (in the unit form, when the corpus holds `workspace/conventions`) one leading conventions line; bound to scope-in-hand and load-end | the binary (the `nudge` module) |
| `ctx docs new` | a doc holding only its header (first extraction, block by block) | the binary (the `edit` module) |
| `ctx docs write` | a whole doc from stdin (first extraction, or `--replace` for a deliberate rewrite) | the binary (the `edit` pipeline and `audit`) |
| `ctx docs header` | header fields without a read: `--add-source`, `--remove-source` (the UNCOVERED and DEAD SOURCE fixes: a dead exact path or a dead glob removed, or the glob replaced by one that claims the renamed code), keywords, children, description, role, upstream, parent | the binary (the `edit` module) |
| `ctx docs rule` | a `@rule` block by `<category>/<rule-slug>`: add, change fields, remove | the binary (the `edit` module) |
| `ctx docs pitfall` | a `@pitfalls` entry by its repo-unique id: add (id assigned), change, retire | the binary (the `edit` module) |
| `ctx docs entry` | one entry of any list block by its key (an id, a first field's value, `<from>><to>`, `<direction>:<key>`, or the generated record id of a keyless entry; a key also in the encoded form a search row prints): add at the block's end with a drawn id, change fields (a component's kind through `--kind`; a key field never changes in place), remove with `--reason=<text>`; the placing flags `--after`/`--first` and the place `#<N>` are gone | the binary (the `edit` module) |
| `ctx docs section` | a whole block from stdin: replace or create; `--remove --reason=<text>` removes (rare) | the binary (the `edit` module) |
| `ctx docs replace` | counted exact replacement over a doc, a repo, or the corpus (sync sweeps; the total must equal `--count`) | the binary (the `edit` module) |
| `ctx docs remove` | a whole doc and its pieces out of the corpus with `--reason=<text>` (`--dry-run` prints the doc it would delete and writes nothing) | the binary (no engine) |
| `ctx docs ids` | the one-time migration: keyless contract rules and responsibilities gain `<slug>-r-<token>` and `<slug>-o-<token>` ids by removing the generated-id record and creating the id-keyed record in one write list with the fixed reason `keyed by ctx docs ids` | the binary (the `edit` module) |

The help surface is engine-owned: `ctx docs help` lists the eighteen verbs and
`ctx docs help <verb>` prints that verb's usage and detail lines; a sole `--help` or
`-h` after a verb prints the same table rc 0, and a bare `help` is its slot's value.

What lands where:

| piece | what it is | lands as |
|---|---|---|
| `.contexture/extensions/modules/docs/` | the standard module folder: the module file version 1.16.1 declaring data format 2, the eighteen `# command:` lines, and the five `# hook:` lines (scope-in-hand, load-end, install, uninstall, upgrade) all naming `bin/docs`; the 25 declaration files under `declarations/`; the laws; the data declaration; one `help/<command>` file per verb; the corpus grammar as the private asset `scripts/doc.grammar`; and `bin/docs`, the installed Rust binary (the installer copies it from the extension's `rust/dist/<triple>/docs`; never tracked) | install (module part) |
| `AGENTS.workspace.md` | retired: no root overlay fragment ships; the laws, layout, boot, and close live in the module's laws file | retired |
| `.contexture/extensions/rhythms/docs-authoring.md`, `.contexture/extensions/rhythms/docs-drift.md` | the two procedure rhythms | install (rhythms part, written as rhythm records keyed `docs-discipline/<name>`) |
| `docs/work.md` | the docs-shaped work rhythm: the canonical 10 steps with the docs discipline at EXECUTE and REVIEW | reference (write it through `ctx rhythm write work` to own it; the starter-rhythms extension ships its own `work` record) |
| `tests/sample/` | the fictional two-repo demo corpus (a workspace conventions doc among it) plus a demo backlog | reference (never copied) |
| `tests/` | the extension's vitest project `docs-discipline`: the verbs end to end on posix (`integration/`), the read refusal on a driver without a store (`fault/`), the corpus round trip and parity cases on posix (`store/`), and the package shape (`static/`); the eight fixture-driven git path and guard cases retired, their behavior proven by docs module unit tests handing a folder, an alias, and no folder; the engines' behavior cases and byte goldens live in the crate's Rust tests | reference (never copied) |
| `tests/write/` | the edit engine's seeds, payloads, and goldens: every write verb's result byte for byte | reference (never copied) |
| `rust/` | the crate: `docs-core` (the engines) and `docs` (the binary); its `dist/<triple>/docs` files are the six release payloads, built by the release workflow, never tracked | reference (never copied) |
| `README.md` | this onboarding document | reference |

The edit engine is one Rust implementation, so a header, rule, entry, section, or ids
write stores the same bytes on every host; the Rust tests hold the goldens. The
audit's block scalar body is the opening field's indent plus two, so a sibling field or an id
line after a block scalar is still audited; a blanket four-space body test would swallow it
after a nested block scalar.

## Common shapes (reference rows)

The verbs are the same everywhere; the layout and the docs mapping
differ. These rows are the common shapes, not prescriptions: the mechanics
below are the extension's reference defaults, and the adoption reads the actual
repo structure and calibrates the copied module on the spot where the
repo differs (recording the local deltas so a future re-copy re-applies
them).

| shape | code lives | docs live | sources mapping | notes |
|---|---|---|---|---|
| parent multi-repo workspace | product repos under `projects/` | the `workspace` repo plus one `<repo>` per product repo (`.contexture/docs/<repo>/` under posix) | non-workspace docs are repo-relative (`src/...`); the reference check prefixes them with `projects/<repo>/` | the `projects/` gitignore lines apply; the gate aggregates the workspace root and every `projects/*/.git` |
| single-repo workspace | one repository at the workspace root | the `workspace` repo, the repo's unit docs included (`.contexture/docs/workspace/` under posix) | `repo: workspace` with root-relative sources (`src/...`); a corpus with named namespaces (for example `repo: app` at the root) calibrates the check's mapping on the spot | the reference check maps `repo: workspace` docs against the workspace root, non-workspace docs through the prefix; no `projects/` aggregation |
| monorepo | one repository, many packages | the `workspace` repo | `repo: workspace` with package-scoped globs (`packages/<name>/**`) | map each package as a unit; same mechanics as single-repo |
| standalone repository | the repository is its own root | the `workspace` repo | `repo: workspace`, root-relative sources | the drawer ships inside the repository; same mapping as single-repo |

The gate's scanners follow the shape: product repositories under `projects/`
are scanned through the `projects/<repo>/` prefix; when `projects/` is absent
the workspace root's child repositories are scanned directly (flat); and when
the workspace root itself is a repository (single-repo, monorepo, standalone)
it is scanned as one, its paths root-relative so `repo: workspace` docs claim
them. The default run warns about drift in these repositories on stderr;
`--drift` evaluates their incoming remote delta.

## Adoption

The extension is adoption-gated: Assess reads the workspace, Propose renders the
findings and takes the human's go, Execute lands the confirmed plan, and
Verify proves it. The sections below are the whole flow; nothing is copied
before the verdict.

## Assess

The agent reads the workspace and answers, without writing anything:

- Which topology row matches: several repositories, one repository, or one
  repository with many packages?
- Is there a workspace root distinct from the product repositories, or is the
  repository itself the root?
- Does the tree deny by default (`*` near the top of `.gitignore`), and does
  a contexture overlay (`AGENTS.workspace.md`) already exist?
- Which repositories exist, and which one needs docs first?
- Which code extensions does the tree use? The coverage filter counts a
  broad default set of code, markup, style, shell, awk, SQL, and IDL
  extensions (the list lives in the crate's `check` module, `CODE_EXT_RE`)
  and every extensionless script whose first line is a shebang (`#!`),
  skipping test files and generated markers (`*.min.*`, `*.generated.*`); a
  stack outside the set extends the list before the coverage claim holds. The
  test and generated exclusions are reference defaults: compare them with the
  repo's test conventions and calibrate on the spot.
- How does the repo's structure differ from the reference mechanics? The
  mapping (the `projects/<repo>/` prefix), the exclusions, and the matrix
  fixtures are reference defaults; where the repo differs (a single repo
  with named namespaces, its own test layout), the adoption adapts the
  copied module on the spot and records the local deltas so a future
  re-copy re-applies them.
- Should the close gate be wired into a harness trigger, or run manually at
  close? The nudge rides the unit module's hook points; the gate ships no
  trigger, and the wiring is the adopter's choice.

## Propose

Render the findings to the human and ask for the go. Cover:

- the topology and the docs mapping this implies;
- the copy list (the module, its grammar riding inside it), the merge list (the
  gitignore lines), and the seed list (the first unit docs, plus a conventions
  doc when the workspace keeps rules of its own);
- who owns the close gate: the gate runs when a unit closes, manually or via
  the adopter's own trigger;
- whether the work rhythm should become the standing default (an
  optional overlay line) or stay an invoked rhythm;
- what the verify run will prove before any real work depends on the extension.

## Execute

Labels: `copy` means the file lands as shipped; `merge` means its lines go
into an existing file; `seed` means it is starting content to adapt; and
`reference` means it stays behind.

1. Install the package into the extension root, on the human's go at the act:

   ```sh
   ctx extension install docs-discipline
   ```

   The installer overlays `.contexture/extensions/modules/docs` (the grammar
   rides inside the module as `scripts/doc.grammar`) and writes the two
   procedure rhythms as records of the rhythm module's container keyed
   `docs-discipline/<name>`; it records every installed path and writes no
   corpus doc: the docs discipline's own rules ride the
   module's laws (the output rules) and the two rhythms (the authoring and
   drift procedures). Updating from a release that kept the corpus at
   `docs/<repo>/`: move each corpus repo folder into `.contexture/docs/` before
   the update (`docs/adoption.md`, Updating); when the configured driver answers
   a place folder through the private doorway, while the corpus the module
   serves is empty and a corpus doc still sits at the old place, the install
   hook refuses naming those repos, the installer stops rc 2 with the overlay
   and its record in place, and the same install after the move passes (a
   temporary guard, retired in a later release). A driver answering no folder
   or a refused doorway skips the guard, and the install starts no driver-name
   query. The same hook reports the
   readiness answer first: with no git, or outside a git repository, it prints
   `warning: the extension's readiness probe answers partial: <line>
   (installing)` and the install continues, as the retired manifest probe line
   did. The docs-shaped work rhythm stays reference material at `docs/work.md`.
   The verbs run through `ctx` on the PATH (or `CTX_BIN` when the running binary is elsewhere).
   The module resolves the workspace root from the engine's `CTX_ROOT`
   (override with `DOCS_WORKSPACE_ROOT`), so an adopted copy always reads the
   workspace it is invoked in.

2. The docs-shaped work rhythm is optional: write `docs/work.md` into the
   workspace's own rhythm copy through `ctx rhythm write work < work.md` to own
   and edit it, and make it the standing default by adding one overlay block,
   `@append @rhythms` with `default: work`. The install writes only the two
   procedure rhythm records keyed `docs-discipline/<name>`; the starter-rhythms
   extension ships the generic `work` record under its own key, so the two
   packages never collide.

3. Nothing merges into the workspace overlay: the docs laws and the layout,
   boot, and close clauses ride the module's `laws` file, and the compose
   composes them into the generated law layer. Merge the gitignore lines below
   into `.gitignore` where the tree denies by default. Skip any line the
   workspace already allows (the contexture base normally allows AGENTS.md and
   AGENTS.workspace.md).

   The guide lines apply when you track `docs/*.md` guides under a
   deny-by-default `.gitignore`. The agent-facing corpus is untracked by
   default: under posix it sits in the drawer at `.contexture/docs/`,
   which a tree re-including the drawer (`!/.contexture/**`) re-ignores beside
   the scratch line; a corpus kept under a driver answering no place needs no
   line, since no corpus file lives there, while a file driver's place folder
   is its own path to ignore. A workspace may instead commit its corpus to
   share it through git (drop the `.contexture/docs/` line, or whitelist
   `!/.contexture/docs/` and `!/.contexture/docs/**` where the drawer is denied):
   the check then keeps its STALE DOC and FRESH verdicts, and a later store driver
   install would move the corpus out of that folder, which git sees as deleted
   files, so the switch is a team decision. Driver extensions are off until the
   storage move is reworked, so a driver extension's install refuses at either
   record format before any file lands.

   ```gitignore
   # the extension drawer: the module (its grammar rides inside it); scratch and the
   # agent-facing corpus (posix keeps it in the drawer) re-ignored
   !/.contexture/
   !/.contexture/**
   .contexture/tmp/
   .contexture/docs/

   # guides at docs/*.md stay tracked
   !/docs/
   !/docs/*.md

   # multi-repo layouts only: the projects/ directory itself ships (with a
   # keep file, since git cannot track an empty directory); its contents stay
   # ignored: each product repository under it is its own git repository
   !/projects/
   !/projects/.gitkeep
   ```

4. Seed the corpus through the write verbs, which check each doc against the
   grammar and audit it before the configured driver stores it: a workspace
   map for the tree (`ctx docs write` for a whole draft, or `ctx docs new` and
   the block verbs, per the module's grammar), then one unit doc per
   repository, then the operational doc for the repository whose setup
   targets the nudge should force. A workspace that keeps rules of its own
   (commit style, secrets, typography) writes them as a conventions doc
   through `ctx docs new` and `ctx docs rule`; the docs discipline's own rules
   need no doc, since the composed docs laws and the rhythms carry them. Under posix each write lands as
   `.contexture/docs/<repo>/<slug>.md`, its logical address `docs/<repo>/<slug>.md`.

5. Keep `tests/sample/` and this README as references: the sample is
   fictional and never part of the adopted corpus; `tests/` holds the
   extension's own vitest project (the binary's verbs end to end, the read
   refusal, the gate matrix over the sample, the lifecycle hooks, the corpus
   round trip and parity cases on posix, and the docs module unit tests handing
   the driver's place answer; the fixture-driven git path cases retired), lives
   with the extension, and is never copied.

## Verify

From an adopted workspace root (seed at least one doc first; the verbs read
the corpus through the configured storage driver, and posix serves
the files under `.contexture/docs/` in place):

```sh
ctx docs audit                         # silence, exit 0 (the whole corpus; ctx docs audit <repo> for one repo)
ctx docs query --index                 # ends: index complete: N entries
printf 'M\tprojects/<repo>/src/example.ts\n' | ctx docs check <repo>   # substitute repo and path; red (UNCOVERED) until a doc claims it
ctx docs gate                          # in a git workspace: audit plus the aggregated delta check
ctx docs gate --since=<rev>            # in a git workspace: audit plus the committed range from <rev> to the working tree
ctx docs gate --drift                  # in a git workspace: audit plus the incoming remote delta check
ctx docs gate --test-matrix            # ALL 8 SCENARIOS PASSED
ctx docs help gate                     # the full explanation and the module's verb table
```

Expected: the audit prints nothing; the index ends with its entry count; the
check prints `docs-check: CLEAN` for a delta whose doc update rides it, and
fails (exit 1) on a stale or uncovered delta (the check line above needs its
repo and path substituted; before the corpus covers the path it reds as
UNCOVERED, the honest pre-seed state); the gate passes only when both
the audit and the check pass; the matrix runs eight self-planted scenarios
through the check and passes when every scenario's expectation holds. The Try
it walk below runs every one of these.

## Daily use

- Boot: the overlay's `@boot` line loads the index whole before any specific
  lookup via `ctx docs query --index`; a missing `index complete` marker
  means the read was truncated.
- Lookup: query line, then owning doc, then section; read code only for what
  the doc lacked. `ctx docs query` answers owner lookups and the rules and
  pitfalls dimensions.
- Writing: the corpus changes through the write verbs, never by editing its
  files: a field rewrite is `ctx docs entry <repo> <slug> <block> <key>
  --<field>="..."` (read the entry first with `ctx docs query <repo> <slug>
  --entry <block>/<key>` when the value is rewritten from its old text), an
  an added entry lands with its generated id (entries print by name in grammar block
  order; the placing flags `--after` and `--first` are gone), a header
  source with `ctx docs header --add-source`, a sync sweep with `ctx docs
  replace --count`; each write checks its edit against the grammar's schema,
  audits the result over its repo, and only then stores it. `--dry-run`
  prints the changed lines without storing, on every write verb `ctx docs
  remove` included (it prints the doc it would delete, whole).
- Authoring: the `docs-authoring` rhythm: the 11-step progression (sync,
  map, declare the work in the unit, draft, interrogate, audit, coverage,
  reconcile, project, trace and accumulate, settle); the method detail lives
  in the grammar's comments, and each draft lands through `ctx docs write` (a
  whole first extraction) or `ctx docs new` and the block verbs.
- Drift: the `docs-drift` rhythm: sync the checkout to the current base first
  (fetch; a branch comes up to date with main), declare the affected scopes in
  the unit (ctx unit scope begin), pipe the status-prefixed code delta from git
  with the corpus half (the corpus paths of the same git delta under posix
  with a tracked corpus, else the flow's own list of updated docs, every
  store driver included) through the check, update each
  affected doc through the write verbs in the same change, re-verify with
  `ctx docs gate`.
- Close: `ctx docs gate` must pass cleanly. The gate verifies change, never
  truth. A default run also warns on stderr when a scanned repository is on a
  non-main branch or behind its last-fetched origin; `ctx docs gate --drift`
  evaluates the incoming remote delta (the merge-base form) instead of the
  local one. A default run on a clean tree checks an empty delta and says so
  in a `[GATE NOTICE]` on stderr; close a committed range (a unit's, or a
  release's since the previous tag) with `ctx docs gate --since=<rev>`.
- Setup tasks: the module's hooks run `ctx docs nudge` when a scope comes in hand
  (`scope-in-hand`) and at the session load's end (`load-end`), so a scope naming
  setup verbs gets the owning operational doc's run, build, and test targets plus
  the top pitfalls; both moments lead with one line when the corpus holds the
  workspace conventions (`workspace/conventions`), naming the conventions and the
  read command that serves their summary, and a corpus without that doc prints
  none. To nudge named scopes by hand, run `ctx docs nudge <unit> --task=<slug>`
  (it reads the scope as JSON data through `ctx unit task list <unit>
  --status=progress --json` and `ctx unit get ... --json`, never a file outside
  the record). The module's five hook lines are `scope-in-hand`, `load-end`, `install`,
  `uninstall`, and `upgrade`, all naming `bin/docs lifecycle <kind>`.

## Limits and status

- Harness-free by design: the ctx engine runs the module's five hooks at the
  unit module's points `scope-in-hand` (a scope come in hand) and `load-end`
  (the unit's last load page) for the nudge, and at the extension lifecycle for
  `install`, `uninstall`, and `upgrade`; a workspace without the docs module fires
  the points silently. The close gate stays the close step's, and the extension
  ships no harness trigger.
- The read verbs run in the binary: audit, check, and nudge read the corpus
  through the doorway and call their `docs-core` module, query calls `query`
  over `glob` and `edit`, get runs `entity` over the one doc it reads, search
  over the materialized corpus, and gate is self-contained over `audit` and
  `check`. `read` is the one read verb with no engine: it prints the assembled
  doc from its records (blocks in grammar block order, entries by name), or the
  address and printed-doc sha256 with `--hash`, through the same doorway. The
  check and query share the header-source glob rule in `glob`.
- The owner lookup (`ctx docs query [<repo>] --file <path>`) claims by the
  check's own rule: a doc claims the path (for a child repository's doc a
  `projects/<repo>/` or `<repo>/` prefix stripped when present, the path kept
  as given otherwise and always for a workspace doc, as the check reads it)
  when a header source equals it or matches it as a glob, so a path that
  merely holds a source as a substring has no owner. Among several claimants
  the answer is the doc whose best claiming source has the longest literal
  part before its first wildcard (`*` or `{`; a source without one counts its
  whole length), then the fewest wildcards, then the earlier doc in corpus
  order, still one `OWNER`, `SUMMARY`, `DOC` answer, and a miss refuses rc 1.
  Without a repo argument every repo's docs claim, and a claimant's best
  source reads with the prefix it stripped as literal text, so
  `projects/demo/src/x.ts` belongs to demo's exact `src/x.ts` over a
  workspace `projects/**`; one repo's docs strip the same prefix, so the
  one-repo form answers as before.
- The write verbs share one pipeline in the binary: the repo's records and
  `repo_version` record read through the doorway (one `_data list` of the repo's
  prefix and one batched `_data get` under the argument budget, or one `_data scan`
  fallback when the keys outgrow it), one structural edit by `edit` against the
  schema at the foot of the module's private grammar asset `scripts/doc.grammar`
  (resolved beside the module), the result audited over its whole repo in that
  read tree, the edited doc split back into whole changed records and removals
  with their required reason, then one conditioned `ctx _data record-write` list
  carrying every changed record, every removal item, and the repo version record
  raised in the same list. The shared logic fills the mechanical fields, checks
  every record and reference, keeps one trace per change in place, and builds the
  driver's batch itself; the list is conditioned on the repo version record's
  `_version` (`if-version=absent` creates the version record at 1 when absent), so
  the whole repo lands together or nothing does. A conflict retries the attempt
  from the read, bounded at five; two writers of one doc both land through the
  retry and two creators of one slug: one lands, one refuses `ERR_ENTITY_EXISTS`.
  No lock is held across calls. A store call that refuses refuses the verb under
  its own name with the storage layer's message and code, `ctx docs header:
  storage is being moved to another driver; retry after the move ends
  (ERR_STORAGE_LOCKED)`; the multi-doc verbs (`replace`, `ids`, `remove`) list
  once, read in one batched get (or scan fallback), and land one combined
  record-write list across every touched repo, all or nothing.
  A refusal writes nothing: an unknown field, an enum value outside its set, a
  missing required field on a new entry, a duplicate key or id, a missing
  address, a stale replace count, an audit failure, a newline in a one-line
  field (a text field with a newline renders as a block scalar), a carriage
  return. Untouched lines stay byte for byte; a result equal to the stored doc
  writes nothing. Free text reaches the edit engine as its bytes, never through
  a shell, so quotes and backslashes keep their bytes (a `ctx docs search` term too).
- Ids: contract rules and responsibilities carry theirs on the entry's second
  line, pitfalls and caveats at the entry head. A new entry's id is
  `<slug>-<letter>-<token>`: the letter `r` for a contract rule, `o` a
  responsibility, `p` a pitfall, `c` a caveat, and the token five random
  lowercase letters or digits (`docs-module-r-k3x9m`), drawn again while the
  doc already holds the id. Nothing remembers a removed id and nothing counts
  up, so a removed id is not handed out again: a later draw meets it only by
  a one in 36^5 chance, where the numbered scheme handed the highest number
  out again after its removal. Every numbered id (`<slug>-r<N>`,
  `<slug>-o<N>`, `<slug>-p<N>`, `<slug>-c<N>`) stays valid as written, and
  `--id` names an id in either form. Each verb call draws its own seed from
  `/dev/urandom` (the process id and the clock where it cannot be read);
  `DOCS_ID_SEED=<whole number>` fixes it, so a test gets the same ids on every
  run (any other value draws as 0). `ctx docs ids` keys only keyless
  `@contract` rules and `@responsibilities` entries once, removing the
  generated-id record and creating the id-keyed record in one write list with the
  fixed reason `keyed by ctx docs ids`; every other keyless or legacy entry keeps
  its generated record id from birth or conversion and is never renumbered, and
  the address by place `#N` is gone. The audit keeps one id namespace per repo
  across every id field.
- The corpus reaches the verbs only through the private data doorway, by one
  door (`wire`): a bare `ctx docs audit` reads the whole corpus, a
  repo name reads that repo's docs, and a doc path names a doc by its
  logical address `docs/<repo>/<slug>.md`; the verb reads the stored doc,
  never a file at the caller's spelling, so a draft path cannot stand in for
  the corpus doc (check a draft with `ctx docs write <repo> <slug>
  [--replace] --dry-run`). `ctx docs check` and `ctx docs nudge` refuse a bare
  invocation loudly instead of reading standard input as an empty corpus, an
  argument naming no doc or repo refuses rc 1, a query form that matches
  nothing refuses rc 1 (a search term, a rule category, a pitfall severity, an
  edge channel, a section, an owner path), and an empty corpus refuses rc 1.
  A wrong invocation never returns a plausible-but-empty result.
- The read contract: `ctx docs read` prints the doc as the extension prints it
  from its declared records (blocks in grammar block order, entries by name),
  never a raw stored byte string: `<repo> <slug>` and the logical address
  `docs/<repo>/<slug>.md` name one doc and print its assembled doc and nothing
  else; `--hash` answers one line per selected doc, the logical address and the
  sha256 of the printed doc, separated by a tab. The hash is computed in
  docs-core over the printed doc, so the code graph's index and freshness compare
  one hash of the doc as the extension prints it; the hash form of a doc that
  vanished since the list is left out.
- The glob forms (`docs/*/*.md`, `docs/<repo>/*.md`) are address patterns that
  never name a corpus file: quote them, since an unquoted pattern is expanded
  by the caller's shell before the verb runs, and a match in the
  repository's own `docs/` folder hands the verb those pages, which are no
  corpus docs (no such doc); a quoted pattern resolves through the storage
  layer's list. Every doc path a verb prints is the
  logical address `docs/<repo>/<slug>.md`, whatever the caller's spelling.
- A driver that does not serve the store contract (without the capability `store`)
  makes every read verb refuse rc 2 with the storage layer's refusal, which
  names the missing store family.
- Under a driver package (driver extensions are off until the storage move is
  reworked, so a driver extension's install refuses at either record format) the
  corpus leaves the repository's `docs/` folder and no driver keeps a change log,
  so the check and the gate read git's delta as
  they do under posix with an untracked corpus: a doc write rides no git delta
  unless the workspace tracks the corpus at the declared folder; where the
  driver answers no place (a store keeping no corpus file, the sentinel
  `/.no-corpus`) every claimant reads untracked, and a changed governed file
  reports `UNTRACKED CLAIMANT` with the process-owned clean; the docs-drift
  flow's own list of the docs it updated is the corpus half, piped beside the
  code delta into `ctx docs check` or `ctx docs gate --stdin`.
- A corpus under another declared folder (an install under an alias, its
  corpus under the alias's name) translates at every git path the check and
  the gate compare or build: in the deltas the gate builds from git a doc
  rides only at its path under that folder, so a tracked file at a doc's
  logical address elsewhere is an ordinary file there, while a caller's list
  (`ctx docs check`'s stdin, `ctx docs gate --stdin`) takes the logical
  address too.
- The sample corpus is fictional and reference-only; the adopter's corpus is
  the real subject.
- Every docs verb stages its scratch (the materialized corpus, the staged
  delta, the payloads) in one folder of its own inside the per-verb root the
  engine exports at dispatch (`CTX_SCRATCH_ROOT`) and removes it on exit, so a
  verb killed by SIGKILL leaves nothing the next dispatch's sweep does not
  remove; run undispatched (no root exported) it stages under the workspace
  drawer's `.contexture/tmp`, never the system temp.
- The gate's matrix is self-planted: it builds its fixtures in the verb's own
  scratch, plants a local repository inside them for the claimant
  trackedness probe, and writes nothing outside the fixture directory; the
  gate test points `TMPDIR` at an empty watch folder and proves it stays empty.
- The single-repo mapping is documented, not scripted: the check maps
  non-workspace docs through `projects/<repo>/`. A corpus whose code sits at
  the root marks its docs `repo: workspace`, or the adoption calibrates the
  mapping on the spot and records the local delta.
- The audit validates a subset: the doc header, the block vocabulary, the
  indentation rule, the rule fields, the pitfall required fields and
  class/severity enums, symbol-only evidence, and duplicate ids (one namespace
  per repo). Rule status and prevalence and most inner fields (the pitfall's
  summary, trigger, consequence, and evidence values among them) are not
  validated on read (the write verbs validate every field they write against
  the schema); the corpus today is complete, so the blindness is latent, not
  violated.
- The gate verifies change, never truth: passing it means the touched code
  has fresh docs, not that the corpus is correct.
- The default delta is the working tree's: on a clean tree the check gets
  nothing, prints `docs-check: 0 modified files provided on stdin.`, and the
  gate adds a `[GATE NOTICE]` on stderr; `--since=<rev>` proves a committed
  range instead (the workspace root's repository from `<rev>` to the working
  tree, rename lines as git prints them; the child repositories keep their
  working delta, which a notice names). `--since` joins the default form
  alone; an unknown revision, an empty one, or a root outside a repository
  with a commit refuses rc 1. Under posix git carries the corpus
  half only for a committed corpus (tracked at `.contexture/docs/`): an untracked one rides no delta, whether git
  ignores it (the corpus-untracked posture) or not (an adopter between seeding
  the corpus and committing it), since the root's untracked files leave the
  corpus docs out; every form there reads `UNTRACKED CLAIMANT` and a
  process-owned clean, and the `--since` notice names the limit. A doc rides
  once git tracks it (staged or committed). The notices print to stderr only;
  stdout and the exit code stay the check's.
- Paths git quotes read as their bytes: every gate git call runs with
  `core.quotePath=false`, so a non-ASCII path arrives unquoted, and the check
  and every gate form decode a path git still quotes (`"..."` with octal
  escapes, an escaped quote or backslash), so a plain `git diff --name-status`
  piped into `ctx docs check` reads as its unquoted twin. A path holding a
  control character (a tab, a newline) cannot ride a status line: it is left
  out of the delta and named in a `[GATE NOTICE]` or `[CHECK NOTICE]` on
  stderr, and a rename with such a side keeps its other side.
- The default run's drift warnings read the last-fetched remote refs, not the
  live remote: fetch first for current ones. They print to stderr only, and
  stdout and the exit code stay as the check left them. `ctx docs gate
  --drift` aggregates the incoming remote delta (the merge-base form) instead
  of the local delta, so commits made locally ahead of the remote never read
  as incoming deletions. In a team flow only the un-reflected incoming
  changes surface: a code change whose covering doc rode the same commits
  reads fresh, and only the changes whose docs did not ride are marked for
  reconciliation. A riding doc is the workflow's mark on the commit, since a
  workspace running the discipline does not hand-maintain its docs; so the
  flagged set also maps where the discipline is not yet in play. The test
  operates at co-change level; whether a doc that rode reflects the substance
  is the reconcile step's judgment, never the gate's.
- The check's satisfiers are generous by design: a touched unit reads fresh
  when any claimant unit doc rides the delta, when a doc of its repository
  whose slug is `architecture` or `overview` rides it, or when any doc of the
  workspace repo rides it; the latter two are a blanket keyed on the slug and
  the repo, never the doc kind, and a riding workspace doc reaches the
  claimed files of every repository, not its own alone. The check reports
  the blanket (`FRESH (BLANKET)` plus an `ARCH-COVERED` count of the files no
  riding claimant covered) instead of folding it silently into a clean
  verdict, though the verdict line and the exit code still read as a real
  clean; coverage counts only the listed extensions (`awk` among them)
  and the extensionless scripts whose first line is a shebang; deleting a
  unit doc does not red the check. A doc rides only at the start of a delta
  path, at its path under the corpus's declared folder (and at its logical
  address `docs/<repo>/<slug>.md` in a caller's list), so a code path that
  merely ends in that shape (a test sample, a child repository's own guides
  under its prefix) freshens nothing. The gate stays
  scoped to the change delta, never the corpus's truth.
- Coverage is glob membership, not ownership: a path is covered when any
  header source glob matches it, so a broad glob (`extensions/**`, `tests/**`)
  covers every file under it, and the check never names the glob that
  matched. A clean verdict therefore says each touched file sits under some
  doc's sources, not that the doc which owns it describes it; read the owning
  doc of each changed path and check that its own claimant rode the delta.
  The check's output stays as it is.
- A dead source is a deleted file (a `D` line, or a rename's old path) that a
  header source still lists exactly, or a glob source that claimed a deleted
  path (by the glob rule, never by equality, even when the same doc lists the
  path exactly) and no longer matches any file: one `DEAD SOURCE` line and one
  count per doc and glob, naming one deleted path it claimed and how many more.
  The glob is judged against the working tree, whatever delta was staged (a
  `--stdin` or pushed range delta too): git's tracked and untracked files it
  does not ignore (`git ls-files -co --exclude-standard`, its deleted files
  left out) in the workspace root and in each child repository (a folder
  holding a `.git` folder under `DOCS_PRODUCT_REPOS_DIR`, default `projects/`,
  else directly under the root, the same children the gate scans), each listing
  with `core.quotePath=false` and the delta's decode, a nested repository's
  `<dir>/` line dropped, then the delta's deleted paths removed and its added
  paths added; a child repository's doc reads its child's paths under the
  prefix, a workspace doc every path, so an ignored file never keeps a glob
  alive while an uncommitted replacement does. The listing is drawn only when
  the delta deletes a path. A repository git lists nothing for (a parent
  workspace root, or a child that is no work tree, each judged by its own
  `.git` alone, so a folder inside an enclosing repository is none) has its
  candidates named in a `[CHECK NOTICE]` or `[GATE NOTICE]` and left unjudged;
  a workspace doc's glob belongs to the child its literal head lies in, else
  to the root. `ctx docs gate --drift` skips the test with a notice, since the
  incoming tree is not listed. The limits: a glob already dead on a quiet
  tree, or one that never matched, stays silent, since only a deletion in the
  delta makes a glob a candidate; and a glob reads dead while a match survives
  where the listing cannot see it: a file whose name holds a control character
  (left out like the delta's), a file inside a nested repository that is no
  child (deeper than one level, or one whose `.git` is a file, a linked
  worktree or a submodule), and, under a listed root, a file inside a child
  that is no work tree.
- A script without an extension is governed by its first line: an
  extensionless file (a non-empty basename with no dot after its first
  character) counts when its first line starts with `#!`, read by the verb
  under the workspace root (a readable regular file, never a
  symbolic link, its path free of a `..` segment), never by the engine, so a
  folder in the delta (a submodule, an embedded repository's `<dir>/` line)
  never fails the check. An extensionless file without a shebang stays out; a
  path the verb does not read (deleted, absent, a folder, a symbolic link,
  which git keeps as its target path) counts only when a header source lists
  it exactly; under `--drift` the first line is the working tree's copy, so an
  incoming new script reads ungoverned until it lands; the gate's matrix
  keeps the extension rule alone.
- The governed guide pages count as governed files: a depth-1 `docs/*.md`
  claimed by a corpus doc's sources demands its claimant ride the same delta
  (`STALE DOC` with `guide modified without corpus update` otherwise);
  unclaimed markdown stays outside, and the corpus itself (`docs/*/*.md`)
  never enters the governed set. The untracked-claimant verdict covers every
  governed file, the claimed code extensions included: when all of a file's
  claimants are untracked, none can ride a tracked delta, so the check
  reports the state (`UNTRACKED CLAIMANT` plus the claimant paths and the
  process-owned reconciliation via the docs-drift flow) and exits 0 instead
  of a false `STALE`; one tracked claimant among several restores the delta
  rule. The trackedness probe runs `git ls-files` per unique claimant and
  memoizes it; a non-repository run reads every claimant untracked, which is
  the honest state there. The blanket and the untracked-claimant verdict are
  the git path's, under every driver.
- The excluded set is path-shaped: the generated and test families
  (`.spec.`, `.Test`, `.min.`, `.generated.`) plus any path segment named
  `spec` (including a top-level `spec/`), so a repository or directory
  literally named `spec` is invisible to coverage and freshness. Unclaimed
  paths under `.contexture/` are excluded too, so installed runtime and
  catalog scripts pass clean while explicitly claimed `.contexture/` modules
  stay governed.
- The authoring and drift rhythms declare their work as scopes in the unit
  (ctx unit scope begin) before drafting or reconciling; `tests/sample/backlog.md`
  remains reference data for the nudge's file form.
- The extension is young. The walk below exercises every verb against the
  sample; adoption itself is the real test.

## Needs

The `ctx` runtime and its unit module (the extension ships
the module, not the engine; the verbs reach the corpus through `ctx _data`,
the private doorway to a module's own data, and the configured storage driver
must serve the store contract: the capability `store`, which the base posix driver declares
from the release that carries the generic storage layer; an older base makes every
read verb refuse rc 2), and git for the close gate's delta, the check's claimant trackedness
probe, and the matrix's planted fixture repository (a non-repository run of
the check reads claimants untracked and reports the process-owned verdict;
the audit needs no repository). The verbs, hooks and readiness check are the
extension's own prebuilt Rust binary, installed from the six `# binary:` lines,
so no Rust toolchain, shell or awk is needed on the adopter's machine. A store
driver package brings its own needs; driver extensions are off until the storage
move is reworked, so a driver extension's install refuses at either record
format. Nothing is installed: no runtime, no network. The optional ast-doc-graph
extension pairs with this one: its docs
extractor reads the corpus grammar.

## Contributing

Changes land upstream with the walk re-run: every command in Try it below is
the extension's test, and the extension's vitest project (`bun run
test:docs-discipline` from the repository's `tests/` folder) drives the verbs,
the lifecycle and the gate matrix against the installed binary, staged from the
repository's shipped core (`base/`) and this extension's own copies, never an
adopted drawer; the logic runs once on posix; the docs module unit tests hand
the driver's place answer (a folder, an alias, and no folder), and the eight
fixture-driven git path and guard cases retired for task
answer-the-place-of-data-at-the-private-door-alone.
The crate's own Rust tests hold the engines' behavior cases and the byte
goldens under `tests/write/` (a changed rendering updates its golden on
purpose); the module boundaries make the single-door rule structural (`wire`
is the only module that spawns the doorway, `delta` the only one that spawns
git), and the governance censuses hold the payload. The lifecycle commands on
the unit's points have their integration cases (a scope-in-hand nudge, the
load-end nudge, the conventions line that leads both moments, its
absence in a corpus without the doc, and the warn-don't-block runner). Keep the
module's grammar (`scripts/doc.grammar`), its machine-readable schema (section
6), and the audit in step; the `tests/sample/` corpus is reference data.
Packaging, naming, and the test convention are in `docs/extensions.md`; the
module shape is `docs/modules.md`.

## Try it

Every command below runs from the extension root, in the repository that ships
this extension beside `base/`, and was run as written; the outputs are verbatim
from that run (long ones abbreviated with `...` where the full output repeats
the shown shape; a nonzero exit shows as `(exit N)`). The staging first builds
the native ctx and places it in the repository's `base/` (`bun run
build:native` from the repository's `tests/` folder, which needs cargo and
bun) and builds this extension's binary for the host (`cargo build --release`
in `rust/`), then builds a scratch workspace from the shipped copies: the native
ctx (the engine, carrying the package installer and the composer the second part
uses when it installs a package), the law sources, the storage core with its
placed binaries, its unit module (the record and storage driver the verbs
reach the corpus through), and this extension's module with the release binary
at its `bin/docs`, the corpus at the docs namespace's root in the drawer; it
commits the corpus in a repository of its own, since the check reads a claimant
outside git as untracked (the process-owned verdict) and never as stale. The
commands then run through the staged `ctx` (in an adopted workspace the same
commands run as `ctx docs ...`). The first part runs on posix; the second, under
a store driver, is kept for the storage move's rework: driver extensions are off
until then, so a driver extension's install refuses at either record format and
that second part does not run at this release.

```sh
(cd ../../tests && bun run build:native)
(cd rust && cargo build --release)
scratch="../../.contexture/tmp/docs-walk"
rm -rf "$scratch"
mkdir -p "$scratch/.contexture/modules" "$scratch/.contexture/extensions/modules" "$scratch/.contexture/docs"
printf 'record.format: 1\n' > "$scratch/.contexture/config"
cp ../../target/release/ctx "$scratch/ctx"
cp -R ../../base/.contexture/storage ../../base/.contexture/laws "$scratch/.contexture/"
cp -R ../../base/.contexture/modules/unit "$scratch/.contexture/modules/"
cp -R .contexture/extensions/modules/docs "$scratch/.contexture/extensions/modules/"
mkdir -p "$scratch/.contexture/extensions/modules/docs/bin"
cp rust/target/release/docs "$scratch/.contexture/extensions/modules/docs/bin/docs"
cp -R tests/sample/docs/. "$scratch/.contexture/docs/"
cp tests/sample/backlog.md "$scratch/backlog.md"
cd "$scratch"
git init -q && git add .contexture/docs && git -c user.name=walk -c user.email=walk@example.invalid commit -qm walk
```

The audit over the whole corpus (a bare call; `ctx docs audit <repo>` audits
one repo):

```sh
./ctx docs audit
```

```text
(no output; exit 0)
```

The index:

```sh
./ctx docs query --index
```

```text
demo-orders               operational                  operational                     Run, build, test, debug, and observe the demo order service
demo-orders               order-flow                   capability                      Cart validation, pricing, and order persistence for the demo
demo-web                  cart-ui                      capability                      Storefront cart interaction: add, remove, quantity edits, an
workspace                 conventions                  conventions                     Universal workspace conventions: documentation discipline, g
workspace                 system-map                   architecture                    The demo workspace map: two fictional product repos, their c
index complete: 5 entries
```

A projection and a section slice:

```sh
./ctx docs query demo-orders order-flow
```

```text
[capability: order-flow] 
Cart validation, pricing, and order persistence for the demo storefront


RESPONSIBILITIES:
  - Validate every submitted cart against stock and pricing rules
  - Persist accepted orders and publish the order-accepted event

CONTRACT:
  - rule: A cart naming an unknown item id is rejected with a typed validation error
    evidence: validateCart
    detail ::
      Unknown ids never reach persistence; the caller receives the offending id list.
  - rule: Prices are computed from the server-side price table, never from client totals
    evidence: priceCart
...
```

```sh
./ctx docs query demo-orders order-flow --section contract
```

```text
[order-flow > contract]
  - rule: "A cart naming an unknown item id is rejected with a typed validation error"
    evidence: "validateCart"
    detail ::
      Unknown ids never reach persistence; the caller receives the offending id list.
  - rule: "Prices are computed from the server-side price table, never from client totals"
    evidence: "priceCart"
```

The owner lookup, a rule view, and the pitfall view:

```sh
./ctx docs query demo-orders --file src/order/validate.ts
```

```text
OWNER: order-flow (capability) [demo-orders]
SUMMARY: Cart validation, pricing, and order persistence for the demo storefront
DOC: docs/demo-orders/order-flow.md
```

```sh
./ctx docs query workspace --rules docs/drift
```

```text
MUST docs/drift (universal, workspace)
  Drift is reconciled from the change delta, never from memory: the status-prefixed delta feeds ctx docs check with BOTH halves in one stream (the code delta from git and the corpus delta: the corpus paths of the same git delta for a corpus git tracks, else the docs the reconciliation updated); every affected doc is updated through the ctx docs write verbs in the same change, uncovered paths widen a unit's sources or open a new unit, and the audit and the check re-run clean before the doc change lands.
  evidence: ctx docs check
  anti: Shipping a code change and deferring its doc update to a later commit; or verifying with a pipeline that feeds the check the code delta alone: it reads every claimed file stale where a claimant is tracked, and CLEAN (PROCESS-OWNED) where none is, so its verdict says nothing about the docs
  good: Both halves in one stream, records split so a rename's old path surfaces as a dead source (the working command is in ctx docs help check); for a tracked corpus, ctx docs gate composes both halves by itself and needs no pipeline
```

```sh
./ctx docs query demo-orders --pitfalls
```

```text
! [HIGH/bug] order-flow-p1: A retried checkout can persist the same cart twice (order-flow.md)
  Trigger: The storefront retries POST /orders after a timeout while the first request is still in flight
  Evidence: validateCart

! [MEDIUM/drift-risk] order-flow-p2: A price edited between validation and persistence is applied inconsistently (order-flow.md)
  Trigger: The price table changes while a checkout request is in flight
  Evidence: priceCart
```

The edge view:

```sh
./ctx docs query --edge http
```

```text
[demo-orders > order-flow]
      via: http
[demo-web > cart-ui]
      via: http
```

The nudge over the demo backlog, the corpus named by its repos (in a
workspace with a record, `ctx docs nudge <unit>` reads the scopes in hand
through `ctx unit` instead):

```sh
./ctx docs nudge backlog.md demo-orders demo-web workspace
```

```text
[CONTEXT NUDGE: Scope 'install-and-run-local']
Matched Docs: demo-orders/operational, demo-orders/order-flow, demo-web/cart-ui
Setup (demo-orders/operational):
  run: Install dependencies; Start the dev server
  build: Compile the service; Package the container
  test: Run the unit suite; Run the checkout integration test
  toolchain: Run `npm install` at the repository root. `.nvmrc` pins Node 20, so switch to it before installing.
Pitfalls: order-flow-p1: A retried checkout can persist the same cart twice; order-flow-p2: A price edited between validation and persistence is applied inconsistently; cart-ui-p1: A stale cart snapshot is posted after a failed checkout
```

The walk above is the backlog-file form, so it opens with the block. The unit
form the `scope-in-hand` and `load-end` hooks run, when the corpus holds
`workspace/conventions`, leads with one line:

`The workspace conventions bind: read them with ctx docs query workspace conventions; the summary of the rules is there.`

A workspace whose corpus lacks that doc prints the blocks without it.

The check over a delta: clean when the doc rides the change, red when it does
not, red when a new file no doc claims (the repo names select the corpus; the
glob form `docs/*/*.md` is an address pattern the verb expands through the
store's list, so quote it when the shell would expand it first):

```sh
printf 'M\tprojects/demo-orders/src/order/validate.ts\ndocs/demo-orders/order-flow.md\n' | ./ctx docs check demo-orders demo-web workspace
```

```text
--- TOUCHED DOCUMENTATION ---
AFFECTED: order-flow [demo-orders] -> docs/demo-orders/order-flow.md
  files: src/order/validate.ts

--- COVERAGE AUDIT (COMPLETENESS) ---
CLEAN: all touched code files are covered by sources globs.

--- FRESHNESS AUDIT ---
FRESH: demo-orders > order-flow (doc updated in change delta)
CLEAN: all affected code files have corresponding doc updates.

docs-check: CLEAN: all touched code files are covered and fresh.
```

```sh
printf 'M\tprojects/demo-orders/src/order/validate.ts\n' | ./ctx docs check demo-orders demo-web workspace
```

```text
...
--- FRESHNESS AUDIT ---
docs-check: FAILED: 1 file(s) are stale (changed without a doc update).
STALE DOC: demo-orders/order-flow (code modified without doc update)
  file: projects/demo-orders/src/order/validate.ts

(exit 1)
```

```sh
printf 'A\tprojects/demo-orders/src/tools/report.ts\n' | ./ctx docs check demo-orders demo-web workspace
```

```text
docs-check: FAILED: 1 code file(s) are uncovered by any documentation.
...
UNCOVERED: projects/demo-orders/src/tools/report.ts
...
(exit 1)
```

Under every driver a riding doc whose slug is `architecture` or `overview`
marks every claimed file of its repo fresh wholesale, and any riding doc of the
workspace repo does so for every repo (below, the workspace system-map freshens
a file of `demo-orders`); the slug and the repo decide, never the doc kind.
That is a blanket, not evidence: the check reports it instead of folding it
into the clean verdict, and counts the files that no riding claimant covered
(under every driver, a riding doc of a store driver's corpus included).

```sh
printf 'M\tprojects/demo-orders/src/order/validate.ts\ndocs/workspace/system-map.md\n' | ./ctx docs check demo-orders demo-web workspace
```

```text
...
--- FRESHNESS AUDIT ---
FRESH (BLANKET): demo-orders > order-flow (counted fresh only because an architecture/overview/workspace doc was touched)
ARCH-COVERED: 1 file(s) counted fresh ONLY because an architecture/overview/workspace doc was touched, not because their own claiming doc rode the change.
  This is a blanket, not evidence. Verify those docs directly before reading the verdict as clean.
CLEAN: all affected code files have corresponding doc updates.

docs-check: CLEAN: all touched code files are covered and fresh.
```

**The two-sided delta.** A pushed range needs both halves in one stream, the
repository's code delta and the corpus delta, records split so a rename's old
path surfaces as a dead source. Under posix with a committed corpus
the corpus half is the corpus paths of git, under the docs namespace's root:

```sh
{ git -C projects/<repo> diff --name-status --no-renames <base>..origin/<branch> | awk -F'\t' -v p=projects/<repo>/ '{ print $1 "\t" p $2 }'; git status --porcelain .contexture/docs/<repo>/ | sed 's|^ *\([A-Z?]\)[A-Z? ] *|\1\t|'; } | ctx docs check <repo>
```

Under a driver answering no place, or with an untracked corpus, the corpus half is the
reconciliation's own list, one `M` line per doc it updated at its logical
address:

```sh
{ git -C projects/<repo> diff --name-status --no-renames <base>..origin/<branch> | awk -F'\t' -v p=projects/<repo>/ '{ print $1 "\t" p $2 }'; printf 'M\tdocs/<repo>/<slug>.md\n'; } | ctx docs check <repo>
```

For an uncommitted working tree, `ctx docs gate` composes both halves by
itself and needs no pipeline, and for a range the workspace root's own
repository committed, `ctx docs gate --since=<rev>` does the same: the root's
`git diff --name-status <rev>` plus its untracked files, the child
repositories' working delta, and the corpus half where git tracks the corpus.
An untracked corpus, a store driver's included, rides neither form: the check reads its
claimants untracked (`UNTRACKED CLAIMANT`, a process-owned clean), `--since`
names the limit in a notice, and the docs-drift flow's own list of the docs
it updated is the corpus half to pipe beside the code delta.

The gate: clean over the same delta, then red on a planted syntax defect (a
direct file edit, which only posix allows and which the write
verbs would refuse):

```sh
printf 'M\tprojects/demo-orders/src/order/validate.ts\ndocs/demo-orders/order-flow.md\n' | ./ctx docs gate --stdin
```

```text
--- TOUCHED DOCUMENTATION ---
...
docs-check: CLEAN: all touched code files are covered and fresh.
```

```sh
printf '@doc capability broken\n  repo: demo-orders\n' > .contexture/docs/demo-orders/broken.md
printf 'M\tprojects/demo-orders/src/order/validate.ts\n' | ./ctx docs gate --stdin
```

```text
docs/demo-orders/broken.md:1: error: missing required 'description:' field in @doc
docs-audit: FAILED with 1 error(s)
(exit 1)
```

```sh
rm .contexture/docs/demo-orders/broken.md
```

In a git workspace, the gate aggregates on its own (workspace root plus each
product repo's git) instead of reading stdin. The same change above reads
clean once the doc rides it, and red without the doc update.

The self-planted matrix:

```sh
./ctx docs gate --test-matrix
```

```text
=================================================================
  CLOSE GATE TEST MATRIX: 8 SCENARIOS (self-planted fixtures)
=================================================================
...
  TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED
=================================================================
```

Each of the eight scenarios prints its own `--> RESULT: PASS` line: no
changes, a valid edit, an uncovered file, a stale file, a multi-claimant doc
update, a deletion with its doc update, a deletion without one, and a newly
counted extension (an uncovered Python file).

The help surface; `ctx docs help gate` renders the gate's declarations:

```sh
./ctx docs help gate
```

```text
ctx docs gate: the close gate: the corpus audit plus the coverage and freshness check as one pass

usage:
  ctx docs gate
  ctx docs gate --since=<rev>
  ctx docs gate --drift
  ctx docs gate --stdin
  ctx docs gate --test-matrix

help:
  runs the corpus audit, then feeds the aggregated status-prefixed delta to the check; it fails when either does; the default run also warns on stderr when a scanned repository is on a non-main branch or behind its last-fetched origin
  the default delta is the working tree's (git diff, git diff --cached, the untracked files), so a clean tree hands the check nothing and a notice on stderr says so; --since=<rev> proves a committed range instead: the workspace root's repository from <rev> to the working tree (git diff <rev> plus the untracked files), the child repositories keeping their working delta (a notice names them); under every driver git carries the corpus half only where the workspace tracks the corpus at its declared folder: the untracked files leave the corpus docs out, so an untracked doc never rides, ignored or not, and an untracked corpus under --since gets a notice naming the process-owned limit; a driver answering no place keeps no corpus file at the declared folder, so every claimant reads untracked there; --since joins the default form alone, and an unknown revision or a root outside a repository refuses rc 1
  git runs with core.quotePath=false, so a non-ASCII path arrives as its bytes; a path git still quotes is decoded (a quote, a backslash), and one holding a control character (a tab, a newline) cannot ride a status line, so it is left out and named in a notice; --stdin decodes the caller's delta the same way
  in the deltas the gate builds from git (the default form, --since, --drift) a doc rides only at its path under the corpus's declared folder, so a tracked file at a doc's logical address elsewhere is an ordinary file; --stdin takes the caller's delta as given, where a doc rides at its logical address docs/<repo>/<slug>.md or at that path
  the check's dead glob test (ctx docs help check) judges a glob source that claimed a deleted path against the working tree in every form, a --stdin delta's too: the workspace root's and each child repository's non-ignored files, the child repositories the default form scans; it runs only when the staged delta holds a D or R line, a repository git lists nothing for (no work tree of its own, even inside an enclosing repository) has its globs named in a [GATE NOTICE] and left unjudged, and --drift, whose incoming tree is not listed, skips it with a [GATE NOTICE]
  the notices and warnings go to stderr with a bracketed prefix; stdout and the exit code stay the check's
  exit codes: 0 the audit and the check are clean; 1 a violation or a bad argument; 2 unreadable input (the engine's own failure) or a storage failure in the corpus read, its one line passed through
  example: ctx docs gate --test-matrix (ends: TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED)
```

Writing through the verbs. The one-time id migration keys the sample's
contract rules and responsibilities; an entry is then read by its key, one
field rewritten, an entry added with its id drawn, and a source added to
the header without reading the doc; a value outside its enum refuses and
writes nothing. A new id is drawn at random, so the walk fixes the draw with
`DOCS_ID_SEED` and the ids below are the ones it prints:

```sh
export DOCS_ID_SEED=20261107
./ctx docs ids
```

```text
docs ids: demo-orders/order-flow keyed 4
docs ids: demo-web/cart-ui keyed 4
docs ids: 8 entries keyed
```

```sh
./ctx docs query demo-orders order-flow --entry contract/order-flow-r-07m9y
```

```text
  - rule: "A cart naming an unknown item id is rejected with a typed validation error"
    id: order-flow-r-07m9y
    evidence: "validateCart"
    detail ::
      Unknown ids never reach persistence; the caller receives the offending id list.
```

```sh
./ctx docs entry demo-orders order-flow contract order-flow-r-07m9y --detail="Unknown ids never reach persistence; the caller receives the offending id list and the cart stays unchanged."
./ctx docs entry demo-orders order-flow contract --rule="An accepted order publishes exactly one order-accepted event" --evidence=publishOrderAccepted
./ctx docs header demo-orders order-flow --add-source='src/events/**'
```

```text
docs entry: demo-orders/order-flow contract/order-flow-r-07m9y updated (detail)
docs entry: demo-orders/order-flow contract/order-flow-r-kb1uj added at the end
docs header: demo-orders/order-flow header updated (sources)
```

```sh
./ctx docs pitfall demo-orders order-flow order-flow-p2 --severity=urgent
```

```text
ctx docs pitfall: severity takes one of: low medium high critical (got 'urgent') (ERR_SCHEMA_VIOLATION)
(exit 1)
```

The audit stays silent and the section shows the three writes (the detail
kept a block scalar, the new rule shown among the rules by name):

```sh
./ctx docs audit
./ctx docs query demo-orders order-flow --section contract
```

```text
[order-flow > contract]
  - rule: "A cart naming an unknown item id is rejected with a typed validation error"
    id: order-flow-r-07m9y
    evidence: "validateCart"
    detail ::
      Unknown ids never reach persistence; the caller receives the offending id list and the cart stays unchanged.
  - rule: "Prices are computed from the server-side price table, never from client totals"
    id: order-flow-r-t5sws
    evidence: "priceCart"
  - rule: "An accepted order publishes exactly one order-accepted event"
    id: order-flow-r-kb1uj
    evidence: "publishOrderAccepted"
```

The same corpus under a store driver: this walk is kept for after the storage
move's rework and does not run at this release, since driver extensions are off
until then and a driver extension's install refuses at either record format
before any file lands (here the test suite's fixture driver package, a thin
second driver that runs the product file driver under another name at another
place below its own folder of the drawer; any driver package reads the same when
driver extensions are on again). When on again, installing the driver package
moves the corpus with the rest of the record: the installer copies every
namespace from posix into the driver's store, verifies it, switches the driver,
and deletes the old posix copy as the
human answered (here `--delete-old`, given ahead), so the corpus files leave the
docs namespace's root. The writes are committed first, and after the move the files
leave git in a commit of their own:

```sh
git -c user.name=walk -c user.email=walk@example.invalid commit -qam writes
./ctx extension install ../../../tests/fixtures/storage-fixture --delete-old
git -c user.name=walk -c user.email=walk@example.invalid commit -qam "the corpus moves into the store"
```

The installer prints the copy's line per namespace, the old copy step's one
line, the compose, and its closing line:

```text
docs: 5 keys copied, dumps equal
unit: 0 keys copied, dumps equal
copied 5 keys in 2 namespaces
retired 5 keys in 2 namespaces, no backup kept
compose: composed AGENTS.generated.md
package-install: installed storage-fixture (the fixture storage driver, the test suite's second driver) into .contexture/extensions (14 files: 14 added, 0 updated; 0 stale removed, 0 preserved); the record reads from the 'fixture' driver
```

With no corpus document left at the docs namespace's root, the verbs read the
store and print what posix printed:

```sh
./ctx docs audit
./ctx docs query --index
```

```text
demo-orders               operational                  operational                     Run, build, test, debug, and observe the demo order service
demo-orders               order-flow                   capability                      Cart validation, pricing, and order persistence for the demo
demo-web                  cart-ui                      capability                      Storefront cart interaction: add, remove, quantity edits, an
workspace                 conventions                  conventions                     Universal workspace conventions: documentation discipline, g
workspace                 system-map                   architecture                    The demo workspace map: two fictional product repos, their c
index complete: 5 entries
```

A write lands in the store, never in git, so it rides no delta git builds; the
docs-drift flow names the docs it updated itself:

```sh
./ctx docs entry demo-orders order-flow contract order-flow-r-t5sws --detail="The price table is read once per checkout, at validation."
```

```text
docs entry: demo-orders/order-flow contract/order-flow-r-t5sws updated (detail)
```

The code change alone reads its claimant untracked, the process-owned clean,
exactly as posix with an untracked corpus prints it; with the doc named beside
it at its logical address (the flow's own list, which `--stdin` takes as
given), fresh:

```sh
printf 'M\tprojects/demo-orders/src/order/validate.ts\n' | ./ctx docs gate --stdin
```

```text
--- TOUCHED DOCUMENTATION ---
AFFECTED: order-flow [demo-orders] -> docs/demo-orders/order-flow.md
  files: src/order/validate.ts
...
UNTRACKED CLAIMANT: demo-orders/order-flow (governed file projects/demo-orders/src/order/validate.ts changed; its claimants are untracked and cannot ride a tracked delta)
  file: projects/demo-orders/src/order/validate.ts
  claimant: docs/demo-orders/order-flow.md
  reconciliation: process-owned via the docs-drift flow
CLEAN: all affected code files have corresponding doc updates.

docs-check: CLEAN (PROCESS-OWNED): 1 governed file(s) carry untracked claimants; the delta cannot verify them; reconciliation is process-owned via the docs-drift flow.
```

```sh
printf 'M\tprojects/demo-orders/src/order/validate.ts\nM\tdocs/demo-orders/order-flow.md\n' | ./ctx docs gate --stdin
```

```text
--- TOUCHED DOCUMENTATION ---
AFFECTED: order-flow [demo-orders] -> docs/demo-orders/order-flow.md
  files: src/order/validate.ts
...
FRESH: demo-orders > order-flow (doc updated in change delta)
CLEAN: all affected code files have corresponding doc updates.

docs-check: CLEAN: all touched code files are covered and fresh.
```

## Files in this extension (provenance)

This table records the pre-port provenance, v1.13 and earlier: the shell
programs, `docs-io.sh`, the eight awk engines and the four shell-text test
instruments it names retired in 1.14.0 with the Rust port, and the current
mechanism is the binary described above (`rust/`, the six `# binary:` lines,
and the five lifecycle hooks `scope-in-hand`, `load-end`, `install`, `uninstall`,
and `upgrade`).

| file | provenance |
|---|---|
| `README.md` | authored fresh for this extension (reference only) |
| `AGENTS.workspace.md` | retired: the module's `laws` file carries the docs laws and the layout, boot, and close clauses the compose reads |
| `.contexture/extensions/modules/docs/module` | authored fresh: the summary, version 1.16.1, data-format 2, eighteen command lines, the five hook lines `scope-in-hand`, `load-end`, `install`, `uninstall`, and `upgrade`, and the description block; the 25 container declarations ride `declarations/` |
| `.contexture/extensions/modules/docs/scripts/audit` | authored fresh from the docs-query precedent: its help in `help/audit` and delegation to `docs-audit.awk` over the corpus the IO helper resolved (a bare call reads the whole corpus) |
| `.contexture/extensions/modules/docs/scripts/query` | reworked from the source CLI: the workspace root and the corpus from the IO helper (`CTX_ROOT`, the `DOCS_WORKSPACE_ROOT` override), the usage strings are ctx forms, valueless-flag validation (a missing value refuses loudly), an unknown-option refusal, a no-such-repo refusal, an empty-corpus refusal, a no-match note on an empty projection, its help in `help/query`, the free-text options exported to the engine's environment, and `--entry` through the edit engine |
| `.contexture/extensions/modules/docs/scripts/check` | authored fresh from the docs-query precedent: its help in `help/check`, the zero-argument refusal, and delegation to `docs-check.awk` over the corpus the IO helper resolved, on git's delta under every driver with the corpus's declared folder passed (`-v corpus_root=`) and the caller's list riding at the logical address too (`-v logical_rides=1`); the delta staged in the scratch and read by name, the shebang list and the dead glob universe drawn from it first |
| `.contexture/extensions/modules/docs/scripts/nudge` | authored fresh from the docs-query precedent: its help in `help/nudge`, the zero-argument refusal, the unit form (the named tasks, or with none every in-progress task, through `ctx unit task list` and `ctx unit get <unit>/task/<slug>`, leading with one line when the corpus holds `workspace/conventions`), the backlog-file form keeping its own shape and refusing `--task`, with a record artifact read through its unit rather than as a file, and delegation to `docs-nudge.awk` over the corpus the IO helper resolved |
| `.contexture/extensions/modules/docs/hooks/` (the retired landing hook) | retired 1.14.0 with the Rust port: the binary's `lifecycle scope-in-hand` hook replaces it and calls the module's own nudge verb with the scope that came in hand; no old landing hook line exists |
| `.contexture/extensions/modules/docs/hooks/load-end` | retired 1.14.0 with the Rust port: the binary's `lifecycle load-end` hook calls `ctx docs nudge <CTX_UNIT>` for the unit's scopes in hand |
| `.contexture/extensions/modules/docs/scripts/gate` | neutralized from the source gate: comment header, one workspace root variable (from the IO helper: `DOCS_WORKSPACE_ROOT`, `CTX_ROOT` fallback), the corpus read once through the IO helper into its scratch, the product-repos directory parameterized (`DOCS_PRODUCT_REPOS_DIR`, default `projects/`), the test matrix re-authored over self-planted fixtures, an unknown-argument refusal, its help in `help/gate`, git's delta under every driver with the corpus's declared folder (split by source: its git halves count a doc at its path under that folder, `--stdin` at the logical address too), and the `--since=<rev>` range with every form's delta staged in the IO helper's scratch and the delta notices on stderr; the child repository discovery moved into the IO helper (`docs_children`) so the check lists the same children, and the dead glob universe drawn in every form but `--drift`, which skips it with a notice |
| `.contexture/extensions/modules/docs/scripts/docs-io.sh` | authored fresh: the one door to the corpus (sourced by every verb, never run): the root and the ctx runtime the private data doorway runs through, the one `ctx _data scan` per verb decoded by `docs-codec.awk` into the module's scratch, the list and `get --raw` reads of a repo's docs with their fingerprints, the logical address rule, the declared folder through `ctx _data root` with its translation pair, the staged delta the check reads by name with the `--since` base it shares with the gate, the governed set's shebang list read from the staged delta's extensionless paths, the child repository discovery the gate and the check share, the dead glob universe list (each repository's non-ignored working tree, decoded, with the delta applied), and the write side (the argument parser, the field actions in the environment, the grammar check over the repo's read tree, one conditioned batch per write with its bounded retry, the multi-doc pipeline of replace and ids) |
| `.contexture/extensions/modules/docs/scripts/new`, `write`, `header`, `rule`, `pitfall`, `entry`, `section`, `replace`, `remove`, `ids` | authored fresh: the write verbs, each a thin script over the IO helper's write pipeline with its help in `help/<verb>` |
| `.contexture/extensions/modules/docs/scripts/read` | authored fresh: the read verb, a thin script over the IO helper's `docs_read`, with its help in `help/read` |
| `.contexture/extensions/modules/docs/scripts/docs-codec.awk` | authored fresh: the module's own answer decoder and batch encoder (the scan and list JSON, the base64 values, the fingerprint lines, and the conditioned batch wire), so the corpus path needs no decoder from the storage core |
| `.contexture/extensions/modules/docs/scripts/docs-edit.awk` | authored fresh: the structural edit engine of the write verbs and of `query --entry`, driven by the grammar's `#%` schema, the request through the environment |
| `.contexture/extensions/modules/docs/scripts/docs-audit.awk` | verbatim from the source instrument except the shebang, the line-2 comment, and the usage and help lines (now ctx forms); the duplicate-id check generalized to one namespace per repo over every id field (an entry head or an id line of its own) |
| `.contexture/extensions/modules/docs/scripts/docs-query.awk` | verbatim from the source instrument except the shebang, the line-2 comment, and the usage and help lines (now ctx forms); the free-text options read from the environment (never `awk -v`), the pitfalls view scoped to `@pitfalls`, and the owner lookup claiming by the check's glob rule (the substring and raw-prefix matches gone) and answering the most specific claimant once every doc is read |
| `.contexture/extensions/modules/docs/scripts/docs-check.awk` | verbatim from the source instrument except the shebang, the line-2 comment, and the usage and help lines (now ctx forms); the single-repo mapping documented, not scripted; the extension predicate one-homed in `CODE_EXT_RE` and widened to the broad code set, with the generated and test exclusions in `EXCLUDE_RE` plus unclaimed `.contexture/` paths excluded in `is_governed` (while claimed `.contexture/` modules remain governed); the spec-family exclusion anchored and the architecture/overview/workspace blanket reported (`FRESH (BLANKET)`, `ARCH-COVERED`) instead of folded into the clean verdict; the governed guide predicate (a depth-1 `docs/*.md` claimed by the corpus) with the trackedness probe and the untracked-claimant verdict for every governed file (`UNTRACKED CLAIMANT`, process-owned reconciliation, never a false `STALE`); the `corpus_root` and `logical_rides` tokens (the corpus's declared folder, mapped to the logical address at the doc touch and the trackedness probe, and whether a caller's list rides at the logical address too); the doc touch anchored to the start of a delta path; the governed set (`is_governed`) widened to `awk` and the shebang scripts the verb's list vouches for, a path the list cannot vouch for governed only when a header source lists it exactly; the dead glob test (a glob source that claimed a deleted path judged against the verb's universe list, read by name like the shebang list: one `DEAD SOURCE` line per doc and glob, a candidate of an unlisted repository named in a notice, the stderr `FAILED` line widened to cover both dead source kinds) |
| `.contexture/extensions/modules/docs/scripts/docs-nudge.awk` | verbatim from the source instrument except the shebang, the line-2 comment, and the usage and help lines (now ctx forms) |
| `.contexture/extensions/modules/docs/scripts/docs-glob.awk` | authored fresh: the header-source glob rule the check and the owner query share, `split_sources` and `glob_to_regex` moved out of the two engines (byte-identical copies before), plus the claim predicate, the specificity helpers, and the literal head the dead glob test prefilters by (`source_prefix`); loaded ahead of either engine by a second `awk -f` |
| `.contexture/extensions/modules/docs/README.md` | authored fresh: the off-path module map (layout, workspace root, tests) |
| `.contexture/extensions/modules/docs/scripts/doc.grammar` | corrected from the source grammar: the operational sub-shapes use the corpus's `- step:` form, the architecture detail fields use scalar blocks, the keywords optionality is stated, and the section separators are plain ASCII; the contract and responsibilities shapes show their id lines, and the machine-readable schema (section 6, the `#%` lines) restates every shape for the write verbs; it is private to the module, never a shared template |
| `docs/work.md` | authored as the docs-shaped work rhythm: the canonical 10 steps with the docs discipline at EXECUTE and REVIEW; reference material, written through `ctx rhythm write work` to own it |
| `.contexture/extensions/rhythms/docs-authoring.md` | authored from the source authoring procedure; the steps name outcomes (the map-first units, the draft through the write verbs, the audit, check, and query before a draft counts as landed), the method detail lives in the grammar's comments |
| `.contexture/extensions/rhythms/docs-drift.md` | authored from the source drift procedure; the procedure and its two failure modes live in its steps |
| `tests/sample/docs/...` | authored fresh: a fictional two-repo demo (a map, two unit docs, one operational doc) |
| `tests/sample/docs/workspace/conventions.md` | the former install seed, moved verbatim: neutralized from the source ruleset (the docs, git, security, and typography rules, the authoring and drift procedure rules), now sample data the query, store, and rule cases read; the docs rules it holds ride the module's laws and rhythms |
| `tests/sample/backlog.md` | authored fresh: a demo backlog used by the nudge walk |
| `tests/` (the vitest project) | authored fresh: the engines alone over the sample, the write goldens, and committed expected output; the verbs end to end on posix; the read refusal on a planted driver; the corpus round trip and parity cases on posix; the corpus under an alias's declared folder; the fixture-driven git path cases retired, their behavior proven by docs module unit tests handing the driver's place answer |
| `tests/write/` | authored fresh: the write verbs' seeds, payloads, and expected docs |
| `tests/census.awk`, `tests/census-allow.txt` | authored fresh: the single-door census of the module (two instruments, names read with quotes deleted and the file-reading commands of a shell script counted, the classified allow-list by file and exact line, remainder zero) |
| `tests/grammar-agreement.awk` | authored fresh: the agreement check of the `#%` schema, the prose shapes, and the audit's lists, refusing an empty side as a pass |
| `tests/flag-collision.awk` | authored fresh: the collision check of the grammar fields named like a value control against each field verb's controls and reach, the by-design id pairs allow-listed, refusing an empty reach or census as a pass |
