# The unit module's containers and the rhythm module's container: fields, ways of change, and scope moves

Table 1 of step two of unit one-wave-records-and-commands. It lists the eight containers the unit module declares (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, and `journal`) and the one container the rhythm module keeps (`rhythm`), every field of each, how each field changes, the moves of each status, one stored example record for each container, and the questions no ruling settles with the dispatcher's provisional answer. The human's rulings of 2026-12-25 (A40) reworked this table: rhythms are records of the rhythm module's one container, each kind has its own update and nothing in a unit is removed or looked at, the lane is one record with its brief, report, and journal entries inside it, a unit is closed by `close` with status `active` or `closed`, and `entry` and `journal` are the stored words. On 2026-12-26 the table is synced to the master's check of steps three to five, the four 2026-12-26 rulings, and step six: the `original` field on the migrated records (`unit`, `scope`, `finding`, `entry`, `lane`, `journal`), the stored field names `status` and `left_why`, the rhythm record's `status` with `origin` and `extension` derived from its name, `remove: "free"` as the declaration's third word beside `never`, reopened scope waiting, scope update on concluded or dropped scopes, unit close requiring its outcome, lane report accepting sections beyond the brief, and rhythm current's completed and stale lines.

## Sources and reading key

- D23: the draft of the verbs, store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23, its parts THE NAMES, THE SET, WHAT IS STORED, READS, KEPT FOR COMPATIBILITY. Where D23 and a ruling differ, the ruling stands (D23 header).
- WORD: unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-names-are-ruled-rhythms-the-acts-that-correct-the-lane-and-two-words, the master's word of 2026-12-25 carrying the four A40 rulings and their ruled names.
- RHYR40: unit#unified-ecosystem/entry/2026-12-25-ruling-rhythms-are-records-the-twin-of-todays-with-two-new-commands, the human's ruling on rhythms as records of the rhythm module's one container.
- UPD40: unit#unified-ecosystem/entry/2026-12-25-ruling-each-kind-has-its-own-update-and-nothing-in-a-unit-is-removed-or-looked-at, the human's ruling on each kind's own update and on remove and looked.
- LANE40: unit#unified-ecosystem/entry/2026-12-25-ruling-the-lane-is-the-twin-of-todays-a-brief-a-journal-and-a-report-with-three-commands, the human's ruling on the lane as one record with brief, report, and journal entries.
- WORDS40: unit#unified-ecosystem/entry/2026-12-25-ruling-a-unit-is-closed-as-today-and-entry-and-journal-are-the-stored-words-the-names-walked, the human's ruling on the unit's close and its status words, and on entry and journal.
- M20: the master detail, store#detail/unified-ecosystem--build-the-record-as-pieces--20, its parts WALKED AT A33, PART 3 SETTLED to PART 10 SETTLED, THE STATEMENT OF THE ONE WAVE'S DESIGN, THE MERGED LIST RULED, THE PLAN OF THE ONE WAVE, and the A33 entries it carries.
- A35RO: the human's ruling entry 2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet, carried in M20 at THE MERGED LIST RULED.
- ML35: the merged list of the ground pass of A35 carried in M20 at THE MERGED LIST OF THE GROUND PASS OF A35, parts A to O, taken as defaults by the A35RO entry; cited as ML35 part <letter>.
- A33 entries: the ruling entries carried in M20, each named where cited: birth time (A33 birth-time entry, 2026-12-19-ruling-a-birth-time-a-change-time-and-a-version-on-every-record), trace (A33 trace entry, 2026-12-19-ruling-the-trace-as-put-in-its-seven-points), private door (A33 private door entry, 2026-12-19-ruling-the-private-door-takes-record-writes-and-no-bundle), declarations (A33 declarations entry, 2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage; A33 rules entry, 2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked), names (A33 names entry, 2026-12-19-ruling-the-shape-of-record-names), renaming (A33 renaming entry, 2026-12-19-ruling-one-renaming-rule-for-names-storage-refuses-and-no-pointer-rewritten), mapping (A33 mapping entry, 2026-12-19-ruling-how-todays-data-maps-into-tomorrows-records).
- TABLE3: one-wave/tables/door-and-record-form.md, the sibling table of step two, cited where this table takes its reserved-area names (`_trace`, `_decl`), the record grammar, the declaration spelling, and the fingerprint spelling.
- MASTER: unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design, the master's check of the five tables with its answers, each provisional and taking the place of the dispatcher's provisional answer on that point; cited as MASTER <point>.
- XPASS: unit#one-wave-records-and-commands/entry/2026-12-25-event-1798186008, the dispatcher's cross-pass decisions; cited as XPASS.
- HOW_PIECES: unit#unified-ecosystem/finding/HOW_PIECES_AS_RECORDS_ARE_BUILT.
- CORR: unit#unified-ecosystem/finding/CORRECTIONS_AS_SETTLED, verdict numbers in parentheses, as amended at A40 (UPD40).
- UVS: unit#unified-ecosystem/finding/UNIT_VERBS_AS_SETTLED, as amended at A40 (LANE40, UPD40).
- TCS: unit#unified-ecosystem/finding/TASK_CARRIES_ITS_STANDING.
- JBN: unit#unified-ecosystem/finding/JOURNAL_BECOMES_NOTES_AND_WAITS.
- RHY: unit#unified-ecosystem/finding/RHYTHMS_AS_SETTLED, as amended at A40 (RHYR40).
- 3R: unit#unified-ecosystem/finding/THREE_RUNG_AUTOMATION_LADDER.
- PER: unit#unified-ecosystem/finding/PERIODS_LEAVE_THE_RECORD.
- MODE: unit#unified-ecosystem/finding/MODE_IS_THE_AGENTS_FACE_OF_THE_RECORD.
- DIG: unit#unified-ecosystem/finding/DIGESTER_CARRIES_THE_CLOSE_SET.
- RLW: unit#unified-ecosystem/finding/RECORD_LOAD_AND_WINDOW_FLOOR.
- SEP: unit#unified-ecosystem/finding/SEPARATION_OF_CORE_AND_APPS_AS_SETTLED.
- SCN: unit#unified-ecosystem/finding/SCENARIOS_OF_THE_VERBS_PLAYED.
- CHECK: unit#one-wave-records-and-commands/finding/WHAT_THE_CHECK_OF_THE_GROUND_HANDS_THIS_WAVE.
- REPLAY: unit#unified-ecosystem/lane/replay-the-scenarios-on-the-draft-of-a35/report, its part DRAFT_QUESTIONS for the reading played where D23 is silent; a reading played is not a ruling.
- CODE: unit#unified-ecosystem/lane/ground-the-one-wave-against-the-code-on-main/report.
- MCHECK: unit#one-wave-records-and-commands/entry/2026-12-26-the-masters-check-of-the-tables-and-of-steps-three-to-five-what-is-off-with-the-masters-answers, the master's check of the tables and steps three to five, its answers taken on 2026-12-26 (except item THREE, ruled at RULED26).
- RULED26: unit#one-wave-records-and-commands/entry/2026-12-26-event-1798287785, the four 2026-12-26 rulings read whole and taken: a doc that does not fit passes conversion and is named; a removed name is free when its container declares `remove: "free"`; the added stored words stand with `status`, `left_why`, and the rhythm record's key-derived origin; and `--child` stays on `ctx unit wait on`.

Each row cites either a ruling (the source address above) or a named choice, written NC<n>. A named choice is the dispatcher's provisional answer, carried as a question for the master in section 5; no row lacks a source.

## 1. Common shape of every record

### 1.1 Mechanical fields on every record of every container

Ruling: M20 PART 3 SETTLED at A33; names opening with an underscore at ML35 part H; the clock one universal reading finer than a second and the caller as an optional pair at ML35 part I; the trace named by the record's name and the version it replaced at M20 PART 4 SETTLED.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | written once by the shared logic at the first write from the clock handed in; a migrated record omits `_born` and `_changed` from its stored bytes where no time is known, never an invented time, and this table's view shows an omitted time as null | `"2026-12-25T09:00:00.000001Z"` | M20 PART 3; ML35 part H (underscore names); M20 PART 7 (migrated carries only what is known) |
| `_changed` | only by its own acts (every write) | every write that changes the record sets it to the clock reading; equals `_born` at birth | `"2026-12-25T10:05:00.000300Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | how the last change came, one of `changed`, `wrong`, `not_said`; `not_said` at birth and on a write that is no update or reopening; an update or a reopening says `changed` or `wrong`, its why going on the trace and not on the record | `"changed"` | M20 PART 3; M20 PART 5 second piece (an update's why goes on the trace); UPD40; CORR (6), (16) |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place, never decreased; the trace is named by the record's name and the version it replaced | `3` | M20 PART 3; M20 PART 4 |

A rule that needs one field's own time declares it as a field of that container (M20 PART 3). The table uses that for `date` on an old entry, the only time known of it (M20 PART 3; M20 PART 7).

### 1.2 Cross-cutting fields

These fields repeat on the containers named in their "on" column; the container tables list them and cite this section. Values in the example column are the values in that container's example record.

| field | on | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- | --- |
| `title` | unit, scope, finding | in place with a trace | given at birth or generated name; the kind's own update on part `title` (`unit update`, `scope update`, `finding update`) | `"Signup form"` | D23 THE NAMES (a display title is a field of its own); UPD40; NC1 (editable through the kind's own update) |
| `ref` lines (built-in, not a declared field) | unit, scope, note, finding, entry, journal | in place with a trace for unit, scope, finding; set at note add and not changed by note update; never changed on entry and journal (old lines carried at migration; a new journal entry's `ref` lines written at birth by `lane record`) | stored as the built-in `ref` lines of TABLE3 2.1 after the declared fields, no declared `refs` field stands (a declared field named `ref` is required, never optional and never a list); written at birth by `scope begin`, `note add`, `finding settle`, `finding replace`, and `lane record` (a new journal entry's `--ref` lines) where the act takes references, and by `scope update` and `finding update` on part `refs`; `unit update` has no `refs` part (`ref_units` only, MASTER check 15), and a unit's grounding ref lines change only through its own update parts that write references (`part_of`) and migration; carried old lines at migration for entry and journal, never rewritten (2.7, 2.9); every act that writes a reference, at birth or by update, refuses a reference to nothing in the core's own decision; printed at the load as one `refs:` line of an in-hand scope and of a standing finding (never what a finding digested, and full addresses kept by the refs form and `--json`), and by `ctx unit get` as `refs` full and `digests` (round four, ruling of 2026-12-28) | `["file#web/src/signup.ts"]` (the view of the built-in `ref` lines) | MASTER smaller (references stored as built-in ref lines, XPASS); CHECK note 1, its lean as provisional answer; UPD40; NC2 (the view spelling and that each kind's update amends references); CORR (15); question 8 |

A lane is one record inside its unit at `<unit>/lane/<lane>`: its brief and report are fields of it, it names the scope it was handed from, its journal entries are records inside it in the `journal` container at `<unit>/lane/<lane>/journal/<slug>`, and nothing else sits inside it. No record carries a `lane` field, and the containers `scope`, `note`, `wait`, and `finding` are declared once under the unit only (LANE40; WORD; UVS (7); question 14). There is no `looked` field on any record: a kind's update still lists what refers to the corrected thing in its answer, and no load line follows referrers (UPD40; CORR (7) as amended).

### 1.3 Reserved-area records: trace and declaration

These are not loadable containers of the unit module. They live in the module's reserved underscore areas (`_trace` for trace records, and for the removal record of the foundation's modules that remove; `_decl` for declaration records, as TABLE3 names them), admitted at storage's front door and known to the sweep, outside every load, listing, and search (M20 PART 4 SETTLED; ML35 part G; CODE BREAKS 4; UPD40).

Trace record (one per change in place; none for a write leaving the bytes equal), all fields never change after the trace lands:

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `record` | never | set when the trace lands | `"unit#signup-form/scope/form-fields"` | M20 PART 4; trace name built from record name and version replaced |
| `version` | never | the version it replaced | `1` | M20 PART 4 point 2 |
| `at` | never | when the change landed, from the clock | `"2026-12-25T09:18:00.000005Z"` | M20 PART 4 |
| `change` | never | `changed`, `wrong`, or `not_said` | `"changed"` | M20 PART 4; A33 birth-time entry |
| `why` | never | the why of an update or reopening, empty where not said | `"phone rule read from the carrier spec"` | M20 PART 4; CORR (6) |
| `part` | never | the part named, an exact stretch replaced, or text added at the end; empty where none | `"plan line 2"` | M20 PART 4 point 3; CORR (12) |
| `caller` | never | one optional line field `kind:id`, omitted when unsaid and never the process id; the view shows the omitted value as null | `null` (omitted; `"harness:ses_01"` when an identity exists) | ML35 part I; M20 PART 4; MASTER smaller (one optional line field kind:id, omitted when unsaid, XPASS); TABLE3 3.2 |
| `unit` | never | the writing unit when known, else null | `"signup-form"` | M20 PART 4 point 3 |
| `scope` | never | the writing scope when known, else null | `"signup-form/scope/form-fields"` | M20 PART 4 point 3; TABLE3 3.2 |
| `fingerprint` | never | the sha256 hex, 64 lowercase hex characters with no prefix, of what stood before | `"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b"` (TABLE3 3.4's pinned trace, over the exact stored bytes of `alpha/scope/begin-the-work`) | M20 PART 4 point 3; CORR (14); TABLE3 3.2, 3.4 |
| `whole` | never | the whole record as it stood, the stored value before the change | the record as it stood (complete exemplar in 4.10) | M20 PART 4 point 3; CORR (3) |

Removal record (one fixed name under the record's name, so a get answers removed and why and a create checks reuse with one read), fields never change: it stays in the foundation for the modules that remove (the store's records and the docs' entries, TABLE3 3), and the unit module writes no removal record; every unit module container is of the kind never removed (UPD40; 3.9).

Declaration record (one per container of every module, in the `_decl` reserved area of its module's namespace, identified by module, parent, and name, names unique per parent; `scope`, `note`, `wait`, and `finding` are declared once, under the unit; `journal` is declared under `lane`; the rhythm module's `rhythm` is a top-level declaration of its own module; declarations are records like any, carrying the mechanical fields of 1.1 after their declared fields, read by one command, checked before a change breaks data, traced when changed by the shared logic; a declaration written by an installer is untraced. The stored spelling is the declaration grammar of TABLE3 4.2 to 4.4: field order `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove`, then the mechanical fields; `fields` is one line per declared field in the field grammar with the trailing word `never` on a field that never changes; `moves` is one line per status move; the third rule is the line `remove` with three words: `remove: "never"` (a thing of this kind is never removed), `remove: "free"` (a removal is allowed and the removed name is free to be written again, born at the version after its last one, the removal record given way in the same write while older traces stay), or no line (a removal is allowed and the name stays retired; RULED26 ruling two); every unit module container (unit, scope, note, wait, finding, entry, lane, journal) and the rhythm module's rhythm carry `remove: "never"`, and the docs extension's 24 containers whose names today's verbs give back carry `remove: "free"` (all but `pitfalls`, whose id retires); references are built-in `ref` lines, never a declared field (a declared field named `ref` is required, never optional and never a list; MASTER check 10); there is no `kinds` list, that list being the misreading of the third rule (MASTER third rule; MASTER smaller; XPASS; TABLE3 4.2 to 4.4). A declaration record also carries the lines `owner`, `state`, and `original` where an old declaration had them, carried by the migration so nothing of old data is lost (MC1 946c6a48; RULED26):

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `module` | never | the owning module | `"unit"` | A33 declarations entry; M20 PART 5; TABLE3 4.2; XPASS (field order module, parent, name) |
| `parent` | never | the container it sits inside; empty at the top | `"unit"` | A33 declarations entry; TABLE3 4.2 |
| `name` | never | the container's name, unique per parent | `"scope"` | A33 declarations entry; TABLE3 4.2 |
| `description` | in place with a trace | changed in place with a trace by the shared logic or a migration step when ctx's own declaration changes | `"a scope of work inside a unit"` | NC6 (declaration fields follow the record rules); TABLE3 4.2 |
| `minting` | never | `given` or `generated` | `"given"` | A33 declarations entry (minting); store container `detail` declares `given`; NC32 (question 31); TABLE3 4.2 |
| `fields` | in place with a trace | changed by the module's declaration update, a migration step when ctx's own declaration changes | `["objective: required line", "criteria: optional line", "plan: optional block", "status: required line one-of waiting|in_hand|concluded|dropped", "part_of: required line", "outcome: optional line", "dropped_why: optional line", "title: optional line", "description: optional line", "details: optional line", "original: optional block never"]` | M20 PART 5; ML35 part H; TABLE3 4.2 (field line grammar, trailing `never` on a field that never changes); UPD40; NC7; question 21 |
| `moves` | in place with a trace | one line per status move: the move's name, `from` the statuses it may start from (`none` for a creating move, alternatives joined by `|`), `to` the status it ends in, and `needs` the fields it requires; names moves, not a face's commands | `["begin from none to in_hand|waiting needs objective", "turn to from waiting to in_hand", "park from in_hand to waiting", "conclude from in_hand|waiting to concluded needs outcome", "drop from waiting|in_hand to dropped needs why", "reopen from concluded|dropped to waiting needs how, why"]` | A33 rules entry; ML35 part H (moves list names moves, not commands); TABLE3 4.2, 4.3 (move line grammar); NC7 |
| `remove` | in place with a trace | the third rule's one line: `remove: "never"` (never removed), `remove: "free"` (the removed name is free to be written again), or absent (a removal is allowed and the name stays retired); every unit module container (unit, scope, note, wait, finding, entry, lane, journal) and the rhythm module's `rhythm` carry `remove: "never"`, and no unit container and no rhythm writes a removal record (3.9, 2.11); the docs containers declare `free` on 24 of 25, `pitfalls` retired (RULED26 ruling two) | `"never"` | M20 PART 5 second piece; A33 rules entry (the third rule is remove: never); UPD40; RHYR40; MASTER third rule (the kinds list is a misreading); TABLE3 4.2, 4.3 |
| `_born`, `_changed`, `_change`, `_version` | as 1.1 | shared logic at every write; declarations are records like any, the mechanical fields stored after the declared fields | `_born "2026-12-25T08:00:00.000000Z"`, `_changed "2026-12-25T08:00:00.000000Z"`, `_change "not_said"`, `_version 1` | M20 PART 3; A33 declarations entry; 1.1; TABLE3 2.1 (mechanical fields after declared fields and ref lines) |

The three rules a declaration states are a field that never changes (the trailing `never` on the field's line in `fields`), the moves of a status (the `moves` line list and section 3), and the removal rule (the line `remove`: `"never"` never removed, `"free"` a removal allowed and the removed name free again, absent a removal allowed and the name retired). Checked in the shared logic, which holds the record as it stood and as it will be, and the reuse refusal reads the declaration; the front door keeps names and shapes (RULED26 ruling two; MASTER third rule; A33 rules entry; M20 PART 5; TABLE3 4.3). The third rule is not a kinds list: the kinds list is a misreading of the third rule (MASTER third rule). No unit module container is removed: a note or a wait is let go, a finding is withdrawn, a scope is dropped, each with its why (UPD40; 3.9). The removal record and its trace stay in the foundation for the modules that remove (TABLE3 3); the unit module writes no removal record, and `ctx rhythm remove` marks the workspace copy out of use without a removal record (RHYR40; 2.11, 3.7, 3.9).

## 2. The containers of the unit module and the rhythm module's container

Container summary:

| container | parent | address form | minting | example record |
| --- | --- | --- | --- | --- |
| `unit` | none | `<unit>` | given | 4.1 |
| `scope` | `unit` | `<unit>/scope/<name>` | given | 4.2 |
| `note` | `unit` | `<unit>/note/<id>` | generated (`n1`, `n2`) | 4.3 |
| `wait` | `unit` | `<unit>/wait/<id>` | generated (`w1`, `w2`) | 4.4 |
| `finding` | `unit` | `<unit>/finding/<NAME>` | given | 4.5 |
| `entry` | `unit` | `<unit>/entry/<slug>` | given (carried old slug) | 4.6 |
| `lane` | `unit` | `<unit>/lane/<name>` | given | 4.7 |
| `journal` | `lane` | `<unit>/lane/<name>/journal/<slug>` | given (carried old slug; new entries per today's lane record rule) | 4.8 |

Beside the unit module's eight containers, the rhythm module keeps its one container `rhythm` in its own namespace and tied to no unit (2.11, example 4.9).

A record's name is its address without the module; containers stay flat and the nesting is carried by the address (A33 names entry; HOW_PIECES point 11 as amended at A33). A lane is one record inside its unit and nothing else sits inside it but its journal entries in the `journal` container at `<unit>/lane/<name>/journal/<slug>`; no record carries a `lane` field, and `scope`, `note`, `wait`, and `finding` are declared once under the unit only (LANE40; WORD; question 14). The stored container words are the ruled ones: `unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, and `journal` for the unit module, with `entry` a unit's old entry and `journal` a lane's journal, new entries and migrated old entries alike; `gate` is gone as a unit container word; `rhythm` is the rhythm module's own container (WORDS40; LANE40; RHYR40; MASTER smaller; XPASS; NC8: every today address real with no alias, the load labelling old entries and lane entries old). Minting: note and wait mint generated ids (`n`, `w`); entry and journal carry given old slugs, and a new journal entry takes its slug by today's lane record rule; the other containers are given names; the rhythm module's rhythm is given (NC32; question 31).

Section numbers 2.6 (the gate container) and 2.10 (the unit module's rhythm container) are retired by A40; the remaining sections keep their numbers because the cross-references name them.

### 2.1 `unit`

Declaration: name `unit`, parent none, minting given, remove: never (a unit is closed by `close`). Moves: begin, close, reopen (section 3.3); `unit update` is not a status move.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:00:00.000001Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T10:05:00.000300Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"changed"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `4` | M20 PART 3 |
| `title` | in place with a trace | born from name; `unit update` on part `title` | `"Signup form"` | D23 THE NAMES; UPD40; NC1; 1.2 |
| `objective` | in place with a trace | `begin` sets; `unit update` on part `objective` | `"Ship the signup form's field checks"` | D23 UNIT begin; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC1 |
| `status` | only by its own acts | `begin` creates `active`; `close` sets `closed`; `reopen` sets `active`; one pair of words, `active` and `closed`, stored and shown alike (ruled, WORDS40; MASTER smaller; XPASS) | `"closed"` | WORDS40; D23 UNIT; section 3.3; question 34 |
| `outcome` | in place with a trace | `close` sets it (required); `reopen` leaves the old text stored and unshown while open; `unit update` edits it | `"Shipped the field checks in release 0.96.0"` | WORDS40; D23 UNIT close; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC9 (reopen clears no text; old outcome stays stored) |
| `part_of` | in place with a trace | `begin` from a scope of another unit sets the other unit's scope address; `unit update` on the connection | `null` | D23 UNIT begin; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection); NC1 |
| `repos` | in place with a trace | `unit update` on part `repos` only; the bootstrap alias carries the old repos argument at birth (XPASS) | `["web"]` | ML35 part K (repos and reference units are fields set by the kind's update); UPD40; MASTER smaller (repos set by unit update part repos only, XPASS); M20 PART 7 (old state's repos carried) |
| `ref_units` | in place with a trace | `unit update` on part `ref_units` only | `[]` | ML35 part K; UPD40; MASTER smaller (XPASS); M20 PART 7 (old reference units carried) |
| `original` | never | an optional block carried by migration holding the old unit fields that fit no declared field; never changed, absent when none | `null` | MCHECK answer one; RULED26 ruling three; MC1 946c6a48 |
| `rhythm_stamp` | only by its own acts | a block of `name`, `step`, and `gate`, set or replaced whole by today's `--rhythm="<name> <N> <GATE>"` flag on any act of ctx unit that writes into the unit and on lane delegate (section 3.7); checked as today against the rhythm copy in effect and the answer prints the next gate; omitted when the unit carries no stamp; the unit's trace holds the earlier stamp, history keeping earlier stamps; read by `ctx rhythm current`; an old unit's last stamp is carried over by migration (2.11, 3.7) | `{"name": "work", "step": 6, "gate": "EXECUTE"}` | RHYR40 point four; WORD; NC38 (field name, block shape, next-gate wording); question 35 |

Its references are built-in `ref` lines (1.2), set by the reference-writing updates and carried at migration; `unit update` has no `refs` part (MASTER check 15; CHECK note 1; NC2; question 8). The stamp is not a reference: `--rhythm` names a rhythm resolved to the copy in effect and is checked as today (RHYR40 point four; 3.7).

### 2.2 `scope`

Declaration: name `scope`, parent `unit`, minting given, remove: never (a scope is dropped, never removed). Moves: begin, turn to, park, conclude, drop, reopen (section 3.1); `scope update` is not a status move. Today's task maps here: TODO waiting, IN_PROGRESS in hand, DONE concluded with the receipt text as outcome, dropped dropped (D23 KEPT FOR COMPATIBILITY; M20 PART 7).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:01:00.000002Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:31:20.004000Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"changed"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `3` | M20 PART 3 |
| `title` | in place with a trace | born from name; `scope update` on part `title` | `"Form fields"` | D23 THE NAMES; UPD40; NC1; 1.2 |
| `objective` | in place with a trace | `begin` sets (required); `scope update` on part `objective` | `"Check every signup field before submit"` | D23 WHAT IS STORED; D23 SCOPE begin; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `criteria` | in place with a trace | `begin` may set; `scope update` on part `criteria` | `"Each field rejects its bad cases"` | D23 WHAT IS STORED; D23 SCOPE begin; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `plan` lines added | only by its own acts | `plan add` appends lines, numbering stable from 1; a line is one of what is left while unticked | `[{"text": "Validate email", "ticked": true}, {"text": "Validate phone", "ticked": false}]` | D23 SCOPE plan add and plan tick; TCS LATER AT A35 (short checklist); D23 WHAT IS STORED |
| `plan` line text | in place with a trace | `scope update` on the named line (`--part=plan --line=<N>`); a wrong line text is edited in place (NC11) | `"Validate phone"` | D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a plan line); D23 SCOPE plan tick; UPD40; NC11 |
| `plan` line tick | in place with a trace | `plan tick` sets ticked true; ticking an already ticked line answers rc 0 saying it is ticked already, nothing refused; `scope update` on the line's tick (`--part=plan --line=<N> --set=ticked|unticked`) takes a mistaken tick back, the master's reading at A40; no separate untick act and no line removal (MASTER smaller; XPASS; UPD40; NC11; question 12) | `false` | D23 SCOPE plan tick; TCS LATER AT A35; MASTER smaller (ticked twice rc 0); UPD40 (tick taken back by scope update); NC11 |
| `status` | only by its own acts | begin, turn to, park, conclude, drop, reopen; ctx turns a waiting scope in hand by itself on the listed acts (section 3.2) | `"concluded"` | D23 SCOPE; D23 WHAT IS STORED; A33 rules entry; ML35 part D; section 3.1 |
| `part_of` | in place with a trace | `begin` sets (filled in as the scope in hand when begun for now, else the unit when none is in hand; said outright as this one or nothing when begun for later); `scope update` on the connection | `"unit#signup-form"` | D23 SCOPE begin; UVS WHAT A SCOPE IS PART OF; REPLAY DRAFT_QUESTIONS 2 (the unit when none is in hand); UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection); question 3 |
| `outcome` | in place with a trace | `conclude` sets (required); `reopen` leaves the old text stored and unshown while open; `scope update` edits it on a concluded scope only, refusing on any other status and naming `ctx unit scope conclude` (round two E, dbd2c5a8) | `"Field checks ship behind the flag"` | D23 SCOPE conclude; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC9 |
| `dropped_why` | in place with a trace | `drop` sets (required); `reopen` leaves it stored and unshown; `scope update` edits it on a dropped scope only, refusing on any other status and naming `ctx unit scope drop` (round two E, dbd2c5a8) | `null` | D23 SCOPE drop; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC9 |
| `description` | in place with a trace | set at birth by `scope begin --description` (an empty value counting as missing), or by `scope update`; carried by migration | `"Extend signup validation"` (the context and the reach of the scope) | M20 PART 7 (old task description carried); UPD40; NC12 (carried as its own field although D23 WHAT IS STORED names fewer); round four, ruling of 2026-12-28 (begin takes it, and neither `description` nor `details` says where a scope stands); question 3 |
| `details` | in place with a trace | set at birth by `scope begin --details` (an empty value counting as missing), or by `scope update`; carried by migration | `"Server rules mirror client ones"` (the specification and how it lands) | M20 PART 7 (old task details carried); UPD40; NC12; round four, ruling of 2026-12-28; question 3 |
| `original` | never | an optional block carried by migration holding the old scope fields that fit no declared field; never changed, absent when none | `null` | MCHECK answer one; RULED26; MC1 946c6a48 |

A scope's references are built-in `ref` lines (1.2), set at birth by `scope begin` (`--ref`) or by `scope update` on part `refs`, and carried by migration from the old task's refs (M20 PART 7; CHECK note 1; commands 1.1 scope begin and its Q11; UPD40; NC2; question 3). A scope in hand prints its references in the load as one `refs:` line last after its notes when it carries any; a scope with none prints no such line, and a waiting, concluded, or dropped scope's line is unchanged (round four, ruling of 2026-12-28). Any act of the scope that writes into the unit may carry `--rhythm` and replaces the unit's `rhythm_stamp`; the scope has no rhythm field (RHYR40 point four; WORD; 2.1, 3.7).

The draft's `begin` says it may say `why`; the merged list ruled at A35 that `begin` takes no `why` (ML35 part N, RULINGS question 18), so no `why` field exists.

### 2.3 `note`

Declaration: name `note`, parent `unit`, minting generated (`n1`, `n2`; NC32; question 31), remove: never (a note is let go, never removed; 3.9; UPD40). Its text never changes; a wrong note is put right by a new note that names it and takes its place in front (D23 NOTE; CORR (19)).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:02:00.000003Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:22:00.000008Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `2` | M20 PART 3 |
| `text` | never | set at `note add`; a wrong text is put right by a new note, never edited | `"Deniz said the phone rule must allow +90 numbers"` | D23 NOTE (a note's text never changes); CORR (19) |
| `said_by` | never | set at `note add`; `human` for the person in the conversation, a name only for someone outside it | `"Deniz"` | D23 NOTE; D23 THE NAMES (the is-human rule) |
| `about` | in place with a trace | `note add` sets (empty list is about no scope, said by naming none); when the new note names `puts_right` and its own about is not named, it takes the puts-right note's about (ML35 part N; REPLAY DRAFT_QUESTIONS 7); `note update` on the connection (`--part=about --set=<scope>[,<scope>...]|none`) | `["unit#signup-form/scope/form-fields"]` | D23 NOTE; UVS (4) and 2026-12-13 ruling; ML35 part N; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection); question 22 |
| `puts_right` | never | set at `note add` when the new note names the note it puts right; the old note's `status` changes in the same write; a new note naming `puts_right` takes that note's about unless its own about is named (ML35 part N) | `null` | D23 NOTE; REPLAY DRAFT_QUESTIONS 7; ML35 part N; NC13 (field spelling); question 22 |
| `status` | only by its own acts | `note let go` (any note whatever it is about, UPD40), put right by a new note (`put_right`), digested by `finding settle` or a scope's conclusion/outcome; natural leave with the last scope it is about or the unit's close is derived at load, not stored | `"digested"` | D23 NOTE; DIG (verdict and A35 additions); UVS (3), (4); UPD40; RULED26 ruling three (`standing` renamed `status`, all kinds one name); NC14 (explicit leaves stored, natural leaves derived) |
| `left_why` | only by its own acts | same acts as `status`; the reason text, complete examples `let go: asked and answered`, `put right by n2`, `digested by finding PHONE_FORMAT` | `"digested by finding PHONE_FORMAT"` | D23 NOTE; RULED26 ruling three (`left` renamed `left_why`, `left` staying the old entry status word alone); NC14 |

A note's references are built-in `ref` lines (1.2), set at `note add` and not changed by `note update`, which takes only `about` (UPD40; provisional; CHECK note 1; NC2; question 8). A child runs no note command inside its lane; a child's records are its journal entries inside the lane (LANE40; 2.8, 2.9).

### 2.4 `wait`

Declaration: name `wait`, parent `unit`, minting generated (`w1`, `w2`; NC32; question 31), remove: never (a wait is let go, never removed; 3.9; UPD40). A wait always says what it is about; the about may be one scope, several, or none said outright (`none`); a lane is never named in `about`, a resend wait naming the lane in `child` by `--child=<lane>` (ruled 2026-12-26, RULED26 ruling four; D23 WAIT; UVS WHAT A WAIT IS ABOUT; 2026-12-13 ruling; 3.5). A wait has no reference lines; it is not in the cross-cutting references row.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:04:00.000004Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:12:00.000009Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `2` | M20 PART 3 |
| `on` | in place with a trace | `wait on` sets (required); `wait update` on part `on` | `"human"` | D23 WAIT on; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC15 (`on` and `for` editable in place); question 16 |
| `for` | in place with a trace | `wait on` sets (required); `wait update` on part `for` | `"the signup copy review"` | D23 WAIT on; UPD40; NC15 |
| `about` | in place with a trace | `wait on` sets (required, empty list is none said outright; one scope or several, never a lane: a resend wait names the lane in `child` by `--child=<lane>`); `wait update` on the connection | `["unit#signup-form/scope/form-fields"]` | D23 WAIT; UVS 2026-12-13 ruling; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; commands 1.2 wait on |
| `status` | only by its own acts | `wait on` creates `open`; `wait arrived` sets `arrived`; `wait let go` sets `let_go`; a closed wait never reopens (a new need is a new wait) | `"arrived"` | D23 WAIT; RULED26 ruling three (`state` renamed `status`); NC16 (closed is final) |
| `what` | in place with a trace | `wait arrived` sets what came, unless a finding settled in the same command carries the words; `wait update` edits it | `"The copy is approved as written"` | D23 WAIT arrived; ML35 part N (an arrival says what came or rides a finding); UPD40; NC17 (`what` editable in place) |
| `read_at` | in place with a trace | `wait arrived` may set where it is read; `wait update` on the reference | `"unit#signup-form/finding/COPY_APPROVED"` | D23 WAIT arrived; D23 FROM OUTSIDE (where what came is read); REPLAY DRAFT_QUESTIONS 4 (optional); UPD40; NC17 |
| `finding` | in place with a trace | `wait arrived` with a finding settled in the same command sets its ref; `wait update` on the reference | `"unit#signup-form/finding/COPY_APPROVED"` | D23 WAIT arrived; D23 FINDING settle (a ruling said once); UPD40; NC17 |
| `child` | never | set at birth in the same write that creates the wait for a handback or a lane's return: the unit or the lane's address `unit#<unit>/lane/<lane>` waited on; also set at birth by the optional `--child=<lane>` flag on `wait on` for a lane sent out again, to the lane's address; never a `wait update` part | `null` | D23 UNIT begin; LANE40; NC18 (field name); commands 1.2 wait on (`--child=<lane>`); RULED26 rulings three and four (2026-12-26) |
| `why` | in place with a trace | `wait let go` sets the reason; `wait update` edits wording | `null` | D23 WAIT let go (with why); UPD40; NC17 |

### 2.5 `finding`

Declaration: name `finding`, parent `unit`, minting given, remove: never (a finding is withdrawn, never removed; 3.9; UPD40). Its fields carry `details: optional block` after `withdrawn_why` and before `original`; the declaration is seeded by `ctx init` and written by `ctx migrate` through the shared declaration builder, with no migrate step added, and a copy migrated at an earlier head keeps its old declaration without the field and refuses setting details as undeclared. Moves: settle, replace, withdraw (section 3.4); `finding update` is not a status move. Findings are always in front and whole; a replaced finding is reachable at its address and no longer loaded (UVS (5); D23 FINDING). A child proposes no finding inside its lane: what it would propose as a finding goes into its report and the parent settles it in the unit (LANE40; UVS (7)). The statement, the reason, and what was ruled out are the truth in front whole; the optional `details` block holds what is behind them, how it came, its cases, and the words of the day, stays out of the load, prints whole by `ctx unit get`, and the load marks that it is present; nothing that binds an act stands in the details alone, and a statement says when its details are to be read (A56 ruling of 2026-12-28; UVS (6)).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:08:00.000006Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:22:00.000008Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"changed"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `2` | M20 PART 3 |
| `title` removed | gone | the finding's own `title` field and `--title` left the record and commands (MASTER check 15): an old carried title lands in the finding's `original` block; no `finding update` part names it | none | MCHECK answer fifteen (TO GO: a title on a finding); MC4a 7e0def05; RULED26 |
| `statement` | in place with a trace | `finding settle` sets (required); `finding update` on the labelled part or exact stretch | `"Phone numbers are stored in E.164 form"` | D23 FINDING settle; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; CORR (1), (12) |
| `said_by` | never (optional line, omitted when not given) | set at `finding settle` and `finding replace` (`human` for the person in the conversation, a name only for someone outside it, as a note's `said_by` in 2.3); never changed, with no `finding update` part for it; said_by is never a part (UPD40) | `"human"` | D23 THE NAMES (the is-human rule); commands 1.2 finding settle and replace (`--said-by` takes `human` or a name), 1.6 get (`said by:`), UPD40; commands Q30 (named choice adopting the replay) |
| `reason` | in place with a trace | `finding settle` sets, required unless notes carry it; `finding update` edits it | `"The carrier API rejects local formats"` | D23 FINDING settle (with its reason or the notes that carry it); UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `ruled_out` | in place with a trace | `finding settle` may set; `finding update` edits it | `"Storing the raw typed string"` | D23 FINDING settle (may say what was ruled out); UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `settled_in` | in place with a trace | `finding settle` sets: the scope in hand when exactly one is in hand (filled in, answer says so), named otherwise, empty at the unit when none; `finding update` on the connection | `"unit#signup-form/scope/form-fields"` | D23 FINDING (master's choice, not ruled: records the scope settled in); REPLAY DRAFT_QUESTIONS 2; UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection) |
| `digests` | in place with a trace | `finding settle` sets exactly the notes and old entries it names (nothing inferred); `finding update` amends the set; each named item leaves the front; on `withdraw` what it digested comes back in front, the set staying stored | `["unit#signup-form/note/n1"]` | D23 FINDING settle; DIG A35 additions; D23 FINDING withdraw; A33 rules move facts on trace; UPD40; NC19 (`digests` amended through `finding update`, not cleared on withdraw) |
| `status` | only by its own acts | `finding settle` creates `stands`; `finding replace` sets `replaced`; `finding withdraw` sets `withdrawn` | `"stands"` | D23 FINDING; UVS (5); section 3.4 |
| `successor` | only by its own acts | `finding replace` sets on each replaced finding the successor's address; never changes after; never an update part | `null` | D23 FINDING replace (a successor takes the place of one or several); UPD40; NC20 (field name) |
| `withdrawn_why` | in place with a trace | `finding withdraw` sets the reason (required); `finding update` edits wording; a withdrawn finding keeps its `details` stored | `null` | D23 FINDING withdraw (with the reason); UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (in place with a trace); NC20; question 28 |
| `details` | in place with a trace | an optional block for the depth behind the statement; set by `finding settle` or `finding replace` on `--details` (an empty value counts as missing; a replaced finding keeps its own details and its successor inherits none unless `--details` is passed) or by `finding update` on part `details` in any of the three granular forms, its trace naming the part `details` (for `--add` and `--replace` the granular label, the history read printing the old details body for all three forms); printed whole by `ctx unit get`, never by the load, which prints one short mark `details: present` when it is non-empty and carries `has_details` true or false in its machine form; nothing that binds an act stands in the details alone, and a statement says when its details are to be read | `"the contract's clause 4 says 26 days; 25 was a misread of the 2025 draft"` | A56 ruling of 2026-12-28 (a finding's optional part for its depth, kept out of the load and marked there); UVS (6) as amended at A56; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (in place with a trace); round four |
| `original` | never | an optional block carried by migration holding the old finding fields that fit no declared field, including an old `title`; never changed, absent when none | `null` | MCHECK answers one and fifteen; MC1 946c6a48; RULED26 |

A finding's references are built-in `ref` lines (1.2), set by `finding settle` and `finding replace` and by `finding update` on part `refs` (M20 PART 7 (findings stay findings); CHECK note 1; UPD40; NC2; question 8). A standing finding prints its references in the load as one `refs:` line after its `said by` line when it carries any and never what it digested; a finding with none prints no such line (round four, ruling of 2026-12-28). A standing finding with `details` prints one short mark `details: present` after its references line and never the details text; a finding with none prints no mark. A lane load prints the same mark and no details text; a referenced unit's ride appends `; details: present` after the statement when the finding carries details and never prints the details text. The load's machine form adds `has_details` true when details are non-empty and false when empty, after `refs` and before the mechanical fields in the finding objects and the inline ride finding objects, and never the details text (A56 ruling of 2026-12-28; round four).

### 2.7 `entry`

Declaration: name `entry`, parent `unit`, minting given (carried old slug; NC32; question 31), remove: never (old entries are never rewritten; every unit module container is never removed). The container word is `entry`, ruled, today's real address `<unit>/entry/<slug>` with no alias, and the load labels its records old entries (WORDS40; MASTER smaller; XPASS; NC8). Old entries are today's journal entries shown apart, never rewritten; their closers still close what they name; an entry still waiting on someone stays an old entry; each keeps its own period field; @anchor lines are dropped by the dry run and counted (JBN (4); M20 PART 7; PER A33 entry; A33 mapping entry). An old entry can be let go, digested by a finding, or digested by a conclusion's outcome (D23 NOTE let go; D23 SCOPE conclude; ML35 part N).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | null, unknown at migration | `null` | M20 PART 3 (a migrated record carries only what is known); ML35 part H (unknown birth) |
| `_changed` | only by its own acts (every write) | shared logic at each write | `null` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `not_said` at migration; `changed`/`wrong`/`not_said` after | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 at migration, then +1 at each change in place | `1` | M20 PART 3; ML35 part H (migrated record at version 1) |
| `what` | never | carried from the entry's WHAT; never rewritten | `"The human's word (2026-12-19, A35): the plan's line is agreed."` | JBN (4); M20 PART 7; CORR (20) |
| `date` | never | the date known from the entry's slug | `"2026-12-19"` | M20 PART 3 (the date in an entry's name is known); PER A33 entry |
| `period` | never | the period field carried from its anchor; the anchor line itself is dropped and counted | `"A35"` | M20 PART 7 (each old entry keeps its own period field); PER A33 entry |
| `group` | never | carried from the entry's GROUP mark | `"build"` | JBN (4); M20 PART 7 |
| `thread` | never | carried from the entry's THREAD mark; an entry waiting stays an old entry | `null` | JBN (4); M20 PART 7 |
| `knowledge` | never | carried from the entry's KNOWLEDGE flag | `false` | JBN (4); M20 PART 7 |
| `rhythm` | never | carried from the entry's RHYTHM stamp as historical data; the migration carries the latest stamped entry's mark onto the unit's `rhythm_stamp` and keeps this carried field (2.1, 3.7) | `"work 6 EXECUTE"` | JBN (4); M20 PART 7; RHYR40 point four; question 35 |
| `closes` | never | carried from the entry's CLOSES lines, each closing what it names | `[]` | JBN (4); M20 PART 7; CORR (20) |
| `supersedes` | never | carried from the entry's SUPERSEDES lines | `[]` | M20 PART 7; CORR (20) |
| `status` | only by its own acts | `old entry let go` sets `left`; `finding settle` or a scope's conclusion or outcome digests sets `digested`; values `in_front`, `digested`, `left` (ruled) | `"in_front"` | D23 NOTE let go; D23 SCOPE conclude; D23 FINDING settle; WORDS40; RULED26 ruling three (`standing` renamed `status`, `left` staying the old entry status word); NC14; question 7 |
| `left_why` | only by its own acts | same acts as `status`; reason text, complete examples `let go: settled by A35`, `digested by finding PHONE_FORMAT`, `digested by the outcome of form-fields` | `null` | D23 NOTE let go; RULED26 ruling three (`left` renamed `left_why`); NC14; question 7 |
| `original` | never | an optional block carried by migration holding the old entry fields that fit no declared field, never changed, absent when none | `null` | MCHECK answer one; RULED26; MC1 946c6a48 |

An old entry's references are built-in `ref` lines (1.2) carried from its REF lines at migration and never rewritten or updated in place (M20 PART 7 (old references carried); JBN (4) (old entries never rewritten); question 7).

### 2.8 `lane`

Declaration: name `lane`, parent `unit`, minting given, remove: never (a lane record is never removed; a lane has no status, no conclude, and no reopen). A lane is one record inside its unit at `<unit>/lane/<lane>`: its `brief` and `report` are fields of it, `handed_from` names the scope it was handed from (or the unit when none was in hand), its journal entries are records inside it in the `journal` container, and nothing else sits inside it. It carries no scope fields (no `status`, `plan`, `criteria`, `outcome`, `dropped_why`, `description`, `details`, `title`, `rhythm`, `looked`), no nested `scope`, `note`, `wait`, or `finding` records, and no `lane` field; its brief holds the parameters today's `ctx lane create` takes, written by `delegate` with its fixed blocks and boundary (LANE40; WORD; UVS (7); question 14). The load naming its lane gives its brief, the scope it was handed from, and the unit findings (LANE40; the entry 2026-12-19-ruling-reads-and-cost-and-the-docs-write-path). The old lane address ending in `recipe` answers with the lane's brief, as the corrective notice reads (MASTER check 17; MC4b).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born`, `_changed`, `_change`, `_version` | as 1.1 | shared logic at every write | `_born "2026-12-25T09:40:00.000020Z"`, `_version 2` | M20 PART 3; 1.1 |
| `brief` | in place with a trace on `delegate --replace` of an unstarted lane, never otherwise | written whole by `delegate`, its fixed blocks (`boundary`, `boot`, `journal`, `report`) in the new commands' words beside the brief parameters (goal, branch, write scope, scope steps, report sections, refs, facts and the rest ctx lane create takes today), fixed at birth; `boot` names the lane load `ctx unit load <unit> --lane=<lane>` and the brief address, `journal` names `ctx unit lane record`, and `report` names `ctx unit lane report` on stdin in the `NAME ::` section grammar; rewritten whole by `delegate --replace` on an unstarted lane (no journal entries and no report) from the flags, every check rerun, its journal and report kept; a started lane's changed brief is a new lane | `{"goal": "Check invoice numbering against the ledger", "branch": ".worktrees/signup-form on branch unit/signup-form at 8dc45b2c, clean", "report_sections": ["VERDICT", "FINDINGS"], "boundary": "never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/invoice-check/; every command through ctx run; never leave a background process", "boot": "your lane's load (ctx unit load invoice-check --lane=invoice-verify); your brief (unit#invoice-check/lane/invoice-verify/brief)", "scope": ["file#web/src/invoice.ts"]}` | LANE40; D23 LANE delegate; ML35 part L (delegate writes the recipe's fixed blocks, the boundary among them); commands 1.3 lane delegate and ruling L (`--replace` on an unstarted lane); NC25 (`brief` fixed at birth, rewritten whole by `delegate --replace` on an unstarted lane, every check rerun, journal and report kept; a started lane's changed brief is a new lane); round two F (603871bb: fixed `boot`, `journal`, and `report` blocks and the prompt naming the lane load) |
| `report` | in place with a trace | written whole on standard input in today's section grammar (a section opening at column 0 as its name and two colons); refused when empty or whitespace-only and when it lacks any section the brief names or leaves it empty; sections beyond the brief's are kept as written, text before the first section head is kept under `REPORT` (`BODY` when a section is named `REPORT`), a body with no section head at all is kept whole under `REPORT`, and a repeated section's last head wins (MCHECK answer seven; MC4b 11e1e56b); stored as labelled parts, its sections addressable as an address's last segment; its landing is the lane's return, closing the parent's wait on the lane as arrived and naming where the report is read, shown as new at the parent's load until the parent acts; a report written again replaces the previous one with a trace and checks the same sections | `{"VERDICT": "done: invoice ids match the ledger", "FINDINGS": "none"}` | LANE40; ML35 part L (report's sections labelled parts addressable as an address's last segment); D23 LANE report (refused while report empty or lacks a named section); UVS A LANE'S REPORT; NC26 (`report` stored as a map of section name to text, landing semantics); question 13 |
| `handed_from` | never after birth | set by `delegate` to the scope in hand when exactly one is in hand, the scope named otherwise, or the unit when none is in hand; never changed after | `"unit#signup-form/scope/form-fields"` | LANE40; D23 LANE delegate; ML35 part L; REPLAY DRAFT_QUESTIONS 2; NC41 (`handed_from` field name, brief and report shapes, landing semantics); question 17 |
| `original` | never | an optional block carried by migration holding the old lane fields that fit no declared field; never changed, absent when none | `null` | MCHECK answer one; RULED26; MC1 946c6a48 |

### 2.9 `journal`

Declaration: name `journal`, parent `lane`, minting given (carried old slug; a new entry takes its slug by today's lane record rule; NC32; question 31), remove: never (old lane entries are never rewritten; every unit module container is never removed). The container word is `journal`, ruled, today's real address `<unit>/lane/<name>/journal/<slug>` with no alias, and the load labels migrated records old entries (WORDS40; LANE40; MASTER smaller; XPASS; NC8). The container is a lane's journal: new entries written by `ctx unit lane record` and migrated old entries alike sit inside the lane at `<unit>/lane/<lane>/journal/<slug>`, never rewritten (LANE40; A33 names entry; M20 PART 7; M20 PART 6). A new entry holds `what` (never changed), `date`, built-in `ref` lines, and its `thread` line when it says what it awaits (provisional), with no `period` and no `group`; a migrated old entry keeps its carried fields.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | null, unknown at migration | `null` | M20 PART 3; ML35 part H |
| `_changed` | only by its own acts (every write) | shared logic at each write | `null` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `not_said` at migration | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 at migration | `1` | M20 PART 3; ML35 part H |
| `what` | never | carried from the lane entry's WHAT; on a new entry written by lane record, never changed | `"Read the ledger schema and mapped invoice ids"` | M20 PART 7 (lane entries old lane entries inside it); LANE40 |
| `date` | never | date known from the entry's slug; a new entry's date from the local date lane record sends | `"2026-12-19"` | M20 PART 3; M20 PART 7; LANE40 |
| `period` | never | carried from its anchor; the anchor line dropped and counted; absent on a new entry | `"A35"` | M20 PART 7 (period markers dropped, old entries keep their period); PER A33 entry; LANE40 |
| `group` | never | carried from GROUP on a migrated old entry only; a new entry written by `lane record` carries no group (MASTER check 15: a group on a new journal entry is TO GO, kept only on a migrated one) | `"build"` | M20 PART 7; LANE40; MCHECK answer fifteen |
| `thread` | never | carried from THREAD; a new entry may set what it awaits when it says so (provisional) | `null` | M20 PART 6; M20 PART 7; LANE40; NC41; question 13 |
| `ref` lines (built-in, not a declared field) | never on a migrated old entry; written at birth on a new entry | carried from an old entry's REF lines and never rewritten; a new entry's `--ref` lines written by lane record and checked in the core's decision | `[]` (old entry); `["file#web/src/invoice.ts"]` (new entry) | LANE40; M20 PART 7; CHECK note 1; NC2; question 8 |
| `original` | never | an optional block carried by migration holding the old lane entry fields that fit no declared field, including an old rhythm mark, knowledge flag, or closing line; never changed, absent when none | `null` | MCHECK answer one; RULED26; MC1 946c6a48 |

Its references are built-in `ref` lines (1.2): carried from an old entry's REF lines and never rewritten, or written by lane record on a new entry (LANE40; M20 PART 7); it has no `looked` field and no `lane` field, its lane being its parent and its name `<unit>/lane/<lane>/journal/<slug>`.

### 2.11 `rhythm` (the rhythm module's container)

Declaration: name `rhythm`, module `rhythm`, parent none, minting given, remove: never (a record is never deleted; remove marks out of use). The rhythm module keeps one container `rhythm` in its own namespace beside the units and tied to no unit; one record for each copy: a workspace copy keyed `<name>` (address `rhythm#<name>`) and an extension copy keyed `<extension>/<name>` (address `rhythm#<extension>/<name>`, the extension's name as its manifest declares, for example `docs-discipline`), with the rhythm module's data key line admitting one or more segments, `key: <name...>` (RHYR40; WORD; NC39; question 36). The one builtin rhythm (`authoring`) stays in the binary and is no record; no command writes an extension's or the builtin's copy (RHYR40 point one). Shadowing order is the workspace's copy above an extension's copy above the builtin; among extension copies the extension name in byte order first wins; a rhythm named in a stamp or a command always resolves to the highest copy of `<name>` whose `status` is `in_use`, so an out-of-use workspace copy is skipped and a copy under it, if one exists, shows again (RHYR40; NC39). `ctx rhythm list`, `ctx rhythm show`, and `ctx rhythm current` read these records as today's surface; `write` takes the workspace's own copy whole on standard input in the text show prints, made or replaced, refused when the text is no rhythm; `remove` marks the workspace's copy out of use, keeps the record, burns no name, and a later `write` brings the same record back; no removal record is written (RHYR40 point three; WORD; 3.7). An extension's rhythms are written as records by its install and update and removed by its uninstall, by the installer, untraced like the declarations it writes; the migration turns the workspace's and the installed extensions' rhythm files into records, and the builtin is not migrated (RHYR40 point two; WORD; 3.7; question 39).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:50:00.000022Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:50:00.000022Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `1` | M20 PART 3 |
| `name` | never | the rhythm's own name, the last segment of its address, equal to the `@rhythm <name>` line of the text; written by `ctx rhythm write` or the installer | `"work"` | RHYR40 point one; WORD; NC39; 2.11 |
| `use_when` | in place with a trace | the trigger text of the text's `use when:` line; written whole by `ctx rhythm write` (workspace copy) or the installer (extension copy) | `"a work request arrives in a workspace with a docs corpus and no other rhythm matches"` | RHYR40 point one; NC28; NC39; question 36 |
| `activation` | in place with a trace | `propose` or `auto`; written whole by `ctx rhythm write` or the installer | `"propose"` | the workspace laws' rhythm contract (`@rhythms` activation: propose|auto); RHYR40; NC28; NC39; question 36 |
| `steps` | in place with a trace | ordered steps, each `{gate, outcome}` with gate uppercase letters, underscores, or plus and outcome the text after the colon; no holder stored, since gates and the human's yes stay a step's own words and the laws; written whole by `ctx rhythm write` or the installer | `[{"gate": "GATHER", "outcome": "the user's intent, constraints, and pointers, plus a recon subagent's facts and open questions; the repo only for what the docs lacked"}, {"gate": "DISCUSS", "outcome": "the dialogue; revealed facts, constraints, and decisions journal as they surface"}]` | RHYR40 point one and point five; WORD; NC28; NC39; question 36 |
| `lines` (the standing lines) | in place with a trace | optional ordered list of `{name, text}` standing lines as today's two-space indented lines after the steps (`ground:`, `load:`, and any other), printed by show after the steps in stored order; written whole by `ctx rhythm write` or the installer | `[{"name": "ground", "text": "the rules live in the docs laws and, when the workspace keeps one, its own conventions (ctx docs query workspace --rules); the grammar is enforced by the ctx docs write verbs"}]` | RHYR40 (standing lines stored as lines of their own beside the steps); WORD; NC39; question 36 |
| `status` | in place with a trace | `in_use` at birth; `ctx rhythm remove` sets `out_of_use` on the workspace copy; `ctx rhythm write` sets `in_use` again on the same record; an extension copy is removed by its uninstall and the builtin stays in the binary | `"in_use"` | RHYR40 point three; WORD; RULED26 ruling three (`standing` renamed `status`); NC39; question 36 |

No `origin` or `extension` field is stored (RULED26 ruling three): a record's key gives its origin and extension (`<name>` is the workspace copy, `<extension>/<name>` is an extension's copy whose extension is the first segment); the builtin is compiled in and no record.

## 3. Status moves

### 3.1 Scope statuses and moves

Statuses: `waiting` (open, not in focus), `in_hand` (open and in focus, today's in progress), `concluded`, `dropped` (D23 THE NAMES and SCOPE; D23 WHAT IS STORED). Every move is one write; `_version` increases and the trace holds the whole record as it stood (M20 PART 3; M20 PART 4). A move's facts that are an update's fact (changed or wrong with its why) go on the trace and not on the record (A33 rules entry; UPD40). The needs column names the fields a move requires; the fills column names the fields it writes. Command examples in section 3 are illustrative shapes; the spellings of commands and flags are the contract of table 2 (`one-wave/tables/commands.md`), and no flag contract is claimed here.

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `begin` | none | `in_hand` (default) or `waiting` (marked for later) | `objective`; optional `criteria`, `description` (the context and the reach of the scope), `details` (the specification and how it lands), `plan`, reference lines (`--ref`), each of `description` and `details` counting an empty value as missing; `part_of` filled in as the scope in hand when begun for now (else the unit when none in hand), and said outright as this one or nothing when begun for later; no `why` | `objective`, `status`, `part_of`; optional `criteria`, `description`, `details`, `plan` lines unticked, reference lines; `title` born from the name; `_born` = `_changed`, `_version` 1 | `scope begin signup-form form-fields --objective="Check every signup field before submit" --criteria="Each field rejects its bad cases" --description="Extend signup validation" --details="Server rules mirror client ones" --plan="Validate email\nValidate phone"` lands `status: "in_hand"`, `part_of: "unit#signup-form"`, `description: "Extend signup validation"`, `details: "Server rules mirror client ones"`, `_version: 1` | D23 SCOPE begin; ML35 part N (begin takes no why); A33 rules entry (creating is a move too, as a scope begun in focus or later); UVS (2), (6), (7); TCS; REPLAY DRAFT_QUESTIONS 2 (part_of fallback to the unit); round four, ruling of 2026-12-28 (begin takes `--description` and `--details`, each landing with the scope in its one write, and neither says where a scope stands); question 3 |
| `turn to` | `waiting` | `in_hand` | the scope named in the operand, existing and waiting; a scope in hand, concluded, or dropped refuses (commands 1.1 scope turn-to) | `status` = `in_hand`; `_changed`, `_version` +1 | `scope turn-to signup-form old-invoices` lands `status: "in_hand"`, `_version: 2` | D23 SCOPE turn to; ML35 part D (turn to stays the one explicit act); commands 1.1 scope turn-to (named operand, waiting only) |
| `park` | `in_hand` | `waiting` | the scope named or filled from the one in hand | `status` = `waiting`; `_changed`, `_version` +1 | `scope park signup-form form-fields` lands `status: "waiting"`, `_version: 2` | D23 SCOPE park; D23 THE NAMES (park); 3R (rare, a miss costs only tokens) |
| `plan add` (not a status move; may turn a waiting scope) | `waiting` or `in_hand` (status unchanged when in hand) | `in_hand` when it was `waiting` | the scope and `--line` (one or more lines) | appends unticked plan lines; when it was `waiting`, `status` = `in_hand`; `_changed`, `_version` +1 | `plan add signup-form form-fields --line="Validate phone"` lands a new line 2 unticked | D23 SCOPE plan add; ML35 part D (a plan edit turns a waiting scope); TCS LATER AT A35 |
| `plan tick` (not a status move; may turn a waiting scope) | `waiting` or `in_hand` | `in_hand` when it was `waiting` | the scope and `--line=N` (one or more, existing numbers); a line already ticked answers rc 0 saying it is ticked already, nothing refused; a mistaken tick is taken back by `scope update` (`--part=plan --line=<N> --set=unticked`; UPD40) | sets `plan[].ticked` true; when it was `waiting`, `status` = `in_hand`; `_changed`, `_version` +1 | `plan tick signup-form form-fields --line=1` lands line 1 ticked | D23 SCOPE plan tick; ML35 part D (a plan edit turns a waiting scope); TCS LATER AT A35; MASTER smaller (ticked twice rc 0); UPD40 (tick taken back by scope update) |
| `conclude` | `in_hand`, or `waiting` (ctx concludes it directly and does not turn it in hand; a waiting scope's conclusion tells `scope-concluded` alone, MCHECK answer four) | `concluded` | `outcome` required; `criteria` shown met where criteria are set (shown in the answer, not stored; question 11); refused over an open wait about it or an open part; may name old entries its outcome digests | `status` = `concluded`, `outcome`; notes about it leave the front (and old entries it digests); `_changed`, `_version` +1; answer lists notes leaving, findings settled in it, and plan lines not ticked | `scope conclude signup-form form-fields --outcome="Field checks ship behind the flag" --met="each bad case rejected by test" --digests="unit#signup-form/entry/2026-12-19-event-1798000000"` lands `status: "concluded"`, `outcome`, `_version: 3` | D23 SCOPE conclude; D23 WHAT IS STORED; UVS (3); ML35 part D and D23 SCOPE turn to (its conclusion turns a waiting scope); D23 READS; RHYR40 (gates not stored); NC29 (single write and wording; question 25) |
| `drop` | `waiting` or `in_hand` | `dropped` | `why` required; refused over an open wait about it or an open part (default N) | `status` = `dropped`, `dropped_why`; notes that leave with it; `_changed`, `_version` +1 | `scope drop signup-form form-fields --why="superseded by signup-form-v2"` lands `status: "dropped"`, `dropped_why`, `_version: 2` | D23 SCOPE drop (needs the reason; address still answers); ML35 part N (drop refused over an open wait or part as conclude is); REPLAY DRAFT_QUESTIONS 12 |
| `reopen` | `concluded` or `dropped` | `waiting` (MCHECK answer sixteen; ctx turns it in hand when work lands in it) | says `changed` or `wrong` with its why (the why goes on the trace); a note that left only because of that conclusion or drop returns in front (derived) | `status` = `waiting`; old `outcome` or `dropped_why` stays stored and unshown while open (NC9); `_changed`, `_change` `changed`/`wrong`, `_version` +1 | `scope reopen signup-form form-fields --changed="the flag must wait for legal review"` lands `status: "waiting"`, `_version: 4` and answers `it is waiting; its outcome stays in its history` | D23 SCOPE reopen; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (says changed or wrong, with why); REPLAY DRAFT_QUESTIONS 9; MCHECK answer sixteen (lands waiting); NC30; NC9 |
| `scope update` (not a status move; the update that takes a plan line's tick back turns a waiting scope as a plan edit does) | any status, concluded and dropped included (MCHECK answer six: a concluded or dropped scope takes the same parts without reopening, its status moving only by its own acts; `outcome` is gated to a concluded scope and `dropped_why` to a dropped scope, round two E, dbd2c5a8); a waiting scope is not turned in hand except by the unticked plan line update (`--part=plan --line=<N> --set=unticked`, provisional); a `--set=ticked` update and every other scope update leave a waiting scope waiting | same unless the unticked plan line update turns it to `in_hand` | names the scope (or fills it from the scope in hand) and exactly one labelled part (`objective`, `criteria`, `description`, `details`, plan line text or tick, `outcome`, `dropped_why`, `part_of`, `refs`, `title`), one granular form (`--replace`/`--with`, `--add`, `--set`) and `--changed` or `--wrong` with its why; a closed unit accepts only wrong (CORR verdict 11; MASTER check 17: not provisional); reference-valued parts checked in the core's decision; `outcome` refuses unless the stored status is `concluded` (`ERR_INVALID_TRANSITION`), `dropped_why` unless `dropped` | changed part; `_change` `changed`/`wrong`, why on trace, `_changed`, `_version` +1; answer states the part, before and now, trace, and `what refers to it: <addresses>` (omitted when nothing refers to it); no looked field, no corrected-since load line | `scope update signup-form form-fields --part=plan --line=2 --set=unticked --changed="line 2 was done before the plan was written"` lands line 2 unticked | UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; CHECK note 1; NC11; NC40; question 37 |

Any act of the scope that writes into the unit may carry `--rhythm` and replaces the unit's `rhythm_stamp` (RHYR40 point four; WORD; 3.7).

### 3.2 Acts that turn a waiting scope in hand by themselves

ML35 part D and D23 SCOPE turn to: ctx turns a waiting scope in hand by itself, saying so in its answer, when one of these acts lands; a note or a wait about it does not turn it. The list is the ruling's closed list; no other act turns a scope (UPD40; NC31 for the updates not turning, except the unticked plan line update; question 15).

| act | when it names a waiting scope | what it fills | ruling |
| --- | --- | --- | --- |
| `plan add`, `plan tick` | the plan edit names the scope | `status` = `in_hand`, plus its plan change | D23 SCOPE turn to; ML35 part D; TCS |
| `scope begin` of a part in it | the new scope's `part_of` is that scope (a part begun in it) | the parent's `status` = `in_hand` | D23 SCOPE begin; D23 SCOPE turn to; ML35 part D |
| `finding settle` in it | `settled_in` is the scope (filled in when one in hand, or named) | `status` = `in_hand`, plus the finding | D23 SCOPE turn to; D23 FINDING; ML35 part D |
| `lane delegate` from it | the lane's `handed_from` is the scope handed from | the parent scope's `status` = `in_hand`, plus the lane and its wait | D23 LANE delegate; LANE40; ML35 part D |
| not turning: the scope's own `conclude` | concluding a waiting scope | no turn and no `is in hand now` line: the answer is the ordinary conclusion; a waiting scope concluded tells `scope-concluded` alone (MCHECK answer four; MC4a 7e0def05) | MCHECK answer four; MC4a 7e0def05 |
| `scope update` taking a plan line's tick back (`--part=plan --line=<N> --set=unticked`) | only the unticked plan line update on a waiting scope turns it; a `--set=ticked` update and every other scope update leave a waiting scope waiting (provisional) | `status` = `in_hand` when it was `waiting`, plus its plan change | UPD40; NC40; question 15; commands 1.1 scope update, question 48 |
| not turning: `note add`, `wait on`, `conclude`, the kind updates (`unit update`, `scope update` except the unticked plan line update, `note update`, `wait update`, `finding update`), `drop`, `park` | a plain note or a wait about it, an update | nothing; status unchanged | ML35 part D (a note or a wait does not); REPLAY DRAFT_QUESTIONS 1 (played drop, park, and notes as not turning); UPD40; NC31; question 15 |

### 3.3 Unit moves

A unit's status is one pair of words, `active` and `closed`, stored and shown alike, ruled by the human (WORDS40; MASTER smaller; XPASS; question 34).

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `begin` | none | `active` | `objective`; when begun from a scope of another unit, `part_of` is that scope and the same write gives that scope a wait on the new unit about that scope; no first note by default, one may ride in the same command; no `why` | `objective`, `status` = `active`, `title` born from the name, `_born`, `_version` 1; optional `part_of`; an optional note in the same write | `unit begin signup-form --objective="Ship the signup form's field checks"` lands `status: "active"`, `_version: 1` | D23 UNIT begin; UVS (6); JBN; SCN (a new unit gets no first note by default); ML35 part N; NC1; 2.1 |
| `close` | `active` | `closed` | `outcome` required; refused over an open scope or an open wait, a wait about none included; hands back in the same write when the unit is part of a scope elsewhere, the outcome arriving on that scope's wait and closing it; notes still in front leave (derived natural leave, not a stored write; NC14; question 6) | `status` = `closed`, `outcome`; the other unit's wait closes; `_changed`, `_version` +1 | `unit close signup-form --outcome="Shipped the field checks in release 0.96.0"` lands `status: "closed"`, `outcome`, `_version: 4` | WORDS40 (close, today's word); D23 UNIT close; UVS (6); ML35 part N (board answers as the load, close refusing without outcome); NC14; question 6; section 4.1 |
| `reopen` | `closed` | `active` | at most one of `--changed` or `--wrong` with its why, optional and recorded as `not_said` when absent (MCHECK answer five; MC4a 7e0def05); why on the trace | `status` = `active`; `_change` = changed, wrong, or `not_said`; old `outcome` stays stored and unshown while open (NC9); `_changed`, `_version` +1 | `unit reopen signup-form --wrong="the flag waited for review"` lands `status: "active"`, `_version: 5`; the bare call lands `_change: "not_said"` and answers `reopened unit signup-form: not said` | MCHECK answer five (optional, not_said when absent); D23 UNIT reopen; REPLAY DRAFT_QUESTIONS 9; NC30 (lands active); NC9 |
| `unit update` (not a status move) | any status; a closed unit accepts only wrong | same | names the unit and exactly one labelled part (`objective`, `title`, `outcome`, `part_of`, `repos`, `ref_units`; `refs` left by MASTER check 15), one granular form (`--replace`/`--with`, `--add`, `--set`) and `--changed` or `--wrong` with its why; reference-valued parts checked in the core's decision; status is not a part (close and reopen own it) and `rhythm_stamp` is not a part (the `--rhythm` flag owns it) | changed part; `_change` `changed`/`wrong`, why on trace, `_changed`, `_version` +1; answer states the part, before and now, trace, and `what refers to it: <addresses>` (omitted when nothing refers to it); no looked field, no corrected-since load line | `unit update signup-form --part=repos --set=web --wrong="the repos field named the wrong repo"` lands `repos: ["web"]` | UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; CHECK note 1; NC40; question 37 |

Any act that writes into a unit (begin, close, reopen, update) may carry `--rhythm` and sets or replaces its `rhythm_stamp`; the trace holds the earlier stamp, so the unit's history keeps earlier stamps (RHYR40 point four; WORD; 3.7).

### 3.4 Finding moves

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `settle` | none | `stands` | `statement` and (`reason` or the notes that carry it; refused with neither); optional `ruled_out`, `details` (an empty value counts as missing), `said_by`, reference lines, `digests`, `in`; no `--title` (MCHECK answer fifteen); `settled_in` filled in as the scope in hand when exactly one, named otherwise, empty at the unit when none | `statement`, `said_by`, `reason`, `ruled_out`, `settled_in`, `digests`, optional `details` block, `status` = `stands`, its reference lines; named notes and old entries leave the front; answer shows the other live notes about the same scope as there are also these | `finding settle PHONE_FORMAT --statement="Phone numbers are stored in E.164 form" --reason="The carrier API rejects local formats" --digests="n1"` lands `status: "stands"`, `_version: 1` | D23 FINDING settle; DIG; D23 FINDING (master's choice, not ruled: settled_in); REPLAY DRAFT_QUESTIONS 2; ML35 part N; UPD40; question 8; A56 ruling of 2026-12-28 (`--details`) |
| `replace` | `stands` on one or several findings | replaced findings `replaced`; a new successor `stands` | `replaces` (one or several standing findings), `statement`, and `reason` or the notes that carry it (`digests`), refused with neither; optional `ruled_out`, `details` (landing on the successor, an empty value counts as missing), `said_by`, reference lines, `in`; no `--title` | on each replaced: `status` = `replaced`, `successor` = the new finding's address, its own details kept; the new finding as `settle` fills it, inheriting no details unless `--details` is passed | `finding replace PHONE_FORMAT_V2 --replaces=PHONE_FORMAT --statement="Phone numbers are stored as E.164 with a leading plus" --reason="The carrier API rejects local formats"` lands old `status: "replaced"`, `successor`, `_version: 2` | D23 FINDING replace; UVS (5); DIG; question 8; A56 ruling of 2026-12-28 (`--details`, replaced keeps its details, successor inherits none unless passed) |
| `withdraw` | `stands` | `withdrawn` | `why` required | `status` = `withdrawn`, `withdrawn_why`; what it digested comes back in front (notes and old entries restored by the same act); its `details` stay stored and print by `ctx unit get` only; `_changed`, `_change`, `_version` +1 | `finding withdraw PHONE_FORMAT --why="the rule was never settled"` lands `status: "withdrawn"`, `withdrawn_why`, `_version: 3` | D23 FINDING withdraw; DIG; UPD40; NC19; A56 ruling of 2026-12-28 (details kept) |
| `finding update` (not a status move) | any status; a closed unit accepts only wrong (CORR verdict 11; MASTER check 17: not provisional) | same | names the finding and exactly one labelled part (`statement`, `reason`, `ruled_out`, `details`, `settled_in`, `digests`, `refs`, `withdrawn_why`), one granular form and `--changed` or `--wrong` with its why; `said_by`, `status`, and `successor` are never parts; reference-valued parts checked in the core's decision; today's old `finding update` flags stay a quiet alias with changed or wrong `not_said`, old and new told apart by flags, `--details` a new flag only; `--rhythm` is not a new flag and passes through the old alias without switching old or new, stamping the unit on any act that writes into the unit (provisional) | changed part; `_change` `changed`/`wrong`, why on trace, `_changed`, `_version` +1; `details` takes any of the three granular forms and its trace names the part `details`, shown by ctx unit history with the old block body; answer states the part, before and now, trace, and `what refers to it: <addresses>` (omitted when nothing refers to it); no looked field, no corrected-since load line | `finding update signup-form PHONE_FORMAT --part=reason --replace="The carrier API rejects local formats" --with="The carrier requires E.164" --changed="the carrier's spec was re-read"` lands the new reason | UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; CHECK note 1; NC40; question 37; A56 ruling of 2026-12-28 (`details` a part in its three forms with changed or wrong and its why) |

### 3.5 Wait moves

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `wait on` | none | `open` | `on` and `for`; `about` required (one scope, several, or `none` said outright; refused without it; never a lane); `read_at` is set on arrival, not at wait on; optional `--child=<lane>` sets `child` at birth to the lane's address for a lane sent out again, and `child` is also set by the same write when a unit begin from a scope or a delegate creates the wait | `on`, `for`, `about`, `status` = `open`; `child` when created by a handback or a delegate, or by the `--child=<lane>` flag; blocks the conclusion of every scope it is about and, about none, only the unit's close | `wait on signup-form --on=human --for="the signup copy review" --about=form-fields` lands generated wait `w1`, `status: "open"`, `_version: 1` | D23 WAIT on; UVS WHAT A WAIT IS ABOUT; 2026-12-13 ruling; D23 UNIT begin; LANE40; NC18; cross-pass decision (resend wait by `--child=<lane>`, the wait's `child` the lane's address; commands 1.2 wait on); RULED26 ruling four (2026-12-26); question 8 |
| `arrived` | `open` | `arrived` | what came (`what`), or a finding settled in the same command which carries the words (one of the two required); optional `read_at`; closes the wait for every scope it is about; a wait about a scope does not turn that scope in hand; a lane report's landing closes the parent's wait on the lane as arrived | `status` = `arrived`, `what`, `read_at`, `finding` when it rides; the same write settles the finding; `_changed`, `_version` +1 | `wait arrived signup-form w1 --what="The copy is approved as written" --read-at=unit#signup-form/finding/COPY_APPROVED` lands `status: "arrived"`, `_version: 2` | D23 WAIT arrived; ML35 part N (an arrival says what came or rides a finding); ML35 part D (a wait does not turn a scope); LANE40; REPLAY DRAFT_QUESTIONS 4; question 8 |
| `let go` | `open` | `let_go` | `why` required; closes it for every scope it is about | `status` = `let_go`, `why`; `_changed`, `_version` +1 | `wait let-go signup-form w1 --why="no copy review falls to us"` lands `status: "let_go"`, `why` | D23 WAIT let go; UVS WHAT A WAIT IS ABOUT; UPD40 |
| `wait update` (not a status move) | any status, a closed wait keeping its status (its fields remain editable with a trace, provisional) | same | names the wait and exactly one labelled part (`on`, `for`, `about`, `what`, `read_at`, `finding`, `why`), one granular form and `--changed` or `--wrong` with its why; `status` is not a part (arrived and let go own it) and `child` is never a part; reference parts checked in the core's decision | changed part; `_change` `changed`/`wrong`, why on trace, `_changed`, `_version` +1; answer states the part, before and now, trace, and `what refers to it: <addresses>` (omitted when nothing refers to it); no looked field, no corrected-since load line | `wait update signup-form w1 --part=why --set="the copy review moved to next week" --changed="the review date moved"` lands the new why | UPD40; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; CHECK note 1; NC40; question 37 |

### 3.6 Note and old entry front moves

| act | on | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `note add` | note | none | `status: in_front` | `text`; optional `said_by`, `about` (empty list when none named), `puts_right` (when named, the new note takes that note's about unless its own about is named; ML35 part N), reference lines | `text`, `said_by`, `about`, `puts_right`, `status` = `in_front`, its reference lines, `_version` 1; when `puts_right` names a note, that note becomes `put_right` with `left_why` | `note add signup-form --what="Deniz said the phone rule must allow +90 numbers" --about=form-fields --said-by=Deniz` lands generated `n1`, `status: "in_front"`, `_version: 1` | D23 NOTE add; UVS (4); ML35 part N; MASTER smaller (note status in_front, XPASS); RULED26 ruling three; question 22 |
| `note let-go` | note | `status: in_front` (any note whatever it is about, UPD40) | `status: let_go` | `why` required; any note whatever it is about may be let go, a note about an open scope included (UPD40) | `status`, `left_why`; `_changed`, `_version` +1 | `note let-go signup-form n2 --why="asked and answered"` lands `status: "let_go"`, `left_why: "let go: asked and answered"` | D23 NOTE let go; UPD40 (a note let go whatever it is about); REPLAY DRAFT_QUESTIONS 8 |
| put right | note | `status: in_front` | `status: put_right` | a new note names it in `puts_right`; the new note takes its about unless its own about is named (ML35 part N) | `status`, `left_why` = `put right by n2`; `_changed`, `_version` +1 | `note add signup-form --what="Deniz's phone rule covers +90 numbers" --puts-right=unit#signup-form/note/n1` lands generated `n2` `status: "in_front"`; n1 `status: "put_right"`, `left_why: "put right by n2"` | D23 NOTE add; CORR (19); REPLAY DRAFT_QUESTIONS 7; ML35 part N; question 22 |
| digest | note or entry | in front | `status: digested` | a `finding settle` names it in `digests`, or a scope's `conclude` names old entries its outcome digests | `status`, `left_why` (`digested by finding PHONE_FORMAT`, or `digested by the outcome of form-fields`); `_changed`, `_version` +1 | `finding settle PHONE_FORMAT --digests=n1` lands n1 `status: "digested"`, `left_why: "digested by finding PHONE_FORMAT"` | D23 FINDING settle; D23 SCOPE conclude; DIG |
| `old entry let go` (by `note let-go`) | entry | in front | `status: left` | `why` required | `status`, `left_why` = `let go: settled by A35`; `_changed`, `_version` +1 | `note let-go signup-form unit#signup-form/entry/2026-12-19-event-1798000000 --why="settled by A35"` lands `status: "left"`, `left_why: "let go: settled by A35"` | D23 NOTE let go (an old entry leaves the front); ML35 part N; MASTER smaller (container entry) |
| natural leave | note | in front | out of front, derived | the last scope it is about concludes or is dropped, or the unit closes (derived natural leave, not a stored write; NC14; question 6); a note about several leaves when the last of them leaves | no stored field changes; the load computes it | note about form-fields stops showing once form-fields concludes | D23 NOTE; UVS (4); DIG; NC14; question 6 |
| `note update` (not a front move) | note | any status | same | takes only what the note is about (`--part=about --set=<scope>[,<scope>...]|none`) with `--changed` or `--wrong` and its why; text never changes, a wrong text being put right by `note add --puts-right`; references are not a part (provisional) | `about`; `_change` `changed`/`wrong`, why on trace, `_changed`, `_version` +1; answer says whether the note stays in front and when it leaves, and states `what refers to it: <addresses>` (omitted when nothing refers to it); no looked field, no corrected-since load line | `note update signup-form n1 --part=about --set=none --wrong="n1 is about the unit, not form-fields"` lands `about: []` | UPD40; D23 NOTE; CHECK note 1; NC40; question 37 |

### 3.7 Rhythm module records and the unit's stamp

Gates and the human's yes are a step's own words and the laws, nothing stored (RHYR40 point five); the draft's gate facts, word in advance, and unit rhythm acts are not built in this wave, standing in finding RHYTHMS_AS_SETTLED as input for a later redesign (RHYR40; WORD). The rhythm module's one container is 2.11 and its five commands are table 2 section 1.4 (RHYR40 point three).

| act | on | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `rhythm write` | rhythm container `rhythm`, workspace copy `rhythm#<name>` | none, `in_use`, or `out_of_use` (to `in_use`) | `in_use` | the rhythm's name matching the `@rhythm <name>` line and the whole text on standard input in show's layout (`use when`, `activation`, numbered steps, optional standing lines; the generated stamp hint line at column 0 accepted and ignored); refused when the text is no rhythm or the header names another name | `name`, `use_when`, `activation`, `steps`, `lines`, `status` = `in_use` (origin and extension derive from the key, not stored); `_born`, `_changed`, `_version` 1 at birth or `_changed`, `_version` +1 with one trace on replacement or return from `out_of_use` | `ctx rhythm write work < work.md` lands workspace copy `rhythm#work` at version 1 or a new version | RHYR40 point three; WORD; 2.11; NC39; question 36 |
| `rhythm remove` | rhythm container `rhythm`, workspace copy `rhythm#<name>` | `in_use` | `out_of_use` | names the workspace copy; no `--why` and no `--yes` | `status` = `out_of_use`; `_changed`, `_version` +1; one trace holding the version as it stood; record kept, no name burnt, no removal record; a shipped copy under it shows again; an already out-of-use copy answers rc 0 saying nothing changes | `ctx rhythm remove work` lands `status: "out_of_use"` | RHYR40 point three; WORD; 2.11; NC39; question 36 |
| `ctx rhythm list`, `ctx rhythm show`, `ctx rhythm current` (reads) | the rhythm records and the unit's `rhythm_stamp` | none | none | list reads the effective copies in shadow order; show names a copy in effect; current names an existing unit and prints in force, completed, stale, or none over the stamp (MCHECK answer eight) | no fields filled | `ctx rhythm current signup-form` prints the one line read from the unit's `rhythm_stamp`; `ctx rhythm show work` prints the copy in effect from its fields | RHYR40 points one, three, and four; WORD; 2.11; NC39; question 36 |
| `--rhythm` flag on acts that write into the unit and on `lane delegate` | the unit record, its `rhythm_stamp` field | none | none (a field set or replaced whole by `--rhythm`) | `--rhythm="<name> <N> <GATE>"` on any act of ctx unit that writes into the unit and on lane delegate; the name resolves to the copy in effect and the step and gate match it, checked as today | `rhythm_stamp` = {name, step, gate}; the unit is traced and history keeps earlier stamps; the answer prints the next gate (`next gate: <N+1> <GATE>: <outcome>`, or at the last step `next gate: none; <name> ends at <N> <GATE>`) | `ctx unit scope begin signup-form form-fields --objective="Check every signup field before submit" --rhythm="work 6 EXECUTE"` lands the unit's `rhythm_stamp` and prints `next gate: 7 GUARDS: ...` | RHYR40 point four; WORD; 2.1; NC38; question 35 |
| installer rhythm records | rhythm container `rhythm`, extension copy `rhythm#<extension>/<name>` | none | `in_use` | the extension's rhythm files at install and update, keyed by the extension's name as its manifest declares; the installer's writes and removals go around the declaration's rules as they go around the trace, its accepted limit of this wave (MCHECK answer eleven) | `name`, `use_when`, `activation`, `steps`, `lines`, `status` = `in_use` (extension derives from the key); written untraced in this wave like the declarations the installer writes; a changed rhythm on update replaces the record; an extension no longer shipping a rhythm on update removes its record; on uninstall the installer removes the extension's rhythm records untraced; no command writes an extension's or the builtin's copy | `ctx extension install docs-discipline` writes its two rhythms as records under `rhythm#docs-discipline/<name>` | RHYR40 point two; WORD; 2.11; NC42; question 39 |

The migration turns the workspace's rhythm files (`.contexture/rhythms/<name>.md`) into workspace copies keyed `<name>` and the installed extensions' rhythm files into extension copies keyed `<extension>/<name>`, by the one parser; a file holding no `@rhythm` line is no rhythm, is left in place, is named by the dry run, and is never removed by the cleanup (MCHECK STOP TWO answer four); a malformed file fails the conversion naming the file, the old rhythm files are removed after conversion with the backup holding them, and the builtin authoring is not migrated (RHYR40 point two; WORD; NC42; question 39). The migration also carries each unit's last stamp onto its `rhythm_stamp`: the RHYTHM mark of the unit's latest entry carrying one, parsed into name, step, and gate; a unit with none carries none; a parse failure is counted by the dry run and left off the unit with the count named (RHYR40 point four; NC42; question 35).

### 3.8 Lane moves

A lane carries no scope moves: it is one record inside its unit (2.8) with three acts, `delegate`, `record`, and `report`; a lane has no status, no conclude, and no reopen (LANE40). Sending a lane out again is the ordinary `wait on` by the parent, and the next report lands on that wait (LANE40).

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `delegate` (not a status move; creates the lane record) | none | lane record exists | the lane name and brief with today's create parameters (goal, branch, writes, scope steps as free text not checked as references, report sections, refs, facts, substrate, boundary among them; MASTER check 15; `--task` takes a scope address and still accepts the old `unit#<unit>/task/<slug>`, round two F); the scope handed from, filled from the scope in hand when one is in hand, named otherwise, or the unit when none is in hand; `--replace` on an unstarted lane (no journal entries, no report) rewrites the brief with a trace, a started lane takes a new lane; `--rhythm` stamps the unit, checked as today | `brief` with the four fixed blocks (`boundary`, `boot`, `journal`, `report`) in the new commands' words, `handed_from`, `report` empty, `_born`, `_changed`, `_change` `not_said`, `_version` 1; creates a wait on the child about the scope handed from in the same write (the wait's `about` that scope, `child` naming the lane); prints the dispatch prompt naming the lane load and no old alias; lane load line `ctx unit load <unit> --lane=<lane>`; the answer prints the next gate when stamped | `ctx unit lane delegate signup-form invoice-check --goal="Check invoice numbering against the ledger" --branch=".worktrees/signup-form on branch unit/signup-form at 8dc45b2c" --writes="file#web/src/invoice.ts" --scope="file#web/src/invoice.ts" --report='VERDICT :: what it carries' --report='FINDINGS :: what it carries' --part-of=unit#signup-form/scope/form-fields` lands the lane record and the wait | LANE40; D23 LANE delegate; ML35 part L; D23 UNIT begin; REPLAY DRAFT_QUESTIONS 2; NC25; NC41; question 17; round two F (603871bb) |
| `record` (not a status move) | none | journal entry exists | the lane name; `--what` required; optional `--slug`, `--thread`, `--ref` repeated | writes one journal entry record inside the lane's `journal` container at `<unit>/lane/<lane>/journal/<slug>`: `what` never changed, `date`, no `group`, built-in `ref` lines, `thread` when it says what it awaits (provisional), `_born`, `_changed`, `_change` `not_said`, `_version` 1; answer names the journal address; no note add mapping and no note id minting | `ctx unit lane record signup-form invoice-check --what="Read the ledger schema and mapped invoice ids" --ref=file#web/src/invoice.ts` lands the journal entry | LANE40; D23 LANE record; WORD; 2.9; NC41; question 13 |
| `report` (not a status move) | empty or an earlier report | report written whole | the whole report on standard input in today's section grammar (a section opening at column 0 as its name and two colons, its text after or indented two spaces below); refused rc 1 when the body is empty or whitespace-only and when the report lacks any section the brief names or leaves it empty, one line naming every missing or empty section in the brief's order; sections beyond the brief are kept as written, text before the first section head is kept under `REPORT` (`BODY` when a section is named `REPORT`), a body with no section head is kept whole under `REPORT`, and a repeated section's last head wins (MCHECK answer seven) | stores the whole report as labelled parts at `<unit>/lane/<lane>/report` with each section at `/report/<SECTION>`; its landing is the lane's return: it closes the parent's wait on the lane as arrived, naming `read at unit#<unit>/lane/<lane>/report`, and the parent's load shows it as NEW FROM OUTSIDE until the parent acts there; a report written again replaces the previous one with a trace, checks the same sections, and records the replacement without reopening the wait; no status move, no conclude, no reopen | `ctx unit lane report signup-form invoice-check < report.txt` lands the parts and closes the parent's wait | LANE40; UVS A LANE'S REPORT; ML35 part L; 2.8; NC26; NC41; question 13 |

A child runs no scope, plan, note, wait, or finding command inside its lane, and no other command carries a lane's name; what it would propose as a finding goes into its report and the parent settles it in the unit. `--lane` leaves every act but `ctx unit load <unit> --lane=<lane>`, which gives the brief, the scope handed from, and the findings (LANE40). An old lane address ending in `recipe` answers with the lane's brief (MASTER check 17). A lane's report landing fires no hook point (provisional; table 4).

### 3.9 No removal of a unit module's record

Every unit module container (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, `journal`) declares `remove: "never"`, so nothing in a unit is ever removed and the unit module writes no removal record (UPD40; 1.3). A thing that no longer stands is said so by its kind's own act with its why: a note or a wait is let go, a finding is withdrawn, a scope is dropped, and a note can be let go whatever it is about (UPD40; 3.1, 3.4, 3.5, 3.6). The removal record and its trace stay in the foundation (TABLE3 3) for the modules that remove, the store's records and the docs' entries (UPD40; WORD). `ctx rhythm remove` marks the rhythm module's workspace copy out of use, keeping the record and writing one trace, not a removal and no removal record (RHYR40; 2.11, 3.7; question 38).

## 4. Example records: the table 1 view over the stored form

The table 1 view over the record grammar stored bytes of TABLE3 section 2.1, not printed output: the stored bytes are the record grammar of TABLE3 2.1 to 2.2, and these JSON-like shapes render the same fields with numbers, booleans, and null native, a list field's items as an array, and the built-in `ref` lines as `"ref"`. In the stored bytes the declaration's field order comes first, then the built-in `ref` lines, then the mechanical fields in the order `_born`, `_changed`, `_change`, `_version` (TABLE3 2.1); the view lists the mechanical fields first for reading and the 4.11 to 4.13 declarations in the stored order. Times are universal, finer than a second; a migrated record carries null where a time is unknown, and an unsaid optional field shows null. Each container example's fields appear in its container's table in section 2; the trace and declaration examples follow the reserved-area tables in section 1.3; the removal record and its trace stay in the foundation for the modules that remove and are pinned in TABLE3 section 3, not here (MASTER smaller; XPASS; TABLE3 2.1; UPD40). The examples are numbered sequentially after the gate example was deleted.

### 4.1 unit

```json
{
  "_born": "2026-12-25T09:00:00.000001Z",
  "_changed": "2026-12-25T10:05:00.000300Z",
  "_change": "changed",
  "_version": 4,
  "title": "Signup form",
  "objective": "Ship the signup form's field checks",
  "status": "closed",
  "outcome": "Shipped the field checks in release 0.96.0",
  "part_of": null,
  "repos": ["web"],
  "ref_units": [],
  "rhythm_stamp": {"name": "work", "step": 6, "gate": "EXECUTE"},
  "original": null,
  "ref": ["file#web/src/signup.ts"]
}
```

### 4.2 scope

```json
{
  "_born": "2026-12-25T09:01:00.000002Z",
  "_changed": "2026-12-25T09:31:20.004000Z",
  "_change": "changed",
  "_version": 3,
  "title": "Form fields",
  "objective": "Check every signup field before submit",
  "criteria": "Each field rejects its bad cases",
  "plan": [
    {"text": "Validate email", "ticked": true},
    {"text": "Validate phone", "ticked": false}
  ],
  "status": "concluded",
  "part_of": "unit#signup-form",
  "outcome": "Field checks ship behind the flag",
  "dropped_why": null,
  "description": "Extend signup validation",
  "details": "Server rules mirror client ones",
  "original": null,
  "ref": ["file#web/src/signup.ts"]
}
```

### 4.3 note

```json
{
  "_born": "2026-12-25T09:02:00.000003Z",
  "_changed": "2026-12-25T09:22:00.000008Z",
  "_change": "not_said",
  "_version": 2,
  "text": "Deniz said the phone rule must allow +90 numbers",
  "said_by": "Deniz",
  "about": ["unit#signup-form/scope/form-fields"],
  "puts_right": null,
  "status": "digested",
  "left_why": "digested by finding PHONE_FORMAT",
  "ref": []
}
```

### 4.4 wait

```json
{
  "_born": "2026-12-25T09:04:00.000004Z",
  "_changed": "2026-12-25T09:12:00.000009Z",
  "_change": "not_said",
  "_version": 2,
  "on": "human",
  "for": "the signup copy review",
  "about": ["unit#signup-form/scope/form-fields"],
  "status": "arrived",
  "what": "The copy is approved as written",
  "read_at": "unit#signup-form/finding/COPY_APPROVED",
  "finding": "unit#signup-form/finding/COPY_APPROVED",
  "child": null,
  "why": null
}
```

### 4.5 finding

```json
{
  "_born": "2026-12-25T09:08:00.000006Z",
  "_changed": "2026-12-25T09:22:00.000008Z",
  "_change": "changed",
  "_version": 2,
  "statement": "Phone numbers are stored in E.164 form",
  "said_by": "human",
  "reason": "The carrier API rejects local formats",
  "ruled_out": "Storing the raw typed string",
  "settled_in": "unit#signup-form/scope/form-fields",
  "digests": ["unit#signup-form/note/n1"],
  "status": "stands",
  "successor": null,
  "withdrawn_why": null,
  "details": "the contract's clause 4 says 26 days; 25 was a misread of the 2025 draft",
  "original": null,
  "ref": ["file#web/src/phone.ts"]
}
```

### 4.6 entry

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "what": "The human's word (2026-12-19, A35): the plan's line is agreed.",
  "date": "2026-12-19",
  "period": "A35",
  "group": "build",
  "thread": null,
  "knowledge": false,
  "rhythm": "work 6 EXECUTE",
  "ref": ["unit#signup-form/task/form-fields"],
  "closes": [],
  "supersedes": [],
  "status": "in_front",
  "left_why": null,
  "original": null
}
```

The `rhythm` field here is the carried old stamp mark; the migration copies the latest stamped entry's mark onto the unit's `rhythm_stamp` (2.1, 3.7).

### 4.7 lane

```json
{
  "_born": "2026-12-25T09:40:00.000020Z",
  "_changed": "2026-12-25T09:52:00.000030Z",
  "_change": "not_said",
  "_version": 2,
  "brief": {
    "goal": "Check invoice numbering against the ledger",
    "branch": ".worktrees/signup-form on branch unit/signup-form at 8dc45b2c, clean",
    "scope": ["file#web/src/invoice.ts"],
    "report_sections": ["VERDICT", "FINDINGS"],
    "boundary": "never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/invoice-check/; every command through ctx run; never leave a background process"
  },
  "report": {"VERDICT": "done: invoice ids match the ledger", "FINDINGS": "none"},
  "handed_from": "unit#signup-form/scope/form-fields",
  "original": null
}
```

### 4.8 journal

Migrated old lane entry:

```json
{
  "_born": null,
  "_changed": null,
  "_change": "not_said",
  "_version": 1,
  "what": "Read the ledger schema and mapped invoice ids",
  "date": "2026-12-19",
  "period": "A35",
  "group": "build",
  "thread": null,
  "original": null,
  "ref": []
}
```

New entry written by `ctx unit lane record`:

```json
{
  "_born": "2026-12-25T09:48:00.000025Z",
  "_changed": "2026-12-25T09:48:00.000025Z",
  "_change": "not_said",
  "_version": 1,
  "what": "Read the ledger schema and mapped invoice ids",
  "date": "2026-12-25",
  "thread": null,
  "original": null,
  "ref": ["file#web/src/invoice.ts"]
}
```

### 4.9 rhythm (the rhythm module's container)

Workspace copy of `work` (key `work`, address `rhythm#work`):

```json
{
  "_born": "2026-12-25T09:50:00.000022Z",
  "_changed": "2026-12-25T09:50:00.000022Z",
  "_change": "not_said",
  "_version": 1,
  "name": "work",
  "use_when": "a work request arrives in a workspace with a docs corpus and no other rhythm matches",
  "activation": "propose",
  "steps": [
    {"gate": "GATHER", "outcome": "the user's intent, constraints, and pointers, plus a recon subagent's facts and open questions; the repo only for what the docs lacked"},
    {"gate": "DISCUSS", "outcome": "the dialogue; revealed facts, constraints, and decisions journal as they surface"}
  ],
  "lines": [
    {"name": "ground", "text": "the rules live in the docs laws and, when the workspace keeps one, its own conventions (ctx docs query workspace --rules); the grammar is enforced by the ctx docs write verbs"}
  ],
  "status": "in_use"
}
```

Extension copy of `work` (key `docs-discipline/work`, address `rhythm#docs-discipline/work`):

```json
{
  "_born": "2026-12-25T09:51:00.000030Z",
  "_changed": "2026-12-25T09:51:00.000030Z",
  "_change": "not_said",
  "_version": 1,
  "name": "work",
  "use_when": "a work request arrives in a workspace with no other rhythm matches",
  "activation": "propose",
  "steps": [{"gate": "GATHER", "outcome": "the request read whole"}],
  "lines": [],
  "status": "in_use"
}
```

Out-of-use workspace copy after `ctx rhythm remove work` (the same record kept, one trace holding version 1, no removal record, no name burnt; a later write brings the same record back to `in_use`):

```json
{
  "_born": "2026-12-25T09:50:00.000022Z",
  "_changed": "2026-12-25T09:56:00.000040Z",
  "_change": "not_said",
  "_version": 2,
  "name": "work",
  "use_when": "a work request arrives in a workspace with a docs corpus and no other rhythm matches",
  "activation": "propose",
  "steps": [
    {"gate": "GATHER", "outcome": "the user's intent, constraints, and pointers, plus a recon subagent's facts and open questions; the repo only for what the docs lacked"},
    {"gate": "DISCUSS", "outcome": "the dialogue; revealed facts, constraints, and decisions journal as they surface"}
  ],
  "lines": [
    {"name": "ground", "text": "the rules live in the docs laws and, when the workspace keeps one, its own conventions (ctx docs query workspace --rules); the grammar is enforced by the ctx docs write verbs"}
  ],
  "status": "out_of_use"
}
```

### 4.10 trace record

```json
{
  "record": "unit#signup-form/scope/form-fields",
  "version": 1,
  "at": "2026-12-25T09:18:00.000005Z",
  "change": "changed",
  "why": "phone rule read from the carrier spec",
  "part": "plan line 2",
  "caller": null,
  "unit": "signup-form",
  "scope": "signup-form/scope/form-fields",
  "fingerprint": "<illustrative: the sha256 of the stored bytes of the whole below, whose stored text is not pinned here; the exact pinned trace is TABLE3 3.4>",
  "whole": {
    "_born": "2026-12-25T09:01:00.000002Z",
    "_changed": "2026-12-25T09:01:00.000002Z",
    "_change": "not_said",
    "_version": 1,
    "title": "Form fields",
    "objective": "Check every signup field before submit",
    "criteria": "Each field rejects its bad cases",
    "plan": [
      {"text": "Validate email", "ticked": true},
      {"text": "Validate phone number", "ticked": false}
    ],
    "status": "in_hand",
    "part_of": "unit#signup-form",
    "outcome": null,
    "dropped_why": null,
    "description": "Extend signup validation",
    "details": "Server rules mirror client ones",
    "ref": ["file#web/src/signup.ts"]
  }
}
```

The fingerprint shown in this illustrative example is the sha256 of the stored bytes of the `whole` record above, whose stored text is not pinned here; the exact pinned trace, with its fingerprint computed over the exact stored bytes that stood before, is TABLE3 3.4. This is the foundation's trace; the removal record and its trace stay in TABLE3 section 3 for the modules that remove, and no unit module container and no rhythm record writes one in this wave (UPD40; RHYR40; 3.9).

### 4.11 declaration record for `scope`

The declaration follows the TABLE3 4.2 to 4.4 grammar: the declared fields in the order `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove`, then the mechanical fields after them (TABLE3 2.1; MASTER smaller; XPASS). `scope` is declared once, under `unit`, with `remove: "never"` (UPD40; LANE40). The built-in `ref` lines, if any, stand after the declared fields and before the mechanical fields; this declaration carries none.

```json
{
  "module": "unit",
  "parent": "unit",
  "name": "scope",
  "description": "a scope of work inside a unit",
  "minting": "given",
  "fields": [
    "objective: required line",
    "criteria: optional line",
    "plan: optional block",
    "status: required line one-of waiting|in_hand|concluded|dropped",
    "part_of: required line",
    "outcome: optional line",
    "dropped_why: optional line",
    "title: optional line",
    "description: optional line",
    "details: optional line",
    "original: optional block never"
  ],
  "moves": [
    "begin from none to in_hand|waiting needs objective",
    "turn to from waiting to in_hand",
    "park from in_hand to waiting",
    "conclude from in_hand|waiting to concluded needs outcome",
    "drop from waiting|in_hand to dropped needs why",
    "reopen from concluded|dropped to waiting needs how, why"
  ],
  "remove": "never",
  "_born": "2026-12-25T08:00:00.000000Z",
  "_changed": "2026-12-25T08:00:00.000000Z",
  "_change": "not_said",
  "_version": 1
}
```

### 4.12 declaration record for `unit`

The declaration follows the same grammar; `unit` is a top-level container of module `unit` with an empty parent, and its `rhythm_stamp` is an optional block field (2.1; RHYR40 point four; NC38; question 35).

```json
{
  "module": "unit",
  "parent": "",
  "name": "unit",
  "description": "one unit of work, its state, objective, outcome, and the rhythm stamp it carries",
  "minting": "given",
  "fields": [
    "title: optional line",
    "objective: required line",
    "status: required line one-of active|closed",
    "outcome: optional line",
    "part_of: optional line",
    "repos: optional line list",
    "ref_units: optional line list",
    "rhythm_stamp: optional block",
    "original: optional block never"
  ],
  "moves": [
    "begin from none to active needs objective",
    "close from active to closed needs outcome",
    "reopen from closed to active needs how, why"
  ],
  "remove": "never",
  "_born": "2026-12-25T08:00:00.000000Z",
  "_changed": "2026-12-25T08:00:00.000000Z",
  "_change": "not_said",
  "_version": 1
}
```

### 4.13 declaration record for `rhythm`

The rhythm module's one container, a top-level declaration of module `rhythm` (2.11; RHYR40; NC39; question 36). Its `steps` hold gate and outcome only and its standing lines are stored as lines of their own.

```json
{
  "module": "rhythm",
  "parent": "",
  "name": "rhythm",
  "description": "one rhythm kept by the rhythm module, one record for each copy, the workspace's above an extension's above the builtin",
  "minting": "given",
  "fields": [
    "name: required line never",
    "use_when: required line",
    "activation: required line one-of propose|auto",
    "steps: required block",
    "lines: optional block",
    "status: optional line one-of in_use|out_of_use default in_use"
  ],
  "moves": [
    "write from none to in_use needs name, use_when, activation, steps",
    "remove from in_use to out_of_use",
    "write from out_of_use to in_use needs name, use_when, activation, steps"
  ],
  "remove": "never",
  "_born": "2026-12-25T08:00:00.000000Z",
  "_changed": "2026-12-25T08:00:00.000000Z",
  "_change": "not_said",
  "_version": 1
}
```

## 5. Open questions for the master

Each question asks what no ruling settles; where a part is ruled, the ruled part is stated in the row and only the open mechanics are asked. The dispatcher's provisional answer is written in the row and the table holds to it. Most are field spellings and shapes left knowingly undesigned (M20 THE STATEMENT OF THE ONE WAVE'S DESIGN part EIGHT; D23 STILL OPEN names the spelling of each command and flag), or a silence in D23 the replay played. The human's rulings of 2026-12-25 (A40) answer several questions as ruled notes and retire numbers whose subject left the table: retired questions are 4, 5, 19, 26, 29, 30, 32, and 33 (the unit's taken rhythm, the gate container, the unit's own rhythm fields, looked, gate fact fields, word take-back, remove of unit records, and gate fact defaults); questions 14, 18, 20, and 34 are answered as ruled notes; new questions append from 35.

1. Q: Are the field names of this table the stored spelling, and how do the JSON-like examples relate to the stored bytes? Provisional: the field names are the stored spelling, lowercase, mechanical fields opening with an underscore (ML35 part H; CODE question 7); the A40 ruled words are stored as ruled (`active` and `closed`, `entry`, `journal`, and the rhythm module's fields of 2.11), the stored form is the record grammar of TABLE3 2.1 to 2.2, and the JSON-like shapes of section 4 are table 1's view over those stored bytes (MASTER smaller; XPASS; WORD; WORDS40). Why: M20 part EIGHT leaves the fields of each container undecided; D23 STILL OPEN leaves the spelling of each command and flag; the master settled the stored form as TABLE3's record grammar and the JSON-like shapes a view; the field names themselves remain a named choice here.
2. Q: Which status does `reopen` land in, and does it clear outcome or drop reason? Answered by the master's check (MCHECK answer sixteen): a reopened scope lands `waiting`, ctx turning it in hand when work lands in it; a reopened unit lands `active`; the old outcome or dropped_why stays stored and unshown while open, the trace holding it (NC9, NC30). the old outcome or dropped_why stays stored and unshown while open, the trace holding it (NC9, NC30). Why: D23 SCOPE reopen says a conclusion or a drop taken back and says changed or wrong with why; it names no target status; REPLAY DRAFT_QUESTIONS 9 played it as the same as a scope's reopen in hand.
3. Q: Do `description` and `details` belong on a scope although D23 WHAT IS STORED lists only objective, criteria, plan, status, part_of, outcome, and display title; and what does `begin` take? Ruled on 2026-12-28 (round four): yes, description and details are full parts of a scope, set at birth by `scope begin --description` and `--details` (each optional, an empty value counting as missing) or by `scope update`, and carried by migration; description is the context and the reach of the scope and details the specification and how it lands; what is left to do is the plan's and neither field says where a scope stands; a scope's references are the built-in `ref` lines of 1.2, not a declared field (MASTER smaller; XPASS), set at birth by `begin`'s optional grounding references (`--ref`), set by `scope update` on part `refs`, and carried by migration from the old task's refs; `begin` takes `objective`, optional `criteria`, `description`, `details`, `plan`, and grounding references `--ref`; `part_of` is filled in as the scope in hand when begun for now, or the unit when none is in hand (REPLAY DRAFT_QUESTIONS 2), said outright as this one or nothing when begun for later; title is born from the name (NC12). Why: M20 PART 7 rules the old task's objective, references, description, criteria, and details carried into the scope's fields, CHECK note 1 speaks of a scope writing a reference and names scope begin among the reference-writing acts (commands 1.1 scope begin takes `--ref=<address>`, commands Q11), D23 SCOPE begin names objective, criteria, and plan only, and D23 THE NAMES makes the display title a field of its own; the two texts differ; M20 PART 7 is a ruling of A33 and D23 the later draft, so the ruling stands (D23 header), and the cross pass settled references as built-in `ref` lines.
6. Q: Are a note's explicit leaves stored and its natural leaves derived? Provisional: explicit leaves (`put_right`, `digested`, `let_go`) stored in `status` and `left_why`; natural leave with the last scope it is about or the unit's close derived at load from scope status, not stored (NC14). Why: HOW_PIECES point 3 says what is in front is computed from the records at every load and no kept list of live entries; D23 NOTE speaks of leaving with a scope that concludes; no ruling names the field.
7. Q: May an old entry's liveness change when old entries are never rewritten? Provisional: its text and all carried fields never change, including its built-in `ref` lines; only `status` and `left_why` bookkeeping change by let go or digestion, each traced; `status` reads `in_front`, `digested`, or `left` (NC14; section 2.7). Why: JBN (4) and M20 PART 7 say old entries are never rewritten, while D23 NOTE let go and D23 FINDING settle take an old entry out of the front; no ruling names the field and A40 rules that nothing says looked (UPD40).
8. Q: Must the reference check live in the core's own decision for every act that writes a reference? Provisional: yes, every act that writes a reference, at birth or by update, refuses a reference to nothing in the core's own decision, the command line's pre-check no longer the only guard (CHECK note 1, its lean; XPASS: references stored as built-in ref lines, checked in the core's own decision; NC2). Why: CHECK note 1 says this is the master's lean and no ruling of the human's; M20 THE MERGED LIST RULED takes parts A to O, the check notes are provisional answers, and the cross pass settled the stored form of references. Reference-valued fields and lines: the built-in `ref` lines, `part_of`, `about`, `settled_in`, `digests`, `finding`, `read_at`, `successor`, `child`, `ref_units`, `handed_from`. Acts: `unit begin` (`part_of`; the wait the same write creates for a handback from another unit's scope carries `child`; the note riding in the same command is about no scope and has no reference lines), `unit update` (`part_of`, `ref_units`), `scope begin` (`part_of`, references), `scope update` (`part_of`, references), `scope conclude` naming old entries its outcome digests, `note add` and `note update` (`about`, references at add; `note update` takes only `about` and references are not a part), `wait on` and `wait update` (`about`; `child` at birth on `wait on` by the optional `--child=<lane>` flag or when a handback or a delegate creates the wait; `finding`; `read_at`), `wait arrived` (`finding`, `read_at`), `finding settle` and `finding replace` (`settled_in`, `digests`, references, and `replaces` writing `successor` on each replaced finding), `finding update` (`settled_in`, `digests`, references), `lane delegate` (the lane's `handed_from`, the wait's `child` and `about`; the brief's `--scope` steps are free text, not references (MASTER check 15)), `lane record` (its `--ref` lines, written at birth and checked in the core's decision). Old entry references are never written and an old entry is not a record of an update; rhythm steps' command references are not record references.
9. Q: Does `_change` hold how the last change came on every write? Provisional: yes, set to `not_said` on any write that is no update or reopening, to `changed` or `wrong` on an update or reopening; `_changed` moves on every write (section 1.1). Why: M20 PART 3 names the values changed, wrong, not said and says the agent's one part is saying changed or wrong with its why at an update or reopening; it does not say whether a later non-update write resets the how.
10. Q: What is the stored value of an unknown birth time and of an unknown change time on a migrated record? Answered by the master's check (MCHECK answer twelve): the migrated data record omits `_born` and `_changed` from its stored bytes, shows them as null in this table's view alone, with `_change` `not_said` and `_version` 1; a declaration is born at the migration, its time known. Why: M20 PART 3 says a migrated record carries only what is known, never an invented time; MC1 946c6a48 lands the omitted stored form.
11. Q: Is the showing of criteria met stored on a scope? Provisional: no field, and it is not stored on the trace either; the met statement is given on `conclude` when criteria are set and shown in the answer, the field `criteria` unchanged. Why: D23 SCOPE conclude says it needs the criteria shown met where given and lists no field on WHAT IS STORED; M20 PART 5 and A33 rules entry put only an update's facts on the trace, and the trace fields of section 1.3 carry no criteria-met field.
12. Q: May a ticked plan line be unticked, and is there an act to remove a plan line? Provisional: `plan tick` on a line already ticked answers rc 0 saying it is ticked already, nothing refused; `scope update` on the line's tick (`--part=plan --line=<N> --set=ticked|unticked`) takes a mistaken tick back, the master's reading at A40; no separate untick act and no line removal; a line text is edited in place with a trace; `conclude` lists the plan lines not ticked (NC11; MASTER smaller; XPASS; UPD40). Why: D23 SCOPE plan add and plan tick name only add and tick; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW names a plan line editable; D23 SCOPE conclude and ML35 part N say the answer lists the plan lines not ticked; the master settled the already-ticked answer, and A40 rules that a line's tick is taken back by the scope's update.
13. Q: Is a lane's brief mutable and how is its report stored and landed? Provisional: `brief` is fixed at birth and rewritten whole by `delegate --replace` on an unstarted lane (no journal entries, no report) from the flags, every check rerun, its journal and report kept; a started lane's changed brief is a new lane; `report` is a map of labelled section name to text, written whole on standard input in today's section grammar (refused rc 1 when empty or whitespace-only and when any section the brief names is missing or empty, one line naming every missing or empty section in the brief's order; sections beyond the brief are kept as written, preamble is kept under `REPORT` (`BODY` on collision), no-section bodies whole under `REPORT`, repeated last head wins, MCHECK answer seven), stored as the labelled parts at `<unit>/lane/<lane>/report` with each section at `/report/<SECTION>`, its sections addressable as an address's last segment; its landing is the lane's return, closing the parent's wait on the lane as arrived and naming where the report is read, shown as new at the parent's load until the parent acts; a report written again replaces the previous one with a trace, checks the same sections, and records the replacement without reopening the wait; no conclude and no lane hook fires (NC25, NC26, NC41; LANE40; UVS A LANE'S REPORT; XPASS). Why: ML35 part L says the report's sections are labelled parts; the lane ruling of A40 settles the brief, report, and handed-from record, report whole on stdin, its landing as the return closing the parent's wait, and no status, conclude, or reopen; no ruling names the stored map shape, the field names, or whether the landing fires a hook point.
14. Q: Where do a child's records sit inside a lane, and what containers are declared for them? Answered as ruled by A40 (LANE40): a lane is one record inside its unit with `brief`, `report`, and `handed_from`; its journal entries are records inside it in the `journal` container at `<unit>/lane/<lane>/journal/<slug>`, new entries and migrated old entries alike; nothing else sits inside it; `scope`, `note`, `wait`, and `finding` are declared once under the unit; a child uses no scope, plan, note, wait, or finding command inside its lane, and what it would propose as a finding goes into its report and the parent settles it in the unit; `--lane` leaves every act but load.
15. Q: Does a kind's update turn a waiting scope in hand? Provisional: no; the turning acts are the ruling's closed list in section 3.2, except that `scope update --part=plan --line=<N> --set=unticked` follows the plan edit's turning rule (provisional), while a `--set=ticked` update and every other scope update leave a waiting scope waiting, and A40 removed gate close and correct (NC31; UPD40). Why: ML35 part D lists the acts that do (a plan edit, a part begun in it, a finding settled in it, a delegate from it, its conclusion); REPLAY DRAFT_QUESTIONS 1 played drop, park, and notes as not turning; UPD40 rules each kind's own update and nothing says looked or remove.
16. Q: Are a wait's `on`, `for`, `about`, `what`, `read_at`, `finding`, and `why` editable in place? Provisional: yes, by `wait update` on the named part with changed or wrong and its why and a trace; `status` is not a part and `child` never changes; a closed wait keeps its status while its fields remain editable with a trace (provisional); only `about` is named a connection in D23 WAIT (NC15, NC17; UPD40; RULED26 ruling three renamed `state` to `status`). Why: D23 says what a wait is about is a connection and is edited in place, and D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW names what states what is true now; it does not list the other wait fields.
17. Q: Is a lane's `handed_from` required to be a scope and what if no scope is in hand? Provisional: `handed_from` is filled from the scope in hand when one is in hand, from the scope named otherwise, or from the unit when none is in hand; it is not refused for want of a scope (section 2.8, 3.8). Why: LANE40 says the lane names the scope it was handed from; D23 LANE says part of the scope the parent is in; REPLAY DRAFT_QUESTIONS 2 played with none in hand, the unit, and lists delegate among the fills; no ruling names the field name or the fallback or a refusal.
18. Q: What are the key words and address forms of the containers? Answered as ruled by A40 (WORDS40; LANE40; RHYR40): the unit module's stored words are `unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, and `journal`, at today's real addresses with no alias (`<unit>/entry/<slug>` and `<unit>/lane/<name>/journal/<slug>`), with `entry` for a unit's old entry and `journal` for a lane's journal, new entries and migrated old ones alike; `gate` is gone as a unit container word; `scope`, `note`, `wait`, and `finding` are declared once under the unit; the rhythm module keeps its own container `rhythm` in its namespace, keyed `<name>` for a workspace copy and `<extension>/<name>` for an extension copy; old task and other old addresses answer as aliases beside the new.
20. Q: Is a removed record's fixed name and the declaration's third rule the shape in section 1.3? Answered by A40 and the 2026-12-26 ruling (UPD40; RULED26 ruling two; MASTER third rule): the declaration's third rule is the line `remove` with three words: `never` (never removed), `free` (a removal is allowed and the removed name is free again, born at the version after its last one with the removal record given way in the same write and older traces kept), or absent (a removal is allowed and the name retired); every unit module container and the rhythm module's rhythm carry `never`, and the docs extension declares `free` on 24 of its 25 containers with `pitfalls` retired; no unit module container is removed, and the unit module writes no removal record; the removal record's fixed name under the record's name (with `removed`, `why`, `at`, no `record` field) and its trace stay in the foundation for the modules that remove (TABLE3 3); there is no `kinds` list.
21. Q: Do declaration records carry the fields `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove` of section 1.3 in that order and the mechanical fields after them, changed in place with a trace? Provisional: yes, also carrying the lines `owner`, `state`, and `original` where an old declaration had them (MC1 946c6a48; RULED26); the TABLE3 4.2 to 4.4 declaration spelling: declarations are records like any, read by one command, checked before a change breaks data, and traced when changed by the shared logic; `fields` is one line per declared field with the trailing word `never` on a field that never changes (mechanical fields are universal by 1.1 and not repeated there); `moves` is a line grammar; the third rule's line is `remove` (`never`, `free`, or absent retired); no `kinds` list and no declared `refs` field; references are built-in `ref` lines; an installer's declaration write is untraced in this wave; all eight unit module containers and the rhythm module's rhythm declaration (4.11 to 4.13) follow it (NC6, NC7; MASTER third rule; MASTER smaller; XPASS; TABLE3 4.2). Why: A33 declarations entry says declarations are records like any and traced when changed; it names the container's information (name, parent, minting, fields, rules) and not the stored field names or their change rule; ML35 part H names the installer's limit and mechanical fields; the master settled the spelling as TABLE3's and the cross pass the field order module, parent, name and references as built-in lines.
22. Q: Is `puts_right` a field on the new note, and does the old note's status change in the same write? Provisional: yes, the new note carries the old note's address in `puts_right`; the old note's `status` becomes `put_right` and `left_why` reads `put right by <new id>` in the same write; the about-take is ruled: a note that puts another right takes that note's about unless its own about is named (NC13; ML35 part N; REPLAY DRAFT_QUESTIONS 7). Why: D23 NOTE says a wrong note is put right by a new note that names it and takes its place in front; it names no field and does not say the same-write mechanics; the about-take is the ruled default of ML35 part N.
23. Q: May a closed wait be reopened, or does a new need make a new wait? Provisional: closed is final; `arrived` and `let_go` are final states and a new need is a new wait with its own id; a closed wait keeps its status while its fields remain editable with a trace through `wait update` (provisional) (NC16). Why: D23 WAIT gives the acts arrived and let go and no reopen; no ruling names a reopened wait.
24. Q: Is the unit or lane a wait was opened for stored on the wait? Provisional: yes, field `child` set at birth when a unit begin from another unit's scope or a lane delegate creates the wait, naming the unit or the lane's address waited on, and set at birth by the optional `--child=<lane>` flag on `wait on` for a lane sent out again, to the lane's address; never a `wait update` part (NC18; commands 1.2 wait on). Why: D23 UNIT begin and D23 LANE delegate say a wait stands on the unit or lane; no ruling names a field for it, and the handback and the return need to know which wait closes.
25. Q: When a waiting scope is concluded directly, do the turn in hand and the conclusion land as one write and what does the answer say? Answered by the master's check (MCHECK answer four): a waiting scope is concluded directly in one write with no turn-in-hand step and no `is in hand now` line; the ordinary conclusion answer prints, and the hooks told are `scope-concluded` alone (MC4a 7e0def05).
27. Q: Is a finding's `digests` set amended through `finding update`, and does `withdraw` clear it? Provisional: `finding update` on part `digests` amends the set in place with a trace; `withdraw` leaves the set stored and returns each named note and old entry to the front in the same write (NC19; UPD40). Why: DIG says the set is named on the digesting command itself and can be amended later; D23 FINDING withdraw says what it digested comes back; no ruling names the act that amends the set or says whether the set is cleared.
28. Q: How are a replaced finding's successor and a withdrawn finding's reason stored? Provisional: fields `successor` (the successor's address) and `withdrawn_why` (the reason text), with `successor` set only by `finding replace` and never an update part, and `withdrawn_why` set by `finding withdraw` and editable in place through `finding update` with a trace; `said_by` is never a part (NC20; UPD40). Why: D23 FINDING replace and withdraw name the facts and no field names or change rule; A40 rules each kind's own update and that `said_by` never changes.
31. Q: Which containers mint generated ids, and what are their forms? Provisional: `note` mints `n1`, `n2`; `wait` mints `w1`, `w2`; `entry` and `journal` carry given old slugs, and a new journal entry takes its slug by today's lane record rule; the other containers are given names, the rhythm module's rhythm given (NC32; LANE40; RHYR40). Why: A33 declarations entry gives minting as `given` or `generated`; D23 THE NAMES speaks of a generated name turning letters outside plain ASCII into plain ones before the renaming rule; no ruling names which container mints generated ids or the id form, and A40 removed the gate container and its `g1` minting.
34. Q: What are the unit's status words, and are they stored and shown alike? Answered as ruled by A40 (WORDS40): one pair of words, `active` and `closed`, stored and shown alike in storage, in the load, and in refusals, with no separate wording; a unit's ending act is `close`.
35. Q: What is the unit's stamp field, its shape, and the next-gate answer? Provisional: the field is named `rhythm_stamp`, optional, omitted when none, a block of `name`, `step` (a positive whole), and `gate`, shown in table 1's view as `{"name": "work", "step": 6, "gate": "EXECUTE"}`; set or replaced whole by today's `--rhythm="<name> <N> <GATE>"` flag on any act of ctx unit that writes into the unit (unit begin, close, reopen, update; scope begin, turn-to, park, conclude, drop, reopen, update; plan add, tick; note add, let-go, update; wait on, arrived, let-go, update; finding settle, replace, withdraw, update) and on lane delegate; checked as today against the rhythm copy in effect, a name no copy carries refusing `refused: <act>: <name> names no rhythm; see the rhythms (ctx rhythm list)`, and a step or gate the rhythm lacks refusing `refused: <act>: the stamp <name> <N> <GATE> names no step of rhythm <name>; see its gates (ctx rhythm show <name>)`; the unit is traced and history keeps earlier stamps; the answer prints `next gate: <N+1> <GATE>: <outcome>`, or at the last step `next gate: none; <name> ends at <N> <GATE>`; `ctx rhythm current <unit>` reads it and prints `rhythm in force: <name> at <N> <GATE>; next gate: ...` without an entry slug, at the last gate today's completed line `rhythm completed: <name> at its last gate <N> <GATE>`, a stamp matching no step or no copy in effect today's stale line `rhythm stale: <name> <N> <GATE> matches no step of the effective rhythm; read it: ctx rhythm show <name>`, or the none line with no stamp (MCHECK answer eight); the load prints that line labeled `rhythm:` (commands 1.6 load, Q43); the migration takes the RHYTHM mark of the unit's latest stamped entry and counts a parse failure and leaves it off (NC38; RHYR40 point four; WORD; 2.1, 3.7). Why: the master's ruling leaves the field name and the next-gate wording to the build; the flag's shape and its check are today's; no ruling names the stored block lines or the load label.
36. Q: What fields, keys, shadowing, and remove behavior does the rhythm module's container carry? Provisional: fields `name` (never), `use_when`, `activation` one-of `propose|auto`, `steps` an ordered list of `{gate, outcome}` with no holder stored, `lines` an optional ordered list of `{name, text}` standing lines, and `status` one-of `in_use|out_of_use` default `in_use` (`origin` and `extension` left the record, RULED26 ruling three: a record's key `<name>` or `<extension>/<name>` derives them); workspace copy key `<name>` (address `rhythm#<name>`), extension copy key `<extension>/<name>` (address `rhythm#<extension>/<name>`, the extension's name as its manifest declares); the rhythm module's data key line admits one or more segments, `key: <name...>`; shadow order is workspace copy above an extension copy above the builtin, with extension copies in extension name byte order and the first winning; an out-of-use workspace copy is skipped so a shipped copy under it shows again; the builtin `authoring` stays compiled and is no record; `ctx rhythm write` takes the workspace copy whole on stdin in show's layout (generated stamp hint line accepted and ignored), refuses text that is no rhythm or a header naming another name, makes a new copy or replaces an existing one (`in_use` or `out_of_use`) with one trace, and brings an out-of-use record back to `in_use`; `ctx rhythm remove` takes no `--why` and no `--yes`, sets `status` to `out_of_use` with one trace, keeps the record, burns no name, writes no removal record, and answers rc 0 saying nothing changes when already out of use; `ctx rhythm current` keeps today's completed and stale lines over the unit's stamp field (`rhythm completed: <name> at its last gate <N> <GATE>`; `rhythm stale: <name> <N> <GATE> matches no step of the effective rhythm; read it: ctx rhythm show <name>`, MCHECK answer eight); the declaration is pinned in 4.13 (NC39, NC28; RHYR40; WORD; RULED26 ruling three; 2.11, 3.7).
37. Q: What parts, forms, and answer do the five kind updates take, and how are old calls mapped? Provisional: each kind has its own update under its own group, taking exactly one labelled part, one granular form (`--replace`/`--with`, `--add`, `--set`), and exactly one of `--changed` or `--wrong` with its why, the shared granular layer and whole-record trace unchanged; answer states `updated <address>, part <part>: changed: <why>` or `it was wrong: <why>`, before and now, trace, and `what refers to it: <addresses>` (omitted when nothing refers to it), with no `looked` field and no corrected-since load line; parts: `unit update` (objective, title, outcome, part_of, repos, ref_units; `refs` removed by MASTER check 15; status not a part, `rhythm_stamp` not a part), `scope update` (objective, criteria, description, details, plan line text, plan line tick via `--set=ticked|unticked`, outcome, dropped_why, part_of, refs, title), `note update` (about only, text never changes and a wrong text is put right by `note add --puts-right`; references not a part), `wait update` (on, for, about, what, read_at, finding, why; status not a part, child never a part), `finding update` (statement, reason, ruled_out, settled_in, digests, refs, withdrawn_why; `title` removed by MASTER check 15; said_by, status, successor never parts); a closed unit accepts only wrong (CORR verdict 11; not provisional); a concluded or dropped scope takes the same parts without reopening (MCHECK answer six); reference-valued parts checked in the core's decision; today's old `finding update` flags map to parts with changed or wrong recorded as `not_said`, and old and new are told apart by flags (provisional rule: only old flags, and `--rhythm`, which passes through the old alias without switching old or new and stamps the unit, run the alias; any new flag runs the new verb; old and new flags together map `--summary`/`--ref` to their parts and land as one command of acts joined by `+`, each act one part with changed or wrong recorded as `not_said`; commands 1.2 finding update, 2.1 row, Q51); today's `ctx unit objective` and `ctx unit refs` map to `unit update` parts with `not_said`, today's `ctx unit task update` to `scope update` with `not_said`; no update turns a waiting scope except the update that takes a plan line's tick back (`--part=plan --line=<N> --set=unticked`), while a `--set=ticked` update and every other scope update leave a waiting scope waiting; `ctx unit correct`, `ctx unit looked`, and `ctx unit remove` do not exist (NC40; UPD40; WORD; CHECK note 1). Why: UPD40 settles each kind's own update, changed or wrong with its why, the granular forms, no looked and no remove; the master's readings leave the exact part lists, the closed-unit rule, the old/new flag distinction, and the alias mappings to the build.
38. Q: Does the unit module write any removal record, and does `ctx rhythm remove` write one? Answered as ruled by A40 (UPD40; RHYR40): every unit module container declares `remove: "never"`, nothing in a unit is ever removed, and no unit module container and no rhythm record writes a removal record in this wave; a note or a wait is let go, a finding withdrawn, a scope dropped, each with its why, a note let go whatever it is about; the removal record and its trace stay in the foundation for the modules that remove (the store's records and the docs' entries, TABLE3 3); `ctx rhythm remove` sets the workspace copy's `status` to `out_of_use` with one trace, keeps the record, burns no name, and writes no removal record. Provisional mechanics only: the rhythm declaration carries `remove: "never"` and its `remove` move line names `remove from in_use to out_of_use` (4.13).
39. Q: How do the migration and the installer handle rhythm files, rhythm records, and an old unit's last stamp? Provisional: the migration converts each workspace rhythm file to a workspace copy keyed `<name>` and each installed extension rhythm file to an extension copy keyed `<extension>/<name>` by the one parser; a file holding no `@rhythm` line is no rhythm, is left in place, is named by the dry run, and is never removed by the cleanup; a malformed file fails the conversion naming the file, the old rhythm files are removed after conversion with the backup holding them, the builtin is not migrated; the unit's `rhythm_stamp` takes the RHYTHM mark of its latest stamped entry, parsed into name, step, and gate, none when it has none, a parse failure counted by the dry run and left off the unit, and old entries keep their carried `rhythm` field; the installer writes an extension's rhythm files as records (keyed by the extension's name as its manifest declares, extension derived from the key, status in_use) on install and update, untraced in this wave like the declarations it writes, a changed rhythm on update replacing the record, an extension no longer shipping a rhythm on update removing its record, and uninstall removing the extension's rhythm records untraced whatever the keep-or-delete answer for module data; no command writes an extension's or the builtin's copy (NC42; RHYR40; WORD; 3.7). Why: RHYR40 rules the records written and removed by the installer untraced and the migration turning rhythm files and old stamps into records and the unit field; no ruling names the drop when a file has no rhythm, whether old files are removed, the extension owner's name spelling, or the update removal of a rhythm no longer shipped.

Named choice to question index, so every live row's NC is answered by a question above: NC1 question 1; NC2 questions 1 and 8; NC6 question 21; NC7 question 21; NC8 question 18; NC9 question 2; NC11 question 12; NC12 question 3; NC13 questions 1 and 22; NC14 questions 6 and 7; NC15 question 16; NC16 question 23; NC17 question 16; NC18 questions 1 and 24; NC19 question 27; NC20 questions 1 and 28; NC25 question 13; NC26 question 13; NC28 question 36; NC29 question 25; NC30 question 2; NC31 question 15; NC32 question 31; NC38 question 35; NC39 question 36; NC40 question 37; NC41 questions 13 and 17; NC42 questions 35 and 39. Retired named choices (their rows left with the A40 rulings): NC3 (looked), NC4 and NC27 (lane-parent containers), NC5 and NC33 (removal in the unit module), NC10 and NC34 (unit rhythm take), NC21 to NC24 and NC35 and NC37 (gate facts and the word in advance), NC36 (unit status words, ruled).

## 6. Census of rows without a source

Every field row in sections 1 and 2 cites a ruling or a named choice NC1 to NC42, and every live NC maps to a question above; the retired named choices are named on the index line. Every move or act row in sections 3.1 and 3.3 to 3.9 carries its move or act, its from and to where it is a status move, the fields it needs, the fields it fills, and an example; section 3.2 is the turning list, where each act names when it turns a waiting scope and what it fills; section 3.7 holds the rhythm module's records and the unit's stamp rows; section 3.8 holds the lane's three acts, delegate, record, and report, with no other lane moves; section 3.9 states that no unit module record is removed. The containers cover the eight containers the unit module declares (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, and `journal`, `journal` inside a lane as A33 part 6 names it) and the rhythm module's one container `rhythm` (2.11), all carrying `remove: "never"`. The fields cover D23 WHAT IS STORED, M20 PART 3 to PART 10, the rulings in the named findings, the master's check answers of 2026-12-26 (MCHECK), the four rulings of 2026-12-26 (RULED26), the cross-pass decisions, and the four human rulings of 2026-12-25 (WORD; RHYR40; UPD40; LANE40; WORDS40); where D23 and a ruling differ (begin's why; description and details; workspace rhythms and the unit's stamp; the lane as one record; close, entry, and journal), the ruling stands and the row says so. The questions number 1 to 39 with retired numbers 4, 5, 19, 26, 29, 30, 32, and 33 and answered notes at 14, 18, 20, and 34; the named choices are NC1 to NC42 with the retired ones named in the index.
