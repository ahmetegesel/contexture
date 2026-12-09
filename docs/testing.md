# The testing standard

Status: proposed. This guide lands for the human's review and binds only on their word (task test-standard, acceptance criterion 5). Until then the existing rules in `tests/README.md` and the existing corpus rules remain the only enforcement, and a conflict resolves to them.

## Why this exists

The suite is the regression net for a product whose failures are quiet: an edited branch, a changed lock path, or a lost record rule can change what every unit sees without returning an error. The net is only worth its cost when four things are governed:

- what deserves a test, and what never does,
- what a test may cost in time,
- how a red is treated when it is not the product's fault,
- and how a test is built, isolated, and proved.

The human's distrust (2026-12-05) is the reason: the suite's efficiency and reliability are not governed. The pieces exist in `tests/README.md`, the corpus rules `rust/tests` and `rust/fix-with-test`, the overlay's test scope law, and the findings `TEST_SPLIT`, `LANE_GUARD_SCOPE` and `SEARCH_FANOUT_COST`. This standard folds them into one place, adds the budgets, the flake policy, the platform rule and the review checklist, and leaves the harness mechanics where they live: `tests/README.md`.

The rules are proposed. Each names its enforcement and the moment it binds. The corpus copy is `workspace/testing`, one contract rule per id, and it is proposed with this guide.

## The rules

| id | rule | enforcement | binds at |
| --- | --- | --- | --- |
| `testing-r1` | Behavior contract: prove the behavior from outside, the answer, the refusal, or the bytes on disk, never the exit code alone. | review checklist; the change's project | task activation |
| `testing-r2` | Refusal and null check: a refusal pins its code and one line; "writes nothing" uses an instrument; every new instrument carries a null check that reads red. | review checklist; the change's project | task activation |
| `testing-r3` | One layer: the outside suite is primary; a Rust test proves an invariant the outside cannot see; a test of the shell's insides retires with the piece. | review checklist; release report | task activation |
| `testing-r4` | What never: never test a restated constant, a mirrored branch, a third-party tool's behavior, a timing number as a verdict, a text marker whose only claim is existence, or the live drawer. | review checklist | task activation |
| `testing-r5` | Red before, green after: a fix lands with the case that would have caught it, both readings named in the report. | review report | review |
| `testing-r6` | Case budget: a case over 10 s names its reason; no unnamed case over 30 s; the 240 s test timeout is a hang guard, never a target. | timing reporter; review | activation and release |
| `testing-r7` | Project budget: a project stays under 120 s, a heavy project under 240 s; over its budget it names its slowest cases and the cause before the release. | timing reporter; release gate | release |
| `testing-r8` | Suite budget: the full suite stays under 600 s on this host; the release gate records the wall, each project's wall, and the ten slowest cases. | timing reporter; release gate | release |
| `testing-r9` | Flake defect: a flaky test is a defect, never absolved by a rerun; the first unexplained red on an unchanged tree is fixed or quarantined before the next merge. | review; release gate | first unexplained red |
| `testing-r10` | Flake quarantine: a quarantine is a named skip with owner, reason, and the task that removes it; it never deletes the case to get green. | review report | quarantine |
| `testing-r11` | Marked file: a POSIX-only file is wholly POSIX or its cross-platform cases live in an unmarked file; it names its reasons and imports neither `describe` nor `it` from vitest. | posix-only census; Windows leg | file creation |
| `testing-r12` | Skip and ceiling: every skip names its reason and its Windows counterpart; every probe sets `CTX_CEILING_DIRECTORIES` to its scratch and the scratch carries its configuration. | posix-only census; harness; review | task activation |
| `testing-r13` | Sandbox: stage, never borrow; each case copies a snapshot into its own sandbox under the run root, with no fixed name and no live drawer; concurrent by default. | harness helpers; review | task activation |
| `testing-r14` | No timing luck: wait for a condition, hold a lock with a plant, signal only after the waiter reads the pid, and kill the process group; no sleep decides a test. | harness helpers; review | task activation |
| `testing-r15` | Run alone: run a new case alone first, then its project, then typecheck; read `.reports/last.json` when the console is compacted. | review | task activation |

## What deserves a test

A test earns its place when it proves one of these:

- A user-visible behavior: the answer, the refusal with its stable code, the exit status beside its data, or the bytes a write lands. The assertion is the whole answer or the exact line, not an exit code alone.
- A promise a refusal makes: nothing written, no scratch left, the target untouched. "Writes nothing" is proved through an instrument such as `treeState`, `unitChecksum`, or a byte compare, never by the visible answer alone.
- An internal invariant the outside cannot see: a Rust unit test beside the code, for a rule a child process cannot observe. The outside case remains the primary regression surface.
- A regression: the exact input that failed, red on the old tree and green on the fix. The report names the plant and both readings.
- A portability claim: the Windows counterpart runs, or the skip names its reason and its owner.
- A contract rule: the rule id rides the title of the case that asserts it, in the canonical form (`[the-engine-r7]`), so coverage is one grep away. Coverage is by rule id, never by line count.
- An instrument: every census, helper, plant, timing guard, and coverage reporter carries one null check that reads red when the thing it detects is absent. An instrument that would answer the same if the feature were absent is not evidence.

## What never deserves a test

- The internals twice: a Rust unit test and an outside case for the same invariant. One layer owns it; the duplicate is trimmed only with evidence.
- The shell's insides: a test that reads the shell text, its seams, or an awk subset retires or is rewritten with the piece it reads. The frozen shell comparison is one-time scratch evidence, never a retained case.
- A restated constant or a mirrored branch: a case that compares a grammar with itself, or reimplements the parser in the test, proves the copy. The test ties an input to an observable answer.
- A third-party program: git, tar, curl, sqlite3, or an external tool's behavior. The host need is probed and skipped by name; the product's contract is what the test proves.
- A timing number as a verdict: no test passes or fails on how long something took. Deadline cases are hang guards and are proven by a plant, not by the clock.
- A text marker whose only claim is existence: a title, a comment, a heading, or a census table entry is not behavior. When the shipped text is the contract (a help line, a refusal line, a law line), it is asserted as bytes, and its null check is the plant that changes it.
- The live drawer: no case reads or writes the checkout's record. Every product call runs in a sandbox under the run root.
- A known defect pinned with `it.fails` and no repair task: an `it.fails` is a stopgap; the fix flips it into an ordinary case, and the flipped expectation is read against a green run first.

## The budgets

The instrument is `tests/support/timing.ts`. It prints the run's wall, each project's wall and its window in the run, and the ten slowest tests, and it writes `.reports/timing.json` with every test's duration and every `beforeAll` hook.

### The baseline

| source | projects | files | tests | wall |
| --- | --- | --- | --- | --- |
| The last recorded full timing (2026-11-27, `.reports/timing.json`) | 18 | not recorded | 4,035 passed | 536 s |
| The phase B final review's full run (2026-12-05, HEAD 06524212) | 17 | 261 | 3,965 passed, 6 skipped | not preserved |
| The current base project (this checkout) | 1 | 5 | 59 passed | 3.7 s |
| The unit-verbs project alone (2026-12-04, HEAD 3fc2e97) | 1 | 36 | 803 passed | 140.9 s |
| The filters project, warm (2026-12-04) | 1 | 3 | 20 passed | 0.84 s |

The 2026-11-27 artifact predates the removal of the sqlite smoke project and counts a project shape the suite no longer has, so it is a reference for the order of magnitude, not a current baseline. The final review's run is the current shape, but its timing artifact was overwritten by later partial runs. Release six's staged gate re-records the first current baseline under this standard, and the guide's table is replaced with those numbers.

### The proposed budgets

These are signals, not gates (finding `SIZE_IS_A_SIGNAL`). A breach is a question with a reason, and the human's word sets the final numbers.

| scope | proposed budget | how it is read |
| --- | --- | --- |
| a case | 10 s at the 95th percentile, 30 s unnamed ceiling | the timing reporter's slowest list; a case over 10 s names its reason in its title or a comment beside it |
| a named slow case | 300 s | the product's own bound, not a test budget; the batch crash cases and their kill witnesses are the current class |
| a project | 120 s default, 240 s for the four heavy projects (drivers, packages, unit-verbs, docs-discipline) | each project's wall in the summary and `timing.json` |
| the full suite | 600 s on this host | the release gate's wall, against the 536 s historical reference and the 2026-12-05 shape |

The current suite carries four named slow classes:

- the four batch crash cases, each 132 to 156 s under a 300 s product bound, over the case ceiling and named; the known concurrent-load timeouts are the class (owner: the drivers project; the witness orphan is task batch-crash-witness-orphan);
- the search fan-out case, about 30 s at the unnamed ceiling, from about 1,300 process starts by design (finding `SEARCH_FANOUT_COST`);
- the verb output census's `beforeAll`, about 24 s alone on an idle host under its own 300 s bound;
- the load-sensitive installer take back and data doorway cases, whose lock waits took up to 105 s under a load of 128.

A case that exceeds the budget either names its reason and stays in its project, or moves to the release project (`driver-smoke` is the existing example). The default inner loop stays fast; the release gate runs everything.

## The flake policy

A flaky test is a defect. It is not the product's proof, and a rerun is not an absolution.

- The first unexplained red on an unchanged tree is a finding. Reproduce it, name the class, and fix it or quarantine it before the next merge. A green rerun may confirm the class; it never closes the finding by itself.
- A quarantine is a named skip, never a deletion. Its title carries `[quarantine: <owner>, <reason>, <task>]`, the task is declared or already open, and the case still runs in the release gate or is named as excluded from it. A quarantine has an exit date or a release target, and it is removed when the fix lands.
- Never delete a flaky case, narrow its assertion, or raise its timeout to get a green run. A timeout raised without a named cause is a quarantine in disguise.
- The known class is load sensitivity, not product behavior: a wall clock bound measured under a loaded host, a lock wait that outlasts a test deadline, or an installer take back that a concurrent writer disturbs. The named cases are the batch crash timeouts under concurrent load, the installer take back and live note cases, the data doorway lock wait, `store-faults`' TERM case, and `driver-lifecycle`'s load cases.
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

- Stage, never borrow. `stage()` copies the shipped `base/` into a fresh sandbox, `seed()` builds a snapshot once per file in `beforeAll`, and `fresh()` gives each case its own copy. No product call runs inside a snapshot; every call runs in a fresh copy under the run root.
- No fixed names. A sandbox is a fresh folder under the run root, and every lock, store, scratch and cache stays inside it. Two runs may share the host; a fixed path is a finding.
- Concurrency is the default. A file's cases run concurrently unless they must keep their order (`{ concurrent: false }`), and a case that shares a sandbox only reads it. A skip by condition is `describe.skipIf(cond)(name, { concurrent: true }, fn)`.
- Wait, never sleep. A deadline is a `waitFor` poll; a lock holder is planted with `holdLock` and shortened with `sleepShim`; a signal reaches a waiter only after `catShim` shows it read the planted pid file; a docs writer is held at its conditioned batch; a sweep is held between two batches, never at its first move.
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
3. Is this the one layer that owns it? Is a Rust test proving an invariant the outside cannot see, or duplicating one it can? Does a shell-inside test retire with its piece? (`testing-r3`)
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

The harness mechanics, the helpers, the projects, the commands, the roots, the timing reporter and the maintenance recipes live in `tests/README.md`, sections "The vitest harness", "Writing a test", and "How to maintain". This guide is the standard those sections serve. A reader who writes a test reads both: this page for what and why, the test guide for how.

## The standard's own enforcement

- The review checklist is the point-of-write enforcement. The lane recipe or task that writes a test carries this guide as a REF and the checklist as the review's first pass.
- The timing reporter is the budget instrument. The release report records its numbers and names every breach and every named slow case.
- The `posix-only` census is the platform instrument, with five plants and a floor.
- The rule id coverage reporter is the contract coverage instrument, at the release gate only. It never fails the run by itself; an uncovered id without a reason is a release finding, read with the report.
- The full suite at the release gate is the final proof. A red gate stops the ship; a flake is handled by this policy, never by a rerun alone.
- The budgets and the rules are proposed until the human's review. The corpus copy in `workspace/testing` carries the same status, and the review checklist is the first thing the human walks.

## Open at the review

- The human's word on the budgets, the flake quarantine owner, and the point-of-write delivery (the lane recipe or nudge hook that carries this guide into a test-writing task).
- The first current timing baseline at release six's staged gate, which replaces the historical numbers in the table.
- The `posix-suite-audit` phase 0 application: this standard is written before the splits, so the audit applies it at its phase C final HEAD.
- The quarantine of the known load-sensitive class, if the release gate meets it again, with its owner and its exit task.
- The speed task that consumes the budgets, which owns the case that exceeds them and the reason it carries.
