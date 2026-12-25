# Unit module containers: fields, ways of change, and scope moves

Table 1 of step two of unit one-wave-records-and-commands. It lists every container the unit module declares, every field of each, how each field changes, the moves of each status, one stored example record for each container, and the questions no ruling settles with the dispatcher's provisional answer.

## Sources and reading key

- D23: the draft of the verbs, store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23, its parts THE NAMES, THE SET, WHAT IS STORED, READS, KEPT FOR COMPATIBILITY. Where D23 and a ruling differ, the ruling stands (D23 header).
- M20: the master detail, store#detail/unified-ecosystem--build-the-record-as-pieces--20, its parts WALKED AT A33, PART 3 SETTLED to PART 10 SETTLED, THE STATEMENT OF THE ONE WAVE'S DESIGN, THE MERGED LIST RULED, THE PLAN OF THE ONE WAVE, and the A33 entries it carries.
- A35RO: the human's ruling entry 2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet, carried in M20 at THE MERGED LIST RULED.
- ML35: the merged list of the ground pass of A35 carried in M20 at THE MERGED LIST OF THE GROUND PASS OF A35, parts A to O, taken as defaults by the A35RO entry; cited as ML35 part <letter>.
- A33 entries: the ruling entries carried in M20, each named where cited: birth time (A33 birth-time entry, 2026-12-19-ruling-a-birth-time-a-change-time-and-a-version-on-every-record), trace (A33 trace entry, 2026-12-19-ruling-the-trace-as-put-in-its-seven-points), private door (A33 private door entry, 2026-12-19-ruling-the-private-door-takes-record-writes-and-no-bundle), declarations (A33 declarations entry, 2026-12-19-ruling-every-container-is-a-declaration-record-kept-in-its-modules-own-storage; A33 rules entry, 2026-12-19-ruling-the-rules-a-declaration-states-and-where-they-are-checked), names (A33 names entry, 2026-12-19-ruling-the-shape-of-record-names), renaming (A33 renaming entry, 2026-12-19-ruling-one-renaming-rule-for-names-storage-refuses-and-no-pointer-rewritten), mapping (A33 mapping entry, 2026-12-19-ruling-how-todays-data-maps-into-tomorrows-records).
- TABLE3: one-wave/tables/door-and-record-form.md, the sibling table of step two, cited where this table takes its reserved-area names (`_trace`, `_decl`), the record grammar, the declaration spelling, and the fingerprint spelling.
- MASTER: unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design, the master's check of the five tables with its answers, each provisional and taking the place of the dispatcher's provisional answer on that point; cited as MASTER <point>.
- XPASS: unit#one-wave-records-and-commands/entry/2026-12-25-event-1798186008, the dispatcher's cross-pass decisions; cited as XPASS.
- HOW_PIECES: unit#unified-ecosystem/finding/HOW_PIECES_AS_RECORDS_ARE_BUILT.
- CORR: unit#unified-ecosystem/finding/CORRECTIONS_AS_SETTLED, verdict numbers in parentheses.
- UVS: unit#unified-ecosystem/finding/UNIT_VERBS_AS_SETTLED.
- TCS: unit#unified-ecosystem/finding/TASK_CARRIES_ITS_STANDING.
- JBN: unit#unified-ecosystem/finding/JOURNAL_BECOMES_NOTES_AND_WAITS.
- RHY: unit#unified-ecosystem/finding/RHYTHMS_AS_SETTLED.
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

Each row cites either a ruling (the source address above) or a named choice, written NC<n>. A named choice is the dispatcher's provisional answer, carried as a question for the master in section 5; no row lacks a source.

## 1. Common shape of every record

### 1.1 Mechanical fields on every record of every container

Ruling: M20 PART 3 SETTLED at A33; names opening with an underscore at ML35 part H; the clock one universal reading finer than a second and the caller as an optional pair at ML35 part I; the trace named by the record's name and the version it replaced at M20 PART 4 SETTLED.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | written once by the shared logic at the first write from the clock handed in; a migrated record carries null where no time is known, never an invented time | `"2026-12-25T09:00:00.000001Z"` | M20 PART 3; ML35 part H (underscore names); M20 PART 7 (migrated carries only what is known) |
| `_changed` | only by its own acts (every write) | every write that changes the record sets it to the clock reading; equals `_born` at birth | `"2026-12-25T10:05:00.000300Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | how the last change came, one of `changed`, `wrong`, `not_said`; `not_said` at birth and on a write that is no correction; a correction sets `changed` or `wrong`, its why going on the trace and not on the record | `"changed"` | M20 PART 3; M20 PART 5 second piece (a correction's why goes on the trace); CORR (6), (16) |
| `_version` | only by its own acts (every write) | 1 at birth, one more at each change in place, never decreased; the trace is named by the record's name and the version it replaced | `3` | M20 PART 3; M20 PART 4 |

A rule that needs one field's own time declares it as a field of that container (M20 PART 3). The table uses that for `looked[].at`, and for `date` on an old entry, the only time known of it (M20 PART 3; M20 PART 7).

### 1.2 Cross-cutting fields

These fields repeat on the containers named in their "on" column; the container tables list them and cite this section. Values in the example column are the values in that container's example record.

| field | on | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- | --- |
| `title` | unit, scope, lane, finding, rhythm, scope-like named records | in place with a trace | given at birth or generated name; `correct` on part `title` | `"Signup form"` | D23 THE NAMES (a display title is a field of its own); NC1 (correctable through `correct`) |
| `ref` lines (built-in, not a declared field) | unit, scope, lane, note, finding, and their nested declarations, entry, journal | in place with a trace for unit, scope, lane, note, finding, and the nested declarations; never on entry and journal | stored as the built-in `ref` lines of TABLE3 2.1 after the declared fields, no declared `refs` field stands; written at birth where the act takes references and by `correct` on part `refs`; carried old lines at migration for entry and journal, never rewritten (2.7, 2.9); every act that writes a reference, at birth or by correction, refuses a reference to nothing in the core's own decision | `["file#web/src/signup.ts"]` (the view of the built-in `ref` lines) | MASTER smaller (references stored as built-in ref lines, XPASS); CHECK note 1, its lean as provisional answer; NC2 (the view spelling and that `correct` amends references); CORR (15); question 8 |
| `looked` | any loaded record carrying references: unit, scope, lane, note, finding, entry | only by its own acts | `looked` adds or refreshes one entry `{address, at}` for a thing that refers to something corrected; the line at a load goes when the thing is changed or looked | `[{"address": "unit#signup-form/finding/PHONE_FORMAT", "at": "2026-12-25T09:35:00.000100Z"}]` | CORR (7); M20 PART 3 (a field's own time declared); NC3 (field name, shape, and that the fact is stored on the referrer); question 26 |

A child's records sit inside its lane, and no record carries a `lane` field: the containers `scope`, `note`, `wait`, and `finding` are declared a second time with `lane` as their parent, at addresses `<unit>/lane/<lane>/<container>/<id>`, names unique per parent (MASTER TWO; HOW_PIECES point 11; the entry 2026-12-19-ruling-the-shape-of-record-names; the entry 2026-12-19-ruling-reads-and-cost-and-the-docs-write-path; ML35 part M; UVS (7); NC4). The lane record holds its recipe, its report, its nested records, and its journal entries (2.8).

### 1.3 Reserved-area records: trace, removal, declaration

These are not loadable containers of the unit module. They live in the module's reserved underscore areas (`_trace` for trace and removal records, `_decl` for declaration records, as TABLE3 names them), admitted at storage's front door and known to the sweep, outside every load, listing, and search (M20 PART 4 SETTLED; ML35 part G; CODE BREAKS 4).

Trace record (one per change in place; none for a write leaving the bytes equal; a removal has one fixed name), all fields never change after the trace lands:

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `record` | never | set when the trace lands | `"unit#signup-form/scope/form-fields"` | M20 PART 4; trace name built from record name and version replaced |
| `version` | never | the version it replaced | `1` | M20 PART 4 point 2 |
| `at` | never | when the change landed, from the clock | `"2026-12-25T09:18:00.000005Z"` | M20 PART 4 |
| `change` | never | `changed`, `wrong`, or `not_said` | `"changed"` | M20 PART 4; A33 birth-time entry |
| `why` | never | the why of a correction, empty where not said | `"phone rule read from the carrier spec"` | M20 PART 4; CORR (6) |
| `part` | never | the part named, an exact stretch replaced, or text added at the end; empty where none | `"plan line 2"` | M20 PART 4 point 3; CORR (12) |
| `caller` | never | one optional line field `kind:id`, omitted when unsaid and never the process id; the view shows the omitted value as null | `null` (omitted; `"harness:ses_01"` when an identity exists) | ML35 part I; M20 PART 4; MASTER smaller (one optional line field kind:id, omitted when unsaid, XPASS); TABLE3 3.2 |
| `unit` | never | the writing unit when known, else null | `"signup-form"` | M20 PART 4 point 3 |
| `scope` | never | the writing scope when known, else null | `"signup-form/scope/form-fields"` | M20 PART 4 point 3; TABLE3 3.2 |
| `fingerprint` | never | the sha256 hex, 64 lowercase hex characters with no prefix, of what stood before | `"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b"` | M20 PART 4 point 3; CORR (14); TABLE3 3.2 |
| `whole` | never | the whole record as it stood, the stored value before the change | the record as it stood (complete exemplar in 4.11) | M20 PART 4 point 3; CORR (3) |

Removal record (one fixed name under the record's name, so a get answers removed and why and a create checks reuse with one read), fields never change:

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `removed` | never | true | `true` | M20 PART 4 point 4; ML35 part G |
| `why` | never | the reason given on `remove` | `"superseded by the signup-form scope"` | M20 PART 4 point 4 |
| `at` | never | when removed | `"2026-12-25T09:55:00.000200Z"` | NC5 (fixed removal record shape) |

Declaration record (one per container of every module, in the `_decl` reserved area of its module's namespace, identified by module, parent, and name, names unique per parent; the containers `scope`, `note`, `wait`, and `finding` are declared a second time with `lane` as their parent, names unique per parent; declarations are records like any, carrying the mechanical fields of 1.1 after their declared fields, read by one command, checked before a change breaks data, traced when changed by the shared logic; a declaration written by an installer is untraced in this wave. The stored spelling is the declaration grammar of TABLE3 4.2 to 4.4: field order `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove`, then the mechanical fields; `fields` is one line per declared field in the field grammar with the trailing word `never` on a field that never changes; `moves` is one line per status move; `remove: "never"` is the one line saying a thing of this kind is never removed; references are built-in `ref` lines, never a declared field; there is no `kinds` list, that list being the misreading of the third rule (MASTER third rule; MASTER smaller; XPASS; TABLE3 4.2 to 4.4)):

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `module` | never | the owning module | `"unit"` | A33 declarations entry; M20 PART 5; TABLE3 4.2; XPASS (field order module, parent, name) |
| `parent` | never | the container it sits inside; empty at the top | `"unit"` | A33 declarations entry; TABLE3 4.2 |
| `name` | never | the container's name, unique per parent | `"scope"` | A33 declarations entry; TABLE3 4.2 |
| `description` | in place with a trace | `correct` | `"a scope of work inside a unit"` | NC6 (declaration fields follow the record rules); TABLE3 4.2 |
| `minting` | never | `given` or `generated` | `"given"` | A33 declarations entry (minting); store container `detail` declares `given`; NC32 (question 31); TABLE3 4.2 |
| `fields` | in place with a trace | changed by the module's declaration update, a migration step when ctx's own declaration changes | `["objective: required line", "criteria: optional line", "plan: optional lines", "status: required line one-of waiting|in_hand|concluded|dropped", "part_of: required line", "outcome: optional line", "dropped_why: optional line", "title: optional line", "description: optional line", "details: optional line", "rhythm: optional line", "looked: optional lines"]` | M20 PART 5; ML35 part H; TABLE3 4.2 (field line grammar, trailing `never` on a field that never changes); NC7; question 21 |
| `moves` | in place with a trace | one line per status move: the move's name, `from` the statuses it may start from (`none` for a creating move, alternatives joined by `|`), `to` the status it ends in, and `needs` the fields or correction facts it requires; names moves, not a face's commands | `["begin from none to in_hand|waiting needs objective", "turn to from waiting to in_hand", "park from in_hand to waiting", "conclude from in_hand|waiting to concluded needs outcome", "drop from waiting|in_hand to dropped needs why", "reopen from concluded|dropped to in_hand needs how, why"]` | A33 rules entry; ML35 part H (moves list names moves, not commands); TABLE3 4.2, 4.3 (move line grammar); NC7 |
| `remove` | in place with a trace | the one line saying a thing of this kind is never removed: `remove: "never"`; absent, a record of the container may be removed and is traced; `unit`, `scope`, `lane`, `entry`, and `journal` carry it, and `note`, `wait`, `finding`, `gate`, and `rhythm` do not (3.9) | `"never"` | M20 PART 5 second piece; A33 rules entry (the third rule is remove: never); MASTER third rule (the kinds list is a misreading); TABLE3 4.2, 4.3 |
| `_born`, `_changed`, `_change`, `_version` | as 1.1 | shared logic at every write; declarations are records like any, the mechanical fields stored after the declared fields | `_born "2026-12-25T08:00:00.000000Z"`, `_changed "2026-12-25T08:00:00.000000Z"`, `_change "not_said"`, `_version 1` | M20 PART 3; A33 declarations entry; 1.1; TABLE3 2.1 (mechanical fields after declared fields and ref lines) |

The three rules a declaration states are a field that never changes (the trailing `never` on the field's line in `fields`), the moves of a status (the `moves` line list and section 3), and a thing of this kind never removed (the line `remove: "never"`; absent, a removal of that container is allowed and traced). Checked in the shared logic, which holds the record as it stood and as it will be; the front door keeps names and shapes (A33 rules entry; M20 PART 5; TABLE3 4.3). A removed kind is not a declaration rule: the kinds of a gate fact are the values of its never-changing `kind` field, declared on that field's line (2.6).

## 2. The containers of the unit module

Container summary:

| container | parent | address form | minting | example record |
| --- | --- | --- | --- | --- |
| `unit` | none | `<unit>` | given | 4.1 |
| `scope` | `unit`, and `lane` inside a lane | `<unit>/scope/<name>`; `<unit>/lane/<lane>/scope/<name>` | given | 4.2 |
| `note` | `unit`, and `lane` inside a lane | `<unit>/note/<id>`; `<unit>/lane/<lane>/note/<id>` | generated (`n1`, `n2`) | 4.3 |
| `wait` | `unit`, and `lane` inside a lane | `<unit>/wait/<id>`; `<unit>/lane/<lane>/wait/<id>` | generated (`w1`, `w2`) | 4.4 |
| `finding` | `unit`, and `lane` inside a lane | `<unit>/finding/<NAME>`; `<unit>/lane/<lane>/finding/<NAME>` | given | 4.5 |
| `gate` | `unit` | `<unit>/gate/<id>` | generated (`g1`, `g2`) | 4.6 |
| `entry` | `unit` | `<unit>/entry/<slug>` | given (carried old slug) | 4.7 |
| `lane` | `unit` | `<unit>/lane/<name>` | given | 4.8 |
| `journal` | `lane` | `<unit>/lane/<name>/journal/<slug>` | given (carried old slug) | 4.9 |
| `rhythm` | `unit` | `<unit>/rhythm/<name>` | given | 4.10 |

A record's name is its address without the module; containers stay flat and the nesting is carried by the address (A33 names entry; HOW_PIECES point 11 as amended at A33). A child's records sit inside its lane: the containers `scope`, `note`, `wait`, and `finding` are declared a second time with `lane` as their parent, at addresses `<unit>/lane/<lane>/<container>/<id>`, names unique per parent, and no record carries a `lane` field (MASTER TWO; NC4; question 14). The lane record holds its recipe, its report, its nested records, and its journal entries (2.8). The stored container words are today's words with the real today addresses: `gate` for a gate fact, `entry` for a unit's old entry, and `journal` for a lane's entries (MASTER smaller; XPASS); container key words are named choices where the draft names the container in prose: NC8 (`gate`, `entry`, `journal` as key words, every today address real with no alias, the load labelling old entries and lane entries old). Minting: note, wait, and gate mint generated ids (`n`, `w`, `g`); entry and journal carry given old slugs; the other containers are given names (NC32; question 31).

### 2.1 `unit`

Declaration: name `unit`, parent none, minting given, remove: never (a unit ends by `end`). Moves: begin, end, reopen (section 3.3).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:00:00.000001Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T10:05:00.000300Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"changed"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `4` | M20 PART 3 |
| `title` | in place with a trace | born from name, `correct` part `title` | `"Signup form"` | D23 THE NAMES; NC1; 1.2 |
| `objective` | in place with a trace | `begin` sets; `correct` part `objective` | `"Ship the signup form's field checks"` | D23 UNIT begin; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC1 |
| `status` | only by its own acts | `begin` creates `active`; `end` sets `closed`; `reopen` sets `active`; one pair of words stored and shown alike (provisional, put to the human with the names; MASTER smaller; XPASS) | `"closed"` | D23 UNIT; section 3.3; NC36; question 34 |
| `outcome` | in place with a trace | `end` sets it (required); `reopen` leaves the old text stored and unshown while open; `correct` edits it | `"Shipped the field checks in release 0.96.0"` | D23 UNIT end; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC9 (reopen clears no text; old outcome stays stored) |
| `part_of` | in place with a trace | `begin` from a scope of another unit sets the other unit's scope address; `correct` | `null` | D23 UNIT begin; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection); NC1 |
| `repos` | in place with a trace | `correct` on part `repos` only; the bootstrap alias carries the old repos argument at birth (XPASS) | `["web"]` | ML35 part K (repos and reference units are fields set by the correcting act); MASTER smaller (repos set by correct part repos only, XPASS); M20 PART 7 (old state's repos carried) |
| `ref_units` | in place with a trace | `correct` on part `ref_units` only | `[]` | ML35 part K; MASTER smaller (XPASS); M20 PART 7 (old reference units carried) |
| `rhythm` | only by its own acts | `rhythm take` on the unit (section 3.7), empty when none; a repeated take replaces in place with a trace (NC34; question 4) | `"release-train"` | D23 RHYTHM take; RHY A35 amendment; NC10 (taken rhythm is a field on the piece, no run record); NC34 |
| `looked` | only by its own acts | `looked` | `[]` | CORR (7); 1.2; NC3 |

Its references are built-in `ref` lines (1.2), only `correct` on part `refs` and the reference check write them (CHECK note 1; NC2; question 8).

### 2.2 `scope`

Declaration: name `scope`, parent `unit` (declared a second time with parent `lane` for a scope inside a lane, MASTER TWO; NC4), minting given, remove: never (a scope is dropped). Moves: begin, turn to, park, conclude, drop, reopen (section 3.1). Today's task maps here: TODO waiting, IN_PROGRESS in hand, DONE concluded with the receipt text as outcome, dropped dropped (D23 KEPT FOR COMPATIBILITY; M20 PART 7).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:01:00.000002Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:31:20.004000Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"changed"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `3` | M20 PART 3 |
| `title` | in place with a trace | born from name; `correct` part `title` | `"Form fields"` | D23 THE NAMES; NC1; 1.2 |
| `objective` | in place with a trace | `begin` sets (required); `correct` part `objective` | `"Check every signup field before submit"` | D23 WHAT IS STORED; D23 SCOPE begin; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `criteria` | in place with a trace | `begin` may set; `correct` part `criteria` | `"Each field rejects its bad cases"` | D23 WHAT IS STORED; D23 SCOPE begin; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `plan` lines added | only by its own acts | `plan add` appends lines, numbering stable from 1; a line is one of what is left while unticked | `[{"text": "Validate email", "ticked": true}, {"text": "Validate phone", "ticked": false}]` | D23 SCOPE plan add and plan tick; TCS LATER AT A35 (short checklist); D23 WHAT IS STORED |
| `plan` line text | in place with a trace | `correct` on the named line; a wrong line text is corrected in place (NC11) | `"Validate phone"` | D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a plan line); D23 SCOPE plan tick; NC11 |
| `plan` line tick | in place with a trace | `plan tick` sets ticked true; ticking an already ticked line answers rc 0 saying it is ticked already, nothing refused; `correct` on the line's tick sets it true or false, as it takes a line's text, so a mistaken tick is removed; no separate untick act and no line removal (MASTER smaller; XPASS; NC11; question 12) | `false` | D23 SCOPE plan tick; TCS LATER AT A35; MASTER smaller (ticked twice rc 0 and correct untick); NC11 |
| `status` | only by its own acts | begin, turn to, park, conclude, drop, reopen; ctx turns a waiting scope in hand by itself on the listed acts (section 3.2) | `"concluded"` | D23 SCOPE; D23 WHAT IS STORED; A33 rules entry; ML35 part D; section 3.1 |
| `part_of` | in place with a trace | `begin` sets (filled in as the scope in hand when begun for now, else the unit when none is in hand; said outright as this one or nothing when begun for later); `correct` on the connection | `"unit#signup-form"` | D23 SCOPE begin; UVS WHAT A SCOPE IS PART OF; REPLAY DRAFT_QUESTIONS 2 (the unit when none is in hand); D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection); question 3 |
| `outcome` | in place with a trace | `conclude` sets (required); `reopen` leaves the old text stored and unshown while open; `correct` edits it | `"Field checks ship behind the flag"` | D23 SCOPE conclude; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC9 |
| `dropped_why` | in place with a trace | `drop` sets (required); `reopen` leaves it stored and unshown; `correct` edits it | `null` | D23 SCOPE drop; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; NC9 |
| `description` | in place with a trace | carried by migration; `correct` | `"Extend signup validation"` | M20 PART 7 (old task description carried); NC12 (carried as its own field although D23 WHAT IS STORED names fewer); question 3 |
| `details` | in place with a trace | carried by migration; `correct` | `"Server rules mirror client ones"` | M20 PART 7 (old task details carried); NC12; question 3 |
| `rhythm` | only by its own acts | `rhythm take` on the scope (section 3.7); empty when none; a repeated take replaces in place with a trace (NC34; question 4) | `null` | D23 RHYTHM take; RHY A35 amendment; NC10; NC34 |
| `looked` | only by its own acts | `looked` | `[]` | CORR (7); 1.2; NC3 |

A scope's references are built-in `ref` lines (1.2), set at birth by `scope begin` (`--ref`) or by `correct` on part `refs`, and carried by migration from the old task's refs (M20 PART 7; CHECK note 1; commands 1.1 scope begin and its Q11; NC2; question 3). A scope inside a lane is a record at `<unit>/lane/<lane>/scope/<name>` (MASTER TWO; NC4).

The draft's `begin` says it may say `why`; the merged list ruled at A35 that `begin` takes no `why` (ML35 part N, RULINGS question 18), so no `why` field exists.

### 2.3 `note`

Declaration: name `note`, parent `unit` (declared a second time with parent `lane` for a note inside a lane, MASTER TWO; NC4), minting generated (`n1`, `n2`; NC32; question 31), no `remove: "never"` line (a note may be removed, 3.9). Its text never changes; a wrong note is put right by a new note that names it and takes its place in front (D23 NOTE; CORR (19)).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:02:00.000003Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:22:00.000008Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `2` | M20 PART 3 |
| `text` | never | set at `note add`; a wrong text is put right by a new note, never edited | `"Deniz said the phone rule must allow +90 numbers"` | D23 NOTE (a note's text never changes); CORR (19) |
| `said_by` | never | set at `note add`; `human` for the person in the conversation, a name only for someone outside it | `"Deniz"` | D23 NOTE; D23 THE NAMES (the is-human rule) |
| `about` | in place with a trace | `note add` sets (empty list is about no scope, said by naming none); when the new note names `puts_right` and its own about is not named, it takes the puts-right note's about (ML35 part N; REPLAY DRAFT_QUESTIONS 7); `correct` on the connection | `["unit#signup-form/scope/form-fields"]` | D23 NOTE; UVS (4) and 2026-12-13 ruling; ML35 part N; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection); question 22 |
| `puts_right` | never | set at `note add` when the new note names the note it puts right; the old note's `standing` changes in the same write; a new note naming `puts_right` takes that note's about unless its own about is named (ML35 part N) | `null` | D23 NOTE; REPLAY DRAFT_QUESTIONS 7; ML35 part N; NC13 (field spelling); question 22 |
| `standing` | only by its own acts | `note let go`, put right by a new note (`put_right`), digested by `finding settle` or a scope's conclusion/outcome; natural leave with the last scope it is about or the unit's end is derived at load, not stored | `"digested"` | D23 NOTE; DIG (verdict and A35 additions); UVS (3), (4); NC14 (explicit leaves stored, natural leaves derived) |
| `left` | only by its own acts | same acts as `standing`; the reason text, complete examples `let go: asked and answered`, `put right by n2`, `digested by finding PHONE_FORMAT` | `"digested by finding PHONE_FORMAT"` | D23 NOTE; NC14 |
| `looked` | only by its own acts | `looked` | `[]` | CORR (7); NC3 |

A note's references are built-in `ref` lines (1.2), set at `note add` and by `correct` on part `refs` (CHECK note 1; NC2; question 8). A note inside a lane is a record at `<unit>/lane/<lane>/note/<id>` (MASTER TWO; NC4).

### 2.4 `wait`

Declaration: name `wait`, parent `unit` (declared a second time with parent `lane` for a wait inside a lane, MASTER TWO; NC4), minting generated (`w1`, `w2`; NC32; question 31), no `remove: "never"` line (a wait may be removed, 3.9). A wait always says what it is about; the about may be one scope, several, or none said outright (`none`) (D23 WAIT; UVS WHAT A WAIT IS ABOUT; 2026-12-13 ruling). A wait has no reference lines; it is not in the cross-cutting references row and has no `looked` field.

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:04:00.000004Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:12:00.000009Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `2` | M20 PART 3 |
| `on` | in place with a trace | `wait on` sets (required); `correct` | `"human"` | D23 WAIT on; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (correct on what states what is true now); NC15 (`on` and `for` correctable in place); question 16 |
| `for` | in place with a trace | `wait on` sets (required); `correct` | `"the signup copy review"` | D23 WAIT on; NC15 |
| `about` | in place with a trace | `wait on` sets (required, empty list is none said outright); `correct` on the connection | `["unit#signup-form/scope/form-fields"]` | D23 WAIT; UVS 2026-12-13 ruling; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `state` | only by its own acts | `wait on` creates `open`; `wait arrived` sets `arrived`; `wait let go` sets `let_go`; a closed wait never reopens (a new need is a new wait) | `"arrived"` | D23 WAIT; NC16 (closed is final) |
| `what` | in place with a trace | `wait arrived` sets what came, unless a finding settled in the same command carries the words; `correct` edits it | `"The copy is approved as written"` | D23 WAIT arrived; ML35 part N (an arrival says what came or rides a finding); NC17 (`what` correctable in place) |
| `read_at` | in place with a trace | `wait arrived` may set where it is read; `correct` | `"unit#signup-form/finding/COPY_APPROVED"` | D23 WAIT arrived; D23 FROM OUTSIDE (where what came is read); REPLAY DRAFT_QUESTIONS 4 (optional); NC17 |
| `finding` | in place with a trace | `wait arrived` with a finding settled in the same command sets its ref; `correct` | `"unit#signup-form/finding/COPY_APPROVED"` | D23 WAIT arrived; D23 FINDING settle (a ruling said once); NC17 |
| `child` | never | set at birth in the same write that creates the wait for a handback or a lane's return: the unit or lane waited on | `null` | D23 UNIT begin; D23 LANE delegate; NC18 (field name) |
| `why` | in place with a trace | `wait let go` sets the reason; `correct` edits wording | `null` | D23 WAIT let go (with why); NC17 |

A wait inside a lane is a record at `<unit>/lane/<lane>/wait/<id>` (MASTER TWO; NC4).

### 2.5 `finding`

Declaration: name `finding`, parent `unit` (declared a second time with parent `lane` for a finding inside a lane, MASTER TWO; NC4), minting given, no `remove: "never"` line (a finding may be removed, 3.9). Moves: settle, replace, withdraw (section 3.4). Findings are always in front and whole; a replaced finding is reachable at its address and no longer loaded (UVS (5); D23 FINDING). A finding a child settles inside its lane is a proposal inside the lane, and the parent settles it in the unit (MASTER TWO; UVS (7)).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:08:00.000006Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:22:00.000008Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"changed"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `2` | M20 PART 3 |
| `title` | in place with a trace | born from name or title; `correct` part `title` | `"Phone format"` | D23 THE NAMES; NC1; 1.2 |
| `statement` | in place with a trace | `finding settle` sets (required); `correct` on the labelled part or exact stretch | `"Phone numbers are stored in E.164 form"` | D23 FINDING settle; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW; CORR (1), (12) |
| `said_by` | never (optional line, omitted when not given) | set at `finding settle` and `finding replace` (`human` for the person in the conversation, a name only for someone outside it, as a note's `said_by` in 2.3); never changed, with no `correct` part for it | `"human"` | D23 THE NAMES (the is-human rule); commands 1.2 finding settle and replace (`--said-by` takes `human` or a name), 1.6 get (`said by:`), commands Q30 (named choice adopting the replay) |
| `reason` | in place with a trace | `finding settle` sets, required unless notes carry it; `correct` | `"The carrier API rejects local formats"` | D23 FINDING settle (with its reason or the notes that carry it); D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `ruled_out` | in place with a trace | `finding settle` may set; `correct` | `"Storing the raw typed string"` | D23 FINDING settle (may say what was ruled out); D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW |
| `settled_in` | in place with a trace | `finding settle` sets: the scope in hand when exactly one is in hand (filled in, answer says so), named otherwise, empty at the unit when none; `correct` on the connection | `"unit#signup-form/scope/form-fields"` | D23 FINDING (master's choice, not ruled: records the scope settled in); REPLAY DRAFT_QUESTIONS 2; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (a connection) |
| `digests` | in place with a trace | `finding settle` sets exactly the notes and old entries it names (nothing inferred); `correct` amends the set; each named item leaves the front; on `withdraw` what it digested comes back in front, the set staying stored | `["unit#signup-form/note/n1"]` | D23 FINDING settle; DIG A35 additions; D23 FINDING withdraw; A33 rules move facts on trace; NC19 (`digests` amended through `correct`, not cleared on withdraw) |
| `status` | only by its own acts | `finding settle` creates `stands`; `finding replace` sets `replaced`; `finding withdraw` sets `withdrawn` | `"stands"` | D23 FINDING; UVS (5); section 3.4 |
| `successor` | only by its own acts | `finding replace` sets on each replaced finding the successor's address; never changes after | `null` | D23 FINDING replace (a successor takes the place of one or several); NC20 (field name) |
| `withdrawn_why` | in place with a trace | `finding withdraw` sets the reason (required); `correct` edits wording | `null` | D23 FINDING withdraw (with the reason); D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (in place with a trace); NC20; question 28 |
| `looked` | only by its own acts | `looked` | `[]` | CORR (7); NC3 |

A finding's references are built-in `ref` lines (1.2), set by `finding settle` and `finding replace` and by `correct` on part `refs` (M20 PART 7 (findings stay findings); CHECK note 1; NC2; question 8). A finding inside a lane is a record at `<unit>/lane/<lane>/finding/<NAME>` (MASTER TWO; NC4).

### 2.6 `gate` (gate fact)

Declaration: name `gate`, parent `unit`, minting generated (`g1`, `g2`; NC32; question 31), no `kinds` list and no `remove: "never"` line (a gate fact may be removed, 3.9); its `kind` field is declared one-of `closed`, `skipped`, `word` with trailing `never` on its field line (A33 rules entry; M20 PART 5; section 1.3; MASTER third rule; TABLE3 4.2). A gate fact records a gate closed or skipped and the human's word in advance (RHY A35 amendment; ML35 part C; D23 RHYTHM). `closed` and `skipped` are born final and never change; only a `word` record has a standing that changes, by its own act `word take-back`. The container word is `gate` with the address `<unit>/gate/<id>` (MASTER smaller; XPASS; NC8).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:26:00.000010Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:26:00.000010Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `1` | M20 PART 3 |
| `kind` | never | born `closed`, `skipped`, or `word`, the field's declared one-of with trailing `never` | `"closed"` | A33 rules entry; M20 PART 5; MASTER third rule (no kinds list, the field line declares the one-of); NC21 (one `gate` container carries the three kinds) |
| `piece` | never | the unit or scope the gate belongs to, at birth | `"unit#signup-form/scope/form-fields"` | D23 RHYTHM (a piece of work, the unit or a scope, takes a rhythm); NC21 |
| `gate` | never | the gate named, at birth; null on a `word` | `"REVIEW"` | D23 RHYTHM; RHY (3), (4); NC21; NC35; question 33 |
| `why` | never | the skip's reason (required on `skipped`) or a short text of evidence on `closed` (optional); null on `word` | `"Reviewed in the field-checks walk"` | D23 RHYTHM gate skip (says why); ML35 part N (a gate close may carry a short text of evidence); NC22; NC35 |
| `holder` | never | who held the gate: `human`, `agent`, or `check`, read from the rhythm step as it stood; `human` on `word` | `"human"` | RHY (4) (a step says who holds its gate); D23 RHYTHM; NC23 (copied onto the fact so a changed rhythm re-reads nothing); NC35 |
| `check` | never | the command when holder is `check`, else null; null on `word` | `null` | RHY (4) (a check naming its command); NC23; NC35 |
| `basis` | never | what the act stood on: `moment`, `word`, `agent`, or `check`; `word` on a word fact; on a closed or skipped fact `word` only when a standing word fact is named in `word` | `"moment"` | RHY (5) and (6); D23 RHYTHM; NC23; NC35; question 33 |
| `word` | never | the standing word gate fact's address when a closed or skipped fact stood on a word (basis `word`), else null; null on a word fact itself | `null` | RHY (5) (the human's word in advance); NC23; NC35 |
| `hands` | never | on `word`: the gates the word hands over, `[]` where it hands none (a skip-only, shaping-only, or taking-only word); `[]` on closed and skipped | `[]` | RHY (5); D23 RHYTHM (the human's word in advance); NC21; NC35 |
| `skip` | never | on `word`: true when the word also hands over skipping; false otherwise | `false` | RHY (5); ML35 part N (a gate may be skipped with the word in advance); NC21 |
| `shapes` | never | on `word`: true when the word allows shaping a unit's own rhythm (the commands' `--shapes`); false otherwise | `false` | MASTER smaller (a word carries shaping and taking grants); RHY (5); NC37; question 29 |
| `takes` | never | on `word`: the rhythm names the word allows taking (the commands' `--takes`), one or more, `[]` otherwise | `[]` | MASTER smaller (a word carries shaping and taking grants); RHY (5); NC37; question 29 |
| `said` | never | on `word`: the human's words; `""` on `closed` and `skipped` | `""` | D23 RHYTHM; NC21; NC35 |
| `standing` | only by its own acts | on `word`: `open` at birth, `taken_back` by `word take-back` (with its why on the trace); null and never changed on `closed` and `skipped` | `null` | D23 RHYTHM (the human's word in advance is recorded and can be taken back); RHY (5); NC24; NC35 |

Defaults by kind: on `closed` and `skipped`, `hands` is `[]`, `skip` false, `shapes` false, `takes` `[]`, `said` `""`, `standing` null, `gate` is the named gate, `why` the evidence or required reason, and `holder`, `check`, `basis`, and `word` are copied from the rhythm step and the act (`check` names the command when holder is `check`; `basis` is `word` only when a standing word fact is named in `word`). On `word`, `gate`, `why`, `check`, and `word` are null, `holder` is `human`, `basis` is `word`, `hands` the gates handed over, possibly empty (a skip-only, shaping-only, or taking-only word), `skip` whether skipping is also handed, `shapes` whether shaping a unit's rhythm is granted, `takes` the rhythms the word allows taking, `said` the words, and `standing` `open`; a closed or skipped fact standing on that word names its address in `word` and sets basis `word` (NC35; question 33; stored examples in 4.6).

### 2.7 `entry`

Declaration: name `entry`, parent `unit`, minting given (carried old slug; NC32; question 31), remove: never (old entries are never rewritten). The container word is `entry`, today's real address `<unit>/entry/<slug>` with no alias, and the load labels its records old entries (MASTER smaller; XPASS; NC8). Old entries are today's journal entries shown apart, never rewritten; their closers still close what they name; an entry still waiting on someone stays an old entry; each keeps its own period field; @anchor lines are dropped by the dry run and counted (JBN (4); M20 PART 7; PER A33 entry; A33 mapping entry). An old entry can be let go, digested by a finding, or digested by a conclusion's outcome (D23 NOTE let go; D23 SCOPE conclude; ML35 part N).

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
| `rhythm` | never | carried from the entry's RHYTHM stamp | `"work 6 EXECUTE"` | JBN (4); M20 PART 7 |
| `closes` | never | carried from the entry's CLOSES lines, each closing what it names | `[]` | JBN (4); M20 PART 7; CORR (20) |
| `supersedes` | never | carried from the entry's SUPERSEDES lines | `[]` | M20 PART 7; CORR (20) |
| `standing` | only by its own acts | `old entry let go` sets `left`; `finding settle` or a scope's conclusion or outcome digests sets `digested`; values `in_front`, `digested`, `left` | `"in_front"` | D23 NOTE let go; D23 SCOPE conclude; D23 FINDING settle; NC14; question 7 |
| `left` | only by its own acts | same acts as `standing`; reason text, complete examples `let go: settled by A35`, `digested by finding PHONE_FORMAT`, `digested by the outcome of form-fields` | `null` | D23 NOTE let go; NC14; question 7 |
| `looked` | only by its own acts | `looked` | `[]` | CORR (7); NC3 |

An old entry's references are built-in `ref` lines (1.2) carried from its REF lines at migration and never rewritten or corrected in place (M20 PART 7 (old references carried); JBN (4) (old entries never rewritten); question 7).

### 2.8 `lane`

Declaration: name `lane`, parent `unit`, minting given, remove: never (a lane ends by its own act, `drop` or `conclude`). A lane's record carries a scope's fields and moves with its recipe and report (ML35 part L; D23 LANE); a lane is a scope handed to a child, part of the scope the parent is in. It carries every field of 2.2 (`title`, `objective`, `criteria`, `plan` lines and ticks, `status`, `part_of`, `outcome`, `dropped_why`, `description`, `details`, `rhythm`, `looked`) with the same ways of change and ruling, plus `recipe` and `report` below, and its references are built-in `ref` lines (1.2). A lane has no `lane` field of its own; its nested records (`scope`, `note`, `wait`, `finding` at `<unit>/lane/<lane>/<container>/<id>`) and its journal entries (container `journal`) live inside it (MASTER TWO; NC4). A lane's load reads its own records, its brief, the scope it was handed from, and the unit findings (MASTER TWO; ML35 part L; the entry 2026-12-19-ruling-reads-and-cost-and-the-docs-write-path).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born`, `_changed`, `_change`, `_version` | as 1.1 | shared logic at every write | `_born "2026-12-25T09:40:00.000020Z"`, `_version 2` | M20 PART 3; 1.1 |
| scope fields of 2.2 | as 2.2 | as 2.2; `delegate` begins with `objective` the brief, `status` in hand, `part_of` the scope handed from or the unit when none is in hand, and `title` the lane name | `"objective": "Check invoice numbering against the ledger"` | ML35 part L; D23 LANE; 2.2; question 17 |
| `recipe` | in place with a trace on `delegate --replace` of an unstarted lane, never otherwise | written whole by `delegate`, its fixed blocks (goal, branch, write scope, scope steps, report sections, boundary, refs, facts and the rest ctx lane create takes today), fixed at birth; rewritten whole by `delegate --replace` on an unstarted lane from the flags, every check rerun, its journal and report kept; a started lane's changed brief is a new lane | `{"goal": "Check invoice numbering against the ledger", "branch": ".worktrees/signup-form on branch unit/signup-form at 8dc45b2c, clean", "report_sections": ["VERDICT", "FINDINGS"], "boundary": "never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/invoice-check/; every command through ctx run; never leave a background process", "scope": ["file#web/src/invoice.ts"], "rhythm": "work 6 EXECUTE"}` | D23 LANE delegate; ML35 part L (delegate writes the recipe's fixed blocks, the boundary among them); commands 1.3 lane delegate and ruling L (`--replace` on an unstarted lane); NC25 (`recipe` fixed at birth, rewritten whole by `delegate --replace` on an unstarted lane, every check rerun, journal and report kept; a started lane's changed brief is a new lane) |
| `report` | in place with a trace | kept on the report's own act taking the text on standard input in today's section grammar (a section opening at column 0 as its name and two colons, one section or the whole), at any time before the conclusion, stored as the labelled parts (MASTER FOUR; XPASS); `correct` on a labelled part, a later change of a written section being a correction like any other; `conclude` carries no report text and checks only that every section its recipe names is there and not empty; its sections are addressable as an address's last segment | `{"VERDICT": "done: invoice ids match the ledger", "FINDINGS": "none"}` | ML35 part L (report's sections labelled parts addressable as an address's last segment); D23 LANE conclude (refused while report empty or lacks a named section); MASTER FOUR (report act on stdin, conclude checks sections only); UVS A LANE'S REPORT; NC26 (`report` stored as a map of section name to text) |

### 2.9 `journal`

Declaration: name `journal`, parent `lane`, minting given (carried old slug; NC32; question 31), remove: never (old lane entries are never rewritten). The container word is `journal`, today's real address `<unit>/lane/<name>/journal/<slug>` with no alias, and the load labels its records old (MASTER smaller; XPASS; NC8). Migrated lane journal entries are records inside the lane, old lane entries; never rewritten (A33 names entry; M20 PART 7; M20 PART 6). New lane work uses the lane's nested containers with the lane as parent (NC4, NC27; MASTER TWO).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | null, unknown at migration | `null` | M20 PART 3; ML35 part H |
| `_changed` | only by its own acts (every write) | shared logic at each write | `null` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `not_said` at migration | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 at migration | `1` | M20 PART 3; ML35 part H |
| `what` | never | carried from the lane entry's WHAT | `"Read the ledger schema and mapped invoice ids"` | M20 PART 7 (lane entries old lane entries inside it) |
| `date` | never | date known from the entry's slug | `"2026-12-19"` | M20 PART 3; M20 PART 7 |
| `period` | never | carried from its anchor; the anchor line dropped and counted | `"A35"` | M20 PART 7 (period markers dropped, old entries keep their period); PER A33 entry |
| `group` | never | carried from GROUP | `"build"` | M20 PART 7 |
| `thread` | never | carried from THREAD | `null` | M20 PART 6; M20 PART 7 |

Its references are built-in `ref` lines (1.2), carried from the old REF lines and never rewritten (M20 PART 7); it has no `looked` field and no `lane` field, its lane being its parent and its name `<unit>/lane/<lane>/journal/<slug>` (MASTER TWO; NC4; question 26).

### 2.10 `rhythm`

Declaration: name `rhythm`, parent `unit`, minting given, no `remove: "never"` line (a rhythm is removed by `rhythm remove`, traced). A unit's own rhythm made on the fly, a record; the workspace's and the extensions' rhythms stay files and the builtin stays compiled, not records; promoting a unit's rhythm is a person's copy into the workspace's files; the word `rhythm` is no longer reserved at the unit module's top (ML35 part C; RHY A35 amendment; D23 RHYTHM). Defined, changed, and removed on the human's yes at the moment or in advance; removed with a reason leaves a removal trace and its name is never used again (D23 RHYTHM; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW remove).

| field | how it changes | the acts | example value | ruling or named choice |
| --- | --- | --- | --- | --- |
| `_born` | never | shared logic at first write | `"2026-12-25T09:50:00.000022Z"` | M20 PART 3; 1.1 |
| `_changed` | only by its own acts (every write) | shared logic at each write | `"2026-12-25T09:50:00.000022Z"` | M20 PART 3 |
| `_change` | only by its own acts (every write) | `changed` / `wrong` / `not_said` | `"not_said"` | M20 PART 3 |
| `_version` | only by its own acts (every write) | 1 then +1 each change in place | `1` | M20 PART 3 |
| `title` | in place with a trace | born from name; `correct` part `title` | `"Release train"` | D23 THE NAMES; NC1; 1.2 |
| `use_when` | in place with a trace | `rhythm define` sets the trigger; `correct` on part `use_when` | `"when a change ships to adopters"` | D23 RHYTHM; RHY (1) (a rhythm belongs to a piece of work); NC28 (field spelling of the trigger) |
| `activation` | in place with a trace | `rhythm define` sets `propose` or `auto`; `correct` | `"propose"` | the workspace laws' rhythm contract (`@rhythms` activation: propose|auto); NC28; question 19 |
| `steps` | in place with a trace | `rhythm define` sets ordered steps, each `{gate, outcome, holder}` with holder `human`, `agent`, or `check:<command>`; `correct` on a named step, or `rhythm change` on the human's yes, which adds a step with the standard step value and `--before=<GATE>` beside it to place the step (MASTER smaller; XPASS) | `[{"gate": "REVIEW", "outcome": "the change read whole by the human", "holder": "human"}, {"gate": "CHECKS", "outcome": "the checks green", "holder": "check:ctx docs gate"}]` | RHY (4) (a step says who holds its gate, the human, a check naming its command, or the agent); D23 RHYTHM; CORR (15) (a rhythm states what is true now); MASTER smaller (rhythm change adds a step with --before); NC28 |

## 3. Status moves

### 3.1 Scope statuses and moves

Statuses: `waiting` (open, not in focus), `in_hand` (open and in focus, today's in progress), `concluded`, `dropped` (D23 THE NAMES and SCOPE; D23 WHAT IS STORED). Every move is one write; `_version` increases and the trace holds the whole record as it stood (M20 PART 3; M20 PART 4). A move's facts that are a correction's fact go on the trace and not on the record (A33 rules entry). The needs column names the fields a move requires; the fills column names the fields it writes. Command examples in section 3 are illustrative shapes; the spellings of commands and flags are the contract of table 2 (`one-wave/tables/commands.md`), and no flag contract is claimed here.

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `begin` | none | `in_hand` (default) or `waiting` (marked for later) | `objective`; optional `criteria`, `plan`, reference lines (`--ref`); `part_of` filled in as the scope in hand when begun for now (else the unit when none in hand), and said outright as this one or nothing when begun for later; no `why` | `objective`, `status`, `part_of`; optional `criteria`, `plan` lines unticked, reference lines; `title` born from the name; `_born` = `_changed`, `_version` 1 | `scope begin signup-form form-fields --objective="Check every signup field before submit" --criteria="Each field rejects its bad cases" --plan="Validate email\nValidate phone"` lands `status: "in_hand"`, `part_of: "unit#signup-form"`, `_version: 1` | D23 SCOPE begin; ML35 part N (begin takes no why); A33 rules entry (creating is a move too, as a scope begun in focus or later); UVS (2), (6), (7); TCS; REPLAY DRAFT_QUESTIONS 2 (part_of fallback to the unit); question 3 |
| `turn to` | `waiting` | `in_hand` | the scope named, or filled from the scope in hand when one is in hand (two side by side refuses and asks) | `status` = `in_hand`; `_changed`, `_version` +1 | `scope turn-to signup-form old-invoices` lands `status: "in_hand"`, `_version: 2` | D23 SCOPE turn to; ML35 part D (turn to stays the one explicit act); REPLAY DRAFT_QUESTIONS 2 |
| `park` | `in_hand` | `waiting` | the scope named or filled from the one in hand | `status` = `waiting`; `_changed`, `_version` +1 | `scope park signup-form form-fields` lands `status: "waiting"`, `_version: 2` | D23 SCOPE park; D23 THE NAMES (park); 3R (rare, a miss costs only tokens) |
| `plan add` (not a status move; may turn a waiting scope) | `waiting` or `in_hand` (status unchanged when in hand) | `in_hand` when it was `waiting` | the scope and `--line` (one or more lines) | appends unticked plan lines; when it was `waiting`, `status` = `in_hand`; `_changed`, `_version` +1 | `plan add signup-form form-fields --line="Validate phone"` lands a new line 2 unticked | D23 SCOPE plan add; ML35 part D (a plan edit turns a waiting scope); TCS LATER AT A35 |
| `plan tick` (not a status move; may turn a waiting scope) | `waiting` or `in_hand` | `in_hand` when it was `waiting` | the scope and `--line=N` (one or more, existing numbers); a line already ticked answers rc 0 saying it is ticked already, nothing refused | sets `plan[].ticked` true; when it was `waiting`, `status` = `in_hand`; `_changed`, `_version` +1 | `plan tick signup-form form-fields --line=1` lands line 1 ticked | D23 SCOPE plan tick; ML35 part D (a plan edit turns a waiting scope); TCS LATER AT A35; MASTER smaller (ticked twice rc 0) |
| `conclude` | `in_hand`, or `waiting` (ctx turns it in hand by itself and concludes, saying so; a waiting scope's conclusion is on the list of turning acts) | `concluded` | `outcome` required; `criteria` shown met where criteria are set (shown in the answer, not stored; question 11); refused over an open wait about it or an open part; may name old entries its outcome digests | `status` = `concluded`, `outcome`; notes about it leave the front (and old entries it digests); `_changed`, `_version` +1; answer lists notes leaving, findings settled in it, plan lines not ticked, gates left open | `scope conclude signup-form form-fields --outcome="Field checks ship behind the flag" --met="each bad case rejected by test" --digests="unit#signup-form/entry/2026-12-19-event-1798000000"` lands `status: "concluded"`, `outcome`, `_version: 3` | D23 SCOPE conclude; D23 WHAT IS STORED; UVS (3); ML35 part D and D23 SCOPE turn to (its conclusion turns a waiting scope); D23 READS; NC29 (single write and wording; question 25) |
| `drop` | `waiting` or `in_hand` | `dropped` | `why` required; refused over an open wait about it or an open part (default N) | `status` = `dropped`, `dropped_why`; notes that leave with it; `_changed`, `_version` +1 | `scope drop signup-form form-fields --why="superseded by signup-form-v2"` lands `status: "dropped"`, `dropped_why`, `_version: 2` | D23 SCOPE drop (needs the reason; address still answers); ML35 part N (drop refused over an open wait or part as conclude is); REPLAY DRAFT_QUESTIONS 12 |
| `reopen` | `concluded` or `dropped` | `in_hand` (NC30; the replay played in hand) | says `changed` or `wrong` with its why (the why goes on the trace); a note that left only because of that conclusion or drop returns in front (derived) | `status` = `in_hand`; old `outcome` or `dropped_why` stays stored and unshown while open (NC9); `_changed`, `_change` `changed`/`wrong`, `_version` +1 | `scope reopen signup-form form-fields --changed="the flag must wait for legal review"` lands `status: "in_hand"`, `_version: 4` | D23 SCOPE reopen; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW (says changed or wrong, with why); REPLAY DRAFT_QUESTIONS 9 (played as a scope's reopen); NC30 (lands in hand); NC9 |

### 3.2 Acts that turn a waiting scope in hand by themselves

ML35 part D and D23 SCOPE turn to: ctx turns a waiting scope in hand by itself, saying so in its answer, when one of these acts lands; a note or a wait about it does not turn it. The list is the ruling's closed list; no other act turns a scope (NC31 for `gate close` and `correct`).

| act | when it names a waiting scope | what it fills | ruling |
| --- | --- | --- | --- |
| `plan add`, `plan tick` | the plan edit names the scope | `status` = `in_hand`, plus its plan change | D23 SCOPE turn to; ML35 part D; TCS |
| `scope begin` of a part in it | the new scope's `part_of` is that scope (a part begun in it) | the parent's `status` = `in_hand` | D23 SCOPE begin; D23 SCOPE turn to; ML35 part D |
| `finding settle` in it | `settled_in` is the scope (filled in when one in hand, or named) | `status` = `in_hand`, plus the finding | D23 SCOPE turn to; D23 FINDING; ML35 part D |
| `lane delegate` from it | the lane's `part_of` is the scope handed from | the parent scope's `status` = `in_hand`, plus the lane and its wait | D23 LANE delegate; ML35 part D |
| the scope's own `conclude` | concluding a waiting scope | turns it in hand then concludes; final `status` = `concluded` | D23 SCOPE turn to (its conclusion); ML35 part D |
| not turning: `note add`, `wait on`, `correct`, `looked`, `remove`, `drop`, `park`, `gate close` | a plain note or a wait about it, a correction, a gate close | nothing; status unchanged | ML35 part D (a note or a wait does not); REPLAY DRAFT_QUESTIONS 1 (played corrections, looked, remove, drop, park, notes do not); NC31 (`gate close` does not turn) |

### 3.3 Unit moves

A unit's status is one pair of words, `active` and `closed`, stored and shown alike (provisional, put to the human with the names; NC36; question 34).

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `begin` | none | `active` | `objective`; when begun from a scope of another unit, `part_of` is that scope and the same write gives that scope a wait on the new unit about that scope; no first note by default, one may ride in the same command; no `why` | `objective`, `status` = `active`, `title` born from the name, `_born`, `_version` 1; optional `part_of`; an optional note in the same write | `unit begin signup-form --objective="Ship the signup form's field checks"` lands `status: "active"`, `_version: 1` | D23 UNIT begin; UVS (6); JBN; SCN (a new unit gets no first note by default); ML35 part N; NC1; 2.1 |
| `end` | `active` | `closed` | `outcome` required; refused over an open scope or an open wait, a wait about none included; hands back in the same write when the unit is part of a scope elsewhere, the outcome arriving on that scope's wait and closing it; notes still in front leave (derived natural leave, not a stored write; NC14; question 6) | `status` = `closed`, `outcome`; the other unit's wait closes; `_changed`, `_version` +1 | `unit end signup-form --outcome="Shipped the field checks in release 0.96.0"` lands `status: "closed"`, `outcome`, `_version: 4` | D23 UNIT end; UVS (6); ML35 part N (board answers as the load, close as a unit's end refusing without outcome); NC14; question 6; section 4.1 |
| `reopen` | `closed` | `active` | says `changed` or `wrong` with its why (why on the trace; REPLAY DRAFT_QUESTIONS 9 played the same as a scope's) | `status` = `active`; old `outcome` stays stored and unshown while open (NC9); `_changed`, `_change`, `_version` +1 | `unit reopen signup-form --wrong="the flag waited for review"` lands `status: "active"`, `_version: 5` | D23 UNIT reopen; REPLAY DRAFT_QUESTIONS 9; NC30 (lands active); NC9 |

### 3.4 Finding moves

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `settle` | none | `stands` | `statement` and (`reason` or the notes that carry it; refused with neither); optional `ruled_out`, `said_by`, reference lines, `digests`, `title`, `in`; `settled_in` filled in as the scope in hand when exactly one, named otherwise, empty at the unit when none | `statement`, `said_by`, `reason`, `ruled_out`, `settled_in`, `digests`, `status` = `stands`, its reference lines, `looked`; named notes and old entries leave the front; answer shows the other live notes about the same scope as there are also these | `finding settle PHONE_FORMAT --statement="Phone numbers are stored in E.164 form" --reason="The carrier API rejects local formats" --digests="n1"` lands `status: "stands"`, `_version: 1` | D23 FINDING settle; DIG; D23 FINDING (master's choice, not ruled: settled_in); REPLAY DRAFT_QUESTIONS 2; ML35 part N; question 8 |
| `replace` | `stands` on one or several findings | replaced findings `replaced`; a new successor `stands` | `replaces` (one or several standing findings), `statement`, and `reason` or the notes that carry it (`digests`), refused with neither; optional `ruled_out`, `said_by`, reference lines, `title`, `in` | on each replaced: `status` = `replaced`, `successor` = the new finding's address; the new finding as `settle` fills it | `finding replace PHONE_FORMAT_V2 --replaces=PHONE_FORMAT --statement="Phone numbers are stored as E.164 with a leading plus" --reason="The carrier API rejects local formats"` lands old `status: "replaced"`, `successor`, `_version: 2` | D23 FINDING replace; UVS (5); DIG; question 8 |
| `withdraw` | `stands` | `withdrawn` | `why` required | `status` = `withdrawn`, `withdrawn_why`; what it digested comes back in front (notes and old entries restored by the same act); `_changed`, `_change`, `_version` +1 | `finding withdraw PHONE_FORMAT --why="the rule was never settled"` lands `status: "withdrawn"`, `withdrawn_why`, `_version: 3` | D23 FINDING withdraw; DIG; NC19 |

### 3.5 Wait moves

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `wait on` | none | `open` | `on` and `for`; `about` required (one scope, several, or `none` said outright; refused without it); `read_at` is set on arrival, not at wait on; optional `child` set by the same write when a unit begin from a scope or a delegate creates it | `on`, `for`, `about`, `state` = `open`; `child` when created by a handback or a lane; blocks the conclusion of every scope it is about and, about none, only the unit's end | `wait on signup-form --on=human --for="the signup copy review" --about=form-fields` lands generated wait `w1`, `state: "open"`, `_version: 1` | D23 WAIT on; UVS WHAT A WAIT IS ABOUT; 2026-12-13 ruling; D23 UNIT begin; D23 LANE delegate; NC18; question 8 |
| `arrived` | `open` | `arrived` | what came (`what`), or a finding settled in the same command which carries the words (one of the two required); optional `read_at`; closes the wait for every scope it is about; a wait about a scope does not turn that scope in hand | `state` = `arrived`, `what`, `read_at`, `finding` when it rides; the same write settles the finding; `_changed`, `_version` +1 | `wait arrived signup-form w1 --what="The copy is approved as written" --read-at=unit#signup-form/finding/COPY_APPROVED` lands `state: "arrived"`, `_version: 2` | D23 WAIT arrived; ML35 part N (an arrival says what came or rides a finding); ML35 part D (a wait does not turn a scope); REPLAY DRAFT_QUESTIONS 4; question 8 |
| `let go` | `open` | `let_go` | `why` required; closes it for every scope it is about | `state` = `let_go`, `why`; `_changed`, `_version` +1 | `wait let-go signup-form w1 --why="no copy review falls to us"` lands `state: "let_go"`, `why` | D23 WAIT let go; UVS WHAT A WAIT IS ABOUT |

### 3.6 Note and old entry front moves

| act | on | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `note add` | note | none | `standing: in_front` | `text`; optional `said_by`, `about` (empty list when none named), `puts_right` (when named, the new note takes that note's about unless its own about is named; ML35 part N), reference lines | `text`, `said_by`, `about`, `puts_right`, `standing` = `in_front`, its reference lines, `_version` 1; when `puts_right` names a note, that note becomes `put_right` with `left` | `note add signup-form --what="Deniz said the phone rule must allow +90 numbers" --about=form-fields --said-by=Deniz` lands generated `n1`, `standing: "in_front"`, `_version: 1` | D23 NOTE add; UVS (4); ML35 part N; MASTER smaller (note standing in_front, XPASS); question 22 |
| `note let-go` | note | `standing: in_front` (a note about no scope) | `standing: let_go` | `why` required; refused for a note about an open scope (say it is about none first) | `standing`, `left`; `_changed`, `_version` +1 | `note let-go signup-form n2 --why="asked and answered"` lands `standing: "let_go"`, `left: "let go: asked and answered"` | D23 NOTE let go; ML35 part N (let go of a note about an open scope is refused); REPLAY DRAFT_QUESTIONS 8 |
| put right | note | `standing: in_front` | `standing: put_right` | a new note names it in `puts_right`; the new note takes its about unless its own about is named (ML35 part N) | `standing`, `left` = `put right by n2`; `_changed`, `_version` +1 | `note add signup-form --what="Deniz's phone rule covers +90 numbers" --puts-right=unit#signup-form/note/n1` lands generated `n2` `standing: "in_front"`; n1 `standing: "put_right"`, `left: "put right by n2"` | D23 NOTE add; CORR (19); REPLAY DRAFT_QUESTIONS 7; ML35 part N; question 22 |
| digest | note or entry | in front | `standing: digested` | a `finding settle` names it in `digests`, or a scope's `conclude` names old entries its outcome digests | `standing`, `left` (`digested by finding PHONE_FORMAT`, or `digested by the outcome of form-fields`); `_changed`, `_version` +1 | `finding settle PHONE_FORMAT --digests=n1` lands n1 `standing: "digested"`, `left: "digested by finding PHONE_FORMAT"` | D23 FINDING settle; D23 SCOPE conclude; DIG |
| `old entry let go` (by `note let-go`) | entry | in front | `standing: left` | `why` required | `standing`, `left` = `let go: settled by A35`; `_changed`, `_version` +1 | `note let-go signup-form unit#signup-form/entry/2026-12-19-event-1798000000 --why="settled by A35"` lands `standing: "left"`, `left: "let go: settled by A35"` | D23 NOTE let go (a note about no scope, or an old entry, leaves the front); ML35 part N; MASTER smaller (container entry) |
| natural leave | note | in front | out of front, derived | the last scope it is about concludes or is dropped, or the unit ends (derived natural leave, not a stored write; NC14; question 6); a note about several leaves when the last of them leaves | no stored field changes; the load computes it | note about form-fields stops showing once form-fields concludes | D23 NOTE; UVS (4); DIG; NC14; question 6 |

### 3.7 Gate fact and rhythm acts

| act | on | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `gate close` | gate kind `closed` | none | born final | `gate`, and its piece filled or named as `--piece=<scope>` or `--piece=unit`; authorization: the human's yes at the moment, or a standing word in advance that names the gate, or the step's holder agent or check; optional `why` evidence | `kind` = `closed`, `piece`, `gate`, `why`, `holder`, `check`, `basis`, `word`; `hands` `[]`, `skip` false, `shapes` false, `takes` `[]`, `said` `""`, `standing` null | `gate close signup-form REVIEW --piece=form-fields --evidence="Reviewed in the field-checks walk" --yes=now` lands `kind: "closed"`, `_version: 1` | D23 RHYTHM gate close; RHY (4), (5), (6); ML35 part N (a gate close may carry short evidence); MASTER FIVE (`--piece` on gate close, XPASS); NC22, NC23, NC35; question 33 |
| `gate skip` | gate kind `skipped` | none | born final | `gate`, piece filled or named as `--piece=<scope>` or `--piece=unit`, `why` required; the human's yes at the moment or a word in advance handing skipping | `kind` = `skipped`, `piece`, `gate`, `why`, `holder`, `check`, `basis`, `word`; `hands` `[]`, `skip` false, `shapes` false, `takes` `[]`, `said` `""`, `standing` null | `gate skip signup-form CHECKS --piece=form-fields --why="the benchmark runs first" --yes=now` lands `kind: "skipped"`, `_version: 1` | D23 RHYTHM gate skip; RHY (5), (6); ML35 part C, part N; MASTER FIVE (`--piece` on gate skip, XPASS); NC35; question 33 |
| `word give` | gate kind `word` | none | `standing: open` | `said` required; `hands` gates handed over; `piece` named as `--piece=<scope>` or `--piece=unit`, the unit when omitted; `skip` when the word also hands skipping; `shapes` when the word allows shaping a unit's own rhythm; `takes` the rhythms the word allows taking | `kind` = `word`, `piece`, `gate` null, `why` null, `holder` = `human`, `check` null, `basis` = `word`, `word` null, `hands`, `skip`, `shapes`, `takes`, `said`, `standing` = `open`, `_version` 1 | `word give signup-form --piece=unit --hands=REVIEW --said="You have my yes for REVIEW once checks pass"` lands generated `g1`, `kind: "word"`, `standing: "open"` | D23 RHYTHM (the human's word in advance is recorded); RHY (5); MASTER FIVE (`--piece` on word give) and MASTER smaller (word give hands shaping and taking, with `--shapes` and `--takes`; fact id g1); XPASS; NC21, NC24, NC35, NC37; question 33 |
| `word take-back` | gate kind `word` | `standing: open` | `standing: taken_back` | names the word; optional `why` (on the trace if said) | `standing` = `taken_back`, `_changed`, `_version` +1 | `word take-back signup-form g1 --why="the review must wait"` lands `standing: "taken_back"`, `_version: 2` | D23 RHYTHM (and can be taken back); NC24; NC35 |
| `rhythm define` | rhythm | none | record exists | the rhythm's name, `use_when`, `activation`, `steps`, on the human's yes at the moment or in advance | `title`, `use_when`, `activation`, `steps`, `_version` 1 | `rhythm define signup-form release-train --use-when="when a change ships to adopters" --starts=propose --step="REVIEW: the change read whole | human" --yes=now` lands `_version: 1` | D23 RHYTHM; RHY (1) to (5); ML35 part C; NC28; question 19 |
| `rhythm take` | unit or scope | empty when none | the named rhythm | the piece (unit or scope) named as `--piece=<scope>` or `--piece=unit`, the rhythm's name, and the human's yes at the moment or in advance | `rhythm` = the rhythm's name; `_changed`, `_version` +1; the trace holds the piece as it stood; a repeated take replaces the stored name in the same way (NC34; question 4) | `rhythm take signup-form release-train --piece=form-fields --yes=now` lands `rhythm: "release-train"`, `_version: 2` | D23 RHYTHM take; RHY (5) (taking a rhythm needs the human's yes), (7) (a rhythm is chosen when a piece begins or taken later); MASTER FIVE (`--piece` on rhythm take, XPASS); NC10, NC34; section 3.7 |
| `rhythm change` / `correct` | rhythm | stands | stands | fields of the rhythm; `rhythm change` adds a step with the standard step value and `--before=<GATE>` beside it to place the step (MASTER smaller; XPASS); on the human's yes for a shape change; `correct` on any truth-stating part | changed field; `_changed`, `_version` +1; trace holds the rhythm as stood | `rhythm change signup-form release-train --add-step="ACCESS: the stores are named | agent" --before=NOTES --yes=now` adds the ACCESS step before NOTES and lands `_version: 2` | D23 RHYTHM; CORR (15); RHY (9) (a rhythm changed mid run is read as it now is, no copy and no pin); MASTER smaller (rhythm change adds a step with --before); NC28; question 19 |
| `rhythm remove` | rhythm | stands | removed | `why` required; on the human's yes | removal record fixed name under the rhythm, trace with reason; address answers removed and why; name never reused | `rhythm remove signup-form release-train --why="superseded by the workspace copy" --yes=now` lands removal record answering removed | D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW remove; D23 RHYTHM; RHY (5); ML35 part C (promoting is a person's copy, no promote write) |

### 3.8 Lane moves

A lane carries a scope's moves (section 3.1) with these differences:

| move | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- |
| `delegate` | none | `in_hand` | lane name and brief (goal) and the parameters ctx lane create takes today (branch, write scope, scope steps, report sections, boundary among them); the scope handed from, filled from the scope in hand when one, named otherwise, or the unit when none is in hand (REPLAY DRAFT_QUESTIONS 2; question 17) | `objective` = brief, `status` = `in_hand`, `part_of` = the scope handed from or the unit when none is in hand, `title`, `recipe` fixed blocks, `report` = `{}`; creates a wait on the lane about that scope in the same write | `lane delegate signup-form invoice-check --goal="Check invoice numbering against the ledger" --branch=".worktrees/signup-form on branch unit/signup-form at 8dc45b2c" --writes="file#web/src/invoice.ts" --scope="file#web/src/invoice.ts" --report='VERDICT :: what it carries' --report='FINDINGS :: what it carries' --part-of=unit#signup-form/scope/form-fields` lands `status: "in_hand"`, `_version: 1` | D23 LANE delegate; ML35 part L; D23 UNIT begin; REPLAY DRAFT_QUESTIONS 2; question 17 |
| `conclude` | `in_hand` (or `waiting` as a scope) | `concluded` | `outcome` required; report non-empty and every section its recipe names present and non-empty, checked and refused otherwise; the report carries no text on `conclude`, its text having landed by the report's own act on standard input before the conclusion (MASTER FOUR; XPASS) | `status` = `concluded`, `outcome`; the parent's wait on it closes in the same write, its conclusion arriving there and shown as new at the owner's next load; `_changed`, `_version` +1 | `scope conclude signup-form --lane=invoice-check --outcome="Invoice ids match"` lands `status: "concluded"`, the report already holding its sections, parent wait arrived | D23 LANE; UVS A LANE'S REPORT; ML35 part L (a lane's report is never empty and holds the sections its recipe names); MASTER FOUR (report act on stdin, conclude checks sections only); NC26 |

The other lane moves, `park`, `drop`, `reopen`, `turn-to`, `plan add`, and `plan tick`, are the scope moves of section 3.1 with the same fields it needs, fields it fills, and examples, applied inside the lane; only `delegate` and `conclude` differ (ML35 part L).

### 3.9 Remove of a record

D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW gives `remove` with its reason to what states what is true now, and ML35 part G and M20 PART 4 point 4 give a removed record one fixed name whose address answers removed and why and whose name is never reused. `remove` takes a note, a wait, a finding, and a gate fact; a scope is dropped, a unit ended, a unit's own rhythm removed by `rhythm remove`, a lane by its own act, and old entries and lane entries are never rewritten (MASTER smaller; MASTER ask on remove; XPASS; question 32). Which containers admit `remove`, what it needs and fills, and what a removed record and its dependents read is a named choice (NC33; question 32).

| act | on | from | to | fields it needs | fields it fills | example | ruling or named choice |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `remove` | a record of `note`, `wait`, `finding`, or `gate`; refused for unit (use `end`), scope (use `drop`), lane (its own act, `drop` or `conclude`), `entry` and `journal` (never rewritten; an old entry is let go or digested), and `rhythm` (use `rhythm remove` on the human's yes, 3.7) | stands | removed | `why` required; the record's address | one fixed removal record under the record's name (`removed`, `why`, `at`) and one version-named removal trace holding the record as it stood with the reason in `why`; no record stands at the address; the address answers removed and why; loads, listings, and searches no longer return the record; dependents' references to the address keep resolving to that answer and are not rewritten; a removed finding's digested notes and old entries stay as the digest set left them (unlike `withdraw`, which restores them); no children are removed with a record | `remove unit#signup-form/note/n7 --why="written twice; n6 says the same"` lands the fixed removal record; the address answers removed and why | D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW remove; M20 PART 4 point 4; ML35 part G; CORR (4); MASTER smaller (remove takes note, wait, finding, gate fact); NC33; question 32 |

## 4. Example records: the table 1 view over the stored form

The table 1 view over the record grammar stored bytes of TABLE3 section 2.2, not printed output: the stored bytes are the record grammar of TABLE3 2.1 to 2.2, and these JSON-like shapes render the same fields with numbers, booleans, and null native, a list field's items as an array, and the built-in `ref` lines as `"ref"`. In the stored bytes the declaration's field order comes first, then the built-in `ref` lines, then the mechanical fields in the order `_born`, `_changed`, `_change`, `_version` (TABLE3 2.1); the view lists the mechanical fields first for reading and the 4.12 declaration in the stored order. Times are universal, finer than a second; a migrated record carries null where a time is unknown, and an unsaid optional field shows null. Each container example's fields appear in its container's table in section 2; the trace, removal, and declaration examples follow the reserved-area tables in section 1.3 (MASTER smaller; XPASS; TABLE3 2.1).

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
  "rhythm": "release-train",
  "ref": ["file#web/src/signup.ts"],
  "looked": []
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
  "rhythm": null,
  "looked": [],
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
  "standing": "digested",
  "left": "digested by finding PHONE_FORMAT",
  "looked": [],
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
  "state": "arrived",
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
  "title": "Phone format",
  "statement": "Phone numbers are stored in E.164 form",
  "said_by": "human",
  "reason": "The carrier API rejects local formats",
  "ruled_out": "Storing the raw typed string",
  "settled_in": "unit#signup-form/scope/form-fields",
  "digests": ["unit#signup-form/note/n1"],
  "status": "stands",
  "successor": null,
  "withdrawn_why": null,
  "looked": [],
  "ref": ["file#web/src/phone.ts"]
}
```

### 4.6 gate

The `closed` kind, complete:

```json
{
  "_born": "2026-12-25T09:26:00.000010Z",
  "_changed": "2026-12-25T09:26:00.000010Z",
  "_change": "not_said",
  "_version": 1,
  "kind": "closed",
  "piece": "unit#signup-form/scope/form-fields",
  "gate": "REVIEW",
  "why": "Reviewed in the field-checks walk",
  "holder": "human",
  "check": null,
  "basis": "moment",
  "word": null,
  "hands": [],
  "skip": false,
  "shapes": false,
  "takes": [],
  "said": "",
  "standing": null
}
```

The `skipped` kind, complete:

```json
{
  "_born": "2026-12-25T09:28:00.000011Z",
  "_changed": "2026-12-25T09:28:00.000011Z",
  "_change": "not_said",
  "_version": 1,
  "kind": "skipped",
  "piece": "unit#signup-form/scope/form-fields",
  "gate": "CHECKS",
  "why": "the benchmark runs first",
  "holder": "human",
  "check": null,
  "basis": "moment",
  "word": null,
  "hands": [],
  "skip": false,
  "shapes": false,
  "takes": [],
  "said": "",
  "standing": null
}
```

The `word` kind, complete:

```json
{
  "_born": "2026-12-25T09:30:00.000012Z",
  "_changed": "2026-12-25T09:30:00.000012Z",
  "_change": "not_said",
  "_version": 1,
  "kind": "word",
  "piece": "unit#signup-form",
  "gate": null,
  "why": null,
  "holder": "human",
  "check": null,
  "basis": "word",
  "word": null,
  "hands": ["REVIEW"],
  "skip": false,
  "shapes": false,
  "takes": [],
  "said": "You have my yes for REVIEW once checks pass",
  "standing": "open"
}
```

### 4.7 entry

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
  "standing": "in_front",
  "left": null,
  "looked": []
}
```

### 4.8 lane

```json
{
  "_born": "2026-12-25T09:40:00.000020Z",
  "_changed": "2026-12-25T09:52:00.000030Z",
  "_change": "not_said",
  "_version": 2,
  "title": "Invoice check",
  "objective": "Check invoice numbering against the ledger",
  "criteria": null,
  "plan": [{"text": "Compare invoice ids", "ticked": true}],
  "status": "in_hand",
  "part_of": "unit#signup-form/scope/form-fields",
  "outcome": null,
  "dropped_why": null,
  "description": null,
  "details": null,
  "rhythm": null,
  "looked": [],
  "ref": [],
  "recipe": {
    "goal": "Check invoice numbering against the ledger",
    "branch": ".worktrees/signup-form on branch unit/signup-form at 8dc45b2c, clean",
    "scope": ["file#web/src/invoice.ts"],
    "report_sections": ["VERDICT", "FINDINGS"],
    "boundary": "never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/invoice-check/; every command through ctx run; never leave a background process",
    "rhythm": "work 6 EXECUTE"
  },
  "report": {"VERDICT": "in progress: invoice ids line up so far"}
}
```

### 4.9 journal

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
  "ref": []
}
```

### 4.10 rhythm

```json
{
  "_born": "2026-12-25T09:50:00.000022Z",
  "_changed": "2026-12-25T09:50:00.000022Z",
  "_change": "not_said",
  "_version": 1,
  "title": "Release train",
  "use_when": "when a change ships to adopters",
  "activation": "propose",
  "steps": [
    {"gate": "REVIEW", "outcome": "the change read whole by the human", "holder": "human"},
    {"gate": "CHECKS", "outcome": "the checks green", "holder": "check:ctx docs gate"}
  ]
}
```

### 4.11 trace and removal records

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
  "fingerprint": "c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b",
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
    "rhythm": null,
    "looked": [],
    "ref": ["file#web/src/signup.ts"]
  }
}
```

```json
{
  "removed": true,
  "why": "superseded by the signup-form scope",
  "at": "2026-12-25T09:55:00.000200Z"
}
```

### 4.12 declaration record for `scope`

The declaration follows the TABLE3 4.2 to 4.4 grammar: the declared fields in the order `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove`, then the mechanical fields after them (TABLE3 2.1; MASTER smaller; XPASS). The same container's declaration with `lane` as parent is the second declaration of `scope`, the nested scope inside a lane (MASTER TWO). The built-in `ref` lines, if any, stand after the declared fields and before the mechanical fields; this declaration carries none.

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
    "plan: optional lines",
    "status: required line one-of waiting|in_hand|concluded|dropped",
    "part_of: required line",
    "outcome: optional line",
    "dropped_why: optional line",
    "title: optional line",
    "description: optional line",
    "details: optional line",
    "rhythm: optional line",
    "looked: optional lines"
  ],
  "moves": [
    "begin from none to in_hand|waiting needs objective",
    "turn to from waiting to in_hand",
    "park from in_hand to waiting",
    "conclude from in_hand|waiting to concluded needs outcome",
    "drop from waiting|in_hand to dropped needs why",
    "reopen from concluded|dropped to in_hand needs how, why"
  ],
  "remove": "never",
  "_born": "2026-12-25T08:00:00.000000Z",
  "_changed": "2026-12-25T08:00:00.000000Z",
  "_change": "not_said",
  "_version": 1
}
```

## 5. Open questions for the master

Each question asks what no ruling settles; where a part is ruled, the ruled part is stated in the row and only the open mechanics are asked. The dispatcher's provisional answer is written in the row and the table holds to it. Most are field spellings and shapes left knowingly undesigned (M20 THE STATEMENT OF THE ONE WAVE'S DESIGN part EIGHT; D23 STILL OPEN names the spelling of each command and flag), or a silence in D23 the replay played.

1. Q: Are the field names of this table the stored spelling, and how do the JSON-like examples relate to the stored bytes? Provisional: the field names are the stored spelling, lowercase, mechanical fields opening with an underscore (ML35 part H; CODE question 7); the stored form is the record grammar of TABLE3 2.1 to 2.2 and the JSON-like shapes of section 4 are table 1's view over those stored bytes (MASTER smaller; XPASS). Why: M20 part EIGHT leaves the fields of each container undecided; D23 STILL OPEN leaves the spelling of each command and flag; the master settled the stored form as TABLE3's record grammar and the JSON-like shapes a view; the field names themselves remain a named choice here.
2. Q: Which status does `reopen` land in, and does it clear outcome or drop reason? Provisional: lands `in_hand` on a scope and `active` on a unit; the old outcome or dropped_why stays stored and unshown while open, the trace holding it (NC9, NC30). Why: D23 SCOPE reopen says a conclusion or a drop taken back and says changed or wrong with why; it names no target status; REPLAY DRAFT_QUESTIONS 9 played it as the same as a scope's reopen in hand.
3. Q: Do `description` and `details` belong on a scope although D23 WHAT IS STORED lists only objective, criteria, plan, status, part_of, outcome, and display title; and what does `begin` take? Provisional: yes, description and details as text fields, carried by migration and set by `correct`; a scope's references are the built-in `ref` lines of 1.2, not a declared field (MASTER smaller; XPASS), set at birth by `begin`'s optional grounding references (`--ref`), set by `correct` on part `refs`, and carried by migration from the old task's refs; `begin` takes `objective`, optional `criteria`, `plan`, and grounding references `--ref`; `part_of` is filled in as the scope in hand when begun for now, or the unit when none is in hand (REPLAY DRAFT_QUESTIONS 2), said outright as this one or nothing when begun for later; title is born from the name (NC12). Why: M20 PART 7 rules the old task's objective, references, description, criteria, and details carried into the scope's fields, CHECK note 1 speaks of a scope corrected writing a reference and names scope begin among the reference-writing acts (commands 1.1 scope begin takes `--ref=<address>`, commands Q11), D23 SCOPE begin names objective, criteria, and plan only, and D23 THE NAMES makes the display title a field of its own; the two texts differ; M20 PART 7 is a ruling of A33 and D23 the later draft, so the ruling stands (D23 header), and the cross pass settled references as built-in `ref` lines.
4. Q: Where is the rhythm a piece of work takes stored, does a taken rhythm have its own record, and what does a repeated take do? Provisional: a `rhythm` field on the unit and on each scope, holding the rhythm's name, set by `rhythm take`; no run record; a piece takes a rhythm when it begins or later; a repeated take replaces the stored name in place with a new version and a trace of the piece as it stood (NC10; NC34; section 3.7). Why: D23 RHYTHM take and RHY (3) say a run stores which rhythm a piece of work takes, but the containers D23 WHAT IS STORED names hold no run record; ML35 part C says records are a unit's own rhythm and a run's gate facts; no ruling says what a repeated take does.
5. Q: Does one `gate` container carry the human's word in advance beside closed and skipped gates? Provisional: yes, one container named `gate` whose `kind` field is declared one-of `closed`, `skipped`, `word` with trailing `never`, no `kinds` list (NC21; MASTER third rule). Why: D23 WHAT IS STORED names only the gate fact container; ML35 part C lists a run's gate facts as a gate closed or skipped and the human's word in advance, and no separate word container is named; the master settled the container word `gate` (MASTER smaller).
6. Q: Are a note's explicit leaves stored and its natural leaves derived? Provisional: explicit leaves (`put_right`, `digested`, `let_go`) stored in `standing` and `left`; natural leave with the last scope it is about or the unit's end derived at load from scope status, not stored (NC14). Why: HOW_PIECES point 3 says what is in front is computed from the records at every load and no kept list of live entries; D23 NOTE speaks of leaving with a scope that concludes; no ruling names the field.
7. Q: May an old entry's liveness change when old entries are never rewritten? Provisional: its text and all carried fields never change, including its built-in `ref` lines; only `standing`, `left`, and `looked` bookkeeping change by let go, digestion, or looked, each traced; `standing` reads `in_front`, `digested`, or `left` (NC14; section 2.7). Why: JBN (4) and M20 PART 7 say old entries are never rewritten, while D23 NOTE let go and D23 FINDING settle take an old entry out of the front; no ruling names the field.
8. Q: Must the reference check live in the core's own decision for every act that writes a reference? Provisional: yes, every act that writes a reference, at birth or by correction, refuses a reference to nothing in the core's own decision, the command line's pre-check no longer the only guard (CHECK note 1, its lean; XPASS: references stored as built-in ref lines, checked in the core's own decision; NC2). Why: CHECK note 1 says this is the master's lean and no ruling of the human's; M20 THE MERGED LIST RULED takes parts A to O, the check notes are provisional answers, and the cross pass settled the stored form of references. Reference-valued fields and lines: the built-in `ref` lines, `part_of`, `about`, `settled_in`, `digests`, `finding`, `read_at`, `successor`, `child`, `piece`, `word`, and the recipe's scope references. Acts: unit begin (`part_of`, and a note riding in the same command's `about` and references), unit correct (`part_of`, references), scope begin (`part_of`, references), scope correct (`part_of`, references), scope conclude naming old entries its outcome digests, note add and correct (`about`, references), wait on and correct (`about`, `child` when a handback or delegate creates it, `finding`, `read_at`), wait arrived (`finding`, `read_at`), finding settle and replace (`settled_in`, `digests`, references, and `replaces` writing `successor` on each replaced finding), finding correct (`settled_in`, `digests`, references), lane delegate (the lane's `part_of`, the wait's `child` and `about`, and the recipe's scope references), gate close and gate skip (`piece`), word give (`piece`, `word` when it stands on a word). Old entry references are never written and an old entry is not a record of a correcting act; rhythm steps' command references are not record references.
9. Q: Does `_change` hold how the last change came on every write? Provisional: yes, set to `not_said` on any write that is no correction, to `changed` or `wrong` on a correction; `_changed` moves on every write (section 1.1). Why: M20 PART 3 names the values changed, wrong, not said and says the agent's one part is saying changed or wrong with its why at a correction; it does not say whether a later non-correction write resets the how.
10. Q: What is the stored value of an unknown birth time and of an unknown change time on a migrated record? Provisional: null for `_born` and `_changed`, `_change` `not_said`, `_version` 1 (ML35 part H; M20 PART 3). Why: M20 PART 3 says a migrated record carries only what is known, never an invented time; it does not name null against omission.
11. Q: Is the showing of criteria met stored on a scope? Provisional: no field, and it is not stored on the trace either; the met statement is given on `conclude` when criteria are set and shown in the answer, the field `criteria` unchanged. Why: D23 SCOPE conclude says it needs the criteria shown met where given and lists no field on WHAT IS STORED; M20 PART 5 and A33 rules entry put only a correction's facts on the trace, and the trace fields of section 1.3 carry no criteria-met field.
12. Q: May a ticked plan line be unticked, and is there an act to remove a plan line? Provisional: `plan tick` on a line already ticked answers rc 0 saying it is ticked already, nothing refused; `correct` takes a line's tick as it takes its text, so a mistaken tick is removed by the correcting act; no separate untick act and no line removal; a line text is corrected in place with a trace; `conclude` lists the plan lines not ticked (NC11; MASTER smaller; XPASS). Why: D23 SCOPE plan add and plan tick name only add and tick; D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW names a plan line correctable; D23 SCOPE conclude and ML35 part N say the answer lists the plan lines not ticked; the master settled the already-ticked answer, and the correcting act taking a line tick as it takes its text against the human's condition that a miss can be fixed.
13. Q: Is the lane's recipe mutable and how is its report stored? Provisional: `recipe` is fixed at birth and rewritten whole by `delegate --replace` on an unstarted lane from the flags, every check rerun, its journal and report kept; a started lane's changed brief is a new lane; `report` is a map of labelled section name to text, written by the report's own act on standard input in today's section grammar (one section or the whole) at any time before the conclusion, stored as the labelled parts, corrected in place with a trace, its sections addressable as an address's last segment; `conclude` carries no report text and checks every section its recipe names present and not empty (NC25, NC26; MASTER FOUR; XPASS). Why: ML35 part L says the report's sections are labelled parts, the master settled the report act on stdin and that conclude checks the sections only, commands 1.3 lane delegate and ruling L give `delegate --replace` on an unstarted lane, and the master's answer replaced the earlier flag and fill readings; no ruling names the report's stored map shape.
14. Q: Where do a child's records sit inside a lane, and what containers are declared for them? Provisional: the container `journal` holds the lane's migrated old lane entries inside the lane, never rewritten; the containers `scope`, `note`, `wait`, and `finding` are declared a second time with `lane` as their parent, addresses `<unit>/lane/<lane>/<container>/<id>`, names unique per parent; no record carries a `lane` field; new work inside a lane writes those nested containers; a child's finding is a proposal inside the lane that the parent settles in the unit (MASTER TWO; XPASS; NC4; NC27). Why: M20 PART 6 says each of a lane's journal entries is a record inside it; A33 names entry; HOW_PIECES point 11 nests what belongs to one parent for life; the entry 2026-12-19-ruling-reads-and-cost-and-the-docs-write-path has a lane reading only its own records; the entry 2026-12-19-ruling-the-shape-of-record-names makes each lane journal entry a record inside it; ML35 part M keeps the load from walking a unit's lane pieces; UVS (7) makes a child's trace its own working memory.
15. Q: Does a `gate close` or a `correct` turn a waiting scope in hand? Provisional: no; the turning acts are the ruling's list in section 3.2 (NC31). Why: ML35 part D lists the acts that do (a plan edit, a part begun in it, a finding settled in it, a delegate from it, its conclusion); REPLAY DRAFT_QUESTIONS 1 played corrections, looked, remove, drop, park, and notes as not turning, and left a gate close unspoken.
16. Q: Are a wait's `on`, `for`, `what`, `read_at`, `finding`, and `why` correctable in place? Provisional: yes, by `correct` with a trace; only `about` is named a connection in D23 WAIT (NC15, NC17). Why: D23 says what a wait is about is a connection and is corrected in place, and D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW names what states what is true now; it does not list the other wait fields.
17. Q: Is a lane's `part_of` required to be a scope and what if no scope is in hand? Provisional: `part_of` is filled from the scope in hand when one is in hand, from the scope named otherwise, or from the unit when none is in hand; it is not refused for want of a scope (section 3.8). Why: D23 LANE says part of the scope the parent is in; REPLAY DRAFT_QUESTIONS 2 played with none in hand, the unit, and lists delegate among the fills; no ruling names the fallback or a refusal.
18. Q: What are the key words and address forms of the containers? Provisional: `unit`, `scope`, `note`, `wait`, `finding`, `gate`, `entry`, `lane`, `journal`, `rhythm`, with `gate`, `entry`, and `journal` as today's words at the real today addresses: `<unit>/gate/<id>`, `<unit>/entry/<slug>`, and `<unit>/lane/<name>/journal/<slug>`, no alias needed; scope, note, wait, and finding also answer at `<unit>/lane/<lane>/<container>/<id>` when inside a lane; old task and other old addresses answer as aliases beside the new (NC8; MASTER smaller; MASTER TWO; XPASS). Why: D23 THE NAMES says old words and old addresses keep answering and new words only for new things; the master settled today's words as the stored ones and the real today addresses, the load labelling them old; M20 PART 6 and A33 names entry make a record's name its address without the module, a thing inside a unit `<unit>/<container>/<id>`.
19. Q: Does a unit's own rhythm record carry `use_when`, `activation`, and `steps` as fields, and how is it changed? Provisional: yes, as in section 2.10; `rhythm define` writes it on the human's yes, `correct` or `rhythm change` edits it in place with a trace, `rhythm change` adds a step with the standard step value and `--before=<GATE>` beside it to place the step (MASTER smaller; XPASS), `rhythm remove` leaves a removal trace with its reason and the name never reused (NC28). Why: RHY (1) to (11) settles a rhythm's behavior, D23 RHYTHM its acts; no ruling lists its stored fields; the master settled the step's addition on `rhythm change`.
20. Q: Is a removed record's fixed name and the declaration's third rule the shape in section 1.3? Provisional: yes, one fixed removal record under the record's name with `removed`, `why`, `at` (no `record` field; the fixed name carries the record's name, as section 1.3 and TABLE3 3.2 have it), and the declaration's third rule is the line `remove: "never"` saying a thing of this kind is never removed, absent allowing a traced removal; there is no `kinds` list, the kinds of a gate fact being the one-of values of its `kind` field line (NC5; NC33; M20 PART 4; A33 rules entry; MASTER third rule; TABLE3 4.2, 4.3). Why: ML35 part G says a removed record keeps one fixed name; the master settled the third rule as `remove: "never"` and named the kinds list a misreading; neither names the fixed record's fields or the refusal text. Which containers admit remove is question 32.
21. Q: Do declaration records carry the fields `module`, `parent`, `name`, `description`, `minting`, `fields`, `moves`, `remove` of section 1.3 in that order and the mechanical fields after them, changed in place with a trace? Provisional: yes, the TABLE3 4.2 to 4.4 declaration spelling: declarations are records like any, read by one command, checked before a change breaks data, and traced when changed by the shared logic; `fields` is one line per declared field with the trailing word `never` on a field that never changes (mechanical fields are universal by 1.1 and not repeated there); `moves` is a line grammar; `remove: "never"` is the third rule; no `kinds` list and no declared `refs` field; references are built-in `ref` lines; an installer's declaration write is untraced in this wave (NC6, NC7; MASTER third rule; MASTER smaller; XPASS; TABLE3 4.2). Why: A33 declarations entry says declarations are records like any and traced when changed; it names the container's information (name, parent, minting, fields, rules) and not the stored field names or their change rule; ML35 part H names the installer's limit and mechanical fields; the master settled the spelling as TABLE3's and the cross pass the field order module, parent, name and references as built-in lines.
22. Q: Is `puts_right` a field on the new note, and does the old note's standing change in the same write? Provisional: yes, the new note carries the old note's address in `puts_right`; the old note's `standing` becomes `put_right` and `left` reads `put right by <new id>` in the same write; the about-take is ruled: a note that puts another right takes that note's about unless its own about is named (NC13; ML35 part N; REPLAY DRAFT_QUESTIONS 7). Why: D23 NOTE says a wrong note is put right by a new note that names it and takes its place in front; it names no field and does not say the same-write mechanics; the about-take is the ruled default of ML35 part N.
23. Q: May a closed wait be reopened, or does a new need make a new wait? Provisional: closed is final; `arrived` and `let_go` are final states and a new need is a new wait with its own id (NC16). Why: D23 WAIT gives the acts arrived and let go and no reopen; no ruling names a reopened wait.
24. Q: Is the unit or lane a wait was opened for stored on the wait? Provisional: yes, field `child` set at birth when a unit begin from another unit's scope or a lane delegate creates the wait, naming the unit or lane waited on (NC18). Why: D23 UNIT begin and D23 LANE delegate say a wait stands on the unit or lane; no ruling names a field for it, and the handback and the return need to know which wait closes.
25. Q: When a waiting scope is concluded directly, do the turn in hand and the conclusion land as one write and what does the answer say? Provisional: one write; the answer says the scope was turned in hand by itself and then concluded, and the conclusion's ordinary answer follows (NC29). Why: D23 SCOPE turn to lists its conclusion among the acts that turn a waiting scope and says ctx does it by itself, saying so; ML35 part D lists the scope's own conclusion among the turning acts; D23 says one moment is one write; no ruling fixes the wording, so the rule is settled and only the single-write and wording mechanics are asked here.
26. Q: Is `looked` stored on the referrer as a list of `{address, at}`, and on which records? Provisional: yes, on every loaded record that carries references, including old entries: unit, scope (at the unit or inside a lane), lane, note (at the unit or inside a lane), finding (at the unit or inside a lane), entry; not on wait, which has no reference lines in 2.4; not on rhythm, which carries no reference lines; and not on journal, whose references are carried old lines and which no load walks; the line at a load goes when the record is changed or looked (NC3; section 1.2, 2.7). Why: CORR (7) says a trace is live only for what refers to the corrected thing and was touched before it, shown at a load and on asking, the line going when the agent changes the thing or says it looked; M20 PART 3 says a rule needing one field's own time declares it as a field; ML35 part M says the load lists by container, so a unit's lane pieces are not walked; no ruling names the field shape or settles an old entry that is never rewritten.
27. Q: Is a finding's `digests` set amended through `correct`, and does `withdraw` clear it? Provisional: `correct` amends the set in place with a trace; `withdraw` leaves the set stored and returns each named note and old entry to the front in the same write (NC19). Why: DIG says the set is named on the digesting command itself and can be amended later; D23 FINDING withdraw says what it digested comes back; no ruling names the act that amends the set or says whether the set is cleared.
28. Q: How are a replaced finding's successor and a withdrawn finding's reason stored? Provisional: fields `successor` (the successor's address) and `withdrawn_why` (the reason text), set only by `finding replace` and `finding withdraw`; a withdrawn finding's reason is editable in place through `correct` with a trace (NC20). Why: D23 FINDING replace and withdraw name the facts and no field names or change rule.
29. Q: Are a gate fact's `holder`, `check`, `basis`, and `word` fields stored from the rhythm step and the closing act, and are a word's shaping and taking grants fields? Provisional: yes, copied at birth so a rhythm changed later re-reads no past fact, with `holder` human, agent, or check; `check` the command when holder is check; `basis` moment, word, agent, or check as the act stood (on a word fact basis is word); `word` the standing word fact's address when a closed or skipped fact stood on a word, null on the word fact itself; a word fact stores its shaping grant as the boolean field `shapes` and its taking grant as the list field `takes` of rhythm names (NC23; NC35; NC37; section 2.6, question 33; MASTER smaller: a word carries the shaping and taking grants the commands use with `--shapes` and `--takes`; XPASS). Why: RHY (4) and (5) settle who holds a gate and the human's word in advance; D23 RHYTHM gate close and gate skip name the acts; the master extended the word to hand over shaping and taking a rhythm; no ruling names how a fact carries them or the stored field names, which are named choices here.
30. Q: Must `word take-back` give a why, and is `standing` the word fact's field? Provisional: why is optional and goes on the trace when said; `standing` is `open` or `taken_back` only on a `word` fact, null on `closed` and `skipped` (NC24). Why: D23 RHYTHM says the human's word in advance is recorded and can be taken back; it requires no why and names no field.
31. Q: Which containers mint generated ids, and what are their forms? Provisional: `note` mints `n1`, `n2`; `wait` mints `w1`, `w2`; `gate` mints `g1`, `g2` (a word fact takes `g1` too; XPASS: word fact id g1 uniformly); `entry` and `journal` carry given old slugs; the other containers are given names (NC32). Why: A33 declarations entry gives minting as `given` or `generated`; D23 THE NAMES speaks of a generated name turning letters outside plain ASCII into plain ones before the renaming rule; no ruling names which container mints generated ids or the id form.
32. Q: Which containers admit `remove`, what does `remove` need and fill, and what do a removed record and its dependents read? Provisional: `remove` takes a note, a wait, a finding, and a gate fact; it needs `why` and the address, writes the fixed removal record under the record's name with `removed`, `why`, `at` and a version-named removal trace, and the address answers removed and why; loads, listings, and searches no longer return the record; dependents' references to that address keep resolving to that answer and are not rewritten; no children are removed with a record; a removed finding's digested notes and old entries stay as the digest set left them (unlike `withdraw`); a scope is dropped, a unit ended, a unit's own rhythm removed by `rhythm remove` on the human's yes, a lane by its own act, and old entries and lane entries (`entry`, `journal`) are never rewritten (old entries let go or digest) (NC33; section 3.9; MASTER smaller; MASTER ask on remove; XPASS). Why: D23 FOR ANYTHING THAT STATES WHAT IS TRUE NOW remove gives remove with its reason to what states what is true now and says the address still answers and the name is never used again; ML35 part G and M20 PART 4 point 4 fix the removal record and its one name; the master settled what remove takes; no ruling names the fields or what dependents read.
33. Q: What are the defaults of `basis`, `word`, `gate`, `why`, `shapes`, and `takes` on `skipped` and `word` gate facts and on `word give`? Provisional: on `closed` and `skipped`, `hands` is `[]`, `skip` false, `shapes` false, `takes` `[]`, `said` `""`, `standing` null, `gate` the named gate, `why` the evidence or required reason, and `holder`, `check`, `basis`, `word` copied from the rhythm step and the act, `basis` `word` only when a standing word fact is named in `word` and `check` naming the command when holder is `check`; on `word`, `gate`, `why`, `check`, and `word` are null, `holder` `human`, `basis` `word`, `hands` the gates handed over, `skip` whether skipping is also handed, `shapes` whether shaping a unit's rhythm is granted, `takes` the rhythms the word allows taking, `said` the words, `standing` `open`; a closed or skipped fact standing on that word names its address in `word` (NC35; section 2.6, 3.7, 4.6; MASTER smaller; XPASS). Why: RHY (4) to (6) and D23 RHYTHM name the acts and the human's word in advance; the master extended the word to hand over shaping and taking; no ruling names the stored defaults or which fields are null.
34. Q: What are the unit's status words, and are they stored and shown alike? Provisional: one pair of words, `active` and `closed`, stored and shown alike, with no separate load or refusal wording; the names are put to the human for the ruling (NC36; MASTER smaller; XPASS; section 2.1, 3.3). Why: the master put one pair of words stored and shown alike to the human with the names; D23 UNIT names begin, end, and reopen and no status word spelling beyond the stored pair the table carries.

Named choice to question index, so every row's NC is answered by a question above: NC1 question 1; NC2 questions 1 and 8; NC3 question 26; NC4 questions 14 and 18; NC5 question 20; NC6 question 21; NC7 question 21; NC8 question 18; NC9 question 2; NC10 question 4; NC11 question 12; NC12 question 3; NC13 questions 1 and 22; NC14 questions 6 and 7; NC15 question 16; NC16 question 23; NC17 question 16; NC18 questions 1 and 24; NC19 questions 20 and 27; NC20 questions 1 and 28; NC21 question 5; NC22 questions 5 and 20; NC23 questions 1 and 29; NC24 questions 1 and 30; NC25 question 13; NC26 question 13; NC27 question 14; NC28 questions 1 and 19; NC29 question 25; NC30 question 2; NC31 question 15; NC32 question 31; NC33 question 32; NC34 question 4; NC35 question 33; NC36 question 34; NC37 question 29.

## 6. Census of rows without a source

Every field row in sections 1 and 2 cites a ruling or a named choice NC1 to NC37, and every NC maps to a question above. Every move or act row in sections 3.1 and 3.3 to 3.9 carries its move or act, its from and to where it is a status move, the fields it needs, the fields it fills, and an example; section 3.2 is the turning list, where each act names when it turns a waiting scope and what it fills, and a lane's other moves (`park`, `drop`, `reopen`, `turn-to`, `plan add`, `plan tick`) are the scope's moves of 3.1 with the 3.1 examples, as 3.8 says. The containers cover every container D23 WHAT IS STORED names (unit, scope, note, wait, finding, gate, entry, lane, a unit's own rhythm) plus `journal`, the lane's entries inside it that A33 part 6 names. The fields cover D23 WHAT IS STORED, M20 PART 3 to PART 10, and the rulings in the named findings, the master's check answers, and the cross-pass decisions; where D23 and a ruling differ (begin's why; description and details; the stale hint; workspace rhythms), the ruling stands and the row says so.
