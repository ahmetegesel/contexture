# The testing standard

Status: proposed. This guide lands for the human's review and binds only on their word (task test-standard, acceptance criterion 5). Until then the existing rules in `tests/README.md` and the existing corpus rules remain the only enforcement, and a conflict resolves to them.

## Why this exists

The suite is the regression net for a product whose failures are quiet: an edited branch, a changed lock path, or a lost record rule can change what every unit sees without returning an error. The net is only worth its cost when four things are governed:

- what deserves a test, and what never does,
- what a test may cost in time,
- how a red is treated when it is not the product's fault,
- and how a test is built, isolated, and proved.

The human's distrust (2026-12-05) is the reason: the suite's efficiency and reliability are not governed. The pieces exist in `tests/README.md`, the corpus rules `rust/tests` and `rust/fix-with-test`, the overlay's test scope law, and the findings `TEST_SPLIT`, `LANE_GUARD_SCOPE` and `SEARCH_FANOUT_COST`. This standard folds them into one place, adds the budgets, the flake policy, the platform rule and the review checklist, and leaves the harness mechanics where they live: `tests/README.md`. The suite's first layer is the `harness-plugins` bun suite: `bun run test:harness-plugins` runs first in `bun run test` and `bun run test:prerelease`, `test:changed` selects it through the `harness-plugins` sentinel, and no hosted row runs it; it is not a vitest project.

The rules are proposed. Each names its enforcement and the moment it binds. The corpus copy is `workspace/testing`, one contract rule per id, and it is proposed with this guide.

## The rules

| id | rule | enforcement | binds at |
| --- | --- | --- | --- |
| `testing-r1` | Behavior contract: prove the behavior from outside, the answer, the refusal, or the bytes on disk, never the exit code alone. | review checklist; the change's project | task activation |
| `testing-r2` | Refusal and null check: a refusal pins its code and one line; "writes nothing" uses an instrument; every new instrument carries a null check that reads red. | review checklist; the change's project | task activation |
| `testing-r3` | Logic proven once where it lives, and the outside cases prove the doors: a test reaches the logic directly, once, and never again through each verb, each write path, or each driver; an outside case proves what only a door can show, that the door reaches its logic and what it prints, lands, and exits with; where two drivers are needed, prove the switch between them. The command line's own logic (argument checks, byte checks, relabelled refusals, confirmation lines, help forms) is proven by direct calls of the command line's functions in the engine crate on every platform, and its `command-line-own` rows retire to those direct tests with their plants; of the two doors, the command line keeps one outside case for each verb, the cheapest that crosses its wiring and shows its answer on the streams and its exit code; the private door `ctx _data record-write` keeps only a few cases for the door as a whole (the program starts, answers on its wire, exits right, a caller's full address lands unchecked, and no hook is told), and each verb's wiring there is held by an in-process test of the record crate on every platform, with the named fallback keeping one outside case there where the wiring cannot be reached in process. | review checklist; the ledger's checker; release report | task activation |
| `testing-r4` | What never: never test a restated constant, a mirrored branch, a third-party tool's behavior, a timing number as a verdict, a text marker whose only claim is existence, or the live drawer. | review checklist | task activation |
| `testing-r5` | Red before, green after: a fix lands with the case that would have caught it, both readings named in the report. | review report | review |
| `testing-r6` | Case budget: a case over 10 s names its reason; no unnamed case over 30 s; the 240 s test timeout is a hang guard, never a target. | timing reporter; review | activation and release |
| `testing-r7` | Project budget: a project stays under 120 s, a heavy project under 240 s; over its budget it names its slowest cases and the cause before the release. | timing reporter; release gate | release |
| `testing-r8` | Suite budget: the full suite stays under 600 s on this host; the release gate records the wall, each project's wall, and the ten slowest cases. | timing reporter; release gate | release |
| `testing-r9` | Flake defect: a flaky test is a defect, never absolved by a rerun; the first unexplained red on an unchanged tree is fixed or quarantined before the next merge. | review; release gate | first unexplained red |
| `testing-r10` | Flake quarantine: a quarantine is a named skip with owner, reason, and the task that removes it; it never deletes the case to get green. | review report | quarantine |
| `testing-r11` | Marked file: a POSIX-only file is wholly POSIX or its cross-platform cases live in an unmarked file; it names its reasons and imports neither `describe` nor `it` from vitest. | posix-only census; Windows leg | file creation |
| `testing-r12` | Skip and ceiling: every skip names its reason and its Windows counterpart; every probe sets `CTX_CEILING_DIRECTORIES` to its scratch and the scratch carries its configuration. | posix-only census; harness; review | task activation |
| `testing-r13` | Sandbox: stage, never borrow; each case copies a snapshot into its own sandbox under the run root, with no fixed name and no live drawer; concurrent by default. The stage and fresh helpers make hard links to the one built binary on other hosts (copies where a link cannot be made) and private clones on macOS, where the Vitest configuration sets `CTX_TEST_PLACE_MODE=copy` so the suite's default sandboxes hold the seven placed storage and data tools as plain private copies during concurrent runs, because AppleSystemPolicy intermittently denies an exec when the shared inode has its link count or timestamps changed; staging excludes the engine entry, snapshot copies preserve the links, and explicit link mode is pinned by placed-links. A test that removes, renames, replaces, or retimes a placed tool stages in copy mode with the seven as plain private copies, and the planting helpers refuse a hard link to the shared binary. The core posix driver is called in process by name and needs no placed driver; a script standing in for a driver stages at the extension tier under a name of its own, and the behavior test's reference is the core posix driver in process with its candidate staged there. The global setup sweeps dead runs before it makes the run root: only direct `vitest-*` folders are candidates, a folder whose `.owner` mark of process id and start time names a dead process or a live pid whose start read with `LC_ALL=C` and `TZ=UTC` on POSIX (UTC on Windows) differs from the mark is removed, a live marked folder with a matching start or an unreadable start stays, an unmarked `vitest-*` folder stays and is named once, and fixed folders and product scratch stay untouched. | harness helpers; review | task activation |
| `testing-r14` | No timing luck: wait for a condition, hold a lock with a plant, signal only after the waiter reads the pid, and kill the process group; no sleep decides a test. | harness helpers; review | task activation |
| `testing-r15` | Run alone: run a new case alone first, then its project, then typecheck; read `.reports/last.json` when the console is compacted. | review | task activation |
| `testing-r18` | Ceiling on program starts: the number of program starts (`product_calls`, every launch-log call line), storage calls and child starts (`child_starts`, the sum of each call line's `children`, a non-negative safe integer required on every call line) of a logged run is held under a tracked ceiling that only goes down, in 69 rows over three metrics; `storage` is the library's own standing counter (`CTX_TEST_STORAGE_LOG`) on every platform for a covered call, each call line also carrying `children` (the child starts the call made, `CTX_TEST_CHILD_LOG`), and `tests/support/counter-check.ts` proves the counter is non-blind and well formed while `tests/harness/storage-counter.test.ts` pins its exact lines on the in-process path (the step-one frozen before record keeps the POSIX shim parity); a count above it fails naming the breach and the new closed-list cases; lowering is one command over all three metrics, raising is a visible hand edit with a reason, a ceiling stale against a changed suite is based again with floor and headroom rows, and time is printed and gates nothing. | `tests/governance/ceiling.test.ts`; ceiling check on logged runs | logged run and release |

## What deserves a test

A test earns its place when it proves one of these:

- A user-visible behavior: the answer, the refusal with its stable code, the exit status beside its data, or the bytes a write lands. The assertion is the whole answer or the exact line, not an exit code alone.
- A promise a refusal makes: nothing written, no scratch left, the target untouched. "Writes nothing" is proved through an instrument such as `treeState`, `unitPicture`, `unitsPicture`, or a byte compare, never by the visible answer alone: the picture helper in `tests/support/picture.ts` compares a unit's stored files under both declared roots with path, kind or mode (the POSIX mode on non-Windows hosts and the entry type on Windows), and content hash and no product call where the storage is file-backed, keeps `unitChecksum` as the product fallback on other storage, and takes the picture before once per starting state through `pictureBefore` where every case starts from an untouched copy of the same seeded snapshot, while a case that modifies the pictured unit folders first keeps a local before. Its null checks live in `tests/harness/picture.test.ts`.
- Logic proven once where it lives: a test that reaches it directly proves it once, never again through each verb, each write path, or each driver. The command line's own logic is reached by direct calls of the command line's functions in the engine crate on every platform, reading its two texts and its exit code; one outside case stays for each verb at the command line for what only a started program shows. An outside case drives the built ctx as a child and proves what only a door can show, that the door reaches its logic and what it prints, lands, and exits with; where two drivers are needed, prove the switch between them.
- A regression: the exact input that failed, red on the old tree and green on the fix. The report names the plant and both readings.
- A failed read: a driver failure handed in at the first read ends every unit, lane, rhythm, store, and configuration job with exit code 2 and the storage's own line under its verb label, gives the turn back, leaves the process lists empty with no lock or stage, and a loop never asks again for a lack it already answered, carrying the failure when that answer failed and otherwise refusing the repeated lack by name; one outside case makes a unit's record unreadable and proves load, note add, and scope begin refuse rc 2 within the bound and leave no lock.
- A portability claim: the Windows counterpart runs, or the skip names its reason and its owner.
- A contract rule: the rule id rides the title of the case that asserts it, in the canonical form (`[the-engine-r7]`), so coverage is one grep away. Coverage is by rule id, never by line count.
- An instrument: every census, helper, plant, timing guard, and coverage reporter carries one null check that reads red when the thing it detects is absent. An instrument that would answer the same if the feature were absent is not evidence.

## What never deserves a test

- The logic twice: a piece of logic proven by a test that reaches it directly and again through each verb, each write path, or each driver. Prove it once where it lives; an outside case proves the door, and where two drivers are needed, prove the switch between them.
- The shell's insides: a test that reads the shell text, its seams, or an awk subset retires or is rewritten with the piece it reads. The frozen shell comparison is one-time scratch evidence, never a retained case.
- A restated constant or a mirrored branch: a case that compares a grammar with itself, or reimplements the parser in the test, proves the copy. The test ties an input to an observable answer.
- A third-party program: git, tar, curl, sqlite3, or an external tool's behavior. The host need is probed and skipped by name; the product's contract is what the test proves.
- A timing number as a verdict: no test passes or fails on how long something took. Deadline cases are hang guards and are proven by a plant, not by the clock.
- A text marker whose only claim is existence: a title, a comment, a heading, or a census table entry is not behavior. When the shipped text is the contract (a help line, a refusal line, a law line), it is asserted as bytes, and its null check is the plant that changes it.
- The live drawer: no case reads or writes the checkout's record. Every product call runs in a sandbox under the run root.
- A known defect pinned with `it.fails` and no repair task: an `it.fails` is a stopgap; the fix flips it into an ordinary case, and the flipped expectation is read against a green run first.

## The outside-case ledger and the two doors

The suite's outside cases are sorted by subject in one tracked TSV per verb family,
`tests/ledger/<family>.tsv`, with the schema and family order recorded in
`tests/ledger/README.md` and the mechanics in `tests/README.md`. Each row names the family, the
file, the case's full title as the vitest JSON report names it, the kind, the door, the
disposition, the owner family (`-` on every row under the one-owner convention: all eight
families are taken, no `shared` row remains, and each case belongs to exactly one family ledger
whose `family` column names its owner; the checker still validates the `shared` owner form in
its fixture), and for a case that goes the staying test of each layer it crosses and that
layer's plant. The six kinds are `logic`, `door`, `command-line-own`, `process`, `setup`, and
`shared`;
`shared` means logic shared by every family before its owner family is taken and `setup` a verb
used only to prepare another subject. A mixed case is split per assertion inside its one owner
ledger. Only `logic`, `door`, `command-line-own`, and `process` rows retire; a setup or shared
row stays untouched. A retired `command-line-own` row names a direct engine-crate test under
`base/crates/engine/tests/` and a plant; a retired `process` row names a Rust in-process test
under `base/crates/` and a plant; the command line's own logic (argument checks, byte
checks, relabelled refusals, confirmation lines, help forms) is proven by those direct calls on
every platform, one outside case staying for each verb at the command line.

The two doors are the command line and the private door `ctx _data record-write`. The command line keeps
one outside case for each verb, the cheapest that crosses that verb's own wiring and shows its
answer on the streams and its exit code. The private door keeps no outside case for each
verb, only a few for the door as a whole: that the program starts, answers on its wire, exits
right, and holds its two own rules, a caller's full address landing unchecked and no hook told.
Each verb's wiring at that door, the job built from the wire call and the answer put back on the
wire, is held by an in-process test of the record crate on every platform. A verb whose wiring
cannot be reached in process without a change of the product keeps its one outside case there
and names the fallback with its reason in the ledger.

Before a case goes, the retire rule names a staying test for each layer it crosses and plants a
break in a scratch copy of the sources: the outside case reads red on the plant first, then the
staying test reads red, then both read green once the source is restored. A retired
`command-line-own` row likewise names a direct engine-crate test under
`base/crates/engine/tests/` (a `rust:` staying test that calls the command line's function and
reads its two texts and its exit code) and at least one plant, a retired `process` row names at
least one `rust:` staying test under `base/crates/` (the in-process Rust proof of the signal,
lock, or stop path it leaves) and at least one plant, while setup and shared rows stay
non-retirable; one outside case stays for each verb at the command line. Under provisional Q1, the retiring full-wait rows of task hand-in-every-wait-and-keep-one-full-wait are reclassified from process to logic retired with their short-wait code tests and plants: a wait for a lock or a turn is proven once by tests of the code that hand in milliseconds (the product hands the one constant `ctx_storage::LOCK_WAIT`, 60 s, at every wait call; every refusal line keeps the literal `(60 s timeout)`; the governance census `tests/governance/lock-wait.test.ts` holds one constant and callers), and the one kept full-wait outside case is KR-b in `tests/unit-verbs/storage-faults-native.test.ts` (kept process: rc 2, empty stdout, exact `task.complete` line, 95% lower bound, holder lock folder and pid kept, task w-a still TODO). A retired data-program
door row also names the record crate's in-process wiring test, whose planted wrong-job break
reads red on the outside case first and then red on the in-process test; where that wiring test
only refuses before the job is built or is missing at the cut, the row carries a
`pending-positive:` entry in `plants` naming the positive round-trip wiring test still needed.
The task-verbs family is retired and green: its five missing wiring tests and its positive
`task.add` and `task.get` round trips have landed, so it carries no `pending-positive:` entry
and its family-stage pending findings are zero. The unit-writing family is retired and green:
its `session.objective` wiring test and positive `session.stamp`, `session.refs`, and
`session.create` round trips have landed, so it carries no `pending-positive:` entry and its
family-stage pending findings are zero. The entries-and-findings family is retired and green:
its seven missing positive record-crate wiring tests (`entry.get`, `entry.closure`,
`finding.get`, `finding.list`, `finding.update`, `finding.drop`, `finding.supersede`), the
dedicated `finding.add` round trip, and the cross-family `lane.record` round trip have landed,
its 13 command-line-own rows are retired to direct engine tests in
`base/crates/engine/tests/command_line.rs`, and its 5 reclassified logic rows (canonical layout
and the quote rule's task objective) are pinned by `base/crates/ctx-core/tests/canonical.rs`;
it carries no `pending-positive:` entry and its family-stage pending findings are zero, and
`tests/unit-record/entries.test.ts` and `tests/unit-record/findings.test.ts` are deleted. The
reading-verbs family is retired and green: its ledger stands at 240 rows over 238 distinct cases
in 27 files, 24 kept rows over 24 distinct cases (12 door, 11 process including the six
`around-verbs` hook rows reclassified process kept, and the `load` W6b fixture check as setup)
and 216 retired rows over 214 distinct cases; its six positive door wiring tests (`session.list`,
`session.active`, `session.board`, `session.refload`, `session.units`, `lane.get`), the dedicated
`session.refs_to` round trip, and stronger exact-answer `session.refs_to` and `search.query`
positives have landed in `base/crates/record/tests/wire.rs`, its retired rows cite core tests in
`base/crates/ctx-core/tests/` and direct engine tests in
`base/crates/engine/tests/command_line.rs`, and it carries no `pending-positive:` entry and its
family-stage pending findings are zero. Its retirement deleted ten whole test files
(`tests/unit-record/canonical-model.test.ts`, `tests/unit-record/listings.test.ts`,
`tests/unit-record/search.test.ts`, `tests/unit-record/unit-lifecycle.test.ts`,
`tests/unit-verbs/board-audit.test.ts`, `tests/unit-verbs/diagnose.test.ts`,
`tests/unit-verbs/folded-record.test.ts`, `tests/unit-verbs/list.test.ts`,
`tests/unit-verbs/search-identity.test.ts` with its golden, and `tests/unit-verbs/search-mode.test.ts`),
removed the `unit-verbs/search-identity.test.ts` heavy entry from `tests/sets.ts` and the unused
`searchFanout` skip reason from `tests/support/posix.ts`. The transfer-and-sweeps family is retired
and green: its ledger stands at 91 rows over 89 distinct cases in 10 files, 14 kept rows over 14
distinct cases (3 door, 8 process, 3 setup) and 77 retired rows over 76 distinct cases (46 logic,
3 door, 31 command-line-own, 8 process, 3 setup; row 30 reclassified logic retired under
provisional Q1 with the turns first-lock-return test and P-L09); the
positive `unit.transfer` door wiring test has landed in `base/crates/record/tests/wire.rs`, the
retired logic rows cite core tests in `base/crates/ctx-core/tests/` (`transfer.rs`, `sweep.rs`,
`store_check.rs`), storage tests in `base/crates/storage/tests/document_set.rs`, and the portable
`base/crates/ctx-loop/tests/land.rs` and `upkeep.rs`, and the retired command-line-own rows cite
direct engine tests in `base/crates/engine/tests/command_line.rs` and `views.rs`; it carries no
`pending-positive:` entry and its family-stage pending findings are zero. Its retirement deleted
`tests/unit-verbs/document-set.test.ts` and `tests/unit-verbs/list-nudge-native.test.ts` whole,
trimmed the mixed case to its process assertions, and left the closed list at `closed list: ok
(1810 starting cases, 93 hook starts, 127 cargo starts, 21 projects, 2751 rows)`. The
lanes-and-rhythms family is retired and green: its ledger stands at 126 rows over 126 distinct cases
in 6 files, 12 kept rows over 12 distinct cases (9 door, 3 process) and 114 retired rows over 114
distinct cases (50 logic, 3 door data-program, 61 command-line-own); the positive `lane.create` and
`lane.write_report` door wiring tests have landed in `base/crates/record/tests/wire.rs`, the retired
logic rows cite core tests in `base/crates/ctx-core/tests/` (`lanes.rs`, `lane_get.rs`, `rhythm.rs`,
`entries.rs`, `entry_reads.rs`, `board.rs`) and `base/crates/ctx-loop/tests/rhythm.rs`, and the
retired command-line-own rows cite direct engine tests in
`base/crates/engine/tests/command_line.rs`; it carries no `pending-positive:` entry and its
family-stage pending findings are zero. Its retirement deleted `tests/unit-record/lanes.test.ts`
whole, trimmed `tests/unit-verbs/lane.test.ts` and `tests/unit-verbs/rhythm-native.test.ts` while
preserving the reference-owned cases in `lane.test.ts`, kept `tests/unit-verbs/rhythm.test.ts` untouched,
removed 114 closed-list rows, and left the closed list at `closed list: ok (1743 starting
cases, 93 hook starts, 127 cargo starts, 21 projects, 2637 rows)`. The store-verbs-and-configuration
family is retired and green: its ledger stands at 210 rows over 208 distinct cases in 18 files,
36 kept rows over 36 distinct cases (12 command-line door, 6 private door, 15 command-line
process, 3 private process) and 174 retired rows over 173 distinct cases (143 logic, 31
command-line-own; rows 7 and 25 reclassified logic retired under provisional Q1, row 53
reclassified logic retired under provisional Q7 citing the file driver's own posix_conditions
lock-hold test and its LOCKDROP plant, and row 29 kept process with its live config.lock wait
part trimmed and noted, the trimmed wait part retired to the config_writer_wait tests and
P-E07); its retired logic rows cite core tests in `base/crates/ctx-core/tests/`
(`config.rs`, `config_write.rs`, `data.rs`, `store.rs`, `store_decl.rs`, `store_write.rs`,
`store_check.rs`, `store_text.rs`), storage condition tests in
`base/crates/storage/tests/posix_conditions.rs`, and renderer tests in
`base/crates/record/tests/renderer_store.rs`, its retired command-line-own rows and app-layer
pieces cite direct engine tests in `base/crates/engine/tests/command_line.rs`, and the private
`ctx _data` doorway rows (`door=private`: 6 kept door, 3 kept process) stay apart from the
`door=data-program` rows (zero rows here); it carries no `pending-positive:` entry and its
family-stage pending findings are zero. Its retirement deleted five whole test files
(`tests/engine/module-config.test.ts`, `tests/store-module/changes.test.ts`,
`tests/store-module/scratch-faults-native.test.ts`, `tests/store-module/config-native.test.ts`,
and `tests/store-module/declaration.test.ts`), trimmed 12 of the 13 remaining files, with `tests/store-module/concurrency.test.ts` untouched, preserving the 37 kept
cases and six hook rows, removed 172 closed-list rows, and left the closed list at
`closed list: ok (1647 starting cases, 90 hook starts, 127 cargo starts, 21 projects, 2465 rows)` at that retirement.
The reference-check-and-turns family is retired and green: its ledger stands at 193 rows over 193
distinct cases in 15 files, 52 kept rows over 52 distinct cases (1 door command-line line 107, 48
process, 3 setup lines 108, 165 and 182) and 141 retired rows over 141 distinct cases (92 logic,
47 command-line-own, 2 process; rows 2, 10, 39 and 43 reclassified logic retired under provisional
Q1 with their short-wait tests and plants). At the storage wave's step seven, rows 185 (K3, the
held read outside case) and 189 (the outside lock-pid case) retired to the Rust in-process proofs
`base/crates/storage/tests/front_driver_child.rs::signal_during_in_process_posix_write_cleans_lock_temp_and_stage`,
`base/crates/ctx-loop/tests/signal_hold.rs::signal_cleanup_holds_the_registry_through_the_exit_seam`,
and
`base/crates/storage/tests/stop_points.rs::lock_pid_file_carries_the_handed_pid_value_while_the_lock_stands`
with their plants and their closed-list rows removed; its retired logic rows cite core tests in `base/crates/ctx-core/tests/`
(`refs_check.rs`, `tasks.rs`, `lanes.rs`, `entries.rs`, `findings.rs`), portable loop tests in
`base/crates/ctx-loop/tests/` (`reference_route.rs`, `reference_walk.rs`, `turn.rs`, its unix
shell stand-ins replaced by compiled Rust programs that run on every platform), renderer tests
in `base/crates/record/src/refusal.rs`, and direct engine tests in
`base/crates/engine/tests/command_line.rs`; its 47 retired command-line-own rows cite direct
engine tests in `base/crates/engine/tests/command_line.rs` with their plants; the unit lock's
and library lock's 150 ms waits live in `base/crates/ctx-loop/src/turn.rs` tests; it carries no
`pending-positive:` entry and its family-stage pending findings are zero. Its retirement deleted
`tests/unit-verbs/verb-output-native.test.ts` whole and removed its `tests/sets.ts` heavy entry,
trimmed `tests/drivers/lock-wait.test.ts` to its 7 kept rows at that retirement (the namespace posix live-holder
60 s wait through `store.put`, the unit and namespace dead-holder and pid-less recoveries, and the
two lock families never sharing a folder), `tests/unit-verbs/input-bytes.test.ts` to rows 107 and 108,
`tests/unit-verbs/input-refs.test.ts` to rows 138 and 165,
`tests/unit-verbs/compressed-views.test.ts` to its reading-owned board legend case,
`tests/unit-record/module-data.test.ts` to its task-verbs-owned UD-3,
`tests/unit-verbs/lane.test.ts` to its 6 kept lanes and rhythm cases,
`tests/unit-verbs/record.test.ts` to C, E-13/R-f and N-a, `tests/unit-verbs/refs-to.test.ts` to
N-b, and left six files untouched; it removed 133 closed-list rows (131 case rows and 2 hook
rows) and left the closed list at `closed list: ok (1606 starting cases, 88 hook starts,
127 cargo starts, 21 projects, 2332 rows)` at that retirement. Task hand-in-every-wait-and-keep-one-full-wait then deleted `tests/drivers/storage-freeze-native.test.ts` whole, trimmed `tests/drivers/lock-wait.test.ts` to its 6 kept rows (removing the live-holder wait), trimmed `tests/drivers/store-contract-posix.test.ts`, `tests/drivers/storage-freeze.test.ts`, `tests/unit-record/transfer-native.test.ts`, `tests/engine/config-owner.test.ts`, `tests/engine/config-owner-native.test.ts` and `tests/engine/config.test.ts` (config.test retitled, only its live-lock wait part trimmed), strengthened KR-b in `tests/unit-verbs/storage-faults-native.test.ts` as the one kept full wait, updated the ledgers and sets, removed 7 closed-list rows, retitled the config.test row, and added the cargo-base waits.rs read-health row, leaving the closed list at `closed list: ok (1595 starting cases, 88 hook starts, 128 cargo starts, 21 projects, 2305 rows)`. Task decide-the-four-rules-above-the-driver then brought the driver tests to contract 5 and the four rules above the driver: it updated the planted cards and handshake tails to contract 5 and version 5.0.0, converted direct-driver health verdict and search cases to the resolver door or plain facts, deleted `tests/drivers/store-search.test.ts` whole (nine cases and its hook), retired 22 `store-contract` cases, retitled six and trimmed three, removed 34 closed-list rows, and added 13 `cargo-base` rows for `resolver_door.rs` and `contract5.rs`, leaving the closed list at that retirement, `closed list: ok (1578 starting cases, 87 hook starts, 141 cargo starts, 21 projects, 2284 rows)`. Task answer-the-place-of-data-at-the-private-door-alone then retired the eight fixture-driven docs cases (`extensions/docs-discipline/tests/store/gate-store.test.ts` deleted whole with its six cases and hook, S1 removed from `parity-smoke.test.ts` with the fixture corpus setup and the now setup-only hook row, and the fixture store-driver case removed from `root-move.test.ts` keeping its hook and six posix guard cases), removing ten closed-list rows and leaving the closed list at that retirement, `closed list: ok (1570 starting cases, 85 hook starts, 141 cargo starts, 21 projects, 2274 rows)`; its new Rust storage place, core root, loop mapping, record refusal, and engine door root and batch condition tests sit in existing or unattributed cargo targets and add no closed-list rows. Task run-the-file-driver-under-another-name-as-the-second-driver then retired the data-doorway condition-race case to the file driver's own Rust test `base/crates/storage/tests/posix_conditions.rs::a_conditional_put_holds_the_namespace_lock_while_its_stdin_is_held_open`, removed its closed-list row, and added five `cargo-base` rows (four `name_place.rs` tests and `resolver_door.rs`'s `move_list_answers_the_raw_driver_listing_for_the_move_engine`), leaving the closed list at that retirement, `closed list: ok (1569 starting cases, 85 hook starts, 146 cargo starts, 21 projects, 2278 rows)`. Task make-the-behavior-test-the-one-proof-of-a-driver then retired 20 `store-contract` cases (17 repeating behavior steps, the contract 5 card to `contract5.rs` C5-01, `store.promote` none to `store-fallback-native.test.ts`, and the plain health facts to `contract5.rs` C5-04), split row 9 keeping only its bad-scan refusal trimmed as a posix wire refusal, left 32 `store-contract` driver-nature cases, updated `driver-behavior.test.ts` from 25 to 27 cases (the blind candidate retitled to differ at `l01`, the two health-shape cases removed, and four null checks added: no-cond skip by name on 91 unconditional steps, false-cond differing at `d01`, writers loss and doubled key at `w02`), removed 20 `store-contract` rows and replaced three `driver-behavior` rows with five, leaving the closed list at `closed list: ok (1555 starting cases, 85 hook starts, 146 cargo starts, 21 projects, 2260 rows)` at that retirement. Task take-the-freezes-two-small-steps then added five `cargo-base` rows for its new `base/crates/storage/tests/waits.rs` and `resolver_door.rs` tests (the counting stand-in drain tests, the `storage.healths` driver facts test, and the two `storage.healths` resolver-door cases), leaving the closed list at `closed list: ok (1555 starting cases, 85 hook starts, 151 cargo starts, 21 projects, 2265 rows)` at that retirement (closed-list file sha256 `498fde5f39d99783a20ea844f64c9d2a5ea0ea2de90649b8667d5836fe886a08`). Task fix-the-second-round-of-hosted-reds then added one cargo-base row for `base/crates/ctx-loop/tests/store_call_stdio.rs` (the SIGPIPE child stdin regression test), leaving the closed list at `closed list: ok (1555 starting cases, 85 hook starts, 152 cargo starts, 21 projects, 2266 rows)` at that point (closed-list file sha256 `5adc8abcb56c3035edb62b3880c3c68b09b34fe3e7cbeea50b562293e5498688`). Hardening lane harden-sigpipe-scope then added two cargo-base rows (the restored broken-stdout policy test in `store_call_stdio.rs` and the unit data script broken-stdout test in `base/crates/ctx/tests/data_script_sigpipe.rs`), leaving the closed list at that retirement, `closed list: ok (1555 starting cases, 85 hook starts, 154 cargo starts, 21 projects, 2268 rows)` (closed-list file sha256 `440f79f4559459dea406c729cecfaa410bd93a4bdb90ec09f33e4605496dafb7`). Task read-no-environment-value-for-the-file-drivers-name-and-place then added two cargo-base rows (`base/crates/ctx/tests/driver_environment.rs`'s environment probe and `base/crates/storage/tests/name_place.rs`'s named name-and-place test) and retitled that file's environment case to `environment_name_and_place_are_ignored_by_the_entry`. The harden lane then retitled `tests/drivers/native-start.test.ts`'s closed-stdout case to the product's rc 2 refusal in the ledger without changing counts, leaving the closed list at that retirement, `closed list: ok (1555 starting cases, 85 hook starts, 156 cargo starts, 21 projects, 2270 rows)` (closed-list file sha256 `ff02760e41eb6e9ae5f3954e570dd2bc5bc8cfb2eb514ec9516ccea7dd69b195`). Task put-the-docs-nudge-test-in-the-closed-list then added one `docs-discipline` row for PR #39's new RS5c nudge test (an idle unit with an empty corpus prints nothing rc 0 without scanning, while an in-progress or named task refuses rc 1), leaving the closed list at that retirement, `closed list: ok (1556 starting cases, 85 hook starts, 156 cargo starts, 21 projects, 2271 rows)` (closed-list file sha256 `5678a1907fabe8c2fb65e5eabf7d31428801684670e493cdd1026ab6ab9656a9`). Task find-why-the-freezes-marker-was-left-after-a-stopped-take then added three `process` rows for its new SIGTERM boundary and staged-file guard cases in `tests/drivers/storage-freeze.test.ts` (the two boundary cases 0 to 80 microseconds after the marker pid and the marker folder appear, and the staged `store.put` guard), leaving the closed list at that retirement, `closed list: ok (1559 starting cases, 85 hook starts, 156 cargo starts, 21 projects, 2274 rows)` (closed-list file sha256 `2c1df04790ca25960550eca6ec000387087e56195f8a756341aed3712988749d`). `tests/ledger/baseline.tsv` stays frozen at cut
`de8ffb61` with its `--check` in the raw-logs-absent fallback consistency mode.
The task-verbs and unit-writing-verbs command-line-own retirement moved 22 rows to direct engine tests in `base/crates/engine/tests/command_line.rs` with their plants (task-verbs `E-3` row 48 retired; unit-writing `OB-b` nine rows, `OB-c` four rows, `OB-d`, `OB-e`, and `V-b` six rows), kept the twelve around-verbs hook rows with their reason (real hook child processes inherit the streams, so a blocked hook's write-standing and stream order cannot be observed through `Output::capture`), retitled the mixed `E-2`, `X-b`, and `X-k` rows (`E-2` to a raw `@task` block on stdin is retired and refuses rc 1, adding no task; `E-3` to task update rewrites the objective and task show reads it back, retiring its command-line-own row and keeping the door row; `X-b` to task add --refs exits 0 with empty stderr; `X-k` to a malformed slug refuses rc 1 and adds no task), and kept the `X-h` named-help dispatch row provisionally. The task-verbs ledger stands at 63 rows over 58 distinct cases in 15 files, 40 kept rows over 40 distinct kept cases and 23 retired rows over 22 distinct retired cases (command-line-own 14 rows: 10 kept and 4 retired); the unit-writing-verbs ledger stands at 55 rows over 55 distinct cases in 11 files, 17 kept rows over 17 distinct kept cases in 5 files and 38 retired rows over 38 distinct retired cases (command-line-own 28 rows: 6 kept hooks and 22 retired); both carry zero `pending-positive:` and fallback markers. The direct tests `task_update_no_field_refuses_with_the_fixed_line_and_help_names_it`, `objective_refuses_bad_arguments_with_todays_lines_and_writes_nothing`, `bootstrap_and_objective_refuse_bad_objective_text_share_the_line_and_create_no_unit`, `objective_help_flags_print_the_help_table`, `objective_treats_a_unit_named_help_as_a_unit`, and `writing_verbs_with_no_argument_answer_their_exit_code` hold the moved rows with the four raw helpers `stamp_raw`, `close_raw`, `reopen_raw`, and `refs_raw`; the unit-writing `V-b` direct test strengthens the outside case's rc-only assertion with exact usage lines, and the `OB-d` direct test pins exact table bytes where the outside case checks required table lines. Its retirement removed 21 closed-list rows and retitled four (the `E-3` row stays as door) and left the closed list at `closed list: ok (1602 starting cases, 88 hook starts, 127 cargo starts, 21 projects, 2311 rows)` at that retirement. `tests/ledger/baseline.tsv` stays frozen at cut `de8ffb61` (sha256 `c1d1af4a5f58cb5ef8b28048305d5907b23574e46d62d8fae6c55c3d88cc9ec9`); its `--check` runs the raw-logs-absent fallback consistency mode and the recorded ruling of 2026-12-19 holds that the raw logs are gone and the baseline is no longer regenerable from its inputs, a limit the final report names.
A row repeated in
all nine columns of a family ledger is a duplicate and the checker reads it red; two mixed
assertion rows of one case that share kind, door, and disposition stay distinct by their staying
tests and plants. The ledger is checked by
`tests/support/check-ledger.ts` against a named vitest JSON report: it exits 0 only when every
kept case is present and passed, every retired case is absent, every staying test is present and
passed or declared, and, under `--complete`, every case the report carries is named in the
ledger or in a sibling family ledger that owns it; a deleted
row reads red. The checker also enforces `checkLedgerOwnership` across the eight ledgers: a case
in two family ledgers or a surviving `shared` row reads red. A project's kinds sum to the run's
expanded case count, with any non-family
remainder named per project. The ledger files are tracked under `tests/ledger/` and their
fixtures under `tests/ledger/fixtures/`. The data-door door-wide cases are chosen once in
`tests/ledger/README.md` (three kept `door`/`data-program` rows in
`tests/ledger/task-verbs.tsv`, each carrying the no-hook-told statement in its `plants`; the rule
is held on every platform by the portable in-process
`base/crates/record/tests/door_policy.rs::a_door_run_tells_no_hook` and
`base/crates/record/tests/door_policy.rs::an_installed_scope_in_hand_hook_writes_no_marker_on_a_door_write`,
the unix-only `base/crates/ctx-loop/tests/run.rs::a_refused_landing_tells_no_hook` remaining the
refused-landing holder). The rows citing the seven unix-only loop tests carry the stand-in precondition
in their `plants`. The tracked baseline `tests/ledger/baseline.tsv` is generated by
`tests/support/ledger-baseline.ts` from the raw logs it names by path and sha256, records every
wall as a single run (a gain quotes three readings on each side), and carries the project sums
over distinct cases and their remainders, refusing a cross-family duplicate or a surviving shared
row; `tests/ledger/README.md` holds the one-owner convention, sums, remainders, multiplicity
limits, unix loop stand-in condition and row precondition, positive round-trip wiring gaps, and
pending family-stage findings.

### The whole-suite closed list

Every case of the suite that starts the built program is named in one tracked whole-suite list,
`tests/ledger/closed-list.tsv`, with its kind and its reason, and a case that starts the program
and is not named fails the governance project. The list covers the 17 vitest projects and the
four `cargo-*` project values (`cargo-base`, `cargo-ast-doc-graph`, `cargo-docs-discipline`,
`cargo-toolchain-filters`); its header is exact: `project`, `file`, `full_title`, `kind`,
`reason`, with backslash, tab, newline, and carriage return escaped as `\\`, `\t`, `\n`, and
`\r`, and rows sorted by `project`, `file`, `full_title`, ties broken by `kind`. The six kinds
are the retire-rule kinds imported from `tests/support/check-ledger.ts` (`logic`, `door`,
`command-line-own`, `process`, `setup`, `shared`); a new kind is refused and is a question for
the human. `reason` is a non-empty one-line sentence saying why the case needs a real run, and
for a process case (a wait, kill, signal, lock, or install) why it earns its keep; placeholders
are refused. Hook starts are rows keyed by file plus `hook:<name>`, and cargo starts are rows
under the `cargo-*` project values whose `full_title` is the `#[test]` function name. A built
program is any built or placed product executable staged from `base/` or an extension (the ctx
binary, the placed storage and data scripts, the extension CLI binaries, and a shipped payload
shell script started through the product); host tools such as git, awk, date, ps, sleep, cargo,
and bun start none. A row may be a wildcard (`*` in `full_title` matches any run of characters):
the two storage-freeze hook rows use wildcard titles; expanded exact titles are recommended, and
`--report=<json>` checks every expanded report title a starting row claims. The family ledgers
keep their nine-column schema and their checker `tests/support/check-ledger.ts`, which enforces
the family schema and its retirement rules, and
`tests/ledger/baseline.tsv` is frozen at cut `de8ffb61` (product sha256
`83d93455683c7cc2823ba611ea26668f91195c5b5961eaea1b9658096fc39a72`); family rows move as their
retirements land: a kept family row that starts the program appears in both files, and a retired
row leaves `closed-list.tsv` in the same commit that marks its family row retired. The family
checker's `--complete` stays family-scoped in use.

How a row is added: a new or changed case that starts the built program lands its row as a
visible tracked edit to `tests/ledger/closed-list.tsv` in the same commit as the change, never
auto-generated. Reconcile the two legs first: the case-attributed census runs under
`CTX_TEST_CASE_CENSUS=1` through `cd tests && bun support/case-census.ts` (one case at a time per
file, a separate compact census line from each launch, no change to the compare launch log when
the variable is off), and the static scanner over TypeScript and Rust runs as
`bun tests/support/closed-list.ts` on the live tree (the check runs under one second, the scan
alone about 300 ms). Every census starting case must be scanner-flagged or named as a scanner
exception, and every scanner hit must appear in the census or be explained (platform-only,
skipped, or a wrapper never reached); a mismatch stops the change until fixed or named. Then run
`bun tests/support/closed-list.ts` from the repository root: it exits 0 and prints
`closed list: ok (<N> starting cases, <H> hook starts, <C> cargo starts, <P> projects, <R> rows)`,
prints findings one per line on stderr with exit 1, and exits 2 on a usage or read failure;
`--report=<json>` also checks every expanded report title a starting declaration claims. The
live-tree check is `tests/governance/closed-list.test.ts` in the governance project, and it
derives its counts from the parsed ledger and the scanner so adding a row with its ledger entry
keeps it green. The schema and the instrument's blind spots are recorded in
`tests/ledger/README.md`: the census misses platform-only and skipped cases, direct child
processes outside the launch helper, and the cargo and bun suites, while the static scan can
miss dynamic dispatch, string-built shell commands, re-exports through an unexpected wrapper,
and table expansion counts; the Rust half scans only `.rs` files under a `/tests/` directory and
does not scan the in-crate `#[cfg(test)]` modules of `base/crates/*/src` (checked today with no
built-program start there). The live count is the check's count line, not the cut baseline
table.

## The budgets

The instrument is `tests/support/timing.ts`. It prints the run's wall, each project's wall and its window in the run, and the ten slowest tests, and it writes `.reports/timing.json` with every test's duration and every `beforeAll` hook.

### The baseline

Measured on 2026-12-09 by task `baseline-and-budgets` at HEAD `99b92da6` in the `unit/test-baseline` worktree, one run of `bun run test:prerelease` (cargo base, the three extension crates, then `VITEST_PRERELEASE=1 vitest run`). Load at start 4.10 / 5.83 / 7.98 (1 / 5 / 15 minutes); at end 12.20 / 18.30 / 14.91, because the `fast-heavy-split` lane's test run was live in the last minutes. No other full suite and no cargo test ran beside this one.

| source | projects | files | tests | wall |
| --- | --- | --- | --- | --- |
| The measured full run (2026-12-09, HEAD 99b92da6) | 17 | 304 | 3,587 passed, 2 failed | timing 450.3 s (vitest 480.2 s, command 524 s including cargo) |

The cargo half and the three extension crates read green. The two failures were the concurrent class: `packages/authoring.test.ts`'s `new --lang=sh` case (check rc 1, empty stderr; 1 of 1 passed alone in 1.0 s) and `packages/held-groups.test.ts`'s SIGPIPE case (expected 141, got 0; the file read 3 of 3 alone in 11.3 s). The run measures the wall; its two reds name a flake class, never a product verdict (r9).

Per-project walls (the timing reporter's project window in the run):

| project | wall | files | tests |
| --- | --- | --- | --- |
| unit-verbs | 188.4 s | 41 | 703 |
| engine | 181.1 s | 37 | 351 |
| drivers | 136.3 s | 37 | 591 |
| packages | 128.1 s | 47 | 490 |
| unit-record | 71.3 s | 16 | 132 |
| docs-discipline | 11.1 s | 21 | 285 |
| governance | 10.2 s | 33 | 480 |
| store-module | 10.0 s | 13 | 156 |
| harness | 6.7 s | 11 | 41 |
| base | 2.8 s | 6 | 68 |
| ast-doc-graph | 2.5 s | 15 | 125 |
| hooks | 2.4 s | 5 | 39 |
| driver-smoke | 1.8 s | 2 | 10 |
| toolchain-filters | 1.7 s | 2 | 20 |
| filters | 1.5 s | 3 | 20 |
| laws | 1.4 s | 13 | 71 |
| integration | 0.9 s | 2 | 7 |

The ten slowest cases (all over the 30 s ceiling; the cause is the class, named below):

| s | project | case |
| --- | --- | --- |
| 128.1 (2026-12-09 baseline; since fixed tests-only to a fast marker-file refusal, 5.9 s) | packages | `driver-lifecycle.test.ts`, a driver extension install: the freeze refusing unwinds the prepare through the cleanup hook |
| 113.0 | drivers | `batch-crash.test.ts`, a native batch SIGKILLed through its commit: puts over existing keys |
| 107.0 | engine | `config.test.ts`, the locked writer integration: install/uninstall waits cleanly on `config.lock` |
| 97.8 | drivers | `batch-crash.test.ts`, a native batch SIGKILLed through its commit: mixed |
| 95.3 | engine | `config-owner.test.ts`, the lock: a stale lock that cannot be removed refuses after the wait |
| 92.3 | drivers | `storage-freeze.test.ts`, the moving freeze on posix: the take refuses past the shared 600 polls |
| 90.9 | engine | `config-owner-native.test.ts`, the lock: a live holder refuses the writer after its 60 s wait |
| 90.0 | drivers | `lock-wait.test.ts`, the namespace lock wait (fixture): a live holder refuses the put after its 60 s wait |
| 89.4 | drivers | `storage-freeze-native.test.ts`, the drain: a live lock on a namespace only this workspace declares holds the take to the bound |
| 89.2 | drivers | `lock-wait.test.ts`, the namespace lock wait (posix): a live holder refuses the put after its 60 s wait |

The ten were the lock-wait, kill and move classes at the 2026-12-09 baseline: the engine configuration lock waits, the drivers storage freeze and lock waits (the product's 60 s bound is what these wait out), the two batch-crash kill cases in this run, and the packages driver-lifecycle cleanup. The 128.1 s freeze refusal was not a lock or cleanup bound of the freeze: the test made the shared locks folder read-only, move-freeze refused fast, and install unwind then waited on `config.lock` in that same folder (600 polls of 100 ms, nominal 60 s, measured about 132 s under the host's current sleep stretch); it is fixed tests-only by pre-planting a plain marker file instead of changing the folder mode, observed 5.9 s alone on this host. Task hand-in-every-wait-and-keep-one-full-wait has since retired the full-wait lock cases listed above (the config.test wait part trimmed, config-owner and config-owner-native lock waits, lock-wait live holder, storage-freeze past-600-polls row, storage-freeze-native deleted whole); the one full-wait case left is KR-b in `tests/unit-verbs/storage-faults-native.test.ts` in the release set (observed 62.94 s alone after strengthening). The four batch-crash cases read 78.9 to 113.0 s. The measured case distribution is 129 cases over 10 s (3.6 percent, so the 95th percentile is under 10 s), 28 over 30 s, 19 over 60 s and 1 over 120 s.

Historical reference: the 2026-11-27 artifact read 536 s for 4,035 tests; the 2026-12-05 shape read 3,965 tests and 6 skips; the release gate at `3184f47f` read 553.92 s at load 3.39 for 3,843 tests. The suite has since retired the moved and trimmed cases (3,843 to 3,589), so those rows are order-of-magnitude references, not the current baseline.

### The proposed budgets

These are signals, not gates (finding `SIZE_IS_A_SIGNAL`). A breach is a question with a reason, and the human's word sets the final numbers.

| scope | proposed budget | how it is read |
| --- | --- | --- |
| a case | 10 s at the 95th percentile, 30 s unnamed ceiling | the timing reporter's slowest list; a case over 10 s names its reason in its title or a comment beside it |
| a named slow case | 600 s | the product's own bound, not a test budget; the batch crash cases and their kill witnesses are the current class |
| a project | 120 s default, 240 s for the heavy projects (drivers, packages, unit-verbs, docs-discipline, with engine proposed to join from the 2026-12-09 baseline) | each project's wall in the summary and `timing.json` |
| the full suite | 600 s on this host | the release gate's wall, against the 536 s historical reference and the 2026-12-05 shape |

Against the 2026-12-09 baseline the suite holds 600 s (450.3 s timing, 524 s command) and the case distribution holds the 10 s 95th percentile (129 of 3,589 cases over 10 s, 3.6 percent). The 30 s unnamed ceiling and the project budgets carry the breaches this baseline names: 28 cases over 30 s, all in the lock-wait, batch-crash and move classes below, and engine at 181.1 s against the 120 s default. The proposed reading was to name engine as a fifth heavy project (240 s), since its wall at the baseline was the configuration lock waits at the product's 60 s bound, not a fast-project failure (those full waits are since retired or trimmed); unit-verbs 188.4 s, drivers 136.3 s and packages 128.1 s hold 240 s. The human's word sets the final numbers and the heavy list.

The current suite carries these named slow classes:

- the one kept full-wait outside case, KR-b (`tests/unit-verbs/storage-faults-native.test.ts`), waiting out the product's 60 s unit lock bound (release set; observed 62.94 s alone; owner: the unit-verbs project);
- the drivers storage freeze cases (`storage-freeze.test.ts`, still heavy for the drain's 20 product quiet rounds at 100 ms each, now one `storage.healths` call a round for all declared namespaces, one source-driver start in place of one per namespace, and its signal cases, the full-wait take row retired; observed 24.48 s once on 33 cases at that measurement; owner: the drivers project); the engine configuration lock cases that remain cover dead-lock takeover, signals and preservation, their 60 s waits retired or trimmed;
- the four batch crash cases, 78.9 to 113.0 s in the measured run under a 600 s product bound, over the case ceiling and named; the known concurrent-load timeouts are the class (owner: the drivers project; the witness orphan is task batch-crash-witness-orphan);
- the packages driver-lifecycle cases: the concurrent install, reinstall and recovery cases are skipped (off until the storage move's rework, the 33 driver-lifecycle cases among the suite's 46 skipped tests), never run and never timed now; before they were skipped the freeze refusal was fixed tests-only to a fast marker-file refusal (observed 5.9 s alone at 2.12x host sleep factor), the slow concurrent install, reinstall and recovery cases read about 13 to 49.5 s each (49.5 s slowest reinstall in the 2026-12-21 after reading at 2.16x; about 11 to 42 s in the reviewer's fresh reading), each paying the behavior test plus the freeze drain, the probe, flag and unreadable-configuration refusals read about 2 to 3 s and failed before the behavior test or freeze drain, and the wall was set by the reinstall case (owner: the packages project);
- the migrate format 0 shell-era case (`tests/engine/migrate.test.ts`, heavy entry with the plan cases): 20 format 0 cases plus 3 plan cases, about 162 s, under 29 real migrate runs each paying the freeze drain's 20 quiet rounds (nominal 1.9 s, measured about 4.4 s on this stretched host; now one `storage.healths` driver start per round for all declared namespaces) plus 28 shellEra fixture builds (about 22 s); the LF-block case's two full format 0 migrate calls pass a named local 300 s call bound and a 720 s case bound after the fifth hosted rerun's x64-2 Windows row hit the 180 s Windows child bound while the identical product and test body passed that runner at 118.2 s main and 11.0 s PR and crossed 180 s in the next round, the 31 MB driver spawn cost swinging with x64-2 host load (the half-block refusal stays on the default bound, refusing in the plan before any freeze); the quiet sleep is the architectural limit handed back to task rework-the-storage-move, and the cases stay on the closed list because no staying test proves the migrate door, with no new closed-list or ceiling rows (owner: the engine project);
- the load-sensitive installer take back and data doorway cases, whose lock waits took up to 105 s under a load of 128 in the earlier run (owners: the packages and engine projects).

A case that exceeds the budget either names its reason and stays in its project, or moves to the release project (`driver-smoke` is the existing example). The default inner loop stays fast; the release gate runs everything.

### The ceiling on program starts

Time is printed and gates nothing; the gate on cost is the count of program starts, held under a
tracked ceiling that only goes down. `tests/ledger/ceiling.tsv` is the ceiling file, beside the
closed list and the frozen baseline, with the exact tab-separated header `set`, `project`,
`metric`, `lowest`, `ceiling`, `reason` and the escaping and sort order `tests/ledger/README.md`
records. `everyday` is the fast set's 16 projects and `release` the heavy set's five projects
(`driver-smoke`, `drivers`, `engine`, `packages`, `unit-verbs`); `product_calls` counts every
launch-log call line (one program start), `storage_calls` sums a call's storage entries
(`storage`, the library's standing counter for a covered call on every platform), and
`child_starts` sums each call line's `children` (the child starts the call made), counted
whether or not the call carries storage; every call line must carry `children` as a
non-negative safe integer and a missing, negative or non-integer `children` fails the log as
malformed (exit 1), each metric for `(all)` and every project of its set, 69 rows. `lowest` is
the recorded floor; `ceiling` starts equal to it and only goes down by command; `reason` is `-`
when the two are equal and a non-placeholder sentence when a hand raise puts the ceiling above
the floor. The static validation refuses a ceiling below its lowest, a reason other than `-` on
a floor-locked row, and a raise without a sentence (`RAISE without reason: <set> <project>
<metric> <lowest> to <ceiling> (line <N>)`); the hand edit is a visible tracked change, and a
hand edit raising the floor too is indistinguishable from a first setting without history, a
named limit. At closing task five the table was based again on the merged tree of closing task
one at head 9b2de1ba from the fresh logged fast and heavy runs, and at the landing of round five
the ceiling was counted again on the merged tree at head d827f6b8 from the fresh logged fast and
heavy runs and every breaching row was hand-raised to its measured count with its sentence
reason (69 rows, 43 floor-locked and 26 headroom rows; the exact figures and the headroom row
list live in `tests/ledger/README.md`'s two-bases paragraph, which a governance test compares
to the table), with the earlier step-seven base at the change of what a storage call costs and
the rows the preceding waves' new cases had breached recorded there in one place.

The check is `bun tests/support/ceiling.ts --check --set=<everyday|release> --log=<dir>`
(`--ceiling-file`, `--closed-list` and `--previous-closed-list` narrow it for scratch fixtures). It
reads a logged run folder's `worker-*.jsonl` call lines, maps each call's file to its project
(`tests/<project>/...`, `extensions/<ext>/tests/...`, and
`tests/fixtures/worked-package/tests/...` to `packages`), counts `(all)` and each project, and
compares them to that set's rows. Clean exits 0 printing `ceiling: ok (<set>: <N> product calls,
<M> storage calls, <C> child starts, <F> files; within 69 row ceilings)`; a violation exits 1
with one `ABOVE ceiling: <set> <project> <metric> <count> > <ceiling>` line per breach and, for
the over-ceiling projects, names every case new on the closed list since the last commit
touching `ceiling.tsv` (`NEW closed-list case: <project> <file> :: <full_title>`, the closed list
read from git at that commit); without git or history it prints `CLOSED-LIST snapshot unavailable`
and lists every current closed-list row of those projects. Usage, unreadable files, a missing log
folder or a log with no call lines exit 2; a missing, negative or non-integer `children` on a
call line exits 1 naming `malformed JSONL (call line children must be a non-negative integer)`.
Lowering to a measured run is one command, `bun tests/support/ceiling.ts --lower
--set=<everyday|release> --log=<dir>`: it rewrites that set's rows atomically to
`lowest=ceiling=measured` with reason `-` for all three metrics, no-ops on an equal count, and
refuses an upward count naming the `RAISE needed` rows and writing nothing; raising is a visible
hand edit with its sentence reason, refused without one. The time of every run is printed and
gates nothing: `tests/support/run-set.ts` always prints `set: fast rc=<code> wall=<s> s` or `set:
heavy entries=<n> rc=<code> wall=<s> s` and writes `wall.txt` in `CTX_TEST_CALL_LOG` when set,
and the ceiling check prints `time: <s> s (printed, gates nothing)` when `wall.txt` is present,
never changing its exit on a missing, zero or huge value.

The gate wiring: the live file's validity and the kept plants (a case that adds product starts
reads red naming the project, metric and the new closed-list case, a control at the ceiling
reads green, a storage-only over-ceiling log reads red naming `storage_calls`, a child-only
over-ceiling log reads red naming `child_starts`, a missing, negative, fractional or string
`children` exits 1, a raise without a reason is refused, the same row with a sentence is green,
a ceiling below lowest is refused, and `--lower` rewrites all three metrics downward and refuses
upward; a README-figure test compares the ledger's two-bases paragraph to the live table) live
in `tests/governance/ceiling.test.ts`, so every task gate's governance run and the release gate
cover them (the governance project is 50 files and 1027 tests at this change). Every
later task's logged fast proof run adds `bun tests/support/ceiling.ts --check --set=everyday
--log=<dir>`; the release gate starts with the `harness-plugins` bun suite and its exact chain is `bun run test:harness-plugins && cargo fmt --all --check --manifest-path ../base/Cargo.toml && cargo test --locked --manifest-path ../base/Cargo.toml && bun run test:extensions && VITEST_PRERELEASE=1 bun support/run-set.ts fast --ceiling && VITEST_PRERELEASE=1 bun support/run-set.ts heavy --ceiling && bun support/rules.ts --report`,
where the format check runs once over the base crates, each `run-set.ts --ceiling` sets its log folder under `.contexture/tmp/release-gate/<fast|heavy>`,
cleans its log layout, runs the set, and runs the ceiling check for `everyday` (fast) or `release`
(heavy), a red stage keeping its own exit code over a green check, and the two logged sets run with
`VITEST_PRERELEASE=1` so the rule id coverage reporter collects each run's part under
`.reports/rules-runs/`: the fast runner clears the parts of an earlier gate before it starts, the
heavy runner adds its parts, and `bun support/rules.ts --report` merges them, writes
`.reports/rules.json`, and prints the rule id coverage report as the gate's last step. The two sets
together run every vitest case once, so no full vitest run follows them; on a worktree with no live
drawer the report prints `skipped` naming the need, as the old whole-suite run did. `tests/governance/ship-gate.test.ts` pins that chain and `tests/package.json` carries
it. Unlogged everyday runs (`test:fast`, `test:heavy`) run no check and pay no logging, since
logging is an overlay. `bun tests/support/counter-check.ts <log>` reads a logged run's worker
files and exits 0 with `counter: ok (<N> calls, <C> covered calls, <E> storage entries, <H>
child starts)` only when every call line carries a string array or null `storage` and a
non-negative integer `children`, and at least one call carries a nonempty `storage` array; a blind
counter (no nonempty storage array) exits 1, and usage, a missing or unreadable
log folder, no worker file, a malformed line, a missing field, or no call lines exit 2.
`tests/harness/storage-counter.test.ts` pins the exact library lines and the child count on the
in-process path as the counter's positive control, and the step-one frozen
`storage-wave/results/before.json` keeps the historical shim parity (the counter was shown to count
against the shim there, `check-before` exiting 0). The step-one census tools in `storage-wave/`
validate `raw/trial.json` as tracked (top-level `ties` objects with `id`, `file`, `symbol`,
`cases`, `observed`, plus `hidden_ties`, `withdrawn`, `added`, and `get`/`batch` legs with
`exit_code: 0`, `returned: false`, BEFORE present and AFTER absent markers, stdout/stderr, and
control) and take `storage-wave/results/raw/machine-case.json` as the machine-case raw role
(`storage-wave/results/machine-case.json` may stay as a copy). Limits: the launch log covers only
`tests/support/exec.ts`
launch calls, not direct child processes or cargo crates (the closed list covers static starts),
the storage channel rides
the library counter on every platform for covered calls and `children` counts child starts, an
uncovered call carries null storage, a log whose every call carries null storage prints a notice
that storage calls read zero with the ceiling still governing, and `tests/ledger/baseline.tsv` stays frozen from cut `de8ffb61` (sha256
`c1d1af4a5f58cb5ef8b28048305d5907b23574e46d62d8fae6c55c3d88cc9ec9`) with its raw-logs-absent
`--check` fallback and the recorded ruling of 2026-12-19 that it is no longer regenerable from its
inputs, a limit the final report names. The whole-suite closed list at this change stands at 2,491
rows (1,723 starting cases, 87 hook starts, 206 cargo starts, 21 projects), with 46 skipped tests in the packages project.

## The flake policy

A flaky test is a defect. It is not the product's proof, and a rerun is not an absolution.

- The first unexplained red on an unchanged tree is a finding. Reproduce it, name the class, and fix it or quarantine it before the next merge. A green rerun may confirm the class; it never closes the finding by itself.
- A quarantine is a named skip, never a deletion. Its title carries `[quarantine: <owner>, <reason>, <task>]`, the task is declared or already open, and the case still runs in the release gate or is named as excluded from it. A quarantine has an exit date or a release target, and it is removed when the fix lands.
- Never delete a flaky case, narrow its assertion, or raise its timeout to get a green run. A timeout raised without a named cause is a quarantine in disguise.
- The known class is load sensitivity, not product behavior: a wall clock bound measured under a loaded host, a lock wait that outlasts a test deadline, or an installer take back that a concurrent writer disturbs. The named cases are the batch crash timeouts under concurrent load, the installer take back and live note cases (the live note case launches its first install with the product's `CTX_PACKAGE_TEST_STOP=plan` hook, which holds until 120 s of wall clock after the plan is written and synced, whatever a sleep stretches to, under a 300 s launch bound and a 420 s case bound, and waits up to 120 s for the plan rather than polling a transient file against a 60 s deadline), the data doorway lock wait, the migrate format 0 LF-block case whose two full format 0 migrate calls carry a named 300 s call bound and 720 s case bound after the x64-2 Windows spawn-cost variance crossed the 180 s child bound (same product passed at 118.2 s and 11.0 s), `catalog-metadata-native` whose run helper carries a named 600 s call bound and whose suite carries a named 720 s case bound after the PR x64-2 host slowdown ran the whole file in 605.9 s with one case cut at the 240 s guard while main x64-2 ran the same file in 49.9 s, `store-faults`' TERM case, and the packages `driver-lifecycle` concurrent install, reinstall and recovery cases, skipped until driver extensions are reworked (off until the storage move's rework), never run and never timed now (their freeze refusal was a configuration-lock wait induced by a read-only locks folder, fixed tests-only to a fast marker-file refusal). The Windows split in `.github/workflows/test.yml` runs `packages` in group A on shard one and the rest of group B on shard two, both group steps bounded at 30 minutes against a 45-minute job: group B's 30 minutes rests on round 4 passing x64-2 group B in 967.18 s on main and 598.05 s on the PR against 1,080 s and round 5's migrate 681.3 s and data-lock-race 579.2 s pushing group B past 1,080 s unfinished; group A was raised from 10 to 30 minutes and `packages` moved there after the seventh rerun's PR x64-2 host slowdown (migrate 836.278 s, data-lock-race 607.147 s with one 242.759 s round, catalog-metadata-native 605.908 s with one case cut at the 240 s guard, group B still unfinished at 1,800 s), with measured job budgets normal shard one about 1,260 s, normal shard two about 850 s, slow PR shard two without `packages` about 1,939 s and worst shard one with group A at its 1,800 s cap about 2,587 s under the 45-minute job. The host's sleep stretch (a requested 100 ms sleep measures about 190 to 240 ms) inflates every poll-based wait, freeze drains and lock waits alike, and is a measurement condition, recorded as a sleepbench factor beside each wall reading. The hosted test workflow starts on a pull request alone: on Linux alone it runs `cargo clippy`, `cargo test`, builds ctx and runs every vitest project, and on Windows the four rows run the 14 projects with the lint, the locked release build, `cargo test`, the bare asset with its sums, and the PowerShell installer once per triple on shard two alone. No hosted row runs the format check, the `harness-plugins` bun suite, an archive assembly, or the machine smoke.
- The owners: the drivers project owns the batch crash cases and their witnesses; the packages project owns the installer cases; the engine and drivers projects own the data doorway and stop cases; the harness owns the sweep that stops a timed-out case's process tree. The test standard owns the class and its record, and the release report names every quarantine and every red that was not the product's.
- The one named flake in the record is `tests/packages/sources-git.test.ts` at its update refusal case, a SIGKILL (rc 137) in the full run, green alone and on the project rerun. If it returns, it belongs to the harness sweep and pid class, not to the case's assertion.

## The platform rule

The suite runs on macOS and Linux natively, and on Windows only the native core's projects. A skip is a statement about the host, never a silence about the case.

- A POSIX-only file is wholly POSIX: every case in it needs the facility, or the cross-platform cases live in an unmarked file. `tests/harness/exec.test.ts` beside `exec-tree.test.ts` is the model. The file declares `posixOnly('sh', 'modes', 'signals', 'exits')` from `tests/support/posix.ts`, names the reasons its source carries, and imports neither `describe` nor `it` from vitest. A mixed file keeps vitest's `describe` and `it` for its cross-platform cases and wraps only the POSIX cases in `caseSkip(...)` or the fixture-driver cases in `fixtureOnly(...)`, so each skipped title names its reason and the rest run on Windows. The governance `posix-only` census refuses a marked file with no call, a reason its source does not carry, or a vitest import, over a floor of 85 files, with its plants and a clean twin; a file mode asserted through the shared `isExec` helper is a marker, so the helper-mediated reach is covered.
- Every skip names its reason in the title on Windows. The helper appends the reasons to every declaration form, including `each`, `for`, `skipIf`, `runIf`, `concurrent` and `fails`. A skip without a reason is a finding.
- Every skip has its Windows counterpart, or the release report names the case and the reason it cannot run. The POSIX map's 564 movable declarations and 516 expected after the two blocks are the audit's target, not a count to reach by force; the hosted Windows row is the proof.
- The Windows selection is `bun run test:windows`, the native core's fourteen projects. The shipped shell extensions are out of scope on Windows (finding `WINDOWS_EXTENSIONS_OUT`); their projects stay off the leg.
- No Windows run is claimed from a macOS-only run. A case that moves is proven by the hosted row, and a case that fails there for an unnamed dependency returns to its marked file with the reason added.
- Every probe or manual test that runs the binary in a scratch folder sets `CTX_CEILING_DIRECTORIES` to its scratch before the first run, and the scratch carries its `.contexture/config` before the binary touches it. A scratch without its configuration is not a workspace. This is finding `PROBE_CEILING`, learned when a config-less scratch let the lookup climb to the live drawer.

## The harness rules

The mechanics live in `tests/README.md`; the rules are these.

- Stage, never borrow. `stage()` copies the shipped `base/` into a fresh sandbox minus the engine entry and the seven placed tools, which it makes private clones of on macOS and links to the one built binary as hard links on other hosts (copies where a link cannot be made), `seed()` builds a snapshot once per file in `beforeAll`, and `fresh()` gives each case its own copy, preserving the placed links to the built binary on other hosts. On macOS the Vitest configuration sets `CTX_TEST_PLACE_MODE=copy` so the suite's default stage and fresh run in copy mode with the seven as plain private copies, because AppleSystemPolicy intermittently denies an exec when the shared binary's inode has its link count or timestamps changed by concurrent hard-link work; explicit link mode (`stage(..., 'link')`, `fresh(snapshot, 'link')`) still builds the hard links and is pinned by the placed-links harness test. A test that removes, renames, replaces, or retimes a placed tool, or runs a product command that may rewrite the runtime, stages in copy mode (`stageCopy`, `seed` with mode copy, or `fresh(snapshot, 'copy')`), where the seven are plain private copies and a clone of that source stays copies; `replacePlaced`, `restorePlaced`, and `detachPlaced` refuse a hard link to the shared binary loudly, so no write or unlink touches a link into the shared binary. The core posix driver is called in process by name with no placed file opened or checked, and a script standing in for a driver stages at the extension tier under a name of its own, as the behavior test's candidate and the write-race barrier do. No product call runs inside a snapshot; every call runs in a fresh copy under the run root. Workers never write a shared extension build tree: global setup alone builds the docs dist and the graph target, a worker's `placeDist` is read-only, and an extension tree copy filters out `rust/target` and `rust/dist` (`support/extension-copy.ts`).
- Dead runs are cleared before a run starts. The global setup sweeps the checkout's `.contexture/tmp` before it makes the run root: it matches only direct `vitest-*` folders, reads each `.owner` mark of process id and start time (the start reading pins `LC_ALL=C` and `TZ=UTC` on POSIX and is UTC on Windows, compared as read), removes a folder whose marked process is dead or whose live pid's start differs (pid reuse), leaves a live marked folder whole and leaves a folder whose start cannot be read, and leaves an unmarked `vitest-*` folder whole and names it in one line once per run. Fixed folders (`release-gate`, `closed-list-instrument`, `build-census-tools`) and product scratch stay untouched, and no sandbox is removed as its test file ends.
- No fixed names. A sandbox is a fresh folder under the run root, and every lock, store, scratch and cache stays inside it. Two runs may share the host; a fixed path is a finding.
- Concurrency is the default. A file's cases run concurrently unless they must keep their order (`{ concurrent: false }`), and a case that shares a sandbox only reads it. A skip by condition is `describe.skipIf(cond)(name, { concurrent: true }, fn)`.
- Wait, never sleep. A deadline is a `waitFor` poll; a lock holder is planted with `holdLock`; a wait of the code is proven by tests that hand a short wait in from the caller (the product hands the one constant `ctx_storage::LOCK_WAIT`, 60 s, and the native lock waits the bound handed to it), `sleepShim` shortens only a shell waiter's lock wait, and the one outside full-wait case kept is KR-b in `tests/unit-verbs/storage-faults-native.test.ts`; a signal reaches a waiter only after `catShim` shows it read the planted pid file; a docs writer is held at its conditioned batch; a sweep is held between two batches, never at its first move.
- Kill the group. Every child a test launches is tracked, in its own process group or Windows job, and a hung call's whole tree is stopped at its timeout. `setup.ts` sweeps after each file, and a case that kills a writer kills its group. An orphan witness is a harness defect (task batch-crash-witness-orphan).
- Run it alone first. A new case is run with `bun run test:<project> <file> -t "<name>"`, then its project, then `bun run typecheck`. Through `ctx run` the console is compacted, so read `.reports/last.json` for the result and the failure message. A changed test guide or harness file runs the projects its change reaches, and the full suite only at the release gate, per the overlay's test scope law.
- The environment is explicit. `exec.ts` passes `LC_ALL=C`, a sandbox `TMPDIR` with `TEMP` and `TMP`, a sandbox `CTX_CACHE`, and a sandbox ceiling, and nothing else inherited. A case that needs another variable adds it to its call, never to the process environment.

## The evidence rule

- Red before, green after. A fix lands with the case that would have caught it; the report names the plant, the old reading, and the new reading. A fix without a new or changed case is returned.
- Every claim carries its command and its observed result. "Passed" without the command is not evidence, and a subagent's "passed" is never the gate: the reviewer re-runs the load-bearing command.
- Every instrument carries its null check. A census, a helper, a plant, a timing guard, and a coverage reporter are proved by a plant that reads red. A green case cannot be an instrument that sees nothing.
- A test title carries the rule ids it proves, in the canonical form. Rule id coverage is the reporter's count at the release gate; a contract rule with neither a passing case nor a reason line in `tests/support/rule-reasons.txt` is a release finding.

## The review checklist

A reviewer of a test change answers these questions, in this order. Each cites the rule it invokes.

1. What behavior does this prove, and would it fail if the behavior were absent? (`testing-r1`)
2. Is the assertion the data, not the exit code alone? Does a refusal pin its code and one line, and does "writes nothing" use an instrument? (`testing-r1`, `testing-r2`)
3. Is the logic proven once, where it lives, and does each outside case prove a door, with the switch between two drivers proved as the switch? Does the command line keep one outside case for each verb and the private door only its few door-wide cases, each verb's wiring held by an in-process record-crate test with the named fallback? Does the ledger row carry its kind, door, disposition, staying tests, and plants, and does its plant read the outside case red first and then the staying test red? Does a shell-inside test retire with its piece? (`testing-r3`)
4. Is the assertion the behavior, not a restated constant, a mirrored branch, a timing number, a text marker, or the live drawer? (`testing-r4`)
5. Does every new instrument carry a null check that reads red? (`testing-r2`)
6. Is the case under its budget, and if over, does it name its reason and its owner? (`testing-r6`)
7. Does the project and the suite hold their budgets, or is the cause named with the slowest cases? (`testing-r7`, `testing-r8`)
8. Is a flake fixed or quarantined with an owner, a reason, and a task, never rerun to green? (`testing-r9`, `testing-r10`)
9. Is the file wholly POSIX or split, does every skip name its reason, and does the Windows counterpart exist or the exclusion named? (`testing-r11`, `testing-r12`)
10. Does every probe set the ceiling and a complete scratch? (`testing-r12`)
11. Does the case stage its own sandbox, use no fixed name, wait rather than sleep, and kill its process group? (`testing-r13`, `testing-r14`)
12. Was it run alone, then in its project, then typecheck? (`testing-r15`)
13. For a fix, was the case red before and green after, with both readings in the report? (`testing-r5`)

## The test guide link

The harness mechanics, the helpers, the projects, the commands, the roots, the timing reporter, the outside-case ledger, and the maintenance recipes live in `tests/README.md`, sections "The vitest harness", "Writing a test", "The outside-case ledger", and "How to maintain". This guide is the standard those sections serve. A reader who writes a test reads both: this page for what and why, the test guide for how.

## The standard's own enforcement

- The review checklist is the point-of-write enforcement. The lane recipe or task that writes a test carries this guide as a REF and the checklist as the review's first pass.
- The outside-case ledger checker (`tests/support/check-ledger.ts`) is the ledger instrument: it reads a named vitest JSON report and a family's ledger, exits 0 only on present-and-passed kept cases, absent retired cases, and present staying tests, refuses the retirement of setup and shared rows and of a command-line-own row without a `rust:` staying test under `base/crates/engine/tests/` and a plant or a process row without a `rust:` staying test under `base/crates/` and a plant, and reads red on a deleted row under `--complete`; `tests/governance/check-ledger.test.ts` holds its clean fixture green, a seeded command-line-own retirement green, a seeded process retirement green, the planted missing row red, and the command-line-own and process refusal readings red.
- The ceiling on program starts (`tests/ledger/ceiling.tsv`, `tests/support/ceiling.ts`, `tests/governance/ceiling.test.ts`) is the start-count instrument: its static validation holds the 69-row table's schema over three metrics (`product_calls`, `storage_calls`, `child_starts`), bounds and raise-with-reason rule; the check counts a logged run's launch-log call lines, storage entries and child starts (requiring a non-negative safe integer `children` on every call line) and fails above the ceiling naming the breach and the new closed-list cases; `--lower` lowers one set in one command over all three metrics and refuses an upward count; a ceiling stale against a changed suite is based again with floor and headroom rows (headroom only where a row is observed varying or known timing-sensitive, with its sentence reason), the ledger's two-bases paragraph recording the rebase and the figures, which a governance test holds equal to the table; the kept plants, README-figure test and the CLI exit codes and null checks sit in the governance project, and the logged check runs on every later task's logged fast proof run and on the release gate's logged fast and heavy stages (`run-set.ts --ceiling`); the time is printed and never gated.
- The timing reporter is the budget instrument. The release report records its numbers and names every breach and every named slow case.
- The `posix-only` census is the platform instrument, with five plants and a floor.
- The driver-nature source census (`tests/governance/driver-nature.test.ts`) holds the file driver's one source, the ten posix files above a ten-file floor, to its nature: no rule symbol, driver search arm, health verdict sentence or JSON, or declaration and search refusal text appears except the named Q3 leftovers/sweep classifier and plain-fact health present sites matched by exact path, symbol, and occurrence; the real tree reads zero, forbidden plants read red, the allowed exceptions stay green, and an absent walk fails its floor; the suite's thin second driver calls the product file driver directly with no driver source of its own.
- The posix-name source census (`tests/governance/posix-name.test.ts`) holds the core, the engine data door, the loop, the record data door, and the docs and docs-core sources to the private doorway's rule that no answer is decided by the driver name: no string literal `posix` in its plain, byte, raw, or byte raw form and no store-config-get-driver query argv appears in code with comments stripped and strings kept, except the six exact allowed core configuration assembly and diagnose lines matched by exact relative path, trimmed line text, and occurrence, with the flagged count equal to the list; the real tree reads exactly those six, forbidden plants in every scanned area and a planted query argv read red, allowed and clean or decoy lines stay green, a dead row reads red, a missing or empty root fails its file floor, and installer, move, driver resolver, card, and tests are outside by the named boundary.
- The driver-environment source census (`tests/governance/driver-environment.test.ts`) holds every Rust source under `base/crates/*/src`, code and comments alike, to the product file driver reading no environment value for its name or place: no occurrence of `CTX_DRIVER_NAME` or `CTX_DRIVER_PLACE` anywhere, with each crate's src above its own file-count floor and a 209-file total floor; the real tree reads zero, planted `env_bytes` and `std::env::var_os` reads and a planted comment naming either value each read red above the floor, and a missing or empty root reads short.
- The stop-hold source census (`tests/governance/stop-hold.test.ts`) holds the product crates' sources outside their unit test modules to both internal test stops ending on the wall clock at one constant: one `TEST_STOP_HOLD` definition at the storage crate root as `pub const TEST_STOP_HOLD: Duration = Duration::from_secs(120);`, and four shell edges (`posix/mod.rs`, `resolver/mod.rs`, `engine/src/inputs.rs`, and `record/src/lib.rs`) each reading `CTX_BATCH_TEST_STOP` and parsing `action:<n>` through `Stop::from_edge` into the call's stop value, with the engine package `test_stop` calling `hold_by_clock` with `TEST_STOP_HOLD` inside its matched env branch and `Stop::hit` holding by the handed `hold` inside its `HoldAction` arm at the matched `BatchAction` point after the action's last step and never naming the selector, no count loop over 12_000 and no 10 ms sleep site but the one named bounded child-wait poll in `children.rs` matched by exact path, line text, and occurrence with the flagged count equal to the list, and no second 120 s or 121 s literal or second hold constant; only the two existing stop selectors `CTX_PACKAGE_TEST_STOP` and `CTX_BATCH_TEST_STOP` are allowed literals naming a stop or hold in an env, flag or configuration context, the package selector once in the engine package file and the batch selector once in each of its four shell edges, `posix/mod.rs`, `resolver/mod.rs`, `engine/src/inputs.rs`, and `record/src/lib.rs`, with the flagged count equal to the list so a dead row reads red; the real tree reads one definition, four wired edges, one allowed sleep and five selector hits, every plant (a count loop restored in either stop site, a second 121 s literal or hold constant, a hold call with a literal duration or moved outside its branch, a 10 ms sleep loop planted elsewhere, a hold switch in env, flag or config, a renamed selector, a missing or empty root) reads red and its byte-equal restore reads green, and comments or strings naming the loop, constant or switch stay green.
- The rule id coverage reporter is the contract coverage instrument, at the release gate only. It never fails the run by itself; an uncovered id without a reason is a release finding, read with the report.
- The full suite at the release gate is the final proof. A red gate stops the ship; a flake is handled by this policy, never by a rerun alone.
- The budgets and the rules are proposed until the human's review. The corpus copy in `workspace/testing` carries the same status, and the review checklist is the first thing the human walks.

## Open at the review

- The human's word on the budgets, the flake quarantine owner, and the point-of-write delivery (the lane recipe or nudge hook that carries this guide into a test-writing task).
- The measured baseline is the 2026-12-09 run in the table above (HEAD `99b92da6`, 450.3 s timing at load 4.10 at start); the fast and heavy walls wait on the `fast-heavy-split` manifest, and the human's word on the budgets and the heavy list is the remaining gate.
- The `posix-suite-audit` phase 0 application: this standard is written before the splits, so the audit applies it at its phase C final HEAD.
- The quarantine of the known load-sensitive class, if the release gate meets it again, with its owner and its exit task.
- The speed task that consumes the budgets, which owns the case that exceeds them and the reason it carries.
