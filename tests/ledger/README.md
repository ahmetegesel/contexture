# tests/ledger: the outside-case ledger

One tracked TSV file per family, `tests/ledger/<family>.tsv`, lists every outside case that
drives one of the family's verbs, by file and full title as a vitest JSON report names the case.
The ledger is checked against a named vitest JSON report by `tests/support/check-ledger.ts`.

## The family files and their order

The eight family ledgers are read in this order at the unit's separation build order. The order
is recorded here so a sorting lane and the family tasks read the same sequence; a later measured
dependency may swap two only when the swap is named with its reason.

1. `tests/ledger/task-verbs.tsv`: the task verbs, first as the master's sorted pattern
2. `tests/ledger/unit-writing-verbs.tsv`: the unit's writing verbs, bootstrap, stamp, objective, close, reopen, refs
3. `tests/ledger/entries-and-findings.tsv`: the journal's and the knowledge's verbs
4. `tests/ledger/reading-verbs.tsv`: the unit's reading verbs
5. `tests/ledger/transfer-and-sweeps.tsv`: transfer and the two sweep verbs
6. `tests/ledger/lanes-and-rhythms.tsv`: the lane verbs and the rhythm verbs
7. `tests/ledger/store-verbs-and-configuration.tsv`: the store verbs and the configuration verbs
8. `tests/ledger/reference-check-and-turns.tsv`: the reference check and the turns, last after its unix loop stand-ins were replaced by compiled Rust loop tests that run on every platform

## The columns

The header row is exact, tab-separated:

```
family	file	full_title	kind	door	disposition	owner_family	staying_tests	plants
```

- `family`: the family id, equal to the ledger file's stem.
- `file`: the test file's path from the repository root (`tests/...` or `extensions/...`).
- `full_title`: the case's full title as the vitest JSON reporter names it (`assertionResult.fullName`, the ancestor titles and title joined as the reporter emits them).
- `kind`: one of the six kinds: `logic`, `door`, `command-line-own` (the command line's own), `process`, `setup`, `shared`. `shared` means logic shared by every family; `setup` means a verb used only to prepare another subject. A mixed case is split per assertion into rows that share `file` and `full_title`.
- `door`: `command-line`, `data-program`, `other`, or `private`.
- `disposition`: `kept` or `retired`. Only `logic`, `door`, `command-line-own`, and `process` rows retire; a setup or shared row is kept untouched. A `command-line-own` row retires only to a direct test of the command line's functions in the engine crate: its `staying_tests` names at least one `rust:` test under `base/crates/engine/tests/` and its `plants` names at least one plant. A `process` row retires only to the Rust in-process proof of the signal, lock, or stop path it leaves: its `staying_tests` names at least one `rust:` test under `base/crates/` and its `plants` names at least one plant. The command line's own logic (argument checks, byte checks, relabelled refusals, confirmation lines, help forms) is proven by those direct calls on every platform, with one outside case staying for each verb at the command line; setup and shared rows stay non-retirable. Under provisional Q1, the full-wait rows of task hand-in-every-wait-and-keep-one-full-wait were reclassified from process to logic retired with their short-wait code tests and plants (a wait for a lock or a turn is logic proven once: the product hands the one constant `ctx_storage::LOCK_WAIT` of 60 s at every wait call, tests of the code hand milliseconds, and every refusal line keeps the literal `(60 s timeout)`); the one kept full-wait outside case is KR-b in `tests/unit-verbs/storage-faults-native.test.ts`, kept process, and the checker is unchanged. A kept row writes `-` for either column except a recorded note of a trimmed part (`tests/engine/config.test.ts` row 29 carries its trimmed live config.lock wait part's staying tests and plant).
- `owner_family`: `-` on every row under the reconciled one-owner convention: all eight families are taken, no `shared` row remains, and each case belongs to exactly one family ledger, whose `family` column names its owner (see "One owner for every case"). While a family is untaken, a `shared` row names the family that owns its logic, one of the eight family slugs: `task-verbs`, `unit-writing-verbs`, `entries-and-findings`, `reading-verbs`, `transfer-and-sweeps`, `lanes-and-rhythms`, `store-verbs-and-configuration`, `reference-check-and-turns`, and is sorted into that family's ledger as logic, a door's proof, or the command line's own when the family is taken; the checker still validates that form in its fixture.
- `staying_tests`: for a retired row, the staying test of each layer the row crosses, separated by `||`: `vitest:<file>::<full_title>` (a test present and passed in the report) or `rust:<path>::<fn name>` (a test declared in that source file). A retired `command-line-own` row names at least one `rust:` entry under `base/crates/engine/tests/` (the direct engine-crate test that calls the command line's function and reads its text and exit code). A retired `process` row names at least one `rust:` entry under `base/crates/` (the in-process Rust proof of the signal, lock, or stop path it leaves). A retired `data-program` door row names at least one `rust:` entry, the record crate's in-process door wiring test. A kept row writes `-`.
- `plants`: for a retired row, its plants separated by `||` (the plant's diff or scratch kept by the retiring lane); a retired `command-line-own` row names at least one. A kept row writes `-` unless it carries a pending gap note in `plants`, as the three kept door-wide rows do for the no-hook-told rule. A retired `data-program` door row whose cited in-process wiring test only refuses before the job is built, or whose planned in-process wiring test is missing at the cut, carries a `pending-positive:` entry in `plants` naming the verb and the positive round-trip wiring test still needed.

Every field escapes backslash, tab, newline, and carriage return as `\\`, `\t`, `\n`, and `\r`.
Rows sort by `file`, then `full_title`, ties broken by `kind`, `door`, and `disposition`.
A row repeated in all nine columns is a duplicate and reads red in the checker; two mixed
assertion rows of one case that share `kind`, `door`, and `disposition` stay distinct by their
`staying_tests` and `plants`.
A mixed case whose rows include a kept row must be present and passed in the report; only a case
whose rows are all retired must be absent.

## One owner for every case

All eight families are taken, so the shared-row stage is over and no `shared` row remains. Every
case `file :: full_title` belongs to exactly one family ledger, its owner; the ledger's `family`
column names that owner and `owner_family` is `-` on every row. The cross-ledger duplicates the
second reader found were settled to this convention:

- The 85 shared rows whose owner family already carried the classified row were removed from the
  non-owner ledgers; the owner's classified row (logic, a door's proof, or the command line's own)
  stands alone.
- The 9 kept-vs-retired conflicts went to the owner's retired logic row (the lock wait to
  reference-check-and-turns, the listing and search forms to reading-verbs, session.refs to
  unit-writing-verbs, the transfer collision to transfer-and-sweeps); the kept mirror rows in the
  other ledgers were removed.
- The 13 shared rows absent from their owner ledger were classified in the owner ledger: the
  data-program refusals and answer rules as logic retired with their core tests and pending
  positive wiring where the data door wiring is refusal-only or missing; the canonical-layout and
  quote-rule view cases as the entries-and-findings family's adopted rows (lines 34 to 37 and 49),
  later reclassified as logic retired with their core tests in
  `base/crates/ctx-core/tests/canonical.rs`; the storage state-gone fault case as process
  command-line kept. Their shared rows in the earlier ledger were removed.
- The 58 same-disposition cross-family duplicates were settled to one owner: the family whose
  subject the case tests, preferring a non-setup row and then the earliest declared family for a
  setup-only smoke case (the driver smoke set's SF6 read views case is owned by task-verbs and
  classified as a door proof); for each, the other ledgers' rows were removed.
- The two writes-native shared rows in unit-writing-verbs are a door's proof, command line door,
  kept, with their owner family taken, so they are classified as `door` rows in that ledger.

No case carries both a kept and a retired row across ledgers, and no case appears in two family
ledgers. A mixed case split by assertion keeps its kept assertion under the owner's rule inside
its one owning ledger; 13 such cases carry two rows each (1,073 rows over 1,060 distinct cases).
`tests/support/check-ledger.ts` enforces the convention with `checkLedgerOwnership`: any case in
two family ledgers or any surviving `shared` row reads red, and `tests/support/ledger-baseline.ts`
refuses the same and sums distinct cases over the owner families. A family-scoped report carries
cases owned by another family when the report's files overlap; `--complete` accepts a case named
in a sibling ledger, and a row for a file the report does not cover is checked by the report that
covers it.

## The whole-suite closed list

`tests/ledger/closed-list.tsv` is the whole-suite closed list: every case of the suite that starts
the built program is named there with its kind and its reason, across the 17 vitest projects and
the four cargo project values. It stands beside the eight family ledgers and does not replace
them.

- Header, escape, and order: the header row is exact, tab-separated:
  `project	file	full_title	kind	reason`. Every field escapes backslash, tab, newline, and
  carriage return as `\\`, `\t`, `\n`, and `\r`. Rows sort by `project`, then `file`, then
  `full_title`, ties broken by `kind`, with no blank rows and no duplicate `project`, `file`,
  `full_title` key.
- Projects and files: `project` is one of the 17 vitest project names (`harness`, `drivers`,
  `unit-record`, `unit-verbs`, `governance`, `filters`, `engine`, `hooks`, `laws`, `packages`,
  `base`, `store-module`, `integration`, `driver-smoke`, `ast-doc-graph`, `docs-discipline`,
  `toolchain-filters`) or one of the four cargo project values (`cargo-base`,
  `cargo-ast-doc-graph`, `cargo-docs-discipline`, `cargo-toolchain-filters`). A vitest `file`
  sits under the project's own folder (`tests/<project>/`, `extensions/<project>/tests/`, or
  `tests/fixtures/worked-package/tests/` for the packages project); a cargo `file` is a Rust test
  path under `base/crates/.../tests/` or `extensions/<name>/rust/.../tests/`.
- `full_title`: for a vitest case the full title as the vitest JSON reporter names it
  (`assertionResult.fullName`, ancestor titles and the case title joined by one space); for a
  hook start `hook:<name>` keyed by `file` plus the hook name (the suite path space-joined, or
  the file path for a file-level hook); for a cargo start the `#[test]` function name (the
  checker also accepts `<file>::<fn>`).
- Kinds: `kind` is one of the six retire-rule kinds imported from `tests/support/check-ledger.ts`
  (`KINDS`): `logic`, `door`, `command-line-own`, `process`, `setup`, and `shared`. A new kind is
  refused by the checker and is a question for the master; the list does not add one on its own.
- Reason: `reason` is a non-empty one-line sentence saying why the case needs a real run, and for
  a process case (a wait, kill, signal, lock, or install) why it earns its keep. Placeholders
  (`-`, `TBD`, `TODO`, `n/a`, `none`, `similar to ...`, `as appropriate`, and the like) are
  refused, and so is a reason that spans lines.
- What starts the built program: a built or placed product executable staged from `base/` or an
  extension: the ctx binary, the placed storage and data scripts, the extension CLI binaries
  (such as `ast-doc-graph`, `docs`, and the toolchain filter program), and a shipped payload
  shell script started through the product. Host tools started by tests (`git`, `sh` without a
  product script, `awk`, `date`, `ps`, `mkfifo`, `sleep`, `true`, `cargo`, `bun`, and their like)
  start none. The `harness-plugins` bun suite (28 files) is not a vitest project and is excluded
  with the verified reading that it starts no built program; its files carry no rows.
- Wildcard rows: the checker matches a `*` in a row's `full_title` as any run of characters, so a
  table-expanded `it.each` or `it.for` title may be named by one wildcard row; the two
  storage-freeze hook rows use them (`tests/drivers/storage-freeze.test.ts` ::
  `hook:the move's own writes between two drivers * to *` and
  `hook:the storage moving freeze on *`). Expanded exact titles are recommended, and with
  `--report` the check verifies every expanded report title a starting row claims (a starting
  wildcard never claims a report title matching a non-starting sibling declaration).
- Relation to the eight family ledgers: the family ledgers under `tests/ledger/<family>.tsv`
  keep their nine-column schema and their checker `tests/support/check-ledger.ts`, which
  enforces the family schema and its retirement rules; `tests/ledger/baseline.tsv` is frozen at
  cut `de8ffb61`. Family rows move as their
  retirements land: a case kept in a family ledger that starts the built program appears in both
  files (its family row keeps `family`, `kind`, `door`, `disposition`, `owner_family`,
  `staying_tests`, and `plants`, and its closed-list row keeps `project`, `file`, `full_title`,
  `kind`, and `reason`); a case retired in a family task leaves `closed-list.tsv` in the same
  commit that marks its family row retired, so the closed list equals the cases present in the
  suite that start the built program. `closed-list.ts` imports `KINDS` from `check-ledger.ts`,
  and `check-ledger.ts --complete` stays family-scoped in use (over a
  whole-suite report it flags every non-family case UNNAMED).
- Adding a row: a row is added by a visible tracked edit to `tests/ledger/closed-list.tsv` in the
  same commit as the test change that starts the program or the case that retires; there is no
  auto-generation. Use the two reconciled legs first. The case-attributed census runs the suite
  under `CTX_TEST_CASE_CENSUS=1` (one case at a time per file, a separate compact census line
  from each launch, no change to the compare launch log when the variable is off) through
  `cd tests && bun support/case-census.ts`, which prints candidate starting cases and hook rows
  and writes its raw files under `.contexture/tmp/` (a lane's own scratch folder may be named
  with `--out=` under `.contexture/tmp/`); `--project=<name>` and `--file=<text>` narrow a run.
  The static scanner runs over the live tree as `bun tests/support/closed-list.ts` (TypeScript
  compiler 6.0.3, already pinned, over the vitest projects and their support modules, plus Rust
  test files for the cargo projects; the check runs under one second on the tree, the scan alone
  about 300 ms). Every census starting case must be scanner-flagged or named as a scanner
  exception, and every scanner hit must appear in the census or be explained (platform-only,
  skipped, or a wrapper never reached); a mismatch stops the change until fixed or named.
- Check: `bun tests/support/closed-list.ts` (optional `--report=<json>` from a vitest JSON
  report, `--root=<dir>`, `--ledger=<path>`) exits 0 and prints one count line on stdout:
  `closed list: ok (<N> starting cases, <H> hook starts, <C> cargo starts, <P> projects, <R> rows)`
  where N counts starting declarations (a table declaration counts once while each expanded title
  carries its own row), H the hook starts, C the cargo starts, P the projects, and R every ledger
  row. With `--report` it also checks every expanded report title a starting declaration claims
  and never lets a starting wildcard claim a report title matching a non-starting declaration in
  the same file. Findings are one per line on stderr (UNNAMED starting case, STALE row, UNKNOWN
  kind, EMPTY reason, DUPLICATE, UNSORTED, UNKNOWN project, ABSENT rust fn, an unnamed hook or
  cargo start) with exit 1; a usage, read, or parse failure exits 2. The live check runs in the
  governance project as `tests/governance/closed-list.test.ts`, which checks the real ledger and
  tree and derives its counts from the parsed ledger and the scanner, so adding a row with its
  ledger entry keeps the governance test green; its plants cover the unnamed starting case, a
  planted row removal, schema, helper, hook, cargo, extension, and host cases.
- Instrument and blind spots: the census is the factual leg of the two, and its cost is a wall
  (one case at a time plus the heavy entries on their own); it misses a case skipped or run only
  on another platform, a direct child process outside the launch helper, and the cargo and bun
  suites that have no launch log. The static scanner is the fast enforcement leg: it can miss
  dynamic dispatch, a string-built shell command, a re-export through an unexpected wrapper, or a
  table expansion count. Its Rust half walks only `.rs` files under a `/tests/` directory; the
  in-crate `#[cfg(test)]` modules of `base/crates/*/src` are not scanned, and a check of those
  source tests today finds no built-program start there. Reconciliation between the two legs
  names each such gap; a platform-only or skipped case is explained there, never silently
  dropped. The reading-verbs retirement deleted ten whole test files and their cases, removed 207
  closed-list rows in the same commit (including the `search-identity` query cases and its hook
  start), and left the check at `closed list: ok (1855 starting cases, 95 hook starts, 127 cargo
  starts, 21 projects, 2820 rows)`; `tests/ledger/baseline.tsv` stays frozen at cut `de8ffb61`.
  The deleted files are `tests/unit-record/canonical-model.test.ts`, `tests/unit-record/listings.test.ts`,
  `tests/unit-record/search.test.ts`, `tests/unit-record/unit-lifecycle.test.ts`,
  `tests/unit-verbs/board-audit.test.ts`, `tests/unit-verbs/diagnose.test.ts`,
  `tests/unit-verbs/folded-record.test.ts`, `tests/unit-verbs/list.test.ts`,
  `tests/unit-verbs/search-identity.test.ts` with its `search-identity.golden.json`, and
  `tests/unit-verbs/search-mode.test.ts`; `tests/sets.ts`'s heavy list no longer names
  `unit-verbs/search-identity.test.ts`, and `CASE_SKIP_REASONS.searchFanout` is removed from
  `tests/support/posix.ts`. The transfer-and-sweeps retirement deleted two whole test files and
  their hook starts (`tests/unit-verbs/document-set.test.ts` and
  `tests/unit-verbs/list-nudge-native.test.ts`), removed 69 closed-list rows in the same commit
  (67 case rows and the two hook rows), trimmed the eight remaining family files to their kept
  cases and the trimmed mixed case 68/69, moved the file-level hooks of
  `tests/unit-verbs/migrate-sweep-native.test.ts` and `tests/unit-verbs/migrate-sweep.test.ts` to
  the file top level with their hook rows retitled, and left the live check at `closed list: ok
  (1810 starting cases, 93 hook starts, 127 cargo starts, 21 projects, 2751 rows)`. The
  lanes-and-rhythms retirement deleted `tests/unit-record/lanes.test.ts` whole, trimmed
  `tests/unit-verbs/lane.test.ts` and `tests/unit-verbs/rhythm-native.test.ts` while preserving the
  reference-owned cases in `lane.test.ts`, kept `tests/unit-verbs/rhythm.test.ts` untouched, and
  removed 114 closed-list rows in the same commit, leaving the live check at `closed list: ok
  (1743 starting cases, 93 hook starts, 127 cargo starts, 21 projects, 2637 rows)`; its ledger
  stands at 126 rows over 126 distinct cases in 6 files, 12 kept rows over 12 distinct cases and
  114 retired rows over 114 distinct cases.

The store-verbs-and-configuration family is retired and green: `tests/ledger/store-verbs-and-configuration.tsv`
carries 210 rows over 208 distinct cases in 18 files, kinds logic 143 (all retired,
including line 85 reclassified from command-line-own to logic retired, rows 7 and 25
reclassified from process kept to logic retired under provisional Q1, and row 53 reclassified
from process kept to logic retired under provisional Q7),
command-line-own 31 (all retired; the original 27 kept rows minus line 85 plus lines 107, 108,
109, 162 and 163 reclassified from logic), door 18 (12 command-line and 6 private, all kept),
process 18 (15 command-line and 3 private, all kept), setup 0, shared 0; dispositions 36 kept
rows over 36 distinct cases (12 command-line door, 6 private door, 15 command-line process, 3
private process) and 174 retired rows over 173 distinct cases (the retired rows include the
all-retired duplicate-title pair lines 77/78, while the mixed case lines 81/82 keeps its
process row 82; row 29 stays kept process with its live config.lock wait part trimmed and noted,
the wait part retired to the config_writer_wait tests and P-E07). Row 53, the data-doorway
condition-race case, was retired under the retire rule to the file driver's own Rust test
`base/crates/storage/tests/posix_conditions.rs::a_conditional_put_holds_the_namespace_lock_while_its_stdin_is_held_open`
with the LOCKDROP plant diff sha256
`3fcb0fe49b5abba01604bb8a78afe8b9faf6c795f3fb4fb247b32f293ee37d82` (outside red on the
pre-deletion thin driver without `FIXTURE_COND_HOLD`, staying test red rc 101, restored green
rc 0), and its case was deleted from `tests/engine/data-doorway.test.ts`. Every retired row cites the verified staying tests and plants from the
logic, CLI, core, direct-engine and fix-lane reports: core and storage tests for the core
decisions, the config and store renderer sentence tests for refusals (including the
`base/crates/record/tests/renderer_store.rs` matrix for the store grammar, violation and
broken reference sentence rows), `base/crates/storage/tests/posix_conditions.rs` for the
condition rows 40, 41, 42, 54, 55, `tests/drivers/batch-crash.test.ts` conflict and
absent-condition titles for row 42, `base/crates/engine/tests/command_line.rs` direct
tests for every retired command-line-own row and app-layer piece (including rows 107-109,
162-163, and the app half of row 128), and one kept command-line door case per verb for the
door layer. The 52 duplicated vitest staying entries are reduced to one entry per row,
over-cited holders are dropped, and weak outside assertions named by the reports (SC-129,
SC-03/06/07/08/09/13/15/16/17/18/19/20/22/23/24/35/36/39/54/57/59/60/61/62/66/80/81/107/108/110/111/132/134
and CLI weak probes W01-W03, row 77's word-only assertion, row 47's posix-only outside case)
are recorded as `notes:` entries with zero pending or fallback markers. Live rule ids for the
two non-rule title brackets are carried on the core test comments: row 84 `[CONTAINER_PART, F12]`
has SC-40 `[store-r6]` on
`base/crates/ctx-core/tests/store_check.rs::a_stored_declaration_absent_or_dropped_refuses_and_a_file_record_is_read_instead`,
and row 85 `[native-builtins criterion 4]` is proven by the new minimal core CRLF declaration
test `base/crates/ctx-core/tests/store_text.rs::a_declaration_of_crlf_lines_reads_as_its_lf_twin_and_writes_lf`
tagged SC-145 `[the-engine-r-m2xwe]` (plant CRLF-145 removed the carriage-return strip at
`base/crates/ctx-core/src/store_text/record.rs`, staying test red rc 101, restored green rc 0);
the vitest titles stay byte-identical because vitest files are not edited in the evidence lane.
The retirement deleted five whole test files (`tests/engine/module-config.test.ts`,
`tests/store-module/changes.test.ts`, `tests/store-module/scratch-faults-native.test.ts`,
`tests/store-module/config-native.test.ts`, and `tests/store-module/declaration.test.ts`),
trimmed 12 of the 13 remaining files keeping the 37 kept rows and the six hook rows, with
`tests/store-module/concurrency.test.ts` untouched, removed 172 closed-list rows (169 case
rows and the three hook rows of the deleted files with hooks), and left the check at
`closed list: ok (1647 starting cases, 90 hook starts, 127 cargo starts, 21 projects, 2465
rows)` at that retirement. Task hand-in-every-wait-and-keep-one-full-wait then trimmed
`tests/engine/config-owner.test.ts` and `tests/engine/config-owner-native.test.ts`, trimmed only
the live-lock wait part of `tests/engine/config.test.ts` and retitled it, reclassified rows 7 and
25 logic retired under provisional Q1, and kept row 29 process with its trimmed part noted. The
family-scoped check over its report exits 0 with 36 kept, 174 retired, and zero
findings; the ledger-baseline check runs in its raw-logs-absent fallback against the tracked
ledgers, with `tests/ledger/baseline.tsv` untouched and frozen at cut `de8ffb61`.

The reference-check-and-turns family ledger is retired and green:
`tests/ledger/reference-check-and-turns.tsv` carries 193 rows over 193 distinct cases in 15
files, one row per case with `owner_family` `-`. The evidence lane flipped the 47
`command-line-own` rows (lines 67 to 106, 127, 143 and 190 to 194) to retired, citing the direct
engine tests in `base/crates/engine/tests/command_line.rs` and their plants. After those flips
the ledger then held 54 kept rows over 54 distinct cases (1 door command-line line 107, 50
process, 3 setup lines 108, 165 and 182) and 139 retired rows over 139 distinct cases (92 logic
and 47 command-line-own; rows 2, 10, 39 and 43 reclassified from process kept to logic retired under
provisional Q1 with their short-wait tests and plants); doors command-line 135, data-program
19, other 39; kinds logic 92, command-line-own 47, process 50, setup 3, door 1, shared 0; zero
pending-positive entries and zero fallback markers. At the storage wave's step seven, rows 185
(K3, the held read outside case) and 189 (the outside lock-pid case) retired to the Rust
in-process proofs
`base/crates/storage/tests/front_driver_child.rs::signal_during_in_process_posix_write_cleans_lock_temp_and_stage`,
`base/crates/ctx-loop/tests/signal_hold.rs::signal_cleanup_holds_the_registry_through_the_exit_seam`,
and
`base/crates/storage/tests/stop_points.rs::lock_pid_file_carries_the_handed_pid_value_while_the_lock_stands`
with their plants and their closed-list rows removed; the ledger now holds 52 kept rows over 52
distinct cases (1 door command-line, 48 process, 3 setup) and 141 retired rows over 141 distinct
cases (92 logic, 47 command-line-own, 2 process); kinds process 50, setup 3, door 1, shared 0. Rows 5 and 47 to 55 cite the positive wire test
`base/crates/record/tests/wire.rs::task_add_builds_the_add_job_and_puts_its_answer_back` and
rows 56 to 60 cite `base/crates/record/tests/wire.rs::lane_create_builds_the_create_job_and_puts_its_answer_back`.
Each retired logic row cites the applicable core tests in
`base/crates/ctx-core/tests/refs_check.rs`, `tasks.rs`, `lanes.rs`, `entries.rs` and
`findings.rs`, the portable loop tests in `base/crates/ctx-loop/tests/reference_route.rs`,
`reference_walk.rs` and `turn.rs` where it crosses the loop, the renderer sentence tests in
`base/crates/record/src/refusal.rs` where it crosses a refusal, and the direct engine tests for
the app ref-refusal wiring where applicable; rows 129 to 142 also cite the new direct engine walk
tests `base/crates/engine/tests/command_line.rs::direct_record_and_finding_ref_walks_refuse_missing_and_owner_kinds`
and `direct_task_and_lane_ref_walks_refuse_missing_and_owner_kinds` (the record/finding test
through the compiled drawer-root walk stand-in
`base/crates/engine/tests/support/mod.rs::use_walk_drawer_ctx/walk_entry`, placed only during that
test and cleared after, and the task/lane test through the real built `ctx` child), and row 5 cites
the new portable public-turn test
`base/crates/ctx-loop/tests/turn.rs::the_public_turn_holds_the_default_sixty_second_wait_constant`;
every plants entry records the plant's diff sha256 and its outside, staying and restored readings. Over-cited holders that stayed green on the plants were dropped (the
renderer short-form and broken-shape tests on RefSuggested and RefCheckShape rows,
`replace_rewrites_an_unstarted_lanes_recipe_alone` and the refs-to target test on
CORE-REF-SUGGESTED and CORE-REF-SHAPE rows, the finding and lane door tests on line 123, and
the record C door cases where not holders).

The retirement lane deleted `tests/unit-verbs/verb-output-native.test.ts` whole
and removed its `tests/sets.ts` heavy entry, trimmed `tests/drivers/lock-wait.test.ts` to its 7
kept rows, `tests/unit-verbs/input-bytes.test.ts` to rows 107 and 108,
`tests/unit-verbs/input-refs.test.ts` to rows 138 and 165,
`tests/unit-verbs/compressed-views.test.ts` to its reading-owned board legend case,
`tests/unit-record/module-data.test.ts` to its task-verbs-owned UD-3,
`tests/unit-verbs/lane.test.ts` to its 6 kept lanes and rhythm cases (removing the two REFUSALS
blocks and their constants), `tests/unit-verbs/record.test.ts` to C, E-13/R-f and N-a,
`tests/unit-verbs/refs-to.test.ts` to N-b, and left `tests/drivers/storage-freeze.test.ts`,
`tests/drivers/storage-freeze-native.test.ts`, `tests/drivers/store-contract-posix.test.ts`,
`tests/engine/data-lock-race.test.ts`, `tests/unit-verbs/storage-faults-native.test.ts` and
`tests/unit-verbs/storage-faults.test.ts` untouched at that retirement; its scanner printed
`closed list: ok (1606 starting cases, 88 hook starts, 127 cargo starts, 21 projects, 2332 rows)`
after 133 rows were removed (131 case rows and 2 hook rows, the deleted census hook and the
removed refs-to describe hook). Task hand-in-every-wait-and-keep-one-full-wait then deleted
`tests/drivers/storage-freeze-native.test.ts` whole, trimmed `tests/drivers/lock-wait.test.ts` to
its 6 kept rows (removing the live-holder wait), trimmed `tests/drivers/store-contract-posix.test.ts`,
`tests/drivers/storage-freeze.test.ts` and `tests/unit-record/transfer-native.test.ts`,
strengthened KR-b in `tests/unit-verbs/storage-faults-native.test.ts` as the one kept full wait,
and left the live closed list at `closed list: ok (1595 starting cases, 88 hook starts, 128 cargo
starts, 21 projects, 2305 rows)`. Task run-the-file-driver-under-another-name-as-the-second-driver then retired the data-doorway condition-race case to the file driver's own Rust test, removed its closed-list row, and added five `cargo-base` rows (four `name_place.rs` tests and `resolver_door.rs`'s `move_list_answers_the_raw_driver_listing_for_the_move_engine`), leaving the live closed list at `closed list: ok (1569 starting cases, 85 hook starts, 146 cargo starts, 21 projects, 2278 rows)`. `tests/ledger/baseline.tsv` stays frozen at cut `de8ffb61` (sha256
`c1d1af4a5f58cb5ef8b28048305d5907b23574e46d62d8fae6c55c3d88cc9ec9`); its `--check` runs the
raw-logs-absent fallback consistency mode and the master's answer of 2026-12-19 holds that the
raw logs are gone and the baseline is no longer regenerable from its inputs, a limit the final
report names.

Three retire-rule gaps were closed tests-only at 5050888c with no product change (product sha256
`144872f7eaf38ea3e8621ad4edb825aad68f6c7084f99dbfbb71841766b2d018`), and one nuance remains
recorded in the ledger notes without masking. The row 5 unit-lock 60 s bound is now held by the
portable loop test `base/crates/ctx-loop/tests/turn.rs::the_public_turn_holds_the_default_sixty_second_wait_constant`:
the reapplied TURN-BOUND plant diff sha256
`14b569c98c67b372eeb90b8d1a976d44bb6cccbfd72d66db5075f00607067285` (original
`cf19a44fdc48a2012a9a5cbead38cab5ef1613002f1d8b0cfbbf940f5a99cbc4`, whose outside row 5 read red
failed with `waited 1157.351083 ms` against `>= 57000` and green restored) reddens the new staying
test rc 101 FAILED in 1.14 s while the holder is live within 2 s, restored green rc 0 passed in
2.34 s; the test is portable with no `cfg(unix)` or shell and `src/turn.rs` stays untouched,
carrying RC-01. Rows 129 to 142's engine `refs_wire` exist layer is held by the direct in-process
tests `base/crates/engine/tests/command_line.rs::direct_record_and_finding_ref_walks_refuse_missing_and_owner_kinds`
and `direct_task_and_lane_ref_walks_refuse_missing_and_owner_kinds`: the reapplied
ENGINE-REFS-WIRE-EXIST plant diff sha256
`12062716e214e460aeb932ca53cfcc01d9e34321742c9fa53098be9f2cadef08` (original
`3e478a938aea8a06659bb43da3d4ba7e522485798bf9c1530519228505e1180e`, which reddened outside rows 129
to 142, row 129 reading `expected [ +0, ...(1) ] to deeply equal [ 1, '' ]`, and green restored)
reddens the record/finding test rc 101 FAILED (record --ref missing target left 0 right 1,
recorded entry landed, stderr empty), restored green rc 0 passed in 0.34 s, while the task/lane
test stays green planted rc 0 passed in 0.12 s and restored green rc 0 passed in 0.20 s because it
uses the real built `ctx` child and is independent of exist; the record/finding test stands on the
compiled drawer-root walk stand-in
`base/crates/engine/tests/support/mod.rs::use_walk_drawer_ctx/walk_entry` because the support Case
has no `.contexture/ctx` entry, placed only during that test and cleared after. Row 129's
`compose#x` is really `RefCheckOwnerNotInstalled` (the owner class is none): the
record/finding/task/lane direct engine tests assert `record: error: ref 'compose#x': owner
'compose' is not installed (ERR_ENTITY_NOT_FOUND)`, the core test
`base/crates/ctx-core/tests/refs_check.rs::an_uninstalled_owner_refuses_as_ref_check_owner_not_installed`
now includes `compose#x` with `AddressOutcome::NoSuchOwner` and carries RC-41 while the missing
test drops it and keeps RC-42, 43 and 48 to 53 (88 RC comments total), and the portable fake ctx
in `base/crates/ctx-loop/tests/reference_walk.rs` answers none for `compose` with
`the_owner_answers_map_to_the_three_ref_check_kinds` expecting `Want::NotInstalled(compose)` and
one `_owner compose` launch with no get child. Its closure plants are CORE-WALK-NOSUCH reapplied
diff sha256 `960ced41352f95b53bc4039d940e7ee1850a908d9cabbd98987993237c9023bc` (original
`1145c95d278ec8342089052dcab54f1a3774a5ac4cf5dd12d2636f5fabdc344d`) reddening the core
uninstalled-owner test rc 101 FAILED left `RefCheckMissing{reference compose#x}` right
`RefCheckOwnerNotInstalled{owner compose}`, restored green rc 0 passed; CORE-WALK-MISSING
reapplied diff sha256 `56352ac058755d9008cd0c5223edb0c3e788b00519eb6c643b86531496da1019`
(original `3e234aaf91d756e88031600bbb30d10ff5e81f2fe65fdd0375754c0cd8a5b1ac`) staying green rc 0
passed on that test and restored green; LOOP-ADDR-NOSUCH reapplied diff sha256
`50ea2e8b77ab264dcf655b25893b8c09fa286ffb7b92d97e149349aee7a6a711` (original
`b5860be2acc8919bc3abf4d21e289f75fc30d2693679be687c3a32c5b0fc8080`) reddening the portable walk
kinds test rc 101 FAILED left `RefCheckOwnerNoGetVerb` right `RefCheckOwnerNotInstalled`, restored
green rc 0 passed; RENDERER-OWNERNOTINSTALLED diff sha256
`27bec848cddaac59b6ab7110ad66595deda2af5df7e52f08aebc509e50f06f2b` reddened outside rows 129,
132 and 133 while RENDERER-MISSING diff sha256
`f580083ee41475d744d17f0ee1bc2a991f7ea146cfb0b4bafda4d6e9220567a4` left row 129 green (none
class); `docs#workspace/the-record/the-record-r999` answers owner `'docs'` is not installed in the
direct minimal drawer (docs absent), and `file#no/such/file.sh` is held as local Missing by the
core and loop tests. The remaining nuance is the CORE-DISTINCT duplicate-only dedupe on row 128:
dropping only the duplicate filter in `distinct()` is likely unobservable because `Data.address`
answers per `Ref`, so duplicate-only dedupe is unproven by a staying test unless a stronger plant
or test is added. Those affected rows carry the retire-rule
consequence: they cannot retire on the cited holders until the missing staying tests exist or
the cases stay kept. Weak outside assertions recorded in the ledger notes: rows 91 to 99 newline
cases only assert `contains newline`; rows 102 to 106 carriage-return cases only assert rc 1,
unchanged picture and a startable task; rows 111 and 113 note the loose malformed-ref regex and
weak compressed-view title wording; rows 126 and 192 leave the outside case green on the engine
and empty-line plants; rows 145 to 164 do not observe the docs index child launch (the portable
route test does); row 174's outside case does not observe the plain ref's child launch (the
portable route test does); and rows 79 and 80 test the shared `--body` byte check while real
stdin stays with the kept lane report door case.

The task-verbs and unit-writing-verbs command-line-own retirement moved 22 rows to direct engine tests in `base/crates/engine/tests/command_line.rs` with their plants (task-verbs `E-3` row 48 retired; unit-writing `OB-b` nine rows, `OB-c` four rows, `OB-d`, `OB-e`, and `V-b` six rows), kept the twelve around-verbs hook rows with their reason (real hook child processes inherit the streams, so a blocked hook's write-standing and stream order cannot be observed through `Output::capture`), retitled the mixed `E-2`, `X-b`, and `X-k` rows (`E-2` to a raw `@task` block on stdin is retired and refuses rc 1, adding no task; `E-3` to task update rewrites the objective and task show reads it back, retiring its command-line-own row and keeping the door row; `X-b` to task add --refs exits 0 with empty stderr; `X-k` to a malformed slug refuses rc 1 and adds no task), and kept the `X-h` named-help dispatch row provisionally. The task-verbs ledger stands at 63 rows over 58 distinct cases in 15 files, 40 kept rows over 40 distinct kept cases and 23 retired rows over 22 distinct retired cases (command-line-own 14 rows: 10 kept and 4 retired); the unit-writing-verbs ledger stands at 55 rows over 55 distinct cases in 11 files, 17 kept rows over 17 distinct kept cases in 5 files and 38 retired rows over 38 distinct retired cases (command-line-own 28 rows: 6 kept hooks and 22 retired); both carry zero `pending-positive:` and fallback markers. The direct tests `task_update_no_field_refuses_with_the_fixed_line_and_help_names_it`, `objective_refuses_bad_arguments_with_todays_lines_and_writes_nothing`, `bootstrap_and_objective_refuse_bad_objective_text_share_the_line_and_create_no_unit`, `objective_help_flags_print_the_help_table`, `objective_treats_a_unit_named_help_as_a_unit`, and `writing_verbs_with_no_argument_answer_their_exit_code` hold the moved rows with the four raw helpers `stamp_raw`, `close_raw`, `reopen_raw`, and `refs_raw`; the unit-writing `V-b` direct test strengthens the outside case's rc-only assertion with exact usage lines, and the `OB-d` direct test pins exact table bytes where the outside case checks required table lines. Its retirement removed 21 closed-list rows and retitled four (the `E-3` row stays as door) and left the closed list at `closed list: ok (1602 starting cases, 88 hook starts, 127 cargo starts, 21 projects, 2311 rows)` at that retirement. `tests/ledger/baseline.tsv` stays frozen at cut `de8ffb61` (sha256 `c1d1af4a5f58cb5ef8b28048305d5907b23574e46d62d8fae6c55c3d88cc9ec9`); its `--check` runs the raw-logs-absent fallback consistency mode and the master's 2026-12-19 answer holds that the raw logs are gone and the baseline is no longer regenerable from its inputs, a limit the final report names.

## The two doors

The command line keeps one outside case for each verb, the cheapest that crosses that verb's own
wiring and shows its answer on the streams and its exit code. Its own logic (argument checks, byte
checks, relabelled refusals, confirmation lines, help forms) is proven by direct calls of the
command line's functions in the engine crate on every platform
(`base/crates/engine/tests/command_line.rs`), and its `command-line-own` rows retire to those
direct tests with their plants, one outside case staying for each verb. The data program's door keeps no
outside case for each verb, only a few for the door as a whole: that the program starts, answers
on its wire, exits right, and holds its two own rules, a caller's full address landing unchecked
and no hook told. Each verb's wiring at that door, the job built from the wire call and the
answer put back on the wire, is held by an in-process test of the record crate on every platform.
A verb whose wiring cannot be reached in process without a change of the product keeps its one
outside case there, marked `door=data-program`, `disposition=kept`, and names the fallback reason
in `plants` prefixed `fallback:`.

Before a retired row goes, the retire rule plants a break at each layer it crosses: the outside
case reads red on the plant first, then the named staying test reads red, then both read green
once the source is restored. A retired data-program door row also carries the in-process record
crate wiring test and its plant; a break in that verb's door wiring reads red on the outside case
first and then red on the in-process test.

## The checker

```
bun tests/support/check-ledger.ts <report.json> <ledger.tsv> [--complete]
```

The checker reads a named vitest JSON report (`tests/.reports/last.json` is the run's report)
and one ledger file. It exits 0 only when the ledger's header, escapes, kinds, doors,
dispositions, owner families, and order are valid, every kept case is present and passed in the report, every
case whose rows are all retired is absent from the report, and every staying test is present and
passed (vitest entries) or declared (rust entries). Only `logic`, `door`, `command-line-own`,
and `process` rows may retire; a retired `command-line-own` row must name at least one `rust:`
staying test under `base/crates/engine/tests/` and at least one plant, a retired `process` row
must name at least one `rust:` staying test under `base/crates/` and at least one plant, and
setup and shared rows stay non-retirable. With `--complete`, every test the report
carries must be named by a ledger row, so a row deleted from a clean ledger reads red. Exit 1
names each finding on stderr; exit 2 is a usage, read, or parse failure.

## The ceiling on program starts

`tests/ledger/ceiling.tsv` is the tracked ceiling on program starts, the second half of the guard
beside the closed list, and it stands apart from the eight family ledgers, the closed list and
the frozen baseline. Time is printed and gates nothing; the count of program starts is the
gated cost.

- File and schema: the header row is exact, tab-separated:
  `set	project	metric	lowest	ceiling	reason`. Every field escapes backslash, tab, newline, and
  carriage return as `\\`, `\t`, `\n`, and `\r`. Rows sort by `set` (`everyday` then `release`),
  then `project` (`(all)` first, then project name ascending), then `metric` (`product_calls`,
  then `storage_calls`, then `child_starts`), with no blank rows, no duplicates, and every set,
  project and metric row required. `set` is `everyday` (the fast set's 16 projects,
  `FAST_PROJECTS` in `tests/sets.ts`) or `release` (the heavy set's five projects: `driver-smoke`,
  `drivers`, `engine`, `packages`, `unit-verbs`); each set has `(all)` plus one row per project
  of the set, three metrics each, 69 rows live. The metrics: `product_calls` counts every
  launch-log call line (one program start through `tests/support/exec.ts`); `storage_calls` sums
  `storage.length` over calls whose storage is a non-null array (an empty array adds 0 and counts
  null-storage); `storage` is the library counter's standing lines (`CTX_TEST_STORAGE_LOG`) for a
  covered call on every platform; `children` counts the child starts the call made
  (`CTX_TEST_CHILD_LOG`), and `child_starts` sums it over every call line, counted whether or not
  the call carries storage. Every call line must carry `children` as a non-negative safe integer:
  a missing, negative or non-integer `children` makes the log malformed and the check exits 1
  naming `malformed JSONL (call line children must be a non-negative integer)`. `bun
  tests/support/counter-check.ts <log>` proves the counter is non-blind and well formed,
  printing `counter: ok (<N> calls, <C> covered calls, <E> storage entries, <H> child starts)` rc
  0 only when every call line carries a string array or null `storage` and a non-negative integer
  `children`, and at least one call carries a nonempty `storage` array; a blind counter (no
  nonempty storage array) exits 1, and usage, a missing or unreadable log folder, no worker file,
  a malformed line, a missing field, or no call lines exit 2. `tests/harness/storage-counter.test.ts`
  pins the exact library lines and the child count on the in-process path as the counter's positive
  control, and the step-one frozen `storage-wave/results/before.json` keeps the historical shim
  parity (`check-before` exiting 0). The step-one census `storage-wave` tools validate
  `raw/trial.json` as tracked (top-level `ties` objects with `id`, `file`, `symbol`, `cases`,
  `observed`, plus `hidden_ties`, `withdrawn`, `added`, and `get`/`batch` legs with `exit_code: 0`,
  `returned: false`, BEFORE present and AFTER absent markers, stdout/stderr, and control), and take
  `storage-wave/results/raw/machine-case.json` as the machine-case raw role
  (`storage-wave/results/machine-case.json` may stay as a copy). A log whose every call carries
  null storage prints a notice that storage calls read zero and the ceiling still governs.
- The two bases of the table, in one place: at the storage wave's step seven the ceiling was based
  again at the change of what a storage call costs, a storage call no longer starting a program
  and `child_starts` counting the children the product still starts while step one's children
  included the storage resolver processes; the rows the one wave's new cases had breached are part
  of that base (the cut ceiling's 7,776 product calls against the re-based 9,172 floor is the
  recorded example), 33 over-ceiling rows were hand-raised to measured with their sentence reasons
  and then both sets were lowered to `lowest=ceiling=measured`. At closing task five the ceiling
  was based again on the merged tree of closing task one at head 9b2de1ba from the fresh logged
  fast and heavy runs. At the landing of round five the ceiling was counted again on the merged
  tree at head d827f6b8 from the fresh logged fast and heavy runs: 69 rows, 41 floor-locked
  (lowest=ceiling=measured, reason `-`), 28 headroom rows, everyday (all) product_calls
  9345/9551, storage_calls 17759/19603, child_starts 4709/4971, release (all) product_calls
  3455/3460, storage_calls 10613/10884, child_starts 6617/6818; headroom rows: everyday engine
  product_calls 1531/1687, everyday unit-verbs product_calls 1378/1428, everyday (all)
  product_calls 9345/9551, everyday docs-discipline storage_calls 2905/3150, everyday engine
  storage_calls 3087/4335, everyday hooks storage_calls 493/495, everyday store-module
  storage_calls 339/375, everyday unit-verbs storage_calls 6640/6953, everyday (all) storage_calls
  17759/19603, everyday ast-doc-graph child_starts 151/192, everyday docs-discipline child_starts
  619/649, everyday drivers child_starts 1413/1484, everyday engine child_starts 813/893,
  everyday harness child_starts 364/392, everyday integration child_starts 20/25, everyday
  store-module child_starts 23/30, everyday (all) child_starts 4709/4971, release drivers
  product_calls 726/731, release (all) product_calls 3455/3460, release drivers storage_calls
  1703/1733, release engine storage_calls 1714/1744, release packages storage_calls 6727/6928,
  release unit-verbs storage_calls 158/168, release (all) storage_calls 10613/10884, release
  driver-smoke child_starts 348/392, release drivers child_starts 5686/5829, release packages
  child_starts 339/353, release (all) child_starts 6617/6818; each project row's lowest sums to
  its (all) row's lowest and each project row's ceiling sums to its (all) row's ceiling. Every
  row that breached its ceiling was hand-raised to its measured count with its sentence reason,
  the (all) rows following the new project sums: the ten round-five outside cases in the engine
  project (146 product calls, 1,214 storage calls and 78 child starts over the engine ceilings),
  task 9's added help usage call in unit-verbs (one product call, 8 storage entries), and timing
  or merged-tree movement elsewhere (2 storage entries in hooks, 36 in store-module, one child
  start in ast-doc-graph, four in everyday drivers, 19 in release driver-smoke and 22 in release
  drivers); each raised row's reason names its cost. On the merged tree after round five's
  landing, at head 9d98c336, three fresh logged fast runs (walls 198.47, 208.54 and 224.95 s) and
  the merge-review run observed everyday storage_calls 19032 to 19238 and child_starts 4871 to
  4899; the tight everyday rows docs-discipline storage_calls 2905 to 3150, engine storage_calls
  3087 to 4330, ast-doc-graph child_starts 151 to 192, drivers child_starts 1413 to 1484, harness
  child_starts 364 to 392 and store-module child_starts 23 to 30 were raised with sentence
  reasons naming their observed maxima and headroom, and the everyday (all) rows follow the new
  project sums (19293 and 4969). When the disk unit's work took origin's main at c10d32f3, the
  merged tree at a4f1b1ca measured in a logged fast run (wall 132.18 s) everyday (all) 9515
  product calls, 19134 storage calls and 4918 child starts, and each row it breached was raised to
  its measured count by exactly what its three closed-list cases cost, each case counted alone in
  a logged run: tests/engine/close-worktree-hook.test.ts 10 product calls, 20 storage entries and
  2 child starts (engine product_calls 1677 to 1687, storage_calls 4330 to 4335 over the observed
  4315, child_starts 891 to 893), and in unit-verbs R-close-scratch 8 product calls and 42
  storage entries and the LEFT_ON_DISK report case 5 and 39 (product_calls 1379 to 1392,
  storage_calls 6648 to 6729); the everyday (all) rows follow the new project sums (9515, 19379
  and 4971). At the v0.98.0 release head the logged fast run of test:prerelease measured
  everyday (all) 9551 product calls, 19358 storage calls and 4844 child starts; the four new
  closed-list cases in unit-verbs cost 36 product calls and 224 storage entries (two finding
  alias JSON cases in records-aliases.test.ts and two finding-name cases in
  records-notes-waits-findings.test.ts), raising unit-verbs product_calls 1392 to 1428 and
  storage_calls 6729 to 6953, and the everyday (all) rows follow the new project sums (9551,
  19603 and 4971). At the release round's merged head aea3330d the full gate's heavy set measured
  6728 child starts with release drivers at 5794, and the two breaching rows were raised on
  purpose: release drivers child_starts 5686/5829 (+35 above the measured 5794, timing variance
  in the store-move and driver-behavior cases) and release (all) child_starts 6617/6818 (its
  project rows' ceiling sum); the gate's fast set measured 9515 product calls, 19133 storage
  calls and 4841 child starts within all ceilings.
- Reason and raising: `lowest` is the floor recorded for the row; `ceiling` is the current limit;
  both are non-negative integers with `ceiling >= lowest`. `reason` is `-` when the ceiling equals
  the floor (floor-locked), and otherwise a non-placeholder one-line sentence (the closed list's
  placeholder refusal: empty, `-`, `TBD`, `TODO`, `n/a`, `none`, `similar to ...`, `as
  appropriate` and the like refused) saying why the ceiling stands above the floor. Raising a
  ceiling is a visible hand edit of `tests/ledger/ceiling.tsv`: raise `ceiling` above `lowest` and
  write the sentence reason; static validation refuses with exit 1 `RAISE without reason: <set>
  <project> <metric> <lowest> to <ceiling> (line <N>)` when the reason is missing or a placeholder,
  refuses a ceiling below its lowest, refuses a sentence reason on a floor-locked row, and refuses
  unknown sets, projects, metrics, missing or extra rows, duplicates, unsorted rows and
  non-integer values. A hand edit that also raises `lowest` is indistinguishable from an initial
  setting without git history: named limit, the tracked diff is the visible record.
- The check: `bun tests/support/ceiling.ts --check --set=<everyday|release> --log=<dir>
  [--ceiling-file=<path> --closed-list=<path> --previous-closed-list=<path>]`. It reads a logged
  run folder's `worker-*.jsonl` files, counts every `kind` `call` line, maps each call's file to
  its project (`tests/<project>/...` to that project, `extensions/<ext>/tests/...` to `<ext>`,
  `tests/fixtures/worked-package/tests/...` to `packages`), requires `children` as a non-negative
  safe integer on every call line, and compares `(all)` and every project row of the named set
  against the measured counts for all three metrics. A missing or empty log folder, a missing
  ceiling or closed-list file, or bad usage exits 2; a malformed JSONL line, a missing or bad
  `children`, a call file mapping to no known project or to a project outside the set, a missing
  ceiling row, a refused upward lowering, or static validation errors exit 1. A count above the
  ceiling exits 1 with one line per breach: `ABOVE ceiling: <set> <project> <metric> <count> >
  <ceiling>` (both the project row and the `(all)` row when both are over). Clean exits 0
  printing `ceiling: ok (<set>: <N> product calls, <M> storage calls, <C> child starts, <F>
  files; within 69 row ceilings)`. The live table's validity and the check's behavior are held by
  `tests/governance/ceiling.test.ts` in the governance project (50 files, 1027 tests at this
  change), including the ceiling plants: a case that adds product starts reads red naming the
  project and metric and the new closed-list case, a storage-only over-ceiling log reads red
  naming `storage_calls`, a child-only over-ceiling log reads red naming `child_starts`, a
  missing, negative, fractional or string `children` exits 1, a raise without a reason is refused
  for empty, `-` and every placeholder, the same row with a sentence is green, a ceiling below
  lowest is refused, and `--lower` rewrites all three metrics downward and refuses upward. A
  governance test parses the two-bases paragraph above and compares its row counts, `(all)`
  lowest and ceiling figures and headroom row list to the live table.
- New closed-list cases: on a breach, the checker names every case new on the closed list for the
  over-ceiling projects (or for every project of the set when only `(all)` is over). It takes the
  current `tests/ledger/closed-list.tsv` and diffs its rows of those projects against the closed
  list at the last commit touching `tests/ledger/ceiling.tsv` (`git log -1 --format=%H --
  tests/ledger/ceiling.tsv`, then `git show <sha>:tests/ledger/closed-list.tsv`), printing a
  `closed-list snapshot: commit <sha> (<N> rows)` header and one `NEW closed-list case: <project>
  <file> :: <full_title>` line for each row absent from that snapshot. The pure `checkCeiling`
  takes the previous closed-list text injected; when git is unavailable or the ceiling file has no
  history, the check prints `CLOSED-LIST snapshot unavailable` and lists every current closed-list
  row of the over-ceiling projects as new. A new case that starts the program adds its closed-list
  row in the same commit; the next logged run fails naming the project and the new case.
- Lowering one command:
  `bun tests/support/ceiling.ts --lower --set=<everyday|release> --log=<dir>
  [--ceiling-file=<path>]`. It counts the logged run, validates the table, refuses with exit 1
  naming `RAISE needed: <set> <project> <metric> <measured> > <ceiling> (raise by hand with a
  reason; --lower only lowers)` rows when a measured count exceeds a ceiling, and writes nothing;
  otherwise it rewrites only that set's rows atomically (`<path>.tmp-<pid>` then rename) to
  `lowest=ceiling=measured` with reason `-`, leaving the other set's rows untouched, printing
  `lowered: ...` rows and a summary line, exit 0. An equal count is a no-op line `ceiling: no
  change`, exit 0. Lowering never needs a reason.
- Time printed, gates nothing: `tests/support/run-set.ts` always prints a set wall line
  (`set: fast rc=<code> wall=<s> s` or `set: heavy entries=<n> rc=<code> wall=<s> s`) and, when
  `CTX_TEST_CALL_LOG` names a folder, writes `wall.txt` there; the timing reporter still prints
  every vitest run's walls. The ceiling check prints `time: <s> s (printed, gates nothing)` when
  `wall.txt` is present and never validates or gates on it: missing, zero or huge wall values
  leave the exit code unchanged (a clean run stays 0 and a red run stays 1 with no time line).
- Gates wiring and limits: the static validity and the kept plants run in every task gate's
  governance project and in the release gate's full vitest run. Every later task's logged fast
  proof run adds `bun tests/support/ceiling.ts --check --set=everyday --log=<dir>`. The release
  gate (`bun run test:prerelease`) chains the harness-plugins bun suite, the base cargo tests,
  `test:extensions`, `bun support/run-set.ts fast --ceiling`, `bun support/run-set.ts heavy
  --ceiling`, then `VITEST_PRERELEASE=1 vitest run`; each `--ceiling` sets its log folder under
  `.contexture/tmp/release-gate/<fast|heavy>` (or `--ceiling=<dir>`), cleans only the log layout in that
  folder, runs the set, and then runs the ceiling check for `everyday` on fast and `release` on
  heavy, a red set keeping its own exit code over a green check.
  `tests/governance/ship-gate.test.ts` pins that chain and `tests/package.json` carries it.
  Unlogged everyday runs (`test:fast`, `test:heavy`) run no check and pay no slowdown, since
  logging is an overlay. Limits: the launch log covers only `tests/support/exec.ts` launch calls,
  not direct child processes in tests or the cargo and extension crates (the closed list covers
  static starts separately); the storage channel rides the library counter on every platform for
  covered calls and `children` counts child starts, an uncovered call carries null storage (a log
  whose every call carries null storage prints the notice that storage calls read zero, the ceiling
  still governing); project mapping assumes call files
  sit under `tests/<project>/`, `extensions/<ext>/tests/`, or the worked-package fixture; the
  new-case diff needs git and falls back to naming every current row; and `tests/ledger/baseline.tsv`
  stays frozen at cut `de8ffb61` (sha256
  `c1d1af4a5f58cb5ef8b28048305d5907b23574e46d62d8fae6c55c3d88cc9ec9`) with its raw-logs-absent
  `--check` fallback and the master's 2026-12-19 answer that it is no longer regenerable from its
  inputs, a limit the final report names.

## The data-door door-wide cases chosen once

The master's word of 2026-12-17 on the data program's door keeps a few outside cases for the
door as a whole, chosen once in the ledger task and standing for every family; no family adds its
own. The chosen list is the three rows with `kind=door`, `door=data-program`,
`disposition=kept` in `tests/ledger/task-verbs.tsv`:

1. `tests/unit-record/wire-refusals.test.ts` :: `the record data wire keeps the shell's extra-argument refusal at the process boundary task.get refuses an argument it does not take through the placed program` proves the placed program starts, carries argv to the wire, refuses the malformed call at the process boundary with one stderr line and exit code 1 and nothing on stdout. The wire's own malformed-call refusals are proven in process in `base/crates/record/tests/wire.rs` wherever the call can be made in process; this outside case shows the started program alone.
2. `tests/unit-record/refusals.test.ts` :: `the refusals through the unit data script TC75 [the-record-r9, the-engine-r21]: refusals print one fixed stderr line and nothing on stdout` proves the started program answers refusals on its streams and exits right across functions (`task.get`, `session.create`, `entry.record`).
3. `tests/unit-record/module-data.test.ts` :: `the unit module's own data cases UD-3 [the-record-r18]: the data level takes every full address shape as written; the target check is the verbs', through each owner's get, before the call` proves the door's first own rule: a caller's full address lands unchecked at the data level, the target check belonging to the verbs through each owner's get before the call.

The second own rule, that no hook is told at the data program's door, has no outside case and
adds none: no family adds a fourth outside door-wide case. The rule is held on every platform by
a portable in-process test, `base/crates/record/tests/door_policy.rs::a_door_run_tells_no_hook`
(a `Loop::door` run answers with an empty `tells` list after its write landed) and
`base/crates/record/tests/door_policy.rs::an_installed_scope_in_hand_hook_writes_no_marker_on_a_door_write`
(an installed task-landing hook module writes no marker when a data-door write lands, and the
same hook writes its marker when told through the real `_hooks` runner). The policy is code in
`base/crates/ctx-loop/src/run.rs` (`Policy::door`, `Telling::None`); the unix-only
`base/crates/ctx-loop/tests/run.rs::a_refused_landing_tells_no_hook` remains the refused-landing
holder and is no longer the only in-process holder. The three kept door-wide rows in
`tests/ledger/task-verbs.tsv` carry the same statement in their `plants` column. No
fallback is claimed or expected for any verb: all record door functions are public and reachable
in process without a product change, so no verb keeps a per-verb outside case at the data
program's door by fallback. The only kept `door`/`data-program` rows are the three above; the
three retired `door`/`data-program` rows in `lanes-and-rhythms.tsv` are the lane verbs' per-verb
door cases retired under the data-door rule. The in-process door tests open the record crate's
`Store` over the opened storage values and reach the real posix file driver in process, with no
resolver program started and no `CTX_STORE_RESOLVER`; the core posix driver is called by name
with no placed file consulted, and only the no-hook positive control starts the built `ctx`
`_hooks` runner.

The private `ctx _data` doorway is not the unit module's data program door: the
store-verbs-and-configuration ledger has zero `door=data-program` rows, and its 18 `ctx _data`
rows are `door=private`, which the master's data-program word left undecided and did not retire.
Its 6 kept door rows (lines 44, 45, 46, 48, 49, 50), 3 kept process rows (lines 39, 43, 56)
and 9 retired logic rows (lines 40, 41, 42, 47, 51, 52, 53, 54, 55, proven by the core data tests
and the storage posix condition tests) stand as the ledger sorted them, and no in-process
record-crate wiring test or fallback is claimed for this family. The retirement keeps the 6 door
and 3 process rows and deletes the 9 retired logic cases while keeping the ledger rows.

## The ledger baseline

`tests/ledger/baseline.tsv` is the tracked baseline beside the ledgers, frozen at cut `de8ffb61`
(product sha256 `83d93455683c7cc2823ba611ea26668f91195c5b5961eaea1b9658096fc39a72`), generated by
`tests/support/ledger-baseline.ts` from the raw logs it names. It is the cut's record, not a
live count: the live counts are the closed list's (see "The whole-suite closed list") and fresh
reports. Commands:

```
bun tests/support/ledger-baseline.ts            print the generated baseline
bun tests/support/ledger-baseline.ts --write    write tests/ledger/baseline.tsv from the raw logs
bun tests/support/ledger-baseline.ts --check    verify the tracked file
```

With the raw cut logs present, `--check` regenerates the baseline from them and exits 0 only
when `tests/ledger/baseline.tsv` matches it byte for byte. When every raw cut input is absent
(for example after scratch cleanup), `tests/ledger/baseline.tsv` stays the frozen cut record and
`--check` prints a notice that the raw cut inputs are absent and byte-for-byte regeneration was
skipped, then verifies the tracked file against the eight current family ledgers and raw-row
declarations with the baseline consistency rules: it prints a success line and exits 0 on clean
and exits 1 naming each inconsistency. Any other error still rethrows; `--write` and the
unflagged print are unchanged. The master's answer of 2026-12-19 to the scratch-cleanup
question holds that the provisional answer stands: the raw logs are gone and are not
regenerated, the baseline stands as the frozen record of the cut and is no longer regenerable
from its inputs, the fallback `--check` prints its notice every time it verifies consistency,
and the final report names that as a limit of the gain's proof; `tests/ledger/baseline.tsv` stays
byte identical at sha256 `c1d1af4a5f58cb5ef8b28048305d5907b23574e46d62d8fae6c55c3d88cc9ec9`.

The baseline has five record kinds in one TSV: `raw` names every raw input by workspace-relative
path and sha256 (a launch log's sha256 is the tree digest of its sorted `worker-*.jsonl` files,
sha256 over `<file sha256>  <file name>` lines); `project` names each run wall with its raw source
and `reads=single run`; `family` gives each family's files, rows, distinct cases, product calls,
null-storage calls, and storage calls; `file` gives each family-file pair's distinct outside
cases, ledger rows, product calls, null-storage calls, storage calls, log sources, and project
wall; `sum` gives the project distinct-case sums and remainders. The script refuses a family file
absent from the stored launch logs, so a missing family file is run logged and never left as a
gap.

The raw logs at the cut are `fast-after-end` and `heavy-after-end` under
`.contexture/tmp/end-gate-after-side/`; `tests/unit-verbs/concurrency.test.ts`, the one family
file absent from the stored end logs, was run logged in the ledger close (18 passed, 79 calls) as
`concurrency-log` and its raw log is named in the baseline. The fresh full project reports
(`reports/<project>.json` and `.timing.json` under
`.contexture/tmp/core-separation-inward-ledger/`) give cases and single-run walls for
`unit-record`, `unit-verbs`, `store-module`, `engine`, and `hooks`; `gate-fast-nolog` and
`nolog-summary` give the 16 no-log fast project walls and the 163 s run wall; `heavy-after` and
`heavy-summary` give the 30 heavy entry walls and the 25 min 11 s total (1,511 s, sum of entry
timing walls 1,474.9 s). Every wall in the baseline is a single run and is written as a single
run; a wall quoted as a gain is read three times on each side before it is quoted as a gain. The
hooks wall is its 5.0 s rerun after the global setup build; the first run read 7.0 s wall and
93.50 s console and is kept in the shared scratch, not used as the baseline wall.

Named gaps outside the eight families: the stored end logs drop or filter seven files measured
in the pre-drop stored logs (concurrency 79 calls, authoring 78, worked-package notes 31,
store-sweep-native 60, batch-crash 251, driver-behavior 37, store-posix-native 66); the packages
files `real-catalog.test.ts` (alone 14/14) and the three installer exclusions have no logged pass;
stored end logs have 625 null-storage calls (615 fast and 10 heavy, 665 with pre-drop logs), a
named class gap; the heavy wall has no per-project row in the raw output, only the run total and
the 30 entry readings. No family file of the 84 ledger files is left as a gap.

## Project sums, remainders, and named multiplicity

This section records the cut baseline at `de8ffb61`: the suite counts and remainders below are
the cut's, and `tests/ledger/baseline.tsv` stays frozen there. They are not live counts. The
families' retirements since the cut (task-verbs and unit-writing-verbs retired 35 cases, then
entries-and-findings and reading-verbs retired their families; reading-verbs alone retired 214
distinct cases over 216 rows, then transfer-and-sweeps retired 75 distinct cases over 76 rows, and lanes-and-rhythms retired 114 distinct cases over 114 rows) and the everyday-set fixes changed the suite's expanded counts, so
for live counts read the closed list's count line (`bun tests/support/closed-list.ts`) and fresh
reports; the eight family ledgers still carry 1,073 rows over 1,060 distinct cases.

The project sum is taken over distinct `file :: full_title` cases, not over ledger rows: a mixed
case split by assertion counts once, and its rows all sit in the one owner ledger. Under the
one-owner convention (see "One owner for every case") no shared row remains and no case appears
in two family ledgers. The eight ledgers carry 1,073 rows over 1,060 distinct cases; the 13
extra rows are the mixed assertion splits of 13 cases inside their owner ledger. The family
ledgers' distinct cases sum to the 1,060 union cases (63 + 55 + 95 + 240 + 91 + 126 + 210 + 193
rows; 58 + 55 + 93 + 238 + 89 + 126 + 208 + 193 distinct cases). The tracked baseline regenerates
these counts from the raw logs and refuses a cross-family duplicate or a surviving shared row.

The table below is the cut baseline at `de8ffb61`, not a live reading:

| project | expanded run results | distinct `file :: full_title` keys | ledger distinct cases | remainder (distinct unnamed) |
| --- | --- | --- | --- | --- |
| unit-record | 140 | 140 | 137 | 3 |
| unit-verbs | 724 | 720 | 624 | 96 |
| store-module | 156 | 156 | 156 | 0 |
| engine | 363 | 363 | 64 | 299 |
| hooks | 46 | 46 | 22 | 24 |
| five projects | 1,429 | 1,425 | 1,003 | 422 |
| other projects, ledger-owned cases only (base 5, driver-smoke 8, drivers 43, integration 1) | not measured at the cut | 57 owned | 57 | not measured (the cut read 0 for the unnamed remainder of the owned cases only; base alone ran 68 cases, so 57 is not a run remainder) |

The remainder named per project at the cut: unit-record 3, `tests/unit-record/concurrency.test.ts` TC22,
`tests/unit-record/fresh-store.test.ts` TC25 unknown function, and
`tests/unit-record/data-payload-native.test.ts` UD-12 payload bytes; unit-verbs 96 distinct
unnamed cases (720 distinct keys minus 624 ledger distinct; 724 expanded results with the 4
duplicate-title results named below); store-module 0; engine 299 (363 minus 64, non-family engine
files); hooks 24 (46 minus 22); five projects 422 (3 + 96 + 0 + 299 + 24, 1,425 distinct keys
minus 1,003 ledger distinct, 1,429 expanded results). The 57 other-project cases are the cut's
ledger-owned cases (base 5, driver-smoke 8, drivers 43, integration 1), not a whole-project run
count or a remainder of those projects; the 57 owned other-project cases plus the 1,003
five-project cases are the 1,060 distinct cases of the eight ledgers. The live whole-suite
counts are the closed list's: the check prints its count line, and its rows in
`tests/ledger/closed-list.tsv` name every case that starts the built program.

Named multiplicity limits: `tests/unit-verbs/list-native.test.ts` emits the ledger-named key
`ctx unit list: the forms, the repo filter, the refusals, and the retired verbs [the-record-r-lst33] list --active refuses rc 1 with the usage on stderr` twice (one duplicate result) and the
ledger-named key `ctx unit list: the forms, the repo filter, the refusals, and the retired verbs [the-record-r-lst33] list --all refuses rc 1 with the usage on stderr` four times (three duplicate
results), because its `it.for` titles format an array with `%s`: 4 duplicate-title results,
making the unit-verbs report's 724 results 720 distinct keys. `tests/drivers/storage-freeze.test.ts`
likewise emits 34 runtime tests over 31 distinct titles, three duplicate-title pairs (`store.put`
twice, `store.batch` twice, `storage.sweep` twice), each pair under `the storage moving freeze at
the dispatch, over a recording driver [the-engine-r-mvf01, the-engine-r21] under a live holder ...
refuses at once rc 2 with its own line, and no driver runs`; the reference-check-and-turns ledger
carries 31 rows for that file, and the drivers report's 43 ledger distinct keys are outside the
five projects. The checker groups report assertions by `file :: full_title`, so both limits
collapse to one key per title and never change a ledger row count.

## The unix loop stand-ins and pending family-stage work

The seven loop crate test files built for unix alone at the cut, with the stand-in each uses and
what replacing it takes (from `base/crates/ctx-loop/tests/`):

| file | stand-in | replacement work |
| --- | --- | --- |
| `address.rs` | replaced: two rustc-compiled Rust ctx stand-ins via `tests/common/mod.rs::place_at` (at the cut: `#!/bin/sh` ctx stand-in plus a second sh script, `PermissionsExt`) | done: no shell and no `PermissionsExt`, runs on every platform |
| `file_write.rs` | none (no sh script, no `PermissionsExt`) | remove `#![cfg(unix)]` after Windows lock folder and pid semantics verification |
| `hooks.rs` | `#!/bin/sh` ctx script logging args and stdin, `PermissionsExt` | cross-platform executable helper with the same three behaviors and `.exe` suffix |
| `land.rs` | replaced: portable rustc-compiled resolver via `tests/common/mod.rs` (at the cut: `#!/bin/sh` resolver scripts `DOOR_RESOLVER`, `RESOLVER`, `SECOND_REFUSED` and `PermissionsExt`) | done: the resolver is compiled at test runtime with rustc, no shell or unix modes, runs on every platform |
| `run.rs` | replaced: two rustc-compiled Rust resolver and ctx programs via `tests/common/mod.rs::place` and `place_at` (at the cut: two `#!/bin/sh` scripts, `PermissionsExt`) | done: no shell and no `PermissionsExt`, runs on every platform |
| `turn.rs` | removed `#![cfg(unix)]`; the public turn and library-lock tests run portable, including the two inline 150 ms `src/turn.rs` tests cited as wait proofs | done: no unix gate and no shell stand-in |
| `upkeep.rs` | replaced: portable rustc-compiled resolver via `tests/common/mod.rs` (at the cut: `#!/bin/sh` resolver script answering leftovers, sweep, and health JSON and `PermissionsExt`) | done: no shell or unix modes, runs on every platform |

The rows citing these seven files carry the unix stand-in precondition in their `plants` column:
the `sh` stand-in is replaced with a cross-platform helper before the case leans on the test. At
the cut eight rows cited them: the task-verbs row X-l (`land.rs`) and seven transfer-and-sweeps
rows (`land.rs` in the one-batch transfer row and `upkeep.rs` in the leftovers and document-set
rows); no other ledger row cited one of the seven. The task-verbs row X-l now cites the portable
`land_encode.rs::puts_keep_the_plans_order_in_one_batch`, whose pure encode test moved out of
`land.rs` without `#![cfg(unix)]`, no shell stand-in, and no product change; the seven
transfer-and-sweeps rows now cite the portable `land.rs` and `upkeep.rs` tests whose shell
stand-ins and `PermissionsExt` were replaced by the rustc-compiled test helper in
`base/crates/ctx-loop/tests/common/mod.rs` (compiled at test runtime into
`CARGO_TARGET_TMPDIR`, copied into each drawer as the placed resolver with the platform's
`EXE_SUFFIX`, no shell and no `#![cfg(unix)]`, release build output unchanged, product hash
equal), so both files run on every platform and no transfer-and-sweeps row leans on a unix-only
stand-in. The reference-check-and-turns loop lane then replaced the shell stand-ins in
`address.rs` and `run.rs` with rustc-compiled Rust programs through `base/crates/ctx-loop/tests/common/mod.rs`
(`place_at` in `CARGO_TARGET_TMPDIR` with `EXE_SUFFIX`, no shell and no unix modes), removed
`#![cfg(unix)]` from `run.rs`, `address.rs` and `turn.rs`, and added the portable
`reference_route.rs` (five tests with a compiled fake ctx logging docs index child launches:
rows 144 to 164 and 174) and `reference_walk.rs` (three tests with a compiled fake ctx:
distinct addresses asked once in first-occurrence order, all addresses asked before refusal,
and the three ref-check kinds: rows 128 to 142) plus two public turn tests for row 5; the
remaining two files above (`file_write.rs` and `hooks.rs`) are the ones whose stand-ins still
await replacement.

The stand-in form is the family lane's choice recorded with its reason, under one condition:
what a release build makes does not change (the product's sha256 stays equal and no new program
appears among what a release build or an archive holds); a form that cannot meet it comes back as
a question. `file_write.rs` needs only `#![cfg(unix)]` removed after Windows verification;
`hooks.rs` needs a cross-platform executable helper, preferably a test-only helper binary or
self-mode test executable, with any `Cargo.toml` change recorded as a judgment call. Each
replacement is a precondition for a family leaning on that test. What cannot run on Windows here
is shown by the hosted run of the family's own landing before its merge; a loop test built for
every platform counts there and not before, and no outside case is kept only to cover a platform
meanwhile.

Pending in-process record-crate wiring tests at the cut (all door functions public and reachable
in process, so no fallback is claimed): the task-verbs family's five (`task.update`, `task.start`,
`task.complete`, `task.reopen`, `task.drop`) landed in `base/crates/record/tests/wire.rs` in the
task-verbs retirement, the unit-writing family's `session.objective` wiring test landed in
`base/crates/record/tests/wire.rs` in its retirement, the entries-and-findings family's seven
(`entry.get`, `entry.closure`, `finding.get`, `finding.list`, `finding.update`, `finding.drop`,
`finding.supersede`), the dedicated `finding.add` round trip, and the cross-family `lane.record`
round trip landed in `base/crates/record/tests/wire.rs` in its retirement, and the reading-verbs
family's six (`session.list`, `session.active`, `session.board`, `session.refload`,
`session.units`, `lane.get`) landed in `base/crates/record/tests/wire.rs` in its retirement with a
dedicated `session.refs_to` positive round trip and stronger exact-answer `session.refs_to` and
`search.query` positives, and the transfer-and-sweeps family's `unit.transfer` positive round
trip landed in `base/crates/record/tests/wire.rs` in its evidence pass, and the lanes-and-rhythms
family's `lane.create` and `lane.write_report` positive round trips landed in
`base/crates/record/tests/wire.rs` in its evidence pass, so the task-verbs, unit-writing-verbs,
entries-and-findings, reading-verbs, transfer-and-sweeps, and lanes-and-rhythms families'
pending wiring counts are 0; no planned wiring test remains for those families, and the
store-verbs-and-configuration family has zero `door=data-program` rows (its 18 `ctx _data` rows
are `door=private`, kept door/process or retired logic as stated above), so it adds no pending
wiring test and no `pending-positive:` marker. Positive job-built-and-answer round
trips are complete for every existing data-program invocation: all four former refusal-only
verbs (`session.board`, `session.refload`, `session.units`, and `lane.get`) have positive
round-trip wiring tests, as do the task verbs (`task.add`, `task.get`), the writing verbs
(`session.stamp`, `session.refs`, `session.create`), the entries and findings (`entry.get`,
`finding.get`, `finding.list`, `finding.supersede`), the lanes (`lane.create`, `lane.record`,
`lane.write_report`, `lane.get`), and `unit.transfer`.
Every retired `data-program` door row whose cited in-process record test only refuses before the
job is built, or whose planned wiring test is missing at the cut, carries an explicit
`pending-positive:` entry in its `plants` column naming the verb, the refusing or missing test,
and the positive round-trip wiring test still needed; 15 retired data-program rows carried the
marker at the cut (15 logic rows and 0 door rows), all in `reference-check-and-turns.tsv` (`lane.create` 5
and the stale foreign `task.add` note on 10 rows, both positive tests now existing in
`base/crates/record/tests/wire.rs`), and the ledger reconciliation cleared all 15: line 5 and
lines 47 to 55 cite `base/crates/record/tests/wire.rs::task_add_builds_the_add_job_and_puts_its_answer_back`
and lines 56 to 60 cite `base/crates/record/tests/wire.rs::lane_create_builds_the_create_job_and_puts_its_answer_back`.
112 retired data-program logic rows and the 3 retired data-program door rows cite an existing
positive round-trip test, with no pending-positive entry left in `task-verbs.tsv`,
`unit-writing-verbs.tsv`, `entries-and-findings.tsv`, `reading-verbs.tsv`,
`transfer-and-sweeps.tsv`, `lanes-and-rhythms.tsv`, `store-verbs-and-configuration.tsv`, or
`reference-check-and-turns.tsv`. The lanes-and-rhythms ledger cleared its 17 marker rows and 4
stale foreign `lane.get` notes: `lane.create` is cited on 11 retired rows and `lane.write_report`
on 7 (row 10 cites both), and its `lane.get` positive test exists in
`base/crates/record/tests/wire.rs`. The reference-check-and-turns ledger carries zero
pending-positive entries and zero fallback markers after its reconciliation.
The existing positive round-trip wiring tests per verb are:

| verb | positive in-process record-crate test |
| --- | --- |
| `session.create`, `session.close`, `session.reopen` | `base/crates/record/tests/wire.rs::the_close_and_reopen_doors_answer_todays_bytes` and `base/crates/record/tests/wire.rs::session_create_builds_the_create_job_and_puts_its_answer_back` |
| `session.load` | `base/crates/record/tests/golden.rs::the_legacy_fixture_answers_the_load` |
| `session.objective` | `base/crates/record/tests/wire.rs::session_objective_builds_the_objective_job_and_puts_its_answer_back` |
| `session.stamp` | `base/crates/record/tests/wire.rs::session_stamp_builds_the_stamp_job_and_puts_its_answer_back` |
| `session.refs` | `base/crates/record/tests/wire.rs::session_refs_builds_the_refs_job_and_puts_its_answer_back` |
| `session.audit`, `entry.record` | `base/crates/record/tests/audit.rs::tc63_each_record_check_a_verb_built_unit_can_carry_yields_exactly_its_finding` |
| `session.refs_to` | `base/crates/record/tests/wire.rs::session_refs_to_builds_the_refs_to_job_and_puts_its_answer_back`, the strengthened exact-answer positive branch of `base/crates/record/tests/wire.rs::the_shells_own_lines_stay_for_the_arguments_around_a_target_a_ref_and_a_refload` |
| `search.query` | `base/crates/record/tests/wire.rs::search_query_takes_a_number_a_listed_entity_and_a_lowercase_mode` (strengthened exact-answer bytes and read-backs) |
| `session.list` | `base/crates/record/tests/wire.rs::session_list_builds_the_list_job_and_puts_its_answer_back` |
| `session.active` | `base/crates/record/tests/wire.rs::session_active_builds_the_active_job_and_puts_its_answer_back` |
| `session.board` | `base/crates/record/tests/wire.rs::session_board_builds_the_board_job_and_puts_its_answer_back` |
| `session.refload` | `base/crates/record/tests/wire.rs::session_refload_builds_the_refload_job_and_puts_its_answer_back` |
| `session.units` | `base/crates/record/tests/wire.rs::session_units_builds_the_units_job_and_puts_its_answer_back` |
| `lane.get` | `base/crates/record/tests/wire.rs::lane_get_builds_the_get_job_and_puts_its_answer_back` |
| `lane.create` | `base/crates/record/tests/wire.rs::lane_create_builds_the_create_job_and_puts_its_answer_back` |
| `lane.write_report` | `base/crates/record/tests/wire.rs::lane_write_report_builds_the_report_job_and_puts_its_answer_back` |
| `entry.list` | `base/crates/record/tests/wire.rs::entry_list_takes_anchor_and_group_alone_and_reads_them` |
| `entry.get` | `base/crates/record/tests/wire.rs::entry_get_builds_the_get_job_and_puts_its_answer_back` |
| `entry.closure` | `base/crates/record/tests/wire.rs::entry_closure_builds_the_closure_job_and_puts_its_answer_back` |
| `lane.record` | `base/crates/record/tests/wire.rs::lane_record_builds_the_record_job_and_puts_its_answer_back` |
| `task.add` | `base/crates/record/tests/wire.rs::task_add_builds_the_add_job_and_puts_its_answer_back` |
| `task.get` | `base/crates/record/tests/wire.rs::task_get_builds_the_show_job_and_puts_its_answer_back` |
| `task.update` | `base/crates/record/tests/wire.rs::task_update_builds_the_update_job_and_puts_its_answer_back` |
| `task.start` | `base/crates/record/tests/wire.rs::task_start_builds_the_start_job_and_puts_its_answer_back` |
| `task.complete` | `base/crates/record/tests/wire.rs::task_complete_builds_the_complete_job_and_puts_its_answer_back` |
| `task.reopen` | `base/crates/record/tests/wire.rs::task_reopen_builds_the_reopen_job_and_puts_its_answer_back` |
| `task.drop` | `base/crates/record/tests/wire.rs::task_drop_builds_the_drop_job_and_puts_its_answer_back` |
| `task.list` | `base/crates/record/tests/wire.rs::task_list_takes_the_four_words_it_took_never_any_other` |
| `finding.add` | seed-based `base/crates/record/tests/wire.rs::task_list_takes_the_four_words_it_took_never_any_other` invoking `support::ok` `finding.add`, and `base/crates/record/tests/wire.rs::finding_add_builds_the_add_job_and_puts_its_answer_back` |
| `finding.get` | `base/crates/record/tests/wire.rs::finding_get_builds_the_get_job_and_puts_its_answer_back` |
| `finding.list` | `base/crates/record/tests/wire.rs::finding_list_builds_the_list_job_and_puts_its_answer_back` |
| `finding.update` | `base/crates/record/tests/wire.rs::finding_update_builds_the_update_job_and_puts_its_answer_back` |
| `finding.supersede` | `base/crates/record/tests/wire.rs::finding_supersede_builds_the_supersede_job_and_puts_its_answer_back` |
| `finding.drop` | `base/crates/record/tests/wire.rs::finding_drop_builds_the_drop_job_and_puts_its_answer_back` |
| `unit.transfer` | `base/crates/record/tests/wire.rs::unit_transfer_builds_the_transfer_job_and_puts_its_answer_back` |

In `lanes-and-rhythms.tsv` the `lane.create` row of the table is cited on 11 retired rows and
`lane.write_report` on 7 (row 10 cites both); its 17 pending-positive marker rows and 4 stale
foreign `lane.get` notes are cleared.

The three `finding.add` rows in `entries-and-findings.tsv` (TC13, TC72, TC32) no longer cite
`the_close_and_reopen_doors_answer_todays_bytes`, which never calls `finding.add`; they cite the
seed-based test above and the dedicated finding.add round trip. The task-verbs family's,
unit-writing family's, entries-and-findings family's, reading-verbs family's,
transfer-and-sweeps family's, and lanes-and-rhythms family's positive round-trip wiring tests are
now complete for all their entry, finding, task, session, search, lane, and unit.transfer door
verbs; their retired rows cite only positive round-trip tests. Every existing data-program verb
has a positive round-trip wiring test; no refusal-only invocation and no missing positive wiring
test remains in those families. The checker
over the family-scoped cut reports reads exit 1 only with these expected family-stage findings
(retired cases still present and absent staying rust wiring tests), every kept case present and
passed, every existing staying test present or declared, and every scoped report case named; the
task-verbs, unit-writing-verbs, entries-and-findings, reading-verbs, transfer-and-sweeps,
lanes-and-rhythms, and store-verbs-and-configuration families have retired their cases and added
their wiring tests where the data program's door requires them, so their fresh family-scoped
checks exit 0 with zero findings. The reference-check-and-turns ledger is retired and green:
its fresh family-scoped check over the kept-only report reads exit 0 with 52 kept rows over 52
distinct cases and 141 retired rows over 141 distinct cases (92 logic, 47 command-line-own, 2
process), zero absent staying rust lines, and zero pending wiring tests:

| family | retired cases still present | absent staying rust lines | total findings |
| --- | --- | --- | --- |
| task-verbs | 0 | 0 (0 planned wiring tests) | 0 |
| unit-writing-verbs | 0 | 0 (0 planned wiring tests) | 0 |
| entries-and-findings | 0 | 0 (0 planned wiring tests) | 0 |
| reading-verbs | 0 | 0 (0 planned wiring tests) | 0 |
| transfer-and-sweeps | 0 | 0 (0 planned wiring tests) | 0 |
| lanes-and-rhythms | 0 | 0 (0 planned wiring tests) | 0 |
| store-verbs-and-configuration | 0 | 0 (no data-program door rows) | 0 |
| reference-check-and-turns | 0 | 0 (0 pending wiring tests) | 0 |

Every other finding category is zero; the reference-check-and-turns retirement deleted
`tests/unit-verbs/verb-output-native.test.ts` whole, trimmed the touched files to their kept
cases as named above, removed 133 closed-list rows (131 case rows and 2 hook rows), and left the
check at `closed list: ok (1606 starting cases, 88 hook starts, 127 cargo starts, 21
projects, 2332 rows)` at that retirement; task hand-in-every-wait-and-keep-one-full-wait
leaves the live check at `closed list: ok (1595 starting cases, 88 hook starts, 128 cargo starts,
21 projects, 2305 rows)`. Task decide-the-four-rules-above-the-driver then brought the suite to
contract 5 and the four rules above the driver: it updated the planted contract 4 cards and
handshake tails to contract 5 and version 5.0.0, converted the direct-driver health verdict
cases in `store-posix`, `store-posix-native`, `store-fallback` and `store-fallback-native` to
the resolver front door, kept the `store-contract` health cases as plain driver facts, deleted
`tests/drivers/store-search.test.ts` whole (nine cases and its hook), retired 22 `store-contract`
cases (nine search, three key-pattern, one malformed key, one key outside the ASCII alphabet,
one reader-refusal mapping, two health malformed/undeclared namespace rows, and five wire rows:
three malformed list prefixes, one malformed namespace, and one undeclared namespace), retitled six
`store-contract` cases (the exact list, the key read, the contract 5 card, the two plain-fact
health cases, and the scoped plain-fact health case), trimmed the two malformed promote rows in
`store-fallback-native` to their missing-prefix row, retitled the `bare-base` contract 5 card
description and the `driver-fixture` card row, and added 13 `cargo-base` rows for the new
`base/crates/storage/tests/contract5.rs` (4) and `resolver_door.rs` (9) resolver-door tests. The
live check reads `closed list: ok (1578 starting cases, 87 hook starts, 141 cargo starts, 21
projects, 2284 rows)`; the store-contract set stays closed-list only with no
family ledger row (the store-search file was deleted whole), and the reference-check-and-turns and store-verbs-and-configuration family
ledgers are unchanged. Task answer-the-place-of-data-at-the-private-door-alone then retired the
eight fixture-driven docs cases by the retire rule: it deleted
`extensions/docs-discipline/tests/store/gate-store.test.ts` whole (six cases and its hook, seven
rows), removed S1 from `extensions/docs-discipline/tests/store/parity-smoke.test.ts` with its
`fixtureCorpus`/`storeCorpus` fixture setup (removing the S1 row and, since the kept `beforeAll`
now stages only the posix corpus and starts no built program, the setup-only hook's row), and
removed the fixture store-driver case from
`extensions/docs-discipline/tests/integration/root-move.test.ts` (keeping its hook and the six
posix guard cases). Ten closed-list rows left (seven gate-store, two parity-smoke including its
hook, one root-move); docs-discipline has no family ledger rows, so no family ledger changed and
`tests/sets.ts` stays as it is. The live check reads `closed list: ok (1570 starting cases, 85
hook starts, 141 cargo starts, 21 projects, 2274 rows)`. The task's new Rust storage place
(`base/crates/storage/tests/place.rs`), fixture driver place, core root, loop mapping, record
refusal, and engine door root and batch condition tests sit in existing or unattributed cargo
targets and add no closed-list rows. Task run-the-file-driver-under-another-name-as-the-second-driver then retired the data-doorway condition-race case to the file driver's own Rust test, removed its closed-list row, and added five `cargo-base` rows (four `name_place.rs` tests and `resolver_door.rs`'s `move_list_answers_the_raw_driver_listing_for_the_move_engine`), leaving the live check at `closed list: ok (1569 starting cases, 85 hook starts, 146 cargo starts, 21 projects, 2278 rows)`. Task make-the-behavior-test-the-one-proof-of-a-driver then retired 20 `store-contract` cases (17 repeating behavior steps, the contract 5 card to `contract5.rs` C5-01, `store.promote` none to `store-fallback-native.test.ts`, and the plain health facts to `contract5.rs` C5-04), split row 9 keeping only its bad-scan refusal trimmed as a posix wire refusal, left 32 `store-contract` driver-nature cases, updated `driver-behavior.test.ts` from 25 to 27 cases (the blind candidate retitled to differ at `l01`, the two health-shape cases removed, and four null checks added: no-cond skip by name on 91 unconditional steps, false-cond differing at `d01`, writers loss and doubled key at `w02`), removed 20 `store-contract` rows and replaced three `driver-behavior` rows with five, leaving the check at `closed list: ok (1555 starting cases, 85 hook starts, 146 cargo starts, 21 projects, 2260 rows)` at that retirement. Task take-the-freezes-two-small-steps then added five `cargo-base` rows for its new `base/crates/storage/tests/resolver_door.rs` and `waits.rs` tests (two `storage.healths` resolver-door cases, the `storage.healths` driver facts test, and the counting stand-in drain tests), leaving the check at `closed list: ok (1555 starting cases, 85 hook starts, 151 cargo starts, 21 projects, 2265 rows)` at that retirement (closed-list file sha256 `498fde5f39d99783a20ea844f64c9d2a5ea0ea2de90649b8667d5836fe886a08`). Task fix-the-second-round-of-hosted-reds then added one cargo-base row for `base/crates/ctx-loop/tests/store_call_stdio.rs` (the SIGPIPE child stdin regression test), leaving the check at `closed list: ok (1555 starting cases, 85 hook starts, 152 cargo starts, 21 projects, 2266 rows)` at that point (closed-list file sha256 `5adc8abcb56c3035edb62b3880c3c68b09b34fe3e7cbeea50b562293e5498688`). Hardening lane harden-sigpipe-scope then added two cargo-base rows (the restored broken-stdout policy test in `store_call_stdio.rs` and the unit data script broken-stdout test in `base/crates/ctx/tests/data_script_sigpipe.rs`), leaving the live check at `closed list: ok (1555 starting cases, 85 hook starts, 154 cargo starts, 21 projects, 2268 rows)` (closed-list file sha256 `440f79f4559459dea406c729cecfaa410bd93a4bdb90ec09f33e4605496dafb7`). Task read-no-environment-value-for-the-file-drivers-name-and-place then added two cargo-base rows (`base/crates/ctx/tests/driver_environment.rs`'s environment probe and `base/crates/storage/tests/name_place.rs`'s named name-and-place test) and retitled that file's environment case to `environment_name_and_place_are_ignored_by_the_entry`. The harden lane then retitled `tests/drivers/native-start.test.ts`'s closed-stdout case to the product's rc 2 refusal in the ledger without changing counts, leaving the live check at `closed list: ok (1555 starting cases, 85 hook starts, 156 cargo starts, 21 projects, 2270 rows)` (closed-list file sha256 `ff02760e41eb6e9ae5f3954e570dd2bc5bc8cfb2eb514ec9516ccea7dd69b195`). Task put-the-docs-nudge-test-in-the-closed-list then added one `docs-discipline` row for PR #39's new RS5c nudge test (an idle unit with an empty corpus prints nothing rc 0 without scanning, while an in-progress or named task refuses rc 1), leaving the live check at `closed list: ok (1556 starting cases, 85 hook starts, 156 cargo starts, 21 projects, 2271 rows)` (closed-list file sha256 `5678a1907fabe8c2fb65e5eabf7d31428801684670e493cdd1026ab6ab9656a9`). Task find-why-the-freezes-marker-was-left-after-a-stopped-take then added three `process` rows for its new SIGTERM boundary and staged-file guard cases in `tests/drivers/storage-freeze.test.ts` (the two boundary cases 0 to 80 microseconds after the marker pid and the marker folder appear, and the staged `store.put` guard), leaving the live check at `closed list: ok (1559 starting cases, 85 hook starts, 156 cargo starts, 21 projects, 2274 rows)` (closed-list file sha256 `2c1df04790ca25960550eca6ec000387087e56195f8a756341aed3712988749d`). The store-verbs-and-configuration family's ledger
has its dispositions reconciled and its holders planted, retired and retired from the closed list;
its 18 files are now 13 (five deleted whole, 12 of the 13 remaining files trimmed and `tests/store-module/concurrency.test.ts` untouched, keeping the 37 kept cases after the wait retirement and 36 after row 53's retirement) and its
closed-list rows are removed. The master's ten answers of 2026-12-17 are recorded
here as the ledger's governing rules: ledgers tracked under `tests/ledger` with the tracked
checker and its planted missing-row test; family order as declared; six kinds with mixed cases
split by assertion, separate door and disposition columns, and shared rows naming their owner
family; the few data-door cases chosen once here, the wire's own malformed-call refusals in
process wherever reachable, the few outside cases showing the started program alone; the
in-process door grounding on the real resolver entry and real driver through the product override
with no stand-in and the support not moved to the drawer's placed path; the 2026-12-16 task sort
re-derived at the cut (48 candidate files, 477 declarations, 109 inside-case declarations in 34
files at `de8ffb61` against 49 listed files, 432 vitest-listed cases, 109 inside at `e4cbed9b`;
one inside case removed and two added, main's merge removing the `input-refs` RETIRED block among
5 declarations removed and 21 added, and the 2-line scrape mismatch 2,519 physical lines against
2,517 records explained by 2 embedded-newline titles plus 8 helper/RegExp `.test()` false
positives); stored logs at `de8ffb61` for what they cover with the missing family file run
logged; walls read three times per side when quoted as a gain and a single run written as a
single run; project sums over distinct cases with one owner and the remainder named here; and
the unix stand-in condition above. Whether the ledgers stay after the phase as the ground of the
guard is the master unit's and the human's, asked at the phase's report and built by nothing
here.

## The fixtures

`tests/ledger/fixtures/` holds the checker's clean fixture: `report.json`, `task-verbs.tsv`, and
`demo.rs`. `tests/governance/check-ledger.test.ts` reads them green, plants a deleted row from
the clean ledger and reads it red, and proves the other refusal readings.
`tests/governance/ledger-baseline.test.ts` holds `tests/ledger/baseline.tsv` consistent with the
eight ledgers and the sum rows, exercises the raw-log-absent `--check` fallback consistency
check clean and red on planted family and file counts, plants a deleted file row, a wrong
remainder, and a short raw-log digest to read red, and pins the three chosen door-wide cases in
the ledger README.
