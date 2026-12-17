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
8. `tests/ledger/reference-check-and-turns.tsv`: the reference check and the turns, last after its unix loop stand-ins are replaced; a family leaning on a loop test first has its stand-in replaced so the test runs on every platform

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
- `disposition`: `kept` or `retired`. Only `logic` and `door` rows retire; a case of the command line's own, of a process, of setup, or shared is kept untouched.
- `owner_family`: on a non-shared row, `-`. On a `shared` row, the family that owns its logic, one of the eight family slugs: `task-verbs`, `unit-writing-verbs`, `entries-and-findings`, `reading-verbs`, `transfer-and-sweeps`, `lanes-and-rhythms`, `store-verbs-and-configuration`, `reference-check-and-turns`. A shared row is sorted into that family's ledger, as logic, a door's proof, or the command line's own, when that family is taken; until then it is untouched.
- `staying_tests`: for a retired row, the staying test of each layer the row crosses, separated by `||`: `vitest:<file>::<full_title>` (a test present and passed in the report) or `rust:<path>::<fn name>` (a test declared in that source file). A retired `data-program` door row names at least one `rust:` entry, the record crate's in-process door wiring test. A kept row writes `-`.
- `plants`: for a retired row, its plants separated by `||` (the plant's diff or scratch kept by the retiring lane). A kept row writes `-`.

Every field escapes backslash, tab, newline, and carriage return as `\\`, `\t`, `\n`, and `\r`.
Rows sort by `file`, then `full_title`, ties broken by `kind`, `door`, and `disposition`.
A mixed case whose rows include a kept row must be present and passed in the report; only a case
whose rows are all retired must be absent.

## The two doors

The command line keeps one outside case for each verb, the cheapest that crosses that verb's own
wiring and shows its answer on the streams and its exit code. The data program's door keeps no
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
passed (vitest entries) or declared (rust entries). With `--complete`, every test the report
carries must be named by a ledger row, so a row deleted from a clean ledger reads red. Exit 1
names each finding on stderr; exit 2 is a usage, read, or parse failure.

## The data-door door-wide cases chosen once

The master's word of 2026-12-17 on the data program's door keeps a few outside cases for the
door as a whole, chosen once in the ledger task and standing for every family; no family adds its
own. The chosen list is the three rows with `kind=door`, `door=data-program`,
`disposition=kept` in `tests/ledger/task-verbs.tsv`:

1. `tests/unit-record/wire-refusals.test.ts` :: `the record data wire keeps the shell's extra-argument refusal at the process boundary task.get refuses an argument it does not take through the placed program` proves the placed program starts, carries argv to the wire, refuses the malformed call at the process boundary with one stderr line and exit code 1 and nothing on stdout. The wire's own malformed-call refusals are proven in process in `base/crates/record/tests/wire.rs` wherever the call can be made in process; this outside case shows the started program alone.
2. `tests/unit-record/refusals.test.ts` :: `the refusals through the unit data script TC75 [the-record-r9, the-engine-r21]: refusals print one fixed stderr line and nothing on stdout` proves the started program answers refusals on its streams and exits right across functions (`task.get`, `session.create`, `entry.record`).
3. `tests/unit-record/module-data.test.ts` :: `the unit module's own data cases UD-3 [the-record-r18]: the data level takes every full address shape as written; the target check is the verbs', through each owner's get, before the call` proves the door's first own rule: a caller's full address lands unchecked at the data level, the target check belonging to the verbs through each owner's get before the call.

The second own rule, that no hook is told at the data program's door, has no outside case today:
no case in the eight families installs a hook module around a data program write, and this is a
pending gap named here. The policy is code in `base/crates/ctx-loop/src/run.rs` (`Policy::door`,
`Telling::None`), and its only in-process holder is
`base/crates/ctx-loop/tests/run.rs::a_refused_landing_tells_no_hook`, which is unix-only at the
cut and proves a refused landing tells no hook. A portable in-process test of the door policy and
an outside no-hook-told door-wide case remain pending for a family task or the master unit. No
fallback is claimed or expected for any verb: all record door functions are public and reachable
in process without a product change, so no verb keeps a per-verb outside case at the data
program's door by fallback. The only kept `door`/`data-program` rows are the three above; the
three retired `door`/`data-program` rows in `lanes-and-rhythms.tsv` are the lane verbs' per-verb
door cases retired under the data-door rule. The in-process door tests reach storage through the
real built `ctx` binary as resolver via `CTX_STORE_RESOLVER` plus the real posix driver, not a
stand-in and not the drawer's placed resolver path, and they still start storage programs; that
grounding stands as the master's answer records, with the test support not moved.

## The ledger baseline

`tests/ledger/baseline.tsv` is the tracked baseline beside the ledgers, at cut `de8ffb61`
(product sha256 `83d93455683c7cc2823ba611ea26668f91195c5b5961eaea1b9658096fc39a72`), generated by
`tests/support/ledger-baseline.ts` from the raw logs it names. Commands:

```
bun tests/support/ledger-baseline.ts            print the generated baseline
bun tests/support/ledger-baseline.ts --write    write tests/ledger/baseline.tsv
bun tests/support/ledger-baseline.ts --check    verify the tracked file byte for byte
```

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

The project sum is taken over distinct `file :: full_title` cases, not over ledger rows: a case
listed in two families' ledgers or split by assertion counts once, with one family named as its
owner. A shared row names the family that owns its logic in `owner_family`; the owner family's
ledger carries the classified row (as logic, a door's proof, or the command line's own) when that
family is taken, and earlier shared rows stay as history. There are 100 shared rows left in five
ledgers (task-verbs 29, unit-writing-verbs 2, entries-and-findings 51, reading-verbs 5,
lanes-and-rhythms 13) with owners reference-check-and-turns 85, entries-and-findings 8,
unit-writing-verbs 5, and reading-verbs 2. The eight ledgers carry 1,239 rows over 1,060 distinct
cases; 152 cases appear in more than one family ledger and count once.

| project | expanded run results | distinct `file :: full_title` keys | ledger distinct cases | remainder (distinct unnamed) |
| --- | --- | --- | --- | --- |
| unit-record | 140 | 140 | 137 | 3 |
| unit-verbs | 724 | 720 | 624 | 96 |
| store-module | 156 | 156 | 156 | 0 |
| engine | 363 | 363 | 64 | 299 |
| hooks | 46 | 46 | 22 | 24 |
| five projects | 1,429 | 1,425 | 1,003 | 422 |
| other projects (base 5, driver-smoke 8, drivers 43, integration 1) | n/a | 57 | 57 | 0 |

The remainder named per project: unit-record 3, `tests/unit-record/concurrency.test.ts` TC22,
`tests/unit-record/fresh-store.test.ts` TC25 unknown function, and
`tests/unit-record/data-payload-native.test.ts` UD-12 payload bytes; unit-verbs 96 distinct
unnamed cases (720 distinct keys minus 624 ledger distinct; 724 expanded results with the 4
duplicate-title results named below); store-module 0; engine 299 (363 minus 64, non-family engine
files); hooks 24 (46 minus 22); five projects 422 (3 + 96 + 0 + 299 + 24, 1,425 distinct keys
minus 1,003 ledger distinct, 1,429 expanded results); other projects 57, all owned by ledgers
(base 5, driver-smoke 8, drivers 43, integration 1). The 57 other-project cases plus the 1,003
five-project cases are the 1,060 distinct cases of the eight ledgers.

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
| `address.rs` | `#!/bin/sh` ctx stand-in plus a second sh script, `PermissionsExt` | cross-platform executable helper with `EXE_SUFFIX` or placed names, no `PermissionsExt` |
| `file_write.rs` | none (no sh script, no `PermissionsExt`) | remove `#![cfg(unix)]` after Windows lock folder and pid semantics verification |
| `hooks.rs` | `#!/bin/sh` ctx script logging args and stdin, `PermissionsExt` | cross-platform executable helper with the same three behaviors and `.exe` suffix |
| `land.rs` | `#!/bin/sh` resolver scripts (`DOOR_RESOLVER`, `RESOLVER`, `SECOND_REFUSED`), `PermissionsExt` | cross-platform executable resolver at the placed name writing the same files and refusal lines, no shell or grep |
| `run.rs` | two `#!/bin/sh` scripts (resolver recording calls; ctx logging `_owner` and `_hooks`), `PermissionsExt` | cross-platform executable helper per platform, preferably one Rust helper with argv0 mode, same stdout and exit lines |
| `turn.rs` | none (no sh script, no `PermissionsExt`) | remove `#![cfg(unix)]` after Windows lock folder and pid semantics verification |
| `upkeep.rs` | `#!/bin/sh` resolver script answering leftovers, sweep, and health JSON, `PermissionsExt` | cross-platform executable resolver helper returning the same bytes and exit 2 line |

The stand-in form is the family lane's choice recorded with its reason, under one condition:
what a release build makes does not change (the product's sha256 stays equal and no new program
appears among what a release build or an archive holds); a form that cannot meet it comes back as
a question. `file_write.rs` and `turn.rs` need only `#![cfg(unix)]` removed after Windows
verification; the other five need a cross-platform executable helper, preferably a test-only
helper binary or self-mode test executable, with any `Cargo.toml` change recorded as a judgment
call. Each replacement is a precondition for a family leaning on that test. What cannot run on
Windows here is shown by the hosted run of the family's own landing before its merge; a loop test
built for every platform counts there and not before, and no outside case is kept only to cover a
platform meanwhile.

Pending in-process record-crate wiring tests at the cut (all door functions public and reachable
in process, so no fallback is claimed): `task.update`, `task.start`, `task.complete`,
`task.reopen`, `task.drop`, `session.objective`, `session.list`, `session.active`,
`entry.closure`, `finding.update`, `finding.drop`, `lane.create`, `lane.get`, `lane.record`,
`lane.write_report`, and `unit.transfer`. Positive job-built-and-answer round trips are also a
named gap for the existing refusal-only invocations `task.add`, `session.stamp`, `session.refs`,
`session.board`, `session.refload`, `session.units`, `entry.get`, `finding.get`, `finding.list`,
`finding.supersede`, and `lane.get`. The checker over the family-scoped cut reports reads exit 1
only with these expected family-stage findings (retired cases still present and absent staying
rust wiring tests), every kept case present and passed, every existing staying test present or
declared, and every scoped report case named:

| family | retired cases still present | absent staying rust lines | total findings |
| --- | --- | --- | --- |
| task-verbs | 15 | 13 (5 planned wiring tests) | 28 |
| unit-writing-verbs | 13 | 2 (`session.objective`) | 15 |
| entries-and-findings | 60 | 4 (`entry.closure`, `finding.update`, `finding.drop`) | 64 |
| reading-verbs | 123 | 6 (`session.list`, `session.active`) | 129 |
| transfer-and-sweeps | 47 | 29 (`unit.transfer`) | 76 |
| lanes-and-rhythms | 53 | 24 (`lane.create`, `lane.get`, `lane.record`, `lane.write_report`) | 77 |
| store-verbs-and-configuration | 142 | 0 | 142 |
| reference-check-and-turns | 88 | 5 (`lane.create`) | 93 |

Every other finding category is zero; the family tasks add the missing wiring tests, plant each
retired layer, and re-run the checker green. The master's ten answers of 2026-12-17 are recorded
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
eight ledgers and the sum rows, plants a deleted file row, a wrong remainder, and a short raw-log
digest to read red, and pins the three chosen door-wide cases in the ledger README.
