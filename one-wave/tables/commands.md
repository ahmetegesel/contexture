# Table two of step two: the commands

Written from the draft of the verbs (store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23, version 23), the master detail (store#detail/unified-ecosystem--build-the-record-as-pieces--20, version 20), the named findings, the replay report of lane replay-the-scenarios-on-the-draft-of-a35, the help mechanism at main 8dc45b2c (base/crates/engine/src/help.rs and the unit builtin help files), today's `ctx help --all` and module help tables, and the human's rulings on the names of 2026-12-25 (A40: the master's word entry 2026-12-25-the-masters-word-the-names-are-ruled-rhythms-the-acts-that-correct-the-lane-and-two-words and the four ruling entries it names: rhythms as records, each kind its own update and nothing in a unit removed or looked at, the lane the twin of today's, and the two words close and entry and journal).

Where a ruling differs from a replay transcript, the ruling stands; the replay's answers are pinned examples otherwise, with the changes listed in section 4. The command names and stored words below are ruled by the human (the names at A40, the stored words amended on 2026-12-26 by RULED26); the flags are this table's own named choices (MASTER check 17: the names are ruled, the flags are the tables' own), no longer proposals for STOP ONE. The table is synced on 2026-12-26 to the master's check of steps three to five, the four 2026-12-26 rulings, and step six's mechanics (the format 1 gate, fresh init at format 2, and migrate's order and failure cases).
## INDEX

- 1 THE NEW COMMANDS
  - 1.1 The unit and a scope: unit begin, close, reopen, update; scope begin, turn-to, park, conclude, drop, reopen, update; plan add, plan tick
  - 1.2 Notes, waits, findings: note add, let-go, update; wait on, arrived, let-go, update; finding settle, replace, withdraw, update
  - 1.3 The lane: lane delegate, lane record, lane report
  - 1.4 The rhythm module: list, show, current, write, remove
  - 1.5 The five kinds' updates: the shared shape of unit update, scope update, note update, wait update, and finding update
  - 1.6 Reads: load, get, history, refers, events, search, check
  - 1.7 Kept reads and tools beside the new commands: list, diagnose, migrate
- 2 TODAY VERBS
  - 2.1 `ctx unit`: top-level verbs and the unit entry, finding, and task sub-verbs
  - 2.2 `ctx lane`: quiet aliases
  - 2.3 Other modules and base commands: unchanged
- 3 REFERENCE-WRITING ACTS
- 4 WHAT THE RULINGS CHANGED FROM THE REPLAY
- 5 SELF-CHECK AGAINST THE DRAFT TESTS AND RULINGS
- 6 OPEN QUESTIONS FOR THE MASTER
- 7 KEPT ITEMS, DRIFTS, LIMITS

## HOW A ROW READS

Each row is one command. Its fields:

- **Usage**: the exact line `ctx <module> help --usage` prints after its two-space indent under `usage:`. The line is declared in the command's help file or builtin header block as `usage: <line>`. Each new verb also declares its verb-level line beside its subcommands' lines, in the form the existing `task` and `finding` files carry, so `ctx unit help --usage` prints: `ctx unit lane <subcommand> <unit> [args...]`, `ctx unit scope <subcommand> <unit> [args...]`, `ctx unit plan <subcommand> <unit> [args...]`, `ctx unit note <subcommand> <unit> [args...]`, `ctx unit wait <subcommand> <unit> [args...]`, and the existing `ctx unit finding <subcommand> <unit> [args...]` line. The existing `entry` and `task` families keep today's verb-level lines; the new subcommands `close` and `update` under the unit, `update` under scope, note, wait, and finding, and `delegate`, `record`, and `report` under the lane declare their subcommand lines (the rows' Usage lines) under them. `ctx rhythm help --usage` prints the five lines of section 1.4: `ctx rhythm current <unit>`, `ctx rhythm list`, `ctx rhythm remove <name>`, `ctx rhythm show <name>`, and `ctx rhythm write <name> < rhythm.txt`.
- **The stamp flag**: `[--rhythm="<name> <N> <GATE>"]` stands on every ctx unit act that writes into the unit (unit begin, close, reopen, update; scope begin, turn-to, park, conclude, drop, reopen, update; plan add, tick; note add, let-go, update; wait on, arrived, let-go, update; finding settle, replace, withdraw, update) and on `ctx unit lane delegate`, optional on each. A rhythm named in a stamp resolves to the copy in effect (the workspace copy above an extension's copy above the builtin, section 1.4); the core's decision checks that the rhythm exists, that step N is one of its steps, and that the gate is that step's gate, and stores the three facts on the unit's `rhythm_stamp` field in the same write, the trace of the unit holding the earlier stamp so the history keeps earlier stamps. After its answer lines a stamped act prints `next gate: <N+1> <GATE>: <outcome>` read from the step after N of the copy in effect, or at the last step `next gate: none; <name> ends at <N> <GATE>`. A stamp naming no rhythm in effect refuses `refused: <act>: <name> names no rhythm; see the rhythms (ctx rhythm list)` (`ERR_ENTITY_NOT_FOUND`); a stamp whose step or gate the rhythm lacks refuses `refused: <act>: the stamp <name> <N> <GATE> names no step of rhythm <name>; see its gates (ctx rhythm show <name>)` (`ERR_INVALID_ARGUMENT`). `ctx unit lane record` and `ctx unit lane report` write only inside the lane and carry no stamp flag.
- **Example**: one invocation that pins the row.
- **Requires**: the operands, flags, and state the command needs.
- **Fills in**: what the command fills from where the agent is, where the answer says `(filled in: ...)`. Fills follow replay question 2 unless a row says otherwise: the innermost scope in hand when there is exactly one scope chain in hand; with two or more scopes in hand side by side the command refuses and asks for the scope; with none in hand, the unit where the command has a unit meaning (scope begin's part_of, finding settle's scope, lane delegate's part_of, the unit being the outermost scope), and a refusal where a scope is required (conclude, park, plan).
- **Refuses**: each condition with its one-line refusal shape and the stable code where the contract fixes one. Stable codes used: `ERR_INVALID_ARGUMENT` (missing, empty, malformed or conflicting flag or value), `ERR_ENTITY_EXISTS` (a name already taken), `ERR_ENTITY_NOT_FOUND` (an address, name, or scope that names nothing), `ERR_INVALID_TRANSITION` (a move from a state that does not allow it, a write into a closed unit, a stamp naming no rhythm in effect or a step or gate the rhythm lacks, or a conflicting piece of work). Exit code 1 for these semantic refusals; 2 for a storage or driver failure. The human line is `refused: <what failed>; <the next command or flag>`; the code rides the refusal's stable code field and is named in this table.
- **Answers**: the lines with placeholders, and the example's answer pinned below them. Refusals are pinned inside the Refuses field.
- **Takes the place of**: the today verb it replaces, or `none` when today has no verb for the moment. (Today's verb aliases are in section 2.)
- **Ruling or named choice**: the ruling behind each statement; where none exists, the row names the choice as a question in section 6.

Common conventions:

- Plain `ctx` names the unit on every command (`<unit>` is a unit's slug; `plain ctx` never implies a unit). A harness implies the unit when it drives the command.
- Inside a lane, the child boots with `ctx unit load <unit> --lane=<lane>`; `--lane` is no flag on any other act. A lane is one record inside its unit at `<unit>/lane/<lane>` with its brief, its report, and the scope handed from as fields, and its journal entries records inside it in the `journal` container (`<unit>/lane/<lane>/journal/<slug>`); nothing else is inside a lane (no nested scope, note, wait, or finding), and no record carries a lane field. A child uses no scope, plan, note, wait, or finding command inside its lane; what it would propose as a finding goes in its report and the parent settles it. The lane acts are `ctx unit lane delegate` (the parent), `ctx unit lane record` (the child's journal entry as it goes), `ctx unit lane report` (the whole report on standard input), and `ctx unit load <unit> --lane=<lane>` (the child boot: brief, scope handed from, unit findings). Reading a lane takes no command: `ctx unit get` reads the lane record, its brief, its journal entries, its report, and a report section at the lane's address.
- One joined form lands: `ctx unit wait arrived ... + finding settle ...`, whose two acts land as one write (answer tail `2 acts landed as one write`). Every other pair of acts is two commands, each its own write; a `+` between anything else refuses. A joined answer prints each act's answer in order, then the tail line `<N> acts landed as one write` when two or more acts landed (no tail for one act); a refusal names the whole and lands nothing: `refused, nothing landed: <the failing act's why>; <its next>` (rc 1, the failing act's label dropped; a non-record refusal keeps its rendered body under the prefix).
- A reference in any flag is a full address `<owner>#<path>`: `unit#<unit>/scope/<slug>`, `unit#<unit>/finding/<NAME>`, `unit#<unit>/note/<id>`, `unit#<unit>/wait/<id>`, `unit#<unit>/entry/<slug>` (the container word `entry`: an old entry, today's real address with no alias), `unit#<unit>/lane/<lane>[/<brief|report>]`, `unit#<unit>/lane/<lane>/journal/<slug>` (the container word `journal`: a lane's journal, new entries and migrated old entries alike, today's real address with no alias), `file#<path>[#<symbol>]`, `store#<container>/<id>`, `docs#<repo>/<slug>/<id>`, as today's REF rules require; the containers table (one-wave/tables/unit-containers.md) names each container's address form. A rhythm is not a reference address: it is named by its name (resolved to the copy in effect) in the stamp flag and in `ctx rhythm show`, `ctx rhythm write`, and `ctx rhythm remove`; a reference naming `rhythm#<name>` refuses with the owner's no-get-verb line (`rhythm` has no get verb, table 3 section 1.8). References are stored as built-in `ref` lines on the record; a declaration may declare its own required field named `ref`, whose first `ref` value is the declared field and whose later lines are built-in references in canonical declared-then-built-in order, while declaring `ref` optional or as a list is refused (table 3 section 2.1). A unit-local short name is accepted only where a row names it: scope names on `--about`, `--in`, and on `--set` for the about and part_of parts (or `none`); note ids on `--digests`; finding names on `--replaces`; the lane name as the operand of `ctx unit lane record`, `ctx unit lane report`, and `--lane` on `ctx unit load`; and a rhythm is named by its name (resolved to the copy in effect) in the stamp flag and in `ctx rhythm show`, write, and remove. `--puts-right`, `--ref`, and every other reference flag take a full address.
- No flag carries a `--from`; no record keeps a writer (the merged-list ruling at A35, part B skipped). A record written from outside is seen as the draft FROM OUTSIDE A SCOPE says: an arrival on a wait shows as new at the owner's load until the owner acts; a note into a scope from another unit shows as a note about that scope with nothing marking it new; an update's answer lists what refers to the changed thing, and there is no corrected-since line at a load.
- Gates and the human's yes are a step's own words and the laws; nothing is stored; no act carries `--gate` or `--yes`. A unit's stamp is the one `--rhythm` flag on an act that writes into the unit and on `ctx unit lane delegate`, checked against the rhythm copy in effect as today (name, step, gate), stored as the unit's `rhythm_stamp` field (name, step, gate) and read by `ctx rhythm current <unit>`; the answer prints the next gate as the stamp flag paragraph states. A rhythm named no copy carries is refused by the core's decision as the stamp flag paragraph states.
- Every answer names the natural next acts (draft PRINCIPLES); every example below keeps its `next:` lines.
- A machine form (`--json`) stays wherever today's verb has it: `ctx unit get`, `ctx unit refers` (today's refs-to), `ctx unit search`, the lists of scopes, findings, and entries, `ctx lane report`, and `ctx lane show`; `ctx unit load` accepts `--json` so the list aliases that run it answer JSON, and the docs nudge reads the kept JSON scopes in hand and parses no printed text (master answer smaller; named choice, question 17); the new commands carry no `--json`, and `ctx rhythm`'s five commands carry no `--json`. Write aliases on record drawers keep today's `--json` object shapes: `ctx unit task add`, `task update`, `task start`, and `task reopen` print `{"unit","task"}`; `task complete` prints `{"unit","task","receipt"}` and `task drop` prints `{"unit","slug","receipt"}`; `ctx unit finding add`, `finding update` (old, new, and mixed calls), print `{"unit","finding"}`; `finding supersede` prints `{"unit","superseded","finding"}`; `finding drop` prints `{"unit","name"}`; `ctx lane record` prints `{"unit","lane","entry"}`; `ctx lane report` write prints `{"unit","lane","bytes"}`.

---

## 1 THE NEW COMMANDS

### 1.1 The unit and a scope

#### ctx unit begin

- **Usage**: `ctx unit begin <unit> --objective="..." [--note="..."] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm="<name> <N> <GATE>"]`
- **Example**:
  `ctx unit begin signup-city --objective='The welcome mail greets a reader with the city typed on the signup form'`
- **Requires**: `--objective` non-empty; `<unit>` a free slug storage accepts; `--part-of` (optional) a scope address of another unit that exists; `--rhythm` optional stamp of the unit (name, step, gate), checked against the rhythm copy in effect. `begin` takes no `--repos`: repos is set by `ctx unit update` on part `repos` only, and the bootstrap alias carries the old repos argument at birth (cross-pass decision; question 27).
- **Fills in**: none.
- **Refuses**:
  - missing or empty `--objective`: `refused: begin: objective is required; say what the unit is for (--objective="...")` (`ERR_INVALID_ARGUMENT`).
  - `<unit>` already exists: `refused: begin: unit <unit> already exists; pick another name` (`ERR_ENTITY_EXISTS`).
  - `--part-of` names nothing: `refused: begin: <address> names nothing; check the scope or drop the flag (--part-of)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  begun unit <unit>: <objective>
  next: begin a scope (ctx unit scope begin <unit> <name> --objective=...)
  ```
  pinned:
  ```
  begun unit signup-city: The welcome mail greets a reader with the city typed on the signup form
  next: begin a scope (ctx unit scope begin signup-city <name> --objective=...)
  ```
  With `--part-of` (the handback side is written in the same write):
  ```
  begun unit <unit>: <objective>
    part of <scope address>; a wait now stands in <master unit>: <wait> on unit <unit>, about <scope>
  next: begin a scope (ctx unit scope begin <unit> <name> --objective=...)
  ```
  pinned (replay scenario 3 step 4, no `--from` written):
  `ctx unit begin orders-csv --objective='A command that writes the month s orders as a CSV for the bookkeeper' --part-of=unit#corner-shop/scope/orders-export`
  ```
  begun unit orders-csv: A command that writes the month s orders as a CSV for the bookkeeper
    part of unit#corner-shop/scope/orders-export; a wait now stands in corner-shop: w1 on unit orders-csv, about orders-export
  next: begin a scope (ctx unit scope begin orders-csv <name> --objective=...)
  ```
  With `--rhythm` the answer adds the stamp's next-gate line pinned in 1.4 current (HOW A ROW READS, the stamp flag). With `--note` the first note rides in the same write, the answer saying what was filled: `noted n1, about no scope` (draft UNIT begin: no first note by default, one may ride in the same command; nothing assumed about a note's scope).
- **Takes the place of**: `ctx unit bootstrap`.
- **Ruling or named choice**: draft UNIT begin; A35 names; ruling N (unit begin, no first note by default); replay scenario 1 step 1 and scenario 3 step 4; `--note` on begin is this table's spelling (question 1); `begin` takes no `--repos`, repos is set by `unit update` on part `repos` only, and the bootstrap alias carries the old repos argument at birth (cross-pass decision; question 27); `--part-of` writes both sides and the wait in the master unit, one write; A40 stamp flag (question 41).

#### ctx unit close

- **Usage**: `ctx unit close <unit> --outcome="..." [--rhythm="<name> <N> <GATE>"]`
- **Example**:
  `ctx unit close orders-csv --outcome='export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a'`
- **Requires**: `--outcome` non-empty; the unit is active; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect. Gates and the human's yes are a step's own words and the laws, nothing stored; no `--gate` and no `--yes` flag stands on any act.
- **Fills in**: where a handed-out unit's handback is read is the closed unit's own address, so no `--read-at` is needed (named choice against the replay's invented `--read-at`).
- **Refuses**:
  - missing outcome: `refused: close: unit <unit> has no outcome; say what the unit ended with (--outcome="...")` (`ERR_INVALID_ARGUMENT`).
  - unit names nothing: `refused: close: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - unit already closed: `refused: close: unit <unit> is already closed; a later turn on it starts with ctx unit reopen <unit>` (`ERR_INVALID_TRANSITION`).
  - open scopes: `refused: unit <unit> has open scopes <slugs>; conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first` (`ERR_INVALID_TRANSITION`), pinned from replay scenario 1 step 10: `refused: unit signup-city has open scopes unsubscribe-name; conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first`.
  - an open wait about no scope (an open wait about a scope is already refused by that scope's conclude; the unit close refuses a wait about no scope): `refused: unit <unit> has open waits <ids> about no scope; let each arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  closed unit <unit>: <outcome>
    findings that stand: <NAMES|none>
    handed back: the outcome arrived on <wait> in unit <master>, about <scope>, and closed it
    <master> shows it as new at its next load                   (where the unit is part of a scope elsewhere)
  next: nothing; a later turn on this unit starts with ctx unit reopen <unit>
  ```
  pinned (replay scenario 3 step 20, `--read-at` dropped as filled in):
  ```
  closed unit orders-csv: export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a
    findings that stand: AMOUNTS_IN_EUROS
    handed back: the outcome arrived on w1 in unit corner-shop, about orders-export, and closed it
    corner-shop shows it as new at its next load
  next: nothing; a later turn on this unit starts with ctx unit reopen orders-csv
  ```
  pinned simple (replay scenario 1 step 12):
  ```
  closed unit signup-city: The welcome mail greets readers with their city; city stays optional
    findings that stand: CITY_OPTIONAL
  next: nothing; a later turn on this unit starts with ctx unit reopen signup-city
  ```
  With `--rhythm` the answer adds the stamp's next-gate line.
- **Takes the place of**: today's `ctx unit close` (the same word, now requiring an outcome); it has no alias beside it (MCHECK answer five): any call without `--outcome` refuses whoever calls it.
- **Ruling or named choice**: draft UNIT end, named `close` by the human at A40 point four (a unit's ending act is close, today's word; its status is active or closed, stored and shown alike); MCHECK answer five (close refuses without an outcome, naming `--outcome`, whoever calls it; the third answer of A39 stands for aliases whose old verb is another word); `--read-at` filled in as the unit's own address (question 12); A40 stamp flag (question 41).

#### ctx unit reopen

- **Usage**: `ctx unit reopen <unit> [--changed="<why>" | --wrong="<why>"] [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit reopen garden-sensors --changed='the human: spring, the solar panel now'`
- **Requires**: the unit is closed; at most one of `--changed` or `--wrong` with the why (the question is whether it was right when it was written), optional and recorded as `not_said` when absent (MCHECK answer five; MC4a 7e0def05); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none.
- **Refuses**:
  - both reasons or an empty one: `refused: reopen: say whether it changed or was wrong, with why (--changed="..." or --wrong="...")` (`ERR_INVALID_ARGUMENT`).
  - unit names nothing: `refused: reopen: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - unit not closed: `refused: reopen: unit <unit> is not closed; nothing to take back` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  reopened unit <unit>, <changed|it was wrong>: <why>
    its close stays in its history
  next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen
  ```
  with no reason the answer is `reopened unit <unit>: not said` / `  its close stays in its history` / `next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen`.
  pinned (replay scenario 6 step 13):
  ```
  reopened unit garden-sensors, changed: the human: spring, the solar panel now
    its close stays in its history
  next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen
  ```
- **Takes the place of**: `ctx unit reopen` (today's same word, its reason optional and recorded as `not_said` when absent; no alias beside it, MCHECK answer five).
- **Ruling or named choice**: draft UNIT reopen; finding CORRECTIONS_AS_SETTLED (6: the correcting act says changed, with its why, or wrong, by the question was it right when it was written); MCHECK answer five (the reason on a unit's reopen is optional and recorded as `not_said` when absent; today's reopen took none and the draft asked none; one row with no alias beside it, superseding the earlier required-reason named choice, question 22); A40 stamp flag (question 41).

#### ctx unit update

- **Usage**: `ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: repos, part_of, ref_units) [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit update unit#team-handbook --part=objective --add=', freelancers included' --changed='the human: freelancers get the handbook too'`
- **Requires**: one address or slug of the unit; one labelled `--part` among the unit's own fields that state what is true now: `objective`, `title`, `outcome`, `part_of` (`--set=<scope|none>`), `repos` (a list of repo names), `ref_units` (`--set=<unit#...>[,<unit#...>...]|none`); `refs` is not a part (MASTER check 15: the refs part on the unit's update is TO GO; `ref_units` stays); `status` is not a part (close and reopen own it); the stamp field is not a part (the `--rhythm` flag owns it); exactly one of the three granular forms: an exact stretch replaced (`--replace` with `--with`), text added at the end (`--add`), or one labelled part set whole (`--set`); exactly one of `--changed="<why>"` (right when written, different now) or `--wrong="<why>"` (not right when written); every reference-valued part (`part_of`, `ref_units`) refuses a reference to nothing in the core's own decision; `part_of`, `repos`, and `ref_units` take `--set` alone and refuse `--add` and `--replace`; `part_of` naming one of the unit's own scopes or `ref_units` naming the unit itself refuses a ring; an equal update lands nothing, writes no trace and moves no mark, and answers unchanged whatever `--changed` or `--wrong` says; into a closed unit only `--wrong` is accepted; `--rhythm` optional stamp (question 41).
- **Fills in**: none.
- **Refuses**:
  - missing or unknown part, malformed or conflicting form, or neither or both reasons: `refused: update: <problem>; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - unit names nothing: `refused: update: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - `--part=part_of` names nothing: `refused: update: <value> names nothing in unit <unit>; check the scope or set none (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3); a `--part=ref_units` unit names nothing: `refused: update: unit#<unit> names nothing; check the unit or drop it (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - a set-only part given `--add` or `--replace`: `refused: update: <part> takes --set alone; give one part and one form (--set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`), for `repos`, `part_of`, and `ref_units`.
  - a ring: `refused: update: part_of would form a ring: the unit > <scope>; give another unit's scope or none (--set=<unit#<unit>/scope/<scope>>|none)` or `refused: update: ref_units would form a ring: <unit> names itself; drop the unit from the list (--set=<units>)` (`ERR_INVALID_ARGUMENT`).
  - `--replace` text not found in the part: `refused: update: the text to replace is not in <part> of unit <unit>; read it whole (ctx unit get unit#<unit>)` (`ERR_INVALID_ARGUMENT`).
  - into a closed unit with `--changed`: `refused: update: unit <unit> is closed; only it was wrong may be said (--wrong="...")` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  updated unit#<unit>, part <part>: <changed: <why> | it was wrong: <why>>
    before: <old>
    now: <new>
    the trace keeps the whole piece as it stood
    what refers to it: <addresses>      (omitted when nothing refers to it)
  next: carry on
  ```
  pinned text added at the end (replay scenario 4 step 12, adapted to the unit update):
  `ctx unit update unit#team-handbook --part=objective --add=', freelancers included' --changed='the human: freelancers get the handbook too'`
  ```
  updated unit#team-handbook, part objective: changed: the human: freelancers get the handbook too
    before: A team handbook the studio can hand every new person
    now: A team handbook the studio can hand every new person, freelancers included
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  The answer's `what refers to it` line lists the addresses `ctx unit refers` reads for the unit, omitted when nothing refers to it; no load line follows a referrer and no act says looked. An equal update answers `unchanged unit#<unit>, part <part>: nothing changes`, the before and now lines, the referrers line when any, and `next: carry on`, with no trace line and no version or mark move.
- **Takes the place of**: `ctx unit objective` (part `objective`) and `ctx unit refs` (part `ref_units`), which answer as quiet aliases in 2.1; a unit's references are built-in `ref` lines outside the parts, and `unit update` has no `refs` part (MASTER check 15); today's same-word objective and ref fields change only through this act.
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): correct, looked, and remove as acts on any address are not built; each kind has its own update, today's word and today's shape, saying changed or wrong with its why and taking one labelled part, an exact stretch, or text added at the end, the shared layer beneath unchanged; the answer still lists what refers to it (1.5); draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW; findings CORRECTIONS_AS_SETTLED (verdicts 1, 6, 11, 12, 15, 16); task build-the-record-as-pieces part 3; A35 names (display title a field of its own); ruling K (repos and reference units are fields set by the update); the closed-unit only-wrong rule stands on CORRECTIONS_AS_SETTLED verdict 11 and is not provisional (MASTER check 17); part list (with `refs` removed by MASTER check 15) and reference checks are this table's choices (questions 20, 27, 47).

#### ctx unit scope begin

- **Usage**: `ctx unit scope begin <unit> <scope> --objective="..." [--criteria="..."] [--description="..."] [--details="..."] [--plan="..."]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]`
- **Example**:
  `ctx unit scope begin signup-city find-the-drop --objective='Find where the city is lost between the form and the welcome mail' --description='Extend signup validation' --details='Server rules mirror client ones' --plan='find where the city is dropped' --plan='copy city into the contact' --plan='test the welcome mail with a city and with none'`
- **Requires**: `<scope>` a free scope name in the unit; `--objective` non-empty; `--criteria`, `--description`, `--details`, `--plan` (repeatable), `--ref` (repeatable) optional, an empty `--description` or `--details` counting as missing; `--description` is the context and the reach of the scope and `--details` its specification and how it lands, both landing with the scope in its one write, and what is left to do is the plan's and neither field says where a scope stands (round four, ruling of 2026-12-28); `--later` when it is for later; `--part-of` must be said outright when `--later` is given, either `this` (the scope you are in), `none`, or a scope address in the scope's unit, and `--part-of=this` refuses when no scope is in hand; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `part of` when `--later` is absent and `--part-of` is omitted: the scope the agent is in (the innermost scope in hand), the unit when no scope is in hand, the answer saying `(filled in: ...)`. When begun for later and `--part-of` is omitted, it refuses: a scope for later says outright what it is part of (draft SCOPE begin).
- **Refuses**:
  - missing objective: `refused: scope begin: objective is required; say what the scope is for (--objective="...")` (`ERR_INVALID_ARGUMENT`).
  - `--later` without `--part-of`: `refused: scope begin: a scope for later says what it is part of; name it (--part-of=this|none|<scope address>)` (`ERR_INVALID_ARGUMENT`).
  - scope name already taken in the unit: `refused: scope begin: scope <scope> already exists in unit <unit>; pick another name` (`ERR_ENTITY_EXISTS`).
  - `--part-of` names nothing: `refused: scope begin: <address> names nothing; check the scope or drop the flag (--part-of)` (`ERR_ENTITY_NOT_FOUND`).
  - `--part-of=this` with no scope in hand: `refused: scope begin: no scope is in hand; name a parent or say none (--part-of=none|<scope address>)` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - two scopes in hand side by side with no `--part-of`: `refused: scope begin: 2 scopes are in hand side by side (<a>, <b>); say what it is part of (--part-of=<scope>|none)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers** (in hand):
  ```
  begun scope <scope>, in hand: <objective>
    part of: <the unit | parent scope> (filled in: <no scope is in hand | the scope you are in>)
    <parent scope> is in hand now (ctx turned to it: work landed in it)      (where --part-of names a waiting scope)
    criteria: <criteria>
    plan: <N> lines
    chain: the unit > ... > <scope>
  next: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)
  ```
  pinned (replay scenario 1 step 2):
  ```
  begun scope find-the-drop, in hand: Find where the city is lost between the form and the welcome mail
    part of: the unit (filled in: no scope is in hand)
    plan: 3 lines
    chain: the unit > find-the-drop
  next: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)
  ```
  pinned waiting (replay scenario 1 step 4):
  `ctx unit scope begin signup-city unsubscribe-name --objective='The unsubscribe page greets the reader by name' --later --part-of=none`
  ```
  begun scope unsubscribe-name, waiting (for later): The unsubscribe page greets the reader by name
    part of: nothing
  next: carry on where you are; it comes in hand when an act names it, or by ctx unit scope turn-to signup-city unsubscribe-name
  ```
  A valid `--rhythm` adds the stamp's next-gate line pinned in 1.4 current. When `--part-of` names a waiting scope, the part begun in it lands work in it and ctx turns the parent in hand first, the answer carrying the in-hand line above (ruling D list).
- **Takes the place of**: `ctx unit task add` (and `task start` when it begins in hand).
- **Ruling or named choice**: draft SCOPE begin; A35 names (scope in place of task); ruling N (`begin takes no why`; a plan line is a step, a part begun for later is a scope for later); replay scenario 1 steps 2 and 4; `--ref` is this table's optional grounding (question 11); A40 stamp flag (question 41); optional `--description` and `--details` at birth and the words for each are ruled on 2026-12-28 (round four), the flags spelled as the parts are with `--desc` answering on the `ctx unit task add` alias alone.

#### ctx unit scope turn-to

- **Usage**: `ctx unit scope turn-to <unit> <scope> [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit scope turn-to garden-sensors solar-power`
- **Requires**: the scope exists and is waiting; a scope in hand or concluded or dropped refuses; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none.
- **Refuses**:
  - scope does not exist: `refused: scope turn-to: <scope> names nothing; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - scope is in hand, concluded, or dropped: `refused: scope turn-to: <scope> is <in hand|concluded|dropped>; only a waiting scope turns to` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  <scope> is in hand: <objective>
    chain: <the unit | nothing> > ... > <scope>
    also in hand: <other>; park one when you leave it for a while (ctx unit scope park)
  next: work in it
  ```
  pinned (replay scenario 6 step 9):
  ```
  solar-power is in hand: Run the board on a small solar panel
    chain: the unit > solar-power
  next: work in it
  ```
  With another scope in hand, the `also in hand` line is pinned by replay scenario 7 step 19: `also in hand: left-hand; park one when you leave it for a while (ctx unit scope park)`.
- **Takes the place of**: `ctx unit task start`.
- **Ruling or named choice**: draft SCOPE turn to; A35 names; ruling that a wait about a scope does not turn it in hand (section 4); replay scenario 6 step 9, scenario 7 step 19; A40 stamp flag (question 41).

#### ctx unit scope park

- **Usage**: `ctx unit scope park <unit> [<scope>] [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit scope park invoice-numbers credit-notes`
- **Requires**: the scope in hand (named, or filled in when one scope chain is in hand); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand; refused with two or more scopes in hand side by side or none in hand.
- **Refuses**:
  - no scope named and none or several in hand: `refused: scope park: 2 scopes are in hand side by side (<a>, <b>); name the scope to park` or `refused: scope park: no scope is in hand; name the scope to park (ctx unit load <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope waiting, concluded, or dropped: `refused: scope park: <scope> is <waiting|concluded|dropped>; only a scope in hand parks` (`ERR_INVALID_TRANSITION`).
  - scope does not exist: `refused: scope park: <scope> names nothing; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  parked <scope>: it is waiting again, not finished
    its line will read: <objective>[; next: <its first unticked plan line>][; 1 note|N notes]
  next: carry on in what is in hand
  ```
  pinned (replay scenario 2 step 19):
  ```
  parked credit-notes: it is waiting again, not finished
    its line will read: Decide whether credit notes share the invoice counter
  next: carry on in what is in hand
  ```
  pinned with a next plan line (replay scenario 7 step 20; ruling of 2026-12-28: the objective first, then `; next:`):
  ```
  parked left-hand: it is waiting again, not finished
    its line will read: Left hand drills; next: bars 1 to 16 at 72 bpm three days running
  next: carry on in what is in hand
  ```
  pinned with a next plan line and notes (ruling of 2026-12-28):
  ```
  parked find-the-drop: it is waiting again, not finished
    its line will read: Find where the city is lost; next: copy city into the contact; 2 notes
  next: carry on in what is in hand
  ```
- **Takes the place of**: none (today an in-progress task could only complete or drop; park is the new mark for a scope in hand made waiting again).
- **Ruling or named choice**: draft SCOPE park; A35 names (park); replay scenario 2 step 19, scenario 7 step 20; A40 stamp flag (question 41); ruling of 2026-12-28 (a waiting scope's line shows its objective always, its next open plan line, and how many notes in front are about it).

#### ctx unit scope conclude

- **Usage**: `ctx unit scope conclude <unit> [<scope>] --outcome="..." [--met="..."] [--digests=<address>...] [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit scope conclude invoice-numbers --outcome='Numbers are given at sending; drafts carry none'`
- **Requires**: `--outcome` non-empty; the scope named, or filled in when one scope chain is in hand; `--met` required where the scope has criteria (the criteria shown met); `--digests` old entries the outcome digests (optional); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect. A lane is never concluded (a lane has no status, no conclude, and no reopen); a scope's conclusion is its own.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more scopes in hand side by side or none.
- **Refuses**:
  - missing outcome: `refused: scope conclude: outcome is required; say what the scope ended with (--outcome="...")` (`ERR_INVALID_ARGUMENT`).
  - criteria present and no `--met`: `refused: scope conclude: the scope has criteria; show them met (--met="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope conclude: no scope is in hand; name the scope (ctx unit scope conclude <unit> <scope>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope conclude: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope conclude <unit> <scope>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope conclude: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - open wait about the scope: `refused: scope <scope> has an open wait <id>; let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)` (`ERR_INVALID_TRANSITION`).
  - open part: `refused: scope conclude: scope <scope> has open parts <names>; conclude or drop each, or say it is part of something else (ctx unit scope update <address> --part=part_of --set=none --changed="...")` (`ERR_INVALID_TRANSITION`); the joined command carries the prefix `refused, nothing landed:`, pinned from replay scenario 2 step 21: `refused, nothing landed: scope numbering-scheme has open parts credit-notes; conclude or drop each, or say it is part of something else (ctx unit scope update unit#invoice-numbers/scope/credit-notes --part=part_of --set=none --changed="...")`.
  - `--digests` names nothing: reference check (`ERR_ENTITY_NOT_FOUND`, see section 3).
  - already concluded or dropped: `refused: scope conclude: <scope> is <concluded|dropped>; reopen it first (ctx unit scope reopen)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  concluded <scope>[ (filled in: the scope in hand)]: <outcome>
    criteria shown met: <met>
    notes that leave the front with it, lost to later agents unless carried in the outcome or a finding:
      <n>: <text>
    findings settled in it: <NAMES>
    plan lines not ticked: <numbers and lines>
    digested by the outcome: <addresses>
    the work goes on in <parent scope>
  next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)
  ```
  pinned (replay scenario 2 step 7):
  ```
  concluded when-a-number-is-given (filled in: the scope in hand): Numbers are given at sending; drafts carry none
    findings settled in it: NUMBER_AT_SENDING
    the work goes on in numbering-scheme
  next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)
  ```
  Gates are not stored facts: a conclusion no longer lists gates left open (gates and the human's yes are a step's own words and the laws, A40); the rhythm's steps left unstamped stay in the rhythm and its stamp. A valid `--rhythm` adds the stamp's next-gate line.
- **Takes the place of**: `ctx unit task complete` (today's completion receipt and closing entry go; a conclusion is the last look).
- **Ruling or named choice**: draft SCOPE conclude; ruling N (conclude lists plan lines not ticked and refuses nothing); human ruling of 2026-12-25 (A40): gates and the human's yes are a step's own words and the laws, nothing stored; the flags `--gate` and `--yes` leave every act; the lane has no conclude; replay scenarios 1, 2, 3, 6; `--lane` leaves scope conclude; A40 stamp flag (question 41).

#### ctx unit scope drop

- **Usage**: `ctx unit scope drop <unit> [<scope>] --why="..." [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit scope drop signup-city unsubscribe-name --why='the human files it later'`
- **Requires**: `--why` non-empty; the scope named or filled in when one scope chain is in hand; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand (filled in said); refused with two or more in hand side by side or none.
- **Refuses**:
  - missing why: `refused: scope drop: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope drop: no scope is in hand; name the scope (ctx unit scope drop <unit> <scope>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope drop: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope drop <unit> <scope>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope drop: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - open wait: `refused: scope drop: <scope> has an open wait <id>; let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)` (`ERR_INVALID_TRANSITION`); open part: `refused: scope drop: <scope> has open parts <names>; conclude or drop each first (ctx unit scope conclude, ctx unit scope drop)` (`ERR_INVALID_TRANSITION`), per ruling N (drop is refused over an open wait or part as conclude is).
  - already concluded or dropped: `refused: scope drop: <scope> is <concluded|dropped>; nothing to drop` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  dropped scope <scope>[ (filled in: the scope in hand)]: <why>
    its address still answers, dropped and why
  next: carry on in what is in hand
  ```
  pinned (replay scenario 1 step 11):
  ```
  dropped scope unsubscribe-name: the human files it later
    its address still answers, dropped and why
  next: carry on in what is in hand
  ```
- **Takes the place of**: `ctx unit task drop`.
- **Ruling or named choice**: draft SCOPE drop; ruling N (drop refused over an open wait or part); one address still answers; A40 (nothing in a unit is removed, a scope is dropped with its why); A40 stamp flag (question 41).

#### ctx unit scope reopen

- **Usage**: `ctx unit scope reopen <unit> [<scope>] (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit scope reopen garden-sensors solar-power --changed='dropped in December to pause for the winter; the human picks it up now'`
- **Requires**: the scope concluded or dropped (named, or filled in when one scope chain is in hand); exactly one of `--changed` or `--wrong` with why; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying so; refused with two or more side by side or none.
- **Refuses**:
  - neither or both reasons: `refused: scope reopen: say whether it changed or was wrong, with why (--changed="..." or --wrong="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope reopen: no scope is in hand; name the scope (ctx unit scope reopen <unit> <scope>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope reopen: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope reopen <unit> <scope>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope reopen: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope waiting or in hand: `refused: scope reopen: <scope> is <waiting|in hand>; only a concluded or dropped scope reopens` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  reopened <scope>[ (filled in: the scope in hand)], <changed|it was wrong>: <why>
    it is waiting; its <outcome|drop> stays in its history
    notes back in front with it: <notes>
  next: it comes in hand when work lands in it, or by ctx unit scope turn-to
  ```
  pinned (replay scenario 6 step 15):
  ```
  reopened solar-power, changed: dropped in December to pause for the winter; the human picks it up now
    it is waiting; its drop stays in its history
  next: it comes in hand when work lands in it, or by ctx unit scope turn-to
  ```
  pinned wrong with notes back (replay scenario 4 step 11):
  ```
  reopened leave-policy, it was wrong: concluded too early: parental leave is missing
    it is waiting; its outcome stays in its history
    notes back in front with it: n6, n8
  next: it comes in hand when work lands in it, or by ctx unit scope turn-to
  ```
  A scope reopened reads in `ctx unit events <unit>` as `reopened unit#<unit>/scope/<name>, changed: <why>` (or `it was wrong: <why>`), never as an update of its status.
- **Takes the place of**: `ctx unit task reopen`.
- **Ruling or named choice**: draft SCOPE reopen; findings CORRECTIONS_AS_SETTLED (changed or wrong); MCHECK answer sixteen (a reopened scope lands `waiting`, ctx turning it in hand when work lands in it; today's done-task reopen alias lands it waiting too); replay scenarios 4 and 6; A40 stamp flag (question 41).

#### ctx unit scope update

- **Usage**: `ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: part_of) [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit scope update team-handbook leave-policy --part=objective --set='Write the leave section for freelancers too' --changed='the human: freelancers get leave too'`
- **Requires**: the scope named as the optional operand or filled in when one scope chain is in hand; one labelled `--part` among the scope's fields that state what is true now: `objective`, `criteria`, `description`, `details`, `plan` with `--line=<N>` (the line's text by `--replace`/`--add`/`--set`, the line's tick by `--set=ticked|unticked`), `outcome` (only when the stored status is `concluded`), `dropped_why` (only when the stored status is `dropped`), `part_of` (`--set=<scope|none>`), `refs` (`--set=<address>[,<address>...]|none`, `--add=<address>`, or `--replace=<address>` with `--with=<address>`), `title`; exactly one of the three granular forms: an exact stretch replaced (`--replace` with `--with`), text added at the end (`--add`), or one labelled part set whole (`--set`); exactly one of `--changed="<why>"` or `--wrong="<why>"`; text parts (`objective`, `criteria`, `description`, `details`, `plan` line text, `outcome`, `dropped_why`, `title`) take `--replace`/`--with`, `--add`, or `--set=<text>`, connections and references (`part_of`, `refs`) take `--set=<value>`, and `refs` also takes `--add=<address>` (one address) or `--replace=<address> --with=<address>` (one held address by another), each address checked as a reference; `--set`, `--add`, and `--replace` keep each address once in first-seen order and an equal add or replace answers unchanged, and an old address `--replace` does not hold refuses; `part_of` takes `--set` alone and refuses `--add` and `--replace`; `part_of` that would form a ring (the scope itself or one of its own parts) refuses naming the chain; an equal update lands nothing, writes no trace and moves no mark, and answers unchanged whatever `--changed` or `--wrong` says; every reference-valued part refuses a reference to nothing in the core's own decision; a plan line's tick is taken back by this update (`--part=plan --line=<N> --set=unticked`, master answer smaller; question 23); `plan tick` on an already ticked line still answers rc 0 saying it is ticked already; a concluded or dropped scope takes the same parts without reopening, its status moving only by its own acts (MCHECK answer six), except that `outcome` is refused on any scope not concluded and `dropped_why` on any scope not dropped, each naming the act that sets it (round two E, dbd2c5a8); one update on a waiting scope does not turn it in hand, while the update that takes a plan line's tick back follows the plan edit's turning rule (provisional: question 48); into a closed unit only `--wrong` is accepted (CORR verdict 11; not provisional); `--rhythm` optional stamp (question 41).
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more side by side or none in hand.
- **Refuses**:
  - missing or unknown part, malformed or conflicting form, or neither or both reasons: `refused: scope update: <problem>; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope update: no scope is in hand; name the scope (ctx unit scope update <unit> <scope> --part=... )` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope update: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope update <unit> <scope> --part=... )` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope update: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - a line number that is not a line: `refused: scope update: line <N> is not in the plan of <scope>; see it in ctx unit load <unit>` (`ERR_INVALID_ARGUMENT`).
  - a new connection (`--part=part_of`) names nothing: `refused: scope update: <value> names nothing in unit <unit>; check the scope or set none (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3); a `--part=refs` address given by `--set`, `--add`, or `--replace` with `--with` names nothing: `refused: scope update: <address> names nothing; check the address or drop it (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3); a `--part=refs` `--replace` old address not held: `refused: scope update: the text to replace is not in refs of <address>; read it whole (ctx unit get <address>)` (`ERR_INVALID_ARGUMENT`).
  - a set-only part given `--add` or `--replace`: `refused: scope update: part_of takes --set alone; give one part and one form (--set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - a ring: `refused: scope update: part_of would form a ring: <scope> > <child> > <scope>; give another parent or none (--set=<scope>|none)` (`ERR_INVALID_ARGUMENT`); a scope part of itself prints `<scope> > <scope>`.
  - `--replace` text not found in the part: `refused: scope update: the text to replace is not in <part> of <address>; read it whole (ctx unit get <address>)` (`ERR_INVALID_ARGUMENT`).
  - into a closed unit with `--changed`: `refused: scope update: unit <unit> is closed; only it was wrong may be said (--wrong="...")` (`ERR_INVALID_TRANSITION`).
  - `--part=outcome` on a scope whose stored status is not `concluded`: `refused: scope update: an outcome is set only when a scope is concluded; conclude the scope (ctx unit scope conclude <unit> <scope> --outcome="...")` (`ERR_INVALID_TRANSITION`); `--part=dropped_why` on a scope whose stored status is not `dropped`: `refused: scope update: a drop reason is set only when a scope is dropped; drop the scope (ctx unit scope drop <unit> <scope> --why="...")` (`ERR_INVALID_TRANSITION`) (round two E, dbd2c5a8).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  updated <address>, part <part>: <changed: <why> | it was wrong: <why>>
    before: <old>
    now: <new>
    the trace keeps the whole piece as it stood
    what refers to it: <addresses>      (omitted when nothing refers to it)
  next: carry on
  ```
  pinned objective set (adapted from the replay's task update, replay scenario 4):
  `ctx unit scope update team-handbook leave-policy --part=objective --set='Write the leave section for freelancers too' --changed='the human: freelancers get leave too'`
  ```
  updated unit#team-handbook/scope/leave-policy, part objective: changed: the human: freelancers get leave too
    before: Write the leave section
    now: Write the leave section for freelancers too
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  pinned a plan line's tick taken back (master answer smaller; question 23):
  `ctx unit scope update unit#signup-city/scope/find-the-drop --part=plan --line=2 --set=unticked --wrong='the line was ticked by mistake'`
  ```
  updated unit#signup-city/scope/find-the-drop, part plan: it was wrong: the line was ticked by mistake
    before: [x] copy city into the contact
    now: [ ] copy city into the contact
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  The answer's `what refers to it` line lists the addresses `ctx unit refers` reads for the changed address, omitted when nothing refers to it; no load line follows a referrer and no act says looked. An equal update answers `unchanged <address>, part <part>: nothing changes`, the before and now lines, the referrers line when any, and `next: carry on`, with no trace line and no version or mark move.
- **Takes the place of**: `ctx unit task update` (quiet alias in 2.1); today's same-word task fields change through this act, with changed or wrong not said on the alias.
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): each kind has its own update, scope update taking the place of task update, saying changed or wrong with its why and taking one labelled part, an exact stretch, or text added at the end; the answer lists what refers to it; draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW; findings CORRECTIONS_AS_SETTLED; task build-the-record-as-pieces part 3; A35 names; ruling K; master answer smaller (a line ticked twice answers rc 0; a tick is taken back by scope update, question 23); MCHECK answer six (concluded and dropped scopes take the same parts without reopening); the closed unit only-wrong rule stands on CORR verdict 11 and is not provisional (MASTER check 17); the part list and whether an update turns a waiting scope are this table's choices (questions 9, 20, 47, 48).

#### ctx unit plan add

- **Usage**: `ctx unit plan add <unit> [<scope>] --line="..."... [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit plan add invoice-numbers numbering-scheme --line='write the counter and its test'`
- **Requires**: at least one `--line`; the scope named as the optional operand, or filled in when one scope chain is in hand; a plan line is a step of the scope, a step that needs its own objective and outcome is a scope begun for later instead (the agent's choice, a wrong one losing nothing); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more side by side or none in hand.
- **Refuses**:
  - no `--line`: `refused: plan add: a line is required; say what is left (--line="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: plan add: no scope is in hand; name the scope (ctx unit plan add <unit> <scope> --line="...")` (`ERR_INVALID_TRANSITION`); several side by side: `refused: plan add: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit plan add <unit> <scope> --line="...")` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: plan add: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope concluded or dropped: `refused: plan add: <scope> is <concluded|dropped>; reopen it first (ctx unit scope reopen)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  plan of <scope>[ (filled in: the scope in hand)]: <N> line(s) added
    <scope> is in hand now (ctx turned to it: work landed in it)      (where the scope was waiting)
    1. [ ] <line>
    2. [ ] <line>
  next: tick a line when its step is done (ctx unit plan tick <unit> --line=N)
  ```
  pinned (replay scenario 2 step 13):
  ```
  plan of numbering-scheme: 1 line added
    1. [ ] write the counter and its test
  next: tick a line when its step is done (ctx unit plan tick invoice-numbers --line=N)
  ```
  When the scope is waiting, the plan edit is work landing in it and ctx turns it in hand first (ruling D list); the answer carries the in-hand line pinned once as `old-invoices is in hand now (ctx turned to it: work landed in it)` (replay scenario 2 step 12's line shape, there played for a wait, which the ruling declined to turn a scope in hand).
- **Takes the place of**: none (the stands note, gone; the plan carries what is left).
- **Ruling or named choice**: draft SCOPE plan add and plan tick; finding TASK_CARRIES_ITS_STANDING part LATER AT A35; replay scenario 2 step 13, scenario 7 step 17; the plan's edits take their scope as the optional operand every other scope act takes, `ctx unit plan add <unit> [<scope>] --line=...` (master answer five; question 1); turning a waiting scope in hand is question 28; A40 stamp flag (question 41).

#### ctx unit plan tick

- **Usage**: `ctx unit plan tick <unit> [<scope>] --line=<N>[,<N>...] [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit plan tick signup-city --line=1,2`
- **Requires**: `--line` one or more line numbers of the scope's plan; the scope named as the optional operand, or filled in when one scope chain is in hand; the line exists; a line already ticked is not refused: it answers rc 0 saying it is ticked already, nothing changes, and a mistaken tick is taken back by the scope's update (`ctx unit scope update --part=plan --line=<N> --set=unticked`; master answer smaller; question 23); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more side by side or none.
- **Refuses**:
  - missing `--line`: `refused: plan tick: a line number is required; say which line (--line=<N>)` (`ERR_INVALID_ARGUMENT`).
  - a number that is not a line: `refused: plan tick: line <N> is not in the plan of <scope>; see it in ctx unit load <unit>` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: plan tick: no scope is in hand; name the scope (ctx unit plan tick <unit> <scope> --line=<N>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: plan tick: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit plan tick <unit> <scope> --line=<N>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: plan tick: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope concluded or dropped: `refused: plan tick: <scope> is <concluded|dropped>; reopen it first (ctx unit scope reopen)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  plan of <scope>[ (filled in: the scope in hand)]: ticked <numbers>
    <scope> is in hand now (ctx turned to it: work landed in it)      (where the scope was waiting)
    1. [x] <line>
    2. [ ] <line>
  next: the next line: <line>   |   every line is ticked; conclude when the criteria are met (ctx unit scope conclude)
  ```
  pinned (replay scenario 1 step 7):
  ```
  plan of find-the-drop (filled in: the scope in hand): ticked 1, 2
    1. [x] find where the city is dropped
    2. [x] copy city into the contact
    3. [ ] test the welcome mail with a city and with none
  next: the next line: test the welcome mail with a city and with none
  ```
  pinned a line ticked twice (master answer smaller, question 23), rc 0:
  `ctx unit plan tick signup-city find-the-drop --line=1`
  ```
  line 1 of find-the-drop is ticked already; nothing changes
  ```
  When the scope is waiting, the plan edit is work landing in it and ctx turns it in hand first (ruling D list); the answer carries the in-hand line pinned in plan add above. A mistaken tick is taken back by the scope's update (`--part=plan --line=<N> --set=unticked`).
- **Takes the place of**: none (replaces saying where the scope stands; the stands note and its act are gone).
- **Ruling or named choice**: draft SCOPE plan tick; findings TASK_CARRIES_ITS_STANDING and UNIT_VERBS_AS_SETTLED parts LATER AT A35; replay scenario 1 step 7; master answer smaller (a line ticked twice answers rc 0 saying it is ticked already, nothing refused; the scope's update takes a line's tick as it takes its text; question 23); master answer five (the scope as the optional operand; question 1); turning a waiting scope in hand is question 28; A40 stamp flag (question 41).

### 1.2 Notes, waits, findings

#### ctx unit note add

- **Usage**: `ctx unit note add <unit> --what="..." [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<unit#<unit>/note/<note>>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit note add signup-city --what='The form posts city, but the subscribe handler copies only name and email into the contact record' --about=find-the-drop`
- **Requires**: `--what` non-empty; `--said-by` optional, `human` for the person in the conversation, a name only for someone outside; `--about` optional, no scope named means about no scope (nothing is assumed, ruling of 2026-12-13); `--puts-right` a note address in the same unit; `--ref` optional full address (grounding); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none (`--about` is never filled from where the agent stands; a note is about no scope unless the agent named a scope).
- **Refuses**:
  - missing or empty `--what`: `refused: note add: what was said or seen is required (--what="...")` (`ERR_INVALID_ARGUMENT`).
  - `--about` scope names nothing: `refused: note add: <scope> names nothing in unit <unit>; check the scope or name none (--about=none)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--puts-right` names nothing or a note of another unit: `refused: note add: <address> names nothing; check the note or drop the flag (--puts-right)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - `--ref` names nothing: `refused: note add: <address> names nothing; check the address or drop the flag (--ref)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  noted <id>, about <scope>[, <scope>...]
    it leaves the front when <scope> concludes
    it leaves the front when the last of <scopes> concludes
    about no scope it stays in front until a finding digests it or you let it go
    counted on the line of <scope>, waiting; it shows in full once the scope is in hand
    it puts right <note>, which leaves the front marked put right
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  ```
  pinned (replay scenario 1 step 3):
  ```
  noted n1, about find-the-drop
    it leaves the front when find-the-drop concludes
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  ```
  pinned about no scope (replay scenario 7 step 4):
  ```
  noted n1, about no scope
    about no scope it stays in front until a finding digests it or you let it go
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  ```
  pinned about several (replay scenario 2 step 11):
  ```
  noted n3, about numbering-scheme, old-invoices
    it leaves the front when the last of numbering-scheme, old-invoices concludes
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  ```
  pinned puts-right (replay scenario 4 step 4):
  ```
  noted n8, about leave-policy
    it leaves the front when leave-policy concludes
    it puts right n2, which leaves the front marked put right
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  ```
  pinned about a waiting scope (ruling of 2026-12-28; one line per waiting scope it is about):
  ```
  noted n4, about unsubscribe-name
    it leaves the front when unsubscribe-name concludes
    counted on the line of unsubscribe-name, waiting; it shows in full once the scope is in hand
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  ```
  A note into another unit names that unit as the operand; the load of that unit shows it as a note about its scope with nothing marking it new (ruling on no writer; section 4). A valid `--rhythm` adds the stamp's next-gate line.
- **Takes the place of**: `ctx unit record` (a journal event; and per ruling F, today's record answers as a note about no scope).
- **Ruling or named choice**: draft NOTE add; A35 names; ruling of 2026-12-13 (nothing assumed about a note's scope); finding JOURNAL_BECOMES_NOTES_AND_WAITS; merged-list part N default and replay question 7 (a note that puts another right takes its about unless it names its own); replay scenarios 1, 2, 4, 7; `--ref` optional grounding is this table's choice (question 11); a note's stored status is `in_front` at birth (cross-pass decision; unit-containers NC14); A40 stamp flag (question 41).

#### ctx unit note let-go

- **Usage**: `ctx unit note let-go <unit> <note|address> --why="..." [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit note let-go garden-sensors unit#garden-sensors/entry/2026-10-09-handoff-a2 --why='a handoff of the old kind; its state is in the scopes now'`
- **Requires**: `--why` non-empty; the note or old entry (a bare `n2` or a full address); a note can be let go whatever it is about, so its `--about` may name an open scope or none (human ruling of 2026-12-25, A40); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: note let-go: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - address names nothing: `refused: note let-go: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  let go <id>: <why>
    it leaves the front; its address still answers
  next: carry on
  ```
  pinned for an old entry (replay scenario 6 step 6):
  ```
  let go old entry 2026-10-09-handoff-a2: a handoff of the old kind; its state is in the scopes now
    it leaves the front; its address still answers
  next: carry on
  ```
  pinned for a note about no scope (replay scenario 7 step 14):
  ```
  let go n1: the human: a bad day; the week after went well
    it leaves the front; its address still answers
  next: carry on
  ```
- **Takes the place of**: `ctx unit record --closes` / `ctx unit entry closure` (letting a thing leave the front); before the change a journal entry closed only by a later closing entry.
- **Ruling or named choice**: draft NOTE let go; findings SCENARIOS_OF_THE_VERBS_PLAYED and UNIT_VERBS_AS_SETTLED (let go also takes an old entry); human ruling of 2026-12-25 (A40): nothing in a unit is ever removed, a note is let go with its why and can be let go whatever it is about (the old refusal of a note about an open scope is gone); replay scenarios 6 and 7; A40 stamp flag (question 41).

#### ctx unit note update

- **Usage**: `ctx unit note update <unit> <note|address> --part=about --set=<scope>[,<scope>...]|none (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: about) [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit note update unit#team-handbook/note/n4 --part=about --set=remote-days --changed='the remote work section now has a scope of its own; the note is about remote work'`
- **Requires**: the note in the unit (a bare id or a full address); `--part=about` only (a note's text never changes; only what it is about is updated); `--set` one or more scopes or `none`, each scope checked in the core's own decision; `about` takes `--set` alone and refuses `--add` and `--replace` naming `--set` alone; an equal update lands nothing, writes no trace and moves no mark, and answers unchanged whatever `--changed` or `--wrong` says; exactly one of `--changed="<why>"` or `--wrong="<why>"`; into a closed unit only `--wrong` is accepted; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none.
- **Refuses**:
  - missing or unknown part, or neither or both reasons: `refused: note update: <problem>; give --part=about with --set and --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - a set-only part given `--add` or `--replace`: `refused: note update: about takes --set alone; give --part=about with --set and --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - note names nothing: `refused: note update: <note> names nothing in unit <unit>; check the note (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - about scope names nothing: `refused: note update: <scope> names nothing in unit <unit>; check the scope or set none (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - changing the text: `refused: note update: a note's text never changes; put a new note right in its place (ctx unit note add --puts-right=<note>)` (`ERR_INVALID_TRANSITION`).
  - into a closed unit with `--changed`: `refused: note update: unit <unit> is closed; only it was wrong may be said (--wrong="...")` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  updated unit#<unit>/note/<id>, part about: <changed: <why> | it was wrong: <why>>
    before: <scopes | no scope>
    now: <scopes | no scope>
    the trace keeps the whole piece as it stood
    what refers to it: <addresses>      (omitted when nothing refers to it)
    note <id> is now about <scope>; it leaves the front when <scope> concludes
  next: carry on
  ```
  pinned about corrected (replay scenario 4 step 7):
  ```
  updated unit#team-handbook/note/n4, part about: changed: the remote work section now has a scope of its own; the note is about remote work
    before: no scope
    now: remote-days
    the trace keeps the whole piece as it stood
    note n4 is now about remote-days; it leaves the front when remote-days concludes
  next: carry on
  ```
  The answer says whether the note stays in front and when it leaves when its about changes; its `what refers to it` line is omitted when nothing refers to it; no load line follows a referrer. An equal update answers `unchanged unit#<unit>/note/<id>, part about: nothing changes`, the before and now lines, the referrers line when any, and `next: carry on`, with no trace line and no version or mark move.
- **Takes the place of**: none (the updating part of the generic correcting act, not built; no today verb updates a note's about).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): each kind has its own update; a note's update takes only what the note is about since its text never changes, saying changed or wrong with its why; the answer lists what refers to it; draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW; findings CORRECTIONS_AS_SETTLED; `--part=about` only, and refs staying grounding lines set at note add rather than an update part, is this table's choice (question 49).

#### ctx unit wait on

- **Usage**: `ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none [--child=<lane>] [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit wait on signup-city --on=human --for='whether city becomes a required field on the form' --about=find-the-drop`
- **Requires**: `--on` (the person in the conversation is `human`; a name only for someone outside), `--for` (what is awaited), and `--about` all required outright: one scope, several, or `none`; the command refuses without `--about`; `--child=<lane>` optional, naming a lane of the unit whose wait this is, the resend wait for a lane sent out again (a delegate leaves the first wait on its child); the wait's `child` field is set to the lane's address `unit#<unit>/lane/<lane>` in the same write; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none; `--about` is never filled.
- **Refuses**:
  - missing `--on`: `refused: wait on: whom it waits on is required; name the person or human (--on=human|<name>)` (`ERR_INVALID_ARGUMENT`).
  - missing `--for`: `refused: wait on: what is awaited is required; say what for (--for="...")` (`ERR_INVALID_ARGUMENT`).
  - missing `--about`: `refused: wait on: what it is about is required; name one scope, several, or none (--about=<scope>|none)` (`ERR_INVALID_ARGUMENT`).
  - `--about` scope names nothing: `refused: wait on: <scope> names nothing in unit <unit>; check the scope or name none (--about=none)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--child` lane names nothing: `refused: wait on: lane <lane> names nothing in unit <unit>; check the lane (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  waiting <id> on <on>, for <for>
    about <scope>[, <scope>...]
    it blocks concluding <scope> until it arrives or is let go
    about no scope
    it blocks only the unit's close
  next: when it comes, ctx unit wait arrived <unit> <id> --what=... (or with the finding it rules, in the same command)
  ```
  pinned (replay scenario 1 step 6):
  ```
  waiting w1 on human, for whether city becomes a required field on the form
    about find-the-drop
    it blocks concluding find-the-drop until it arrives or is let go
  next: when it comes, ctx unit wait arrived signup-city w1 --what=... (or with the finding it rules, in the same command)
  ```
  pinned about none (replay scenario 7 step 6):
  ```
  waiting w2 on Okan, for a lesson date in January
    about no scope
    it blocks only the unit's close
  next: when it comes, ctx unit wait arrived piano-at-forty w2 --what=... (or with the finding it rules, in the same command)
  ```
  No `is in hand now` line: a wait about a scope does not turn it in hand (ruling D at A35, section 4; the replay's line at scenario 2 step 12 is removed).
- **Takes the place of**: `ctx unit record --thread` (a THREAD entry).
- **Ruling or named choice**: draft WAIT on; finding UNIT_VERBS_AS_SETTLED (what a wait is about, one scope, several, or none; blocked conclusions; a wait always says what it is about); human ruling of 2026-12-25 (A40): a lane sent out again gets a new wait by the ordinary `ctx unit wait on`, the resend wait naming the lane in `--child=<lane>`, ruled 2026-12-26 (RULED26 ruling four; question 52); finding SCENARIOS_OF_THE_VERBS_PLAYED (on whom: the person is human); ruling on the replay's two (a wait does not turn a scope in hand); replay scenarios 1 and 7; A40 stamp flag (question 41).

#### ctx unit wait arrived

- **Usage**: `ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit wait arrived invoice-numbers w1 --what='Selin: issued numbers never change; the 2025 invoices keep their numbers'`
- **Requires**: `<wait>` an open wait of the unit; what came either as `--what` (non-empty) or as a finding settled in the same command (one of the two required; a ruling is said once, the wait pointing at the finding); `--read-at` optional address where what came is read: when omitted it is filled in, to the finding's address when a finding rides in the same command, else the wait's own address, and the answer always says where it is read; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `--read-at` when omitted: the finding's address when a finding rides in the same command (the answer saying `the ruling, read at the finding <NAME>`), else the wait's own address (the answer saying `read at <address>`).
- **Refuses**:
  - neither `--what` nor a finding settle in the same command: `refused: wait arrived: say what came (--what="...") or settle the finding it rules in the same command (ctx unit finding settle)` (`ERR_INVALID_ARGUMENT`).
  - empty `--what`: `refused: wait arrived: what came is empty; say what came (--what="...")` (`ERR_INVALID_ARGUMENT`).
  - wait names nothing: `refused: wait arrived: <wait> names nothing in unit <unit>; check the wait (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - wait already closed: `refused: wait arrived: <wait> is not an open wait of unit <unit>; nothing to arrive on` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - `--read-at` names nothing: `refused: wait arrived: <address> names nothing; check the address or drop the flag (--read-at)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  arrived on <wait> (on <on>): <what>
    closed for every scope it was about: <scopes|no scope>
    read at <address>      (the wait's own address when plain, the finding's address when a finding rides; --read-at sets it)
  next: if what came rules something, settle it; if it changes what is left, edit the plan
  ```
  A plain arrival ends with the hint to settle or edit the plan; a joined arrival whose finding rode in the same command ends `next: carry on` and carries no settle hint.
  pinned plain (replay scenario 2 step 16; the read-at line follows question 12's fill rule):
  ```
  arrived on w1 (on Selin): Selin: issued numbers never change; the 2025 invoices keep their numbers
    closed for every scope it was about: old-invoices
    read at unit#invoice-numbers/wait/w1
  next: if what came rules something, settle it; if it changes what is left, edit the plan
  ```
  pinned with `--read-at`:
  `ctx unit wait arrived invoice-numbers w1 --what='Selin: issued numbers never change; the 2025 invoices keep their numbers' --read-at=unit#invoice-numbers/note/n3`
  ```
  arrived on w1 (on Selin): Selin: issued numbers never change; the 2025 invoices keep their numbers
    closed for every scope it was about: old-invoices
    read at unit#invoice-numbers/note/n3
  next: if what came rules something, settle it; if it changes what is left, edit the plan
  ```
  pinned riding a finding (replay scenario 1 step 8):
  `ctx unit wait arrived signup-city w1 + finding settle signup-city CITY_OPTIONAL --statement='City stays optional on the signup form; the welcome mail greets without a city when it is empty' --reason='the human: many readers skip it' --said-by=human`
  ```
  arrived on w1 (on human): the ruling, read at the finding CITY_OPTIONAL
    closed for every scope it was about: find-the-drop
  next: carry on
  settled CITY_OPTIONAL: City stays optional on the signup form; the welcome mail greets without a city when it is empty
    settled in find-the-drop (filled in: the scope in hand)
    there are also these, live notes about find-the-drop; they stay unless you judge they are carried:
      n1: The form posts city, but the subscribe handler copies only name and email into the contact
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  2 acts landed as one write
  ```
- **Takes the place of**: `ctx unit record --closes` / a later entry answering a thread (today no arrival verb).
- **Ruling or named choice**: draft WAIT arrived; ruling N (an arrival says what came or rides a finding); replay scenarios 1, 2, 7; the two-act `+` form lands whole or not at all; A40 stamp flag (question 41).

#### ctx unit wait let-go

- **Usage**: `ctx unit wait let-go <unit> <wait> --why="..." [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit wait let-go piano-at-forty w2 --why='Okan is away all January; practice alone until February'`
- **Requires**: `--why` non-empty; the wait open; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: wait let-go: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - wait names nothing: `refused: wait let-go: <wait> names nothing in unit <unit>; check the wait (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - wait already closed: `refused: wait let-go: <wait> is not an open wait of unit <unit>; nothing to let go` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  let go <wait> (on <on>): <why>
    closed for every scope it was about: <scopes|no scope>
  next: carry on
  ```
  pinned (replay scenario 7 step 11):
  ```
  let go w2 (on Okan): Okan is away all January; practice alone until February
    closed for every scope it was about: no scope
  next: carry on
  ```
- **Takes the place of**: closing a THREAD entry in the journal (`ctx unit record --closes`).
- **Ruling or named choice**: draft WAIT let go; finding UNIT_VERBS_AS_SETTLED (one arrival or letting it go closes it for all); human ruling of 2026-12-25 (A40): nothing in a unit is removed, a wait is let go with its why; A40 stamp flag (question 41).

#### ctx unit wait update

- **Usage**: `ctx unit wait update <unit> <wait> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: on, about, read_at, finding) [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit wait update signup-city w1 --part=for --replace='whether city becomes a required field on the form' --with='whether city becomes a required field on the signup and checkout forms' --changed='the checkout form now carries city too'`
- **Requires**: the wait in the unit; one labelled `--part` among `on` (`--set=human|<name>`), `for`, `about` (`--set=<scope>[,<scope>...]|none`), `what`, `read_at` (`--set=<address>`), `finding` (`--set=<finding address>`), `why`; `status` is not a part (arrived and let-go own it); `child` is never a part; exactly one of the three granular forms: an exact stretch replaced (`--replace` with `--with`), text added at the end (`--add`), or one labelled part set whole (`--set`); text parts (`for`, `what`, `why`) take `--replace`/`--with`, `--add`, or `--set=<text>`, connections and references (`on`, `about`, `read_at`, `finding`) take `--set=<value>`, refuse `--add` and `--replace` naming `--set` alone, and every reference-valued part refuses a reference to nothing in the core's own decision; an equal update lands nothing, writes no trace and moves no mark, and answers unchanged whatever `--changed` or `--wrong` says; exactly one of `--changed="<why>"` or `--wrong="<why>"`; a closed wait stays closed and its fields remain correctable with a trace (provisional: question 50); into a closed unit only `--wrong` is accepted; `--rhythm` optional stamp (question 41).
- **Fills in**: none.
- **Refuses**:
  - missing or unknown part, malformed or conflicting form, or neither or both reasons: `refused: wait update: <problem>; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - wait names nothing: `refused: wait update: <wait> names nothing in unit <unit>; check the wait (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - a new connection (`--part=about`) names nothing: `refused: wait update: <value> names nothing in unit <unit>; check the scope or set none (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3); a `--part=read_at` or `--part=finding` address names nothing: `refused: wait update: <address> names nothing; check the address or drop it (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - a set-only part given `--add` or `--replace`: `refused: wait update: <part> takes --set alone; give one part and one form (--set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`), for `on`, `about`, `read_at`, and `finding`.
  - `--replace` text not found in the part: `refused: wait update: the text to replace is not in <part> of <address>; read it whole (ctx unit get <address>)` (`ERR_INVALID_ARGUMENT`).
  - into a closed unit with `--changed`: `refused: wait update: unit <unit> is closed; only it was wrong may be said (--wrong="...")` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  updated <address>, part <part>: <changed: <why> | it was wrong: <why>>
    before: <old>
    now: <new>
    the trace keeps the whole piece as it stood
    what refers to it: <addresses>      (omitted when nothing refers to it)
  next: carry on
  ```
  pinned the text of what is awaited changed:
  `ctx unit wait update signup-city w1 --part=for --replace='whether city becomes a required field on the form' --with='whether city becomes a required field on the signup and checkout forms' --changed='the checkout form now carries city too'`
  ```
  updated unit#signup-city/wait/w1, part for: changed: the checkout form now carries city too
    before: whether city becomes a required field on the form
    now: whether city becomes a required field on the signup and checkout forms
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  The answer's `what refers to it` line lists the addresses `ctx unit refers` reads, omitted when nothing refers to it; no load line follows a referrer. An equal update answers `unchanged <address>, part <part>: nothing changes`, the before and now lines, the referrers line when any, and `next: carry on`, with no trace line and no version or mark move.
- **Takes the place of**: none (the updating part of the generic correcting act, not built; no today verb updates a wait).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): each kind has its own update, wait update saying changed or wrong with its why and taking one labelled part, an exact stretch, or text added at the end; the answer lists what refers to it; draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW; findings CORRECTIONS_AS_SETTLED; the part list, the closed wait's fields staying correctable, and `--set` forms are this table's choices (questions 20, 50).

#### ctx unit finding settle

- **Usage**: `ctx unit finding settle <unit> <NAME> --statement="..." [--reason="<why>"] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit finding settle invoice-numbers NUMBER_AT_SENDING --statement='A draft has no number; an invoice takes the next number when it is sent' --reason='a draft that takes a number leaves a gap when deleted' --said-by=human`
- **Requires**: `<NAME>` upper case letters, digits, underscores, not already in the knowledge; `--statement` non-empty; no `--title` (MASTER check 15: a title on a finding is TO GO; an old carried title lands in `original`); at least one of `--reason` or `--digests` (the statement with its reason or the notes that carry it, refused with neither); `--digests` exactly the notes and old entries it digests (nothing inferred); `--in` where settled (filled when one scope chain is in hand, settled in no scope at the unit when none is in hand, refused asking when two or more are in hand side by side); `--ruled-out` optional; `--details` optional block holding what is behind the statement, how it came, its cases, and the words of the day, an empty value counting as missing, staying out of the load (marked there) and printing whole by `ctx unit get`; the statement, the reason, and what was ruled out are the truth in front whole, nothing that binds an act stands in the details alone, and a statement says when its details are to be read; `--said-by` optional, `human` for the person in the conversation, a name only for someone outside; `--ref` optional grounding; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `settled in` when `--in` is omitted: the scope in hand when one chain is in hand, the answer saying `(filled in: the scope in hand)`; with none in hand it says `settled in no scope, at the unit`; with two or more side by side it refuses and asks.
- **Refuses**:
  - missing statement: `refused: finding settle: statement is required; say what is true (--statement="...")` (`ERR_INVALID_ARGUMENT`).
  - neither reason nor digests: `refused: finding settle: a finding needs its reason or the notes that carry it; give one (--reason="..." or --digests=...)` (`ERR_INVALID_ARGUMENT`).
  - NAME already exists: `refused: finding settle: <NAME> already exists in unit <unit>; replace it (ctx unit finding replace) or pick another name` (`ERR_ENTITY_EXISTS`).
  - NAME malformed: `refused: finding settle: <NAME> is not a finding name; use upper case letters, digits, and underscores` (`ERR_INVALID_ARGUMENT`).
  - `--digests` names nothing: `refused: finding settle: <digest> names nothing in unit <unit>; check it or drop it (--digests)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--in` names nothing: `refused: finding settle: <scope> names nothing in unit <unit>; check the scope or drop the flag (--in)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--ref` names nothing: `refused: finding settle: <address> names nothing; check the address or drop the flag (--ref)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - two scopes side by side with no `--in`: `refused: settle: 2 scopes are in hand side by side (slides, demo); say where it was settled (--in=<scope>)` (`ERR_INVALID_TRANSITION`), pinned from replay skip 3.
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  settled <NAME>: <statement>
    settled in <scope> (filled in: the scope in hand)   |   settled in <scope>   |   settled in no scope, at the unit
    why: <reason>
    ruled out: <ruled-out>
    digests, which leave the front: <notes|addresses>[ (<already out of the front: left with <scope>>)]
    there are also these, live notes about <scope>; they stay unless you judge they are carried:
      <n>: <text>
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  ```
  `said by` is stored on the finding and shown at the load and in `ctx unit get` (1.6), as replay scenario 1 step 13 prints it; the settle answer does not print it, as the replay's settle answers show, and the settle answer does not print `details` either, `ctx unit get` printing the block whole under its own label. A valid `--rhythm` adds the stamp's next-gate line.
  pinned (replay scenario 2 step 6):
  ```
  settled NUMBER_AT_SENDING: A draft has no number; an invoice takes the next number when it is sent
    settled in when-a-number-is-given (filled in: the scope in hand)
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  ```
  pinned with digests and there-are-also (replay scenario 2 step 8):
  ```
  settled YEAR_PREFIX: The number is YEAR-NNNN and the counter restarts at 1 each January
    settled in numbering-scheme (filled in: the scope in hand)
    digests, which leave the front: n1
    there are also these, live notes about numbering-scheme; they stay unless you judge they are carried:
      n2: Today a draft takes the next number when it is created; deleting a draft leaves a gap
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  ```
  pinned settled at the unit (replay scenario 6 step 5):
  ```
  settled MOISTURE_SCALE: The app maps 3.1 V to 0 percent and 1.4 V to 100 percent, straight line between
    settled in no scope, at the unit
    digests, which leave the front: n1 (already out of the front: left with calibrate)
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  ```
- **Takes the place of**: `ctx unit finding add` (and `ctx unit record --closes` for the notes it digests).
- **Ruling or named choice**: draft FINDING settle; finding UNIT_VERBS_AS_SETTLED (findings always in front and whole, bounded by tending; since A56 the optional details part for depth, out of the load and marked there); finding DIGESTER_CARRIES_THE_CLOSE_SET (what digests names exactly what it clears, there are also these); master's choice not ruled (settled in the scope in hand when one, named otherwise); ruling N (an arrival may ride the finding, a ruling said once); human ruling of 2026-12-25 (A40): gates and the human's yes are a step's own words and the laws, nothing stored, so `--gate` and `--yes` leave the act; `--said-by` on a finding is adopted from the replay (scenario 1 step 8, scenario 2 step 6, scenario 4 step 5) and is this table's named choice (question 30); round four, ruling of 2026-12-28: optional `--details` at settle, the mark `details: present` and `has_details` named choices of the build; replay scenarios 1, 2, 3, 4, 6, 7, skip 3; A40 stamp flag (question 41).

#### ctx unit finding replace

- **Usage**: `ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement="..." [--reason="<why>"] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit finding replace invoice-numbers INVOICE_NUMBER --replaces=YEAR_PREFIX,NUMBER_AT_SENDING --statement='An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January' --reason='the human: the bank import reads a slash; the timing is unchanged' --said-by=human`
- **Requires**: `<NAME>` a new finding name (upper case letters, digits, underscores); `--replaces` one or several existing findings (merging when several); `--statement` non-empty; no `--title` as settle (MASTER check 15); at least one of `--reason` or `--digests` as settle; scope fill and `--in` as settle; `--ruled-out` optional; `--details` optional block (an empty value counts as missing) landing on the successor as on settle, while a replaced finding keeps its own details and its successor inherits none unless `--details` is passed; the statement, the reason, and what was ruled out are the truth in front whole, nothing that binds an act stands in the details alone, and a statement says when its details are to be read; `--said-by` optional as settle; `--ref` optional grounding; `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: `settled in` as finding settle.
- **Refuses**:
  - missing `--replaces`: `refused: finding replace: replaces is required; name the finding or findings it replaces (--replaces=<NAME>[,<NAME>...])` (`ERR_INVALID_ARGUMENT`).
  - missing statement: `refused: finding replace: statement is required; say what is true (--statement="...")` (`ERR_INVALID_ARGUMENT`).
  - neither reason nor digests: `refused: finding replace: a finding needs its reason or the notes that carry it; give one (--reason="..." or --digests=...)` (`ERR_INVALID_ARGUMENT`).
  - a replaced name names nothing: `refused: finding replace: <NAME> names nothing in unit <unit>; check the name or drop it (--replaces)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - NAME already exists: `refused: finding replace: <NAME> already exists in unit <unit>; pick another name` (`ERR_ENTITY_EXISTS`).
  - NAME malformed: `refused: finding replace: <NAME> is not a finding name; use upper case letters, digits, and underscores` (`ERR_INVALID_ARGUMENT`).
  - settled scope rule as settle: `refused: finding replace: 2 scopes are in hand side by side (<a>, <b>); say where it was settled (--in=<scope>)` (`ERR_INVALID_TRANSITION`).
  - `--digests` names nothing: `refused: finding replace: <digest> names nothing in unit <unit>; check it or drop it (--digests)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--in` names nothing: `refused: finding replace: <scope> names nothing in unit <unit>; check the scope or drop the flag (--in)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--ref` names nothing: `refused: finding replace: <address> names nothing; check the address or drop the flag (--ref)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  settled <NAME>, replacing <old>[, <old>...]: <statement>
    settled in <scope>[ (filled in: the scope in hand)]   |   settled in no scope, at the unit
    the replaced ones are reachable at their addresses and no longer loaded
  next: carry on
  ```
  pinned (replay scenario 2 step 20):
  ```
  settled INVOICE_NUMBER, replacing YEAR_PREFIX, NUMBER_AT_SENDING: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January
    settled in numbering-scheme (filled in: the scope in hand)
    the replaced ones are reachable at their addresses and no longer loaded
  next: carry on
  ```
  `said by` is shown at the load and in `ctx unit get` only, as on finding settle; a replaced finding keeps its details stored, printed by `ctx unit get` and never by the load, and the successor's details come only from `--details` on the replace. A valid `--rhythm` adds the stamp's next-gate line.
- **Takes the place of**: `ctx unit finding supersede`.
- **Ruling or named choice**: draft FINDING replace; finding UNIT_VERBS_AS_SETTLED (one decision replaces several; since A56 the optional details part for depth); finding CORRECTIONS_AS_SETTLED (replaced reachable, not loaded); human ruling of 2026-12-25 (A40): gates and the human's yes are a step's own words and the laws, nothing stored, so `--gate` and `--yes` leave the act; `--said-by` on a finding is adopted from the replay (scenario 2 step 20) and is this table's named choice (question 30); round four, ruling of 2026-12-28: `--details` on replace lands on the successor, a replaced finding keeps its own details, and the successor inherits none unless `--details` is passed; replay scenario 2 step 20; `--replaces` takes several (merging), the draft's own word; A40 stamp flag (question 41).

#### ctx unit finding withdraw

- **Usage**: `ctx unit finding withdraw <unit> <NAME> --why="..." [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit finding withdraw team-handbook REMOTE_FRIDAYS --why='settled too early: the human only observed that Fridays are often remote'`
- **Requires**: `--why` non-empty; the finding stands; the statement, the reason, and what was ruled out stay the truth in front whole, and the finding keeps its `details` stored and printed whole by `ctx unit get` and never by the load (the load only marks that details are present while the finding stands; nothing that binds an act stands in the details alone, and a statement says when its details are to be read); `--rhythm` optional stamp of the unit, checked against the rhythm copy in effect.
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: finding withdraw: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - NAME malformed: `refused: finding withdraw: <NAME> is not a finding name; use upper case letters, digits, and underscores` (`ERR_INVALID_ARGUMENT`).
  - finding names nothing: `refused: finding withdraw: <NAME> names nothing in unit <unit>; check the name (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - finding already withdrawn: `refused: finding withdraw: <NAME> is already withdrawn; nothing to withdraw` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  withdrew <NAME>: <why>
    its address still answers, withdrawn and why
    what it digested comes back in front: <notes>, about <scope|no scope>   (where it digested something)
  next: carry on
  ```
  pinned (replay scenario 4 step 6):
  ```
  withdrew REMOTE_FRIDAYS: settled too early: the human only observed that Fridays are often remote
    its address still answers, withdrawn and why
    what it digested comes back in front: n4, about no scope
  next: carry on
  ```
  pinned with nothing digested (replay scenario 2 step 15):
  ```
  withdrew COUNTER_LOCK: settled too early: Ledgerly writes through one SQLite connection, so two sends cannot interleave
    its address still answers, withdrawn and why
  next: carry on
  ```
- **Takes the place of**: `ctx unit finding drop`.
- **Ruling or named choice**: draft FINDING withdraw; finding CORRECTIONS_AS_SETTLED (a finding withdrawn, what it digested comes back); human ruling of 2026-12-25 (A40): nothing in a unit is removed, a finding is withdrawn with its why; round four, ruling of 2026-12-28: a withdrawn finding keeps its details stored, printed only by `ctx unit get`; replay scenario 2 step 15, scenario 4 step 6; A40 stamp flag (question 41).

#### ctx unit finding update

- **Usage**: `ctx unit finding update <unit> <NAME> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") (set-only parts take --set alone: settled_in, digests) [--rhythm="<name> <N> <GATE>"]`
- **Example**: `ctx unit finding update unit#team-handbook/finding/HOLIDAY_DAYS --part=statement --replace=25 --with=26 --wrong='the contract says 26 days; 25 was misread'`
- **Requires**: `<NAME>` an existing finding of the unit; one labelled `--part` among `statement`, `reason`, `ruled_out`, `details`, `settled_in` (`--set=<scope|none>`), `digests` (`--set=<address>[,<address>...]|none`), `refs` (`--set=<address>[,<address>...]|none`, `--add=<address>`, or `--replace=<address>` with `--with=<address>`), `withdrawn_why` (`title` removed by MASTER check 15); `details` is the optional block for depth behind the statement, its trace names the part `details`, the statement, the reason, and what was ruled out stay the truth in front whole, nothing that binds an act stands in the details alone, and a statement says when its details are to be read; `said_by` is never a part; status, successor, and replacement belong to settle, replace, and withdraw; exactly one of the three granular forms: an exact stretch replaced (`--replace` with `--with`), text added at the end (`--add`), or one labelled part set whole (`--set`); text parts (`statement`, `reason`, `ruled_out`, `details`, `withdrawn_why`) take `--replace`/`--with`, `--add`, or `--set=<text>`, connections and references (`settled_in`, `digests`, `refs`) take `--set=<value>`; `settled_in` and `digests` take `--set` alone and refuse `--add` and `--replace`; `refs` also takes `--add=<address>` (one address) or `--replace=<address> --with=<address>` (one held address by another), each address checked as a reference, and `--set`, `--add`, and `--replace` keep each address once in first-seen order with an equal add or replace answering unchanged and an old address `--replace` does not hold refusing; an equal update lands nothing, writes no trace and moves no mark, and answers unchanged whatever `--changed` or `--wrong` says; every reference-valued part refuses a reference to nothing in the core's own decision; exactly one of `--changed="<why>"` or `--wrong="<why>"`; into a closed unit only `--wrong` is accepted; `--rhythm` optional stamp (question 41). Today's call `ctx unit finding update <unit> <NAME> [--summary="..."] [--ref=...]...` stays a quiet alias: an invocation carrying only today's flags (`--summary` and/or `--ref`) and none of `--part`, `--changed`, `--wrong`, `--replace`, `--with`, `--add`, `--set` runs the old alias, mapping `--summary` to `--part=statement --set` and each `--ref` to `--part=refs --set` with changed or wrong recorded as not said; an invocation carrying any new flag runs the new verb and requires `--changed` or `--wrong`; the `details` part is taken by the new verb alone through `--part=details` with one of the three granular forms, never by the old alias, while standalone `--details` belongs to finding settle and replace only, and `--part=details` on an earlier declaration without the field refuses as undeclared; `--rhythm` is not a new flag and passes through the old alias without switching old or new, stamping the unit as on any act that writes into the unit (cross-pass decision; question 51); old and new flags together map `--summary`/`--ref` to their parts and land in one write, not by a `+` join, each act one part with changed or wrong recorded as not said (question 51).
- **Fills in**: none.
- **Refuses**:
  - missing or unknown part, malformed or conflicting form, or neither or both reasons: `refused: finding update: <problem>; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - NAME malformed: `refused: finding update: <NAME> is not a finding name; use upper case letters, digits, and underscores` (`ERR_INVALID_ARGUMENT`).
  - finding names nothing: `refused: finding update: <NAME> names nothing in unit <unit>; check the name (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - a thing that changes never or only by its own acts: `refused: finding update: <part> of <address> changes only by its own acts (<act>); use that act` (`ERR_INVALID_TRANSITION`).
  - a set-only part given `--add` or `--replace`: `refused: finding update: <part> takes --set alone; give one part and one form (--set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`), for `settled_in` and `digests`.
  - a new connection (`--part=settled_in`) names nothing: `refused: finding update: <value> names nothing in unit <unit>; check the scope or set none (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3); a `--part=digests` address, or a `--part=refs` address given by `--set`, `--add`, or `--replace` with `--with`, names nothing: `refused: finding update: <address> names nothing; check the address or drop it (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3); a `--part=refs` `--replace` old address not held: `refused: finding update: the text to replace is not in refs of <address>; read it whole (ctx unit get <address>)` (`ERR_INVALID_ARGUMENT`).
  - `--replace` text not found in the part: `refused: finding update: the text to replace is not in <part> of <address>; read it whole (ctx unit get <address>)` (`ERR_INVALID_ARGUMENT`).
  - into a closed unit with `--changed`: `refused: finding update: unit <unit> is closed; only it was wrong may be said (--wrong="...")` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  updated <address>, part <part>: <changed: <why> | it was wrong: <why>>
    before: <old>
    now: <new>
    the trace keeps the whole piece as it stood
    what refers to it: <addresses>      (omitted when nothing refers to it)
  next: carry on
  ```
  pinned statement replaced wrong (replay scenario 4 step 2):
  ```
  updated unit#team-handbook/finding/HOLIDAY_DAYS, part statement: it was wrong: the contract says 26 days; 25 was misread
    before: Each person has 25 days of paid leave a year
    now: Each person has 26 days of paid leave a year
    the trace keeps the whole piece as it stood
    what refers to it: unit#onboarding-week/finding/WELCOME_PACK
  next: carry on
  ```
  The answer's `what refers to it` line lists the addresses `ctx unit refers` reads for the finding, omitted when nothing refers to it; no load line follows a referrer and no act says looked. An equal update answers `unchanged unit#<unit>/finding/<NAME>, part <part>: nothing changes`, the before and now lines, the referrers line when any, and `next: carry on`, with no trace line and no version or mark move. The old alias call prints the same shape with `not said` in the reason slot (question 33).
  pinned details set changed:
  ```
  updated unit#team-handbook/finding/HOLIDAY_DAYS, part details: changed: the clause is recorded with its case
    before: none
    now: the contract's clause 4 says 26 days; 25 was a misread of the 2025 draft
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  with `ctx unit finding update team-handbook HOLIDAY_DAYS --part=details --set="the contract's clause 4 says 26 days; 25 was a misread of the 2025 draft" --changed="the clause is recorded with its case"`; `ctx unit history` prints the change with the part and the whole old body: `  2026-12-17 14:40 part details, changed: the clause is recorded with its case; before: the contract's clause 4 said 25 days`.
- **Takes the place of**: today's `ctx unit finding update` (same word; the old flags answer as the quiet alias stated in Requires; the new parts are new).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): each kind has its own update, finding update today's name and tomorrow's, saying changed or wrong with its why and taking one labelled part, an exact stretch, or text added at the end; the old call and the new are told apart by their flags (master reading, question 51); `said_by` never changes; the answer lists what refers to it; round four, ruling of 2026-12-28: `details` is a part in its three forms with changed or wrong and its why, traced as part `details` and shown by `ctx unit history`; draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW; findings CORRECTIONS_AS_SETTLED; task build-the-record-as-pieces part 3; A35 names; MASTER check 15 removed `--title` and the `title` part; the part list and the old-and-new flag discrimination are this table's choices (questions 20, 30, 51).

### 1.3 The lane

#### ctx unit lane delegate

- **Usage**: `ctx unit lane delegate <unit> <lane> --goal="..." --branch="..." --writes="..." --scope="..."... --report="..."... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/scope/<slug>>]... [--decision=<address>]... [--rhythm="<name> <N> <GATE>"] [--fact="..."]... [--substrate="..."] [--replace]`
- **Example**:
  `ctx unit lane delegate orders-csv write-export --goal='Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed' --branch='the workspace checkout on main at ea1054c2' --writes='cmd/export_orders.go, store/orders.go, export_orders_test.go; commit on the lane branch' --scope='write export-orders and its fixture test; done when make test passes' --report='CHANGED :: cmd/export_orders.go, store/orders.go, export_orders_test.go' --report='TESTS :: make test: 208 passed'`
- **Requires**: the parameters today's `ctx lane create` takes and requires: `--goal`, `--branch`, `--writes`, at least one `--scope` (free text of the brief's scope steps, not checked as references; MASTER check 15), at least one `--report` (a brief's report section as `NAME :: what it carries`, naming a section of the report and not its text; `--report='CHANGED :: what changed'` declares the section `CHANGED`); the lane name free in the unit; `--part-of` the scope the lane is handed from (filled in the scope in hand when one chain is in hand, the unit when none is in hand since the unit is the outermost scope, refused with two or more side by side; the lane record names this scope handed from); optional `--ref`, `--task`, `--decision`, `--rhythm`, `--fact`, `--substrate` as today, each reference checked; `--rhythm` stamps the unit's `rhythm_stamp` (checked against the rhythm copy in effect, the answer printing the next gate; the stamp flag paragraph in HOW A ROW READS) and records the rhythm line in the lane brief as today's `ctx lane create --rhythm` writes the process in force into the recipe (named choice; question 52); `--replace` rewrites an unstarted lane's brief whole from the flags, every check rerun, its journal and report kept, taking no value; `--task` names a scope by its new address `unit#<unit>/scope/<slug>` and still accepts the old `unit#<unit>/task/<slug>` (round F, 603871bb). The lane's brief fixed blocks are written by the verb, one line each after the parameters: `boundary` (the workspace, runner, and record rules; a decision within this brief is the child's), `boot` (the lane load `ctx unit load <unit> --lane=<lane>` and the brief address `unit#<unit>/lane/<lane>/brief`, plus every REF and the load receipt), `journal` (`ctx unit lane record <unit> <lane> --what="..." [--slug=<slug>] [--thread="..."] [--ref=<address>]...` at action granularity), and `report` (`ctx unit lane report <unit> <lane>` on standard input in the `NAME ::` section grammar, landing whatever the outcome); the `--report` sections follow as `report: NAME :: what it carries` lines (round F, 603871bb). The lane is one record inside the unit at `<unit>/lane/<lane>` with its brief, its report, and the scope handed from as fields, and its journal entries records inside it; nothing else is inside a lane. An old lane address ending in `recipe` answers with the lane's brief (MASTER check 17; the corrective notice). Delegate also creates a wait on the child about the scope it is handed from (`child` set to the lane's address `unit#<unit>/lane/<lane>` in the same write); a lane sent out again gets a new wait by `ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none --child=<lane>`.
- **Fills in**: the scope handed from when `--part-of` is omitted: the scope in hand when one chain is in hand, the answer saying `(filled in: the scope in hand)`; the unit when none is in hand, the answer saying `part of: the unit (filled in: no scope is in hand)`, as replay question 2 and the unit-containers delegate row read; refused with two or more side by side.
- **Refuses**:
  - missing required brief parameter: `refused: lane delegate: --goal is required; give the deliverable or decision the lane feeds, and where it stops` (`ERR_INVALID_ARGUMENT`); each missing required flag refuses in the same shape naming the flag and the purpose today's `ctx lane create` help gives it.
  - an existing lane without `--replace`: `refused: lane delegate: lane write-export already exists in unit orders-csv; pick another name or replace an unstarted lane (--replace)` (`ERR_ENTITY_EXISTS`).
  - `--replace` on a started lane: `refused: lane delegate: lane write-export is started; --replace moves only an unstarted lane, a started lane takes a new lane` (`ERR_INVALID_TRANSITION`); `--replace` on a lane that does not exist: `refused: lane delegate: lane gone names nothing in unit orders-csv; check the lane (ctx unit load orders-csv)` (`ERR_ENTITY_NOT_FOUND`); `--replace` given twice, or any non-repeatable flag given twice, refuses `ERR_INVALID_ARGUMENT`; every value is one line of valid UTF-8 and an empty value counts as missing.
  - a ref, task, decision, or the parent scope names nothing: reference check (`ERR_ENTITY_NOT_FOUND`, section 3); the brief's `--scope` values are free text and not reference-checked (MASTER check 15).
  - `--report` value is a name alone without ` ::`: `refused: lane delegate: report section 'CHANGED' is a name alone: a --report value is the section's name, ' :: ', and what it carries; write 'CHANGED :: what it carries' (--report)` (`ERR_INVALID_ARGUMENT`), pinned from today's `ctx lane create` check.
  - `--report` section name malformed (not a letter or digit, then letters, digits, underscore, or dash): `refused: lane delegate: report section 'BAD NAME' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write 'BAD-NAME :: what it carries' (--report)` (`ERR_INVALID_ARGUMENT`), pinned from today's `ctx lane create` check; a name ending in `_N` names a family met by sections named by the stem and digits as today (`SCENARIO_1` for `SCENARIO_N`; question 21).
  - two scopes side by side with no `--part-of`: `refused: lane delegate: 2 scopes are in hand side by side (export-command, invoice-export); name the scope it is part of (--part-of=<scope>)` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - a stamp naming no rhythm in effect or a step or gate the rhythm lacks: the stamp flag paragraph in HOW A ROW READS names the shape (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_ARGUMENT`).
- **Answers**:
  ```
  delegated lane <lane>, part of <scope|the unit>[ (filled in: <the scope in hand|no scope is in hand>)]
    brief: <goal>
    its report has the sections: <sections>
    a wait now stands: <wait> on lane <lane>, about <scope|the unit>
  next: the child loads its lane (ctx unit load <unit> --lane=<lane>)
  ```
  pinned from replay scenario 3 step 9, with the ruled lane create parameters:
  ```
  delegated lane write-export, part of export-command (filled in: the scope in hand)
    brief: Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed
    its report has the sections: CHANGED, TESTS
    a wait now stands: w1 on lane write-export, about export-command
  next: the child loads its lane (ctx unit load orders-csv --lane=write-export)
  ```
  With `--rhythm` the answer adds the stamp's next-gate line. The answer is followed by the dispatch prompt, printed with `<unit>` and `<lane>` filled; it names the lane load and the brief address and no old alias (round F, 603871bb; pinned from the binary):
  ```
  You are a dispatched subagent working lane <lane> of unit <unit>. Your full brief is the lane's brief: read it first and follow it exactly: ctx unit load <unit> --lane=<lane> (brief: unit#<unit>/lane/<lane>/brief)
  Hard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/<lane>/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the brief's write scope adds.
  Return a short summary only; the report carries the substance.
  ```
  A re-dispatch with `--replace` fills `<unit>` and `<lane>` the same way and prints the prompt again. The stored brief holds the parameters and the four fixed blocks (`boundary`, `boot`, `journal`, `report`); the report next line suggests a new wait with `--on=lane --child=<lane>` (round F, 603871bb).
- **Takes the place of**: `ctx lane create` (plus the wait today opened with `ctx unit record --thread`).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): a lane is one record inside its unit, its brief and report fields of it, its journal entries records inside it, and nothing else inside it; it names the scope it was handed from; delegate is today's create, taking the brief with today's parameters, printing the dispatch prompt, and leaving a wait on the child about the scope it is handed from; `--rhythm` on delegate stamps the unit's `rhythm_stamp` and records the rhythm line in the lane brief as today's parameter (named choice, question 52); a lane sent out again gets a new wait by the ordinary `ctx unit wait on <unit> ... --about=<scope|none> --child=<lane>`, `--child` setting the wait's `child` to the lane's address (cross-pass decision; question 52); a lane has no status, no conclude, and no reopen; a child uses no scope, plan, note, wait, or finding command inside its lane; `--lane` leaves every act but load; draft LANE delegate; task step five fourth family; `--part-of` filled with the unit when no scope is in hand follows replay question 2; `--replace` on an unstarted lane rewrites the brief with a trace; the dispatch prompt names the lane load and no old alias, while `ctx lane show <unit> <lane> recipe` stays a quiet alias (recipe maps to the brief, 2.2; round F, 603871bb); function rounds place fixed `boot`, `journal`, and `report` blocks and the lane-load prompt; questions 1, 17, 52.

#### ctx unit lane record

- **Usage**: `ctx unit lane record <unit> <lane> --what="..." [--slug=<slug>] [--thread="<what it awaits>"] [--ref=<address>]...`
- **Example**: `ctx unit lane record orders-csv write-export --what='Order totals are stored in cents as integers; the CSV has to convert'`
- **Requires**: the unit and the lane exist; `--what` non-empty, one action the child took as it goes (what it loaded, a decision, a commit and tree state, what it tried and dropped), the entry's `what` never changes; `--slug` optional, minted by today's lane record rule when omitted; `--thread` optional, what the entry awaits, as today's thread on a lane's entry; `--ref` optional full address, checked in the core's own decision. Writes one journal entry record inside the lane's journal container (`unit#<unit>/lane/<lane>/journal/<slug>`), the container word `journal`, a lane's journal for new entries and migrated old entries alike.
- **Fills in**: `--slug` when omitted: the slug today's lane record gives a new journal entry, the answer naming it.
- **Refuses**:
  - missing or empty `--what`: `refused: lane record: what was done or seen is required (--what="...")` (`ERR_INVALID_ARGUMENT`).
  - lane names nothing: `refused: lane record: lane <lane> names nothing in unit <unit>; check the lane (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - `--slug` already exists in the lane's journal: `refused: lane record: journal entry <slug> already exists in lane <lane>; pick another slug` (`ERR_ENTITY_EXISTS`).
  - `--ref` names nothing: `refused: lane record: <address> names nothing; check the address or drop the flag (--ref)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  recorded lane <lane> journal entry <slug>
    journal address: unit#<unit>/lane/<lane>/journal/<slug>
  next: carry on
  ```
  pinned:
  `ctx unit lane record orders-csv write-export --what='Order totals are stored in cents as integers; the CSV has to convert'`
  ```
  recorded lane write-export journal entry 2026-12-25-event-1
    journal address: unit#orders-csv/lane/write-export/journal/2026-12-25-event-1
  next: carry on
  ```
  A journal entry never changes and is never removed; its address still answers, and a later journal entry may say it was superseded by reference as today. Reading takes no lane command: `ctx unit get unit#<unit>/lane/<lane>/journal/<slug>` reads the entry whole. A lane's journal with no entries answers one line, `unit#<unit>/lane/<lane>/journal: no journal entries yet`, rc 0; its `--json` is `{"address":"unit#<unit>/lane/<lane>/journal","container":"journal","name":"<lane>","entries":[]}`, and once entries stand the `entries` array carries each journal entry object in stored field order (address, container, name, its fields, and the four mechanical fields).
- **Takes the place of**: today's `ctx lane record` (a journal entry of the lane, not a note in a nested note container; the child's working log is its journal again).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): a lane is one record inside its unit, its journal entries records inside it and nothing else inside it; the commands under the lane are delegate, record (the child's journal entry as it goes), and report; the journal container is a lane's journal, new entries and migrated old entries alike; a child uses no note command inside its lane; the slug minting follows today's lane record rule, and the answer wording is this table's named choice (question 52).

#### ctx unit lane report

- **Usage**: `ctx unit lane report <unit> <lane> < report.txt`
- **Example**: `ctx unit lane report orders-csv write-export < report.txt`
- **Requires**: the unit and the lane; the whole report on standard input in today's section grammar, a section opening at column 0 as `NAME ::` (the two colons ending the line or followed by a blank, its text after them or indented two spaces below); the report must hold every section the brief names (each name a letter or digit, then letters, digits, underscore, dash, in either case; a name ending in `_N` names a family met by sections named by the stem and digits, as today, question 21), each not empty; sections beyond the brief's are kept as written, text before the first section head is kept under `REPORT` (`BODY` when a section is named `REPORT`), a body with no section head at all is kept whole under `REPORT`, and a section name given twice is judged by its last head (MCHECK answer seven; MC4b 11e1e56b); the body empty or whitespace-only refuses; a later report written replaces the previous one with a trace, checks the same sections, and after the first landing records the replacement without reopening the wait (master's reading, provisional; question 52); a later report whose bytes equal the stored report writes nothing, keeps the version, records no trace, and answers unchanged.
- **Fills in**: none.
- **Refuses**:
  - empty or whitespace-only body: `refused: lane report: the report is empty; a report is never empty` (`ERR_INVALID_ARGUMENT`).
  - missing or empty section of the brief: `refused: lane report: the report lacks sections <NAMES>; a lane's report carries the sections its brief names (<sections>); write it (ctx unit lane report <unit> <lane>)` (`ERR_INVALID_ARGUMENT`), naming every missing or empty section in the brief's order.
  - lane names nothing: `refused: lane report: lane <lane> names nothing in unit <unit>; check the lane (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  wrote the report of lane <lane>: <sections> (<bytes> bytes)
    arrived on the parent's wait <wait> on lane <lane>: read at unit#<unit>/lane/<lane>/report
    shown as new at the parent's load until the parent acts there
  next: the parent reads the report (ctx unit get unit#<unit>/lane/<lane>/report); to send the lane out again, open a new wait (ctx unit wait on <unit> --on=<name> --for="..." --about=<scope> --child=<lane>)
  ```
  pinned: `ctx unit lane report orders-csv write-export < report.txt`, where report.txt holds the `CHANGED ::` and `TESTS ::` sections, prints:
  ```
  wrote the report of lane write-export: CHANGED, TESTS (148 bytes)
    arrived on the parent's wait w1 on lane write-export: read at unit#orders-csv/lane/write-export/report
    shown as new at the parent's load until the parent acts there
  next: the parent reads the report (ctx unit get unit#orders-csv/lane/write-export/report); to send the lane out again, open a new wait (ctx unit wait on orders-csv --on=lane --for="..." --about=export-command --child=write-export)
  ```
  The whole report is stored as labelled parts at `unit#<unit>/lane/<lane>/report` with each section at `/report/<SECTION>`, read with `ctx unit get`. Its landing is the lane's return: it closes the parent's wait on the lane as arrived, naming where the report is read (`read at unit#<unit>/lane/<lane>/report`), and the parent's load shows it as new until the parent acts there. A second report identical to the stored one prints the same first line, then `  the report is unchanged; no trace is written` and the next line, writing nothing and recording no trace. A lane sent out again gets a new wait by the ordinary `ctx unit wait on <unit> --on=<name> --for="..." --about=<scope|none> --child=<lane>` and the next report lands on it. A lane has no status, no conclude, and no reopen; reading takes no lane command. A report never written refuses rc 1 at its address, by the old path, in `--json`, through `ctx lane show` and `ctx lane report` view, and in history: `refused: get: lane report unit#<unit>/lane/<lane>/report is not written yet; write it (ctx unit lane report <unit> <lane>)`, history's refusal beginning `refused: history:`; a section absent from a written report, or asked of an unwritten one, keeps `names nothing`; a report section's JSON is `{"address":"unit#<unit>/lane/<lane>/report/<SECTION>","container":"lane","name":"<SECTION>","text":"..."}`, the section alone with no brief, report, handed_from, or mechanical fields.
- **Takes the place of**: the write side of `ctx lane report` (today's whole report body on `--body` or standard input, checked against the recipe's sections); the new act reads only standard input in today's section grammar and stores the report as labelled parts.
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): the lane's commands are delegate, record, and report, the whole report on standard input, refused when empty or lacking a section the brief names; its landing is the lane's return, arriving on the parent's wait and shown as new until the parent acts; a lane has no status, no conclude, and no reopen; the master's readings on the report written again replacing the previous one with a trace, the wait closing as arrived naming where the report is read, and a journal entry's thread are provisional; finding UNIT_VERBS_AS_SETTLED (a report is never empty and complies with the sections its brief names); MCHECK answer seven (the unknown-section and first-line-not-a-head refusals go; sections beyond the brief are accepted; empty body and missing or empty brief-named sections stay refused); questions 7, 14, 21, 52; the act's answer wording is this table's named choice.

### 1.4 The rhythm module: list, show, current, write, remove

`ctx rhythm` is the rhythms' home and no quiet alias. Its five commands read and write the rhythm module's one container `rhythm`, kept in the rhythm module's own namespace beside the units and tied to no unit: one record for each copy, the workspace's copy keyed `<name>` (address `rhythm#<name>`) and an extension's copy keyed `<extension>/<name>` (address `rhythm#<extension>/<name>`), with the builtin `authoring` staying in the binary and no record. The workspace's copy stands above an extension's copy above the builtin; among extension copies the extension name in byte order first wins. A rhythm named in a stamp or a command always resolves to the copy in effect: the highest copy whose `status` is `in_use`, an out-of-use workspace copy skipped so a shipped copy under it shows again. The record's fields are `name` (the last segment of the address, equal to the text's `@rhythm <name>` line), `use_when`, `activation` (`propose|auto`), `steps` (an ordered list, each a `gate` and its `outcome`, no holder stored), `lines` (the standing lines, each a name and text), `status` (`in_use|out_of_use`, born `in_use`), and the mechanical fields; `origin` and `extension` are not stored (RULED26 ruling three: a key `<name>` is the workspace copy and `<extension>/<name>` an extension's copy, its first segment the extension). No command writes an extension's or the builtin's copy; the installer writes an extension's rhythm files as records on install and update and removes them on uninstall, untraced in this wave like the declarations it writes; the migration turns the rhythm files a drawer holds into records (a file holding no `@rhythm` line is no rhythm, left in place, named by the dry run, and never removed by the cleanup; a malformed file fails naming the file) and carries each unit's last stamp into its `rhythm_stamp` field, counting an unparseable stamp and leaving it off.

#### ctx rhythm list

- **Usage**: `ctx rhythm list`
- **Example**: `ctx rhythm list`
- **Requires**: none.
- **Fills in**: none.
- **Refuses**: none at run time; a malformed rhythm record is refused at write by `ctx rhythm write` and counted by the migration dry run; `ctx unit check` covers only the unit module's records, not the rhythm module's container.
- **Answers**: one line per effective rhythm in shadow order (workspace copies in name order, then extension copies in extension and name order, then the builtin), an out-of-use workspace copy not listed and the copy under it showing; each line `<name> | <origin> | use when: <trigger> | activation: <propose|auto>` with today's origin words (`workspace`, `workspace, shadows the extension copy`, `workspace, shadows the extension and builtin copies`, `workspace, shadows the builtin copy`, `extension`, `extension, shadows the builtin copy`, `builtin`), then today's select line unchanged.
  pinned:
  ```
  release-train | workspace | use when: finished units' work waits unreleased on branches or on main, and a release manager lands and ships it | activation: propose
  work | workspace, shadows the extension copy | use when: a work request arrives in a workspace with a docs corpus and no other rhythm matches | activation: propose
  debug | extension | use when: a failure needs root-cause: a bug, a flaky test, an unexpected behavior | activation: propose
  docs-authoring | extension | use when: a workspace, repository, or unit has no docs yet, or a doc set needs writing from scratch | activation: propose
  docs-drift | extension | use when: code changed and its docs may have fallen behind, a drift sweep is due, or a sync brought teammate changes | activation: propose
  authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose
  select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>
  ```
- **Takes the place of**: `ctx rhythm list` (today's same verb, now read from records; no `--json` is added, today's verb has none).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): every rhythm of the workspace's and of an extension is a record of one container kept by the rhythm module beside the units and tied to no unit, one record for each copy so today's shadowing stays; the one builtin stays in the binary and is no record; list, show, and current as today; copy keying, extension byte order, and the origin wording are this table's named choices (question 42).

#### ctx rhythm show

- **Usage**: `ctx rhythm show <name>`
- **Example**: `ctx rhythm show work`
- **Requires**: `<name>` a rhythm copy in effect (the workspace copy above an extension's copy above the builtin).
- **Fills in**: none.
- **Refuses**: a name no copy carries: `refused: rhythm show: <name> names no rhythm; see the rhythms (ctx rhythm list)` (`ERR_ENTITY_NOT_FOUND`).
- **Answers**: the copy in effect printed from its fields in today's text layout: `@rhythm <name>` at column 0, `  use when: <use_when>`, `  activation: <activation>`, `  <N>. <GATE>: <outcome>` per step in order, then each standing line `  <name>: <text>`, then the generated stamp hint line at column 0, `stamp: pass --rhythm="<name> <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)`; the hint line is generated from the fields and not stored; show no longer prints a file byte for byte.
  pinned `ctx rhythm show work` (a workspace copy; the stamp hint line is the generated one):
  ```
  @rhythm work
    use when: a work request arrives and no other rhythm matches
    activation: auto
    1. GATHER: the user's intent, constraints, and pointers, plus a recon subagent's facts and open questions (the record first with ctx unit load, the repo for what the record lacked)
    2. DISCUSS: the dialogue; revealed facts, constraints, decisions, and reversals recorded as notes as they surface (ctx unit note add), and a wait opened where the work awaits someone (ctx unit wait on)
    3. DECIDE: the human's verdict is on the specification; the plan lands in the record as scopes begun (ctx unit scope begin), each with its objective, criteria, and plan lines, the specification and the execution blueprint among them
    4. GROUND: ground subagents verify the plan against the record and the repo; per-scope corrections return (ctx unit scope update with changed or wrong)
    5. AMEND: corrections land in place through each kind's own update with changed or wrong and its why; material changes return to the human
    6. EXECUTE: one subagent per scope (small same-shape scopes batch), each delegated as a lane (ctx unit lane delegate); parallel on independence; plan lines tick as steps finish (ctx unit plan tick); the change lands with its own checks, the docs delta riding it
    7. GUARDS: the mechanical checks green before any review (ctx unit check over the unit's records, ctx docs audit over the corpus and ctx docs check over the delta where the workspace keeps a corpus; the framing leak check: the loader names only the generic sections and the core restates no module's framing; the change's own checks)
    8. REVIEW+HARDEN+VERIFY: one fresh subagent; independent review, findings settled (ctx unit finding settle) and hardened, the guards re-proven
    9. LAND: one act after the gates green, the human's sign-off first (the shape lives in @git when the git package is installed; a PR-bound landing hands to its rhythm)
    10. SETTLE: notes no longer in front are let go (ctx unit note let-go), what the work taught is settled or replaced (ctx unit finding settle, ctx unit finding replace), and ctx unit check <unit> reads clean
    ground: the standards live in the record; banked before the work
  stamp: pass --rhythm="work <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)
  ```
  pinned `ctx rhythm show authoring` (a builtin copy printed from the binary's builtin text in the same layout; its stamp hint line is regenerated in the updated wording):
  ```
  @rhythm authoring
    use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships
    activation: propose
    1. WHAT: the extension's purpose, the human it serves, and the language the work truly needs are settled in the interview with the human
    2. DECLARE: the parts and their declarations are agreed with the human: commands, hooks, filters, data, needs, binaries, containers, laws, and rhythms
    3. SKELETON: ctx extension new <name> --lang=<none|sh|python|go> writes the lightest starting folder, and the human sees it
    4. BUILD: every declared part is written, and code is added only where the declarations cannot carry the act
    5. CHECK: ctx extension check <folder> reads pass on every row, or each failing row names its fix and is fixed
    6. TRY: the extension installs and runs in a scratch workspace on a real sample, before the human's own workspace changes
    7. INSTALL: on the human's explicit go, ctx extension install <folder> puts the extension in the workspace and its declarations recompose
    8. SETTLE: findings the authoring taught are settled or replaced (ctx unit finding settle, ctx unit finding replace), notes no longer in front are let go (ctx unit note let-go), and ctx unit check <unit> reads clean
  stamp: pass --rhythm="authoring <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)
  ```
  A builtin copy prints from the binary's builtin text in the same layout, its generated stamp hint line in the updated wording too.
- **Takes the place of**: `ctx rhythm show` (today's same verb, now from the copy's fields and not byte for byte of a file).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): show as today over records, a copy in effect, the generated stamp hint line updated to the stamp flag (named choice, question 44); the master's reading that show prints from fields in today's layout is provisional; question 42, question 44.

#### ctx rhythm current

- **Usage**: `ctx rhythm current <unit>`
- **Example**: `ctx rhythm current one-wave-records-and-commands`
- **Requires**: the unit exists.
- **Fills in**: none.
- **Refuses**: unit names nothing: `refused: current: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
- **Answers**: one line read from the unit's `rhythm_stamp` field: `rhythm in force: <name> at <N> <GATE>; next gate: <N+1> <GATE>: <outcome>`; at its last gate today's completed line `rhythm completed: <name> at its last gate <N> <GATE>`; with no stamp `rhythm none in force in <unit>: the design loop runs until the human confirms a rhythm (ctx rhythm list)`; when the stamp's step or gate matches no step of the effective rhythm while a copy is in effect, `rhythm stale: <name> <N> <GATE> matches no step of the effective rhythm; read it: ctx rhythm show <name>`; when no copy of the name is in effect now, `rhythm stale: <name> <N> <GATE> matches no step of the effective rhythm; no copy of <name> is in effect now: write it again (ctx rhythm write <name>)`, never a show that refuses (round two G). The `(entry <slug>)` parenthetical of today's line is dropped because the stamp holds name, step, and gate only (MCHECK answer eight; MC4b 11e1e56b).
  pinned stamped:
  `ctx rhythm current one-wave-records-and-commands`
  ```
  rhythm in force: work at 6 EXECUTE; next gate: 7 GUARDS: the mechanical checks green before any review (ctx docs audit over the corpus, ctx docs check over the delta; the framing leak check: the loader names only the generic sections and the core restates no module's framing; the change's own checks)
  ```
  pinned no stamp:
  `ctx rhythm current signup-city`
  ```
  rhythm none in force in signup-city: the design loop runs until the human confirms a rhythm (ctx rhythm list)
  ```
  pinned a stamp matching no step while a copy is in effect:
  `ctx rhythm current stale-u`
  ```
  rhythm stale: probe 2 SHUT matches no step of the effective rhythm; read it: ctx rhythm show probe
  ```
  pinned a stamp naming no copy in effect now:
  `ctx rhythm current piano-at-forty`
  ```
  rhythm stale: tidepool-own 2 BUILD matches no step of the effective rhythm; no copy of tidepool-own is in effect now: write it again (ctx rhythm write tidepool-own)
  ```
  pinned completed at the last gate:
  `ctx rhythm current piano-at-forty`
  ```
  rhythm completed: work at its last gate 9 DONE
  ```
- **Takes the place of**: `ctx rhythm current` (today's same verb, now reading the unit's `rhythm_stamp` field; the load prints this same line labeled `rhythm:` in place of its old `RHYTHM` block).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): a unit keeps today's stamp, a rhythm's name, a step's number, and its gate, carried by today's flag on any act that writes into the unit and on a lane's delegate, checked as today, the answer printing the next gate, stored as one field on the unit's record that `ctx rhythm current` reads; the field name `rhythm_stamp`, the shape (name, step, gate), the next-gate wording, and the dropped entry parenthetical are this table's named choices (questions 41, 43).

#### ctx rhythm write

- **Usage**: `ctx rhythm write <name> < rhythm.txt`
- **Example**: `ctx rhythm write work < work.md` (where `work.md` holds the text `ctx rhythm show work` prints)
- **Requires**: `<name>` a rhythm name (a letter or digit, then letters, digits, underscore, or dash); standard input the workspace's copy whole in the text show prints: `@rhythm <name>` at column 0 whose name equals the operand, `  use when: <trigger>` non-empty, `  activation: propose|auto`, one or more numbered steps `  <N>. <GATE>: <outcome>` numbered 1 to N in order, each gate upper case letters, underscores, or plus and unique in the rhythm, each outcome non-empty, optional two-space indented standing lines `  <name>: <text>` after the steps (`name` a letter or digit, then letters, digits, underscore, or dash), and the generated `stamp: pass --rhythm=...` hint line at column 0 accepted and ignored so the text show prints round-trips whole; trailing blank lines tolerated. No human's yes and no `--yes` flag; no flags beyond the name; no `--json`. The workspace's own copy is made or replaced; never an extension's or the builtin's copy. A write onto an out-of-use workspace copy brings the same record back to `in_use`. A malformed standing workspace record is repaired by the same write: the new version-one workspace record lands under a condition on the old raw bytes and one trace at `_trace/<name>/1` keeps those old raw bytes whole (its `change` `not_said`).
- **Fills in**: none.
- **Refuses**:
  - empty or whitespace-only input, a missing `@rhythm` line, a malformed header, activation, step, numbering, duplicate gate, standing line, or hint: `refused: rhythm write: the text is no rhythm; write @rhythm <name> at column 0 with use when, activation, and numbered steps (stdin)` (`ERR_INVALID_ARGUMENT`).
  - header name disagreeing with the operand: `refused: rhythm write: the header names <other>, not <name>; write one rhythm under its own name (stdin)` (`ERR_INVALID_ARGUMENT`).
  - a malformed name: `refused: rhythm write: <name> is not a rhythm name; a letter or digit, then letters, digits, underscore, or dash` (`ERR_INVALID_ARGUMENT`).
  - the rhythm declaration could not be read: `refused: rhythm write: a declaration the unit needs could not be read; check the declarations (ctx unit diagnose)` (`ERR_STORAGE_CORRUPT`).
- **Answers**: a new workspace copy: `wrote rhythm <name> (workspace), version 1: <M> steps` then `next: ctx rhythm show <name> reads it; stamp it on an act that writes into the unit (--rhythm="<name> <N> <GATE>")`; a replacement: `wrote rhythm <name> (workspace), version <V>: <M> steps` then the next line, the earlier version kept in the trace; a write onto an out-of-use workspace record adds after the first line `it is back in use` (the same record, no new name) then the next line; a repair of a malformed standing workspace record answers as a new copy (`version 1`) and its trace at `_trace/<name>/1` holds the old raw bytes.
  pinned replacement:
  `ctx rhythm write work < work.md`
  ```
  wrote rhythm work (workspace), version 3: 10 steps
  next: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm="work <N> <GATE>")
  ```
  pinned a return from out of use (the same record, no new name):
  `ctx rhythm write work < work.md`
  ```
  wrote rhythm work (workspace), version 4: 10 steps
  it is back in use
  next: ctx rhythm show work reads it; stamp it on an act that writes into the unit (--rhythm="work <N> <GATE>")
  ```
- **Takes the place of**: none (today a workspace rhythm is a file written by hand).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): `ctx rhythm write`, the workspace's own copy whole on standard input in the text show prints, made or replaced, refused when the text is no rhythm; a rhythm is a record with a trace; the operand matching the header, the layout, the ignored hint line, the answers, and the count `<M> steps` (lines of the rhythm's steps) are this table's named choices (question 40).

#### ctx rhythm remove

- **Usage**: `ctx rhythm remove <name>`
- **Example**: `ctx rhythm remove work`
- **Requires**: `<name>` the workspace's own copy exists; no command marks an extension's or the builtin's copy out of use (an extension's copy is removed by the extension's uninstall, the builtin stays in the binary).
- **Fills in**: none.
- **Refuses**:
  - no workspace copy of `<name>` exists: `refused: rhythm remove: <name> names no workspace rhythm; only the workspace's own copy is taken out of use (ctx rhythm list)` (`ERR_ENTITY_NOT_FOUND`), including when an extension or builtin copy of the name exists.
  - the standing workspace record is malformed: `refused: rhythm remove: the workspace rhythm <name> is malformed; write the workspace copy again to repair it (ctx rhythm write <name> < rhythm.txt)` (`ERR_STORAGE_CORRUPT`).
  - the rhythm declaration could not be read: `refused: rhythm remove: a declaration the unit needs could not be read; check the declarations (ctx unit diagnose)` (`ERR_STORAGE_CORRUPT`).
- **Answers**: sets the workspace copy's `status` to `out_of_use` in place with one trace holding the version as it stood; the record is kept, no name burnt, a copy under it (an extension's copy in use, then the builtin), if one exists, shows again, and a later `ctx rhythm write` brings the same record back to `in_use` (round two G: the answer promises no shipped copy when none exists). No `--why` and no `--yes` flag; the trace's why is empty and its `_change` not_said. On a workspace copy already out of use: rc 0 with one line `rhythm <name> is out of use already; nothing changes`.
  pinned:
  `ctx rhythm remove work`
  ```
  took rhythm work out of use; a copy under it, if one exists, shows again
  next: carry on; ctx rhythm write work brings it back
  ```
  pinned already out of use, rc 0:
  ```
  rhythm work is out of use already; nothing changes
  ```
- **Takes the place of**: none (today a workspace rhythm file deleted by hand).
- **Ruling or named choice**: human ruling of 2026-12-25 (A40): `ctx rhythm remove`, the workspace's copy taken out of use with a later write bringing it back, no name burnt, no removal record; the master's reading that remove keeps the record marked out of use is provisional; no `--why`, the already-out-of-use answer rc 0, and the wording are this table's named choices (question 40).

### 1.5 The five kinds' updates: the shared shape

The human ruling of 2026-12-25 (A40): `correct`, `looked`, and `remove` as acts on any address are not built. Each kind has its own update, today's word and today's shape: `ctx unit update`, `ctx unit scope update`, `ctx unit note update`, `ctx unit wait update`, and `ctx unit finding update`. Each update's full command row stands under its kind (unit update and scope update in 1.1; note update and wait update and finding update in 1.2), with its usage line, parts, refusals, answer, and pinned example; this section states the shape they share.

| Kind update | Operand | Parts (one per act) | Row |
|---|---|---|---|
| `ctx unit update` | `<unit>` | objective, title, outcome, part_of, repos, ref_units (`refs` removed by MASTER check 15) | 1.1 |
| `ctx unit scope update` | `<unit> [<scope>]` | objective, criteria, description, details, plan (line text and line tick), outcome, dropped_why, part_of, refs, title | 1.1 |
| `ctx unit note update` | `<unit> <note\|address>` | about only (a note's text never changes) | 1.2 |
| `ctx unit wait update` | `<unit> <wait>` | on, for, about, what, read_at, finding, why | 1.2 |
| `ctx unit finding update` | `<unit> <NAME>` | statement, reason, ruled_out, details, settled_in, digests, refs, withdrawn_why (`title` removed by MASTER check 15) | 1.2 |

The shared usage shape: `ctx unit <kind> update <operand> --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]`. Each update says changed or wrong with its why and takes one labelled part, an exact stretch to replace, or text added at the end: exactly one labelled part, exactly one of the three granular forms, and exactly one of `--changed` or `--wrong`. The shared granular layer and the trace of the whole piece as it stood are unchanged. Text parts take `--replace`/`--with`, `--add`, or `--set=<text>`; connection and reference parts take `--set=<value>`, except that `refs` takes `--set` of the whole list, `--add` of one address, or `--replace` of one address by another with `--with`, each address checked as a reference, and every reference-valued part refuses a reference to nothing in the core's own decision (section 3, question 20). Into a closed unit only `--wrong` is accepted (CORR verdict 11; not provisional, MASTER check 17). A concluded or dropped scope takes the same parts without reopening (MCHECK answer six). A scope's plan line is ticked by `ctx unit plan tick` and its tick is taken back by `ctx unit scope update --part=plan --line=<N> --set=unticked` (master answer smaller; question 23); a line ticked twice answers rc 0 saying it is ticked already. Each update's usage line carries its set-only clause, `(set-only parts take --set alone: <parts>)`: `repos`, `part_of`, `ref_units` on unit; `part_of` on scope; `settled_in`, `digests` on finding; `on`, `about`, `read_at`, `finding` on wait; `about` on note. A set-only part given `--add` or `--replace` refuses `refused: <kind> update: <part> takes --set alone; give one part and one form (--set) with --changed or --wrong` (note keeps its own next words) with `ERR_INVALID_ARGUMENT`. For `refs`, `--set`, `--add`, and `--replace` keep each address once in first-seen order and an equal add or replace answers unchanged. A scope `part_of` that would form a ring, itself or one of its own parts, refuses naming the chain; a unit part of its own scope or naming itself in `ref_units` refuses naming the ring; a stored ring is a break `ctx unit check` names rc 1, and the load's `next:` line ends at the ring naming the break command.

The answer states `updated <address>, part <part>: changed: <why> | it was wrong: <why>`, the before and now lines, the trace line, and `what refers to it: <addresses>`; refusals rename the act and keep the row wording (`refused: <kind> update: ...`). An update whose content equals what stands, whatever `--changed` or `--wrong` says (including a plan tick of an already ticked line), writes nothing, leaves the bytes and `_change` mark as they stood, and answers rc 0 with `unchanged <address>[(filled in: the scope in hand)], part <part>: nothing changes`, the before and now lines, `what refers to it: <addresses>` when any, and `next: carry on` (the next gate line after it when `--rhythm` was given), with no trace line and no trace or mark move. Every update's answer lists what refers to the changed address, the same list `ctx unit refers` reads on asking, the `what refers to it: <addresses>` line omitted when nothing refers to it; nothing is stored on the referrer, no `looked` field exists, no act says looked, and `ctx unit load` has no corrected-since part.

Nothing in a unit is ever removed: a note or a wait is let go, a finding is withdrawn, a scope is dropped, each with its why, and a note can be let go whatever it is about. Every unit module container declares `remove: "never"`, so no unit command removes a record and the unit module writes no removal record; the removal record and its trace stay in the foundation (table 3) for the modules that remove (the store's records, the docs' entries). A rhythm record is written whole only through `ctx rhythm write` (1.4); no `ctx unit update` reaches a rhythm; gates and the human's yes are a step's own words and the laws, nothing stored, so no update touches them.

Today's `ctx unit objective`, `ctx unit refs`, `ctx unit task update`, and `ctx unit finding update`'s old flags answer as quiet aliases in 2.1, a fact the new act requires and the old never took recorded as not said, never invented; an old flag an alias cannot carry refuses by name; the new verbs go on requiring it.

### 1.6 Reads

#### ctx unit load

- **Usage**: `ctx unit load <unit> [<page>] [--lane=<lane>] [--json]` and the kept refs form `ctx unit load refs <ref_1> ... <ref_N> [<page>]`
- **Example**: `ctx unit load signup-city`
- **Requires**: the unit; optional page number, 1 by default; `--lane` for a child loading its lane (its brief, the scope it was handed from, the unit's findings, and the open waits whose child is that lane under `OPEN WAITS` after `HANDED FROM`; its journal entries are not loaded, and nothing else is inside a lane); `--json` answers the load's sections as JSON, the data form the list aliases read and the docs nudge reads the kept JSON scopes in hand through (question 17). Old unit documents a cleanup still owes are skipped, so the load answers over the records that stand. The refs form reads the named units alone, read-only, and fires no load hooks (today's form kept, question 36). When stored scopes form a ring, the `next:` line ends at the ring and names the break command, never repeating the pair.
- **Fills in**: none.
- **Refuses**:
  - unit names nothing: `refused: load: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - lane names nothing: `refused: load: lane <lane> names nothing in unit <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - a page that is not a positive whole number: `refused: load: page <N> is not a page of unit <unit>; read from 1 (ctx unit load <unit> 1)` (`ERR_INVALID_ARGUMENT`).
- **Answers**:
  - One load for every reader, one content for every reader, paged as today: `ctx unit load <unit> [<page>]`; a page ends only where its budget ends (today's line target and byte budget, about 500 lines or 40KB; question 34), a small unit loads in one call; `load-pre` and `load-post` stay as today, and `load-end` fires after the last page with today's pairs (master answer one; hooks table Q3). Sections in order: the unit's objective and status (`active` or `closed`, the one pair of words stored and shown alike, ruled by the human at A40); `next:` the innermost scope in hand's chain, else the first waiting scope's chain, else `no open scope` (matching `ctx unit list`'s next line, round one at 8f010014 and round two E, dbd2c5a8); `NEW FROM OUTSIDE (shown until you act there)` for what arrived on a wait from outside (a handback, a lane's return), the wait saying on whom it was and where what came is read, each line with `read at <address>` and every time the load prints, an arrival's included, marked UTC as the events' are; an owner's own `ctx unit wait arrived` is not shown as new from outside (round two E, dbd2c5a8); `REFERENCED <unit> (read only)` for a unit a `ref_units` reference names, as its scopes' lines and the first line of each finding that stands, every line an address (`ref_units` in `--json` too, round two E, dbd2c5a8), the referenced unit's ride printing full addresses and no references and appending `; details: present` after the statement when the finding carries details, beside `PART OF <unit> <scope>` for a unit begun on another unit's scope; `IN HAND` each scope in full with objective, criteria, description, details, plan lines with ticks, the notes about it, and one `refs:` line of its references last after the notes when it carries any (a scope with none prints no `refs:` line); `WAITING (one line each)` with each line its objective, then `; next: <its first unticked plan line>` when one stands unticked, then `; 1 note` or `; N notes` when notes in front are about it (a waiting, concluded, or dropped scope's line is unchanged by references); `OPEN WAITS` each open wait whatever it is about, once, its on-phrase naming a lane child as `on lane <lane>` and a unit child as `on unit <unit>`; `ABOUT NO SCOPE` notes; `FINDINGS` only the findings that stand (a replaced or withdrawn finding leaves the front, round two E, dbd2c5a8), all and whole, each printing one `refs:` line of its references after its `said by` line when it carries any and never what a finding digested (a finding with none prints no `refs:` line), one short mark `details: present` on a standing finding that carries details and never the details text (no mark when details are empty, and a lane load prints the same mark while a referenced unit's ride keeps the first line only and appends `; details: present` after the statement when the finding carries details), with stored `not_said` rendered as the plain words `not said` (round two G); `CONCLUDED OR DROPPED (one line each)` outcome or drop reason; `FROM BEFORE THE CHANGE` old entries shown apart (the container word `entry`, today's real address `unit#<unit>/entry/<slug>` with no alias; a lane's old entries are its `journal` container) with a footer naming how many and the read of one whole; and the rhythm line: the one line `ctx rhythm current <unit>` prints over the stamp, labeled `rhythm:`, in force, completed, stale, or none (the none line when the unit carries no stamp; no `RHYTHM` block; MCHECK answer eight; a named choice, question 43). There is no `CORRECTED SINCE` section: no load line follows what refers to an updated thing, and `ctx unit refers` reads referrers on asking. Every page's map block ends with the legend line `legend: ~/ stands for unit#<unit>/ (ctx unit get prints the full address)`; the record text load (main and lane) prints the viewed unit's own `unit#<unit>/` addresses as `~/` under it, another unit's and `file#`, `store#`, `docs#` addresses staying full and a literal `~/` in stored prose printing unchanged, while the kept refs form prints no legend and keeps full addresses and `--json` keeps its keys and full addresses, a finding's JSON object carrying `has_details` true when details are non-empty and false when empty, after `refs` and before the mechanical fields in the load's finding objects and in the inline ride finding objects, and never the details text (round four, ruling of 2026-12-28); a note's or old entry's references stay unprinted in the text load, its JSON object carrying `refs` (round four, ruling of 2026-12-28). Every time the load prints, an arrival's included, is marked UTC as the events' are.
  - No stale-plan hint in plain ctx (ruling D at A35; the harness asks at its own last act). A note written into a scope from another unit shows as a note about that scope with nothing marking it new; an update's answer lists what refers to the changed thing, and nothing marks it at a later load (ruling on no writer, section 4).
  - Pinned (replay scenario 1 step 5, with the hint line removed by ruling D):
    ```
    unit signup-city: The welcome mail greets a reader with the city typed on the signup form
      status: active; part of: nothing
    next: the unit > find-the-drop
    IN HAND
      find-the-drop (part of the unit): Find where the city is lost between the form and the welcome mail
        plan:
          1. [ ] find where the city is dropped
          2. [ ] copy city into the contact
          3. [ ] test the welcome mail with a city and with none
        note n1: The form posts city, but the subscribe handler copies only name and email into the contact record
    WAITING (one line each)
      unsubscribe-name (part of nothing): The unsubscribe page greets the reader by name
    FINDINGS
      none
    rhythm: rhythm none in force in signup-city: the design loop runs until the human confirms a rhythm (ctx rhythm list)
    ```
  - Pinned waiting lines (ruling of 2026-12-28; the objective always, then `; next: <its first unticked plan line>` when one stands unticked, then `; 1 note` or `; N notes` when notes in front are about it; old entries never count; a note about several scopes counts on each waiting one; in-hand, concluded, and dropped scope lines are unchanged):
    ```
    WAITING (one line each)
      find-the-drop (part of the unit): Find where the city is lost between the form and the welcome mail; next: copy city into the contact; 2 notes
      calibrate (part of the unit): Calibrate both sensors against dry and soaked soil; 1 note
      unsubscribe-name (part of nothing): The unsubscribe page greets the reader by name
      wire-sensors (part of the unit): Wire two sensors to the ESP32
    ```
  - Pinned referenced-unit ride and lane handed-from waiting lines (same ruling): a referenced unit's waiting scope prints the same waiting text after its full scope address and loads that unit's notes for the count, while in hand, concluded, and dropped ride lines keep `<address>: <objective>`; a lane load's handed-from block prints the waiting text when its scope is waiting and adds no waiting section:
    ```
    REFERENCED team-handbook (read only)
      unit#team-handbook/scope/style-guide: Follow the house style; next: write the headings; 2 notes
      unit#team-handbook/scope/in-hand: In hand ride aim
    HANDED FROM style-guide: Follow the house style; next: write the headings; 2 notes
    ```
  - Pinned load references, legend, and compression (round four, ruling of 2026-12-28: a standing finding and an in-hand scope print their references as a get prints them and never what a finding digested):
    ```
    WRITE SCOPE: unit signup-city + repos: []; referenced units: team-handbook (READ-ONLY)
    legend: ~/ stands for unit#signup-city/ (ctx unit get prints the full address)
    ```
    ```
    IN HAND
      find-the-drop (part of the unit): Find where the city is lost
        plan:
          1. [ ] find where the city is dropped
        note n1: The form posts city
        refs: ~/entry/2026-12-20-decision, file#web/src/signup.ts
    FINDINGS
      CITY_OPTIONAL: Each person has 25 days of paid leave a year
        status: stands
        why: the contract says 26 days; 25 was misread
        ruled out: Storing the raw typed string
        settled in: find-the-drop
        said by: human
        refs: ~/finding/CITY_OPTIONAL, file#web/src/signup.ts
        details: present
    ```
    The legend line sits after WRITE SCOPE on every page and its blank line ends the map block; the owned prefix shortens only the viewed unit's own `unit#<unit>/` addresses in the text load (main and lane), while another unit's address and `file#`, `store#`, `docs#` addresses stay full. A finding with none prints no `refs:` line and an in-hand scope with none prints no such line; a finding without details prints no `details:` mark, and a finding with details prints the one mark line and never the details text; a waiting, concluded, or dropped scope's line is unchanged; a referenced unit's ride prints `  unit#team-handbook/finding/STYLE: The style guide is settled; details: present` when the finding carries details, with full addresses and no references and never the details text, and prints no mark when the finding carries none; a lane load prints its findings' references and the same details mark the same way. `ctx unit get` prints the full addresses, the digests the load never prints, and the finding's details block whole under its own label: `  refs: unit#signup-city/finding/CITY_OPTIONAL, file#web/src/signup.ts`, `  digests: unit#signup-city/note/n1`, and `  details:` followed by its indented lines. The kept refs form prints no legend and keeps full addresses; `--json` keeps its keys and full addresses, carries `has_details` true or false on a finding and never the details text.
  - Pinned old entries apart and taken apart lines (replay scenario 6 step 14; the last footer line is ruling M's, wording this table's named choice, question 34):
    ```
    CONCLUDED OR DROPPED (one line each)
      [concluded] wire-sensors: two capacitive sensors on the ESP32, readings every 10 minutes
      [concluded] calibrate: Calibrated: dry 3.1 V, soaked 1.4 V on both sensors, the box shaded against drift
      [dropped] solar-power: the human: waits for spring
      [dropped] winter-storage: the human: waits for spring
    FROM BEFORE THE CHANGE (old entries, shown apart; they leave when digested or let go)
      2026-10-02-boot-a1 [boot]: Boot at A1: unit begun, wire-sensors first
      2026-10-02-event-1796100001 [receipt]: backlog/wire-sensors: DONE (two capacitive sensors on the ESP32, readings every 10 minutes)
      read one of the 2 old entries whole: ctx unit get unit#garden-sensors/entry/2026-10-02-boot-a1
    ```
  - Pinned lane load (A40 lane ruling; the lane's load reads its brief, the scope it was handed from, the unit's findings, and the open waits whose child is that lane under `OPEN WAITS` after `HANDED FROM`; its journal entries are not loaded, and nothing else is inside a lane):
    ```
    lane write-export of unit orders-csv: Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed
      report sections: CHANGED, TESTS
    HANDED FROM export-command: A command export-orders --month=YYYY-MM writing date, number, customer, total
      criteria: make test passes with a fixture month
    OPEN WAITS
      w3 on lane write-export, for Send the export again (about export-command)
    FINDINGS
      none
    ```
    An open wait whose child is a lane prints the lane's name in the unit load and in the lane's own load: `w3 on lane silent-lane, for Never reports (about wire)`; a wait whose child is a unit prints `on unit <unit>`, and a wait with no child keeps its stored on word; another lane's wait is not shown in a lane's own load.
  - Pinned rhythm line (the one line `ctx rhythm current` prints, labeled `rhythm:`; the old multi-line `RHYTHM` block is gone with the containers gate and rhythm and the word in advance, A40):
    ```
    rhythm: rhythm in force: work at 6 EXECUTE; next gate: 7 GUARDS: the mechanical checks green before any review (ctx docs audit over the corpus, ctx docs check over the delta; the framing leak check: the loader names only the generic sections and the core restates no module's framing; the change's own checks)
    ```
    with no stamp:
    ```
    rhythm: rhythm none in force in signup-city: the design loop runs until the human confirms a rhythm (ctx rhythm list)
    ```
  - Pinned new-from-outside arrival (replay scenario 3 step 21 adapted, no writer field; the wait says on whom it was and where it is read):
    ```
    NEW FROM OUTSIDE (shown until you act there)
      orders-export: handback on w1 (on unit orders-csv), 2026-12-16 09:10 UTC: export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a
        read at unit#orders-csv
    ```
  - Pinned ring next line (stored scopes forming a ring): `next: ring: the unit > wire > calibrate > wire; break it with ctx unit scope update garden wire --part=part_of --set=none`.
- **Takes the place of**: `ctx unit load` (today's paged load and its refs form answer as this one) and `ctx unit board` (ruling F: board answers as the load).
- **Ruling or named choice**: draft READS; master answer one (the load keeps its pages as today, `ctx unit load <unit> [<page>]`, a page ending only where its budget ends, the new sections in the draft's order, a lane's load likewise; load-end after the last page with today's pairs; load-pre and load-post stay as today); human ruling of 2026-12-25 (A40): the lane is one record inside its unit with its brief, report, and scope handed from, and its journal entries records inside it, nothing else, so a lane's load reads its brief, the scope it was handed from, and the unit's findings (master answer two taken back; A40 lane ruling); the unit's status words active and closed, stored and shown alike (A40); entry and journal are the stored words (A40); the rhythm part of the load is the one line `ctx rhythm current` prints (A40); no corrected-since part and no looked act (A40); ruling D at A35; ruling M (an old entry shows as one line apart with a footer naming how many and the read of one whole; keys under a unit that fit no declaration are skipped with one counted line naming the sweep's dry run; the load lists by container; a wait shows once); ruling on no writer (section 4); finding RECORD_LOAD_AND_WINDOW_FLOOR; replay scenarios 1, 3, 5, 6; ruling K; questions 17 (`--json`), 34 (footer wording and page budget), 36 (the refs form), 43 (the rhythm line label); round four, ruling of 2026-12-28: the finding details mark `details: present` and `has_details` in the machine form are named choices of the build.

#### ctx unit get

- **Usage**: `ctx unit get <address>... [--json]`
- **Example**: `ctx unit get unit#invoice-numbers/finding/INVOICE_NUMBER unit#invoice-numbers/finding/COUNTER_LOCK`
- **Requires**: one or more addresses, read in one command (a command costing the agent a round trip to the model, draft item 8); old addresses keep answering (renamed names through the one renaming rule); a lane address reads the lane record, its brief, its journal entries, its report, and a report section (`unit#<unit>/lane/<lane>`, `/brief`, `/journal/<slug>`, `/report`, `/report/<SECTION>`); a lane report never written refuses rc 1 with the named report miss rather than an empty success, in text, `--json`, old path, `ctx lane show`, `ctx lane report` view, and history, while a report section absent from a written report or asked of an unwritten one keeps `names nothing`; a lane's journal with no entries answers one line, `<address>: no journal entries yet`, rc 0; a reopened active unit omits its stored outcome while it is active, in text and `--json`, and prints it again once closed; a rhythm record is read with its rhythm verbs (`ctx rhythm show <name>`), not with `ctx unit get`; the old path form `<unit>/<kind>/<id>` is accepted as an alias of the address form, with `task` translated to `scope`, `entry` kept, and the other kind words kept (named choice, question 18); `--json` stays where today's verb has it and prints the entity or entities as JSON as today, under the address form and under the old path form alike (master answer smaller; question 17); one command reads addresses in the given order across owners (`unit#`, `store#`, `docs#`), a mixed-owner list prints each answer in order in text and as a JSON array under `--json`, and a removed store record or docs entry answers removed with its why and at from its removal record at rc 0.
- **Fills in**: none.
- **Refuses**:
  - an address names nothing: `refused: get: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - a lane report never written: `refused: get: lane report unit#<unit>/lane/<lane>/report is not written yet; write it (ctx unit lane report <unit> <lane>)` (`ERR_ENTITY_NOT_FOUND`), in text, `--json`, old path, `ctx lane show`, and `ctx lane report` view; `ctx unit history` of it refuses `refused: history: lane report unit#<unit>/lane/<lane>/report is not written yet; write it (ctx unit lane report <unit> <lane>)`; a report section absent from a written report, or asked of an unwritten one, keeps `refused: get: <address> names nothing; check the address`.
  - an old document address standing beside the records (a cleanup-owed drawer): `refused: get: an old document stands at '<key>' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)` (`ERR_SCHEMA_VIOLATION`), pinned with `ctx unit get active-recency/state`; an old document whose key does not stand still answers names nothing.
  - a removed thing (a store record or a docs entry) is not refused: it answers removed with why and at (draft: an address always answers; the answer names its status and why, not a refusal). Nothing in a unit is removed (A40): a note let go, a wait let go, a finding withdrawn, and a scope dropped answer at their addresses with their status and why.
- **Answers**:
  ```
  <address>: <summary line>
    status: <stands|withdrawn: why|...>
    why: <reason>
    said by: <said-by>
    settled in: <scope|no scope>
    ...
  ```
  pinned (replay scenario 2 step 25):
  ```
  unit#invoice-numbers/finding/INVOICE_NUMBER: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January
    status: stands
    why: the human: the bank import reads a slash; the timing is unchanged
    settled in: numbering-scheme
  unit#invoice-numbers/finding/COUNTER_LOCK: The counter is read and raised under a row lock in the database
    status: withdrawn: settled too early: Ledgerly writes through one SQLite connection, so two sends cannot interleave
    why: two invoices sent at the same moment could take the same number
    settled in: numbering-scheme
  ```
  (The example's first statement line is the replay's; the table pins the shape, the statement text is the finding's own.)
  removed store record or docs entry, pinned:
  ```
  store#notes/n2: removed
    why: the memo was let go
    at: 2026-12-25T09:40:03.120544Z
  docs#workspace/handbook/pitfalls/P1: removed
    why: the pitfall was retracted
    at: 2026-12-25T09:41:03.120544Z
  ```
  with `--json` one object `{"address","status":"removed","why","at"}` (a JSON array when several addresses are read); a mixed list prints each item's text or JSON item in the given order. A stored `not_said` token in a displayed why field (`reason`, `withdrawn_why`, `dropped_why`, `left_why`) renders as the plain words `not said` in text and JSON, never as `not_said`; the stored bytes stay unchanged (round two G). A finding that carries details prints them whole under their own label `details:` with its indented body after its refs line, and its JSON object carries `"details":"<body>"` as a stored block; a finding with none prints no `details:` block and its JSON has no `details` value. A lane's journal with no entries prints `unit#<unit>/lane/<lane>/journal: no journal entries yet` rc 0, and its `--json` is `{"address":"unit#<unit>/lane/<lane>/journal","container":"journal","name":"<lane>","entries":[]}`; with entries the journal JSON's `entries` array carries each entry as a journal entry object in stored field order (address, container, name, its fields, the four mechanical fields); a report section's JSON is `{"address":"unit#<unit>/lane/<lane>/report/<SECTION>","container":"lane","name":"<SECTION>","text":"..."}`, the section alone.
- **Takes the place of**: `ctx unit get` (today's path form `<unit>/<kind>/<id>` accepted and answering as the address form), `ctx unit finding show`, `ctx unit task show`, `ctx unit entry show`, `ctx lane show`.
- **Ruling or named choice**: draft READS (get of one address or of several in one command); task build-the-record-as-pieces part 6 (old addresses answering beside the new; one renaming rule; no pointer rewritten); human ruling of 2026-12-25 (A40): reading a lane takes no lane command, `ctx unit get` reads the brief, the journal, and the report at the lane's address; entry and journal are the stored words; replay scenario 2 step 25, scenario 3 step 22; master answer smaller (`--json` stays where today's verb has it); old path form accepted as alias: named choice (question 18).

#### ctx unit history

- **Usage**: `ctx unit history <address>`
- **Example**: `ctx unit history unit#team-handbook/finding/HOLIDAY_DAYS`
- **Requires**: an address; reads the traces of the thing in place (no trace for a write leaving the bytes equal). A record of a container that is never removed and a rhythm's out-of-use change keep their traces. Every history line's time is marked UTC. The `before:` text is what stood in that part or `none` where the part stood empty, never another part's text; refs shows its old addresses or none, and a plan line its old tick. A status move whose trace names no part reads `part status` for every kind (unit, scope, note, wait, finding): the answer names `part status` when the record's status differs across that trace (round two G), and a drop, a let go, or a withdrawal shows its act and why from the record (`dropped: <why>`, `let go: <why>`, `withdrawn: <why>`) while the stored trace mark stays as written. A finding update on part `details` writes its trace with the part `details` (or `details (exact stretch)` / `details (text added at the end)` for those two forms) and the whole old record, so the history line shows the change and the old block body after `before:`. A store record's history names each changed field and refs with its old value, and a removed record ends `removed at <ISO Z>: <why>` with no not-said line; a store declaration history resolves `store#containers/<name>` and answers its field lines or `no traces`; a lane's brief, report, and report section histories show that part alone.
- **Fills in**: none.
- **Refuses**: address names nothing: `refused: history: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`); an old document address standing beside the records (a cleanup-owed drawer): `refused: history: an old document stands at '<key>' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)` (`ERR_SCHEMA_VIOLATION`).
- **Answers**:
  ```
  history of <address>
    <time> UTC <part|change>, <changed: ...|it was wrong: ...>; before: <text>
  ```
  pinned (replay scenario 4 step 20):
  ```
  history of unit#team-handbook/finding/HOLIDAY_DAYS
    2026-12-17 14:40 UTC part statement, it was wrong: the contract says 26 days; 25 was misread; before: Each person has 25 days of paid leave a year
    2026-12-17 14:42 UTC part statement, it was wrong: the earlier correction read the draft contract; the signed contract says 25; before: Each person has 26 days of paid leave a year
  ```
  pinned new forms (round five task 7):
  ```
  history of unit#garden/scope/wire
    2026-12-29 12:54 UTC part description, changed: first; before: none
    2026-12-29 12:54 UTC part refs, changed: b; before: unit#pump
  history of unit#garden/scope/winter
    2026-12-29 12:54 UTC part status, dropped: nowhere; before: waiting
  history of unit#garden/wait/w1
    2026-12-29 12:54 UTC part status, let go: no budget; before: open
  history of unit#garden/finding/SENSOR_MODEL
    2026-12-29 12:54 UTC part status, withdrawn: wrong material; before: stands
  history of store#memo/m2
    2026-12-29 12:53 UTC part title, not said; before: Second memo
  history of store#containers/memo
    no traces
  history of unit#garden/lane/read-datasheet/report/RESULT
    2026-12-29 12:53 UTC part report/RESULT, not said; before: 3.3 V supply
  ```
- **Takes the place of**: none (today no verb reads a thing's traces).
- **Ruling or named choice**: draft READS (history of one thing); task build-the-record-as-pieces part 4 (a trace named by the record's name and the version it replaced, holding the whole record as it stood); finding CORRECTIONS_AS_SETTLED (trials of corrections stay readable); replay scenario 4 step 20, scenario 6 step 16; cross-pass decisions (the trace scope is the full record name, the caller is one line field `kind:id` omitted when unsaid, the fingerprint is bare 64 lowercase hex, and the stored form is table 3's record grammar with JSON a view).

#### ctx unit refers

- **Usage**: `ctx unit refers <address> [--all] [--json]`
- **Example**: `ctx unit refers unit#team-handbook/finding/HOLIDAY_DAYS`
- **Requires**: an address; reads what refers to it: every REF or REFS line naming it; for a unit's own address `unit#<unit>` it reads every ref into that unit and every unit whose reference units name it (today's unit target); the active units by default and `--all` every unit closed included (today's refs-to flag kept); `--json` prints the rows as JSON as today (master answer smaller; question 17). The unit address, `--all`, and the no-referrer refusal are this table's named choices read from today's refs-to (question 36). Every update's answer lists this same list when it corrects a thing something refers to; refers reads it on asking and no load line keeps it.
- **Fills in**: none.
- **Refuses**:
  - address names nothing: `refused: refers: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - an old document address standing beside the records (a cleanup-owed drawer): `refused: refers: an old document stands at '<key>' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)` (`ERR_SCHEMA_VIOLATION`).
  - nothing refers to the address (today's refs-to never returned an empty success): `refused: refers: nothing refers to <address>; check the address or read it whole (ctx unit get <address>)` (`ERR_ENTITY_NOT_FOUND`); when the target's unit is closed and `--all` is not given, the same refusal reads `refused: refers: nothing refers to <address>; closed units were left out (add --all); check the address or read it whole (ctx unit get <address>)`.
- **Answers**:
  ```
  what refers to <address>:
    <referring addresses>
  ```
  pinned (replay scenario 4 step 21):
  ```
  what refers to unit#team-handbook/finding/HOLIDAY_DAYS:
    unit#onboarding-week/finding/WELCOME_PACK
  ```
  With `--json` the rows as JSON, today's refs-to shape (one row per referrer: unit, kind, id, and ref value).
- **Takes the place of**: `ctx unit refs-to`.
- **Ruling or named choice**: draft READS (what refers to a thing); human ruling of 2026-12-25 (A40): the update's answer still lists what refers to the corrected thing, what refers to a thing and a thing's history are read on asking, and no line follows referrers at a load; replay scenario 4 step 21; master answer smaller (`--json` stays where today's verb has it); named choices question 17 and question 36 (unit address and `--all` today's meanings; no-referrer refusal).

#### ctx unit events

- **Usage**: `ctx unit events <unit>`
- **Example**: `ctx unit events invoice-numbers`
- **Requires**: the unit.
- **Fills in**: none.
- **Refuses**: unit names nothing: `refused: events: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
- **Answers**:
  ```
  events of <unit> in order of time:
    <time> <kind>: <text or detail>
  ```
  Every kind: `unit begun` with the objective; `unit closed` with the outcome; `reopened unit#<unit>` with changed or wrong and why; `updated unit#<unit>, part <part>` with changed or wrong and why; `scope <name> begun` (with ` for later` where waiting) with the objective; `scope <name> turned to` (no text); `scope <name> parked` (no text); `scope <name> concluded` with the outcome; `scope <name> dropped` with the why; `reopened unit#<unit>/scope/<name>` with changed or wrong and why; `updated unit#<unit>/scope/<name>, part <part>` with changed or wrong and why; `plan of <scope>: added <lines>`; `plan of <scope>: ticked <lines>`; `note <id>` with the text; `note <id> let go` with the why; `updated unit#<unit>/note/<id>, part <part>` with changed or wrong and why; `wait <id> on <on>` with for what; `wait <id> arrived` with what came; `wait <id> let go` with the why; `updated unit#<unit>/wait/<id>, part <part>` with changed or wrong and why; `finding <NAME> settled` with the statement; `finding <NAME> replaces <old>[, <old>]` with the statement; `finding <NAME> withdrawn` with the why; `updated unit#<unit>/finding/<NAME>, part <part>` with changed or wrong and why; `lane <lane> delegated` with the goal; `lane <lane> journal entry <slug>` with what was recorded; `lane <lane> report written` with its sections. A scope reopened reads `reopened unit#<unit>/scope/<name>, changed: <why>` (or `it was wrong: <why>`), never as an update of its status. A lane's journal entries and its report are reported as the lane's events; reading a lane's journal takes `ctx unit get` of its journal entries. Events of one minute sort by full timestamp, then key, then version, then sequence, while the line displays the minute (round two E, dbd2c5a8); a stored `not_said` why renders as `not said` (round two G).
  pinned (replay scenario 2 step 24, the corrected line renamed to the update):
  ```
  events of invoice-numbers in order of time:
    2026-12-15 10:02 UTC unit begun: Ledgerly gives invoice numbers that restart each year and have no gaps
    2026-12-15 10:04 UTC scope numbering-scheme begun: Settle how an invoice number is formed and when it is given
    2026-12-15 10:06 UTC note n1: The number should show the year, like 2026-0001
    2026-12-15 10:08 UTC note n2: Today a draft takes the next number when it is created; deleting a draft leaves a gap
    2026-12-15 10:10 UTC scope when-a-number-is-given begun: Decide whether a number is given at draft or at sending
    2026-12-15 10:12 UTC finding NUMBER_AT_SENDING settled: A draft has no number; an invoice takes the next number when it is sent
    2026-12-15 10:14 UTC scope when-a-number-is-given concluded: Numbers are given at sending; drafts carry none
    2026-12-15 10:16 UTC finding YEAR_PREFIX settled: The number is YEAR-NNNN and the counter restarts at 1 each January
    2026-12-15 10:18 UTC finding COUNTER_LOCK settled: The counter is read and raised under a row lock in the database
    2026-12-15 10:20 UTC scope old-invoices begun for later: Decide what happens to the 2025 invoices already issued
    2026-12-15 10:22 UTC note n3: Selin may need the 2025 numbers unchanged, they are in filed returns
    2026-12-15 10:24 UTC wait w1 on Selin: whether issued 2025 numbers may change
    2026-12-15 10:26 UTC plan of numbering-scheme: added write the counter and its test
    2026-12-15 10:30 UTC finding COUNTER_LOCK withdrawn: settled too early: Ledgerly writes through one SQLite connection, so two sends cannot interleave
    2026-12-15 10:32 UTC wait w1 arrived: Selin: issued numbers never change; the 2025 invoices keep their numbers
    2026-12-15 10:34 UTC scope old-invoices concluded: Nothing is renumbered: 2025 invoices keep their numbers and 2026 starts at 1
    2026-12-15 10:36 UTC scope credit-notes begun: Decide whether credit notes share the invoice counter
    2026-12-15 10:38 UTC scope credit-notes parked
    2026-12-15 10:40 UTC finding INVOICE_NUMBER replaces YEAR_PREFIX, NUMBER_AT_SENDING: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January
    2026-12-15 10:44 UTC updated unit#invoice-numbers/scope/credit-notes, part part_of, changed: the human wants invoices finished first; credit notes are a question of their own
    2026-12-15 10:46 UTC plan of numbering-scheme: ticked write the counter and its test
    2026-12-15 10:46 UTC scope numbering-scheme concluded: Numbers are given at sending as YEAR/NNNN; commit 91be0d2
  ```
- **Takes the place of**: none (today's journal in order had no verb; `ctx unit entry list` is the closest).
- **Ruling or named choice**: draft READS (the events of a unit in order of time); finding JOURNAL_BECOMES_NOTES_AND_WAITS point 3 (the events of a unit in order of time are a reading put together when asked); human ruling of 2026-12-25 (A40): the unit's ending act is close, the update answers as each kind's own update, and a lane's records are delegate, record, and report; replay scenario 2 step 24, scenario 7 step 22; the lane event names are this table's provisional choice (question 52); round five task 7: a reopened scope reads reopened in the events, and every history line and load time is marked UTC.

#### ctx unit search

- **Usage**: `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]`
- **Example**: `ctx unit search calendar --unit=team-handbook`
- **Requires**: the query first as today (`"<query>"`; a query cannot begin with a dash); `--unit=<unit>` any one unit, closed ones included; `--all` every unit as today (no `--unit` beside it); `--type` keeps one entity type as today; `--mode` takes `exact`, the one mode and the default; `--limit` a positive whole number, default 20; `--json` answers the rows as JSON as today (the master answer smaller: today's spelling stays the one spelling, the query first with `--unit`, and no second form; all today's flags kept; `--text` is not a spelling of this table; question 16, question 17).
- **Fills in**: none.
- **Refuses**:
  - an empty query: `refused: search: the query is empty; give a query ("<query>")` (`ERR_INVALID_ARGUMENT`).
  - `--all` beside `--unit`: `refused: search: --all and --unit name two scopes; give one` (`ERR_INVALID_ARGUMENT`); an unknown flag, a bare value form, a retired positional unit, `--entity`, and `-l`: `refused: search: <problem>; read the shared search syntax in ctx unit help search` (`ERR_INVALID_ARGUMENT`), pinned with `ctx unit search calendar --tree` printing `refused: search: unknown flag --tree; read the shared search syntax in ctx unit help search`.
  - an unknown mode: `refused: search: fuzzy is not a mode; the one mode is exact` (`ERR_INVALID_ARGUMENT`).
  - unit names nothing: `refused: search: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`), today's `--unit` refusal kept.
  - zero hits is rc 0.
- **Answers**:
  ```
  search <unit> for '<query>':
    <address> [<label>]: <line>
  ```
  Labels (every label is bracketed): `[in front]`, `[stands]`, `[no longer stands: <reason>]`, `[old entry, in front]`, `[old entry, digested by finding <NAME>]`, `[concluded]`, `[dropped]`; a removed thing (a store record or a docs entry, the modules that remove) is never found by a search and no removed label prints; what is stored in a unit and no longer stands (a note let go, a finding withdrawn, a scope dropped or concluded) is labelled.
  pinned (replay scenario 4 step 22, with the master answer's spelling `ctx unit search calendar --unit=team-handbook`; n7 was removed in the replay under the old act, nothing in a unit is removed at A40, and no removed label prints):
  ```
  search team-handbook for 'calendar':
    unit#team-handbook/note/n6 [in front]: Leave requests go through the shared calendar
  ```
  pinned old and new together (replay scenario 6 step 7, with the master answer's spelling `ctx unit search sensor --unit=garden-sensors`):
  ```
  search garden-sensors for 'sensor':
    unit#garden-sensors/note/n1 [no longer stands: left with calibrate]: Sensor A: dry soil reads 3.1 V, soaked soil 1.4 V, shade lid on
    unit#garden-sensors/finding/SENSOR_MODEL [stands]: Capacitive v1.2 sensors, not resistive ones, since resistive probes corrode within a season
    unit#garden-sensors/finding/SECOND_SENSOR_BED [stands]: The second sensor sits in bed 3, the tomatoes
    unit#garden-sensors/entry/2026-10-02-boot-a1 [old entry, in front]: Boot at A1: unit begun, wire-sensors first
    unit#garden-sensors/entry/2026-10-02-event-1796100001 [old entry, in front]: backlog/wire-sensors: DONE (two capacitive sensors on the ESP32, readings every 10 minutes)
    unit#garden-sensors/entry/2026-10-05-asked-pelin-which-bed [old entry, digested by finding SECOND_SENSOR_BED]: Asked Pelin which bed gets the second sensor. THREAD: Pelin answers
    unit#garden-sensors/scope/wire-sensors [concluded]: Wire two sensors to the ESP32
    unit#garden-sensors/scope/calibrate [concluded]: Calibrate both sensors against dry and soaked soil
  ```
- **Takes the place of**: `ctx unit search` (same verb, same spelling and flags; master answer smaller).
- **Ruling or named choice**: draft READS (search, which labels what no longer stands); finding CORRECTIONS_AS_SETTLED as ruled at A35 (search labels what is stored and never a removed thing; removal stays for the modules that remove); human ruling of 2026-12-25 (A40): nothing in a unit is removed, a note or a wait let go, a finding withdrawn, a scope dropped; task build-the-record-as-pieces part 6 (old addresses and the one renaming rule); replay scenario 4 step 22, scenario 6 step 7; master answer smaller (today's spelling stays the one spelling, the query first with `--unit`, no second form; `--json` stays); the flags' fate is question 16, the machine form question 17.

#### ctx unit check

- **Usage**: `ctx unit check <unit> [<container>]`
- **Example**: `ctx unit check garden-sensors`
- **Requires**: the unit; optional container name (a declared container of the unit module); checks each record against its declaration (fields, moves, and the rules the declaration states), including a scope parent ring stored in the records, a unit part of its own scope, and a unit naming itself in `ref_units`; old unit documents standing beside the records (the keys `state`, `backlog`, `knowledge`, `journal`, and `lanes/<lane>/recipe`, `lanes/<lane>/journal`, and `lanes/<lane>/report`) are skipped, so the check answers over a drawer whose cleanup is still owed and counts only the records that stand; `ctx unit check` covers only the unit module's records, not the rhythm module's container (a malformed rhythm record is refused at write by `ctx rhythm write` and counted by the migration dry run).
- **Fills in**: none.
- **Refuses**:
  - unit names nothing: `refused: check: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - container name not declared: `refused: check: notes is not a declared container; see the declarations (ctx unit check garden-sensors)` (`ERR_INVALID_ARGUMENT`), pinned with `ctx unit check garden-sensors notes`.
  - a record breaking its declaration (the check prints a header and every break, rc 1): `unit <unit>: <N> records break their declarations` then one line per break `refused: check: <address>: <rule> (see the declaration of <container>)`, pinned with one break: `unit garden-sensors: 1 records break their declarations` then `refused: check: unit#garden-sensors/scope/calibrate: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)` (`ERR_INVALID_ARGUMENT`; question 15: reuse the four codes, and a declaration break reports `ERR_INVALID_ARGUMENT` until the contract's check code lands in step three).
  - a stored scope ring: `unit <unit>: 1 records break their declarations` then `refused: check: unit#<unit>/scope/<scope>: part_of forms a ring: <chain> (see the declaration of scope)` (`ERR_INVALID_ARGUMENT`), pinned with `unit garden: 1 records break their declarations` then `refused: check: unit#garden/scope/wire: part_of forms a ring: wire > calibrate > wire (see the declaration of scope)`. A unit part of its own scope or naming itself in `ref_units` is a ring break too (`part_of forms a ring: the unit > <scope>` or `ref_units forms a ring: <unit> names itself`, container `unit`).
- **Answers**:
  ```
  checked unit <unit> against the declarations: <N> records, every one as declared
  ```
  pinned (replay scenario 6 step 8):
  ```
  checked unit garden-sensors against the declarations: 13 records, every one as declared
  ```
- **Takes the place of**: none (today `ctx store check` checks the store's containers; the unit's records get their own check against their declarations).
- **Ruling or named choice**: draft READS (check, of any container against its declaration); task build-the-record-as-pieces part 5 (checked in the shared logic; `ctx store check --declaration` names records a changed declaration breaks); replay scenario 6 step 8; question 15 (the refusal code).

### 1.7 Kept reads and tools beside the new commands

These are today's verbs whose surface the new commands do not replace; each is a full command row below, keeping today's surface except where a ruling changes a word, with its reserved-area and declaration awareness stated (task build-the-record-as-pieces part 9; ruling G; ruling K).

#### ctx unit list

- **Usage**: `ctx unit list [--active|--all] [--repo=<repo>]`
- **Example**: `ctx unit list`
- **Requires**: optional `--active` (default, the active units), `--all` every unit closed included, `--repo=<repo>` the units touching a repo, as today.
- **Fills in**: none.
- **Refuses**: as today; a malformed flag or a repo naming nothing refuses with today's line (`ERR_INVALID_ARGUMENT` or `ERR_ENTITY_NOT_FOUND`).
- **Answers**: each unit on one line with its next move as today (`--all` closed ones included, `--repo` the units touching the repo); its first listing of the day measures every leftover beyond the records, the storage probe's kinds and records of no declared container, the same items and count `ctx unit diagnose --leftovers` and the `ctx unit migrate --sweep` dry run name, and prints one stderr nudge naming the full dry run `ctx unit migrate --sweep --dry-run --all`; pinned: `ctx unit list` prints each active unit with its next move, today's shape; no new spelling; the nudge reads `NUDGE: the record's storage holds <N> items (<B> bytes) beyond its records; the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)`.
- **Takes the place of**: none (kept read).
- **Ruling or named choice**: ruling K ("a read lists the units with each next move as today"); question 19.

#### ctx unit diagnose

- **Usage**: `ctx unit diagnose [--leftovers] [--json]`
- **Example**: `ctx unit diagnose --leftovers`
- **Requires**: optional `--leftovers` (the leftovers probe) and `--json` (machine output), as today.
- **Fills in**: none.
- **Refuses**: as today; a storage or driver failure exits 2 with today's line.
- **Answers**: configuration, storage driver, and storage health as today; `--leftovers` names every kind the record's storage holds beyond its records, the storage probe's kinds and records of no declared container, the reserved declaration and trace areas skipped and counted as no leftover, the same items and count the nudge and the sweep's dry run name; its wording says records (task build-the-record-as-pieces part 9; ruling G); pinned: `ctx unit diagnose --json` prints today's one compact object; `ctx unit diagnose --leftovers` prints `root: <N> records in <E> entries; beyond them: <kinds with counts and bytes>`, each kind in fixed order ending with `records of no declared container`, and names the sweep's dry run; `ctx unit diagnose` prints configuration, storage driver, and storage health as today.
- **Takes the place of**: none (kept diagnostics).
- **Ruling or named choice**: ruling G; task build-the-record-as-pieces part 9; question 19.

#### ctx unit migrate

- **Usage**: `ctx unit migrate --sweep [--dry-run] [--delete] <unit> [<unit>...]` and `ctx unit migrate --sweep [--dry-run] [--delete] --all`
- **Example**: `ctx unit migrate --sweep --dry-run garden-sensors`
- **Requires**: `--sweep` with at least one unit or `--all`; optional `--dry-run` (names what would move, writes nothing) and `--delete` (deletes rather than moves into a backup), as today; at record format 2 the sweep names every kind `ctx unit diagnose --leftovers` counts, the storage kinds and records of no declared container, with the same counts and bytes; a unit named twice is counted once; a folder is counted emptied only when removal actually empties it, so a folder that stays is not counted; a link at a key path names the path and stops only its own unit's sweep, other units still sweep under `--all`, exiting rc 2 after reporting.
- **Fills in**: none.
- **Refuses**: a bare call, bad argument, unknown unit, a unit or key prefix held in both roots, an unreadable unit declaration, a name holding a newline, and a link at a key path as above (`ERR_STORAGE_WRITE`, rc 2, other units continuing under `--all`); a storage failure exits 2; a sweep that writes is run only on the human's word in the session (sweep consent); the reserved declaration and trace areas are never leftovers.
- **Answers**: one line per unit, `unit <unit>: <kinds with counts and bytes>; <folders emptied>`, then `outside the units: ...`, then one closing line: the dry run `dry run: would move <n> items (<bytes> bytes) and empty <e> folders; nothing written`, or the run `swept: moved <n> items (<bytes> bytes) into the backup stamped <stamp> and emptied <e> folders` (with `--delete` `swept: deleted ... with no backup kept`); every line says records where a document drawer said documents (task build-the-record-as-pieces part 9; ruling G); a folder that stays prints `leaving <n> unreadable folders untouched (their rights need fixing)` and is not counted emptied; a link refusal reads `unit.sweep: error: unit '<unit>': an entry the sweep would take is, or holds, a symbolic link at a document's key path '<key>', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first) (ERR_STORAGE_WRITE)`; pinned: `ctx unit migrate --sweep --dry-run garden-sensors` prints the dry-run sweep lines naming the leftovers, and `ctx unit migrate --sweep --dry-run --all` prints the same for every unit.
- **Takes the place of**: none (kept sweep; `ctx migrate` the whole migration is in 2.3).
- **Ruling or named choice**: ruling G; task build-the-record-as-pieces part 9; question 19.

These are not new verbs: each row is today's verb answering as itself, and the migrate row keeps both of today's usage lines (the per-unit form and `--all`).

## 2 TODAY VERBS

Rule: under finding MODE_IS_THE_AGENTS_FACE_OF_THE_RECORD and the A35 names ruling, today's verbs answer as quiet aliases naming the new verb until the stable version (an alias runs the new verb and prints its answer, no warning line), except the verbs with no new verb whose answers ruling F fixes and the names the human ruled at A40 (the unit's ending act is close, today's word; `ctx unit stamp`, `ctx unit audit`, and `ctx unit refresh` answer rc 0 with one line; `ctx unit transfer` refuses naming the acts that replace it). One rule for every alias (master answer three; round five): plain aliases work with what the old verb took; an old flag an alias cannot carry refuses by name, naming the act that takes it instead; a fact the new act requires and the old verb never took, changed or wrong, a why, a reason, a criterion shown met, is recorded as not said, never invented; the new verbs themselves go on requiring it; and the answers of some aliases differ from today's where the changelog names them. `ctx rhythm` is the rhythms' home and no quiet alias: its five commands are section 1.4. `ctx lane` stays quiet aliases naming the new lane acts (2.2). `correct`, `looked`, and `remove` as acts on any address were wave drafts never shipped today and have no alias. The write aliases on record drawers keep today's `--json` object shapes (listed in HOW A ROW READS); `ctx lane record` accepts today's short flags `-w`, `-s`, `-t`, and `-r` beside `--what`, `--slug`, `--thread`, `--ref`, and `--json`. Every verb of `ctx help --all` and the module help tables is accounted for below, the bare group verbs `ctx unit entry`, `ctx unit finding`, and `ctx unit task` included.

### 2.1 `ctx unit`: top-level verbs and the entry, finding, and task sub-verbs

| Today verb | Answer | Example invocation and pinned answer |
|---|---|---|
| `ctx unit audit <slug>` | No new verb; rc 0, one line saying it is gone and why. | `ctx unit audit signup-city` prints one line: `ctx unit audit is gone: checks live at the command that can put a thing right, and the unit audit is no more; carry on (ctx unit check signup-city)` (rc 0). |
| `ctx unit board <slug>` | Answers as the load (ruling F): the same text as the load's page 1, continuing in its pages. | `ctx unit board signup-city` prints the same text as `ctx unit load signup-city` page 1 (pinned in 1.6 load; rc 0). |
| `ctx unit bootstrap <slug> "<objective>" [<repos>]` | Quiet alias of `ctx unit begin`; the old repos argument is carried at birth into the unit's repos field as a compatibility fill, and repos later change only through `ctx unit update --part=repos --set="<repos>"` (cross-pass decision; question 27). | `ctx unit bootstrap signup-city "The welcome mail greets a reader with the city typed on the signup form"` prints the begin answer pinned in 1.1. |
| `ctx unit close <slug>` | Same verb, no alias beside the new act: any call without `--outcome` refuses, naming `--outcome` (MCHECK answer five; A40 close word; the new act's row is in 1.1). | `ctx unit close signup-city` prints `refused: close: unit signup-city has no outcome; say what the unit ended with (--outcome="...")` (`ERR_INVALID_ARGUMENT`). |
| `ctx unit diagnose [--leftovers] [--json]` | Unchanged verb, kept diagnostics (ruling G): `--leftovers` names every kind beyond the records, the storage probe's kinds and records of no declared container, reserved areas skipped and counted as no leftover, the same items and count the nudge and the sweep's dry run name, its wording saying records. | `ctx unit diagnose --leftovers` prints configuration, storage driver, health, and `root: <N> records in <E> entries; beyond them: <kinds with counts and bytes>` ending with `records of no declared container`; `ctx unit diagnose --json` the one compact object. |
| `ctx unit entry <subcommand> <unit> [args...]` | Bare group verb; prints its usage and subverb table (show, list, closure) on stderr and refuses rc 1, as landed; its three subverbs are the rows below. | `ctx unit entry` prints on stderr `usage: ctx unit entry <subcommand> <unit> [args...]` and `subcommands: show, list, closure` (rc 1). |
| `ctx unit entry show <unit> <slug>` | Quiet alias of `ctx unit get <unit#<unit>/entry/<slug>>`; `--json` passes through and prints the entry as JSON as today (master answer smaller; question 17). | `ctx unit entry show garden-sensors 2026-10-02-boot-a1` prints the old entry as `ctx unit get` prints it; with `--json` the entity as JSON. |
| `ctx unit entry list <unit> [--anchor=A<N>] [--group=...] [--json]` | Quiet alias of `ctx unit load <unit>` reading its `FROM BEFORE THE CHANGE` block; `--anchor=A<N>` keeps old entries whose carried `period` field is that anchor, `--group=<token>` keeps old entries whose carried `group` matches, and `--json` prints the matching old entries as JSON as today (question 36). | `ctx unit entry list garden-sensors --anchor=A1` prints the old entry `2026-10-02-boot-a1 [boot]: Boot at A1: unit begun, wire-sensors first` (the load's old-entries line, pinned in 1.6 load); `--json` the same entries as JSON. |
| `ctx unit entry closure <unit> <slug>` | Quiet alias of `ctx unit get <unit#<unit>/entry/<slug>>` (the entry's status line says in front, digested, or left); `--json` passes through as today (master answer smaller; question 17). | `ctx unit entry closure garden-sensors 2026-10-09-handoff-a2` prints the entry's status as `ctx unit get` prints it; with `--json` the entity as JSON. |
| `ctx unit finding <subcommand> <unit> [args...]` | Bare group verb; prints its usage and subverb table (settle, replace, withdraw, update, add, show, supersede, drop, list) on stderr and refuses rc 1, as landed; its subverbs are the rows below. | `ctx unit finding` prints on stderr `usage: ctx unit finding <subcommand> <unit> [args...]` and `subcommands: settle, replace, withdraw, update, add, show, supersede, drop, list` (rc 1). |
| `ctx unit finding add <unit> <NAME> --summary="..." [--ref=...]... [--supersedes=...] [--json]` | Quiet alias of `ctx unit finding settle` (`--summary` becomes `--statement`, `--ref` passes through), or of `ctx unit finding replace` when `--supersedes=<old>` names one (`--replaces=<old>`, statement from `--summary`); the old verb took no reason, so the reason is recorded as not said, never invented (master answer three; question 33); the old verb took no `--details` either, so the new finding carries no details unless the new verb is used. | `ctx unit finding add signup-city CITY_OPTIONAL --summary='City stays optional on the signup form'` prints `settled CITY_OPTIONAL: City stays optional on the signup form` / `settled in find-the-drop (filled in: the scope in hand)` / `next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)`; with `--supersedes=YEAR_PREFIX` the same call prints the replace shape `settled CITY_OPTIONAL, replacing YEAR_PREFIX: City stays optional on the signup form` / `settled in find-the-drop (filled in: the scope in hand)` / `the replaced ones are reachable at their addresses and no longer loaded` / `next: carry on`. |
| `ctx unit finding show <unit> <NAME>` | Quiet alias of `ctx unit get <unit#<unit>/finding/<NAME>>`; `--json` passes through as today (master answer smaller; question 17). | `ctx unit finding show team-handbook HOLIDAY_DAYS` prints the finding as `ctx unit get` prints it (pinned in 1.6 get); with `--json` the entity as JSON. |
| `ctx unit finding update <unit> <NAME> [--summary="..."] [--ref=...]... [--json]` | Quiet alias of the new `ctx unit finding update`'s old shape (same word, old flags): an invocation carrying only today's flags (`--summary` and/or `--ref`) runs the old alias, `--summary` mapped to `--part=statement --set="..."` and each `--ref` to `--part=refs --set=...`, with changed or wrong recorded as not said (master answer three; question 33); given together they map to their parts and land in one write, each act one part with changed or wrong recorded as not said; the `details` part is taken by the new verb only through `--part=details` in its three granular forms, never by the old alias, while standalone `--details` belongs to finding settle and replace only; `--rhythm` passes through the old alias stamping the unit without switching old or new (cross-pass decision; question 51). | `ctx unit finding update team-handbook HOLIDAY_DAYS --summary='Each person has 26 days of paid leave a year'` prints `updated unit#team-handbook/finding/HOLIDAY_DAYS, part statement: not said` / `before: Each person has 25 days of paid leave a year` / `now: Each person has 26 days of paid leave a year` / `the trace keeps the whole piece as it stood` / `what refers to it: unit#onboarding-week/finding/WELCOME_PACK` / `next: carry on`. |
| `ctx unit finding supersede <unit> <old> <new> --summary="..." [--ref=...]... [--json]` | Quiet alias of `ctx unit finding replace`: `--replaces=<old>`, statement from `--summary`, `--ref` passes through; the old verb took no reason, recorded as not said (master answer three; question 33); the old verb took no `--details` either, so the successor inherits no details while the replaced finding keeps its own. | `ctx unit finding supersede invoice-numbers YEAR_PREFIX INVOICE_NUMBER --summary='An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January'` prints `settled INVOICE_NUMBER, replacing YEAR_PREFIX: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January` / `settled in numbering-scheme (filled in: the scope in hand)` / `the replaced ones are reachable at their addresses and no longer loaded` / `next: carry on`. |
| `ctx unit finding drop <unit> <NAME> [--json]` | Quiet alias of `ctx unit finding withdraw`; the old verb took no `--why`, so the why is recorded as not said, never invented (master answer three; question 33); the address still answers and why. | `ctx unit finding drop team-handbook REMOTE_FRIDAYS` prints `withdrew REMOTE_FRIDAYS: not said` / `its address still answers, withdrawn and why` / `what it digested comes back in front: n4, about no scope` / `next: carry on`. |
| `ctx unit finding list <unit> [--active-only] [--json]` | Quiet alias of `ctx unit load <unit>` (its `FINDINGS` block lists the findings that stand, all and whole, leaving out superseded and withdrawn findings (round two E, dbd2c5a8), renders a stored `not_said` why as `not said`, and prints the short `details: present` mark without the details text); `--active-only` is accepted and reads that same block, and `--json` prints the findings as JSON as today (a stored `not_said` as `"not said"`, `has_details` true or false and never the details text), the data the docs nudge can read (master answer smaller; question 17, question 36; round two G). | `ctx unit finding list team-handbook` prints the load's FINDINGS block; `ctx unit finding list team-handbook --json` prints the same findings as JSON. |
| `ctx unit get <unit>/<kind>/<id> [--json]` | Same verb, new address form: the old path form is accepted and answers as `ctx unit get <address>`, task translated to scope and entry kept (question 18); `--json` stays and prints the entity or entities as JSON as today under either form (master answer smaller; question 17). | `ctx unit get signup-city/task/find-the-drop` prints the scope as `ctx unit get unit#signup-city/scope/find-the-drop`; `ctx unit get signup-city/task/find-the-drop --json` prints the same scope as JSON. |
| `ctx unit list [--active\|--all] [--repo=<repo>]` | Kept read (ruling K); its first listing of the day measures every leftover beyond the records, records of no declared container included, and prints the stderr leftovers nudge naming the dry run `ctx unit migrate --sweep --dry-run --all`. | `ctx unit list` prints each active unit with its next move; with leftovers its stderr reads the nudge pinned in 1.7. |
| `ctx unit load <slug> [<page>]` / `ctx unit load refs <refs...> [<page>]` | Same verb, paged load as today: one content for every reader, `ctx unit load <unit> [<page>]`; the page operand is the page again and the refs form stays today's read-only referenced-unit read (master answer one; question 36). The load's rhythm part is the one line `ctx rhythm current` prints, labeled `rhythm:` (A40). A referenced unit rides in under `REFERENCED <unit> (read only)` (also in `--json`), a replaced or withdrawn finding leaves FINDINGS, an owner's own wait arrived is not shown from outside, and a stored `not_said` renders as `not said` (round two E, dbd2c5a8; round two G). A standing finding and an in-hand scope print their references as `refs:` lines, a finding never prints what it digested, a standing finding with details prints the short mark `details: present` and never the details text while a referenced unit's ride appends `; details: present` after the statement when the finding carries details, the legend line follows WRITE SCOPE on every page, and the viewed unit's own addresses print as `~/` while the refs form and `--json` keep full addresses (round four, ruling of 2026-12-28). | `ctx unit load signup-city` prints page 1 of the load pinned in 1.6; `ctx unit load signup-city 2` prints page 2. |
| `ctx unit migrate --sweep ...` | Same verb; reserved areas are known and skipped; at record format 2 the dry run names every kind `ctx unit diagnose --leftovers` counts, records of no declared container included, with the same counts and writes nothing; the writing sweep moves or deletes what the dry run named, never touching a declaration, trace, or record; a unit named twice counts once; a folder that stays is not counted emptied; a link at a key path names the path and stops only its own unit under `--all`, exiting rc 2 after reporting; both today usage lines stay, the per-unit form and `--all` (question 19). | `ctx unit migrate --sweep --dry-run signup-city` prints the dry-run sweep lines naming the leftovers and writes nothing; `ctx unit migrate --sweep --dry-run --all` the same for every unit; `ctx unit migrate --sweep --dry-run --all` with a link at `garden/linkfile.md` exits rc 2 naming `garden/linkfile.md` while the other unit's line still prints. |
| `ctx unit objective <slug> "<objective>"` | Quiet alias of `ctx unit update <unit> --part=objective --set="<objective>"`; the old verb took no changed or wrong, recorded as not said (master answer three; question 33). | `ctx unit objective team-handbook "A team handbook for freelancers too"` prints `updated unit#team-handbook, part objective: not said` / `before: A team handbook the studio can hand every new person` / `now: A team handbook for freelancers too` / `the trace keeps the whole piece as it stood` / `next: carry on`. |
| `ctx unit record <unit> --what="..." [...]` | Answers as a note about no scope (ruling F): quiet alias of `ctx unit note add <unit> --what="..." --about=none`; `--ref` passes through as note add's `--ref`; `--rhythm="<name> <N> <GATE>"` passes through as the unit's stamp on the note-add act, checked against the rhythm copy in effect, the answer printing the next gate (A40 stamp flag; question 41); the old flags that are another act now refuse in one shape naming the new act: `--thread` with a value other than `none` names `ctx unit wait on`, `--closes` names `ctx unit note let-go` or `ctx unit finding settle --digests`, `--knowledge` names `ctx unit finding settle`, `--supersedes` names `ctx unit finding replace`; `--thread=none`, `--group`, and `--slug` are accepted and not carried, the answer saying so in one line `accepted and not carried: <flags>` (MCHECK answer nine; MC4b 11e1e56b); pinned refusal: `refused: record: --thread is gone; open a wait instead (ctx unit wait on <unit> --on=<whom> --for=<what> --about=<scope>)` (`ERR_INVALID_ARGUMENT`); pinned acceptance of a not-carried flag adds `accepted and not carried: --group` after the note add answer. | `ctx unit record signup-city --what='The form posts city'` prints the note add answer pinned in 1.2: `noted n1, about no scope` / `about no scope it stays in front until a finding digests it or you let it go` / `next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan`. |
| `ctx unit refresh <slug>` | No new verb; rc 0, one line saying it is gone and why. | `ctx unit refresh signup-city` prints one line: `ctx unit refresh is gone: no refresh sweep; a conclusion's answer is the last look and the plan is tidied before a context ends; carry on (ctx unit load signup-city)` (rc 0). |
| `ctx unit refs <slug> [<unit> ...]` | Quiet alias of `ctx unit update <unit> --part=ref_units --set="<units>"`, each unit name as its `unit#<unit>` address: `--part=ref_units` only sets a unit's reference units (cross-pass decision; unit-containers `ref_units`); zero units clears with `--set=none` (named choice, question 36); the old verb took no changed or wrong, recorded as not said (master answer three; question 33; ruling K: repos and reference units are fields set by the update act). | `ctx unit refs signup-city other-unit` prints `updated unit#signup-city, part ref_units: not said` / `before: none` / `now: unit#other-unit` / `the trace keeps the whole piece as it stood` / `next: carry on`; `ctx unit refs signup-city` clears the list with `--set=none`. |
| `ctx unit refs-to <unit>\|<full address> [--all] [--json]` | Quiet alias of `ctx unit refers`: a unit slug target is its `unit#<unit>` address; `--all` and `--json` pass through as today, `--all` reading every unit closed included and `--json` printing the rows as JSON (master answer smaller; question 17, question 36). | `ctx unit refs-to unit#team-handbook/finding/HOLIDAY_DAYS` prints `what refers to unit#team-handbook/finding/HOLIDAY_DAYS:` and `  unit#onboarding-week/finding/WELCOME_PACK` (pinned in 1.6 refers); `ctx unit refs-to my-unit --all` prints the referrers of `unit#my-unit` across every unit. |
| `ctx unit reopen <slug>` | Same verb, no alias beside the new act: the reason is optional and recorded as `not_said` when absent (MCHECK answer five; MC4a 7e0def05), at most one of `--changed` or `--wrong`. | `ctx unit reopen garden-sensors` prints `reopened unit garden-sensors: not said` / `its close stays in its history` / `next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen`; the new call with `--changed` prints the answer pinned in 1.1. |
| `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]` | Same verb, same spelling and flags: the query first with `--unit`, `--all`, `--type`, `--mode`, `--limit`, and `--json` as today; no second form (master answer smaller; question 16, question 17); the new search labels what no longer stands and never finds a removed thing. | `ctx unit search calendar --unit=team-handbook` prints the search answer pinned in 1.6. |
| `ctx unit stamp <slug>` | No new verb; rc 0, one line naming where the stamp lives now. | `ctx unit stamp signup-city` prints one line: `ctx unit stamp is gone: the stamp is the --rhythm flag on an act that writes into the unit, and ctx rhythm current <unit> names where it stands; carry on (ctx rhythm current signup-city)` (rc 0). |
| `ctx unit task <subcommand> <unit> [args...]` | Bare group verb; prints its usage and subverb table (add, update, start, complete, reopen, drop, list, show) on stderr and refuses rc 1, as landed; its subverbs are the rows below. | `ctx unit task` prints on stderr `usage: ctx unit task <subcommand> <unit> [args...]` and `subcommands: add, update, start, complete, reopen, drop, list, show` (rc 1). |
| `ctx unit task add <unit> <slug> --objective="..." [--desc="..."] [--criteria="..."] [--details="..."] [--refs="a,b"] [--json]` | Quiet alias of `ctx unit scope begin`: `--objective`, `--criteria`, and each `--refs` address as `--ref`; `--desc` and `--details` land as `ctx unit scope update <unit#<unit>/scope/<slug>> --part=description\|details --set="..."` with the change recorded as not said, in the same command when given with the begin, one write landing both fields; `--desc` is the alias's short spelling alone while `scope begin` spells `--description` and `--details` (round four); the old verb took no changed or wrong (master answer three; question 33, question 36). | `ctx unit task add signup-city find-the-drop --objective='Find where the city is lost between the form and the welcome mail' --criteria='make test passes with a fixture month'` prints the scope begin answer pinned in 1.1. |
| `ctx unit task update <unit> <slug> [--objective="..."] [--desc="..."] [--criteria="..."] [--details="..."] [--refs="a,b"] [--json]` | Quiet alias of `ctx unit scope update <unit#<unit>/scope/<slug>>`: `--objective` to `--part=objective`, `--desc` to `--part=description`, `--criteria` to `--part=criteria`, `--details` to `--part=details`, `--refs` to `--part=refs`; the change is recorded as not said; several parts given together land in one write (master answer three; question 33, question 36). | `ctx unit task update team-handbook leave-policy --objective='Write the leave section for freelancers too'` prints `updated unit#team-handbook/scope/leave-policy, part objective: not said` / `before: Write the leave section` / `now: Write the leave section for freelancers too` / `the trace keeps the whole piece as it stood` / `next: carry on`. |
| `ctx unit task start <unit> <slug> [--json]` | Quiet alias of `ctx unit scope turn-to <unit> <slug>`. | `ctx unit task start garden-sensors solar-power` prints the turn-to answer pinned in 1.1: `solar-power is in hand: Run the board on a small solar panel` / `chain: the unit > solar-power` / `next: work in it`. |
| `ctx unit task complete <unit> <slug> --evidence="..." [--json]` | Quiet alias of `ctx unit scope conclude <unit> <slug> --outcome="<evidence>"`; where the scope has criteria and the old call named no `--met`, the criteria shown met is recorded as not said, never invented (master answer three; question 33). | `ctx unit task complete signup-city find-the-drop --evidence='The handler copies city into the contact'` prints `concluded find-the-drop (filled in: the scope in hand): The handler copies city into the contact` / `notes that leave the front with it, lost to later agents unless carried in the outcome or a finding:` / `  n1: The form posts city, but the subscribe handler copies only name and email into the contact` / `findings settled in it: CITY_OPTIONAL` / `next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)`. |
| `ctx unit task reopen <unit> <slug> [--json]` | Quiet alias of `ctx unit scope park` for a task in progress (scope in hand) and of `ctx unit scope reopen` for a done task (scope concluded), the change recorded as not said; a to-do task (waiting scope) refuses as scope reopen refuses a waiting scope (master answer three; question 33, question 36). | `ctx unit task reopen garden-sensors calibrate` prints `parked calibrate: it is waiting again, not finished` / `its line will read: Calibrate both sensors against dry and soaked soil` / `next: carry on in what is in hand`; `ctx unit task reopen signup-city find-the-drop` prints `reopened find-the-drop: not said` / `it is waiting; its outcome stays in its history` / `next: it comes in hand when work lands in it, or by ctx unit scope turn-to`; `ctx unit task reopen signup-city unsubscribe-name` prints `refused: scope reopen: unsubscribe-name is waiting; only a concluded or dropped scope reopens` (`ERR_INVALID_TRANSITION`). |
| `ctx unit task drop <unit> <slug> [--reason="..."] [--json]` | Quiet alias of `ctx unit scope drop`: `--reason` becomes `--why`, recorded as not said when omitted (master answer three; question 33); the new act allows a scope in hand where today's task drop refused one (question 36). | `ctx unit task drop signup-city unsubscribe-name --reason='the human files it later'` prints the drop answer pinned in 1.1: `dropped scope unsubscribe-name: the human files it later` / `its address still answers, dropped and why` / `next: carry on in what is in hand`; without `--reason` the first line reads `dropped scope unsubscribe-name: not said`. |
| `ctx unit task list <unit> [--status=todo\|progress\|done\|all] [--json]` | Quiet alias of `ctx unit load <unit>` (its `IN HAND`, `WAITING`, and `CONCLUDED OR DROPPED` scope lines): `--status=todo` keeps waiting scopes, `progress` in hand, `done` concluded, and `all` every scope dropped included; `--json` prints the scopes as JSON as today; `ctx unit task list <unit> --status=progress --json` is the kept JSON read the docs nudge calls for the scopes in hand, parsing no printed text (master answer smaller; question 17, question 36). | `ctx unit task list garden-sensors` prints the load's scope lines; `ctx unit task list garden-sensors --status=progress --json` prints the scopes in hand as JSON. |
| `ctx unit task show <unit> <slug>` | Quiet alias of `ctx unit get <unit#<unit>/scope/<slug>>`; `--json` passes through as today, printing the scope record as JSON (master answer smaller; question 17). | `ctx unit task show garden-sensors calibrate` prints the scope as `ctx unit get` prints it; with `--json` the scope record as JSON. |
| `ctx unit transfer <source> <target> [...]` | Refuses naming the acts that replace it (ruling F; A40): write it in the right unit first (`ctx unit note add`, `ctx unit scope begin`, `ctx unit wait on`, `ctx unit finding settle`), then let go, withdraw, or drop the thing in the wrong unit (`ctx unit note let-go`, `ctx unit wait let-go`, `ctx unit finding withdraw`, `ctx unit scope drop`); two writes, each its own command; no joined form is parsed (round two E, dbd2c5a8; provisional answer two writes stand). | `ctx unit transfer signup-city onboarding-week --task=find-the-drop` prints one line: `refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command` (`ERR_INVALID_ARGUMENT`). |

### 2.2 `ctx lane`: quiet aliases

Ruling L and the human ruling of 2026-12-25 (A40): `ctx lane` stays as quiet aliases (BUILDER question 15), naming the new verbs it aliases until the stable version. `ctx rhythm` is the rhythms' home and no quiet alias: its five commands are section 1.4. A lane is one record inside its unit with its brief, its report, and the scope handed from as fields, and its journal entries records inside it; nothing else is inside a lane, and no record carries a lane field. The four rows follow.

| Today verb | Answer | Example invocation and pinned answer |
|---|---|---|
| `ctx lane create <unit> <lane> ...` | Quiet alias of `ctx unit lane delegate`; all brief parameters map to delegate's, `--replace` included, and it prints delegate's answer and the three-line dispatch prompt; with two scopes in hand side by side and no `--part-of` it does not refuse but fills handed-from as the unit and says so in one line (`filled in: the unit, since two scopes were in hand side by side`), since the old verb never took `--part-of` (round F, 603871bb). | `ctx lane create orders-csv write-export --goal='Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed' --branch='the workspace checkout on main at ea1054c2' --writes='cmd/export_orders.go, store/orders.go, export_orders_test.go; commit on the lane branch' --scope='write export-orders and its fixture test; done when make test passes' --report='CHANGED :: cmd/export_orders.go, store/orders.go, export_orders_test.go' --report='TESTS :: make test: 208 passed'` prints the delegate answer pinned in 1.3 and the dispatch prompt; `--replace` rewrites an unstarted lane's brief with delegate's refusal shapes. |
| `ctx lane record <unit> <lane> --what=... [--ref=...]... [--slug=...] [--thread=...] [--json]` | Quiet alias of `ctx unit lane record`: `--what` (`-w`), `--slug` (`-s`), `--thread` (`-t`), and `--ref` (`-r`) pass through, short flags included (the thread is the entry's `--thread`, accepted; no thread refusal); what the child records lands as a journal entry inside the lane's journal container at `unit#<unit>/lane/<lane>/journal/<slug>`; the lane's migrated old entries sit in the same journal container, never rewritten (A40 lane ruling; question 52); `--json` prints today's entry object `{"unit","lane","entry":{"kind":"entry","slug",...}}`; reading a lane's journal with no entries answers one line, `unit#<unit>/lane/<lane>/journal: no journal entries yet`, and its `--json` carries `entries` (empty array when none, each entry in stored field order when any). | `ctx lane record orders-csv write-export --what='Order totals are stored in cents as integers; the CSV has to convert'` prints `recorded lane write-export journal entry 2026-12-25-event-1` / `journal address: unit#orders-csv/lane/write-export/journal/2026-12-25-event-1` / `next: carry on`. |
| `ctx lane report <unit> <lane> [--body="..." \| stdin] [--json]` | View (no `--body`, terminal stdin, or `--json`): quiet alias of `ctx unit get <unit#<unit>/lane/<lane>/report> [--json]` (its sections as labelled parts; `--json` prints them as JSON as today); a report never written refuses rc 1 with the named report miss `refused: get: lane report unit#<unit>/lane/<lane>/report is not written yet; write it (ctx unit lane report <unit> <lane>)`, also under `--json` and in history; a section absent from a written report, or asked of an unwritten one, keeps `names nothing`; a report section's `--json` is the section alone (`address`, `container`, `name`, `text`). Write (`--body` or stdin): the whole report act `ctx unit lane report <unit> <lane>` (text on standard input in today's section grammar; `--body` maps its value as the whole body text written through that act); the report must hold every section the brief names, each not empty; a later report written replaces the previous one with a trace, after the first landing without reopening the wait (master's reading, provisional; question 52); a lane has no conclude (a lane's landing is its return on the parent's wait; questions 7, 14, 35, 52). | `ctx lane report orders-csv write-export` prints the report parts as `ctx unit get` prints them; `ctx lane report orders-csv write-export < report.txt` writes it whole and prints the lane report act's answer pinned in 1.3; `ctx lane report orders-csv write-export --json` prints the report as JSON. |
| `ctx lane show <unit> <lane> [recipe\|journal\|report] [--json]` | Quiet alias of `ctx unit get <unit#<unit>/lane/<lane>>[/<brief\|journal\|report>] [--json]`; with no artifact argument it defaults to `report` as today, not the lane record, and an unwritten report refuses rc 1 with the named report miss; the old word `recipe` maps to the lane's `brief`; a journal with no entries answers one line, `unit#<unit>/lane/<lane>/journal: no journal entries yet`, and its `--json` carries `entries` (empty array when none, each entry in stored field order when any); a report section's `--json` is the section alone (`address`, `container`, `name`, `text`); `--json` passes through as today (master answer smaller; question 17). | `ctx lane show orders-csv write-export` prints the report part as `ctx unit get` prints it (the default report); `ctx lane show orders-csv write-export recipe` prints the brief; `ctx lane show orders-csv write-export journal` prints the lane's journal entries; `--json` the JSON form as today. |

### 2.3 Other modules and base commands: unchanged

These verbs are outside the unit module's redesign (the store's containers, the ideas module's and the docs extension's own reworks, and the command line's own verbs keep their surfaces). Each answers as today except the docs rows whose answer names a change brought by the human ruling of 2026-12-25 and the cross-table rules (the docs keep no order of their own; the placing flags and the address by place leave the docs verbs; a docs removal requires a non-empty `--reason=<text>` on `ctx docs entry ... --remove`, `ctx docs pitfall ... --remove`, `ctx docs rule ... --remove`, `ctx docs section ... --remove`, `ctx docs remove`, and on `ctx docs write --replace` when it drops a piece; an in-place key-field edit and a duplicate block name in a new write refuse; a removed name is free to be written again on the 24 containers declaring `remove: "free"` (`pitfalls` ids stay retired), so `ctx docs new` over a removed doc name works and correcting an entry's own text frees the old name (RULED26 ruling two); `ctx docs ids` keys only keyless contract rules and responsibilities, other keyless or legacy entries keeping their generated record ids; the docs nudge binds `scope-in-hand` and `load-end` and reads the kept JSON scopes in hand); no new verb of this table replaces them. They are listed so that every verb of `ctx help --all` and the module help tables is accounted for, with the config subverbs and the other subcommands named and one concrete invocation and answer each.

Format-1 gate: at format 1, before the migration runs, every other command refuses with the pinned line `ctx: this workspace is at record format 1; run ctx migrate to move it to format 2 first (ERR_INVALID_TRANSITION)`; format 1 admits only `ctx migrate`, the extension verbs `install`, `update`, and `list`, the extension catalog verbs `add`, `update`, and `list` (round two H, ac7aea0a), the version, every help form, and the private hook reads (`ctx _data root` under `CTX_HOOK_POINT=install`, and `root`, `get`, `list`, `scan`, `search` under `CTX_HOOK_POINT=upgrade` while the freeze is held); a workspace with no `record.format` reads as current format 2, an explicit 1 passes the gate; an older ctx reading a format 2 drawer refuses naming the ctx that wrote it (step six lane 2 a1c52130; A35RO A; docs-containers 2.2 rule 3).

Docs conversion under migration: the upgrade hook passes every doc over, never stopping the migration; a doc that does not fit lands as it stands and is named by migrate's dry-run preview and by `ctx docs audit`, each issue with what is off and the docs command that puts it right after migration (a duplicate block name becomes one block with both entries; a duplicate key or id takes the lowest free counter with the first keeping the plain name and the rename listed; a missing required field, a value outside its set, or a wrong shape lands with what it holds; a header repo unlike its address keeps the address with the old line in `original`; an unknown grammar field or block is kept as `original`; a non-doc file under the corpus root is left in place and named with no docs command). Converted and written docs carry no literal time: an unknown `_born` or `_changed` is omitted from the stored bytes and shows as null in the view alone, and converted records land by the migrated path of step six. An old entry address resolves by the entry's shown key field read with the repo, never answering with another record when a counter took the new name (MCHECK answers twelve and thirteen; RULED26 ruling one; MC2 98a938ab; MC7 2186bb8a).

| Module | Verb | Answer | Example invocation and pinned answer |
|---|---|---|---|
| base | `ctx` / `ctx help [--all]` | unchanged | `ctx help` prints the top table; `ctx help --all` adds every module's block (rc 0). |
| base | `ctx run <cmd> [args...]` | unchanged | `ctx run git status -sb` runs the wrapped command through stream compaction and keeps its exit code; `git status -sb \| ctx run` compacts the stream. |
| base | `ctx compose [--check]` | unchanged | `ctx compose --check` prints the law layer is current (exit 0). |
| base | `ctx init` | fresh workspaces write `record.format: 2` and seed the unit and rhythm module data and the unit and rhythm declarations untraced (step six lane 2 a1c52130) | `ctx init --non-interactive` sets up a fresh workspace at format 2 in the current folder. |
| base | `ctx migrate [--dry-run]` | extended machinery: format 2; the steps in order `records-2` (convert the unit records and old rhythm files), `extension-data-format` (run each module's upgrade hook under the held freeze, land the record lists it returns on stdout in the private door's wire form through the shared record door, then stamp the module's number), `record-format` (replace every contexture-owned root loader with the binary's loader, backing the old bytes up under the backup's `root/` folder, keeping a foreign `AGENTS.md` untouched and staging the contexture loader at `.contexture/tmp/AGENTS.loader.md` as `ctx init` does; write the new payload texts, compose the law layer, write `record.format: 2` and the writing ctx version; a workspace at record format 2 whose root loader is still old is put right by `ctx migrate`, which plans this step alone), and `records-cleanup` (remove old documents, old rhythm files, and old extension data after the switch only where that run's backup holds them byte equal, leaving and naming every other; the backup holds what it removes). At record format 2 an old document whose record stands (a unit's old documents beside the unit record, and a store `containers/<name>` declaration beside its `_decl/<name>` record) is a leftover, never a source: the dry run and the run name each on `old document <unit or key>: its record stands; it is not a source; left in place`, and every record, its version, and its traces stay byte equal; cleanup names what it leaves as `records-cleanup: left old document <key> in place: its record stands and the backup holds no byte-equal copy` (or `records-cleanup: left old rhythm file <path> in place: the backup holds no byte-equal copy`); unit reads answer over a drawer whose cleanup is still owed and a direct read of an old document address refuses naming `ctx migrate`; a rerun refused at the storage freeze prints the resolver's own reason and says to run `ctx migrate` again (`ctx migrate: error: the storage freeze cannot be taken: <reason>; run ctx migrate again (<CODE>)`); a refused landing leaves the step unstamped and `record.format: 1` so a rerun resumes; `--dry-run` writes nothing and runs each upgrade hook only in a scratch copy of `.contexture` under `.contexture/tmp/migrate-preview-<pid>-<module>` with `CTX_MIGRATE_DRY_RUN=1`, relaying its issues on stderr and removing the copy (step six; MC7 2186bb8a). When an uninstalled extension left data kept, the dry run and the run name it on a `kept data of an uninstalled extension:` line whose owed text is the binary's own: unconverted data says `it stays unconverted; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install <extension> by name (ctx extension install <extension>), then convert it with ctx migrate`, and data already at data format 2 says `converted at data format 2; nothing owed`. An installed docs-discipline that holds whole documents while its installed version declares no containers refuses the dry run and the run alike with `extension 'docs-discipline' holds data as whole documents and its installed version declares no containers for them; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install docs-discipline by name (ctx extension install docs-discipline), then retry (ERR_INVALID_TRANSITION)`, the one route with the pin move first | `ctx migrate --dry-run` prints the plan and each step's changes (including per-unit original-text counts and renames by unit); the failure cases are pinned on copies: killed between two units and resumed, killed after the docs step and before the switch, killed after the switch, an older ctx meeting format 2, a module declaring nothing, a doc that fails to convert (now passed with the piece named, RULED26 ruling one), a malformed rhythm file, and an unparseable unit stamp; killed after the switch, worked on, and run again with its stamps and with none keeps the work and ends cleaned, and an old unit or store document brought back beside its standing record is named, left in place and never landed over the record (round five task 2); the dry run names each root loader file and what becomes of it under `record-format` (`AGENTS.md: replace the old contexture loader with this ctx's loader (backed up under root/)`, `kept, already this ctx's loader`, `kept, not a contexture loader; stage this ctx's loader at .contexture/tmp/AGENTS.loader.md`), the run prints one `loaders:` line, a foreign `AGENTS.md` is kept untouched with the loader staged at `.contexture/tmp/AGENTS.loader.md`, a format 2 workspace whose root loader is still old is repaired by `ctx migrate`, and a run killed inside the step and run again ends whole (round five task 4). |
| base | `ctx search "<query>" [flags]` | unchanged | `ctx search record` prints one group per module carrying search; `ctx search docs "store.search"` prints the docs module's rows. |
| base | `ctx search --modes` | unchanged | `ctx search --modes` prints `exact      a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver` (rc 0). |
| search | `ctx search config <subcommand>` (`load [--json]`, `get <key>`, `set <key> <value>`, `unset <key>`, `schema [--json]`) | unchanged | `ctx search config get timeout` prints `10`; `ctx search config schema` prints the `search:` block with `timeout: optional integer min 1 default 10` and the line `Maximum seconds per module during fan-out search.`. |
| base | `ctx <module> [args...]` | unchanged dispatch | `ctx unit help --usage` dispatches to the unit module and prints its usage lines. |
| config | `ctx config load [--module=<ns>] [--json]` | unchanged | `ctx config load` prints effective workspace configuration. |
| config | `ctx config get <ns>.<key>` | unchanged | `ctx config get storage.driver` prints `posix`. |
| config | `ctx config schema [<ns>] [--json]` | unchanged | `ctx config schema storage` prints the declared storage schema. |
| extension | `ctx extension install [<extension>]` | unchanged (admitted at format 1 with update and list per ruling A); an install of an old extension whose module names a retired hook point refuses rc 1 saying its extension is older than this ctx, so the shipped extensions come to their new versions by name after the official catalog pin moves to the new release's tag first (`ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>`, then `ctx extension catalog update official`), then `ctx extension install <name>` | `ctx extension install docs-discipline` installs or updates the declared extension on the human's go after the official catalog pin moved to the new release's tag; bare `ctx extension install` installs every declared one but the driver extensions. |
| extension | `ctx extension uninstall <extension> [--keep-data\|--delete-data]` | unchanged (its uninstall question's count becomes records in the wave) | `ctx extension uninstall docs-discipline --keep-data` removes the extension and keeps its data as today. |
| extension | `ctx extension update <extension>...` | unchanged (admitted at format 1 with install and list per ruling A); it follows a line that pins its own git or archive ref in place and is not the route for a shipped extension installed from the catalog, which `ctx extension install <name>` moves after the official catalog pin moves to the new release's tag | `ctx extension update docs-discipline` moves the pin and the installed tree as today for a line that pins its own git or archive ref. |
| extension | `ctx extension list` | unchanged (admitted at format 1 per ruling A) | `ctx extension list` prints declared against installed versions, modules, aliases, drift, kept data. |
| extension | `ctx extension search [<text>] [--fetch] [--probe\|--no-probe] [--json]` | unchanged | `ctx extension search docs` lists every catalog entry matching docs; readiness only for what the cache holds. |
| extension | `ctx extension catalog [<sub-verb>]` (`add`, `list`, `remove`, `update`) | unchanged; `catalog add`, `catalog update`, and `catalog list` are admitted at format 1 with the extension verbs, while bare `catalog` and `catalog remove` stay refused (round two H, ac7aea0a; widened gate); moving the official catalog pin is two acts in order, `ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>` at format 1, then `ctx extension catalog update official` to pin the line to the tag's exact commit | `ctx extension catalog list` prints the configured catalogs; `ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>`, then `ctx extension catalog update official`, moves the official pin at format 1. |
| extension | `ctx extension info <extension> [--fetch] [--probe\|--no-probe] [--json]` | unchanged | `ctx extension info docs-discipline` prints metadata, parts, install status, readiness. |
| extension | `ctx extension guide [<topic>]` | unchanged | `ctx extension guide` prints the authoring stance; `ctx extension guide blocks` prints the blocks layer. |
| extension | `ctx extension new <name> [--lang=none\|sh\|python\|go]` | unchanged | `ctx extension new my-ext --lang=sh` writes the skeleton at ./my-ext under the caller's folder. |
| extension | `ctx extension check <folder>` | unchanged | `ctx extension check ./my-ext` prints pass or fail per check, static rows and a live scratch run. |
| store | `ctx store check <container> [--declaration=<file>] \| --leftovers [--sweep [--dry-run] [--delete]]` | changed surface (round five): a file under a declared container that is no record is named by its key after the record violations as `<key>: not a record: <reason>`, exiting rc 1, instead of refusing with a pathless malformed-record line; `--leftovers` names records of no declared container and stray files under a declared container beside the storage kinds, exiting rc 1; `--leftovers --sweep` takes those record leftovers and strays with the storage kinds into the stamped backup or `--delete` removes them, never touching a declaration, trace, or removal record, and its closing lines and help say records; `--declaration` names records a changed declaration breaks; reserved areas known. | `ctx store check containers` prints records breaking their containers or the clean line; `ctx store check items` with a stray prints `items/stray.txt.bak: not a record: the record is malformed at line 1` rc 1; `ctx store check --leftovers` prints `root: records of no declared container: 1 (22 bytes)` and `root: stray files under a declared container: 1 (6 bytes)` rc 1; `ctx store check --leftovers --sweep` moves 2 items (28 bytes) into the backup stamped `<stamp>` and emptied 0 folders; `ctx store check containers --declaration=catalog/notes/containers/notes` names the records a changed declaration breaks. |
| store | `ctx store config <subcommand>` (`load [--json]`, `get <key>`, `set <key> <value>`, `unset <key>`, `schema [--json]`) | unchanged | `ctx store config load` prints `storage.driver: posix (default)`; `ctx store config get driver` prints `posix`; `ctx store config set driver posix` validates and writes the setting; `ctx store config unset driver` removes it so the default answers again; `ctx store config schema` prints the `storage:` block with `driver: optional string default posix`. |
| store | `ctx store delete <container>/<id> --why="<reason>"` | changed surface (round two D, b5515c1a): a removal requires a non-empty `--why`; missing, empty, repeated, malformed, or multi-line refuses rc 1 before any read or write with `store delete: error: a reason is required (--why="<reason>") (ERR_INVALID_ARGUMENT)`; the reason lands on the trace and the fixed removal record, no `removed` literal stands; a container drop `ctx store delete containers/<name> --why="<reason>"` requires the same reason on every trace and removal record and on the declaration change trace; the uninstall's data delete carries `the uninstall itself` as its reason and an update drop `the extension installer` | `ctx store delete notes/first-run --why='superseded by the seed'` deletes the record and retires its id, the trace and removal record holding that reason. |
| store | `ctx store get <path>` | changed surface (round two D, b5515c1a): a removed or retired id answers rc 0 removed with when and why, in the same text and JSON shape as `ctx unit get store#<container>/<id>`: text `store#<container>/<id>: removed` with `why` and `at` lines; JSON `{"address","container","name","status":"removed","why","at"}`; a migrated retired id carried by the migration answers `why: retired before the migration` with the migration clock `at` (the legacy retired list without a removal record answers `why: retired before the migration` with empty `at`); a genuinely missing id or an undeclared container without a removal record keeps its refusal | `ctx store get containers/notes` prints the container declaration whole; `ctx store get detail/unified-ecosystem--build-the-record-as-pieces--20` prints that detail record; `ctx store get notes/first-run` after its removal prints `store#notes/first-run: removed` with `why: superseded by the seed` and its `at` time. |
| store | `ctx store list <container> [--<field>=<value>]... [--json]` | changed surface (round five): a file under a declared container that is no record is named by its key as `<key>: not a record: <reason>` after the good records, rc 0, the good records still listed; `--json` records hold the good records alone and a `strays` array names each stray key and reason when any; filters unchanged. | `ctx store list containers` prints the declared containers; `ctx store list items` prints `a \| what: a`, `b \| what: b` and `items/stray.txt.bak: not a record: the record is malformed at line 1` rc 0. |
| store | `ctx store put <container>/<id> \| <container> [--<field>=<value>]... [--stdin=<field>]` | unchanged | `ctx store put notes/first-run --stdin=body < note.txt` creates the record and prints its id; declaring a container: `ctx store put containers/notes --description="Run notes" --minting=generated --add-fields="body: required block"`. |
| store | `ctx store search "<query>" [--container=<name>] [--json]` | unchanged | `ctx store search "posix" --container=notes` prints matching live records one row each. |
| store | `ctx store set <container>/<id> [--<field>=<value>]... [--add-<field>=<item>]... [--unset=<field>]` | unchanged | `ctx store set notes/first-run --add-ref=unit#demo/task/setup` changes the record's fields and prints its id. |
| docs | `ctx docs audit [<repo>...]` | the record audit names each converted piece with what is off and the docs command that puts it right once migration ran: a duplicate block marker, an unknown field or block, a header repo or slug unlike its address (kept in `original`), a missing required field or a value outside its set or a wrong shape, a duplicate key or id, and a non-doc file left in place with no docs command (RULED26 ruling one; MC7 2186bb8a) | `ctx docs audit` prints `<piece>: <what>; fix: <docs command>` per issue and `ctx docs audit` over a clean corpus is silent. |
| docs | `ctx docs check <repo>...` | unchanged surface (keeps the git way) | `printf 'M\tprojects/demo/src/x.ts\ndocs/demo/x.md\n' \| ctx docs check demo workspace` checks coverage, freshness, and dead sources over the delta. |
| docs | `ctx docs entry <repo> <slug> <block> [<key>] [--<field>=<value>]... [--remove --reason=<text>]` | changed surface: the placing flags (`--after=<key>`, `--first`) and the address by place leave the verb; blocks print in grammar block order and entries by name; an entry with no key adds a new entry with its generated id drawn, a key edits in place, and a key field and an id never change in place (an in-place key-field edit refuses); a duplicate block name refuses; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: entry: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; a keyless or legacy entry keeps its generated record id, while `ctx docs ids` keys only keyless contract rules and responsibilities; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs entry workspace the-record contract --rule="Closers close preceding occurrences" --evidence=closer.awk` adds a new contract entry, its id drawn; it prints by name. |
| docs | `ctx docs gate [--since=<rev> \| --drift \| --stdin \| --test-matrix]` | unchanged | `ctx docs gate --test-matrix` runs the audit plus the check and ends `TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED`. |
| docs | `ctx docs get <repo>/<slug>/<key>` | unchanged surface except the `header` entity renders blocks in grammar order and entries by name from the doc and piece records (no stored order or comment lines) | `ctx docs get workspace/the-engine/the-engine-r8` prints that entity's fields whole. |
| docs | `ctx docs header <repo> <slug> [--description="..."] [--add-source=<glob>]...` | unchanged | `ctx docs header workspace plugins --add-source=extensions/git/**` changes that header field without reading the doc. |
| docs | `ctx docs ids [<repo>] [--dry-run]` | changed surface: `ctx docs ids` keys only keyless `@contract` rules and `@responsibilities` entries; it removes the generated-id record and creates the id-keyed record in one write list with the fixed removal reason `keyed by ctx docs ids` on its trace, and the removed generated-id address answers removed and why; keyless `@dependency_rules` and other keyless or legacy entries keep their generated record ids fixed at birth or conversion and are never renumbered; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` (master answer smaller; human ruling of 2026-12-25) | `ctx docs ids --dry-run` lists each keyless contract rule and responsibility it would key and writes nothing; `ctx docs ids` keys those entries in one write list, removing each generated-id record and creating the id-keyed record. |
| docs | `ctx docs new <repo> <slug> --kind=<kind> --description="..."` | changed surface: `ctx docs new` creates only a doc's header and has no placing flags; a doc name that was removed is free again and `ctx docs new` creates it anew, born at the version after its last one with the removal record given way in the same write and older traces kept (RULED26 ruling two; the doc container declares `remove: "free"`); before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs new workspace billing --kind=capability --description="Billing runs" --sources=src/billing/** --keywords=billing,invoices` creates the doc holding its header. |
| docs | `ctx docs nudge <unit> [--task=<slug>]... [<repo>...]` | unchanged surface (the nudge reads the unit's scopes in hand as JSON data, parsing no printed text, through the kept `ctx unit task list <unit> --status=progress --json` read; it binds the `scope-in-hand` point, ruled by the human on 2026-12-25, and `load-end`, and no longer a scope's conclusion; whether it gains a scope-selection flag or nudges every scope in hand is left open to Q5 of the hooks table; master answer smaller; question 17) | `ctx docs nudge signup-city` prints the task nudge for the unit's scopes in hand, matching docs and top pitfalls. |
| docs | `ctx docs pitfall <repo> <slug> [<id>] [--summary="..."] ... [--remove --reason=<text>]` | changed surface: the placing flags (`--after`, `--first`) leave the verb; blocks print in grammar block order and entries by name; an in-place key-field edit refuses; a duplicate block name refuses; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: pitfall: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs pitfall demo-web cart-ui cart-ui-p1 --severity=high` sets that pitfall's severity. |
| docs | `ctx docs query <repo> <slug> [--section <name>]` | unchanged | `ctx docs query --index` prints the corpus index whole (ends with the entry count); `ctx docs query workspace/the-engine --section contract` prints that section. |
| docs | `ctx docs read <repo> <slug>` | changed surface: `ctx docs read` prints the doc as the extension prints it, blocks in grammar block order and entries by name; `ctx docs read --hash` prints the logical address and the sha256 of the printed doc (the fingerprint changes once at the migration and holds after; the code graph reads every doc again once); the read help and the words of R27 and R28 change accordingly; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs read workspace the-record` prints the printed doc (grammar order, entries by name); `ctx docs read --hash workspace` prints one address and the printed doc's sha256 per doc. |
| docs | `ctx docs remove <repo> <slug> --reason=<text> [--dry-run]` | changed surface: a removal requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: remove: a removal needs its reason; say why (--reason="...")`), the reason carried to every removal item's `why` and trace; the doc's name is free again and `ctx docs new` may create it anew, born after its last version with the removal record given way and older traces kept (the 24 containers whose names today's verbs give back declare `remove: "free"`; `pitfalls` stays retired, RULED26 ruling two); before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs remove workspace retired-unit --reason='retired: replaced by the engine guide' --dry-run` prints the doc it would remove and writes nothing. |
| docs | `ctx docs replace [<repo> [<slug>]] --old="text" --new="text" --count=<N>` | unchanged | `ctx docs replace workspace --old="ctx docs gate --drift" --new="ctx docs gate --drift --stdin" --count=3` replaces the counted occurrences. |
| docs | `ctx docs rule <repo> <slug> <category>/<rule-slug> [--<field>=<value>]... [--remove --reason=<text>]` | changed surface: the placing flags (`--after`, `--first`) leave the verb; blocks print in grammar block order and entries by name; an in-place key-field edit refuses; a duplicate block name refuses on a new write; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: rule: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs rule workspace conventions git/conventional-commits --caution="A free form subject breaks the changelog grouping"` edits that rule block. |
| docs | `ctx docs search "<term>" [--repo=<repo>] [--type=<type>] [--limit=N] [--json]` | unchanged | `ctx docs search "store.search" --type=contract` prints one row per matching entity. |
| docs | `ctx docs section <repo> <slug> <block> < block` \| `ctx docs section <repo> <slug> <block> --remove --reason=<text>` | changed surface: the placing flags (`--after`, `--first`) leave the verb; blocks print in grammar block order and entries by name; a duplicate block name refuses; an in-place key-field edit refuses; the stdin form replaces or creates by name; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: section: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs section demo-web cart-ui see_also < see-also.block` replaces that block from stdin. |
| docs | `ctx docs write <repo> <slug> [--replace [--reason=<text>]] [--dry-run] < doc` | changed surface: corpus pieces reworked behind it and a write costs at most three program starts in step four; `ctx docs write --replace` requires `--reason=<text>` when the rewrite drops any piece (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: write: a replacement that drops a piece needs its reason; say why (--reason="...")`), the reason applied to every piece it removes; a `--replace` dropping no piece needs no reason; before migration the format 1 gate refuses it rc 1 naming `ctx migrate` | `ctx docs write workspace billing --replace --reason='rewrite: billing rules moved' < billing.md` stores the whole doc from stdin. |
| ideas | `ctx ideas add <id> --what=<line>\|--stdin=what` | unchanged (reworked to the private door in step four behind it) | `ctx ideas add rust-driver --stdin=what < idea.txt` adds one OPEN idea under rust-driver. |
| ideas | `ctx ideas drop <id> --reason=<text>` | unchanged | `ctx ideas drop rust-driver --reason="met by the storage rework"` drops that OPEN idea with its reason. |
| ideas | `ctx ideas get <id>` | unchanged | `ctx ideas get rust-driver` prints that idea whole. |
| ideas | `ctx ideas list [--status=OPEN\|PICKED\|DROPPED]` | unchanged | `ctx ideas list` prints OPEN ideas complete and uncapped; `ctx ideas list --status=PICKED` lists the picked ones. |
| ideas | `ctx ideas pick <id> --by=<unit>` | unchanged | `ctx ideas pick rust-driver --by=storage-rust` picks that OPEN idea for unit storage-rust. |
| ideas | `ctx ideas search "<query>"` | unchanged | `ctx ideas search "driver"` prints matching ideas one row each. |
| ideas | `ctx ideas set <id> [--<field>=<value>]...` | unchanged; the free edit again (round two C, ffef0984): `_decl/idea` declares no moves, so set reopens a PICKED or DROPPED idea to OPEN, changes `dumped`, traces change `not_said` with no why and bumps the version, while unset what still refuses and pick and drop keep their own OPEN-only and pairing pre-checks | `ctx ideas set rust-driver --stdin=why < why.txt` changes that field in a checked write. |
| detail | `ctx detail seed <address>` | unchanged | `ctx detail seed unit#signup-city/task/find-the-drop` writes version 1 (the item whole) and prints `store#detail/signup-city--find-the-drop--1`. |
| detail | `ctx detail put <address> --body-file=<file> --change=first\|changed\|wrong [--why=...]` | unchanged | `ctx detail put unit#signup-city/task/find-the-drop --body-file=body.md --change=changed --why="the plan now lists the test"` writes a new version and prints `store#detail/signup-city--find-the-drop--2`. |
| detail | `ctx detail swap <address> --old-file=<file> --new-file=<file> --change=changed\|wrong --why=<one line>` | unchanged | `ctx detail swap unit#signup-city/task/find-the-drop --old-file=old.txt --new-file=new.txt --change=changed --why="the city is copied into the contact"` writes a new version with the stretch replaced and prints its full address. |
| detail | `ctx detail get <address>` | unchanged | `ctx detail get unit#signup-city/task/find-the-drop` prints the header line and the body whole. |
| detail | `ctx detail drift <unit>` | unchanged | `ctx detail drift signup-city` names stale summaries, open scopes without READ WITH IT, and bad reading maps. |
| detail | `ctx detail scope <unit> <task>...` | unchanged | `ctx detail scope signup-city find-the-drop` prints the READ lines, MAP lines, and CHAIN lines for that scope. |
| ast-doc-graph | `ctx ast-doc-graph index` | unchanged | `ctx ast-doc-graph index` indexes the TypeScript sources and docs corpus into the graph store. |
| ast-doc-graph | `ctx ast-doc-graph query <subcommand> [args...]` (`symbol`, `search`, `callers`, `callees`, `rules`, `pitfalls`, `stats`) | unchanged | `ctx ast-doc-graph query stats --db .contexture/cache/ast-doc-graph/graph.json` prints aggregate graph counts; `ctx ast-doc-graph query search record` searches docs rules and code symbols. |

---

## 3 REFERENCE-WRITING ACTS

Master note one (finding WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE, provisional answer, not a ruling of the human's; question 20): every act of the new commands that writes a reference refuses a reference to nothing in the core's own decision, so that every caller refuses alike, the private door's record writes among them. References are stored as built-in `ref` lines on the record; a declaration may declare its own required field named `ref`, split from the built-in reference lines, while declaring `ref` optional or as a list is refused (table 3 section 2.1; cross-pass decision and MASTER check 10). The core's decision checks the reference (the same check the adds do through `refs_check` today, extended to the writes that lacked it), never only the command line. The common refusal shape is one line:

`refused: <act>: <ref> names nothing; check it or drop it (<flag>)` with `ERR_ENTITY_NOT_FOUND`, rc 1. The header states the common form; each row's Refuses field and the pinned example below pin the exact wording of its flags. Pinned example: `ctx unit scope begin signup-city find-the-drop --objective='Find where the city is lost between the form and the welcome mail' --part-of=unit#signup-city/scope/gone` prints `refused: scope begin: unit#signup-city/scope/gone names nothing; check the scope or drop the flag (--part-of)`.

The stamp is not a reference: `--rhythm` names a rhythm by name, resolved to the copy in effect, and the core's decision checks it as today (name, step, gate); a stamp naming no rhythm in effect refuses `refused: <act>: <name> names no rhythm; see the rhythms (ctx rhythm list)` (`ERR_ENTITY_NOT_FOUND`) and a stamp whose step or gate the rhythm lacks refuses `refused: <act>: the stamp <name> <N> <GATE> names no step of rhythm <name>; see its gates (ctx rhythm show <name>)` (`ERR_INVALID_ARGUMENT`). No act writes a gate fact; gates and the human's yes are a step's own words and the laws, nothing stored; no act carries `--gate` or `--yes`.

| Act (row) | What it writes a reference for (flag) | Core decision check | Refusal pinned by example |
|---|---|---|---|
| `ctx unit begin` (1.1) | `--part-of=<unit#.../scope/...>`: the new unit's `part_of`, and the wait on the master side about that scope; `begin` takes no `--repos` (repos set by `unit update` part `repos` only; the bootstrap alias carries the old repos argument at birth) | yes, in the unit begin decision | `refused: begin: unit#corner-shop/scope/gone names nothing; check the scope or drop the flag (--part-of)` |
| `ctx unit close` (1.1) | no new reference (its operand names the unit; the handback closes the master's wait by the `part_of` the unit carries, not a new reference flag) | operand check | `refused: close: unit orders-csv names nothing; check the name (ctx unit list)` |
| `ctx unit update` (1.1) | `--part=part_of --set=<scope\|none>`; `--part=ref_units --set=<unit#...>[,<unit#...>...]\|none` (a unit's reference units); `refs` is not a part (MASTER check 15); `objective`, `title`, `outcome`, `repos` are not references | yes | `refused: update: gone names nothing in unit team-handbook; check the scope or set none (--set)` |
| `ctx unit scope begin` (1.1) | `--part-of` (scope parent); `--ref` (grounding refs) | yes | pinned above with `--part-of=unit#signup-city/scope/gone` |
| `ctx unit scope conclude` (1.1) | `--digests` (old entries its outcome digests); no `--report` (a lane's report is its own act `ctx unit lane report` and a scope carries none) | yes for `--digests` | `refused: scope conclude: unit#signup-city/entry/2026-01-01-x names nothing; check the address or drop the flag (--digests)` |
| `ctx unit scope reopen` (1.1) | no new reference (names its scope operands; scope address checked) | scope name check | `refused: scope reopen: gone names nothing in unit signup-city; check the scope (ctx unit load signup-city)` |
| `ctx unit scope update` (1.1) | `--part=part_of --set=<scope\|none>`; `--part=refs` takes `--set=<address>[,<address>...]\|none` (the whole list), `--add=<address>` (one address), or `--replace=<address> --with=<address>` (one address by another), each address checked as a reference; `objective`, `criteria`, `description`, `details`, `plan`, `outcome`, `dropped_why`, `title` are not references | yes | `refused: scope update: gone names nothing in unit signup-city; check the scope or set none (--set)`; `refused: scope update: file#.contexture/nope names nothing; check the address or drop it (--set)` |
| `ctx unit note add` (1.2) | `--about=<scope>...` (connection about); `--puts-right=<note>` (the note it puts right); `--ref` (grounding) | yes | `refused: note add: gone names nothing in unit signup-city; check the scope or name none (--about=none)` |
| `ctx unit note update` (1.2) | `--part=about --set=<scope>[,<scope>...]\|none` | yes | `refused: note update: gone names nothing in unit signup-city; check the scope or set none (--set)` |
| `ctx unit wait on` (1.2) | `--about=<scope>...` (connection about); `--child=<lane>` (the wait's `child`, set to the lane's address `unit#<unit>/lane/<lane>`) | yes for both | `refused: wait on: gone names nothing in unit signup-city; check the scope or name none (--about=none); refused: wait on: lane gone names nothing in unit signup-city; check the lane (ctx unit load signup-city)` |
| `ctx unit wait arrived` (1.2) | `--read-at=<address>` where what came is read; the wait it closes | yes for `--read-at` | `refused: wait arrived: unit#signup-city/lane/gone names nothing; check the address or drop the flag (--read-at)` |
| `ctx unit wait update` (1.2) | `--part=about --set=<scope>[,<scope>...]\|none`; `--part=finding --set=<finding address>`; `--part=read_at --set=<address>`; `on`, `for`, `what`, `why` are not references | yes | `refused: wait update: gone names nothing in unit signup-city; check the scope or set none (--set)` |
| `ctx unit finding settle` (1.2) | `--digests=<note\|address>...` (what it digests); `--in=<scope>` (where settled); `--ref` (grounding) | yes | `refused: finding settle: n9 names nothing in unit signup-city; check it or drop it (--digests)` |
| `ctx unit finding replace` (1.2) | `--replaces=<NAME>...` (the replaced findings); `--in`; `--digests`; `--ref` | yes | `refused: finding replace: OLD_ONE names nothing in unit signup-city; check the name or drop it (--replaces)` |
| `ctx unit finding update` (1.2) | `--part=settled_in --set=<scope\|none>`; `--part=digests --set=<address>[,<address>...]\|none`; `--part=refs` takes `--set=<address>[,<address>...]\|none` (the whole list), `--add=<address>` (one address), or `--replace=<address> --with=<address>` (one address by another), each address checked as a reference; `statement`, `reason`, `ruled_out`, `details`, `withdrawn_why` are not references | yes | `refused: finding update: gone names nothing in unit signup-city; check the scope or set none (--set)`; `refused: finding update: file#.contexture/nope names nothing; check the address or drop it (--set)` |
| `ctx unit lane delegate` (1.3) | `--part-of=<scope>` (the scope the lane is handed from); `--ref`, `--task`, `--decision`; writes the wait on the child about the scope handed from; the brief's `--scope` steps are free text, not references (MASTER check 15) | yes | `refused: lane delegate: unit#orders-csv/scope/gone names nothing; check the scope or drop the flag (--part-of)` |
| `ctx unit lane record` (1.3) | `--ref=<address>` (grounding refs of the journal entry) | yes | `refused: lane record: unit#orders-csv/scope/gone names nothing; check the address or drop the flag (--ref)` |

`--lane=<lane>` is no flag on any act but `ctx unit load`: a child boots with `ctx unit load <unit> --lane=<lane>`, and `ctx unit lane record` and `ctx unit lane report` take the lane as their operand. No record carries a lane field, and nothing else is inside a lane (no nested scope, note, wait, or finding). `ctx unit load` checks in the core's own decision that the lane names a lane of the unit and refuses a missed lane with one shape: `refused: load: lane gone names nothing in unit orders-csv` (`ERR_ENTITY_NOT_FOUND`, 1.6). This is a named choice (question 26). The rhythm module's commands (`ctx rhythm list`, `show`, `current`, `write`, `remove`) name a rhythm by name resolved to the copy in effect and write no reference; the stamp check above states the stamp's refusal.

Every act above refuses a reference to nothing in the core's own decision (the master's lean stands as the provisional answer; question 20). The acts that write no new reference and have no row above still check their operands and addresses exist or are in the state the move needs, as their rows' Refuses fields say: `ctx unit reopen`, `ctx unit plan add`, `ctx unit plan tick`, `ctx unit note let-go`, `ctx unit wait let-go`, `ctx unit finding withdraw`, `ctx unit scope drop`, `ctx unit scope park`, `ctx unit scope turn-to`, `ctx unit lane report`, `history`, `refers`, `events`, `search`, `check`, `load`, `get`.

---

## 4 WHAT THE RULINGS CHANGED FROM THE REPLAY

Where the replay of the draft of A35 and a ruling differ, the ruling stands (finding WHAT_IS_BUILT). The table freezes these changes into every row and example above; the master's answers of 2026-12-25 take the place of the dispatcher's provisional answers on the points they name, the sixth point (the `scope-in-hand` hook point) and the docs' order are ruled by the human on 2026-12-25, and the human's rulings on the names of 2026-12-25 (A40: rhythms as records, each kind its own update and nothing in a unit removed or looked at, the lane the twin of today's, and the two words close and entry and journal) take back the points named below:

| Ruling | Replay showed | The table holds |
|---|---|---|
| Merged-list ruling at A35, part B skipped (no writer kept on a record) | `--from=...` on a write into another unit; `NEW FROM OUTSIDE` lines for a note from another unit and for a correction from outside; `written from unit ...` lines in answers | no `--from` flag; a note written into a scope from another unit shows as a note about that scope with nothing marking it new; an update's answer lists what refers to the changed thing and there is no corrected-since line at a load; arrivals on a wait (a handback, a lane's return) show as new at the owner's next load, the wait saying on whom it was and where what came is read, until the owner acts in that scope; no owner line for an update from outside and no rule from outside only wrong yet (teaching and wait) |
| Merged-list ruling at A35, part C (rhythms), taken back by A40 | `ctx unit rhythm define ... --for=workspace`; `ctx unit rhythm promote`; removing a workspace rhythm as a record; workspace and extension rhythms as files; a unit's own rhythm a record | every rhythm of the workspace's and of an extension is a record of the rhythm module's one container, one record for each copy (workspace copy keyed `<name>` above an extension's copy keyed `<extension>/<name>` above the builtin, the builtin compiled and no record); `ctx rhythm` is the rhythms' home with `list`, `show`, `current` as today and new `write` and `remove`; no promote and no unit rhythm acts; the unit keeps today's stamp as its `rhythm_stamp` field carried by `--rhythm` on any act that writes into the unit and on lane delegate, checked against the copy in effect, the answer printing the next gate, read by `ctx rhythm current`; gates and the human's yes are a step's own words and the laws, nothing stored |
| Merged-list ruling at A35, the replay's two (part D) | the load showed a stale-plan `hint:` line at ordinary loads; a wait about a waiting scope turned it in hand (`old-invoices is in hand now`) | the stale hint leaves plain ctx (the harness asks at its own last act); a wait about a scope does not turn it in hand; the acts that do are a plan edit (plan add or plan tick), a part begun in it, a finding settled in it, a delegate from it, and its conclusion; a scope update that takes a plan line's tick back follows the plan edit's turning rule (provisional, question 48) |
| Merged-list ruling at A35, part F (today's verbs with no new verb) | not applicable (replay did not play today's verbs) | stamp, audit, and refresh answer rc 0 with one line saying they are gone and why (the stamp line names the `--rhythm` flag and `ctx rhythm current`); board answers as the load; record as a note about no scope, its `--rhythm` carrying the unit's stamp; close is the same word now requiring an outcome, and any call without it refuses rc 1 naming `--outcome`; transfer refuses naming the write-first order: `ctx unit note add`, `ctx unit scope begin`, `ctx unit wait on`, `ctx unit finding settle`, then `ctx unit note let-go`, `ctx unit wait let-go`, `ctx unit finding withdraw`, `ctx unit scope drop`; two writes, each its own command; until the stable version |
| Ruling N (the rest of the replay's eighteen) | `drop` refused only implicitly; conclude refusal for unticked lines unclear; the draft's SCOPE begin says why and the replay did not play a begin with why | begin takes no why (ruling N); conclude lists plan lines not ticked and refuses nothing; drop is refused over an open wait or part as conclude is; a note can be let go whatever it is about (A40 takes back the refusal of a note about an open scope); an arrival says what came or rides a finding; a settle may digest a note already out of the front and says so; gate close and its short evidence text leave with the gate container (A40) |
| A35 names (scope in place of task; note, wait, plan, park; old addresses keep answering) | replay already used the new words; `--sections` on delegate and `--brief` were invented | `scope`, `note`, `wait`, `plan`, `park` stand; old words and addresses keep answering; delegate takes the ruled lane create parameters instead of the invented `--brief`/`--sections`; `gate` is gone as a container word (A40), and `entry` and `journal` are the ruled stored words at today's real addresses |
| Ruling L (lanes), rewritten by the A40 lane ruling | `ctx lane create`, `ctx lane record`, `ctx lane report`, `ctx lane show` still separate; delegate `--brief`/`--sections`; the report rode conclude as one flag on one line; a child's records nested inside the lane; `--lane` on the acts | a lane is one record inside its unit with its brief, its report, and the scope handed from as fields, its journal entries records inside it, and nothing else inside; its commands are delegate (today's create, taking the brief with today's parameters, printing the dispatch prompt, leaving a wait on the child about the scope handed from), record (the child's journal entry as it goes), and report (the whole report on standard input, refused when empty or lacking a section the brief names, its landing the lane's return arriving on the parent's wait, shown as new until the parent acts); a child uses no scope, plan, note, wait, or finding command inside its lane and a finding it would propose goes in its report; a lane sent out again gets a new wait by `ctx unit wait on`; a lane has no status, no conclude, and no reopen; `--lane` leaves every act but load; `ctx lane` stays quiet aliases (create, record, report, show; show defaults to report, recipe maps to brief, `--json` kept); scope, note, wait, and finding are declared once, under the unit; the journal container is a lane's journal, new entries and migrated old entries alike |
| Ruling on the help mechanism and usage lines | not applicable | each new command declares its usage line as `ctx <module> help --usage` prints it (help.rs at main 8dc45b2c); every new command's usage line above is that declaration; section 1.7 keeps both of today's `ctx unit migrate` usage lines (the per-unit form and `--all`); delegate carries `--replace`; the verb-level lines for the new subcommand families are named in HOW A ROW READS (`ctx unit lane`, `scope`, `plan`, `note`, `wait`, and the existing `task`, `finding`, `entry` lines); `ctx rhythm help --usage` prints its five lines of section 1.4; `ctx unit rhythm`, `ctx unit gate`, and `ctx unit word` leave |
| Master's answers at the check of the tables (2026-12-25; taken in this table, open to human ruling where the master said so; several points taken back by A40) | the load one command with no pages; the report riding conclude's `--report` flag; `--scope` flags on plan edits; `--json` only on kept list and diagnose; aliases inventing a reason or a changed text the old verb never took; the search spelling `--text`; begin carrying `--repos`; a ticked line refused; remove refusing a finding, a wait, or a gate fact; `--on` on the four acts of 1.4; the docs order kept twice | the load keeps its pages as today, one content for every reader, paged `ctx unit load <unit> [<page>]`, load-end after the last page with today's pairs, load-pre and load-post staying (master answer one); every alias records a fact the old verb never took as not said, never invented, while an old flag an alias cannot carry refuses by name (master answer three); plan add and plan tick take the scope as the optional operand `[<scope>]` (master answer five); the report keeps an act of its own, `ctx unit lane report <unit> <lane>`, whole on standard input in today's section grammar, refused when empty or lacking a section its brief names, its landing closing the parent's wait as arrived and shown as new until the parent acts, no partial report and no conclude (master answer four, rewoven by the A40 lane ruling); a child's nested records and the lane flag are taken back by A40: a lane is one record with brief, report, scope handed from, and journal entries inside, and the lane acts are delegate, record, report, and `ctx unit load --lane`; `--gate`, `--yes`, `--piece`, word give's shapes and takes, the gate container word, and word fact id `g1` are taken back by A40 (gates and the human's yes not stored); `begin` takes no `--repos`, repos set by `unit update` part `repos` only and the bootstrap alias carrying the old repos argument at birth; a line ticked twice answers rc 0 saying it is ticked already and `ctx unit scope update --part=plan --line=<N> --set=unticked` takes the tick back; the five kinds' updates carry the parts listed in 1.5; a unit's status words `active` and `closed` and the container words `entry` and `journal` are ruled by A40, and `gate` is gone; references are stored as built-in `ref` lines, and `unit update` on part `ref_units` only sets a unit's reference units; search keeps today's spelling, the query first with `--unit`, one spelling only; `--json` stays wherever today's verb has it and the new commands carry none, the docs nudge reading the kept JSON scopes in hand through the kept list read and parsing no printed text; no looked field, no corrected-since load part, no corrective act on any address, no removal from a unit; the rhythm module's five commands and the unit's `rhythm_stamp` field as the A40 rhythms ruling holds |
| Human rulings of 2026-12-25 (the `scope-in-hand` hook point; the docs keep no order of their own) | the docs' order kept twice, in a skeleton and as a position on every piece; a keyless entry named by its place; placing flags on the docs entry verb and an address by place | the docs keep no order of their own: no skeleton on the doc record, no position on any piece, no final newline field; a doc prints its blocks in the grammar's block order and the entries of a block by name; the docs' placing flags (`--after`, `--first`) and the address by place leave the docs verbs; a keyless or legacy entry gets a generated id record fixed at birth or conversion and never renumbered, while `ctx docs ids` keys only keyless contract rules and responsibilities, removing the generated-id record and creating the id-keyed record in one write list with the fixed removal reason `keyed by ctx docs ids` on its trace; the docs nudge binds `scope-in-hand` (fired when a scope is begun in hand, turned to, or turned in hand by ctx itself) and `load-end`, and no longer a scope's conclusion |
| Human ruling of 2026-12-25 (A40): rhythms as records | `ctx unit rhythm define`, `change`, `remove`, `take`; `ctx unit gate close`, `skip`; `ctx unit word give`, `take-back`; containers `gate` and `rhythm`; a rhythm field on a scope and a lane; `--gate`, `--yes`, `--piece`; the rhythm part of the load | every rhythm of the workspace's and of an extension is a record of the rhythm module's one container (workspace copy above extension copies above builtin, builtin compiled); `ctx rhythm` is the home, no quiet alias, with `list`, `show`, `current`, `write`, `remove`; no `ctx unit rhythm`, `ctx unit gate`, or `ctx unit word`; a unit keeps today's stamp as its `rhythm_stamp` field set by `--rhythm` on any act that writes into the unit and on lane delegate, checked against the copy in effect, the answer printing the next gate, read by `ctx rhythm current`; gates and the human's yes stay a step's own words and the laws, nothing stored; the installer writes and removes an extension's rhythm records untraced; the migration converts rhythm files and carries each unit's last stamp |
| Human ruling of 2026-12-25 (A40): each kind its own update, nothing in a unit removed or looked at | generic `correct`, `looked`, `remove` on any address; a `looked` field on every record; the load's corrected-since part; removal of a unit module record; `correct` on a rhythm with the human's yes | each kind has its own update under the unit, scope, note, wait, and finding, saying changed or wrong with its why and taking one labelled part, an exact stretch, or text added at the end; `correct`, `looked`, and `remove` are not built; nothing in a unit is removed (a note or wait is let go, a finding is withdrawn, a scope is dropped, each with its why, and a note can be let go whatever it is about); every unit module container declares `remove: "never"`, the removal record and its trace staying in the foundation for the modules that remove; no looked field, no corrected-since line at a load, and an update's answer lists what refers to it |
| Master's check answers of 2026-12-26 | code the master's check of steps three to five found off: close refusing without outcome while the alias recorded not_said; scope update refusing concluded and dropped scopes; reopen landing in hand; lane report refusing unknown sections and a non-section first line; rhythm current losing completed and stale lines; the record alias refusing --thread=none, --group, and --slug; an optional declared ref accepted; a literal unknown time in docs records; a doc that fails conversion stopping the migration; a removed name never reused; stored words standing, state, left, origin, extension | taken: close requires `--outcome` with no alias, reopen optional reason `not_said`, reopened scope waiting; scope update takes parts on concluded/dropped scopes without reopening; waiting concluded tells `scope-concluded` alone and scope-in-hand fires only on begin in hand, turn-to, or ctx turning a waiting scope in hand for work going on; lane report keeps sections beyond the brief and preamble under REPORT, refused only when empty or missing/empty a brief-named section; rhythm current keeps completed and stale lines; record alias accepts `--thread=none`, `--group`, `--slug` not carried and refuses `--thread` non-none, `--closes`, `--supersedes`, `--knowledge`; an optional declared `ref` is refused beside a list ref; migrated data records omit unknown times, declarations are born at migration; migrated ledger keeps every piece (`original`, retired ids, owner/state) and stored pointers are never rewritten; docs conversion passes and names failing docs with post-migration commands, dry-run preview and audit name the same, old addresses resolve by shown key; declaration third word `remove: "free"`; stored fields `status` and `left_why`, no rhythm origin/extension; `--child` stays on wait on, ruled 2026-12-26; TO GO removed (unit update `refs` part, finding `title`, brief scope reference check, new journal `group`, `rhythm#` get surface, reopen example in ideas); TO STAY kept (`load --json`, tick-back turning a scope in hand) |
| Human ruling of 2026-12-25 (A40): the lane the twin of today's | `ctx lane create`, `ctx lane record`, `ctx lane report`, `ctx lane show` as separate small verbs; a lane's status, conclude, and reopen; nested scope, note, wait, finding under the lane; `--lane` on every act | a lane is one record inside its unit with its brief, its report, and the scope handed from as fields, its journal entries records inside it, and nothing else inside it; its commands are delegate (today's create, leaving a wait on the child), record (the child's journal entry as it goes), and report (the whole report on standard input, refused when empty or lacking a section the brief names, its landing the lane's return arriving on the parent's wait, shown as new until the parent acts); a child uses no scope, plan, note, wait, or finding command inside its lane and a finding it would propose goes in its report; a lane sent out again gets a new wait by the ordinary wait on; no lane status, conclude, or reopen; `--lane` leaves every act but load; the journal container is a lane's journal, new entries and migrated ones alike; `ctx lane` stays quiet aliases |
| Human ruling of 2026-12-25 (A40): the two words | the draft's `end` as the unit's ending act; `active` and `ended`; a gate container word beside entry and journal | the unit's ending act is `close`, today's word, and its status is `active` or `closed`, said the same in storage, the load, and refusals; `entry` is a unit's old entry and `journal` a lane's journal, new entries and migrated ones alike, both today's real addresses with no alias; the hook point for a unit's close keeps today's name `close` (master's reading, provisional) |
| Four rulings of 2026-12-26 (RULED26) | a doc failing conversion stopping migration with edit-the-old-doc fix lines; removed names never reused anywhere; stored words `standing`, `state`, `left`, and rhythm `origin`/`extension`; `--child` given as the lane ruling's own words | a doc that does not fit conversion passes and is named (duplicate block one block both entries, duplicate key/id lowest counter with first plain and rename listed, missing required/outside set/wrong shape landed with what it holds, header repo keeps address, unknown field kept as `original`, non-doc file left named, dry-run preview and audit name each with post-migration docs command); the declaration third word `remove: "free"` beside `never`, absence retired, shared logic checks it, docs 24 containers free and `pitfalls` retired, freed name born after last version with removal record given way and older traces kept; `status` on note/entry/rhythm/wait, `left_why` on note/entry (`left` the old entry status word alone), rhythm `origin`/`extension` derived from the key; `--child` stays on `ctx unit wait on`, ruled 2026-12-26 |

---

## 5 SELF-CHECK AGAINST THE DRAFT TESTS AND RULINGS

Held against the draft's TESTS (finding WHAT_IS_BUILT / detail task settle-what-is-live-and-how-it-is-digested):

1. **Every reader gets what it needs**: load, get, history, refers, events, search, check give each reader its read; a lane's load reads its brief, the scope it was handed from, and the unit's findings (the A40 lane ruling); a referenced unit rides in as its scopes' lines and the first line of each finding, every line an address (ruling M keeps the bounded load restated later).
2. **Things leave the front when digested and nothing needed is lost without a line naming it**: finding settle's answer names digests and still-live notes (`there are also these`); conclude lists notes that leave, findings settled, plan lines not ticked, old entries digested (gates left open is gone: gates are not stored); withdraw says what comes back; search labels what no longer stands; old entries are shown apart with a footer naming how many and the read of one whole (ruling M).
3. **One moment is one write**: each row is one write; only `ctx unit wait arrived ... + finding settle ...` lands as one joined write; every other pair of acts is two commands, each its own write.
4. **The load stays bounded by tending**: findings always whole; replaced findings reachable and no longer loaded; a replacing finding takes several; the plan is a short checklist; `note` is the last verb to reach for.
5. **A fresh context continues with no boot or handoff entry and with no last act having been made**: no period stamp, boot, handoff, receipt, or closing entry is written; the unit's `rhythm_stamp` field is the rhythm stamp only, where the agent says the work is and never that a gate was passed; the record as a whole carries where the work is; the load has no stale hint in plain ctx; the record is readable by plain ctx.
6. **The record is the same in every harness and readable by plain ctx**: every command is plain `ctx` naming the unit; a harness implies the unit and the lane and may drop the same arrival line into the conversation at the next turn; a lane boots with `ctx unit load <unit> --lane=<lane>`; no harness-only field.
7. **It works outside software**: scenario 7's piano plays in the replay on these rows unchanged.
8. **Today's records are carried over**: old entries shown apart (container word `entry` at today's real address, no alias; a lane's old entries `journal`, a lane's journal new entries and migrated ones alike); old addresses keep answering; today's verbs are quiet aliases or have the ruling F answers; `ctx unit migrate` and `ctx migrate` surfaces kept; the migration rows for the rhythm files, the unit's last stamp into `rhythm_stamp`, the unit module's declarations with `remove: "never"` on every container, and the rhythm module's container stand; gate facts, word facts, the looked field, unit removal, the nested lane containers, and the unit's own rhythm leave on purpose.
9. **It costs fewer turns and tokens than today**: the table adds no new mandatory acts beyond the draft's set; the lane's three commands (delegate, record, report) and the rhythm module's five (list, show, current, write, remove) are the ruled bare minimum.
10. **Our harness can drive it natively, its todo tool writing the plan**: plan add and plan tick are the plan edits; a harness may set the plan whole (ruling N).
11. **A mistake is cheap to fix and leaves a trace**: each kind's update has three granular forms and changed or wrong with why (the parts listed in 1.5), and `ctx unit scope update` takes a plan line's tick back; a line ticked twice is not refused; nothing says looked and no corrected-since line is kept; history reads the traces; withdraw restores what it digested; nothing in a unit is removed (let go, withdraw, and drop answer at the address with why; a removed store record or docs entry answers removed at its address); the update's answer lists what refers to the thing.
12. **The human's five conditions hold**: every act left to the agent's judgement in the replay's AGAINST_THE_TESTS keeps its row; the table adds no new agent judgement beyond the draft's choices named in section 6.

Held against the rulings:

- Names at A35 stand; new words and stored words are ruled by the human at A40; display title is a field updated through its kind's update part `title`; generated names follow the one renaming rule (old names answer).
- Every reference-writing act has its row in section 3 and refuses a reference to nothing in the core's own decision (master note one, provisional); the stamp's check against the rhythm copy in effect is stated in section 3.
- The merged list's parts A to O stand (ten lettered parts); where this table proposes a spelling or a fill not ruled, it is a named choice in section 6 or a choice tied to a ruling, never a silent choice; the master's answers of 2026-12-25 and the human's rulings of 2026-12-25 (the `scope-in-hand` hook point, the docs' order, and the A40 names talk) are carried into the rows and section 4, each recorded in section 6.
- Rhythms are records read and written by `ctx rhythm`'s five commands; the unit's stamp lives in its `rhythm_stamp` field and `ctx rhythm current` reads it; gates and the human's yes are a step's own words and the laws, nothing stored; the lane is one record with delegate, record, and report; nothing in a unit is removed and no act says looked.
- No em dash and no spaced hyphen as punctuation in this file.

---

## 6 OPEN QUESTIONS FOR THE MASTER

Each with the dispatcher's provisional answer and why no ruling settles it. The work goes on with the provisional answer. Questions retired by the human rulings of 2026-12-25 (A40), their numbers left empty and named here: 8 (which acts took `--gate`), 13 (a unit's rhythm changed by `rhythm change` or `correct`), 24 (the kinds `ctx unit remove` took), 25 (how a human-held gate closed on an act carrying `--gate`), 29 (how a word in advance covered shaping and taking a rhythm, and how `--yes=<word>` was validated), and 32 (`ctx unit rhythm change`'s `--before` anchor and step removal). Questions 38 and 39, put to the human with the names, are answered by A40 and kept as ruled notes; new questions are appended from 40.

1. **The spelling of each command and flag.** The command names are ruled by the human at A40 (37 ctx unit commands and 5 ctx rhythm commands, section 1) and the stored words were amended on 2026-12-26 by RULED26; the flags are this table's own named choices (MASTER check 17). Provisional for the flags not ruled: the usage lines and flags in section 1: `--why` required on drops, let-go, and withdraw (`ctx unit scope drop`, `ctx unit note let-go`, `ctx unit wait let-go`, `ctx unit finding withdraw`); `--in` on finding settle and replace; plan add and plan tick take their scope as the optional operand (`ctx unit plan add <unit> [<scope>] --line=...`, `ctx unit plan tick <unit> [<scope>] --line=...`, master answer five), and a mistaken tick is taken back by `ctx unit scope update --part=plan --line=<N> --set=unticked`; `--rhythm="<name> <N> <GATE>"` optional stamp on every ctx unit act that writes into the unit and on `ctx unit lane delegate` (question 41), and no `--gate`, `--yes`, `--piece`, `--hands`, `--also`, `--shapes`, or `--takes` on any act; `--replace` on lane delegate; `--said-by` on note add, finding settle, and finding replace;  `--later` and `--part-of` on scope begin, with `--description` and `--details` on scope begin ruled on 2026-12-28 (the short `--desc` stays on the `task add` alias alone); `--puts-right` on note add; `--read-at` on wait arrived; the part names of the five kinds' updates as 1.5 lists them (each set as the Requires lists say, reference-valued parts checked in the core's own decision); `ctx rhythm write <name> < rhythm.txt` and `ctx rhythm remove <name>` (section 1.4); `begin` takes no `--repos`, repos set by `ctx unit update --part=repos` only and the bootstrap alias carrying the old repos argument at birth (cross-pass decision; question 27); no `--lane` on any act but `ctx unit load`.
2. **The wording of `there are also these`.** The draft leaves it open (STILL OPEN). Provisional: keep the replay's line `there are also these, live notes about <scope>; they stay unless you judge they are carried:`.
3. **A short form of a finding.** Still open; left to the benchmark. Provisional: none in this wave; the load shows findings whole with the optional `details` part kept out and marked there (round four, ruling of 2026-12-28).
4. **What a write into another unit may do beyond a note, a handback, and an update.** The draft lists exactly three. Provisional: only those three; anything more waits for the gates on changes (draft FROM OUTSIDE A SCOPE).
5. **Whether a waiting scope's line says it holds notes, and the pile of notes about no scope.** Answered by the ruling of 2026-12-28: a waiting scope's line prints its objective always, then `; next: <its first unticked plan line>` when one stands unticked, then `; 1 note` or `; N notes` when notes in front are about it; only notes in front whose `about` names the scope count, a note about several scopes counts on each waiting one, old entries never count, and a concluded or dropped scope prints no count. Notes about no scope show in `ABOUT NO SCOPE`.
6. **Where a finding records the scope it was settled in.** The master's choice, not ruled: it records the scope it was settled in when one scope is in hand and takes it named otherwise. Provisional: as the draft; with none in hand it is `settled in no scope, at the unit`; with two or more side by side it refuses and asks `--in=<scope>` (replay question 2 and skip 3).
7. **The report as the lane's field, written whole.** Human ruling (A40): the lane's report is the whole report on standard input in today's section grammar, refused when empty or lacking a section the brief names; its landing is the lane's return, arriving on the parent's wait and shown as new until the parent acts; there is no partial report and no conclude, and a lane has no status, no conclude, and no reopen. Provisional: the act is `ctx unit lane report <unit> <lane> < report.txt`, its answer wording is question 35, a report written again replaces the previous one with a trace without reopening the wait (question 52), and a resend waits by the ordinary `ctx unit wait on` (question 52).
8. (retired by A40: which acts took `--gate`; gates and the human's yes are not stored, and the stamp flag's acts are question 41.)
9. **From outside a unit and into a closed unit.** The draft says anyone updates anything at its address, from outside a unit and into a closed unit only as wrong; the merged-list ruling skipped the writer and left the owner's line and the rule from outside only wrong waiting with the writer. Why no ruling: the core cannot tell who calls without a writer or caller identity. Provisional: no `--from` flag; `note add` works into any active unit naming that unit as the operand; an update into a closed unit accepts only `--wrong`; no other outside write is refused for want of a writer.
10. **The first note riding on `ctx unit begin`.** The draft says no first note by default, one may ride in the same command. The flag is not named. Provisional: `--note="<what>"`, the note landing about no scope, the begin answer saying `noted n1, about no scope`.
11. **Grounding references on the new words.** The draft does not mention `--ref` on a note, a finding, or a scope; today's task and finding carried refs and the replay used `--ref` on note add and finding settle. Why no ruling: whether the grounding refs field survives on every new thing or only where the draft names one. Provisional: optional repeatable `--ref=<address>` on scope begin, note add, finding settle, finding replace, and lane record; each checked by the core's reference check like every other reference.
12. **`--read-at` on `ctx unit close` and `ctx unit wait arrived`.** The replay's `--read-at` was invented. Why no ruling: the draft says a wait says where what came is read, not who supplies it. Provisional: a handback is read at the closed unit's address and a lane's return at its report address, filled in by the command; `wait arrived` takes optional `--read-at=<address>` and fills it to the finding's address when a finding rides, else the wait's own, and the answer always prints `read at <address>` (the finding form prints `the ruling, read at the finding <NAME>`).
13. (retired by A40: a unit's rhythm is no more and rhythm records are written whole by `ctx rhythm write`, not by a generic correcting act.)
14. **The lane's report whole and its section grammar.** Human ruling (A40): the whole report on standard input in today's section grammar, a section opening at column 0 as `NAME ::` (the two colons ending the line or followed by a blank, its text after or indented two spaces below); the report must hold every section the brief names, each not empty; its landing closes the parent's wait as arrived, naming where the report is read, and the parent's load shows it as new until the parent acts. Provisional: the act is `ctx unit lane report <unit> <lane> < report.txt`, its answer is question 35, and a report written again replaces the previous one with a trace without reopening the wait (question 52).
15. **The refusal code for the new refusals.** The contract fixes the stable code names `ERR_INVALID_ARGUMENT`, `ERR_ENTITY_EXISTS`, `ERR_ENTITY_NOT_FOUND`, `ERR_INVALID_TRANSITION` today; the new refusals reuse them as the rows show. Why no ruling: whether a new code is added for a declaration break or a gate state. Provisional: reuse the four codes; a declaration break in `ctx unit check` reports `ERR_INVALID_ARGUMENT` until the contract's check code lands in step three, as the 1.6 check row pins.
16. **The flags of `ctx unit search`.** The master's answer (2026-12-25, taken): today's spelling stays the one spelling, the query first with `--unit`, `ctx search` asking every module's search in one shared syntax, and no second form. Provisional: `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]`, exactly today's spelling and flags with today's meanings (`--all` every unit, `--unit` any one unit closed included, `--type` one entity type, `--mode` exact, `--limit` default 20, `--json` the rows as JSON); `--text` is not a spelling of this table.
17. **Machine output (`--json`) for the new commands and the old aliases.** The master's answer (2026-12-25, taken): `--json` stays wherever today's verb has it: `ctx unit get`, `ctx unit refers` (today's refs-to), `ctx unit search`, the lists of scopes, findings, and entries (task list, finding list, entry list), entry show and closure, task show, finding show, lane report and lane show; the docs nudge reads the kept JSON scopes in hand as data through the kept `ctx unit task list <unit> --status=progress --json` read and parses no printed text; its scope-selection spelling is left open to Q5 of the hooks table. Provisional: those flags and aliases keep `--json` as today; `ctx unit load` accepts `--json` so the list aliases that run it answer JSON; no `--json` on the other new acts (history, events, check, the writes, the five kinds' updates, lane delegate, lane record) and none on `ctx rhythm`'s five commands (today's rhythm verbs carry none); `ctx lane report --json` views the report through `ctx unit get`.
18. **The old path form `<unit>/<kind>/<id>` of `ctx unit get`.** Task build-the-record-as-pieces part 6 says old addresses keep answering; the old form has no `unit#` owner prefix and a kind word (`task`, `entry`). Why no ruling: whether the command accepts both forms or the alias translates it. Provisional: `ctx unit get` accepts the old path form as an alias of the address form, translating `task` to `scope` and keeping `entry`, `finding`, `lane`, and the other kind words, with `--json` accepted under either form; every address that exists today is the real one with no alias (the container word `entry` at `unit#<unit>/entry/<slug>`, `journal` at `unit#<unit>/lane/<lane>/journal/<slug>`; a gate fact's address is gone with the gate container at A40); a rhythm record's address `rhythm#<name>` or `rhythm#<extension>/<name>` is read with its rhythm verbs (`ctx rhythm show`) and is not a `ctx unit get` path; the aliases that read an old path (`entry show`, `entry closure`, `task show`, `finding show`) translate the same way; no other address-taking row takes the old path form (question 36); one renaming rule applies to any name storage refuses.
19. **The kept reads and tools.** Ruling K keeps `ctx unit list`; the draft's READS does not name it, nor `diagnose` nor `migrate --sweep`. Provisional: all three stay with today's surface (section 1.7); `ctx unit migrate --sweep` keeps both of today's usage lines, the per-unit form and `--all`; `diagnose` and `migrate --sweep` keep their concrete examples and the reserved-area awareness (both skip the reserved areas, and their wording changes from documents to records; ruling G).
20. **The core decision check for references (master note one).** The master's lean is provisional, not a ruling of the human's. Provisional: yes, every act in section 3 that writes a reference refuses a reference to nothing in the core's own decision (not at the command line alone), so the private door refuses alike; the check lives in the core's decide step beside `refs_check` and its refusal carries `ERR_ENTITY_NOT_FOUND`.
21. **The report section address last segment and its name grammar.** Ruling L says report sections are labelled parts addressable as an address's last segment (`unit#<unit>/lane/<lane>/report/<SECTION>`); what a section name may hold and the exact reading form is not settled. Provisional: a section name is the brief's NAME (a letter or digit, then letters, digits, underscore, dash, in either case), as today's `ctx lane create` and `ctx lane report` admit; today's `_N` family syntax survives: a name ending in `_N` names a family met by one or more sections named by the stem and digits (`SCENARIO_1` for `SCENARIO_N`; a name ending in `_n` or `-N` is a plain name); a malformed `--report` section name on delegate refuses as pinned in 1.3, and the report answers as labelled parts in `ctx unit get`; reading takes no lane command.
22. **The reason on `ctx unit reopen`.** Answered by the master's check (MCHECK answer five): the reason on a unit's reopen is optional and recorded as `not_said` when absent, at most one of `--changed="<why>"` or `--wrong="<why>"`; today's reopen took none and the draft asked none; one row with no alias beside it (MC4a 7e0def05).
23. **An already ticked line on `ctx unit plan tick`.** The master's answer (2026-12-25, taken): ticking a line already ticked answers rc 0 saying it is ticked already, nothing refused; and a tick made by mistake is taken back by `ctx unit scope update --part=plan --line=<N> --set=unticked`, which takes a line's tick as it takes its text (human ruling A40: each kind has its own update). Provisional wording: the answer line reads `line <N> of <scope> is ticked already; nothing changes`, rc 0 (pinned in 1.1 plan tick); the tick-taking update is pinned in 1.1 scope update; the 1.1 plan tick row and the 1.1 scope update row carry the answer.
24. (retired by A40: nothing in a unit is removed; a note or a wait is let go, a finding is withdrawn, a scope is dropped, each with its why; the foundation's removal record is question 53.)
25. (retired by A40: gates and the human's yes are a step's own words and the laws, nothing stored; no act carries `--gate` or `--yes`.)
26. **`--lane` as an operand of load only.** Human ruling (A40): the lane is one record inside its unit with its journal entries records inside it and nothing else inside; the lane acts are delegate, record, report, and `ctx unit load <unit> --lane=<lane>`; `--lane` leaves every act but load; no record carries a lane field and no nested containers exist. Provisional: the lane is a full operand on `ctx unit lane record` and `ctx unit lane report`; load refuses a missed lane with `refused: load: lane <lane> names nothing in unit <unit>` (`ERR_ENTITY_NOT_FOUND`); no other act takes `--lane`.
27. **How a unit's `repos` field is set.** Ruling K and A40: a unit's repos and reference units (`ref_units`) are fields set by `ctx unit update` on their parts; repos is set by `--part=repos` only, and the bootstrap alias carries the old repos argument at birth as a compatibility fill; the new `begin` takes no `--repos`; `ctx unit refs` is the quiet alias for `--part=ref_units`, zero units clearing with `--set=none` (question 36). MASTER check 15 removed the `refs` part from `unit update`; a unit's grounding references are built-in `ref` lines and `ref_units` stays.
28. **Whether `ctx unit plan tick` turns a waiting scope in hand.** Ruling D at A35 lists a plan edit among the acts that turn a waiting scope in hand, and the draft's plan edits are plan add and plan tick; the replay turns a scope by a plan line only in a skip and the table's ruling line names plan edits generally. Provisional: yes, both plan add and plan tick turn the waiting scope they name in hand, the answer carrying the in-hand line pinned in plan add (`old-invoices is in hand now (ctx turned to it: work landed in it)`) (section 4, ruling D).
29. (retired by A40: the word in advance and the human's yes are not stored; no act carries `--yes` or a word.)
30. **`--said-by` on a finding settled or replaced.** The draft's THE NAMES paragraph names said by on a wait and on who said a note, not on a finding, while the replay passes `--said-by=human` on finding settle (scenario 1 step 8, scenario 2 step 6, scenario 4 step 5) and on finding replace (scenario 2 step 20), and shows `said by:` only at the load (scenario 1 step 13), not in the settle or replace answer. Why no ruling: the draft is silent on a finding's said by. Provisional: accepted on finding settle and finding replace as optional `--said-by=human|<name>`; stored on the finding, printed at the load and in `ctx unit get`, not in the settle or replace answer (this table's named choice); `said_by` is never an update part.
31. **Rhythm copies, their keying, and shadowing.** Human ruling (A40): every rhythm of the workspace's and of an extension is a record of the rhythm module's one container, one record for each copy so today's shadowing stays, the workspace's copy above an extension's copy above the builtin, the builtin compiled and no record; a rhythm named in a stamp or a command always resolves to the copy in effect. Master's reading (provisional): copy keying is the build's choice; remove keeps the record marked out of use. Provisional: the workspace copy is keyed `<name>` (address `rhythm#<name>`) and an extension's copy `<extension>/<name>` (address `rhythm#<extension>/<name>`), the extension name as the manifest declares; extension copies are ordered by extension name byte order, first wins; the copy in effect is the highest copy whose `status` is `in_use`; `ctx rhythm write` sets `in_use` on the same record of an out-of-use workspace copy; `ctx rhythm remove` sets `out_of_use` and writes no removal record; the rhythm module's data key admits one or more segments (table 3 section 5); questions 40 and 42.
32. (retired by A40: `ctx unit rhythm change` is not built; rhythms are written whole by `ctx rhythm write`.)
33. **The wording when an alias records a fact the old verb never took as not said.** Master answer three says plain aliases work with what the old verb took; an old flag an alias cannot carry refuses by name; a fact the new act requires and the old never took (changed or wrong, a why, a reason, a criterion shown met) is recorded as not said, never invented, while the new verbs go on requiring it; close has no alias beside it and requires its outcome whoever calls it (MCHECK answer five). Why no ruling: the master named the rule, not the printed words. Provisional: the record's `_change` is `not_said` and its why empty; the answer's reason slot reads `not said` (`updated <address>, part <part>: not said`; `withdrew <NAME>: not said`; `reopened unit <unit>: not said`; `dropped scope <scope>: not said`; `criteria shown met: not said`), `unit reopen`'s reason is optional and recorded as not_said when absent (MCHECK answer five), and `ctx unit history` prints `not said` in the change slot for the whole piece's first update only where the trace has it (this table's named choice).
34. **The load's old-entry footer wording and page budget.** Ruling M says an old entry shows as one line apart with a footer naming how many and the read of one whole; master answer one keeps the load's pages as today, a page ending only where its budget ends. Why no ruling: the exact footer words and the budget numbers are not named. Provisional: the footer line is `read one of the <N> old entries whole: ctx unit get <address>` (pinned in 1.6 load with `read one of the 2 old entries whole: ctx unit get unit#garden-sensors/entry/2026-10-02-boot-a1`), the read of one whole being `ctx unit get` of the first old entry; the budget is today's, about 500 lines or 40,960 bytes, a page ending only before the block that would pass it, a single over-budget block whole on its own page (today's `ctx unit load` help).
35. **The lane report act's answer, the lane record, and the old lane flags.** Human ruling (A40): `ctx unit lane report <unit> <lane>` takes the whole report on standard input, refused when empty or lacking a section the brief names; its landing closes the parent's wait as arrived naming where the report is read, shown new until the parent acts; `ctx unit lane record <unit> <lane> --what=... [--slug=...] [--thread=...] [--ref=...]...` writes one journal entry inside the lane's journal container; a lane has no status, no conclude, and no reopen. Provisional: the report's answer wording as pinned in 1.3; a report written again replaces the previous one with a trace after the first landing without reopening the wait; the lane record slug is minted by today's lane record rule when omitted; `ctx lane create`, `ctx lane record`, `ctx lane report`, and `ctx lane show` stay quiet aliases as 2.2 maps them (show defaults to report, recipe maps to brief); questions 7, 14, 52.
36. **The old flags on the list, load, refers, and write aliases.** Master answer three keeps a plain alias working with what the old verb took, while an old flag an alias cannot carry refuses by name; the master named the alias rule, not every old flag's new home. Why no ruling: these flags are the table's mappings. Provisional: `ctx unit entry list --anchor` and `--group` filter old entries by their carried `period` and `group` fields and `--json` answers them as JSON; `ctx unit task list --status=todo|progress|done|all` maps to waiting, in hand, concluded, and every scope (dropped included), `--json` answering the scopes as JSON and being the kept read the docs nudge calls for the scopes in hand (`ctx unit task list <unit> --status=progress --json`), parsing no printed text; `ctx unit finding list --active-only` reads the load's `FINDINGS` block and `--json` answers it as JSON; `ctx unit load refs <refs...> [<page>]` stays today's read-only form with pages and no load hooks; `ctx unit refs` zero units clears with `ctx unit update --part=ref_units --set=none`; `ctx unit task drop` without `--reason` records the why as not said and the new act allows an in-hand scope where today's drop refused one; `ctx unit task reopen` maps in progress to `scope park` and done to `scope reopen` (which lands the scope waiting, MCHECK answer sixteen), a waiting task refusing as scope reopen refuses waiting; `ctx unit task add` and `task update` with two parts land in one write; `ctx unit finding update` with old summary and refs mapping to the new parts likewise lands in one write (question 51); `ctx unit refs-to` and `ctx unit refers` take `unit#<unit>` for a unit target, `--all` every unit closed included, `--json` the rows as JSON, and a target nothing refers to refuses `ERR_ENTITY_NOT_FOUND` as today's refs-to never returned an empty success; `ctx unit close` has no alias and requires its outcome whoever calls it (MCHECK answer five).
37. **`ctx rhythm`'s five commands as the rhythms' home.** Human ruling (A40): `ctx rhythm` is the rhythms' home and no quiet alias; its commands are `list`, `show`, and `current` as today over records, and new `write` and `remove`; no `ctx unit rhythm` acts exist; a unit's own rhythm is no more, the unit keeps the one `rhythm_stamp` field. Provisional: `ctx rhythm list` lists effective copies in shadow order with origin words and today's select line; `ctx rhythm show <name>` prints the copy in effect from its fields in today's layout with the generated stamp hint line (question 44), refusing a name no copy carries; `ctx rhythm current <unit>` prints the in-force line from the unit's `rhythm_stamp` (pinned in 1.4), today's completed line at the last gate, today's stale line when the stamp matches no step or names no copy in effect (MCHECK answer eight), and the none line with no stamp; `write` and `remove` as 1.4 pins them (questions 40, 42, 43, 44).
38. **The unit's status words.** Answered by the human ruling of 2026-12-25 (A40): one pair of words, `active` and `closed`, stored and shown alike, with no separate load or refusal wording (`status: active` in the load, `unit <unit> is closed` in refusals); the unit's ending act is `close`. The master's proposal of `active` and `ended` is withdrawn. Kept as a ruled note, no longer open.
39. **The container words.** Answered by the human ruling of 2026-12-25 (A40): the stored words are `entry` for a unit's old entries (`unit#<unit>/entry/<slug>`) and `journal` for a lane's journal (`unit#<unit>/lane/<lane>/journal/<slug>`), new entries and migrated ones alike, both today's real addresses with no alias; the word `gate` is gone with the gate container and the word in advance; the load labels old entries. Kept as a ruled note, no longer open.
40. **`ctx rhythm write` and `ctx rhythm remove`'s named choices.** Human ruling (A40): `write` takes the workspace's own copy whole on standard input in the text show prints, made or replaced, refused when the text is no rhythm; `remove` takes the workspace's copy out of use so that a shipped copy under it shows again, a later write bringing it back, no name burnt. Why no ruling: the operand match, layout, and answer words. Provisional: `ctx rhythm write <name> < rhythm.txt`, the operand matching the `@rhythm <name>` header and the name pattern; the layout of 1.4 show with the generated stamp hint line accepted and ignored, trailing blank lines tolerated; no flags beyond the name, no `--yes`, no `--json`; answers `wrote rhythm <name> (workspace), version <V>: <M> steps` with the next line pinned in 1.4, and on a write onto an out-of-use workspace copy adds the line `it is back in use` (the same record, no new name); `ctx rhythm remove <name>` takes no `--why` and no `--yes` (the trace's why empty, not_said), answers as pinned, and rc 0 `rhythm <name> is out of use already; nothing changes` on an already out-of-use copy.
41. **The unit's `rhythm_stamp` field and which acts carry the stamp flag.** A40: a unit keeps today's stamp, a rhythm's name, a step's number, and its gate, carried by today's flag on any act that writes into the unit and on a lane's delegate, checked as today, the answer printing the next gate, stored as one field on the unit's record that `ctx rhythm current` reads, the unit's history keeping earlier stamps; the field's name and shape are the build's choice (master's reading, provisional). Provisional: the field is `rhythm_stamp`, optional, a block of `name`, `step`, `gate` (omitted when the unit carries no stamp; table 1 view an object); `--rhythm="<name> <N> <GATE>"` stands optionally on every ctx unit act that writes into the unit (HOW A ROW READS, the stamp flag) and on `ctx unit lane delegate`; `ctx unit lane record` and `ctx unit lane report` carry none; the answer prints `next gate: <N+1> <GATE>: <outcome>` or `next gate: none; <name> ends at <N> <GATE>`; the stamp check and refusal shapes are in section 3; the load prints the one line labeled `rhythm:` (question 43).
42. **The rhythm container's fields, keying, and standing.** A40: one container `rhythm` kept by the rhythm module beside the units and tied to no unit, real fields, one record for each copy, workspace over extension over builtin, builtin compiled; remove keeps the record marked out of use (master's reading, provisional). Provisional: fields `name`, `use_when`, `activation`, `steps` (each gate and outcome, no holder), `lines` (standing lines), `status` (`in_use|out_of_use`, born `in_use`; `origin` and `extension` derived from the key, RULED26 ruling three), mechanical fields; declaration `remove: "never"` and moves write (none or out_of_use to in_use) and remove (in_use to out_of_use); keys `<name>` and `<extension>/<name>`, extension name as the manifest declares, extension order byte order; the declaration is table 1's rhythm section and the key line is table 3's.
43. **The load's one rhythm line label.** A40: the rhythm part of the load becomes the one line `ctx rhythm current` prints, and no `RHYTHM` block stands. Provisional: the load prints `rhythm: <the line ctx rhythm current prints>` in the same place, with the none line `rhythm: rhythm none in force in <unit>: the design loop runs until the human confirms a rhythm (ctx rhythm list)` when the unit carries no stamp (pinned in 1.6).
44. **`ctx rhythm show`'s generated stamp hint line.** A40: show prints a rhythm from its fields in today's layout. Provisional: the line at column 0 is `stamp: pass --rhythm="<name> <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)`, generated from the fields and not stored; `ctx rhythm write` accepts and ignores it so show's text round-trips.
45. **The migration of rhythm files and unit last stamps.** A40: the migration turns the rhythm files a drawer holds into records; an old unit's last stamp is carried over. Provisional: each workspace `.contexture/rhythms/<name>.md` becomes a record keyed `<name>` (origin workspace by its key), each installed extension rhythm file keyed `<extension>/<name>` (extension by its key), the builtin not migrated; a file holding no `@rhythm` line counts as no rhythm, is left in place, is named by the dry run, and is never removed by the cleanup (MCHECK STOP TWO answer four), a malformed file fails naming the file, the real old rhythm files are removed after conversion with the backup holding them; each unit's latest entry carrying a `RHYTHM` mark lands in its `rhythm_stamp` field parsed into name, step, gate, a unit with none carries none, a parse failure is counted and left off, and old entries keep their carried rhythm field.
46. **The installer's rhythm records.** A40: an extension's rhythms are written as records by its install and update and removed by its uninstall, by the installer, untraced in this wave like the declarations it writes. Provisional: the records are keyed `<extension>/<name>` with extension derived from the key and `status` `in_use`, written on install and update (a changed rhythm replacing its record) and removed on uninstall whatever the keep/delete data answer for module data; an extension no longer shipping a rhythm on update removes its record; a shipped rhythm file that is no rhythm refuses the install or update naming the file.
47. **The unit update and scope update parts and aliases.** Provisional: unit update parts `objective`, `title`, `outcome`, `part_of`, `repos`, `ref_units` (`refs` removed by MASTER check 15; `status` and the stamp field are no parts); scope update parts `objective`, `criteria`, `description`, `details`, plan line text and plan tick, `outcome`, `dropped_why`, `part_of`, `refs`, `title`; today's `ctx unit objective`, `ctx unit refs`, and `ctx unit task update` answer as quiet aliases with changed or wrong recorded as not said (question 33).
48. **Scope update on a waiting scope and the tick-taking update.** Provisional: one scope update on a waiting scope does not turn it in hand; the update that takes a plan line's tick back (`--part=plan --line=<N> --set=unticked`) follows the plan edit's turning rule and turns the waiting scope in hand, the named choice read from ruling D's list (question 28).
49. **`ctx unit note update`'s parts.** Provisional: `about` only (`--set=<scope>[,<scope>...]|none`); a note's text never changes (a wrong text is put right by `note add --puts-right`); references stay grounding lines set at note add and are not an update part; the answer says whether the note stays in front and when it leaves when its about changes.
50. **`ctx unit wait update` and a closed wait.** Provisional: parts `on`, `for`, `about`, `what`, `read_at`, `finding`, `why`; `status` is not a part (arrived and let-go own it) and `child` is never a part; a closed wait stays closed and its fields remain correctable with a trace (RULED26 ruling three renamed `state` to `status`).
51. **`ctx unit finding update`'s old and new flags.** A40: finding update is today's name and tomorrow's, so the old call and the new are told apart by their flags (master's reading, provisional). Provisional: an invocation carrying only today's flags (`--summary` and/or `--ref`) and none of the new flags (`--part`, `--changed`, `--wrong`, `--replace`, `--with`, `--add`, `--set`) runs the old alias mapping `--summary` to `--part=statement --set` and each `--ref` to `--part=refs --set` with changed or wrong recorded as not said; `--rhythm` is not a new flag and passes through the old alias, stamping the unit without switching old or new, and on any act that writes into the unit it stamps as the stamp flag paragraph says (cross-pass decision); an invocation carrying any new flag runs the new verb and requires `--changed` or `--wrong`; old and new flags together map `--summary`/`--ref` to their parts and land in one write, each act one part with changed or wrong recorded as not said.
52. **The lane record, the lane report's landing, and a resend.** Provisional: the lane record fields are `brief`, `report`, and the scope handed from (`handed_from`), with its journal entries in the journal container; the report is stored as labelled parts at `report` and `/report/<SECTION>`; a report's landing closes the parent's wait on the lane as arrived, naming `read at unit#<unit>/lane/<lane>/report`, and the parent's load shows it as new until the parent acts there; a report written again replaces the previous one with a trace, checks the same sections, and after the first landing records the replacement without reopening the wait; a lane sent out again gets a new wait by the ordinary `ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none --child=<lane>`, `--child` setting the wait's `child` to the lane's address `unit#<unit>/lane/<lane>` (ruled 2026-12-26, RULED26 ruling four; question 52); delegate `--rhythm` stamps the unit's `rhythm_stamp` and records the rhythm line in the lane brief as today's `ctx lane create --rhythm` parameter (named choice); a journal entry's `--thread` is accepted; a new journal entry carries no `group` (kept only on a migrated old entry, MASTER check 15); the lane record slug minting follows today's lane record rule; the lane event names in 1.6 are provisional; no hook fires on a lane report landing; an old lane address ending in `recipe` answers with the lane's brief (MASTER check 17).
53. **Nothing in a unit is removed and the foundation's removal record.** A40: every unit module container declares `remove: "never"`; a note or a wait is let go, a finding is withdrawn, a scope is dropped, each with its why; the removal record and its trace stay in the foundation for the modules that remove. RULED26 ruling two adds the third word `remove: "free"` (a removal is allowed and the removed name is free again, born after its last version with the removal record given way in the same write and older traces kept; the docs' 24 containers declare it, `pitfalls` retired). Provisional: the store's records and the docs' entries keep the foundation's removal record (`removed`, `why`, `at`) and its trace; a removal item on a never container is refused by the declaration check; a let-go, withdrawn, or dropped thing answers at its address with its status and why, not a removal.
54. **The wording of `ctx unit stamp`'s gone line.** Ruling F keeps stamp gone rc 0 with one line; A40 moves the stamp to the `--rhythm` flag and the unit's `rhythm_stamp` field read by `ctx rhythm current`. Provisional: `ctx unit stamp <slug>` prints `ctx unit stamp is gone: the stamp is the --rhythm flag on an act that writes into the unit, and ctx rhythm current <unit> names where it stands; carry on (ctx rhythm current <unit>)` (rc 0, pinned in 2.1).
55. **Whether a lane report landing or a unit close fires a hook.** Provisional: the close point keeps today's name `close` and fires after `ctx unit close <unit> --outcome=...` lands (hooks table); a lane's report landing fires no hook point (no ruling names one); the `--rhythm` stamp flag fires no hook point.

---

## 7 KEPT ITEMS, DRIFTS, LIMITS

- **Kept items**: `ctx unit list`, `ctx unit diagnose`, and `ctx unit migrate --sweep` keep today's surfaces; `ctx lane` stays quiet aliases; `ctx rhythm` is the rhythms' home and no quiet alias; other modules' verbs are unchanged except the docs rows of 2.3 brought to the human ruling of 2026-12-25 and the cross-table rules (the docs keep no order of their own; placing flags and the address by place leave the docs verbs; every docs removal takes a required `--reason=<text>`; `ctx docs ids` keys only keyless contract rules and responsibilities, removing the generated-id record and creating the id-keyed record in one write list, while other keyless or legacy entries keep their generated record ids; the docs nudge reads the kept JSON scopes in hand); the help mechanism's usage lines are declared as `ctx <module> help --usage` prints them; the four stable codes are reused.
- **One joined form lands**: `ctx unit wait arrived ... + finding settle ...`, whose two acts land as one write; every other act is its own command.
- **The replay's invented flags** (`--plan` on begin, `--line` numbers on plan add and tick, `--later`, `--scope` on plan, park, and gate acts, `--in` on settle, `--from`, `--evidence`, `--sections`, the `NAME: text` report, the load sections, every answer's wording) were invented to play and no design (report SIMULATOR); this table adopts the ones that fit the rulings (`--plan`, `--line`, `--later`, `--in`, the load sections and the answer wording) and drops `--from`, `--sections`, the `--scope` flags (plan edits take the optional scope operand), `--for=workspace`, `--read-at` on unit close, rhythm promote, the gate and word flags (`--gate`, `--yes`, `--piece`, `--hands`, `--also`, `--shapes`, `--takes`, `--evidence`), and the `NAME: text` report (the report is its own act on standard input) by the rulings in section 4. The draft's rhythm acts, gate facts, and word in advance are not built in this wave, standing in finding RHYTHMS_AS_SETTLED as input for a later redesign; correct, looked, and remove as acts on any address are not built (A40).
- **Cross-pass decisions carried in this table**: the stored form is the record grammar of the door table with the JSON-like shapes a view; the trace scope is the full record name; the caller is one line field `kind:id` omitted when unsaid; the removal record's fields are `removed`, `why`, and `at`, the foundation's for the modules that remove (no unit container or rhythm writes one); the declaration field order is `module`, `parent`, `name`; the fingerprint is bare 64 lowercase hex; the third rule of a declaration is the line `remove` (`never`, `free`, or absent retired) with no `kinds` list (RULED26 ruling two); a note's status at birth is `in_front`; references are stored as built-in `ref` lines with `ctx unit update` part `ref_units` only for a unit's reference units; `repos` is set by `ctx unit update` part `repos` only with the bootstrap alias carrying the old repos argument at birth; a child's finding is a proposal in its report that the parent settles in the unit; the unit's stamp is its `rhythm_stamp` field (name, step, gate) set by `--rhythm` on any act that writes into the unit and on lane delegate; the rhythm module's one container `rhythm` is keyed `<name>` for a workspace copy and `<extension>/<name>` for an extension copy; the unit's close hook point keeps today's name `close`.
- **Limits**: this table designs the commands and their printed text; the containers' fields and moves, the private door's wire and a record's stored form, the hook points, and the docs extension's containers are the other four tables. Whether a fill is wrong is held to the agent's five conditions; the benchmark judges the rest. The command names and stored words are ruled by the human (A40), stored for good, no longer proposals for STOP ONE.