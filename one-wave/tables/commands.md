# Table two of step two: the commands

Written from the draft of the verbs (store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23, version 23), the master detail (store#detail/unified-ecosystem--build-the-record-as-pieces--20, version 20), the named findings, the replay report of lane replay-the-scenarios-on-the-draft-of-a35, the help mechanism at main 8dc45b2c (base/crates/engine/src/help.rs and the unit builtin help files), and today's `ctx help --all` and module help tables.

Where a ruling differs from a replay transcript, the ruling stands; the replay's answers are pinned examples otherwise, with the changes listed in section 4. Every name below is a proposal for the human's look at STOP ONE, since the names are stored for good.

## INDEX

- 1 THE NEW COMMANDS
  - 1.1 The unit and a scope: begin, end, reopen; scope begin, turn-to, park, conclude, drop, reopen; plan add, plan tick
  - 1.2 Notes, waits, findings: note add, note let-go; wait on, wait arrived, wait let-go; finding settle, finding replace, finding withdraw
  - 1.3 The lane: lane delegate, lane report
  - 1.4 Rhythm, gates, the human's word: rhythm define, rhythm change, rhythm remove, rhythm take; gate close, gate skip; word give, word take-back
  - 1.5 Anything that states what is true now: correct, looked, remove
  - 1.6 Reads: load, get, history, refers, events, search, check
  - 1.7 Kept reads and tools beside the new commands: list, diagnose, migrate
- 2 TODAY VERBS
  - 2.1 `ctx unit`: top-level verbs and the unit entry, finding, and task sub-verbs
  - 2.2 `ctx lane` and `ctx rhythm`: quiet aliases
  - 2.3 Other modules and base commands: unchanged
- 3 REFERENCE-WRITING ACTS
- 4 WHAT THE RULINGS CHANGED FROM THE REPLAY
- 5 SELF-CHECK AGAINST THE DRAFT TESTS AND RULINGS
- 6 OPEN QUESTIONS FOR THE MASTER
- 7 KEPT ITEMS, DRIFTS, LIMITS

## HOW A ROW READS

Each row is one command. Its fields:

- **Usage**: the exact line `ctx <module> help --usage` prints after its two-space indent under `usage:`. The line is declared in the command's help file or builtin header block as `usage: <line>`. Each new verb also declares its verb-level line beside its subcommands' lines, in the form the existing `task` and `finding` files carry, so `ctx unit help --usage` prints: `ctx unit lane <subcommand> <unit> [args...]`, `ctx unit scope <subcommand> <unit> [args...]`, `ctx unit plan <subcommand> <unit> [args...]`, `ctx unit note <subcommand> <unit> [args...]`, `ctx unit wait <subcommand> <unit> [args...]`, `ctx unit rhythm <subcommand> <unit> <name> [args...]`, `ctx unit gate <subcommand> <unit> <GATE> [args...]`, `ctx unit word <subcommand> <unit> [args...]`. The existing `ctx unit finding <subcommand> <unit> [args...]` line stands, and the new subcommands `settle`, `replace`, and `withdraw` declare their subcommand lines (the rows' Usage lines) under it; the existing `entry` and `task` families keep today's verb-level lines; the new `ctx unit lane report` declares its line under `ctx unit lane`, and the scope and plan acts declare theirs under their verb-level lines.
- **Example**: one invocation that pins the row.
- **Requires**: the operands, flags, and state the command needs.
- **Fills in**: what the command fills from where the agent is, where the answer says `(filled in: ...)`. Fills follow replay question 2 unless a row says otherwise: the innermost scope in hand when there is exactly one scope chain in hand; with two or more scopes in hand side by side the command refuses and asks for the scope; with none in hand, the unit where the command has a unit meaning (scope begin's part_of, finding settle's scope, lane delegate's part_of, the unit being the outermost scope), and a refusal where a scope is required (conclude, park, plan, gate on a scope).
- **Refuses**: each condition with its one-line refusal shape and the stable code where the contract fixes one. Stable codes used: `ERR_INVALID_ARGUMENT` (missing, empty, malformed or conflicting flag or value), `ERR_ENTITY_EXISTS` (a name already taken), `ERR_ENTITY_NOT_FOUND` (an address, name, or scope that names nothing), `ERR_INVALID_TRANSITION` (a move from a state that does not allow it, a write into a closed unit, a gate not allowed to close). Exit code 1 for these semantic refusals; 2 for a storage or driver failure. The human line is `refused: <what failed>; <the next command or flag>`; the code rides the refusal's stable code field and is named in this table.
- **Answers**: the lines with placeholders, and the example's answer pinned below them. Refusals are pinned inside the Refuses field.
- **Takes the place of**: the today verb it replaces, or `none` when today has no verb for the moment. (Today's verb aliases are in section 2.)
- **Ruling or named choice**: the ruling behind each statement; where none exists, the row names the choice as a question in section 6.

Common conventions:

- Plain `ctx` names the unit on every command (`<unit>` is a unit's slug; `plain ctx` never implies a unit). A harness implies the unit when it drives the command.
- Inside a lane, the child names its lane as the piece it works in on every act, in the operand's place or as a flag the brief's printed commands always carry: it runs the same words with `--lane=<lane>` on the scope, plan, note, wait, finding, correcting, and load commands; their usage lines carry `[--lane=<lane>]`. No record carries a lane field: what a child writes inside its lane is a record inside the lane, the containers `scope`, `note`, `wait`, and `finding` declared a second time with the lane as their parent (`<unit>/lane/<lane>/<container>/<id>`), and its old entries are the lane's `journal` records (`<unit>/lane/<lane>/journal/<slug>`); `--lane` is an operand naming the lane the act runs inside, not a reference field (section 3 states its check and refusal; master answer two).
- A command path with `+` joins two or more acts into one write that lands whole or not at all, as in the replay: `ctx unit plan tick signup-city --line=3 + scope conclude signup-city --outcome='The handler copies city into the contact; the welcome mail is tested with a city and with none; commit 4f2a9c1'`. A refusal names the whole and lands nothing (`refused, nothing landed: ...`; ERR_INVALID_TRANSITION or ERR_INVALID_ARGUMENT of the failing act).
- A reference in any flag is a full address `<owner>#<path>`: `unit#<unit>/scope/<slug>`, `unit#<unit>/finding/<NAME>`, `unit#<unit>/note/<id>`, `unit#<unit>/wait/<id>`, `unit#<unit>/gate/<id>` (the container word `gate`: a gate closed or skipped, or a word in advance, kind `word`), `unit#<unit>/rhythm/<name>`, `unit#<unit>/entry/<slug>` (the container word `entry`: an old entry, today's real address with no alias), `unit#<unit>/lane/<lane>[/<recipe|report>]`, `unit#<unit>/lane/<lane>/journal/<slug>` (the container word `journal`: a lane's old entries, today's real address with no alias), `file#<path>[#<symbol>]`, `store#<container>/<id>`, `docs#<repo>/<slug>/<id>`, as today's REF rules require; the containers table (one-wave/tables/unit-containers.md) names each container's address form. References are stored as built-in `ref` lines on the record, never a declared field. A unit-local short name is accepted only where a row names it: scope names on `--about`, `--in`, `--piece` (which also takes `unit`), and on `--set` for the about and part_of parts (or `none`); note ids on `--digests`; finding names on `--replaces`; gate names on `--hands`; rhythm names on `rhythm take`, `rhythm define`, `rhythm change`, `rhythm remove`, and `--takes`; the word name on `word take-back` and `--yes=<word>`; and the lane name on `--lane` (an operand, section 3). `--puts-right`, `--ref`, and every other reference flag take a full address.
- No flag carries a `--from`; no record keeps a writer (the merged-list ruling at A35, part B skipped). A record written from outside is seen as the draft FROM OUTSIDE A SCOPE says: an arrival on a wait shows as new at the owner's load until the owner acts; a note into a scope from another unit shows as a note about that scope with nothing marking it new; a correction from outside is seen through the corrected-since line on what refers to the corrected thing.
- No command writes a note only to carry a gate; the closing act carries `--gate=<NAME>` or the `gate close` act says it (finding UNIT_VERBS_AS_SETTLED and entry 2026-12-23-ruling-the-last-two-defaults-and-the-fast-way-through-the-rest-of-the-walk).
- Every answer names the natural next acts (draft PRINCIPLES); every example below keeps its `next:` lines.
- A machine form (`--json`) stays wherever today's verb has it: `ctx unit get`, `ctx unit refers` (today's refs-to), `ctx unit search`, the lists of scopes, findings, and entries, `ctx lane report`, and `ctx lane show`; `ctx unit load` accepts `--json` so the list aliases that run it answer JSON, and the docs nudge reads the kept JSON scopes in hand and parses no printed text (master answer smaller; named choice, question 17); the new commands carry no `--json`.

---

## 1 THE NEW COMMANDS

### 1.1 The unit and a scope

#### ctx unit begin

- **Usage**: `ctx unit begin <unit> --objective="..." [--note="..."] [--part-of=<unit#<unit>/scope/<scope>>]`
- **Example**:
  `ctx unit begin signup-city --objective='The welcome mail greets a reader with the city typed on the signup form'`
- **Requires**: `--objective` non-empty; `<unit>` a free slug storage accepts; `--part-of` (optional) a scope address of another unit that exists. `begin` takes no `--repos`: repos is set by `ctx unit correct` on part `repos` only, and the bootstrap alias carries the old repos argument at birth (cross-pass decision; question 27).
- **Fills in**: none.
- **Refuses**:
  - missing or empty `--objective`: `refused: begin: objective is required; say what the unit is for (--objective="...")` (`ERR_INVALID_ARGUMENT`).
  - `<unit>` already exists: `refused: begin: unit <unit> already exists; pick another name` (`ERR_ENTITY_EXISTS`).
  - `--part-of` names nothing: `refused: begin: <address> names nothing; check the scope or drop the flag (--part-of)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
- **Answers**:
  ```
  begun unit <unit>: <objective>
  next: begin a scope (ctx unit scope begin <unit> <name> --objective=...); rhythms that could be taken: <names|none defined>
  ```
  pinned:
  ```
  begun unit signup-city: The welcome mail greets a reader with the city typed on the signup form
  next: begin a scope (ctx unit scope begin signup-city <name> --objective=...); rhythms that could be taken: none defined
  ```
  With `--part-of` (the handback side is written in the same write):
  ```
  begun unit <unit>: <objective>
    part of <scope address>; a wait now stands in <master unit>: <wait> on unit <unit>, about <scope>
  next: begin a scope (ctx unit scope begin <unit> <name> --objective=...); rhythms that could be taken: <names|none defined>
  ```
  pinned (replay scenario 3 step 4, no `--from` written):
  `ctx unit begin orders-csv --objective='A command that writes the month s orders as a CSV for the bookkeeper' --part-of=unit#corner-shop/scope/orders-export`
  ```
  begun unit orders-csv: A command that writes the month s orders as a CSV for the bookkeeper
    part of unit#corner-shop/scope/orders-export; a wait now stands in corner-shop: w1 on unit orders-csv, about orders-export
  next: begin a scope (ctx unit scope begin orders-csv <name> --objective=...); rhythms that could be taken: build
  ```
  With `--note` the first note rides in the same write, the answer saying what was filled: `noted n1, about no scope` (draft UNIT begin: no first note by default, one may ride in the same command; nothing assumed about a note's scope).
- **Takes the place of**: `ctx unit bootstrap`.
- **Ruling or named choice**: draft UNIT begin; A35 names; ruling N (unit begin, no first note by default); replay scenario 1 step 1 and scenario 3 step 4; `--note` on begin is this table's spelling (question 1); `begin` takes no `--repos`, repos is set by `correct` on part `repos` only, and the bootstrap alias carries the old repos argument at birth (cross-pass decision; question 27). `--part-of` writes both sides and the wait in the master unit, one write.

#### ctx unit end

- **Usage**: `ctx unit end <unit> --outcome="..." [--gate=<NAME>] [--yes=now|<word>]`
- **Example**:
  `ctx unit end orders-csv --outcome='export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a' --gate=HANDBACK`
- **Requires**: `--outcome` non-empty; the unit is active; `--gate` (optional) an open gate of a rhythm the unit took, held by the agent or already handed by the human's word or with the human's yes at the moment (`--yes=now` or a word in advance).
- **Fills in**: where a handed-out unit's handback is read is the closed unit's own address, so no `--read-at` is needed (named choice against the replay's invented `--read-at`).
- **Refuses**:
  - missing outcome: `refused: end: unit <unit> has no outcome; say what the unit ended with (--outcome="...")` (`ERR_INVALID_ARGUMENT`).
  - unit names nothing: `refused: end: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - unit already closed: `refused: end: unit <unit> is already closed; a later turn on it starts with ctx unit reopen <unit>` (`ERR_INVALID_TRANSITION`).
  - open scopes: `refused: unit <unit> has open scopes <slugs>; conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first` (`ERR_INVALID_TRANSITION`), pinned from replay scenario 1 step 10: `refused: unit signup-city has open scopes unsubscribe-name; conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first`.
  - an open wait about no scope (an open wait about a scope is already refused by that scope's conclude; the unit end refuses a wait about no scope): `refused: unit <unit> has open waits <ids> about no scope; close each (ctx unit wait arrived, ctx unit wait let-go) first` (`ERR_INVALID_TRANSITION`).
  - `--gate` names no open gate: `refused: end: gate <NAME> is not an open gate of unit <unit>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_TRANSITION`).
  - `--gate` names a gate that is the human's without the person's word or yes: `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: end: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover the gate: `refused: end: the word <word> does not cover gate <NAME>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  ended unit <unit>: <outcome>
    findings that stand: <NAMES|none>
    gate <NAME> of the unit closed on this act (<holder>)      (where --gate)
    handed back: the outcome arrived on <wait> in unit <master>, about <scope>, and closed it
    <master> shows it as new at its next load                   (where the unit is part of a scope elsewhere)
  next: nothing; a later turn on this unit starts with ctx unit reopen <unit>
  ```
  pinned (replay scenario 3 step 20, `--read-at` dropped as filled in):
  ```
  ended unit orders-csv: export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a
    findings that stand: AMOUNTS_IN_EUROS
    gate HANDBACK of the unit closed on this act (the agent's)
    handed back: the outcome arrived on w1 in unit corner-shop, about orders-export, and closed it
    corner-shop shows it as new at its next load
  next: nothing; a later turn on this unit starts with ctx unit reopen orders-csv
  ```
  pinned simple (replay scenario 1 step 12):
  ```
  ended unit signup-city: The welcome mail greets readers with their city; city stays optional
    findings that stand: CITY_OPTIONAL
  next: nothing; a later turn on this unit starts with ctx unit reopen signup-city
  ```
- **Takes the place of**: `ctx unit close` (and the closing entry today).
- **Ruling or named choice**: draft UNIT end; ruling F (`close` answers as a unit's end, refusing without an outcome); ruling L (`--gate` on an act that closes a gate); `--read-at` filled in as the unit's own address (question 12); `--yes` on the act carrying `--gate` (question 25).

#### ctx unit reopen

- **Usage**: `ctx unit reopen <unit> (--changed="<why>" | --wrong="<why>")`
- **Example**: `ctx unit reopen garden-sensors --changed='the human: spring, the solar panel now'`
- **Requires**: the unit is closed; exactly one of `--changed` or `--wrong` with the why (the question is whether it was right when it was written).
- **Fills in**: none.
- **Refuses**:
  - neither or both reasons: `refused: reopen: say whether it changed or was wrong, with why (--changed="..." or --wrong="...")` (`ERR_INVALID_ARGUMENT`).
  - unit names nothing: `refused: reopen: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - unit not closed: `refused: reopen: unit <unit> is not closed; nothing to take back` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  reopened unit <unit>, <changed|it was wrong>: <why>
    its end stays in its history
  next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen
  ```
  pinned (replay scenario 6 step 13):
  ```
  reopened unit garden-sensors, changed: the human: spring, the solar panel now
    its end stays in its history
  next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen
  ```
- **Takes the place of**: `ctx unit reopen` (today's same word, now with a required reason).
- **Ruling or named choice**: draft UNIT reopen; finding CORRECTIONS_AS_SETTLED (6: the correcting act says changed, with its why, or wrong, by the question was it right when it was written); replay question 9 played the same shape as a scope's reopen, one of the two required, and states no ruling; the required reason is this table's named choice (question 22).

#### ctx unit scope begin

- **Usage**: `ctx unit scope begin <unit> <scope> --objective="..." [--criteria="..."] [--plan="..."]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--gate=<NAME>] [--yes=now|<word>] [--ref=<address>]... [--lane=<lane>]`
- **Example**:
  `ctx unit scope begin signup-city find-the-drop --objective='Find where the city is lost between the form and the welcome mail' --plan='find where the city is dropped' --plan='copy city into the contact' --plan='test the welcome mail with a city and with none'`
- **Requires**: `<scope>` a free scope name in the unit; `--objective` non-empty; `--criteria`, `--plan` (repeatable), `--ref` (repeatable), `--gate` optional; `--yes=now` or a word in advance when that gate is the human's; `--later` when it is for later; `--part-of` must be said outright when `--later` is given, either `this` (the scope you are in), `none`, or a scope address in the scope's unit, and `--part-of=this` refuses when no scope is in hand; `--lane` inside a lane.
- **Fills in**: `part of` when `--later` is absent and `--part-of` is omitted: the scope the agent is in (the innermost scope in hand), the unit when no scope is in hand, the answer saying `(filled in: ...)`. When begun for later and `--part-of` is omitted, it refuses: a scope for later says outright what it is part of (draft SCOPE begin).
- **Refuses**:
  - missing objective: `refused: scope begin: objective is required; say what the scope is for (--objective="...")` (`ERR_INVALID_ARGUMENT`).
  - `--later` without `--part-of`: `refused: scope begin: a scope for later says what it is part of; name it (--part-of=this|none|<scope address>)` (`ERR_INVALID_ARGUMENT`).
  - scope name already taken in the unit: `refused: scope begin: scope <scope> already exists in unit <unit>; pick another name` (`ERR_ENTITY_EXISTS`).
  - `--part-of` names nothing: `refused: scope begin: <address> names nothing; check the scope or drop the flag (--part-of)` (`ERR_ENTITY_NOT_FOUND`).
  - `--part-of=this` with no scope in hand: `refused: scope begin: no scope is in hand; name a parent or say none (--part-of=none|<scope address>)` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - two scopes in hand side by side with no `--part-of`: `refused: scope begin: 2 scopes are in hand side by side (<a>, <b>); say what it is part of (--part-of=<scope>|none)` (`ERR_INVALID_TRANSITION`).
  - `--gate` names no open gate: `refused: scope begin: gate <NAME> is not an open gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_TRANSITION`).
  - `--gate` names the human's gate without the person's word or yes: `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: scope begin: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover the gate: `refused: scope begin: the word <word> does not cover gate <NAME>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
- **Answers** (in hand):
  ```
  begun scope <scope>, in hand: <objective>
    part of: <the unit | parent scope> (filled in: <no scope is in hand | the scope you are in>)
    <parent scope> is in hand now (ctx turned to it: work landed in it)      (where --part-of names a waiting scope)
    criteria: <criteria>
    plan: <N> lines
    chain: the unit > ... > <scope>
    rhythms that could be taken: <names|none defined>
    gate <NAME> of <unit|scope> closed on this act (<holder>)
    next gate: <GATE>: <text> (<holder>)
  next: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)
  ```
  pinned (replay scenario 1 step 2):
  ```
  begun scope find-the-drop, in hand: Find where the city is lost between the form and the welcome mail
    part of: the unit (filled in: no scope is in hand)
    plan: 3 lines
    chain: the unit > find-the-drop
    rhythms that could be taken: none defined
  next: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)
  ```
  pinned waiting (replay scenario 1 step 4):
  `ctx unit scope begin signup-city unsubscribe-name --objective='The unsubscribe page greets the reader by name' --later --part-of=none`
  ```
  begun scope unsubscribe-name, waiting (for later): The unsubscribe page greets the reader by name
    part of: nothing
  next: carry on where you are; it comes in hand when an act names it, or by ctx unit scope turn-to signup-city unsubscribe-name
  ```
  Pinned with `--gate` (replay scenario 3 step 8) adds `criteria: make test passes with a fixture month`, `gate BRIEF of the unit closed on this act (the agent's)`, `next gate: BUILD: the child that writes it has returned and its report is accepted (agent)`. When `--part-of` names a waiting scope, the part begun in it lands work in it and ctx turns the parent in hand first, the answer carrying the in-hand line above (ruling D list).
- **Takes the place of**: `ctx unit task add` (and `task start` when it begins in hand).
- **Ruling or named choice**: draft SCOPE begin; A35 names (scope in place of task); ruling N (`begin takes no why`; a plan line is a step, a part begun for later is a scope for later); ruling that `--gate` may name a gate on the act that closes it; replay scenario 1 steps 2 and 4, scenario 3 step 8; `--ref` is this table's optional grounding (question 11); `--yes` on the act carrying `--gate` (question 25).

#### ctx unit scope turn-to

- **Usage**: `ctx unit scope turn-to <unit> <scope> [--lane=<lane>]`
- **Example**: `ctx unit scope turn-to garden-sensors solar-power`
- **Requires**: the scope exists and is waiting; a scope in hand or concluded or dropped refuses.
- **Fills in**: none.
- **Refuses**:
  - scope does not exist: `refused: scope turn-to: <scope> names nothing; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - scope is in hand, concluded, or dropped: `refused: scope turn-to: <scope> is <in hand|concluded|dropped>; only a waiting scope turns to` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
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
- **Ruling or named choice**: draft SCOPE turn to; A35 names; ruling that a wait about a scope does not turn it in hand (section 4); replay scenario 6 step 9, scenario 7 step 19.

#### ctx unit scope park

- **Usage**: `ctx unit scope park <unit> [<scope>] [--lane=<lane>]`
- **Example**: `ctx unit scope park invoice-numbers credit-notes`
- **Requires**: the scope in hand (named, or filled in when one scope chain is in hand).
- **Fills in**: `<scope>` when omitted: the innermost scope in hand; refused with two or more scopes in hand side by side or none in hand.
- **Refuses**:
  - no scope named and none or several in hand: `refused: scope park: 2 scopes are in hand side by side (<a>, <b>); name the scope to park` or `refused: scope park: no scope is in hand; name the scope to park (ctx unit load <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope waiting, concluded, or dropped: `refused: scope park: <scope> is <waiting|concluded|dropped>; only a scope in hand parks` (`ERR_INVALID_TRANSITION`).
  - scope does not exist: `refused: scope park: <scope> names nothing; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  parked <scope>: it is waiting again, not finished
    its line will read: <next open plan line | objective>
  next: carry on in what is in hand
  ```
  pinned (replay scenario 2 step 19):
  ```
  parked credit-notes: it is waiting again, not finished
    its line will read: Decide whether credit notes share the invoice counter
  next: carry on in what is in hand
  ```
  pinned with a next plan line (replay scenario 7 step 20):
  ```
  parked left-hand: it is waiting again, not finished
    its line will read: next: bars 1 to 16 at 72 bpm three days running
  next: carry on in what is in hand
  ```
- **Takes the place of**: none (today an in-progress task could only complete or drop; park is the new mark for a scope in hand made waiting again).
- **Ruling or named choice**: draft SCOPE park; A35 names (park); replay scenario 2 step 19, scenario 7 step 20.

#### ctx unit scope conclude

- **Usage**: `ctx unit scope conclude <unit> [<scope>] --outcome="..." [--met="..."] [--digests=<address>...] [--gate=<NAME>] [--yes=now|<word>] [--lane=<lane>]`
- **Example**: `ctx unit scope conclude invoice-numbers --outcome='Numbers are given at sending; drafts carry none'`
- **Requires**: `--outcome` non-empty; the scope named, or filled in when one scope chain is in hand; `--met` required where the scope has criteria (the criteria shown met); `--digests` old entries the outcome digests (optional); `--gate` optional open gate of the piece of work; `--yes=now` or a word in advance when that gate is the human's; inside a lane, `--lane`, and the lane's report written by its own act (`ctx unit lane report <unit> <lane>`) before the conclusion: conclude carries no report text and checks that every section the lane's recipe names is there and not empty (master answer four).
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more scopes in hand side by side or none.
- **Refuses**:
  - missing outcome: `refused: scope conclude: outcome is required; say what the scope ended with (--outcome="...")` (`ERR_INVALID_ARGUMENT`).
  - criteria present and no `--met`: `refused: scope conclude: the scope has criteria; show them met (--met="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope conclude: no scope is in hand; name the scope (ctx unit scope conclude <unit> <scope>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope conclude: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope conclude <unit> <scope>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope conclude: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - open wait about the scope: `refused: scope <scope> has an open wait <id>; let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)` (`ERR_INVALID_TRANSITION`).
  - open part: `refused: scope conclude: scope <scope> has open parts <names>; conclude or drop each, or say it is part of something else (ctx unit correct <address> --part=part_of)` (`ERR_INVALID_TRANSITION`); the joined command carries the prefix `refused, nothing landed:`, pinned from replay scenario 2 step 21: `refused, nothing landed: scope numbering-scheme has open parts credit-notes; conclude or drop each, or say it is part of something else (ctx unit correct unit#invoice-numbers/scope/credit-notes --part=part_of)`.
  - a lane's conclude with no report or missing a section its recipe names: `refused: scope conclude: the report is empty; a lane's report carries the sections its recipe names (<sections>); write it (ctx unit lane report <unit> <lane>)` or `refused: scope conclude: the report lacks section <NAME>; add it (ctx unit lane report <unit> <lane>)` (`ERR_INVALID_ARGUMENT`).
  - `--digests` names nothing: reference check (`ERR_ENTITY_NOT_FOUND`, see section 3).
  - `--gate` names no open gate: `refused: scope conclude: gate <NAME> is not an open gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_TRANSITION`).
  - `--gate` names the human's gate without the person's word or yes: `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: scope conclude: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover the gate: `refused: scope conclude: the word <word> does not cover gate <NAME>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - already concluded or dropped: `refused: scope conclude: <scope> is <concluded|dropped>; reopen it first (ctx unit scope reopen)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  concluded <scope>[ (filled in: the scope in hand)]: <outcome>
    <scope> is in hand now (ctx turned to it: work landed in it)      (where the scope was waiting)
    criteria shown met: <met>
    notes that leave the front with it, lost to later agents unless carried in the outcome or a finding:
      <n>: <text>
    findings settled in it: <NAMES>
    plan lines not ticked: <numbers and lines>
    gates left open: <GATE names>
    digested by the outcome: <addresses>
    the work goes on in <parent scope>
    its report holds every section its brief names: <sections>
    arrived on <wait> of <parent scope> and closed it; read at <address>
  next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)
  ```
  pinned (replay scenario 2 step 7):
  ```
  concluded when-a-number-is-given (filled in: the scope in hand): Numbers are given at sending; drafts carry none
    findings settled in it: NUMBER_AT_SENDING
    the work goes on in numbering-scheme
  next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)
  ```
  pinned with the lane report written before by its own act (replay scenario 3 step 12); ruling N (conclude lists plan lines not ticked and refuses nothing):
  ```
  concluded lane write-export: export-orders written with a fixture test; totals converted from cents
    its report holds every section its brief names: CHANGED, TESTS
    notes that leave the front with it: n1
    arrived on w1 of export-command and closed it; read at unit#orders-csv/lane/write-export/report
  next: nothing in the lane; the parent reads the report
  ```
  When the scope is waiting, this act lands work in it and ctx turns it in hand first, the answer carrying the in-hand line above (draft SCOPE turn to and ruling D list).
- **Takes the place of**: `ctx unit task complete` (today's completion receipt and closing entry go; a conclusion is the last look).
- **Ruling or named choice**: draft SCOPE conclude; ruling N (conclude lists plan lines not ticked and refuses nothing; conclude is the last look; a wait does not block over none); master answer four (the report keeps an act of its own on standard input, one section or the whole, at any time before the conclusion, stored as labelled parts; conclude carries no report text and checks only that every section its recipe names is there and not empty; a later change of a written section is a correction); finding UNIT_VERBS_AS_SETTLED (a lane's report never empty and holds its recipe's sections); finding RHYTHMS_AS_SETTLED and ruling L (report sections labelled parts); replay scenarios 1, 2, 3, 6; `--lane` turns a waiting scope in hand by its conclusion (ruling D list).

#### ctx unit scope drop

- **Usage**: `ctx unit scope drop <unit> [<scope>] --why="..." [--lane=<lane>]`
- **Example**: `ctx unit scope drop signup-city unsubscribe-name --why='the human files it later'`
- **Requires**: `--why` non-empty; the scope named or filled in when one scope chain is in hand.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand (filled in said); refused with two or more in hand side by side or none.
- **Refuses**:
  - missing why: `refused: scope drop: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope drop: no scope is in hand; name the scope (ctx unit scope drop <unit> <scope>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope drop: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope drop <unit> <scope>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope drop: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - open wait or open part: `refused: scope drop: <scope> has open <waits|parts> <names>; close each first` (`ERR_INVALID_TRANSITION`), per ruling N (drop is refused over an open wait or part as conclude is).
  - already concluded or dropped: `refused: scope drop: <scope> is <concluded|dropped>; nothing to drop` (`ERR_INVALID_TRANSITION`).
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
- **Ruling or named choice**: draft SCOPE drop; ruling N (drop refused over an open wait or part); one address still answers.

#### ctx unit scope reopen

- **Usage**: `ctx unit scope reopen <unit> [<scope>] (--changed="<why>" | --wrong="<why>") [--lane=<lane>]`
- **Example**: `ctx unit scope reopen garden-sensors solar-power --changed='dropped in December to pause for the winter; the human picks it up now'`
- **Requires**: the scope concluded or dropped (named, or filled in when one scope chain is in hand); exactly one of `--changed` or `--wrong` with why.
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying so; refused with two or more side by side or none.
- **Refuses**:
  - neither or both reasons: `refused: scope reopen: say whether it changed or was wrong, with why (--changed="..." or --wrong="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: scope reopen: no scope is in hand; name the scope (ctx unit scope reopen <unit> <scope>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: scope reopen: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit scope reopen <unit> <scope>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: scope reopen: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope waiting or in hand: `refused: scope reopen: <scope> is <waiting|in hand>; only a concluded or dropped scope reopens` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  reopened <scope>[ (filled in: the scope in hand)], <changed|it was wrong>: <why>
    it is in hand; its <outcome|drop> stays in its history
    notes back in front with it: <notes>
  next: work in it
  ```
  pinned (replay scenario 6 step 15):
  ```
  reopened solar-power, changed: dropped in December to pause for the winter; the human picks it up now
    it is in hand; its drop stays in its history
  next: work in it
  ```
  pinned wrong with notes back (replay scenario 4 step 11):
  ```
  reopened leave-policy, it was wrong: concluded too early: parental leave is missing
    it is in hand; its outcome stays in its history
    notes back in front with it: n6, n8
  next: work in it
  ```
- **Takes the place of**: `ctx unit task reopen`.
- **Ruling or named choice**: draft SCOPE reopen; findings CORRECTIONS_AS_SETTLED (changed or wrong); replay scenarios 4 and 6.

#### ctx unit plan add

- **Usage**: `ctx unit plan add <unit> [<scope>] --line="..."... [--lane=<lane>]`
- **Example**: `ctx unit plan add invoice-numbers numbering-scheme --line='write the counter and its test'`
- **Requires**: at least one `--line`; the scope named as the optional operand, or filled in when one scope chain is in hand; a plan line is a step of the scope, a step that needs its own objective and outcome is a scope begun for later instead (the agent's choice, a wrong one losing nothing).
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more side by side or none in hand.
- **Refuses**:
  - no `--line`: `refused: plan add: a line is required; say what is left (--line="...")` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: plan add: no scope is in hand; name the scope (ctx unit plan add <unit> <scope> --line="...")` (`ERR_INVALID_TRANSITION`); several side by side: `refused: plan add: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit plan add <unit> <scope> --line="...")` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: plan add: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope concluded or dropped: `refused: plan add: <scope> is <concluded|dropped>; reopen it first (ctx unit scope reopen)` (`ERR_INVALID_TRANSITION`).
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
- **Ruling or named choice**: draft SCOPE plan add and plan tick; finding TASK_CARRIES_ITS_STANDING part LATER AT A35; replay scenario 2 step 13, scenario 7 step 17; the plan's edits take their scope as the optional operand every other scope act takes, `ctx unit plan add <unit> [<scope>] --line=...` (master answer five; question 1); turning a waiting scope in hand is question 28.

#### ctx unit plan tick

- **Usage**: `ctx unit plan tick <unit> [<scope>] --line=<N>[,<N>...] [--lane=<lane>]`
- **Example**: `ctx unit plan tick signup-city --line=1,2`
- **Requires**: `--line` one or more line numbers of the scope's plan; the scope named as the optional operand, or filled in when one scope chain is in hand; the line exists; a line already ticked is not refused: it answers rc 0 saying it is ticked already, nothing changes, and a mistaken tick is taken back by the correcting act (`ctx unit correct --part=plan --line=<N> --set=unticked`; master answer smaller; question 23).
- **Fills in**: `<scope>` when omitted: the innermost scope in hand, the answer saying `(filled in: the scope in hand)`; refused with two or more side by side or none.
- **Refuses**:
  - missing `--line`: `refused: plan tick: a line number is required; say which line (--line=<N>)` (`ERR_INVALID_ARGUMENT`).
  - a number that is not a line: `refused: plan tick: line <N> is not in the plan of <scope>; see it in ctx unit load <unit>` (`ERR_INVALID_ARGUMENT`).
  - no scope named and none in hand: `refused: plan tick: no scope is in hand; name the scope (ctx unit plan tick <unit> <scope> --line=<N>)` (`ERR_INVALID_TRANSITION`); several side by side: `refused: plan tick: 2 scopes are in hand side by side (<a>, <b>); name the scope (ctx unit plan tick <unit> <scope> --line=<N>)` (`ERR_INVALID_TRANSITION`).
  - scope names nothing: `refused: plan tick: <scope> names nothing in unit <unit>; check the scope (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - scope concluded or dropped: `refused: plan tick: <scope> is <concluded|dropped>; reopen it first (ctx unit scope reopen)` (`ERR_INVALID_TRANSITION`).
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
  When the scope is waiting, the plan edit is work landing in it and ctx turns it in hand first (ruling D list); the answer carries the in-hand line pinned in plan add above.
- **Takes the place of**: none (replaces saying where the scope stands; the stands note and its act are gone).
- **Ruling or named choice**: draft SCOPE plan tick; findings TASK_CARRIES_ITS_STANDING and UNIT_VERBS_AS_SETTLED parts LATER AT A35; replay scenario 1 step 7; master answer smaller (a line ticked twice answers rc 0 saying it is ticked already, nothing refused; the correcting act takes a line's tick to untick it; question 23); master answer five (the scope as the optional operand; question 1); turning a waiting scope in hand is question 28.

### 1.2 Notes, waits, findings

#### ctx unit note add

- **Usage**: `ctx unit note add <unit> --what="..." [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<unit#<unit>/note/<note>>] [--ref=<address>]... [--lane=<lane>]`
- **Example**: `ctx unit note add signup-city --what='The form posts city, but the subscribe handler copies only name and email into the contact record' --about=find-the-drop`
- **Requires**: `--what` non-empty; `--said-by` optional, `human` for the person in the conversation, a name only for someone outside; `--about` optional, no scope named means about no scope (nothing is assumed, ruling of 2026-12-13); `--puts-right` a note address in the same unit; `--ref` optional full address (grounding).
- **Fills in**: none (`--about` is never filled from where the agent stands; a note is about no scope unless the agent named a scope).
- **Refuses**:
  - missing or empty `--what`: `refused: note add: what was said or seen is required (--what="...")` (`ERR_INVALID_ARGUMENT`).
  - `--about` scope names nothing: `refused: note add: <scope> names nothing in unit <unit>; check the scope or name none (--about=none)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - `--puts-right` names nothing or a note of another unit: `refused: note add: <address> names nothing; check the note or drop the flag (--puts-right)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - `--ref` names nothing: `refused: note add: <address> names nothing; check the address or drop the flag (--ref)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  noted <id>, about <scope>[, <scope>...]
    it leaves the front when <scope> concludes
    it leaves the front when the last of <scopes> concludes
    about no scope it stays in front until a finding digests it or you let it go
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
  A note into another unit names that unit as the operand; the load of that unit shows it as a note about its scope with nothing marking it new (ruling on no writer; section 4).
- **Takes the place of**: `ctx unit record` (a journal event; and per ruling F, today's record answers as a note about no scope).
- **Ruling or named choice**: draft NOTE add; A35 names; ruling of 2026-12-13 (nothing assumed about a note's scope); finding JOURNAL_BECOMES_NOTES_AND_WAITS; merged-list part N default and replay question 7 (a note that puts another right takes its about unless it names its own); replay scenarios 1, 2, 4, 7; `--ref` optional grounding is this table's choice (question 11); a note's stored standing is `in_front` at birth (cross-pass decision; unit-containers NC14).

#### ctx unit note let-go

- **Usage**: `ctx unit note let-go <unit> <note|address> --why="..." [--lane=<lane>]`
- **Example**: `ctx unit note let-go garden-sensors unit#garden-sensors/entry/2026-10-09-handoff-a2 --why='a handoff of the old kind; its state is in the scopes now'`
- **Requires**: `--why` non-empty; the note about no scope or an old entry from before the change (a bare `n2` or a full address); a note about an open scope refuses (correct its about to none first).
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: note let-go: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - a note about an open scope: `refused: note <id> is about open scope <scope>; correct its about to none or let the scope conclude first (ctx unit correct <address> --part=about --set=none --changed="...")` (`ERR_INVALID_TRANSITION`), per ruling N (replay question 8).
  - address names nothing: `refused: note let-go: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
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
- **Ruling or named choice**: draft NOTE let go; findings SCENARIOS_OF_THE_VERBS_PLAYED and UNIT_VERBS_AS_SETTLED (let go also takes an old entry); ruling N (let go of a note about an open scope refused); replay scenarios 6 and 7.

#### ctx unit wait on

- **Usage**: `ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none [--lane=<lane>]`
- **Example**: `ctx unit wait on signup-city --on=human --for='whether city becomes a required field on the form' --about=find-the-drop`
- **Requires**: `--on` (the person in the conversation is `human`; a name only for someone outside), `--for` (what is awaited), and `--about` all required outright: one scope, several, or `none`; the command refuses without `--about`.
- **Fills in**: none; `--about` is never filled.
- **Refuses**:
  - missing `--on`: `refused: wait on: whom it waits on is required; name the person or human (--on=human|<name>)` (`ERR_INVALID_ARGUMENT`).
  - missing `--for`: `refused: wait on: what is awaited is required; say what for (--for="...")` (`ERR_INVALID_ARGUMENT`).
  - missing `--about`: `refused: wait on: what it is about is required; name one scope, several, or none (--about=<scope>|none)` (`ERR_INVALID_ARGUMENT`).
  - `--about` scope names nothing: `refused: wait on: <scope> names nothing in unit <unit>; check the scope or name none (--about=none)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  waiting <id> on <on>, for <for>
    about <scope>[, <scope>...]
    it blocks concluding <scope> until it arrives or is let go
    about no scope
    it blocks only the unit's end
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
    it blocks only the unit's end
  next: when it comes, ctx unit wait arrived piano-at-forty w2 --what=... (or with the finding it rules, in the same command)
  ```
  No `is in hand now` line: a wait about a scope does not turn it in hand (ruling D at A35, section 4; the replay's line at scenario 2 step 12 is removed).
- **Takes the place of**: `ctx unit record --thread` (a THREAD entry).
- **Ruling or named choice**: draft WAIT on; finding UNIT_VERBS_AS_SETTLED (what a wait is about, one scope, several, or none; blocked conclusions; a wait always says what it is about); finding SCENARIOS_OF_THE_VERBS_PLAYED (on whom: the person is human); ruling on the replay's two (a wait does not turn a scope in hand); replay scenarios 1 and 7.

#### ctx unit wait arrived

- **Usage**: `ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--lane=<lane>]`
- **Example**: `ctx unit wait arrived invoice-numbers w1 --what='Selin: issued numbers never change; the 2025 invoices keep their numbers'`
- **Requires**: `<wait>` an open wait of the unit; what came either as `--what` (non-empty) or as a finding settled in the same command (one of the two required; a ruling is said once, the wait pointing at the finding); `--read-at` optional address where what came is read: when omitted it is filled in, to the finding's address when a finding rides in the same command, else the wait's own address, and the answer always says where it is read.
- **Fills in**: `--read-at` when omitted: the finding's address when a finding rides in the same command (the answer saying `the ruling, read at the finding <NAME>`), else the wait's own address (the answer saying `read at <address>`).
- **Refuses**:
  - neither `--what` nor a finding settle in the same command: `refused: wait arrived: say what came (--what="...") or settle the finding it rules in the same command (ctx unit finding settle)` (`ERR_INVALID_ARGUMENT`).
  - empty `--what`: `refused: wait arrived: what came is empty; say what came (--what="...")` (`ERR_INVALID_ARGUMENT`).
  - wait names nothing: `refused: wait arrived: <wait> names nothing in unit <unit>; check the wait (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - wait already closed: `refused: wait arrived: <wait> is not an open wait of unit <unit>; nothing to arrive on` (`ERR_INVALID_TRANSITION`).
  - `--read-at` names nothing: `refused: wait arrived: <address> names nothing; check the address or drop the flag (--read-at)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
- **Answers**:
  ```
  arrived on <wait> (on <on>): <what>
    closed for every scope it was about: <scopes|no scope>
    read at <address>      (the wait's own address when plain, the finding's address when a finding rides; --read-at sets it)
  next: if what came rules something, settle it; if it changes what is left, edit the plan
  ```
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
  next: if what came rules something, settle it; if it changes what is left, edit the plan
  settled CITY_OPTIONAL: City stays optional on the signup form; the welcome mail greets without a city when it is empty
    settled in find-the-drop (filled in: the scope in hand)
    there are also these, live notes about find-the-drop; they stay unless you judge they are carried:
      n1: The form posts city, but the subscribe handler copies only name and email into the contact
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  2 acts landed as one write
  ```
- **Takes the place of**: `ctx unit record --closes` / a later entry answering a thread (today no arrival verb).
- **Ruling or named choice**: draft WAIT arrived; ruling N (an arrival says what came or rides a finding); replay scenarios 1, 2, 7; the two-act `+` form lands whole or not at all.

#### ctx unit wait let-go

- **Usage**: `ctx unit wait let-go <unit> <wait> --why="..." [--lane=<lane>]`
- **Example**: `ctx unit wait let-go piano-at-forty w2 --why='Okan is away all January; practice alone until February'`
- **Requires**: `--why` non-empty; the wait open.
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: wait let-go: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - wait names nothing: `refused: wait let-go: <wait> names nothing in unit <unit>; check the wait (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - wait already closed: `refused: wait let-go: <wait> is not an open wait of unit <unit>; nothing to let go` (`ERR_INVALID_TRANSITION`).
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
- **Ruling or named choice**: draft WAIT let go; finding UNIT_VERBS_AS_SETTLED (one arrival or letting it go closes it for all).

#### ctx unit finding settle

- **Usage**: `ctx unit finding settle <unit> <NAME> --statement="..." [--title="..."] [--reason="<why>"] [--ruled-out="..."] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--gate=<NAME>] [--yes=now|<word>] [--lane=<lane>]`
- **Example**: `ctx unit finding settle invoice-numbers NUMBER_AT_SENDING --statement='A draft has no number; an invoice takes the next number when it is sent' --reason='a draft that takes a number leaves a gap when deleted' --said-by=human`
- **Requires**: `<NAME>` upper case letters, digits, underscores, not already in the knowledge; `--statement` non-empty; `--title` optional display title set at birth (the record's `title`; `ctx unit correct --part=title` still corrects it); at least one of `--reason` or `--digests` (the statement with its reason or the notes that carry it, refused with neither); `--digests` exactly the notes and old entries it digests (nothing inferred); `--in` where settled (filled when one scope chain is in hand, settled in no scope at the unit when none is in hand, refused asking when two or more are in hand side by side); `--ruled-out` optional; `--said-by` optional, `human` for the person in the conversation, a name only for someone outside; `--ref` optional grounding; `--gate` optional gate closed on this act, with `--yes=now` or a word in advance when that gate is the human's.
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
  - `--gate` names no open gate: `refused: finding settle: gate <NAME> is not an open gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_TRANSITION`).
  - `--gate` names the human's gate without the person's word or yes: `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: finding settle: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover the gate: `refused: finding settle: the word <word> does not cover gate <NAME>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  settled <NAME>: <statement>
    settled in <scope> (filled in: the scope in hand)   |   settled in <scope>   |   settled in no scope, at the unit
    why: <reason>
    ruled out: <ruled-out>
    digests, which leave the front: <notes|addresses>[ (<already out of the front: left with <scope>>)]
    there are also these, live notes about <scope>; they stay unless you judge they are carried:
      <n>: <text>
    gate <NAME> of <unit|scope> closed on this act (<holder>)
    next gate: <GATE>: <text> (<holder>)
  next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)
  ```
  `said by` is stored on the finding and shown at the load and in `ctx unit get` (1.6), as replay scenario 1 step 13 prints it; the settle answer does not print it, as the replay's settle answers show.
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
- **Ruling or named choice**: draft FINDING settle; finding UNIT_VERBS_AS_SETTLED (findings always in front and whole, bounded by tending); finding DIGESTER_CARRIES_THE_CLOSE_SET (what digests names exactly what it clears, there are also these); master's choice not ruled (settled in the scope in hand when one, named otherwise); ruling N (an arrival may ride the finding, a ruling said once); finding RHYTHMS_AS_SETTLED point 5 and ruling L (`--gate` and the human's yes on the act that closes a gate, question 8 and question 25); `--yes=<word>` resolution is this table's named choice (question 29); `--said-by` on a finding is adopted from the replay (scenario 1 step 8, scenario 2 step 6, scenario 4 step 5) and is this table's named choice (question 30); replay scenarios 1, 2, 3, 4, 6, 7, skip 3.

#### ctx unit finding replace

- **Usage**: `ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement="..." [--title="..."] [--reason="<why>"] [--ruled-out="..."] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--gate=<NAME>] [--yes=now|<word>] [--lane=<lane>]`
- **Example**: `ctx unit finding replace invoice-numbers INVOICE_NUMBER --replaces=YEAR_PREFIX,NUMBER_AT_SENDING --statement='An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January' --reason='the human: the bank import reads a slash; the timing is unchanged' --said-by=human`
- **Requires**: `<NAME>` a new finding name (upper case letters, digits, underscores); `--replaces` one or several existing findings (merging when several); `--statement` non-empty; `--title` optional display title set at birth as settle; at least one of `--reason` or `--digests` as settle; scope fill and `--in` as settle; `--ruled-out` optional; `--said-by` optional as settle; `--ref` optional grounding; `--gate` optional open gate closed on this act, with `--yes=now` or a word in advance when that gate is the human's.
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
  - `--gate` names no open gate: `refused: finding replace: gate <NAME> is not an open gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_TRANSITION`).
  - `--gate` names the human's gate without the person's word or yes: `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: finding replace: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover the gate: `refused: finding replace: the word <word> does not cover gate <NAME>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  settled <NAME>, replacing <old>[, <old>...]: <statement>
    settled in <scope>[ (filled in: the scope in hand)]   |   settled in no scope, at the unit
    the replaced ones are reachable at their addresses and no longer loaded
    gate <NAME> of <unit|scope> closed on this act (<holder>)
    next gate: <GATE>: <text> (<holder>)
  next: carry on
  ```
  pinned (replay scenario 2 step 20):
  ```
  settled INVOICE_NUMBER, replacing YEAR_PREFIX, NUMBER_AT_SENDING: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January
    settled in numbering-scheme (filled in: the scope in hand)
    the replaced ones are reachable at their addresses and no longer loaded
  next: carry on
  ```
  `said by` is shown at the load and in `ctx unit get` only, as on finding settle.
- **Takes the place of**: `ctx unit finding supersede`.
- **Ruling or named choice**: draft FINDING replace; finding UNIT_VERBS_AS_SETTLED (one decision replaces several); finding CORRECTIONS_AS_SETTLED (replaced reachable, not loaded); finding RHYTHMS_AS_SETTLED point 5 and ruling L (`--gate` and the human's yes on the act that closes a gate, question 8 and question 25); `--yes=<word>` resolution is this table's named choice (question 29); `--said-by` on a finding is adopted from the replay (scenario 2 step 20) and is this table's named choice (question 30); replay scenario 2 step 20; `--replaces` takes several (merging), the draft's own word.

#### ctx unit finding withdraw

- **Usage**: `ctx unit finding withdraw <unit> <NAME> --why="..." [--lane=<lane>]`
- **Example**: `ctx unit finding withdraw team-handbook REMOTE_FRIDAYS --why='settled too early: the human only observed that Fridays are often remote'`
- **Requires**: `--why` non-empty; the finding stands.
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: finding withdraw: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - NAME malformed: `refused: finding withdraw: <NAME> is not a finding name; use upper case letters, digits, and underscores` (`ERR_INVALID_ARGUMENT`).
  - finding names nothing: `refused: finding withdraw: <NAME> names nothing in unit <unit>; check the name (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - finding already withdrawn: `refused: finding withdraw: <NAME> is already withdrawn; nothing to withdraw` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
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
- **Ruling or named choice**: draft FINDING withdraw; finding CORRECTIONS_AS_SETTLED (a finding withdrawn, what it digested comes back); replay scenario 2 step 15, scenario 4 step 6.

### 1.3 The lane

#### ctx unit lane delegate

- **Usage**: `ctx unit lane delegate <unit> <lane> --goal="..." --branch="..." --writes="..." --scope="..."... --report="..."... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/task/<slug>>]... [--decision=<address>]... [--rhythm="<name> <N> <GATE>"] [--fact="..."]... [--substrate="..."] [--replace]`
- **Example**:
  `ctx unit lane delegate orders-csv write-export --goal='Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed' --branch='the workspace checkout on main at ea1054c2' --writes='cmd/export_orders.go, store/orders.go, export_orders_test.go; commit on the lane branch' --scope='write export-orders and its fixture test; done when make test passes' --report='CHANGED :: cmd/export_orders.go, store/orders.go, export_orders_test.go' --report='TESTS :: make test: 208 passed'`
- **Requires**: the parameters today's `ctx lane create` takes and requires: `--goal`, `--branch`, `--writes`, at least one `--scope`, at least one `--report` (a recipe section as `NAME :: what it carries`, naming a section of the report and not its text; `--report='CHANGED :: what changed'` declares the section `CHANGED`); the lane name free in the unit; `--part-of` the parent scope (filled in the scope in hand when one chain is in hand, the unit when none is in hand since the unit is the outermost scope, refused with two or more side by side); optional `--ref`, `--task`, `--decision`, `--rhythm`, `--fact`, `--substrate` as today, each reference checked; `--replace` rewrites an unstarted lane's recipe whole from the flags, every check rerun, its journal and report kept, taking no value; the recipe's fixed blocks, the boundary among them, are written by the verb (ruling L).
- **Fills in**: `part of` when `--part-of` is omitted: the scope in hand when one chain is in hand, the answer saying `(filled in: the scope in hand)`; the unit when none is in hand, the answer saying `part of: the unit (filled in: no scope is in hand)`, as replay question 2 and the unit-containers delegate row read; refused with two or more side by side.
- **Refuses**:
  - missing required brief parameter: `refused: lane delegate: --goal is required; give the deliverable or decision the lane feeds, and where it stops` (`ERR_INVALID_ARGUMENT`); each missing required flag refuses in the same shape naming the flag and the purpose today's `ctx lane create` help gives it.
  - an existing lane without `--replace`: `refused: lane delegate: lane write-export already exists in unit orders-csv; pick another name or replace an unstarted lane (--replace)` (`ERR_ENTITY_EXISTS`).
  - `--replace` on a started lane: `refused: lane delegate: lane write-export is started; --replace moves only an unstarted lane, a started lane takes a new lane` (`ERR_INVALID_TRANSITION`); `--replace` on a lane that does not exist: `refused: lane delegate: lane gone names nothing in unit orders-csv; check the lane (ctx unit load orders-csv)` (`ERR_ENTITY_NOT_FOUND`); `--replace` given twice, or any non-repeatable flag given twice, refuses `ERR_INVALID_ARGUMENT`; every value is one line of valid UTF-8 and an empty value counts as missing.
  - a ref, task, decision, or the parent scope names nothing: reference check (`ERR_ENTITY_NOT_FOUND`, section 3).
  - `--report` value is a name alone without ` ::`: `refused: lane delegate: report section 'CHANGED' is a name alone: a --report value is the section's name, ' :: ', and what it carries; write 'CHANGED :: what it carries' (--report)` (`ERR_INVALID_ARGUMENT`), pinned from today's `ctx lane create` check.
  - `--report` section name malformed (not a letter or digit, then letters, digits, underscore, or dash): `refused: lane delegate: report section 'BAD NAME' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write 'BAD-NAME :: what it carries' (--report)` (`ERR_INVALID_ARGUMENT`), pinned from today's `ctx lane create` check; a name ending in `_N` names a family met by sections named by the stem and digits as today (`SCENARIO_1` for `SCENARIO_N`; question 21).
  - two scopes side by side with no `--part-of`: `refused: lane delegate: 2 scopes are in hand side by side (export-command, invoice-export); name the scope it is part of (--part-of=<scope>)` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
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
  The answer is followed by the dispatch prompt, today's three lines printed with `<unit>` and `<lane>` filled (pinned from `ctx lane help create`):
  ```
  You are a dispatched subagent working lane <lane> of unit <unit>. Your full brief is the lane recipe: read it first and follow it exactly: ctx lane show <unit> <lane> recipe
  Hard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/<lane>/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every shell command runs through ctx run; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the recipe's write scope adds.
  Return a short summary only; the report carries the substance.
  ```
  A re-dispatch with `--replace` fills `<unit>` and `<lane>` the same way and prints the prompt again.
- **Takes the place of**: `ctx lane create` (plus the wait today opened with `ctx unit record --thread`).
- **Ruling or named choice**: draft LANE delegate; ruling L (delegate takes the parameters `ctx lane create` takes today, `--replace` among them, and writes the recipe's fixed blocks, the boundary among them; a lane's record carries a scope's fields with its recipe and report, the report's sections labelled parts; a lane loads its own records, its brief, the scope it was handed from, and the unit's findings, master answer two); task step five fourth family (a lane's conclude is refused while its report is empty or lacks a section its recipe names); the replay's `--brief` and `--sections` were invented to play and no design (report SIMULATOR), so the ruled parameters stand; `--part-of` filled with the unit when no scope is in hand follows replay question 2 and the unit-containers delegate row; question 7 and question 14 (the report keeps an act of its own on standard input; delegate's `--report` names the recipe's sections only).

#### ctx unit lane report

- **Usage**: `ctx unit lane report <unit> <lane> < report.txt`
- **Example**: `ctx unit lane report orders-csv write-export < report.txt`
- **Requires**: the unit and the lane; the report text on standard input in today's section grammar, a section opening at column 0 as `NAME ::` (the two colons ending the line or followed by a blank, its text after them or indented two spaces below), one section or the whole report, at any time before the conclusion; each name the recipe's section name (a letter or digit, then letters, digits, underscore, dash, in either case; a name ending in `_N` names a family met by sections named by the stem and digits, as today, question 21); an empty body or one holding only whitespace refuses, a report is never empty.
- **Fills in**: none.
- **Refuses**:
  - empty or whitespace-only body: `refused: lane report: the report is empty; a report is never empty` (`ERR_INVALID_ARGUMENT`).
  - a section name not in the lane's recipe: `refused: lane report: SEVERITY is not a section of the recipe of lane write-export; its sections are CHANGED, TESTS` (`ERR_INVALID_ARGUMENT`), pinned with `SEVERITY :: ...` on stdin.
  - a section head malformed (not at column 0 as `NAME ::`): `refused: lane report: line 1 is not a section head; write NAME :: at column 0, its text after it or indented two spaces below` (`ERR_INVALID_ARGUMENT`).
  - lane names nothing: `refused: lane report: lane <lane> names nothing in unit <unit>; check the lane (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
  - after the lane concluded: `refused: lane report: lane <lane> is concluded; a later change of a written section is a correction (ctx unit correct unit#<unit>/lane/<lane> --part=report/<SECTION> --set="..." --changed="...")` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  wrote the report of lane <lane>: <sections> (<bytes> bytes)
  next: conclude the scope when the work is done (ctx unit scope conclude <unit> --lane=<lane> --outcome="...")
  ```
  pinned: `ctx unit lane report orders-csv write-export < report.txt`, where report.txt holds the `CHANGED ::` and `TESTS ::` sections, prints:
  ```
  wrote the report of lane write-export: CHANGED, TESTS (148 bytes)
  next: conclude the scope when the work is done (ctx unit scope conclude orders-csv --lane=write-export --outcome="...")
  ```
  The report's sections are the labelled parts addressable as `unit#<unit>/lane/<lane>/report/<SECTION>`, read with `ctx unit get`. A later change of a written section is a correction like any other (`ctx unit correct ... --part=report/<SECTION> ...`); the lane's conclusion carries no report text and checks only that every section its recipe names is there and not empty (master answer four).
- **Takes the place of**: the write side of `ctx lane report` (today's whole body on `--body` or stdin).
- **Ruling or named choice**: master answer four (the report keeps an act of its own taking the text on standard input in today's section grammar, one section or the whole, at any time before the conclusion; a later change is a correction; conclude carries no report text and checks every section its recipe names is there and not empty); ruling L (sections are labelled parts addressable as an address's last segment); finding UNIT_VERBS_AS_SETTLED (a report is never empty and complies with the sections its recipe names); question 7, question 14, question 21; the act's spelling and answer wording are this table's named choice (question 35).

### 1.4 Rhythm, gates, the human's word

The human's yes, at the moment or in advance: four things need the human's yes, at the moment (`--yes=now`) or in advance (`--yes=<word>`): shaping a rhythm (`rhythm define`, `rhythm change`, `rhythm remove`, and `correct` on a rhythm), taking a rhythm (`rhythm take`), closing a gate that is the human's (`gate close`, or an act carrying `--gate`), and skipping a gate (`gate skip`) (finding RHYTHMS_AS_SETTLED point 5). A word in advance is a gate record (container word `gate`, address `unit#<unit>/gate/<id>`) of kind `word`, minted `g1`, `g2`, ... uniformly with the container's ids, recorded by `ctx unit word give` on a piece of work (the unit or a scope, `--piece=<scope>` or `--piece=unit`, the unit when omitted); it hands named gates (`--hands=<GATE>...`), allows skipping a gate (`--also=skip`), allows shaping a unit's own rhythm (`--shapes`), or allows taking the named rhythms (`--takes=<rhythm>[,<rhythm>...]`), or several of these together. `--yes=<word>` resolves to a standing word in advance of the unit that stands on the same piece the act is on and covers the act: a word naming nothing of the unit refuses `refused: <act>: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`); a word that stands on another piece or does not cover the act refuses `refused: <act>: the word <word> does not cover <what it would cover>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`); each row below pins its own act's wording. A word is taken back by `word take-back`; gates already closed or skipped on it stay as they stood, and what it granted is the human's again. A word's coverage of shaping and taking a rhythm is this table's named choice (question 29).

#### ctx unit rhythm define

- **Usage**: `ctx unit rhythm define <unit> <name> --use-when="..." --step="<GATE>: <text> | <holder>"... [--starts=propose|auto] --yes=now|<word>`
- **Example**: `ctx unit rhythm define tidepool-2-4 ship --use-when='a version goes to the stores' --step='FREEZE: the release branch is cut | agent' --step='DEVICES: tested on three devices with no blocker | agent' --step='NOTES: store notes written in English and German | agent' --step='SIGNOFF: the human signs off | human' --step='SUBMIT: submitted to both stores | agent' --yes=now`
- **Requires**: `<name>` free in the unit; `--use-when` non-empty; at least one `--step`, each `<GATE>: <text> | <holder>` where the holder is `human`, `agent`, or `check:<command>`; `--starts` optional `propose` (default) or `auto`; the human's yes at the moment (`--yes=now`) or in advance by a word of the unit standing on the unit that allows shaping (`--shapes`; question 29).
- **Fills in**: none.
- **Refuses**:
  - missing or empty `--use-when`: `refused: rhythm define: use-when is required; say when the rhythm is taken (--use-when="...")` (`ERR_INVALID_ARGUMENT`).
  - missing `--step`: `refused: rhythm define: at least one step is required; write a step as GATE: text | human|agent|check:<command> (--step)` (`ERR_INVALID_ARGUMENT`).
  - malformed `--step`: `refused: rhythm define: step <step> is not GATE: text | human|agent|check:<command>; write it that way (--step)` (`ERR_INVALID_ARGUMENT`).
  - `--starts` not propose or auto: `refused: rhythm define: <value> is not propose or auto; say which (--starts=propose|auto)` (`ERR_INVALID_ARGUMENT`).
  - a rhythm name already taken in the unit: `refused: rhythm define: rhythm <name> already exists in unit <unit>; change it (ctx unit rhythm change) or pick another name` (`ERR_ENTITY_EXISTS`).
  - no human's yes: `refused: rhythm define: shaping a rhythm needs the human's yes; ask at the moment (--yes=now) or record the word in advance (ctx unit word give)` (`ERR_INVALID_ARGUMENT`), per finding RHYTHMS_AS_SETTLED point 5 (four things need the human's yes: shaping a rhythm, taking it, closing a gate that is the human's, skipping a gate).
  - `--yes` word names no open word: `refused: rhythm define: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover shaping a rhythm: `refused: rhythm define: the word <word> does not cover shaping a rhythm; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  defined rhythm <name> for unit <unit>, on the human's yes at the moment   |   on the word in advance <word>
    gates: <GATE> (<holder>), <GATE> (<holder>), ...
  next: a piece of work takes it (ctx unit rhythm take)
  ```
  pinned (replay scenario 5 step 2, without the workspace variant):
  ```
  defined rhythm ship for unit tidepool-2-4, on the human's yes at the moment
    gates: FREEZE (agent), DEVICES (agent), NOTES (agent), SIGNOFF (human), SUBMIT (agent)
  next: a piece of work takes it (ctx unit rhythm take)
  ```
  pinned on the word in advance (g2 recorded as in word give):
  `ctx unit rhythm define tidepool-2-4 hotfix --use-when='a crash fix goes out between versions' --step='FIX: the crash is fixed and tested | agent' --step='SIGNOFF: the human signs off | human' --yes=g2`
  ```
  defined rhythm hotfix for unit tidepool-2-4, on the word in advance g2
    gates: FIX (agent), SIGNOFF (human)
  next: a piece of work takes it (ctx unit rhythm take)
  ```
- **Takes the place of**: a rhythm file written by hand (today no verb records a unit's own rhythm).
- **Ruling or named choice**: draft RHYTHM; ruling C (workspace and extension rhythms stay files, read as today; a unit's own rhythm is a record, defined, changed, removed on the human's yes; promoting to the workspace is a person's copy into the workspace's files); finding RHYTHMS_AS_SETTLED (rhythm belongs to a piece of work with an aim, unit or scope; a run stores which rhythm, each gate closed or skipped, the human's word in advance; step's holder); task step five fourth family; replay scenario 5 step 2; `--yes=<word>` resolution is this table's named choice (question 29).

#### ctx unit rhythm change

- **Usage**: `ctx unit rhythm change <unit> <name> [--use-when="..."] [--starts=propose|auto] [--add-step="<GATE>: <text> | <holder>"]... [--before=<GATE>] [--remove-step=<GATE>]... --why="..." --yes=now|<word>`
- **Example**: `ctx unit rhythm change tidepool-2-4 ship --add-step='ACCESS: a screen reader reads the tide chart | agent' --before=NOTES --why='the store flagged accessibility on 2.3' --yes=now`
- **Requires**: the unit's own rhythm exists; at least one change (`--use-when`, `--starts`, `--add-step` with `--before`, `--remove-step`); `--why` non-empty (the trace keeps it); the human's yes at the moment or in a word of the unit standing on the unit that allows shaping; `--add-step` writes the step as everywhere else, `<GATE>: <text> | <holder>`, with `--before=<GATE>` beside it naming the step it goes before, and that anchor gate must be a step of the rhythm (master answer smaller); `--before` without `--add-step` refuses; `--remove-step` names a step the rhythm carries; removing a step changes the rhythm as it is now: a gate fact already closed or skipped stays in the run and stays readable, a step removed while open is no longer a gate left open, and what was left out is derived at the conclusion (finding RHYTHMS_AS_SETTLED points 6 and 9); the trace keeps the rhythm as it stood; a run reads it as it is now, no copy and no pin.
- **Fills in**: none.
- **Refuses**:
  - no change: `refused: rhythm change: nothing changes; say what changes (--use-when=..., --starts=..., --add-step=..., --remove-step=...)` (`ERR_INVALID_ARGUMENT`).
  - missing why: `refused: rhythm change: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - malformed `--add-step`: `refused: rhythm change: step <step> is not GATE: text | human|agent|check:<command>; write it that way (--add-step)` (`ERR_INVALID_ARGUMENT`).
  - `--add-step` without `--before`: `refused: rhythm change: a step added says before which gate it goes; name it (--before=<GATE>)` (`ERR_INVALID_ARGUMENT`).
  - `--before` without `--add-step`: `refused: rhythm change: --before goes with --add-step; name the step to add (--add-step="...")` (`ERR_INVALID_ARGUMENT`).
  - `--starts` not propose or auto: `refused: rhythm change: <value> is not propose or auto; say which (--starts=propose|auto)` (`ERR_INVALID_ARGUMENT`).
  - `--before` names no step: `refused: rhythm change: gate <GATE> is not a step of rhythm <name>; see its gates (ctx unit get unit#<unit>/rhythm/<name>)` (`ERR_ENTITY_NOT_FOUND`).
  - `--remove-step` names no step: `refused: rhythm change: gate <GATE> is not a step of rhythm <name>; see its gates (ctx unit get unit#<unit>/rhythm/<name>)` (`ERR_ENTITY_NOT_FOUND`).
  - rhythm absent: `refused: rhythm change: <name> is not a rhythm of unit <unit>; define it (ctx unit rhythm define)` (`ERR_ENTITY_NOT_FOUND`).
  - no human's yes: `refused: rhythm change: shaping a rhythm needs the human's yes; ask at the moment (--yes=now) or record the word in advance (ctx unit word give)` (`ERR_INVALID_ARGUMENT`).
  - `--yes` word names no open word: `refused: rhythm change: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover shaping a rhythm: `refused: rhythm change: the word <word> does not cover shaping a rhythm; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  changed rhythm <name>: <GATE> added before <GATE> | <GATE> removed | use-when changed | starts set to <propose|auto>, on the human's yes at the moment   |   on the word in advance <word>
    the trace keeps the rhythm as it stood; a run reads it as it is now
    gates now: <GATE>, <GATE>, ...
  next: a gate added before where the work stands shows as left open until closed or skipped   |   a run reads the rhythm as it is now and what was left out is derived at the conclusion
  ```
  pinned (replay scenario 5 step 9):
  ```
  changed rhythm ship: ACCESS added before NOTES, on the human's yes at the moment
    the trace keeps the rhythm as it stood; a run reads it as it is now
    gates now: FREEZE, DEVICES, ACCESS, NOTES, SIGNOFF, SUBMIT
  next: a gate added before where the work stands shows as left open until closed or skipped
  ```
  pinned removal on the word in advance (after replay scenario 5 step 9, with g2 recorded as in word give):
  `ctx unit rhythm change tidepool-2-4 ship --remove-step=DEVICES --why='not every release is tested on three devices now' --yes=g2`
  ```
  changed rhythm ship: DEVICES removed, on the word in advance g2
    the trace keeps the rhythm as it stood; a run reads it as it is now
    gates now: FREEZE, ACCESS, NOTES, SIGNOFF, SUBMIT
  next: a run reads the rhythm as it is now and what was left out is derived at the conclusion
  ```
  Removing a step: a run reads the rhythm as it is now; a gate fact already closed or skipped stays in the run and stays readable, and a step removed while open is no longer a gate left open (finding RHYTHMS_AS_SETTLED points 6 and 9; question 32).
- **Takes the place of**: a rhythm file edited by hand.
- **Ruling or named choice**: draft RHYTHM changed on the human's yes; finding RHYTHMS_AS_SETTLED points 6 and 9; ruling C; replay scenario 5 step 9; master answer smaller (`--add-step` writes the step as everywhere else with `--before=<GATE>` beside it; no anchor inside the step); `--yes=<word>` resolution and the step-removal and anchor rules are this table's named choices (questions 29 and 32); the overlap with `ctx unit correct` on a rhythm record is named in question 13.

#### ctx unit rhythm remove

- **Usage**: `ctx unit rhythm remove <unit> <name> --why="..." --yes=now|<word>`
- **Example**: `ctx unit rhythm remove tidepool-2-4 store-release --why='replaced by ship; unused since 2.2' --yes=now`
- **Requires**: the unit's own rhythm exists (workspace and extension rhythm files are not records and are not removed here; a person edits the files); `--why` non-empty; the human's yes at the moment or in a word of the unit standing on the unit that allows shaping.
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: rhythm remove: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - rhythm is not the unit's own (a workspace, extension, or builtin rhythm): `refused: rhythm remove: rhythm <name> is not a record of unit <unit>; a <workspace|extension|builtin> rhythm stays a file or the builtin, edit it where it lives` (`ERR_INVALID_TRANSITION`).
  - rhythm absent: `refused: rhythm remove: <name> is not a rhythm of unit <unit>; see the rhythms that could be taken (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - no human's yes: `refused: rhythm remove: removing a rhythm needs the human's yes; ask at the moment (--yes=now) or record the word in advance (ctx unit word give)` (`ERR_INVALID_ARGUMENT`).
  - `--yes` word names no open word: `refused: rhythm remove: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover shaping a rhythm: `refused: rhythm remove: the word <word> does not cover shaping a rhythm; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  removed rhythm <name> (unit <unit>), on the human's yes at the moment   |   on the word in advance <word>: <why>
    its address still answers, removed and why; the name is not used again
  next: carry on
  ```
  pinned (adapted from replay scenario 5 step 17, a unit's own rhythm under ruling C):
  ```
  removed rhythm store-release (unit tidepool-2-4), on the human's yes at the moment: replaced by ship; unused since 2.2
    its address still answers, removed and why; the name is not used again
  next: carry on
  ```
  pinned on the word in advance (with g2 recorded as in word give):
  `ctx unit rhythm remove tidepool-2-4 hotfix --why='the stores ship hotfixes without a rhythm now' --yes=g2`
  ```
  removed rhythm hotfix (unit tidepool-2-4), on the word in advance g2: the stores ship hotfixes without a rhythm now
    its address still answers, removed and why; the name is not used again
  next: carry on
  ```
- **Takes the place of**: a rhythm file deleted or moved by hand (for a unit's own rhythm).
- **Ruling or named choice**: draft RHYTHM removed on the human's yes; ruling C (no `rhythm promote`; a person copies into the workspace's files; a workspace, extension, or builtin rhythm is not a record of the unit and refuses here); finding CORRECTIONS_AS_SETTLED (a removed thing's address still answers, the name never used again); replay scenario 5 step 17 adapted; `--yes=<word>` resolution is this table's named choice (question 29).

#### ctx unit rhythm take

- **Usage**: `ctx unit rhythm take <unit> <name> --piece=<scope>|unit --yes=now|<word>`
- **Example**: `ctx unit rhythm take orders-csv build --piece=unit --yes=now`
- **Requires**: `<name>` a rhythm that could be taken: the unit's own rhythm, a workspace or extension rhythm file read as today, or the builtin; where a name exists at more than one level the nearest wins, the unit's own record, then a workspace rhythm file, then an extension rhythm file, then the builtin (finding RHYTHMS_AS_SETTLED point 2; question 31); `--piece` the piece of work that takes it, the unit or a scope (`--piece=<scope>` or `--piece=unit`, master answer five); a piece that already takes a rhythm may take another: the new take replaces the stored name in place with a trace of the piece as it stood, the old run's gate facts stay readable, and the piece reads the new rhythm as it is now (question 31; unit-containers NC34); the human's yes at the moment or in advance by a word of the unit standing on the same piece that names the rhythm in `--takes` (taking a rhythm is one of the four things that need the human's yes; question 29).
- **Fills in**: none; `--piece` required (a piece of work takes it).
- **Refuses**:
  - rhythm absent: `refused: rhythm take: <name> names no rhythm; see what could be taken (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - `--piece` scope names nothing: `refused: rhythm take: <scope> names nothing in unit <unit>; check the scope or say unit (--piece=unit)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - no human's yes: `refused: rhythm take: taking a rhythm needs the human's yes; ask at the moment (--yes=now) or record the word in advance (ctx unit word give)` (`ERR_INVALID_ARGUMENT`).
  - `--yes` word names no open word: `refused: rhythm take: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover taking the rhythm: `refused: rhythm take: the word <word> does not cover taking rhythm <name> on the <unit|scope>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  the unit takes rhythm <name> (<unit> | workspace | extension | builtin), on the human's yes at the moment   |   on the word in advance <word>
  the scope <scope> takes rhythm <name> (<unit> | workspace | extension | builtin), on the human's yes at the moment   |   on the word in advance <word>
    first gate: <GATE>: <text>
  next: close a gate by naming it on the act that closes it (--gate=...) or by ctx unit gate close
  ```
  The parenthetical is the rhythm's source: the unit's own rhythm prints the unit's name, as replay scenario 5 step 2 prints `(tidepool-2-4)`; a workspace, extension, or builtin rhythm prints its level word.
  pinned (replay scenario 3 step 6, a workspace rhythm file):
  ```
  the unit takes rhythm build (workspace), on the human's yes at the moment
    first gate: BRIEF: the scope says what is built and its criteria
  next: close a gate by naming it on the act that closes it (--gate=...) or by ctx unit gate close
  ```
  pinned the unit's own rhythm (replay scenario 5 step 2):
  ```
  the unit takes rhythm ship (tidepool-2-4), on the human's yes at the moment
    first gate: FREEZE: the release branch is cut
  next: close a gate by naming it on the act that closes it (--gate=...) or by ctx unit gate close
  ```
  pinned on the word in advance (g2 recorded on the unit as in word give):
  `ctx unit rhythm take tidepool-2-4 ship --piece=unit --yes=g2`
  ```
  the unit takes rhythm ship (tidepool-2-4), on the word in advance g2
    first gate: FREEZE: the release branch is cut
  next: close a gate by naming it on the act that closes it (--gate=...) or by ctx unit gate close
  ```
- **Takes the place of**: `ctx unit record --rhythm` (a run stamped on a record; today no separate take verb).
- **Ruling or named choice**: draft RHYTHM take; ruling C (workspace/extension rhythms files, builtin compiled, a unit's own rhythm a record, a run's gate facts records); finding RHYTHMS_AS_SETTLED point 2 and point 5 (a rhythm is chosen when a piece of work begins, or taken later; taking it needs the human's yes; nearest level wins); replay scenario 3 step 6; master answer five (`--piece=<scope>` or `--piece=unit` on rhythm take); the piece taken on a scope is a connection and refuses a scope that names nothing (section 3); `--yes=<word>` resolution, the repeated take, and level precedence are this table's named choices (questions 29 and 31).

#### ctx unit gate close

- **Usage**: `ctx unit gate close <unit> <GATE> [--evidence="..."] [--piece=<scope>|unit] [--yes=now|<word>]`
- **Example**: `ctx unit gate close orders-csv REVIEW --evidence='both review defects fixed: the month query runs to the first instant of the next month, names are quoted'`
- **Requires**: `<GATE>` an open gate of a rhythm the piece of work took; `--piece` the piece (`--piece=<scope>` or `--piece=unit`, filled in the unit or the scope in hand by the same rule); when the gate's holder is human, the human's yes at the moment (`--yes=now`) or a word of the unit standing on the same piece that hands over the gate (`--hands`; question 29); `--evidence` optional short text of evidence (ruling N: a gate close may carry a short text of evidence; no note is written only to carry a gate).
- **Fills in**: `--piece` when omitted: the piece of work in hand (innermost scope in hand when one chain; the unit when none; refused with two or more scopes in hand side by side), the answer saying which piece closed.
- **Refuses**:
  - gate names no gate of the piece's rhythm: `refused: gate close: <GATE> is not a gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - gate already closed or skipped: `refused: gate close: <GATE> is already <closed|skipped>; nothing to close` (`ERR_INVALID_TRANSITION`).
  - `--piece` scope names nothing: `refused: gate close: <scope> names nothing in unit <unit>; check the scope or say unit (--piece=unit)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - human's gate without yes or word: `refused: gate <GATE> is the human's; close it on the human's yes (--yes=now) or a word in advance (ctx unit word give)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: gate close: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover the gate: `refused: gate close: the word <word> does not cover gate <GATE>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - several scopes in hand side by side with no piece: `refused: gate close: 2 scopes are in hand side by side (<a>, <b>); say which piece the gate belongs to (--piece=<scope>)` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  closed gate <GATE> of <the unit|scope <scope>> (<the agent's | a check (<command>), run by the agent on good will | on the human's yes at the moment | on the word in advance <word>): <evidence>
  next: the next gate: <GATE>: <text> (<holder>)   |   every gate is closed or skipped
  ```
  pinned on a word in advance (replay scenario 3 step 17):
  ```
  closed gate REVIEW of the unit (on the word in advance g1): both review defects fixed: the month query runs to the first instant of the next month, names are quoted
  next: the next gate: GREEN: the tests pass (check:make test)
  ```
  pinned a check gate (replay scenario 3 step 18):
  ```
  closed gate GREEN of the unit (a check (make test), run by the agent on good will): make test: 212 passed, the fixture month 2026-11 included
  next: the next gate: HANDBACK: the outcome is back where it was asked for (agent)
  ```
  pinned on the human's yes at the moment (replay scenario 5 step 13):
  ```
  closed gate SIGNOFF of the unit (on the human's yes at the moment): build 2.4.0 (412) signed off after a look at the chart and the notes
  next: the next gate: SUBMIT: submitted to both stores (agent)
  ```
- **Takes the place of**: `ctx unit record --rhythm` carrying a gate on a record (the draft removes the note written only to carry a gate; the closing act carries `--gate` or this small act).
- **Ruling or named choice**: draft RHYTHM gate close; ruling N (gate close may carry a short text of evidence); finding RHYTHMS_AS_SETTLED (points 3, 4, 5, 6); replay scenario 3 steps 17 and 18, scenario 5 steps 3, 6, 7, 13, 14; master answer five (`--piece=<scope>` or `--piece=unit` on gate close); `--piece` fill rule is this table's named choice (question 8); `--yes=<word>` resolution is this table's named choice (question 29).

#### ctx unit gate skip

- **Usage**: `ctx unit gate skip <unit> <GATE> --why="..." [--piece=<scope>|unit] [--yes=now|<word>]`
- **Example**: `ctx unit gate skip tidepool-2-4 ACCESS --why='the 2.3 flag was on the old chart; labels for the new chart come in 2.5'`
- **Requires**: `<GATE>` an open gate of the piece's rhythm; `--why` non-empty; skipping needs the human's yes, either a word in advance of the unit standing on the same piece that allows skipping (`--also=skip` on `word give`; question 29) or `--yes=now`; `--piece` the piece (`--piece=<scope>` or `--piece=unit`, master answer five) as gate close.
- **Fills in**: `--piece` as gate close.
- **Refuses**:
  - missing why: `refused: gate skip: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - gate names no gate of the piece's rhythm: `refused: gate skip: <GATE> is not a gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - gate already closed or skipped: `refused: gate skip: <GATE> is already <closed|skipped>; nothing to skip` (`ERR_INVALID_TRANSITION`).
  - `--piece` scope names nothing: `refused: gate skip: <scope> names nothing in unit <unit>; check the scope or say unit (--piece=unit)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - no word allowing skip and no yes: `refused: gate <GATE> skip needs the human's yes; ask at the moment (--yes=now) or a word in advance (ctx unit word give --also=skip)` (`ERR_INVALID_TRANSITION`).
  - `--yes` word names no open word: `refused: gate skip: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - `--yes` word does not cover skipping a gate: `refused: gate skip: the word <word> does not cover skipping a gate; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  skipped gate <GATE> (<on the word in advance <word> | on the human's yes at the moment>): <why>
  next: the next gate: <GATE>: <text> (<holder>)   |   every gate is closed or skipped
  ```
  pinned (replay scenario 5 step 11):
  ```
  skipped gate ACCESS (on the word in advance g1): the 2.3 flag was on the old chart; labels for the new chart come in 2.5
  next: the next gate: SIGNOFF: the human signs off (human)
  ```
- **Takes the place of**: none (today no skip verb; a skip was a line on a record's rhythm stamp).
- **Ruling or named choice**: draft RHYTHM gate skip (says why); finding RHYTHMS_AS_SETTLED (point 5: skipping a gate needs the human's yes; point 6: a gate ends closed or skipped, what was left out derived and shown at the conclusion); replay scenario 5 step 11; master answer five (`--piece=<scope>` or `--piece=unit` on gate skip); the `--why` spelling and the word that hands skipping are this table's named choices (question 1 and question 29).

#### ctx unit word give

- **Usage**: `ctx unit word give <unit> [--piece=<scope>|unit] [--hands=<GATE>[,<GATE>...]] [--also=skip] [--shapes] [--takes=<rhythm>[,<rhythm>...]] --said="..."`
- **Example**: `ctx unit word give tidepool-2-4 --piece=unit --hands=SIGNOFF --also=skip --said='sign off and submit without me, skip a gate if you must'`
- **Requires**: `--piece` the piece of work (the unit or a scope, `--piece=<scope>` or `--piece=unit`, master answer five; the unit when omitted); `--said` the human's word, non-empty; at least one of `--hands`, `--also=skip`, `--shapes`, `--takes`: `--hands` one or more gate names handed over, each an open gate of the piece's run; `--also=skip` the word also hands the skipping of a gate (alone it allows skipping any gate of the piece); `--shapes` the word allows shaping a unit's own rhythm (define, change, remove, and correct on a rhythm); `--takes` names one or more rhythms the word allows taking on the piece (question 29); the word fact's generated id is `g1`, `g2`, ... uniformly with the gate container's minting (cross-pass decision; unit-containers question 31).
- **Fills in**: `--piece` when omitted: the unit, the answer saying so.
- **Refuses**:
  - missing or empty `--said`: `refused: word give: the human's word is required; say what the human said (--said="...")` (`ERR_INVALID_ARGUMENT`).
  - none of `--hands`, `--also=skip`, `--shapes`, `--takes`: `refused: word give: say what the word hands over; name gates (--hands), skipping (--also=skip), shaping (--shapes), or rhythms to take (--takes)` (`ERR_INVALID_ARGUMENT`).
  - a gate named does not belong to the piece's open run: `refused: word give: <GATE> is not an open gate of <unit|scope>` (`ERR_ENTITY_NOT_FOUND`).
  - a rhythm named in `--takes` names no rhythm: `refused: word give: <name> names no rhythm; see what could be taken (ctx unit load <unit>)` (`ERR_ENTITY_NOT_FOUND`).
  - `--piece` scope names nothing: `refused: word give: <scope> names nothing in unit <unit>; check the scope or say unit (--piece=unit)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3).
  - closed unit: `refused: unit <unit> is closed; a write needs it reopened (ctx unit reopen <unit>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  recorded the human's word in advance <word> on <unit|<scope>>: <what it grants>
    it stands until taken back (ctx unit word take-back <unit> <word>)
  next: carry on
  ```
  `<what it grants>` joins the word's grants in this order: `hands over <GATE>[, <GATE>...]`, `skipping`, `shaping rhythms`, `taking <rhythm>[, <rhythm>...]`, the parts joined with commas and `, and ` before the last, as replay scenario 5 step 8 prints `hands over SIGNOFF, and skipping`.
  pinned (replay scenario 5 step 8):
  ```
  recorded the human's word in advance g1 on unit: hands over SIGNOFF, and skipping
    it stands until taken back (ctx unit word take-back tidepool-2-4 g1)
  next: carry on
  ```
  pinned shaping and taking (g2, used by the rhythm pins):
  `ctx unit word give tidepool-2-4 --piece=unit --shapes --takes=ship --said='add or drop release steps as the stores ask, and take ship for this release'`
  ```
  recorded the human's word in advance g2 on unit: shaping rhythms, and taking ship
    it stands until taken back (ctx unit word take-back tidepool-2-4 g2)
  next: carry on
  ```
  pinned skipping only (g3):
  `ctx unit word give tidepool-2-4 --piece=unit --also=skip --said='skip a gate if the store blocks you'`
  ```
  recorded the human's word in advance g3 on unit: skipping
    it stands until taken back (ctx unit word take-back tidepool-2-4 g3)
  next: carry on
  ```
- **Takes the place of**: none (today no verb records the human's word in advance).
- **Ruling or named choice**: draft RHYTHM (the human's word in advance is recorded and can be taken back); finding RHYTHMS_AS_SETTLED point 5 (four things need the human's yes at the moment or in advance: shaping a rhythm, taking it, closing a gate that is the human's, skipping a gate); ruling C (a run's gate facts and the human's word in advance are records); replay scenario 5 step 8; master answer five (`--piece=<scope>` or `--piece=unit` on word give, the unit when omitted; unit-containers `word give`); master answer smaller (word give hands shaping and taking with `--shapes` and `--takes`; word fact id `g1` uniformly; container word `gate`); `--shapes`, `--takes`, and a skip-only word are this table's named choices (question 29).

#### ctx unit word take-back

- **Usage**: `ctx unit word take-back <unit> <word> [--why="..."]`
- **Example**: `ctx unit word take-back tidepool-2-4 g1 --why='the human is back and signs off'`
- **Requires**: `<word>` an existing open word in advance of the unit (a word id or full address); `--why` optional, goes on the trace when said.
- **Fills in**: none.
- **Refuses**:
  - word names nothing: `refused: word take-back: <word> names no word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - word already taken back: `refused: word take-back: <word> is already taken back; nothing stands` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  took back <word>: <why>   |   took back <word>: not said
    the gates it handed over are the human's again   |   what it allowed is the human's again   (where the word granted shaping or taking)
  next: carry on
  ```
  Without `--why` the first line reads `took back <word>` or, where the reason slot is kept, `took back <word>: not said`; the trace's why stays empty.
  pinned (replay scenario 5 step 12):
  ```
  took back g1: the human is back and signs off
    the gates it handed over are the human's again
  next: carry on
  ```
  pinned for a word that allowed shaping and taking (g2 recorded as in word give):
  `ctx unit word take-back tidepool-2-4 g2 --why='the human is back and keeps the release steps'`
  ```
  took back g2: the human is back and keeps the release steps
    what it allowed is the human's again
  next: carry on
  ```
- **Takes the place of**: none.
- **Ruling or named choice**: draft RHYTHM (can be taken back); replay scenario 5 step 12; `--why` optional, on the trace when said, and the wording when a word granted shaping or taking are this table's named choices (question 1 and question 29).

### 1.5 Anything that states what is true now

#### ctx unit correct

- **Usage**: `ctx unit correct <address> --part=<part|step:<GATE>> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") [--line=<N>] [--yes=now|<word>] [--lane=<lane>]`
- **Example**: `ctx unit correct unit#team-handbook/finding/HOLIDAY_DAYS --part=statement --replace=25 --with=26 --wrong='the contract says 26 days; 25 was misread'`
- **Requires**: one address of a thing that states what is true now (a finding, a scope, a wait, a rhythm, a unit, an objective, criteria, a plan line, an outcome, a connection such as about or part_of, a references list, a unit's reference units, a repos list, a display title); one labelled `--part` among the concrete part names: objective, criteria, description, details, statement, plan with `--line=<N>` (the line's text by `--replace`/`--add`, the line's tick by `--set=ticked|unticked`), outcome, rhythm, about, part_of, refs, ref_units, repos, title, dropped_why (a scope's drop reason), a wait's on (`--set=human|<name>`), for, what, read_at (`--set=<address>`), finding (`--set=<finding address>`), why, a finding's reason, ruled_out, settled_in (`--set=<scope|none>`), digests (the set, `--set=<address>[,<address>...]`), withdrawn_why, and a rhythm's use_when, activation (`--set=propose|auto`), and steps on a named step as `--part=step:<GATE>` (its text and holder by `--replace`/`--with`, `--add`, or `--set`; adding or removing a whole step is `rhythm change` on the human's yes), and a report section via `report/<SECTION>`; text parts (`objective`, `criteria`, `description`, `details`, `statement`, `outcome`, `title`, `dropped_why`, wait `for`, `what`, `why`, finding `reason`, `ruled_out`, `withdrawn_why`, rhythm `use_when`) take `--replace`/`--with`, `--add`, or `--set=<text>`, connections and references take `--set=<value>`, and every reference-valued part (`about`, `part_of`, `settled_in`, wait `finding`, `read_at`, finding `digests`, `refs`, `ref_units`) refuses a reference to nothing in the core's own decision; exactly one of the three granular forms: an exact stretch replaced (`--replace` with `--with`), text added at the end (`--add`), or one labelled part set whole (`--set`, for a connection or a whole value: a text part such as statement, objective, description, or details, a references list, a unit's reference units, a repos list, a plan line's tick as `ticked` or `unticked`, or a report section); exactly one of `--changed="<why>"` (right when written, different now) or `--wrong="<why>"` (not right when written); `--yes` required when correcting a rhythm (shaping a rhythm needs the human's yes); into a closed unit only `--wrong` is accepted (draft FROM OUTSIDE A SCOPE and CORRECTIONS verdict 11).
- **Fills in**: none.
- **Refuses**:
  - missing or unknown part, malformed or conflicting form, or neither or both reasons: `refused: correct: <problem>; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong` (`ERR_INVALID_ARGUMENT`).
  - address names nothing: `refused: correct: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - a new connection (`--part=about`, `--part=part_of`, `--part=settled_in`) names nothing: `refused: correct: <value> names nothing in unit <unit>; check the scope or set none (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check in the core's own decision, provisional: question 20, section 3); a `--part=finding` (a wait's finding), `--part=read_at`, `--part=digests`, or `--part=refs` address names nothing: `refused: correct: <address> names nothing; check the address or drop it (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3); a `--part=ref_units` unit names nothing: `refused: correct: unit#<unit> names nothing; check the unit or drop it (--set)` (`ERR_ENTITY_NOT_FOUND`, reference check, provisional: question 20, section 3).
  - `--replace` text not found in the part: `refused: correct: the text to replace is not in <part> of <address>; read it whole (ctx unit get <address>)` (`ERR_INVALID_ARGUMENT`).
  - into a closed unit with `--changed`: `refused: correct: unit <unit> is closed; only it was wrong may be said (--wrong="...")` (`ERR_INVALID_TRANSITION`).
  - correcting a rhythm with no human's yes: `refused: correct: shaping a rhythm needs the human's yes; ask at the moment (--yes=now) or record the word in advance (ctx unit word give)` (`ERR_INVALID_ARGUMENT`).
  - correcting a rhythm with a word naming nothing or not covering shaping: `refused: correct: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`) or `refused: correct: the word <word> does not cover shaping a rhythm; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`).
  - correcting a note's text: `refused: correct: a note's text never changes; put a new note right in its place (ctx unit note add --puts-right=<note>)` (`ERR_INVALID_TRANSITION`).
  - correcting a thing that changes never or only by its own acts: `refused: correct: <part> of <address> changes only by its own acts (<act>); use that act` (`ERR_INVALID_TRANSITION`).
  - a rhythm's named step that names no step: `refused: correct: gate <GATE> is not a step of rhythm <name>; see its gates (ctx unit get unit#<unit>/rhythm/<name>)` (`ERR_ENTITY_NOT_FOUND`).
- **Answers**:
  ```
  corrected <address>, part <part>: <changed: <why> | it was wrong: <why>>
    before: <old>
    now: <new>
    the trace keeps the whole piece as it stood
    what refers to it: <addresses>
    note <id> is now about <scope>[; it leaves the front when <scope> concludes]
  next: look at each; change it or say it still stands (ctx unit looked <address>)   |   next: carry on   (where nothing refers to it)
  ```
  pinned statement replaced wrong (replay scenario 4 step 2):
  ```
  corrected unit#team-handbook/finding/HOLIDAY_DAYS, part statement: it was wrong: the contract says 26 days; 25 was misread
    before: Each person has 25 days of paid leave a year
    now: Each person has 26 days of paid leave a year
    the trace keeps the whole piece as it stood
    what refers to it: unit#onboarding-week/finding/WELCOME_PACK
  next: look at each; change it or say it still stands (ctx unit looked <address>)
  ```
  pinned connection set (replay scenario 2 step 22):
  ```
  corrected unit#invoice-numbers/scope/credit-notes, part part_of: changed: the human wants invoices finished first; credit notes are a question of their own
    before: numbering-scheme
    now: nothing
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  pinned about corrected (replay scenario 4 step 7):
  ```
  corrected unit#team-handbook/note/n4, part about: changed: the remote work section now has a scope of its own; the note is about remote work
    before: no scope
    now: remote-days
    the trace keeps the whole piece as it stood
    note n4 is now about remote-days; it leaves the front when remote-days concludes
  next: carry on
  ```
  pinned text added at the end (replay scenario 4 step 12):
  `ctx unit correct unit#team-handbook --part=objective --add=', freelancers included' --changed='the human: freelancers get the handbook too'`
  ```
  corrected unit#team-handbook, part objective: changed: the human: freelancers get the handbook too
    before: A team handbook the studio can hand every new person
    now: A team handbook the studio can hand every new person, freelancers included
    the trace keeps the whole piece as it stood
  next: carry on
  ```
  pinned a plan line's tick taken back (master answer smaller, question 23):
  `ctx unit correct unit#signup-city/scope/find-the-drop --part=plan --line=2 --set=unticked --wrong='the line was ticked by mistake'`
  ```
  corrected unit#signup-city/scope/find-the-drop, part plan: it was wrong: the line was ticked by mistake
    before: [x] copy city into the contact
    now: [ ] copy city into the contact
    the trace keeps the whole piece as it stood
  next: carry on
  ```
- **Takes the place of**: `ctx unit objective` (objective), `ctx unit task update`, `ctx unit finding update`, `ctx unit refs` (reference units field, part `ref_units`); today's `ctx unit finding supersede` answers as `ctx unit finding replace`, and what says what happened (journal entries closed by `ctx unit record --supersedes` or closing lines) is answered by a later note or a let go, not by correct.
- **Ruling or named choice**: draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW; findings CORRECTIONS_AS_SETTLED (verdicts 1, 6, 11, 12, 15, 16); task build-the-record-as-pieces part 3 (the trace holds the whole record as it stood, the part named, changed or wrong with its why); A35 names (a display title is a field of its own); ruling K (a unit's repos and reference units are fields set by the correcting act); finding RHYTHMS_AS_SETTLED (shaping a rhythm needs the human's yes); ruling on no writer (no `--from`; section 4); replay scenarios 2 and 4; the closed unit `--wrong` rule, the rhythm `--yes`, and the `repos` part are this table's named choices read from the rulings (questions 9, 13, and 27); parts `description` and `details` and the plan line's tick (`--part=plan --line=<N> --set=ticked|unticked`) are brought from the master's answers (master answer smaller; question 23; unit-containers NC11, NC12); part `ref_units` sets a unit's reference units only (cross-pass decision; unit-containers `ref_units`); the wait parts (`on`, `for`, `what`, `read_at`, `finding`, `why`), the finding parts (`reason`, `ruled_out`, `settled_in`, `digests`, `withdrawn_why`), the scope's `dropped_why`, and the rhythm's `use_when`, `activation`, and named `step:<GATE>` are brought from the unit-containers field tables (NC15, NC17, NC19, NC20, NC28; question 16), and every reference-valued part is checked in the core's own decision (master note one; question 20).

#### ctx unit looked

- **Usage**: `ctx unit looked <address>... [--lane=<lane>]`
- **Example**: `ctx unit looked unit#onboarding-week/finding/WELCOME_PACK`
- **Requires**: one or more addresses that carry a corrected-since line (a thing that refers to something corrected and was touched before the correction); says it was looked at and still stands; the line goes.
- **Fills in**: none.
- **Refuses**:
  - address names nothing: `refused: looked: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - no corrected-since line on the address: `refused: looked: <address> has no corrected line to settle; nothing to say` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  looked at <address>: it still stands
    the line on <corrected addresses> goes
  next: carry on
  ```
  pinned (replay scenario 4 step 14):
  ```
  looked at unit#onboarding-week/finding/WELCOME_PACK: it still stands
    the line on unit#team-handbook/finding/HOLIDAY_DAYS, unit#team-handbook/finding/PROBATION goes
  next: carry on
  ```
- **Takes the place of**: none (today no correction line; a new act).
- **Ruling or named choice**: draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW (looked); finding CORRECTIONS_AS_SETTLED verdict 7 (a trace is live only for what refers to the corrected thing and was touched before it; the line goes when the agent changes the thing or says it looked); replay scenario 4 step 14 (step 19's line for a correction from outside is removed with the writer, section 4; the row's Requires excludes the corrected thing itself).

#### ctx unit remove

- **Usage**: `ctx unit remove <address> --why="..." [--lane=<lane>]`
- **Example**: `ctx unit remove unit#team-handbook/note/n7 --why='written twice; n6 says the same'`
- **Requires**: `--why` non-empty; the address of the thing to remove, a note, a wait, a finding, or a gate fact (the container word `gate`); a thing in the wrong unit is removed there with its reason and written in the right one in the same command (a `+` joined write, two acts in one command), today's transfer retired; a scope is dropped (`scope drop`), a unit ended (`unit end`), a unit's own rhythm removed by its own act (`rhythm remove`), a lane ended by its own act (`scope drop` or `scope conclude`), and old entries and journal entries are never removed (an old entry is let go or digested).
- **Fills in**: none.
- **Refuses**:
  - missing why: `refused: remove: reason is required; say why (--why="...")` (`ERR_INVALID_ARGUMENT`).
  - address names nothing: `refused: remove: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - removing a scope, a unit, a unit's own rhythm, or a lane, each of which keeps its own act: `refused: remove: <kind> has its own act (<act>); use that act` (`ERR_INVALID_TRANSITION`), pinned: `refused: remove: a scope has its own act (ctx unit scope drop); use that act`.
  - removing an old entry: `refused: remove: an old entry is never removed; let it go or digest it (ctx unit note let-go, ctx unit finding settle)` (`ERR_INVALID_TRANSITION`); removing a journal entry: `refused: remove: a journal entry is never removed; never rewritten (ctx unit get <address>)` (`ERR_INVALID_TRANSITION`).
- **Answers**:
  ```
  removed <address>: <why>
    its address still answers, removed and why; the name is never used again
  next: carry on
  ```
  pinned (replay scenario 4 step 9):
  ```
  removed unit#team-handbook/note/n7: written twice; n6 says the same
    its address still answers, removed and why; the name is never used again
  next: carry on
  ```
  Pinned two-act move (replay scenario 4 step 8): `ctx unit remove unit#team-handbook/note/n5 --why='belongs to unit onboarding-week' + note add onboarding-week --what='A new laptop has to be ordered two weeks before a person starts' --ref=unit#team-handbook/note/n5`, with both answers:
  ```
  removed unit#team-handbook/note/n5: belongs to unit onboarding-week
    its address still answers, removed and why; the name is never used again
  next: carry on
  noted n1, about no scope
    about no scope it stays in front until a finding digests it or you let it go
  next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan
  2 acts landed as one write
  ```
- **Takes the place of**: none directly (today only task and finding drops existed); remove takes a note, a wait, a finding, or a gate fact; a scope is dropped, a unit ended, a wait let go, a unit's own rhythm removed by `rhythm remove`, and a lane ended by its own act (`scope drop` or `scope conclude`).
- **Ruling or named choice**: draft FOR ANYTHING THAT STATES WHAT IS TRUE NOW (remove); draft FROM OUTSIDE A SCOPE (a thing in the wrong unit is dropped or removed there and begun or written in the right one, two acts in one command; today's transfer retired); finding CORRECTIONS_AS_SETTLED verdict 4 (removing is a traced change and an address always answers); task build-the-record-as-pieces part 4 (a removal is traced with its reason, its address answering removed and why, the name never reused); replay scenario 4 steps 8 and 9; master answer smaller (remove takes a note, a wait, a finding, or a gate fact; a scope is dropped, a unit ended, a unit's rhythm removed by its own act; question 24); cross-pass decision (the fixed removal record holds `removed`, `why`, and `at`).

### 1.6 Reads

#### ctx unit load

- **Usage**: `ctx unit load <unit> [<page>] [--lane=<lane>] [--json]` and the kept refs form `ctx unit load refs <ref_1> ... <ref_N> [<page>]`
- **Example**: `ctx unit load signup-city`
- **Requires**: the unit; optional page number, 1 by default; `--lane` for a child loading its lane (its own records, its brief, the scope it was handed from, and the unit's findings); `--json` answers the load's sections as JSON, the data form the list aliases read and the docs nudge reads the kept JSON scopes in hand through (question 17). The refs form reads the named units alone, read-only, and fires no load hooks (today's form kept, question 36).
- **Fills in**: none.
- **Refuses**:
  - unit names nothing: `refused: load: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - lane names nothing: `refused: load: lane <lane> names nothing in unit <unit>` (`ERR_ENTITY_NOT_FOUND`).
  - a page that is not a positive whole number: `refused: load: page <N> is not a page of unit <unit>; read from 1 (ctx unit load <unit> 1)` (`ERR_INVALID_ARGUMENT`).
- **Answers**:
  - One load for every reader, one content for every reader, paged as today: `ctx unit load <unit> [<page>]`; a page ends only where its budget ends (today's line target and byte budget, about 500 lines or 40KB; question 34), a small unit loads in one call; `load-pre` and `load-post` stay as today, and `load-end` fires after the last page with today's pairs (master answer one; hooks table Q3). Sections in order: the unit's objective and status (`active` or `closed`, the one pair of words stored and shown alike); `next:` the innermost scope in hand's chain (or `no open scope`; the next move is the innermost scope in hand, today's rule kept); `NEW FROM OUTSIDE (shown until you act there)` for what arrived on a wait (a handback, a lane's return, an arrival), the wait saying on whom it was and where what came is read, each line with `read at <address>`; `PART OF <unit> <scope>` for a referenced unit as its scopes' lines and the first line of each finding, every line an address; `IN HAND` each scope in full with objective, criteria, plan lines with ticks, the notes about it, waits about it; `WAITING (one line each)` with each line its next open plan line or its objective; `OPEN WAITS` each open wait whatever it is about, once; `ABOUT NO SCOPE` notes; `FINDINGS` all and whole; `CONCLUDED OR DROPPED (one line each)` outcome or drop reason; `FROM BEFORE THE CHANGE` old entries shown apart (the container word `entry`, today's real address `unit#<unit>/entry/<slug>` with no alias; a lane's old entries are its `journal` container) with a footer naming how many and the read of one whole; `CORRECTED SINCE` a line on whatever refers to something corrected since; `RHYTHM` where the work is in its rhythm with the gates left open, the next gate, and the word in advance.
  - No stale-plan hint in plain ctx (ruling D at A35; the harness asks at its own last act). A note written into a scope from another unit shows as a note about that scope with nothing marking it new; a correction from outside is seen through the corrected-since line on what refers to it (no `NEW FROM OUTSIDE` line for a note or a correction; ruling on no writer, section 4).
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
    ```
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
  - Pinned lane load (replay scenario 3 step 10); the lane's load reads its own records, its brief, the scope it was handed from, and the unit's findings, and a child's finding is a proposal inside the lane the parent settles in the unit (master answer two):
    ```
    lane write-export of unit orders-csv: Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed
      report sections: CHANGED, TESTS
    HANDED FROM export-command: A command export-orders --month=YYYY-MM writing date, number, customer, total
      criteria: make test passes with a fixture month
    FINDINGS
      none
    ```
  - Pinned rhythm section (replay scenario 5 step 10):
    ```
    RHYTHM
      the unit takes ship: closed FREEZE, DEVICES, NOTES; skipped none
        left open before where the work is: ACCESS
        next gate: ACCESS: a screen reader reads the tide chart (agent)
      word in advance g1: sign off and submit without me, skip a gate if you must
    ```
  - Pinned new-from-outside arrival (replay scenario 3 step 21 adapted, no writer field; the wait says on whom it was and where it is read):
    ```
    NEW FROM OUTSIDE (shown until you act there)
      orders-export: handback on w1 (on unit orders-csv), 2026-12-16 09:10: export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a
        read at unit#orders-csv
    ```
- **Takes the place of**: `ctx unit load` (today's paged load and its refs form answer as this one) and `ctx unit board` (ruling F: board answers as the load).
- **Ruling or named choice**: draft READS; master answer one (the load keeps its pages as today, `ctx unit load <unit> [<page>]`, a page ending only where its budget ends, the new sections in the draft's order, a lane's load likewise; load-end after the last page with today's pairs; load-pre and load-post stay as today); master answer two (what a child writes inside its lane is a record inside the lane; a lane's load reads its own records, its brief, the scope it was handed from, and the unit's findings); ruling D at A35; ruling M (an old entry shows as one line apart with a footer naming how many and the read of one whole; keys under a unit that fit no declaration are skipped with one counted line naming the sweep's dry run; the load lists by container; a wait shows once); ruling on no writer (section 4); finding RECORD_LOAD_AND_WINDOW_FLOOR; replay scenarios 1, 3, 5, 6; ruling K; question 17 (`--json`), question 34 (footer wording and page budget), question 36 (the refs form).

#### ctx unit get

- **Usage**: `ctx unit get <address>... [--json]`
- **Example**: `ctx unit get unit#invoice-numbers/finding/INVOICE_NUMBER unit#invoice-numbers/finding/COUNTER_LOCK`
- **Requires**: one or more addresses, read in one command (a command costing the agent a round trip to the model, draft item 8); old addresses keep answering (renamed names through the one renaming rule); the old path form `<unit>/<kind>/<id>` is accepted as an alias of the address form, with `task` translated to `scope`, `entry` kept, and the other kind words kept (named choice, question 18); `--json` stays where today's verb has it and prints the entity or entities as JSON as today, under the address form and under the old path form alike (master answer smaller; question 17).
- **Fills in**: none.
- **Refuses**:
  - an address names nothing: `refused: get: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - a removed thing: answers removed and why (draft: an address always answers; the answer names its status and why, not a refusal).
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
- **Takes the place of**: `ctx unit get` (today's path form `<unit>/<kind>/<id>` accepted and answering as the address form), `ctx unit finding show`, `ctx unit task show`, `ctx unit entry show`, `ctx lane show`.
- **Ruling or named choice**: draft READS (get of one address or of several in one command); task build-the-record-as-pieces part 6 (old addresses answering beside the new; one renaming rule; no pointer rewritten); replay scenario 2 step 25, scenario 3 step 22; master answer smaller (`--json` stays where today's verb has it); old path form accepted as alias: named choice (question 18).

#### ctx unit history

- **Usage**: `ctx unit history <address>`
- **Example**: `ctx unit history unit#team-handbook/finding/HOLIDAY_DAYS`
- **Requires**: an address; reads the traces of the thing in place (no trace for a write leaving the bytes equal).
- **Fills in**: none.
- **Refuses**: address names nothing: `refused: history: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
- **Answers**:
  ```
  history of <address>
    <time> <part|change>, <changed: ...|it was wrong: ...>; before: <text>
  ```
  pinned (replay scenario 4 step 20):
  ```
  history of unit#team-handbook/finding/HOLIDAY_DAYS
    2026-12-17 14:40 part statement, it was wrong: the contract says 26 days; 25 was misread; before: Each person has 25 days of paid leave a year
    2026-12-17 14:42 part statement, it was wrong: the earlier correction read the draft contract; the signed contract says 25; before: Each person has 26 days of paid leave a year
  ```
- **Takes the place of**: none (today no verb reads a thing's traces).
- **Ruling or named choice**: draft READS (history of one thing); task build-the-record-as-pieces part 4 (a trace named by the record's name and the version it replaced, holding the whole record as it stood); finding CORRECTIONS_AS_SETTLED (trials of corrections stay readable); replay scenario 4 step 20, scenario 6 step 16; cross-pass decisions (the trace scope is the full record name, the caller is one line field `kind:id` omitted when unsaid, the fingerprint is bare 64 lowercase hex, and the stored form is table 3's record grammar with JSON a view).

#### ctx unit refers

- **Usage**: `ctx unit refers <address> [--all] [--json]`
- **Example**: `ctx unit refers unit#team-handbook/finding/HOLIDAY_DAYS`
- **Requires**: an address; reads what refers to it: every REF or REFS line naming it; for a unit's own address `unit#<unit>` it reads every ref into that unit and every unit whose reference units name it (today's unit target); the active units by default and `--all` every unit closed included (today's refs-to flag kept); `--json` prints the rows as JSON as today (master answer smaller; question 17). The unit address, `--all`, and the no-referrer refusal are this table's named choices read from today's refs-to (question 36).
- **Fills in**: none.
- **Refuses**:
  - address names nothing: `refused: refers: <address> names nothing; check the address` (`ERR_ENTITY_NOT_FOUND`).
  - nothing refers to the address (today's refs-to never returned an empty success): `refused: refers: nothing refers to <address>; check the address or read it whole (ctx unit get <address>)` (`ERR_ENTITY_NOT_FOUND`).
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
- **Ruling or named choice**: draft READS (what refers to a thing); replay scenario 4 step 21; master answer smaller (`--json` stays where today's verb has it); named choices question 17 and question 36 (unit address and `--all` today's meanings; no-referrer refusal).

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
  Every kind: `unit begun` with the objective; `unit ended` with the outcome; `unit reopened` with changed or wrong and why; `scope <name> begun` (with ` for later` where waiting) with the objective; `scope <name> turned to` (no text); `scope <name> parked` (no text); `scope <name> concluded` with the outcome; `scope <name> dropped` with the why; `scope <name> reopened` with changed or wrong and why; `plan of <scope>: added <lines>`; `plan of <scope>: ticked <lines>`; `note <id>` with the text; `note <id> let go` with the why; `wait <id> on <on>` with for what; `wait <id> arrived` with what came; `wait <id> let go` with the why; `finding <NAME> settled` with the statement; `finding <NAME> replaces <old>[, <old>]` with the statement; `finding <NAME> withdrawn` with the why; `corrected <address>, part <part>, <changed|wrong>: <why>`.
  pinned (replay scenario 2 step 24):
  ```
  events of invoice-numbers in order of time:
    2026-12-15 10:02 unit begun: Ledgerly gives invoice numbers that restart each year and have no gaps
    2026-12-15 10:04 scope numbering-scheme begun: Settle how an invoice number is formed and when it is given
    2026-12-15 10:06 note n1: The number should show the year, like 2026-0001
    2026-12-15 10:08 note n2: Today a draft takes the next number when it is created; deleting a draft leaves a gap
    2026-12-15 10:10 scope when-a-number-is-given begun: Decide whether a number is given at draft or at sending
    2026-12-15 10:12 finding NUMBER_AT_SENDING settled: A draft has no number; an invoice takes the next number when it is sent
    2026-12-15 10:14 scope when-a-number-is-given concluded: Numbers are given at sending; drafts carry none
    2026-12-15 10:16 finding YEAR_PREFIX settled: The number is YEAR-NNNN and the counter restarts at 1 each January
    2026-12-15 10:18 finding COUNTER_LOCK settled: The counter is read and raised under a row lock in the database
    2026-12-15 10:20 scope old-invoices begun for later: Decide what happens to the 2025 invoices already issued
    2026-12-15 10:22 note n3: Selin may need the 2025 numbers unchanged, they are in filed returns
    2026-12-15 10:24 wait w1 on Selin: whether issued 2025 numbers may change
    2026-12-15 10:26 plan of numbering-scheme: added write the counter and its test
    2026-12-15 10:30 finding COUNTER_LOCK withdrawn: settled too early: Ledgerly writes through one SQLite connection, so two sends cannot interleave
    2026-12-15 10:32 wait w1 arrived: Selin: issued numbers never change; the 2025 invoices keep their numbers
    2026-12-15 10:34 scope old-invoices concluded: Nothing is renumbered: 2025 invoices keep their numbers and 2026 starts at 1
    2026-12-15 10:36 scope credit-notes begun: Decide whether credit notes share the invoice counter
    2026-12-15 10:38 scope credit-notes parked
    2026-12-15 10:40 finding INVOICE_NUMBER replaces YEAR_PREFIX, NUMBER_AT_SENDING: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January
    2026-12-15 10:44 corrected unit#invoice-numbers/scope/credit-notes, part part_of, changed: the human wants invoices finished first; credit notes are a question of their own
    2026-12-15 10:46 plan of numbering-scheme: ticked write the counter and its test
    2026-12-15 10:46 scope numbering-scheme concluded: Numbers are given at sending as YEAR/NNNN; commit 91be0d2
  ```
- **Takes the place of**: none (today's journal in order had no verb; `ctx unit entry list` is the closest).
- **Ruling or named choice**: draft READS (the events of a unit in order of time); finding JOURNAL_BECOMES_NOTES_AND_WAITS point 3 (the events of a unit in order of time are a reading put together when asked); replay scenario 2 step 24, scenario 7 step 22.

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
  Labels (every label is bracketed): `[in front]`, `[stands]`, `[no longer stands: <reason>]`, `[old entry, in front]`, `[old entry, digested by finding <NAME>]`, `[concluded]`, `[dropped]`; a removed thing is never found by a search and no removed label prints (finding CORRECTIONS_AS_SETTLED as ruled at A35); what is stored and no longer stands is labelled.
  pinned (replay scenario 4 step 22, with the master answer's spelling `ctx unit search calendar --unit=team-handbook`; n7 was removed, so it is not found and no removed label prints):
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
- **Ruling or named choice**: draft READS (search, which labels what no longer stands); finding CORRECTIONS_AS_SETTLED as ruled at A35 (search labels what is stored and never a removed thing); task build-the-record-as-pieces part 6 (old addresses and the one renaming rule); replay scenario 4 step 22, scenario 6 step 7; master answer smaller (today's spelling stays the one spelling, the query first with `--unit`, no second form; `--json` stays); the flags' fate is question 16, the machine form question 17.

#### ctx unit check

- **Usage**: `ctx unit check <unit> [<container>]`
- **Example**: `ctx unit check garden-sensors`
- **Requires**: the unit; optional container name (a declared container of the unit module); checks each record against its declaration (fields, moves, kinds, the rules the declaration states).
- **Fills in**: none.
- **Refuses**:
  - unit names nothing: `refused: check: unit <unit> names nothing; check the name (ctx unit list)` (`ERR_ENTITY_NOT_FOUND`).
  - container name not declared: `refused: check: notes is not a declared container; see the declarations (ctx unit check garden-sensors)` (`ERR_INVALID_ARGUMENT`), pinned with `ctx unit check garden-sensors notes`.
  - a record breaking its declaration (the check prints each break, rc 1): `unit <unit>: <N> records break their declarations` and one line each naming address and rule, pinned: `refused: check: unit#garden-sensors/scope/calibrate: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)` (`ERR_INVALID_ARGUMENT`; question 15: reuse the four codes, and a declaration break reports `ERR_INVALID_ARGUMENT` until the contract's check code lands in step three).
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
- **Answers**: each unit on one line with its next move as today (`--all` closed ones included, `--repo` the units touching the repo); pinned: `ctx unit list` prints each active unit with its next move, today's shape; no new spelling.
- **Takes the place of**: none (kept read).
- **Ruling or named choice**: ruling K ("a read lists the units with each next move as today"); question 19.

#### ctx unit diagnose

- **Usage**: `ctx unit diagnose [--leftovers] [--json]`
- **Example**: `ctx unit diagnose --leftovers`
- **Requires**: optional `--leftovers` (the leftovers probe) and `--json` (machine output), as today.
- **Fills in**: none.
- **Refuses**: as today; a storage or driver failure exits 2 with today's line.
- **Answers**: configuration, storage driver, and storage health as today; the leftovers probe knows the reserved areas (it skips the declaration and trace areas and counts no reserved key as a leftover), and where its wording speaks of documents it reads records (task build-the-record-as-pieces part 9; ruling G); pinned: `ctx unit diagnose --json` prints today's one compact object; `ctx unit diagnose --leftovers` counts every leftover key outside the reserved areas and names the sweep's dry run; `ctx unit diagnose` prints configuration, storage driver, and storage health as today.
- **Takes the place of**: none (kept diagnostics).
- **Ruling or named choice**: ruling G; task build-the-record-as-pieces part 9; question 19.

#### ctx unit migrate

- **Usage**: `ctx unit migrate --sweep [--dry-run] [--delete] <unit> [<unit>...]` and `ctx unit migrate --sweep [--dry-run] [--delete] --all`
- **Example**: `ctx unit migrate --sweep --dry-run garden-sensors`
- **Requires**: `--sweep` with at least one unit or `--all`; optional `--dry-run` (names what would move, writes nothing) and `--delete` (deletes rather than moves into a backup), as today.
- **Fills in**: none.
- **Refuses**: as today; a storage failure exits 2; a sweep that writes is run only on the human's word in the session (sweep consent).
- **Answers**: today's sweep lines, the dry run naming every leftover key it would move and writing nothing, the run moving or deleting them; the sweep knows the reserved areas and skips them (declarations and traces are never leftovers), and its wording about documents changes to records (task build-the-record-as-pieces part 9; ruling G); pinned: `ctx unit migrate --sweep --dry-run garden-sensors` prints the dry-run sweep lines naming the leftovers, and `ctx unit migrate --sweep --dry-run --all` prints the same for every unit.
- **Takes the place of**: none (kept sweep; `ctx migrate` the whole migration is in 2.3).
- **Ruling or named choice**: ruling G; task build-the-record-as-pieces part 9; question 19.

These are not new verbs: each row is today's verb answering as itself, and the migrate row keeps both of today's usage lines (the per-unit form and `--all`).

## 2 TODAY VERBS

Rule: under finding MODE_IS_THE_AGENTS_FACE_OF_THE_RECORD and the A35 names ruling, today's verbs answer as quiet aliases naming the new verb until the stable version (an alias runs the new verb and prints its answer, no warning line), except the verbs with no new verb whose answers ruling F fixes. One rule for every alias (master answer three): it runs with what the old verb took; a fact the new act requires and the old verb never took, changed or wrong, a why, a reason, a criterion shown met, is recorded as not said, never invented and never refused; the new verbs themselves go on requiring it. Every verb of `ctx help --all` and the module help tables is accounted for below, the bare group verbs `ctx unit entry`, `ctx unit finding`, and `ctx unit task` included.

### 2.1 `ctx unit`: top-level verbs and the entry, finding, and task sub-verbs

| Today verb | Answer | Example invocation and pinned answer |
|---|---|---|
| `ctx unit audit <slug>` | No new verb; rc 0, one line saying it is gone and why. | `ctx unit audit signup-city` prints one line: `ctx unit audit is gone: checks live at the command that can put a thing right, and the unit audit is no more; carry on (ctx unit check signup-city)` (rc 0). |
| `ctx unit board <slug>` | Answers as the load (ruling F): the same text as the load's page 1, continuing in its pages. | `ctx unit board signup-city` prints the same text as `ctx unit load signup-city` page 1 (pinned in 1.6 load; rc 0). |
| `ctx unit bootstrap <slug> "<objective>" [<repos>]` | Quiet alias of `ctx unit begin`; the old repos argument is carried at birth into the unit's repos field as a compatibility fill, and repos later change only through `ctx unit correct --part=repos --set="<repos>"` (cross-pass decision; question 27). | `ctx unit bootstrap signup-city "The welcome mail greets a reader with the city typed on the signup form"` prints the begin answer pinned in 1.1. |
| `ctx unit close <slug>` | Answers as a unit's end, refusing without an outcome (ruling F). Today's close takes no outcome flag, so every old close call refuses; the successful form is `ctx unit end <unit> --outcome="..."`. | `ctx unit close signup-city` prints `refused: end: unit signup-city has no outcome; say what the unit ended with (--outcome="...")` (`ERR_INVALID_ARGUMENT`, rc 1). |
| `ctx unit diagnose [--leftovers] [--json]` | Unchanged, answers as today (kept diagnostics; ruling G changes the sweep's wording and the leftovers probe knows the reserved areas). | `ctx unit diagnose --leftovers` prints configuration, storage driver, health, and the leftover count as today; `ctx unit diagnose --json` the one compact object. |
| `ctx unit entry <subcommand> <unit> [args...]` | Bare group verb; prints its subverb table (show, list, closure) as today; its three subverbs are the rows below. | `ctx unit entry` prints `usage: ctx unit entry <subcommand> <unit> [args...]` and `subcommands: show, list, closure` (rc 0). |
| `ctx unit entry show <unit> <slug>` | Quiet alias of `ctx unit get <unit#<unit>/entry/<slug>>`; `--json` passes through and prints the entry as JSON as today (master answer smaller; question 17). | `ctx unit entry show garden-sensors 2026-10-02-boot-a1` prints the old entry as `ctx unit get` prints it; with `--json` the entity as JSON. |
| `ctx unit entry list <unit> [--anchor=A<N>] [--group=...] [--json]` | Quiet alias of `ctx unit load <unit>` reading its `FROM BEFORE THE CHANGE` block; `--anchor=A<N>` keeps old entries whose carried `period` field is that anchor, `--group=<token>` keeps old entries whose carried `group` matches, and `--json` prints the matching old entries as JSON as today (question 36). | `ctx unit entry list garden-sensors --anchor=A1` prints the old entry `2026-10-02-boot-a1 [boot]: Boot at A1: unit begun, wire-sensors first` (the load's old-entries line, pinned in 1.6 load); `--json` the same entries as JSON. |
| `ctx unit entry closure <unit> <slug>` | Quiet alias of `ctx unit get <unit#<unit>/entry/<slug>>` (the entry's status line says in front, digested, or left); `--json` passes through as today (master answer smaller; question 17). | `ctx unit entry closure garden-sensors 2026-10-09-handoff-a2` prints the entry's status as `ctx unit get` prints it; with `--json` the entity as JSON. |
| `ctx unit finding <subcommand> <unit> [args...]` | Bare group verb; prints its subverb table (add, show, update, supersede, drop, list) as today; its subverbs are the rows below. | `ctx unit finding` prints `usage: ctx unit finding <subcommand> <unit> [args...]` and `subcommands: add, show, update, supersede, drop, list` (rc 0). |
| `ctx unit finding add <unit> <NAME> --summary="..." [--ref=...]... [--supersedes=...]` | Quiet alias of `ctx unit finding settle` (`--summary` becomes `--statement`, `--ref` passes through), or of `ctx unit finding replace` when `--supersedes=<old>` names one (`--replaces=<old>`, statement from `--summary`); the old verb took no reason, so the reason is recorded as not said, never invented and never refused (master answer three; question 33). | `ctx unit finding add signup-city CITY_OPTIONAL --summary='City stays optional on the signup form'` prints `settled CITY_OPTIONAL: City stays optional on the signup form` / `settled in find-the-drop (filled in: the scope in hand)` / `next: carry on; a later finding that changes this one replaces it (ctx unit finding replace)`; with `--supersedes=YEAR_PREFIX` the same call prints the replace shape `settled CITY_OPTIONAL, replacing YEAR_PREFIX: City stays optional on the signup form` / `settled in find-the-drop (filled in: the scope in hand)` / `the replaced ones are reachable at their addresses and no longer loaded` / `next: carry on`. |
| `ctx unit finding show <unit> <NAME>` | Quiet alias of `ctx unit get <unit#<unit>/finding/<NAME>>`; `--json` passes through as today (master answer smaller; question 17). | `ctx unit finding show team-handbook HOLIDAY_DAYS` prints the finding as `ctx unit get` prints it (pinned in 1.6 get); with `--json` the entity as JSON. |
| `ctx unit finding update <unit> <NAME> [--summary="..."] [--ref=...]...` | Quiet alias of `ctx unit correct <unit#<unit>/finding/<NAME>>`: `--summary` goes to `--part=statement --set="..."`, `--ref` goes to `--part=refs --set=...`; the old verb took no changed or wrong, recorded as not said (master answer three; question 33); given together the parts land as one command of two acts joined by `+` (question 36). | `ctx unit finding update team-handbook HOLIDAY_DAYS --summary='Each person has 26 days of paid leave a year'` prints `corrected unit#team-handbook/finding/HOLIDAY_DAYS, part statement: not said` / `before: Each person has 25 days of paid leave a year` / `now: Each person has 26 days of paid leave a year` / `the trace keeps the whole piece as it stood` / `what refers to it: unit#onboarding-week/finding/WELCOME_PACK` / `next: look at each; change it or say it still stands (ctx unit looked unit#onboarding-week/finding/WELCOME_PACK)`. |
| `ctx unit finding supersede <unit> <old> <new> --summary="..." [--ref=...]...` | Quiet alias of `ctx unit finding replace`: `--replaces=<old>`, statement from `--summary`, `--ref` passes through; the old verb took no reason, recorded as not said (master answer three; question 33). | `ctx unit finding supersede invoice-numbers YEAR_PREFIX INVOICE_NUMBER --summary='An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January'` prints `settled INVOICE_NUMBER, replacing YEAR_PREFIX: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January` / `settled in numbering-scheme (filled in: the scope in hand)` / `the replaced ones are reachable at their addresses and no longer loaded` / `next: carry on`. |
| `ctx unit finding drop <unit> <NAME>` | Quiet alias of `ctx unit finding withdraw`; the old verb took no `--why`, so the why is recorded as not said, never invented and never refused (master answer three; question 33); the address still answers and why. | `ctx unit finding drop team-handbook REMOTE_FRIDAYS` prints `withdrew REMOTE_FRIDAYS: not said` / `its address still answers, withdrawn and why` / `what it digested comes back in front: n4, about no scope` / `next: carry on`. |
| `ctx unit finding list <unit> [--active-only] [--json]` | Quiet alias of `ctx unit load <unit>` (its `FINDINGS` block lists findings all and whole and already leaves out superseded findings); `--active-only` is accepted and reads that same block, and `--json` prints the findings as JSON as today, the data the docs nudge can read (master answer smaller; question 17, question 36). | `ctx unit finding list team-handbook` prints the load's FINDINGS block; `ctx unit finding list team-handbook --json` prints the same findings as JSON. |
| `ctx unit get <unit>/<kind>/<id> [--json]` | Same verb, new address form: the old path form is accepted and answers as `ctx unit get <address>`, task translated to scope and entry kept (question 18); `--json` stays and prints the entity or entities as JSON as today under either form (master answer smaller; question 17). | `ctx unit get signup-city/task/find-the-drop` prints the scope as `ctx unit get unit#signup-city/scope/find-the-drop`; `ctx unit get signup-city/task/find-the-drop --json` prints the same scope as JSON. |
| `ctx unit list [--active\|--all] [--repo=<repo>]` | Kept read, answers as today (ruling K). | `ctx unit list` prints each active unit with its next move. |
| `ctx unit load <slug> [<page>]` / `ctx unit load refs <refs...> [<page>]` | Same verb, paged load as today: one content for every reader, `ctx unit load <unit> [<page>]`; the page operand is the page again and the refs form stays today's read-only referenced-unit read (master answer one; question 36). | `ctx unit load signup-city` prints page 1 of the load pinned in 1.6; `ctx unit load signup-city 2` prints page 2. |
| `ctx unit migrate --sweep ...` | Unchanged sweep verb, answers as today (reserved area known and skipped; wording documents to records in the build); both today usage lines stay, the per-unit form and `--all` (question 19). | `ctx unit migrate --sweep --dry-run signup-city` prints the dry-run sweep lines; `ctx unit migrate --sweep --dry-run --all` the same for every unit. |
| `ctx unit objective <slug> "<objective>"` | Quiet alias of `ctx unit correct <unit> --part=objective --set="<objective>"`; the old verb took no changed or wrong, recorded as not said (master answer three; question 33). | `ctx unit objective team-handbook "A team handbook for freelancers too"` prints `corrected unit#team-handbook, part objective: not said` / `before: A team handbook the studio can hand every new person` / `now: A team handbook for freelancers too` / `the trace keeps the whole piece as it stood` / `next: carry on`. |
| `ctx unit record <unit> --what="..." [...]` | Answers as a note about no scope (ruling F): quiet alias of `ctx unit note add <unit> --what="..." --about=none`; `--ref` passes through as note add's `--ref`; every other old flag refuses in one shape naming its new act: `--thread` names `ctx unit wait on`, `--closes` names `ctx unit note let-go` or `ctx unit finding settle --digests`, `--rhythm` names `ctx unit gate close`, `--group` is gone (a scope is the topic now, `ctx unit note add --about=<scope>`), `--knowledge` names `ctx unit finding settle`, `--supersedes` names `ctx unit finding replace`, and `--slug` is gone (notes mint their ids, `ctx unit note add`); pinned refusal: `refused: record: --thread is gone; open a wait instead (ctx unit wait on <unit> --on=<whom> --for=<what> --about=<scope>)` (`ERR_INVALID_ARGUMENT`). | `ctx unit record signup-city --what='The form posts city'` prints the note add answer pinned in 1.2: `noted n1, about no scope` / `about no scope it stays in front until a finding digests it or you let it go` / `next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan`. |
| `ctx unit refresh <slug>` | No new verb; rc 0, one line saying it is gone and why. | `ctx unit refresh signup-city` prints one line: `ctx unit refresh is gone: no refresh sweep; a conclusion's answer is the last look and the plan is tidied before a context ends; carry on (ctx unit load signup-city)` (rc 0). |
| `ctx unit refs <slug> [<unit> ...]` | Quiet alias of `ctx unit correct <unit> --part=ref_units --set="<units>"`, each unit name as its `unit#<unit>` address: `correct` on part `ref_units` only sets a unit's reference units (cross-pass decision; unit-containers `ref_units`); zero units clears with `--set=none` (named choice, question 36); the old verb took no changed or wrong, recorded as not said (master answer three; question 33; ruling K: repos and reference units are fields set by the correcting act). | `ctx unit refs signup-city other-unit` prints `corrected unit#signup-city, part ref_units: not said` / `before: none` / `now: unit#other-unit` / `the trace keeps the whole piece as it stood` / `next: carry on`; `ctx unit refs signup-city` clears the list with `--set=none`. |
| `ctx unit refs-to <unit>\|<full address> [--all] [--json]` | Quiet alias of `ctx unit refers`: a unit slug target is its `unit#<unit>` address; `--all` and `--json` pass through as today, `--all` reading every unit closed included and `--json` printing the rows as JSON (master answer smaller; question 17, question 36). | `ctx unit refs-to unit#team-handbook/finding/HOLIDAY_DAYS` prints `what refers to unit#team-handbook/finding/HOLIDAY_DAYS:` and `  unit#onboarding-week/finding/WELCOME_PACK` (pinned in 1.6 refers); `ctx unit refs-to my-unit --all` prints the referrers of `unit#my-unit` across every unit. |
| `ctx unit reopen <slug>` | Same verb; the old call with no reason is accepted, the change recorded as not said (never refused, master answer three; question 33), while the new verb requires `--changed` or `--wrong`. | `ctx unit reopen garden-sensors` prints `reopened unit garden-sensors: not said` / `its end stays in its history` / `next: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen`; the new call with `--changed` prints the answer pinned in 1.1. |
| `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]` | Same verb, same spelling and flags: the query first with `--unit`, `--all`, `--type`, `--mode`, `--limit`, and `--json` as today; no second form (master answer smaller; question 16, question 17); the new search labels what no longer stands and never finds a removed thing. | `ctx unit search calendar --unit=team-handbook` prints the search answer pinned in 1.6. |
| `ctx unit stamp <slug>` | No new verb; rc 0, one line saying it is gone and why. | `ctx unit stamp signup-city` prints one line: `ctx unit stamp is gone: periods leave the record; nothing is stamped, carry on (ctx unit load signup-city)` (rc 0). |
| `ctx unit task <subcommand> <unit> [args...]` | Bare group verb; prints its subverb table (add, update, start, complete, reopen, drop, list, show) as today; its subverbs are the rows below. | `ctx unit task` prints `usage: ctx unit task <subcommand> <unit> [args...]` and `subcommands: add, update, start, complete, reopen, drop, list, show` (rc 0). |
| `ctx unit task add <unit> <slug> --objective="..." [--desc="..."] [--criteria="..."] [--details="..."] [--refs="a,b"]` | Quiet alias of `ctx unit scope begin`: `--objective`, `--criteria`, and each `--refs` address as `--ref`; `--desc` and `--details` land as `ctx unit correct <unit#<unit>/scope/<slug>> --part=description\|details --set="..."` with the change recorded as not said, in the same command when given with the begin (joined by `+`); the old verb took no changed or wrong (master answer three; question 33, question 36). | `ctx unit task add signup-city find-the-drop --objective='Find where the city is lost between the form and the welcome mail' --criteria='make test passes with a fixture month'` prints the scope begin answer pinned in 1.1. |
| `ctx unit task update <unit> <slug> [--objective="..."] [--desc="..."] [--criteria="..."] [--details="..."] [--refs="a,b"]` | Quiet alias of `ctx unit correct <unit#<unit>/scope/<slug>>`: `--objective` to `--part=objective`, `--desc` to `--part=description`, `--criteria` to `--part=criteria`, `--details` to `--part=details`, `--refs` to `--part=refs`; the change is recorded as not said; several parts given together land as one command of acts joined by `+` (master answer three; question 33, question 36). | `ctx unit task update team-handbook leave-policy --objective='Write the leave section for freelancers too'` prints `corrected unit#team-handbook/scope/leave-policy, part objective: not said` / `before: Write the leave section` / `now: Write the leave section for freelancers too` / `the trace keeps the whole piece as it stood` / `next: carry on`. |
| `ctx unit task start <unit> <slug>` | Quiet alias of `ctx unit scope turn-to <unit> <slug>`. | `ctx unit task start garden-sensors solar-power` prints the turn-to answer pinned in 1.1: `solar-power is in hand: Run the board on a small solar panel` / `chain: the unit > solar-power` / `next: work in it`. |
| `ctx unit task complete <unit> <slug> --evidence="..."` | Quiet alias of `ctx unit scope conclude <unit> <slug> --outcome="<evidence>"`; where the scope has criteria and the old call named no `--met`, the criteria shown met is recorded as not said, never refused (master answer three; question 33). | `ctx unit task complete signup-city find-the-drop --evidence='The handler copies city into the contact'` prints `concluded find-the-drop (filled in: the scope in hand): The handler copies city into the contact` / `notes that leave the front with it, lost to later agents unless carried in the outcome or a finding:` / `  n1: The form posts city, but the subscribe handler copies only name and email into the contact` / `findings settled in it: CITY_OPTIONAL` / `next: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)`. |
| `ctx unit task reopen <unit> <slug>` | Quiet alias of `ctx unit scope park` for a task in progress (scope in hand) and of `ctx unit scope reopen` for a done task (scope concluded), the change recorded as not said; a to-do task (waiting scope) refuses as scope reopen refuses a waiting scope (master answer three; question 33, question 36). | `ctx unit task reopen garden-sensors calibrate` prints `parked calibrate: it is waiting again, not finished` / `its line will read: Calibrate both sensors against dry and soaked soil` / `next: carry on in what is in hand`; `ctx unit task reopen signup-city find-the-drop` prints `reopened find-the-drop: not said` / `it is in hand; its outcome stays in its history` / `next: work in it`; `ctx unit task reopen signup-city unsubscribe-name` prints `refused: scope reopen: unsubscribe-name is waiting; only a concluded or dropped scope reopens` (`ERR_INVALID_TRANSITION`). |
| `ctx unit task drop <unit> <slug> [--reason="..."]` | Quiet alias of `ctx unit scope drop`: `--reason` becomes `--why`, recorded as not said when omitted (master answer three; question 33); the new act allows a scope in hand where today's task drop refused one (question 36). | `ctx unit task drop signup-city unsubscribe-name --reason='the human files it later'` prints the drop answer pinned in 1.1: `dropped scope unsubscribe-name: the human files it later` / `its address still answers, dropped and why` / `next: carry on in what is in hand`; without `--reason` the first line reads `dropped scope unsubscribe-name: not said`. |
| `ctx unit task list <unit> [--status=todo\|progress\|done\|all] [--json]` | Quiet alias of `ctx unit load <unit>` (its `IN HAND`, `WAITING`, and `CONCLUDED OR DROPPED` scope lines): `--status=todo` keeps waiting scopes, `progress` in hand, `done` concluded, and `all` every scope dropped included; `--json` prints the scopes as JSON as today; `ctx unit task list <unit> --status=progress --json` is the kept JSON read the docs nudge calls for the scopes in hand, parsing no printed text (master answer smaller; question 17, question 36). | `ctx unit task list garden-sensors` prints the load's scope lines; `ctx unit task list garden-sensors --status=progress --json` prints the scopes in hand as JSON. |
| `ctx unit task show <unit> <slug>` | Quiet alias of `ctx unit get <unit#<unit>/scope/<slug>>`; `--json` passes through as today, printing the scope record as JSON (master answer smaller; question 17). | `ctx unit task show garden-sensors calibrate` prints the scope as `ctx unit get` prints it; with `--json` the scope record as JSON. |
| `ctx unit transfer <source> <target> [...]` | Refuses naming the two acts that replace it (ruling F): `ctx unit remove` in the wrong unit and writing it in the right one (`ctx unit note add`, `ctx unit scope begin`, `ctx unit finding settle`), two acts in one command. | `ctx unit transfer signup-city onboarding-week --task=find-the-drop` prints one line: `refused: transfer is retired; remove the thing in the wrong unit (ctx unit remove) and write it in the right one (ctx unit note add, ctx unit scope begin, ctx unit finding settle) in one command (+), or leave it where it is` (`ERR_INVALID_ARGUMENT`). |

### 2.2 `ctx lane` and `ctx rhythm`: quiet aliases

Ruling L: `ctx lane` and `ctx rhythm` stay as quiet aliases (BUILDER question 15), naming the new verbs they alias until the stable version. Their records are pieces now (a lane one record with its recipe and report as fields and its entries inside; a unit's own rhythm a record, while the workspace's and extensions' rhythms stay files read as today).

| Today verb | Answer | Example invocation and pinned answer |
|---|---|---|
| `ctx lane create <unit> <lane> ...` | Quiet alias of `ctx unit lane delegate`; all brief parameters map to delegate's, `--replace` included, and it prints delegate's answer and the three-line dispatch prompt. | `ctx lane create orders-csv write-export --goal='Write export-orders: read the month s orders, write the CSV, a test with a fixture month; report what you changed' --branch='the workspace checkout on main at ea1054c2' --writes='cmd/export_orders.go, store/orders.go, export_orders_test.go; commit on the lane branch' --scope='write export-orders and its fixture test; done when make test passes' --report='CHANGED :: cmd/export_orders.go, store/orders.go, export_orders_test.go' --report='TESTS :: make test: 208 passed'` prints the delegate answer pinned in 1.3 and the dispatch prompt; `--replace` rewrites an unstarted lane's recipe with delegate's refusal shapes. |
| `ctx lane record <unit> <lane> --what=... [--ref=...]... [--slug=...] [--thread=...]` | Quiet alias of `ctx unit note add <unit> --lane=<lane> --what="..." --about=<lane>`: what the child records lands as a note inside the lane's nested `note` container (`<unit>/lane/<lane>/note/<id>`; no record carries a lane field; the lane's migrated old entries sit in its `journal` container at `<unit>/lane/<lane>/journal/<slug>`, never rewritten; master answer two); `--ref` passes through as note add's `--ref`; `--slug` refuses naming the generated note ids (`refused: lane record: --slug is gone; a note in a lane mints its id (ctx unit note add)`, `ERR_INVALID_ARGUMENT`) and `--thread` refuses naming `ctx unit wait on` (`refused: lane record: --thread is gone; open a wait (ctx unit wait on <unit> --on=<whom> --for=<what> --about=<lane>)`, `ERR_INVALID_ARGUMENT`) (question 35). | `ctx lane record orders-csv write-export --what='Order totals are stored in cents as integers; the CSV has to convert'` prints the note add answer pinned in 1.2: `noted n1, about write-export` / `it leaves the front when the lane write-export concludes` / `next: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan`. |
| `ctx lane report <unit> <lane> [--body="..." \| stdin] [--json]` | View (no `--body`, terminal stdin, or `--json`): quiet alias of `ctx unit get <unit#<unit>/lane/<lane>/report> [--json]` (its sections as labelled parts; `--json` prints them as JSON as today). Write (`--body` or stdin): the act of its own `ctx unit lane report <unit> <lane>` (text on standard input in today's section grammar, one section or the whole; `--body` maps its value as the body text written through that act); a later change of a section is a correction (`ctx unit correct ... --part=report/<SECTION> ...`); the lane's conclude carries no report text and checks only that every section its recipe names is there and not empty (master answer four; question 7, question 14, question 35). | `ctx lane report orders-csv write-export` prints the report parts as `ctx unit get` prints them; `ctx lane report orders-csv write-export < report.txt` writes it and prints the lane report act's answer pinned in 1.3; `ctx lane report orders-csv write-export --json` prints the report as JSON. |
| `ctx lane show <unit> <lane> [recipe\|journal\|report] [--json]` | Quiet alias of `ctx unit get <unit#<unit>/lane/<lane>>[/<recipe\|journal\|report>] [--json]`; with no artifact argument it defaults to `report` as today, not the lane record, and `--json` passes through as today (master answer smaller; question 17). | `ctx lane show orders-csv write-export` prints the report part as `ctx unit get` prints it (the default report); `ctx lane show orders-csv write-export recipe` prints the recipe part; `--json` the JSON form as today. |
| `ctx rhythm list` | Quiet alias of today's read: lists the workspace's, extension's, and builtin rhythms as today (one line each `<name> \| <origin> \| use when: <trigger> \| activation: <propose\|auto>`, then the select line); a unit's own rhythm is a record inside its unit and has no unit operand here, so it is read with its unit (`ctx unit load <unit>`'s RHYTHM section, `ctx unit get unit#<unit>/rhythm/<name>`) (question 37). | `ctx rhythm list` prints `release-train \| workspace \| use when: finished units' work waits unreleased on branches or on main, and a release manager lands and ships it \| activation: propose` (one line per effective rhythm, the workspace's, the installed ones, then the builtin `authoring`) and the select line, as today. |
| `ctx rhythm show <name>` | Quiet alias: shows the effective workspace, extension, or builtin rhythm whole as today, with no stamp line (stamps leave the record, ruling F); a unit's own rhythm is a record read with its unit (`ctx unit get unit#<unit>/rhythm/<name>`), so a name no shared level carries refuses naming that read (question 37). | `ctx rhythm show build` prints the build rhythm whole byte for byte with no stamp line; `ctx rhythm show tidepool-own` prints `refused: rhythm show: tidepool-own names no workspace, extension, or builtin rhythm; a unit's own rhythm is read with its unit (ctx unit get unit#tidepool-2-4/rhythm/tidepool-own)` (`ERR_ENTITY_NOT_FOUND`). |
| `ctx rhythm current <unit>` | Quiet alias of the load's `RHYTHM` block: prints exactly the `RHYTHM` block the load prints for the unit, derived from the unit's rhythm record and gate facts (the unit's own rhythm shown there as the load names it); with none in force it prints today's none line `rhythm none in force in <unit>: the design loop runs until the human confirms a rhythm (ctx rhythm list)` (question 37). | `ctx rhythm current signup-city` prints the load's `RHYTHM` block pinned in 1.6 load: `RHYTHM` / `  the unit takes ship: closed FREEZE, DEVICES, NOTES; skipped none` / `    left open before where the work is: ACCESS` / `    next gate: ACCESS: a screen reader reads the tide chart (agent)` / `  word in advance g1: sign off and submit without me, skip a gate if you must`. |

### 2.3 Other modules and base commands: unchanged

These verbs are outside the unit module's redesign (the store's containers, the ideas module's and the docs extension's own reworks, and the command line's own verbs keep their surfaces). Each answers as today except the docs rows whose answer names a change brought by the human ruling of 2026-12-25 and the cross-table rules (the docs keep no order of their own; the placing flags and the address by place leave the docs verbs; a docs removal requires a non-empty `--reason=<text>` on `ctx docs entry ... --remove`, `ctx docs pitfall ... --remove`, `ctx docs rule ... --remove`, `ctx docs section ... --remove`, `ctx docs remove`, and on `ctx docs write --replace` when it drops a piece; an in-place key-field edit, a duplicate block name, and `ctx docs new` re-creating a removed doc name refuse; `ctx docs ids` keys only keyless contract rules and responsibilities, other keyless or legacy entries keeping their generated record ids; the docs nudge binds `scope-in-hand` and `load-end` and reads the kept JSON scopes in hand); no new verb of this table replaces them. They are listed so that every verb of `ctx help --all` and the module help tables is accounted for, with the config subverbs and the other subcommands named and one concrete invocation and answer each.

Format-1 gate: at format 1, before the migration runs, every docs verb refuses rc 1 naming `ctx migrate`; format 1 admits only `ctx migrate`, the extension verbs install, update, and list, `--version`, and help (A35RO A; docs-containers 2.2 rule 3).

| Module | Verb | Answer | Example invocation and pinned answer |
|---|---|---|---|
| base | `ctx` / `ctx help [--all]` | unchanged | `ctx help` prints the top table; `ctx help --all` adds every module's block (rc 0). |
| base | `ctx run <cmd> [args...]` | unchanged | `ctx run git status -sb` runs the wrapped command through stream compaction and keeps its exit code; `git status -sb \| ctx run` compacts the stream. |
| base | `ctx compose [--check]` | unchanged | `ctx compose --check` prints the law layer is current (exit 0). |
| base | `ctx init` | unchanged | `ctx init --non-interactive` sets up a fresh workspace in the current folder. |
| base | `ctx migrate [--dry-run]` | unchanged surface (the wave extends its machinery: format 2, docs hook under the freeze, failure cases) | `ctx migrate --dry-run` prints the plan and each step's changes; at format 1 `ctx migrate` is the one migration command admitted beside install, update, list, the version, and help. |
| base | `ctx search "<query>" [flags]` | unchanged | `ctx search record` prints one group per module carrying search; `ctx search docs "store.search"` prints the docs module's rows. |
| base | `ctx search --modes` | unchanged | `ctx search --modes` prints `exact      a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver` (rc 0). |
| search | `ctx search config <subcommand>` (`load [--json]`, `get <key>`, `set <key> <value>`, `unset <key>`, `schema [--json]`) | unchanged | `ctx search config get timeout` prints `10`; `ctx search config schema` prints the `search:` block with `timeout: optional integer min 1 default 10` and the line `Maximum seconds per module during fan-out search.`. |
| base | `ctx <module> [args...]` | unchanged dispatch | `ctx unit help --usage` dispatches to the unit module and prints its usage lines. |
| config | `ctx config load [--module=<ns>] [--json]` | unchanged | `ctx config load` prints effective workspace configuration. |
| config | `ctx config get <ns>.<key>` | unchanged | `ctx config get storage.driver` prints `posix`. |
| config | `ctx config schema [<ns>] [--json]` | unchanged | `ctx config schema storage` prints the declared storage schema. |
| extension | `ctx extension install [<extension>]` | unchanged (admitted at format 1 with update and list per ruling A) | `ctx extension install docs-discipline` installs or updates the declared extension on the human's go; bare `ctx extension install` installs every declared one but the driver extensions. |
| extension | `ctx extension uninstall <extension> [--keep-data\|--delete-data]` | unchanged (its uninstall question's count becomes records in the wave) | `ctx extension uninstall docs-discipline --keep-data` removes the extension and keeps its data as today. |
| extension | `ctx extension update <extension>...` | unchanged (admitted at format 1 with install and list per ruling A) | `ctx extension update docs-discipline` moves the pin and the installed tree as today. |
| extension | `ctx extension list` | unchanged (admitted at format 1 per ruling A) | `ctx extension list` prints declared against installed versions, modules, aliases, drift, kept data. |
| extension | `ctx extension search [<text>] [--fetch] [--probe\|--no-probe] [--json]` | unchanged | `ctx extension search docs` lists every catalog entry matching docs; readiness only for what the cache holds. |
| extension | `ctx extension catalog [<sub-verb>]` (`add`, `list`, `remove`, `update`) | unchanged | `ctx extension catalog list` prints the configured catalogs. |
| extension | `ctx extension info <extension> [--fetch] [--probe\|--no-probe] [--json]` | unchanged | `ctx extension info docs-discipline` prints metadata, parts, install status, readiness. |
| extension | `ctx extension guide [<topic>]` | unchanged | `ctx extension guide` prints the authoring stance; `ctx extension guide blocks` prints the blocks layer. |
| extension | `ctx extension new <name> [--lang=none\|sh\|python\|go]` | unchanged | `ctx extension new my-ext --lang=sh` writes the skeleton at ./my-ext under the caller's folder. |
| extension | `ctx extension check <folder>` | unchanged | `ctx extension check ./my-ext` prints pass or fail per check, static rows and a live scratch run. |
| store | `ctx store check [<container>] [--declaration=<file>]` | unchanged surface (`--declaration` names records a changed declaration breaks; reserved areas known; wording records) | `ctx store check containers` prints records breaking their containers or the clean line; `ctx store check containers --declaration=catalog/notes/containers/notes` names the records a changed declaration breaks. |
| store | `ctx store config <subcommand>` (`load [--json]`, `get <key>`, `set <key> <value>`, `unset <key>`, `schema [--json]`) | unchanged | `ctx store config load` prints `storage.driver: posix (default)`; `ctx store config get driver` prints `posix`; `ctx store config set driver posix` validates and writes the setting; `ctx store config unset driver` removes it so the default answers again; `ctx store config schema` prints the `storage:` block with `driver: optional string default posix`. |
| store | `ctx store delete <container>/<id>` | unchanged | `ctx store delete notes/first-run` deletes the record and retires its id. |
| store | `ctx store get <path>` | unchanged | `ctx store get containers/notes` prints the container declaration whole; `ctx store get detail/unified-ecosystem--build-the-record-as-pieces--20` prints that detail record. |
| store | `ctx store list <container> [--<field>=<value>]... [--json]` | unchanged | `ctx store list containers` prints the declared containers; `ctx store list containers --json` the same as JSON. |
| store | `ctx store put <container>/<id> \| <container> [--<field>=<value>]... [--stdin=<field>]` | unchanged | `ctx store put notes/first-run --stdin=body < note.txt` creates the record and prints its id; declaring a container: `ctx store put containers/notes --description="Run notes" --minting=generated --add-fields="body: required block"`. |
| store | `ctx store search "<query>" [--container=<name>] [--json]` | unchanged | `ctx store search "posix" --container=notes` prints matching live records one row each. |
| store | `ctx store set <container>/<id> [--<field>=<value>]... [--add-<field>=<item>]... [--unset=<field>]` | unchanged | `ctx store set notes/first-run --add-ref=unit#demo/task/setup` changes the record's fields and prints its id. |
| docs | `ctx docs audit [<repo>...]` | unchanged surface (corpus pieces reworked behind it in step four) | `ctx docs audit` prints the corpus grammar and integrity verdict, silence on a clean corpus (defects with positions when any). |
| docs | `ctx docs check <repo>...` | unchanged surface (keeps the git way) | `printf 'M\tprojects/demo/src/x.ts\ndocs/demo/x.md\n' \| ctx docs check demo workspace` checks coverage, freshness, and dead sources over the delta. |
| docs | `ctx docs entry <repo> <slug> <block> [<key>] [--<field>=<value>]... [--remove --reason=<text>]` | changed surface: the placing flags (`--after=<key>`, `--first`) and the address by place leave the verb; blocks print in grammar block order and entries by name; an entry with no key adds a new entry with its generated id drawn, a key edits in place, and a key field and an id never change in place (an in-place key-field edit refuses); a duplicate block name refuses; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: entry: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; a keyless or legacy entry keeps its generated record id, while `ctx docs ids` keys only keyless contract rules and responsibilities; before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs entry workspace the-record contract --rule="Closers close preceding occurrences" --evidence=closer.awk` adds a new contract entry, its id drawn; it prints by name. |
| docs | `ctx docs gate [--since=<rev> \| --drift \| --stdin \| --test-matrix]` | unchanged | `ctx docs gate --test-matrix` runs the audit plus the check and ends `TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED`. |
| docs | `ctx docs get <repo>/<slug>/<key>` | unchanged | `ctx docs get workspace/the-engine/the-engine-r8` prints that entity's stored lines whole. |
| docs | `ctx docs header <repo> <slug> [--description="..."] [--add-source=<glob>]...` | unchanged | `ctx docs header workspace plugins --add-source=extensions/git/**` changes that header field without reading the doc. |
| docs | `ctx docs ids [<repo>] [--dry-run]` | changed surface: `ctx docs ids` keys only keyless `@contract` rules and `@responsibilities` entries; it removes the generated-id record and creates the id-keyed record in one write list with the fixed removal reason `keyed by ctx docs ids` on its trace, and the removed generated-id address answers removed and why; keyless `@dependency_rules` and other keyless or legacy entries keep their generated record ids fixed at birth or conversion and are never renumbered; before migration every docs verb refuses rc 1 naming `ctx migrate` (master answer smaller; human ruling of 2026-12-25) | `ctx docs ids --dry-run` lists each keyless contract rule and responsibility it would key and writes nothing; `ctx docs ids` keys those entries in one write list, removing each generated-id record and creating the id-keyed record. |
| docs | `ctx docs new <repo> <slug> --kind=<kind> --description="..."` | changed surface: the placing flags (`--after`, `--first`) leave the docs verbs and blocks print in grammar block order with entries by name; `ctx docs new` that would re-create a removed doc is refused while the name is held (a removed name is never reused, A35RO G); before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs new workspace billing --kind=capability --description="Billing runs" --sources=src/billing/** --keywords=billing,invoices` creates the doc holding its header. |
| docs | `ctx docs nudge <unit> [--task=<slug>]... [<repo>...]` | unchanged surface (the nudge reads the unit's scopes in hand as JSON data, parsing no printed text, through the kept `ctx unit task list <unit> --status=progress --json` read; it binds the `scope-in-hand` point, ruled by the human on 2026-12-25, and `load-end`, and no longer a scope's conclusion; whether it gains a scope-selection flag or nudges every scope in hand is left open to Q5 of the hooks table; master answer smaller; question 17) | `ctx docs nudge signup-city` prints the task nudge for the unit's scopes in hand, matching docs and top pitfalls. |
| docs | `ctx docs pitfall <repo> <slug> [<id>] [--summary="..."] ... [--remove --reason=<text>]` | changed surface: the placing flags (`--after`, `--first`) leave the verb; blocks print in grammar block order and entries by name; an in-place key-field edit refuses; a duplicate block name refuses; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: pitfall: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs pitfall demo-web cart-ui cart-ui-p1 --severity=high` sets that pitfall's severity. |
| docs | `ctx docs query <repo> <slug> [--section <name>]` | unchanged | `ctx docs query --index` prints the corpus index whole (ends with the entry count); `ctx docs query workspace/the-engine --section contract` prints that section. |
| docs | `ctx docs read <repo> <slug>` | unchanged | `ctx docs read workspace the-record` prints the doc's stored bytes; `ctx docs read --hash workspace` prints one address and sha256 per doc. |
| docs | `ctx docs remove <repo> <slug> --reason=<text> [--dry-run]` | changed surface: a removal requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: remove: a removal needs its reason; say why (--reason="...")`), the reason carried to every removal item's `why` and trace; a removed name is never reused, and `ctx docs new` re-creating it is refused while the name is held; before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs remove workspace retired-unit --reason='retired: replaced by the engine guide' --dry-run` prints the doc it would remove and writes nothing. |
| docs | `ctx docs replace [<repo> [<slug>]] --old="text" --new="text" --count=<N>` | unchanged | `ctx docs replace workspace --old="ctx docs gate --drift" --new="ctx docs gate --drift --stdin" --count=3` replaces the counted occurrences. |
| docs | `ctx docs rule <repo> <slug> <category>/<rule-slug> [--<field>=<value>]... [--remove --reason=<text>]` | changed surface: the placing flags (`--after`, `--first`) leave the verb; blocks print in grammar block order and entries by name; an in-place key-field edit refuses (a rule's id never changes); a duplicate block name refuses; `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: rule: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs rule workspace conventions git/conventional-commits --caution="A free form subject breaks the changelog grouping"` edits that rule block. |
| docs | `ctx docs search "<term>" [--repo=<repo>] [--type=<type>] [--limit=N] [--json]` | unchanged | `ctx docs search "store.search" --type=contract` prints one row per matching entity. |
| docs | `ctx docs section <repo> <slug> <block> < block` \| `ctx docs section <repo> <slug> <block> --remove --reason=<text>` | changed surface: the placing flags (`--after`, `--first`) leave the verb; blocks print in grammar block order and entries by name; a duplicate block name refuses; an in-place key-field edit refuses; the stdin form replaces or creates by name, and `--remove` requires `--reason=<text>` (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: section: a removal needs its reason; say why (--reason="...")`), the reason landing as the removal item's `why` and on its trace; before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs section demo-web cart-ui see_also < see-also.block` replaces that block from stdin. |
| docs | `ctx docs write <repo> <slug> [--replace [--reason=<text>]] [--dry-run] < doc` | changed surface: corpus pieces reworked behind it and a write costs at most three program starts in step four; `ctx docs write --replace` requires `--reason=<text>` when the rewrite drops any piece (missing or empty refuses rc 1, `ERR_INVALID_ARGUMENT`: `refused: write: a replacement that drops a piece needs its reason; say why (--reason="...")`), the reason applied to every piece it removes; a `--replace` dropping no piece needs no reason; before migration every docs verb refuses rc 1 naming `ctx migrate` | `ctx docs write workspace billing --replace --reason='rewrite: billing rules moved' < billing.md` stores the whole doc from stdin. |
| ideas | `ctx ideas add <id> --what=<line>\|--stdin=what` | unchanged (reworked to the private door in step four behind it) | `ctx ideas add rust-driver --stdin=what < idea.txt` adds one OPEN idea under rust-driver. |
| ideas | `ctx ideas drop <id> --reason=<text>` | unchanged | `ctx ideas drop rust-driver --reason="met by the storage rework"` drops that OPEN idea with its reason. |
| ideas | `ctx ideas get <id>` | unchanged | `ctx ideas get rust-driver` prints that idea whole. |
| ideas | `ctx ideas list [--status=OPEN\|PICKED\|DROPPED]` | unchanged | `ctx ideas list` prints OPEN ideas complete and uncapped; `ctx ideas list --status=PICKED` lists the picked ones. |
| ideas | `ctx ideas pick <id> --by=<unit>` | unchanged | `ctx ideas pick rust-driver --by=storage-rust` picks that OPEN idea for unit storage-rust. |
| ideas | `ctx ideas search "<query>"` | unchanged | `ctx ideas search "driver"` prints matching ideas one row each. |
| ideas | `ctx ideas set <id> [--<field>=<value>]...` | unchanged | `ctx ideas set rust-driver --stdin=why < why.txt` changes that field in a checked write. |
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

Master note one (finding WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE, provisional answer, not a ruling of the human's; question 20): every act of the new commands that writes a reference refuses a reference to nothing in the core's own decision, so that every caller refuses alike, the private door's record writes among them. References are stored as built-in `ref` lines on the record, never a declared field (cross-pass decision). The core's decision checks the reference (the same check the adds do through `refs_check` today, extended to the writes that lacked it), never only the command line. The common refusal shape is one line:

`refused: <act>: <ref> names nothing; check it or drop it (<flag>)` with `ERR_ENTITY_NOT_FOUND`, rc 1. The header states the common form; each row's Refuses field and the pinned example below pin the exact wording of its flags. Pinned example: `ctx unit scope begin signup-city find-the-drop --objective='Find where the city is lost between the form and the welcome mail' --part-of=unit#signup-city/scope/gone` prints `refused: scope begin: unit#signup-city/scope/gone names nothing; check the scope or drop the flag (--part-of)`.

Gate facts: an act that closes a gate on itself (`--gate=<NAME>` on `ctx unit scope begin`, `ctx unit scope conclude`, `ctx unit finding settle`, `ctx unit finding replace`, and `ctx unit end`) writes a gate fact whose gate references its run. The core's decision checks that the named gate is an open gate of the piece's run, and where the gate's holder is the human, that the human's yes came at the moment (`--yes=now`) or in a word in advance (a word of the unit standing on the piece that hands over the gate, question 29); the shape is `refused: <act>: gate <NAME> is not an open gate of <unit|scope>; see the gates in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND` or `ERR_INVALID_TRANSITION`), and for the human's gate `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`), with `refused: <act>: <word> names no open word of unit <unit>; see the words in advance in ctx unit load <unit>` (`ERR_ENTITY_NOT_FOUND`) and `refused: <act>: the word <word> does not cover gate <NAME>; ask the human or use --yes=now` (`ERR_INVALID_TRANSITION`) for `--yes=<word>`.

| Act (row) | What it writes a reference for (flag) | Core decision check | Refusal pinned by example |
|---|---|---|---|
| `ctx unit begin` (1.1) | `--part-of=<unit#.../scope/...>`: the new unit's `part_of`, and the wait on the master side about that scope; `begin` takes no `--repos` (repos set by `correct` part `repos` only; the bootstrap alias carries the old repos argument at birth) | yes, in the unit begin decision | `refused: begin: unit#corner-shop/scope/gone names nothing; check the scope or drop the flag (--part-of)` |
| `ctx unit end` (1.1) | `--gate=<NAME>` closes a gate fact of the unit's piece; the handback closes the master's wait by the `part_of` the unit carries, not a new reference flag | yes for `--gate`, checked open in the run (and the human's yes where the gate is the human's) | `refused: end: gate HANDBACK is not an open gate of unit orders-csv; see the gates in ctx unit load orders-csv` |
| `ctx unit scope begin` (1.1) | `--part-of` (scope parent); `--ref` (grounding refs); `--gate` closes a gate fact of the piece | yes; the gate fact's gate is checked open in the run | pinned above with `--part-of=unit#signup-city/scope/gone`; `--gate` not open: `refused: scope begin: gate BRIEF is not an open gate of the unit; see the gates in ctx unit load orders-csv` |
| `ctx unit scope conclude` (1.1) | `--digests` (old entries its outcome digests); `--gate` closes a gate fact of the piece; no `--report` (the report is its own act, `ctx unit lane report`, writing labelled parts, not a reference) | yes for `--digests` and for `--gate` (checked open in the run) | `refused: scope conclude: unit#signup-city/entry/2026-01-01-x names nothing; check the address or drop the flag (--digests)` |
| `ctx unit scope reopen` (1.1) | no new reference (names its scope operands; scope address checked) | scope name check | `refused: scope reopen: gone names nothing in unit signup-city; check the scope (ctx unit load signup-city)` |
| `ctx unit note add` (1.2) | `--about=<scope>...` (connection about); `--puts-right=<note>` (the note it puts right); `--ref` (grounding) | yes | `refused: note add: gone names nothing in unit signup-city; check the scope or name none (--about=none)` |
| `ctx unit wait on` (1.2) | `--about=<scope>...` (connection about) | yes | `refused: wait on: gone names nothing in unit signup-city; check the scope or name none (--about=none)` |
| `ctx unit wait arrived` (1.2) | `--read-at=<address>` where what came is read; the wait it closes | yes for `--read-at` | `refused: wait arrived: unit#signup-city/lane/gone names nothing; check the address or drop the flag (--read-at)` |
| `ctx unit finding settle` (1.2) | `--digests=<note|address>...` (what it digests); `--in=<scope>` (where settled); `--ref` (grounding); `--gate` closes a gate fact of the piece | yes; the gate fact's gate is checked open in the run | `refused: finding settle: n9 names nothing in unit signup-city; check it or drop it (--digests)` |
| `ctx unit finding replace` (1.2) | `--replaces=<NAME>...` (the replaced findings); `--in`; `--digests`; `--ref`; `--gate` closes a gate fact of the piece | yes; the gate fact's gate is checked open in the run | `refused: finding replace: OLD_ONE names nothing in unit signup-city; check the name or drop it (--replaces)` |
| `ctx unit lane delegate` (1.3) | `--part-of=<scope>` (the child scope's parent); `--ref`, `--task`, `--decision`; writes the wait on the child about the parent scope | yes | `refused: lane delegate: unit#orders-csv/scope/gone names nothing; check the scope or drop the flag (--part-of)` |
| `ctx unit rhythm take` (1.4) | `--piece=<scope>` (the piece of work taking the rhythm, a connection; `--piece=unit` names the unit, no reference); the rhythm name only when it is the unit's own rhythm record (workspace, extension, and builtin rhythms are files or compiled, not record references); a repeated take replaces the stored name in place with a trace (question 31) | yes for a scope named on `--piece`; a unit's own rhythm record is checked as a name, not a cross-address reference | `refused: rhythm take: gone names nothing in unit tidepool-2-4; check the scope or say unit (--piece=unit)` |
| `ctx unit word give` (1.4) | `--piece=<scope>` (the piece the word hands gates and rhythms on; `--piece=unit` names the unit, no reference; omitted it is the unit); each `--hands` gate; each `--takes` rhythm name (a name naming nothing refuses `refused: word give: <name> names no rhythm; see what could be taken (ctx unit load <unit>)`); `--shapes` writes no reference | yes for a scope on `--piece` and for `--takes` | `refused: word give: gone names nothing in unit tidepool-2-4; check the scope or say unit (--piece=unit)` |
| `ctx unit gate close` (1.4) | `--piece=<scope>` (the piece whose gate fact closes; `--piece=unit` names the unit, no reference); the gate fact references its run | yes for a scope on `--piece` | `refused: gate close: gone names nothing in unit tidepool-2-4; check the scope or say unit (--piece=unit)` |
| `ctx unit gate skip` (1.4) | `--piece=<scope>` (the piece whose gate fact closes; `--piece=unit` names the unit, no reference); the gate fact references its run | yes for a scope on `--piece` | `refused: gate skip: gone names nothing in unit tidepool-2-4; check the scope or say unit (--piece=unit)` |
| `ctx unit correct` (1.5) | connection and reference parts: `--part=about --set=<scope...|none>`; `--part=part_of --set=<scope|none>`; `--part=settled_in --set=<scope|none>`; wait `--part=finding --set=<finding>`; wait `--part=read_at --set=<address>`; finding `--part=digests --set=<addresses>`; `--part=refs --set=<addresses>`; `--part=ref_units --set=<unit#...>` (a unit's reference units, set by this part only); `--part=repos` is a list of repo names, not a reference; `--part=plan`'s tick and parts description, details, title, dropped_why, reason, ruled_out, withdrawn_why, use_when, activation, and the rhythm's named step (its command references are not record references) are not refs | yes | `refused: correct: gone names nothing in unit team-handbook; check the scope or set none (--set)` |
| `ctx unit remove` (1.5) | no new reference (the address names an existing thing) | target existence | `refused: remove: unit#team-handbook/note/n99 names nothing; check the address` |

`--lane=<lane>` is an operand, not a reference field: no record carries a lane field, and a child names its lane as the piece it works in on every act, in the operand's place or as a flag the brief's printed commands always carry (master answer two). Every act carrying `--lane` checks in the core's own decision that the lane names a lane of the unit, and refuses a missed lane with one shape: `refused: <act>: lane <lane> names nothing in unit <unit>; check the lane (ctx unit load <unit> --lane=<lane>)` (`ERR_ENTITY_NOT_FOUND`), pinned: `refused: note add: lane gone names nothing in unit orders-csv; check the lane (ctx unit load orders-csv --lane=gone)`; `ctx unit load` refuses the same (`refused: load: lane gone names nothing in unit orders-csv`, `ERR_ENTITY_NOT_FOUND`, 1.6). This is a named choice (question 26).

Every act above refuses a reference to nothing in the core's own decision (the master's lean stands as the provisional answer; question 20), and every act that closes a gate on itself writes a gate fact whose gate is checked open in the run, and the human's yes where the gate is the human's. The acts that write no new reference and have no row above still check their operands and addresses exist or are in the state the move needs, as their rows' Refuses fields say: `looked`, `history`, `refers`, `events`, `search`, `check`, `load`, `get`, `lane report`, `note let-go`, `wait let-go`, `finding withdraw`, `scope drop`, `scope park`, `scope turn-to`, `plan add`, `plan tick`, `unit reopen`, `rhythm define`, `rhythm change`, `rhythm remove`, `word take-back`; `scope reopen` and `remove` carry rows above for their operand and target checks, and `unit end` carries its row above for its gate fact.

---

## 4 WHAT THE RULINGS CHANGED FROM THE REPLAY

Where the replay of the draft of A35 and a ruling differ, the ruling stands (finding WHAT_IS_BUILT). The table freezes these changes into every row and example above, and the master's answers of 2026-12-25 take the place of the dispatcher's provisional answers on the points they name; the sixth point (the `scope-in-hand` hook point) and the docs' order are ruled by the human on 2026-12-25:

| Ruling | Replay showed | The table holds |
|---|---|---|
| Merged-list ruling at A35, part B skipped (no writer kept on a record) | `--from=...` on a write into another unit; `NEW FROM OUTSIDE` lines for a note from another unit and for a correction from outside; `written from unit ...` lines in answers | no `--from` flag; a note written into a scope from another unit shows as a note about that scope with nothing marking it new; a correction from outside is seen through the corrected-since line on what refers to it; arrivals on a wait (a handback, a lane's return) show as new at the owner's next load, the wait saying on whom it was and where what came is read, until the owner acts in that scope; no owner line for a correction from outside and no rule from outside only wrong yet (teaching and wait) |
| Merged-list ruling at A35, part C (rhythms) | `ctx unit rhythm define ... --for=workspace`; `ctx unit rhythm promote`; removing a workspace rhythm as a record | workspace and extension rhythms stay files read as today, the builtin compiled; a unit's own rhythm is a record, defined, changed, removed on the human's yes; promoting is a person's copy into the workspace's files, so no promote command; rhythm remove takes only a unit's own rhythm |
| Merged-list ruling at A35, the replay's two (part D) | the load showed a stale-plan `hint:` line at ordinary loads; a wait about a waiting scope turned it in hand (`old-invoices is in hand now`) | the stale hint leaves plain ctx (the harness asks at its own last act); a wait about a scope does not turn it in hand; the acts that do are a plan edit (plan add or plan tick), a part begun in it, a finding settled in it, a delegate from it, and its conclusion |
| Merged-list ruling at A35, part F (today's verbs with no new verb) | not applicable (replay did not play today's verbs) | stamp, audit, and refresh answer rc 0 with one line saying they are gone and why; board answers as the load; record as a note about no scope; close as a unit's end refusing without an outcome; transfer refuses naming the two acts that replace it; until the stable version |
| Ruling N (the rest of the replay's eighteen) | `drop` refused only implicitly; conclude refusal for unticked lines unclear; the draft's SCOPE begin says why and the replay did not play a begin with why | begin takes no why (ruling N); conclude lists plan lines not ticked and refuses nothing; drop is refused over an open wait or part as conclude is; let go of a note about an open scope is refused; an arrival says what came or rides a finding; gate close may carry a short evidence text; a settle may digest a note already out of the front and says so |
| A35 names (scope in place of task; note, wait, plan, gate, park; old addresses keep answering) | replay already used the new words; `--sections` on delegate and `--brief` were invented | `scope`, `note`, `wait`, `plan`, `gate`, `park` stand; old words and addresses keep answering; delegate takes the ruled lane create parameters instead of the invented `--brief`/`--sections` |
| Ruling L (lanes) | `ctx lane create`, `ctx lane record`, `ctx lane report`, `ctx lane show` still separate; delegate `--brief`/`--sections`; the report rode conclude as one flag on one line | delegate takes the parameters `ctx lane create` takes today, `--replace` among them, writes the recipe's fixed blocks and prints the dispatch prompt; the child names its lane as the piece it works in on every act, in the operand's place or as a flag the brief's printed commands always carry (`--lane=<lane>`), and no record carries a lane field, what a child writes inside its lane being a record nested inside the lane (containers `scope`, `note`, `wait`, `finding` declared a second time under the lane parent) and its old entries the lane's `journal` records (master answer two); the report keeps an act of its own on standard input in today's section grammar, one section or the whole, at any time before the conclusion (master answer four), and a later change is a correction; the lane's conclude carries no report text and checks only that every section its recipe names is there and not empty; report sections are labelled parts addressable as an address's last segment; delegate's `--report` names the recipe's sections only; `ctx lane` stays a quiet alias (show defaults to report, `--json` kept) |
| Ruling on the help mechanism and usage lines | not applicable | each new command declares its usage line as `ctx <module> help --usage` prints it (help.rs at main 8dc45b2c); every new command's usage line above is that declaration; section 1.7 keeps both of today's `ctx unit migrate` usage lines (the per-unit form and `--all`); delegate carries `--replace`; the verb-level lines for the new subcommand families are named in HOW A ROW READS (`ctx unit lane`, `scope`, `plan`, `note`, `wait`, `rhythm`, `gate`, `word`), and the existing `task`, `finding`, and `entry` lines stand as today |
| Master's answers at the check of the tables (2026-12-25, taken in this table; open to human ruling where the master said so) | the load one command with no pages; the report riding conclude's `--report` flag; `--scope` flags on plan edits; `--json` only on kept list and diagnose; aliases inventing a reason or a changed text the old verb never took; the search spelling `--text`; begin carrying `--repos`; a ticked line refused; remove refusing a finding, a wait, or a gate fact; `--on` on the four acts of 1.4; the docs order kept twice | the load keeps its pages as today, one content for every reader, paged `ctx unit load <unit> [<page>]`, load-end after the last page with today's pairs, load-pre and load-post staying (master answer one); a child writes inside its lane, no record carries a lane field, the containers `scope`, `note`, `wait`, `finding` are declared a second time under the lane parent and its old entries are the lane's `journal` records, and a lane's load reads its own records, brief, scope handed from, and the unit's findings (master answer two); every alias records a fact the old verb never took as not said, never invented and never refused (master answer three); the report keeps an act of its own, `ctx unit lane report <unit> <lane>`, on standard input in today's section grammar, one section or the whole, stored as labelled parts, while conclude carries no report text and checks only that every recipe-named section is there and not empty, a later change being a correction (master answer four); plan add and plan tick take the scope as the optional operand `[<scope>]`, `--on` stays on whom on wait, and the four acts of 1.4 take `--piece=<scope>` or `--piece=unit`, word give also carrying `--shapes` and `--takes` with word fact id `g1` uniformly (master answer five); `begin` takes no `--repos`, repos set by `correct` part `repos` only and the bootstrap alias carrying the old repos argument at birth; a line ticked twice answers rc 0 saying it is ticked already and `correct` takes a line's tick (`--part=plan --line=<N> --set=ticked\|unticked`); `correct` gains parts `description` and `details`, and its part list also carries `dropped_why`, the wait parts `on`, `for`, `what`, `read_at`, `finding`, `why`, the finding parts `reason`, `ruled_out`, `settled_in`, `digests`, `withdrawn_why`, and the rhythm parts `use_when`, `activation`, and named `step:<GATE>`; `remove` takes a note, wait, finding, or gate fact, a scope is dropped, a unit ended, a unit's rhythm removed by its own act; container words `entry` (a unit's old entries at `unit#<unit>/entry/<slug>`), `journal` (a lane's entries at `unit#<unit>/lane/<lane>/journal/<slug>`), and `gate` (a gate fact at `unit#<unit>/gate/<id>`), every today address real with no alias, the load labelling old entries; a unit's status is one pair of words `active` and `closed`, stored and shown alike (provisional, put to the human with the names; question 38); references are stored as built-in `ref` lines, and `correct` on part `ref_units` only sets a unit's reference units; search keeps today's spelling, the query first with `--unit`, one spelling only; `--json` stays wherever today's verb has it and the new commands carry none, the docs nudge reading the kept JSON scopes in hand through the kept list read and parsing no printed text; rhythm change writes a step as everywhere else with `--before=<GATE>` beside it; a child's finding is a proposal inside its lane that the parent settles in the unit |
| Human rulings of 2026-12-25 (the `scope-in-hand` hook point; the docs keep no order of their own) | the docs' order kept twice, in a skeleton and as a position on every piece; a keyless entry named by its place; placing flags on the docs entry verb and an address by place | the docs keep no order of their own: no skeleton on the doc record, no position on any piece, no final newline field; a doc prints its blocks in the grammar's block order and the entries of a block by name; the docs' placing flags (`--after`, `--first`) and the address by place leave the docs verbs; a keyless or legacy entry gets a generated id record fixed at birth or conversion and never renumbered, while `ctx docs ids` keys only keyless contract rules and responsibilities, removing the generated-id record and creating the id-keyed record in one write list with the fixed removal reason `keyed by ctx docs ids` on its trace; the docs nudge binds `scope-in-hand` (fired when a scope is begun in hand, turned to, or turned in hand by ctx itself) and `load-end`, and no longer a scope's conclusion |

---

## 5 SELF-CHECK AGAINST THE DRAFT TESTS AND RULINGS

Held against the draft's TESTS (finding WHAT_IS_BUILT / detail task settle-what-is-live-and-how-it-is-digested):

1. **Every reader gets what it needs**: load, get, history, refers, events, search, check give each reader its read; a lane's load is its own records, its brief, the scope it was handed from, and the findings (master answer two); a referenced unit rides in as its scopes' lines and the first line of each finding, every line an address (ruling M keeps the bounded load restated later).
2. **Things leave the front when digested and nothing needed is lost without a line naming it**: finding settle's answer names digests and still-live notes (`there are also these`); conclude lists notes that leave, findings settled, plan lines not ticked, gates left open, old entries digested; withdraw says what comes back; search labels what no longer stands; old entries are shown apart with a footer naming how many and the read of one whole (ruling M).
3. **One moment is one write**: each row is one write; a moment holding two acts is one command joined by `+` landing whole or not at all (`wait arrived + finding settle`, `plan tick + scope conclude`, `remove + note add`, `scope drop + scope drop + unit end`, `rhythm define + rhythm take`).
4. **The load stays bounded by tending**: findings always whole; replaced findings reachable and no longer loaded; a replacing finding takes several; the plan is a short checklist; `note` is the last verb to reach for.
5. **A fresh context continues with no boot or handoff entry and with no last act having been made**: no stamp, boot, handoff, receipt, or closing entry is written; the record as a whole carries where the work is; the load has no stale hint in plain ctx; the record is readable by plain ctx.
6. **The record is the same in every harness and readable by plain ctx**: every command is plain `ctx` naming the unit; a harness implies the unit and the lane and may drop the same arrival line into the conversation at the next turn; no harness-only field.
7. **It works outside software**: scenario 7's piano plays in the replay on these rows unchanged.
8. **Today's records are carried over**: old entries shown apart (container word `entry` at today's real address, no alias; a lane's old entries `journal`; a gate fact `gate`); old addresses keep answering; today's verbs are quiet aliases or have the ruling F answers; `ctx unit migrate` and `ctx migrate` surfaces kept.
9. **It costs fewer turns and tokens than today**: 141 commands against 179 in the replay; the table adds no new mandatory acts beyond the draft's set.
10. **Our harness can drive it natively, its todo tool writing the plan**: plan add and plan tick are the plan edits; a harness may set the plan whole (ruling N).
11. **A mistake is cheap to fix and leaves a trace**: correct has three granular forms and changed or wrong with why, gains parts `description`, `details`, `dropped_why`, the wait, finding, and rhythm parts listed in 1.5, and takes a plan line's tick back; a line ticked twice is not refused; looked clears correction lines; remove answers at the address; history reads the traces; withdraw restores what it digested.
12. **The human's five conditions hold**: every act left to the agent's judgement in the replay's AGAINST_THE_TESTS keeps its row; the table adds no new agent judgement beyond the draft's choices named in section 6.

Held against the rulings:

- Names at A35 stand; new words only where the draft names them; display title is a field corrected through `correct --part=title`; generated names follow the one renaming rule (old names answer).
- Every reference-writing act has its row in section 3 and refuses a reference to nothing in the core's own decision (master note one, provisional).
- The merged list's parts A to O stand (ten lettered parts); where this table proposes a spelling or a fill not ruled, it is a named choice in section 6 or a choice tied to a ruling, never a silent choice; the master's answers of 2026-12-25 take the place of the dispatcher's provisional answers on the points they name (section 4), each recorded in section 6; the human rulings of 2026-12-25 on `scope-in-hand` and on the docs' order are carried into the rows and section 4.
- No em dash and no spaced hyphen as punctuation in this file.

---

## 6 OPEN QUESTIONS FOR THE MASTER

Each with the dispatcher's provisional answer and why no ruling settles it. The work goes on with the provisional answer.

1. **The spelling of each command and flag.** The draft says the spelling is the brief's; the brief for this table was the recipe. Why no ruling: A35 ruled the object words, not the flags. Provisional: the usage lines and flags in section 1, brought to the master's answers of 2026-12-25: `--why` required on the removals and drops and optional on word take-back (on the trace when said); `--in` on finding settle and replace; plan add and plan tick take their scope as the optional operand (`ctx unit plan add <unit> [<scope>] --line=...`, `ctx unit plan tick <unit> [<scope>] --line=...`, master answer five); `--on` stays on whom on wait on only, and `--piece=<scope>` or `--piece=unit` names the piece on rhythm take, gate close, gate skip, and word give (master answer five); `--yes=now|<word>` on every act carrying `--gate` and on the seven acts needing the human's yes at the moment (rhythm define, rhythm change, rhythm remove, rhythm take, gate close, gate skip, and correct on a rhythm); `--replace` on lane delegate; `--said-by` on note add, finding settle, and finding replace; `--title` optional on finding settle and finding replace (set at birth, while `correct --part=title` still corrects it); `--hands`, `--also=skip`, `--shapes`, and `--takes` on word give; `--later` and `--part-of` on scope begin; `--puts-right` on note add; `--read-at` on wait arrived; `--before=<GATE>` beside `--add-step` on rhythm change (master answer smaller); `--part=ref_units` for a unit's reference units, `--part=plan --line=<N> --set=ticked|unticked` for a line's tick, and the part names `dropped_why`, wait `on`, `for`, `what`, `read_at`, `finding`, `why`, finding `reason`, `ruled_out`, `settled_in`, `digests`, `withdrawn_why`, and rhythm `use_when`, `activation`, `step:<GATE>` on correct (each set as the 1.5 Requires list says, reference-valued parts checked in the core's own decision); `begin` takes no `--repos`, repos set by `correct` part `repos` only and the bootstrap alias carrying the old repos argument at birth (cross-pass decision; question 27); word fact ids are `g1`, `g2`, ... uniformly. The human reads these at STOP ONE, the names being stored for good.
2. **The wording of `there are also these`.** The draft leaves it open (STILL OPEN). Provisional: keep the replay's line `there are also these, live notes about <scope>; they stay unless you judge they are carried:`.
3. **A short form of a finding.** Still open; left to the benchmark. Provisional: none in this wave; the load shows findings whole.
4. **What a write into another unit may do beyond a note, a handback, and a correction.** The draft lists exactly three. Provisional: only those three; anything more waits for the gates on changes (draft FROM OUTSIDE A SCOPE).
5. **Whether a waiting scope's line says it holds notes, and the pile of notes about no scope.** Left to the benchmark (draft STILL OPEN). Provisional: a waiting scope's line stays one line of its next plan line or objective and does not say it holds notes; notes about no scope show in `ABOUT NO SCOPE`.
6. **Where a finding records the scope it was settled in.** The master's choice, not ruled: it records the scope it was settled in when one scope is in hand and takes it named otherwise. Provisional: as the draft; with none in hand it is `settled in no scope, at the unit`; with two or more side by side it refuses and asks `--in=<scope>` (replay question 2 and skip 3).
7. **The report as a field of the lane's record the child may set as it goes.** The master's answer (2026-12-25, taken): the report keeps an act of its own that takes the text on standard input in today's section grammar, one section or the whole, at any time before the conclusion, stored as the labelled parts; the lane's conclude carries no report text and checks only that every section its recipe names is there and not empty; a later change of a written section is a correction like any other. Provisional: the act is `ctx unit lane report <unit> <lane> < report.txt`, its own command row in 1.3 with that usage line and today's verb `ctx lane report`, and its answer wording is question 35; delegate's `--report="NAME :: what it carries"` names the recipe's sections only, and the `ctx lane report` alias mappings are in 2.2.
8. **Which acts take `--gate`, and how a gate names its piece of work.** The draft says a gate may be named on the act that closes it, and the replay shows `--gate` on scope begin, finding settle, unit end; ruling N lets gate close carry a short evidence text. Why no ruling: the exact act list is not settled. Provisional: `--gate=<NAME>` on scope begin, scope conclude, finding settle, finding replace, and unit end, each carrying `--yes=now|<word>` for a gate that is the human's (question 25); `gate close` and `gate skip` name the gate as their operand with optional `--piece=<scope>` or `--piece=unit` (master answer five), filled by the piece in hand or the unit rule; the 1.4 and section 3 rows carry `--piece`.
9. **From outside a unit and into a closed unit.** The draft says anyone corrects anything at its address, from outside a unit and into a closed unit only as wrong; the merged-list ruling skipped the writer and left the owner's line and the rule from outside only wrong waiting with the writer. Why no ruling: the core cannot tell who calls without a writer or a caller identity. Provisional: no `--from` flag; `note add` works into any active unit naming that unit as the operand; `correct` into a closed unit accepts only `--wrong`; no other outside write is refused for want of a writer.
10. **The first note riding on `ctx unit begin`.** The draft says no first note by default, one may ride in the same command. The flag is not named. Provisional: `--note="<what>"`, the note landing about no scope, the begin answer saying `noted n1, about no scope`.
11. **Grounding references on the new words.** The draft does not mention `--ref` on a note, a finding, or a scope; today's task and finding carried refs and the replay used `--ref` on note add and finding settle. Why no ruling: whether the grounding refs field survives on every new thing or only where the draft names one. Provisional: optional repeatable `--ref=<address>` on scope begin, note add, finding settle, finding replace; each checked by the core's reference check like every other reference.
12. **`--read-at` on `ctx unit end` and `ctx unit wait arrived`.** The replay's `--read-at` was invented. Why no ruling: the draft says a wait says where what came is read, not who supplies it. Provisional: a handback is read at the closed unit's address and a lane's return at its report address, filled in by the command; `wait arrived` takes optional `--read-at=<address>` and fills it to the finding's address when a finding rides, else the wait's own, and the answer always prints `read at <address>` (the finding form prints `the ruling, read at the finding <NAME>`).
13. **A unit's rhythm changed by `ctx unit rhythm change` or by `ctx unit correct`.** The draft lists a rhythm among the things `correct` states, and also says a unit's own rhythm is defined, changed, and removed on the human's yes. Why no ruling: whether one spelling serves both or rhythm change shapes the steps while correct rights its text. Provisional: both exist on the same rhythm record; `rhythm change` is the shaping act that adds or removes steps, use-when, and activation on the human's yes, and `correct` on a rhythm record is the correction of what it states (changed or wrong) with the same human's yes; every correction leaves the same trace.
14. **The lane's report sections spelling.** The master's answer (2026-12-25, taken): the report's text is on standard input in today's section grammar, a section opening at column 0 as `NAME ::` (the two colons ending the line or followed by a blank, its text after or indented two spaces below), one section or the whole; report sections are labelled parts addressable as an address's last segment; delegate takes `--report="NAME :: what it carries"` naming the recipe's sections. Provisional: the act is `ctx unit lane report <unit> <lane> < report.txt` and each section opens as `NAME ::`, question 35.
15. **The refusal code for the new refusals.** The contract fixes the stable code names `ERR_INVALID_ARGUMENT`, `ERR_ENTITY_EXISTS`, `ERR_ENTITY_NOT_FOUND`, `ERR_INVALID_TRANSITION` today; the new refusals reuse them as the rows show. Why no ruling: whether a new code is added for a declaration break or a gate state. Provisional: reuse the four codes; a declaration break in `ctx unit check` reports `ERR_INVALID_ARGUMENT` until the contract's check code lands in step three, as the 1.6 check row pins.
16. **The flags of `ctx unit search`.** The master's answer (2026-12-25, taken): today's spelling stays the one spelling, the query first with `--unit`, `ctx search` asking every module's search in one shared syntax, and no second form. Provisional: `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]`, exactly today's spelling and flags with today's meanings (`--all` every unit, `--unit` any one unit closed included, `--type` one entity type, `--mode` exact, `--limit` default 20, `--json` the rows as JSON); `--text` is not a spelling of this table.
17. **Machine output (`--json`) for the new commands and the old aliases.** The master's answer (2026-12-25, taken): `--json` stays wherever today's verb has it: `ctx unit get`, `ctx unit refers` (today's refs-to), `ctx unit search`, the lists of scopes, findings, and entries (task list, finding list, entry list), entry show and closure, task show, finding show, lane report and lane show; the docs nudge reads the kept JSON scopes in hand as data through the kept `ctx unit task list <unit> --status=progress --json` read and parses no printed text; its scope-selection spelling is left open to Q5 of the hooks table. Provisional: those flags and aliases keep `--json` as today; `ctx unit load` accepts `--json` so the list aliases that run it answer JSON; no `--json` on the other new acts (history, events, check, the writes).
18. **The old path form `<unit>/<kind>/<id>` of `ctx unit get`.** Task build-the-record-as-pieces part 6 says old addresses keep answering; the old form has no `unit#` owner prefix and a kind word (`task`, `entry`). Why no ruling: whether the command accepts both forms or the alias translates it. Provisional: `ctx unit get` accepts the old path form as an alias of the address form, translating `task` to `scope` and keeping `entry`, `finding`, `lane`, and the other kind words, with `--json` accepted under either form; every address that exists today is the real one with no alias (the container word `entry` at `unit#<unit>/entry/<slug>`, `journal` at `unit#<unit>/lane/<lane>/journal/<slug>`, and `gate` at `unit#<unit>/gate/<id>` for a gate fact); the aliases that read an old path (`entry show`, `entry closure`, `task show`, `finding show`) translate the same way; no other address-taking row takes the old path form (question 36); one renaming rule applies to any name storage refuses.
19. **The kept reads and tools.** Ruling K keeps `ctx unit list`; the draft's READS does not name it, nor `diagnose` nor `migrate --sweep`. Provisional: all three stay with today's surface (section 1.7); `ctx unit migrate --sweep` keeps both of today's usage lines, the per-unit form and `--all`; `diagnose` and `migrate --sweep` keep their concrete examples and the reserved-area awareness (both skip the reserved areas, and their wording changes from documents to records; ruling G).
20. **The core decision check for references (master note one).** The master's lean is provisional, not a ruling of the human's. Provisional: yes, every act in section 3 that writes a reference refuses a reference to nothing in the core's own decision (not at the command line alone), so the private door refuses alike; the check lives in the core's decide step beside `refs_check` and its refusal carries `ERR_ENTITY_NOT_FOUND`.
21. **The report section address last segment and its name grammar.** Ruling L says report sections are labelled parts addressable as an address's last segment (`unit#<unit>/lane/<lane>/report/<SECTION>`); what a section name may hold and the exact reading form is not settled. Provisional: a section name is the recipe's NAME (a letter or digit, then letters, digits, underscore, dash, in either case), as today's `ctx lane create` and `ctx lane report` admit; today's `_N` family syntax survives: a name ending in `_N` names a family met by one or more sections named by the stem and digits (`SCENARIO_1` for `SCENARIO_N`; a name ending in `_n` or `-N` is a plain name); a malformed `--report` section name on delegate refuses as pinned in 1.3, and the report answers as labelled parts in `ctx unit get` and in `ctx unit history`.
22. **The reason on `ctx unit reopen`.** The draft's UNIT part says only reopen with nothing said, while a scope's reopen says changed or wrong with why; the replay played unit reopen the same as a scope's reopen, one of the two required (replay question 9), and no ruling settles it. Provisional: required, as played: exactly one of `--changed="<why>"` or `--wrong="<why>"`, the why telling whether it was right when it was written (finding CORRECTIONS_AS_SETTLED verdict 6); the required reason is this table's named choice.
23. **An already ticked line on `ctx unit plan tick`.** The master's answer (2026-12-25, taken): ticking a line already ticked answers rc 0 saying it is ticked already, nothing refused; and a tick made by mistake is taken back by the correcting act (`ctx unit correct`), which takes a line's tick as it takes its text. Provisional wording: the answer line reads `line <N> of <scope> is ticked already; nothing changes`, rc 0 (pinned in 1.1 plan tick); `correct` on the line's tick is `--part=plan --line=<N> --set=ticked|unticked`, pinned in 1.5 correct with `--set=unticked` (this table's named choice; unit-containers NC11, question 12 of the containers); the 1.1 plan tick row and the 1.5 correct row carry the master's answer.
24. **The kinds `ctx unit remove` takes and refuses.** The master's answer (2026-12-25, taken): what should never have been made: a note, a wait, a finding, a gate fact (container word `gate`); a scope is dropped, a unit ended, a unit's rhythm removed by its own act; old entries and journal entries (`entry`, `journal`) are never removed (an old entry is let go or digested; a journal entry is never rewritten). Provisional: `ctx unit remove` takes a note, a wait, a finding, and a gate fact; it refuses a scope (use `scope drop`), a unit (use `unit end`), a unit's own rhythm (use `rhythm remove`), an old entry or journal entry (never removed), and a lane (use its own act, `scope drop` or `scope conclude`), naming that act, with `ERR_INVALID_TRANSITION`; the fixed removal record holds `removed`, `why`, and `at` (cross-pass decision); the 1.5 remove row carries the master's answer.
25. **How a human-held gate closes on an act carrying `--gate`.** Finding RHYTHMS_AS_SETTLED point 5 says closing a gate that is the human's needs the human's yes, at the moment or in advance, and the draft lets a gate be named on the act that closes it; the table now declares `[--yes=now|<word>]` on every act carrying `--gate`, but no ruling says whether the yes rides that act or the act refuses telling `ctx unit gate close`. Provisional: the yes rides the same act, `--yes=now` at the moment or a word in advance covering the gate, as `ctx unit gate close` takes it; without it the act refuses `refused: gate <NAME> is not the agent's to close; get the human's word (ctx unit word give) or close it on the human's yes (--yes=now)` (`ERR_INVALID_TRANSITION`), and `ctx unit gate close --yes=now` remains the small act alternative.
26. **Whether `--lane` writes a stored reference or is an operand.** The draft says the child uses the same words inside its lane and a lane is one record with its entries inside it; the master's answer two (2026-12-25, taken) settles that no record carries a lane field: what a child writes inside its lane is a record inside the lane, the containers `scope`, `note`, `wait`, and `finding` declared a second time with the lane as their parent (`<unit>/lane/<lane>/<container>/<id>`), names unique per parent, and its old entries are the lane's `journal` records (`<unit>/lane/<lane>/journal/<slug>`); the child names its lane as the piece it works in on every act, in the operand's place or as a flag the brief's printed commands always carry, the spelling the dispatcher's. Provisional: `--lane` is an operand, not a reference field, and every act carrying `--lane` checks in the core's decision that the lane names a lane of the unit, refusing a missed lane with the one shape stated in section 3 (`ERR_ENTITY_NOT_FOUND`).
27. **How a unit's `repos` field is set.** Ruling K at A35 says a unit's repos and reference units are fields set by the correcting act; the cross-pass decision of 2026-12-25: repos is set by `correct` on part `repos` only, and the bootstrap alias carries the old repos argument at birth as a compatibility fill; the new `begin` takes no `--repos` (the 1.1 row carries it); `correct` on part `ref_units` only sets a unit's reference units, and `ctx unit refs` is the reference-units alias (question 36).
28. **Whether `ctx unit plan tick` turns a waiting scope in hand.** Ruling D at A35 lists a plan edit among the acts that turn a waiting scope in hand, and the draft's plan edits are plan add and plan tick; the replay turns a scope by a plan line only in a skip and the table's ruling line names plan edits generally. Provisional: yes, both plan add and plan tick turn the waiting scope they name in hand, the answer carrying the in-hand line pinned in plan add (`old-invoices is in hand now (ctx turned to it: work landed in it)`) (section 4, ruling D).
29. **How a word in advance covers shaping and taking a rhythm, and how `--yes=<word>` is validated.** Finding RHYTHMS_AS_SETTLED point 5 names four things needing the human's yes at the moment or in advance: shaping a rhythm, taking it, closing a gate that is the human's, and skipping a gate; the replay's `word give` hands gates and skipping only, and the draft names no way to record whether a word covers shaping or taking, nor what `--yes=<word>` does with a word that names nothing or does not cover the act. Why no ruling: the ruling names the four things, not the word's shape or its check. Provisional: `word give` takes `[--piece=<scope>|unit]` (master answer five; the unit when omitted, unit-containers `word give`), `--said`, and at least one of `--hands=<GATE>[,<GATE>...]`, `--also=skip`, `--shapes`, `--takes=<rhythm>[,<rhythm>...]`; a skip-only word (`--also=skip` with no `--hands`) is allowed; `--yes=<word>` resolves to a standing word of the unit that stands on the same piece the act is on and covers the act (hands that gate, allows skipping, allows shaping, or names that rhythm in `--takes`); a word naming nothing refuses `ERR_ENTITY_NOT_FOUND` and a word on another piece or not covering the act refuses `ERR_INVALID_TRANSITION`, with the rows' wording. The word is a gate record (container word `gate`, kind `word`, id `g1`, `g2`, ... uniformly with the container's minting); unit-containers declares its `shapes` and `takes` fields (question 33 of the containers); the 1.4 rows and section 3 rows carry `--piece`.
30. **`--said-by` on a finding settled or replaced.** The draft's THE NAMES paragraph names said by on a wait and on who said a note, not on a finding, while the replay passes `--said-by=human` on finding settle (scenario 1 step 8, scenario 2 step 6, scenario 4 step 5) and on finding replace (scenario 2 step 20), and shows `said by:` only at the load (scenario 1 step 13), not in the settle or replace answer. Why no ruling: the draft is silent on a finding's said by. Provisional: accepted on finding settle and finding replace as optional `--said-by=human|<name>`; stored on the finding, printed at the load and in `ctx unit get`, not in the settle or replace answer (this table's named choice).
31. **A repeated `rhythm take`, and which rhythm wins when a name exists at more than one level.** Ruling C keeps the workspace's and extensions' rhythms as files and the builtin compiled while a unit's own rhythm is a record; finding RHYTHMS_AS_SETTLED point 2 says a name exists once at each level with the nearest winning, and no ruling says what a second take on a piece does. Why no ruling: the ruling settles the levels, not a repeated take or which levels still count after ruling C. Provisional: the nearest level wins, the unit's own rhythm record first, then a workspace rhythm file, then an extension rhythm file, then the builtin; a repeated take replaces the stored rhythm name in place with a trace of the piece as it stood, the old run's gate facts stay readable, and the piece reads the new rhythm as it is now (matching unit-containers NC34 and question 4).
32. **`ctx unit rhythm change`'s `--before` anchor and step removal, and a step removed while the run stands.** The draft's RHYTHM says a unit's rhythm is changed on the human's yes and finding RHYTHMS_AS_SETTLED points 6 and 9 say a gate ends closed or skipped with what was left out derived at the conclusion and a run reads a changed rhythm as it is now; the master's answer smaller (2026-12-25, taken) settles the step's spelling: `--add-step` writes the step as everywhere else, `<GATE>: <text> | <holder>`, with `--before=<GATE>` beside it naming the step it goes before (the replay's `NOTES>ACCESS` spelling is dropped); `--add-step` without `--before` refuses `ERR_INVALID_ARGUMENT`, `--before` without `--add-step` refuses `ERR_INVALID_ARGUMENT`, and `--before` naming no step of the rhythm and `--remove-step` naming no step refuse `ERR_ENTITY_NOT_FOUND` with the row's shape; removing a step removes it from the rhythm as it is now, a gate fact already closed or skipped stays in the run and stays readable, a step removed while open is no longer a gate left open, and the conclusion derives what was left out from the rhythm as it is now.

33. **The wording when an alias records a fact the old verb never took as not said.** Master answer three says the alias runs with what the old verb took; a fact the new act requires and the old never took (changed or wrong, a why, a reason, a criterion shown met) is recorded as not said, never invented and never refused, while the new verbs go on requiring it. Why no ruling: the master named the rule, not the printed words. Provisional: the record's `_change` is `not_said` and its why empty; the answer's reason slot reads `not said` (`corrected <address>, part <part>: not said`; `withdrew <NAME>: not said`; `reopened unit <unit>: not said`; `dropped scope <scope>: not said`; `criteria shown met: not said`), and `ctx unit history` prints `not said` in the change slot for the whole piece's first correction only where the trace has it (this table's named choice).
34. **The load's old-entry footer wording and page budget.** Ruling M says an old entry shows as one line apart with a footer naming how many and the read of one whole; master answer one keeps the load's pages as today, a page ending only where its budget ends. Why no ruling: the exact footer words and the budget numbers are not named. Provisional: the footer line is `read one of the <N> old entries whole: ctx unit get <address>` (pinned in 1.6 load with `read one of the 2 old entries whole: ctx unit get unit#garden-sensors/entry/2026-10-02-boot-a1`), the read of one whole being `ctx unit get` of the first old entry; the budget is today's, about 500 lines or 40,960 bytes, a page ending only before the block that would pass it, a single over-budget block whole on its own page (today's `ctx unit load` help).
35. **The lane report act's spelling and answer, and the old lane flags.** Master answer four gives the report its own act taking the text on standard input in today's section grammar, one section or the whole, at any time before the conclusion. Why no ruling: the act's name and answer are not named, nor where the old lane flags go. Provisional: the act is `ctx unit lane report <unit> <lane> < report.txt`, answering `wrote the report of lane <lane>: <sections> (<bytes> bytes)` then `next: conclude the scope when the work is done (ctx unit scope conclude <unit> --lane=<lane> --outcome="...")`; a section name outside the recipe refuses `refused: lane report: <NAME> is not a section of the recipe of lane <lane>; its sections are <names>`, a body empty or whitespace only refuses; `ctx lane report --json` views the report as JSON through `ctx unit get`; `ctx lane report --body="<text>"` writes that text through the same act; `ctx lane record --slug` refuses naming the minted note ids and `--thread` refuses naming `ctx unit wait on`; what a child records through `ctx lane record` lands as a nested `note` (`<unit>/lane/<lane>/note/<id>`), while the lane's migrated old entries sit in its `journal` container (`<unit>/lane/<lane>/journal/<slug>`), never rewritten (2.2; master answer two).
36. **The old flags on the list, load, refers, and write aliases.** Master answer three keeps an alias running with what the old verb took; the master named the alias rule, not every old flag's new home. Why no ruling: these flags are the table's mappings. Provisional: `ctx unit entry list --anchor` and `--group` filter old entries by their carried `period` and `group` fields and `--json` answers them as JSON; `ctx unit task list --status=todo|progress|done|all` maps to waiting, in hand, concluded, and every scope (dropped included), `--json` answering the scopes as JSON and being the kept read the docs nudge calls for the scopes in hand (`ctx unit task list <unit> --status=progress --json`), parsing no printed text; `ctx unit finding list --active-only` reads the load's `FINDINGS` block and `--json` answers it as JSON; `ctx unit load refs <refs...> [<page>]` stays today's read-only form with pages and no load hooks; `ctx unit refs` zero units clears with `ctx unit correct --part=ref_units --set=none`; `ctx unit task drop` without `--reason` records the why as not said and the new act allows an in-hand scope where today's drop refused one; `ctx unit task reopen` maps in progress to `scope park` and done to `scope reopen`, a waiting task refusing as scope reopen refuses waiting; `ctx unit task add` and `task update` with two parts land as one command of acts joined by `+`; `ctx unit finding update` with summary and refs likewise; `ctx unit refs-to` and `ctx unit refers` take `unit#<unit>` for a unit target, `--all` every unit closed included, `--json` the rows as JSON, and a target nothing refers to refuses `ERR_ENTITY_NOT_FOUND` as today's refs-to never returned an empty success.
37. **`ctx rhythm` aliases and a unit's own rhythm.** Ruling L keeps `ctx rhythm` a quiet alias and ruling C makes a unit's own rhythm a record inside its unit while workspace, extension, and builtin rhythms stay files or compiled; `ctx rhythm list` and `ctx rhythm show <name>` have no unit operand. Why no ruling: how a name-only alias resolves a unit's own rhythm and the exact lines the aliases print. Provisional: `ctx rhythm list` lists only the shared levels as today (one line each, then the select line) and names the unit reads in its answer; `ctx rhythm show <name>` shows a workspace, extension, or builtin rhythm whole with no stamp line (stamps gone under ruling F), and a name only a unit's own rhythm carries refuses naming `ctx unit get unit#<unit>/rhythm/<name>`; `ctx rhythm current <unit>` prints exactly the load's `RHYTHM` block (pinned in 1.6 load), the unit's own rhythm named there as the load names it, and with none in force prints today's `rhythm none in force in <unit>` line.
38. **The unit's status words.** The master's answer smaller (2026-12-25, provisional, put to the human with the names; unit-containers NC36, question 34): one pair of words, `active` and `closed`, stored and shown alike, with no separate load or refusal wording (`status: active` in the load, `unit <unit> is closed` in refusals). Why no ruling: the master put the names to the human; the table holds them until the human's word.
39. **The container words.** The master's answer smaller (2026-12-25, provisional, put to the human with the names; unit-containers NC8, question 18): the stored container words are today's words at today's real addresses with no alias: `entry` for a unit's old entries (`unit#<unit>/entry/<slug>`), `journal` for a lane's entries (`unit#<unit>/lane/<lane>/journal/<slug>`), and `gate` for a gate fact (`unit#<unit>/gate/<id>`, a word in advance included, kind `word`); the load labels old entries; no snake-case name of a gate fact, an old entry, or a lane entry stands anywhere. Why no ruling: the master put the names to the human; the table holds them until the human's word.

---

## 7 KEPT ITEMS, DRIFTS, LIMITS

- **Kept items**: `ctx unit list`, `ctx unit diagnose`, `ctx unit migrate --sweep` keep today's surfaces; `ctx lane` and `ctx rhythm` stay quiet aliases; other modules' verbs are unchanged except the docs rows of 2.3 brought to the human ruling of 2026-12-25 and the cross-table rules (the docs keep no order of their own; placing flags and the address by place leave the docs verbs; every docs removal takes a required `--reason=<text>`; `ctx docs ids` keys only keyless contract rules and responsibilities, removing the generated-id record and creating the id-keyed record in one write list, while other keyless or legacy entries keep their generated record ids; the docs nudge reads the kept JSON scopes in hand); the help mechanism's usage lines are declared as `ctx <module> help --usage` prints them; the four stable codes are reused.
- **Two acts in one command** are written with `+` and land whole or not at all; a table row states the single-act form and the `+` form is pinned where the replay used it.
- **The replay's invented flags** (`--plan` on begin, `--line` numbers on plan add and tick, `--later`, `--scope` on plan, park, and gate acts, `--in` on settle, `--from`, `--evidence`, `--sections`, the `NAME: text` report, the load sections, every answer's wording) were invented to play and no design (report SIMULATOR); this table adopts the ones that fit the rulings (`--plan`, `--line`, `--later`, `--in`, `--evidence`, the load sections and the answer wording) and drops `--from`, `--sections`, the `--scope` flags (plan edits take the optional scope operand, the four acts of 1.4 take `--piece`), `--for=workspace`, `--read-at` on unit end, rhythm promote, and the `NAME: text` report (the report is its own act on standard input) by the rulings in section 4.
- **Cross-pass decisions carried in this table**: the stored form is the record grammar of the door table with the JSON-like shapes a view; the trace scope is the full record name; the caller is one line field `kind:id` omitted when unsaid; the removal record's fields are `removed`, `why`, and `at`; the declaration field order is `module`, `parent`, `name`; the fingerprint is bare 64 lowercase hex; the third rule of a declaration is `remove: "never"` with no `kinds` list; a note's standing at birth is `in_front`; a child's finding is a proposal inside its lane that the parent settles in the unit; word fact id `g1` uniformly; repos set by `correct` part `repos` only with the bootstrap alias carrying the old repos argument at birth; references stored as built-in `ref` lines with `correct` part `ref_units` only for a unit's reference units.
- **Limits**: this table designs the commands and their printed text; the containers' fields and moves, the private door's wire and a record's stored form, the hook points, and the docs extension's containers are the other four tables. Whether a fill is wrong is held to the agent's five conditions; the benchmark judges the rest. The command names are for the human's look at STOP ONE; after that they are stored for good.
