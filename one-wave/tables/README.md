# one-wave/tables: index and reading guide for the five step-two tables

Step two of unit `one-wave-records-and-commands`, task
`write-the-five-tables-and-stop-for-the-humans-look`. Five tables describe the one wave's
unit module containers, commands, private door wire and stored form, hook points, and docs
extension containers. This README indexes them: what each holds, where its authority and
sources lie, its state, the reading order, where the contract of each matter lives, the open
questions with their provisional answers, the master check's six points and the two human
rulings, the cross-table divergences resolved, and the counts and sha256 of the five files.

The files live in the worktree `.worktrees/one-wave-records-and-commands` on branch
`unit/one-wave-records-and-commands` at `ea1054c2` (main stood at `8dc45b2c`, release 0.96.0;
the branch cut at `98b472e2` and merges main once after step two and before step three). The
code on main was read at the root checkout.

STATE :: all five tables stand at the master answers of 2026-12-25, both human rulings of
2026-12-25 applied, the cross-table consistency pass and its harden applied. The sixth
master-check point (`scope-in-hand`) and the docs order were ruled by the human on 2026-12-25
and are no longer provisional; the other five points and the smaller master answers remain
provisional, open to be ruled otherwise by the human. The command names and stored words are
for the human's look at STOP ONE.

## 1. The five tables at a glance

| Table | File | What it holds | Authority and sources | Open questions |
| --- | --- | --- | --- | --- |
| 1 | `unit-containers.md` | The ten unit-module containers (`unit`, `scope`, `note`, `wait`, `finding`, `gate`, `entry`, `lane`, `journal`, `rhythm`), mechanical and cross-cutting fields, reserved-area records (trace, removal, declaration), status moves, stored examples as the table 1 view, and the census | M20 (master detail `store#detail/unified-ecosystem--build-the-record-as-pieces--20`) parts 3 to 10; D23 (draft `store#detail/unified-ecosystem--settle-what-is-live-and-how-it-is-digested--23`, parts THE NAMES, THE SET, WHAT IS STORED, READS, KEPT FOR COMPATIBILITY); the rulings in unit `unified-ecosystem` findings; A35 merged list parts A to O; table 3 for reserved-area and stored-form names; master check; cross-pass decisions | Section 5, 34 questions with provisional answers and the NC1 to NC37 map |
| 2 | `commands.md` | INDEX, HOW A ROW READS, the new commands (unit and scope, notes, waits and findings, lane, rhythm, gates and the human's word, correct, looked and remove, reads, kept reads and tools), today's verbs and other modules, the reference-writing acts, what the rulings changed from the replay, self-check, kept items, drifts, and limits; 43 usage rows in all | D23 draft of the verbs; M20; the findings named in the sources; lane `replay-the-scenarios-on-the-draft-of-a35` report; the help mechanism at main `8dc45b2c` (`base/crates/engine/src/help.rs` and the unit builtin help files); today's `ctx help --all` and module help tables | Section 6, 39 questions with provisional answers |
| 3 | `door-and-record-form.md` | The private door wire (request list, shared logic fills, checks, traces and builds, conditions on versions, list form and answer, pinned request and answer, the driver batch, read side, refusals, host of the batch condition-shape check, private search function), the stored record text and field order, mechanical fields, traces and removal records, declaration records and their three rules, addresses and reserved areas | M20 parts 4 to 6 and 8; D23 THE SET, FOR ANYTHING THAT STATES WHAT IS TRUE NOW, WHAT IS STORED; findings HOW_PIECES, CORRECTIONS, SEPARATION, UNIT_VERBS, THREE_RUNG; the ground reports; the code on main `8dc45b2c`; master check; cross-pass decisions | Section 6, 17 question rows (three answered by the master's check or the cross-pass) |
| 4 | `hooks.md` | The hook grammar and runner, today's seven point hooks and lifecycle names, the after-wave hook points, what each hands, the context names, lifecycle names, the docs extension binding before and after, every row's ruling or named choice | M20; A35 merged list part E and ruling entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`; finding `UNIT_VERBS_AS_SETTLED` amended at A39; the master's check (points one and six, machine form); the human ruling of 2026-12-25 on `scope-in-hand`; code on main `8dc45b2c` | Section 6, Q1 to Q8 (Q3 answered by the master, Q8 by docs-containers NC18) |
| 5 | `docs-containers.md` | The 25 docs containers (`doc`, `member_source`, `rule`, the 21 list-block entry containers, `repo_version`), common shape, printing a doc (blocks in grammar order, entries by name), declaration records, the docs write path and conversion, addresses kept on every surface and record-name mapping, 26 stored JSON examples as the table 1 view, one declaration record example, and the census | M20; the human's ruling R-ORDER of 2026-12-25 (the docs keep no order of their own); A33 rulings; the docs grammar (`extensions/docs-discipline/.contexture/extensions/modules/docs/scripts/doc.grammar`), `entity.rs`, and the docs module corpus rules; the ground reports; table 1 and table 3 for the shared shape; master check and cross-pass | Section 6, 18 questions with provisional answers and the NC1 to NC21 map (NC2 retired) |

## 2. Authority order and the cross-pass decisions

Where a ruling differs from a replay transcript or a draft, the ruling stands. Where a table
row and a ruling differ, the ruling stands. Where two tables differ on a shared spelling, the
deciding source is named in the tables' open questions or in the cross-pass decisions below.
Table 2 is the contract for command and flag spellings; table 3 for the stored form, trace,
removal record, and declaration grammar; table 1 for product container field shapes and
moves; table 4 for hook points and the docs hook block; table 5 for the docs extension's
containers, write path, conversion, and addresses.

The cross-pass decisions of 2026-12-25 (recorded in unit entry
`2026-12-25-event-1798186008` and carried in the five tables):

- The stored form is table 3's record grammar, every line value quoted; the JSON-like shapes
  of table 1 section 4 and table 5 section 5 are a view over the same values.
- References are stored as built-in `ref` lines after declared fields; no declared `refs`
  field stands; `correct` on part `ref_units` only sets a unit's reference units.
- The trace fingerprint is bare 64 lowercase hex; the trace `scope` is the full record name;
  the caller is one line field `kind:id` omitted when unsaid; the removal record's fields
  are `removed`, `why`, and `at`.
- The declaration field order is `module`, `parent`, `name`; the third rule is
  `remove: "never"` with no `kinds` list.
- A note's standing at birth is `in_front`; a child's finding is a proposal inside its lane
  that the parent settles in the unit; word fact id is `g1` uniformly.
- `repos` is set by `correct` on part `repos` only, the bootstrap alias carrying the old
  repos argument at birth; `word give` is extended with `--shapes` and `--takes`.
- The six master-check points and the smaller master answers are mapped in section 5; the
  two human rulings of 2026-12-25 are mapped there too.

## 3. Where the contract of each matter lives

- **Flags, usage lines, printed answers, refusals, fills, and the today verb replaced**:
  table 2 `commands.md` (HOW A ROW READS, section 1) and section 3 for every act that writes
  a reference. Each new command's usage line is the form `ctx <module> help --usage` prints.
- **Fields and ways of change, statuses and moves, container words and addresses, stored
  examples**: table 1 `unit-containers.md` sections 1 to 4.
- **Stored record grammar and the wire, mechanical field order, trace and removal record,
  declaration record fields and rules, reserved areas, read side, batch condition-shape home,
  private search function**: table 3 `door-and-record-form.md` sections 1 to 5; where table 5
  or table 1 meets a stored envelope or declaration spelling, table 3's spelling stands.
- **Hook points, context pairs, firing rules, lifecycle names, the docs extension binding,
  and its version**: table 4 `hooks.md` sections 1 to 4; section 4 is the single home for the
  docs hook block (`scope-in-hand`, `load-end`, `install`, `uninstall`, `upgrade`,
  `# data-format: 2`, `# version: 1.16.0`).
- **The docs extension's containers, field rows, write path, conversion, address mapping,
  and printing order**: table 5 `docs-containers.md` sections 1 to 5.

## 4. Reading order

1. **Table 1, `unit-containers.md`**: what a unit record is, its containers, fields, and
   moves.
2. **Table 2, `commands.md`**: the commands over those records. A reader reviewing names and
   printed text for STOP ONE may read this table first; the human's word on it is the stop.
3. **Table 3, `door-and-record-form.md`**: the stored form and private door wire behind the
   first two.
4. **Table 4, `hooks.md`**: where modules attach and what each point hands.
5. **Table 5, `docs-containers.md`**: the docs extension over the same common shape.

Each table opens with its own sources and reading key (`unit-containers.md` Sources and
reading key, `commands.md` HOW A ROW READS, `door-and-record-form.md` opening note,
`hooks.md` opening note and sections 1 to 2, `docs-containers.md` Sources and reading key).
Every row cites a ruling, a master answer, or a named choice NC<n> answered by a question.

## 5. The master check's six points and the two human rulings

The master's check of 2026-12-25 (unit entry
`2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design`, master
period A39) found six things off against the design and gave an answer to each, plus smaller
answers. Each answer was the master's own and provisional, taking the place of the
dispatcher's provisional answer on that point, until the human ruled.

| Point | What was off | The answer as the tables carry it | Status | Applied in |
| --- | --- | --- | --- | --- |
| One | The load has no pages | The load keeps its pages as today, `ctx unit load <unit> [<page>]`, a page ending only where its budget ends, the new sections in the draft's order, a lane's load likewise; `load-end` fires after the last page with today's pairs; `load-pre` and `load-post` stay | Provisional | Table 2 (1.6 load), table 4 (section 3, Q3 answered) |
| Two | A child's records sit in the unit's own containers | A child writes inside its lane: the containers `scope`, `note`, `wait`, and `finding` are declared a second time with the lane as parent (`<unit>/lane/<lane>/<container>/<id>`), no record carries a lane field, the lane's old entries are its `journal` records, the child names its lane as the piece it works in on every act (`--lane` is an operand), and a child's finding is a proposal the parent settles in the unit | Provisional | Tables 1, 2, 3, 4 |
| Three | The aliases invent what nobody said | Every alias runs with what the old verb took; a fact the new act requires and the old verb never took (`changed` or `wrong`, a why, a reason) is recorded as not said, never invented and never refused; the new verbs go on requiring it | Provisional | Tables 2, 1 |
| Four | A lane's report was one flag on one line | The report keeps an act of its own on standard input in today's section grammar (a section opening at column 0 as `NAME ::`, one section or the whole, at any time before the conclusion), stored as labelled parts; the lane's conclude carries no report text and checks that every section its recipe names is present and not empty; a later change is a correction | Provisional | Tables 2 (1.3), 1 (2.8, 3.8) |
| Five | Two flags meant two things each | Plan edits take their scope as the optional operand every scope act takes; `--on` stays on whom on a wait; the piece of work on `rhythm take`, `gate close`, `gate skip`, and `word give` is `--piece=<scope>` or `--piece=unit`; `--scope` stays the brief's steps on `delegate` | Provisional | Tables 2, 1 |
| Six | The docs nudge loses its moment | One more hook point, `scope-in-hand`, fired after the write has landed when a scope is begun in hand, turned to, or turned in hand by ctx itself because work landed in it; a voice and no veto with no block word; pairs unit and scope; the docs extension binds `scope-in-hand` and `load-end` and no longer a scope's conclusion | Ruled by the human on 2026-12-25, no longer provisional | Tables 4, 2, 5 |

Smaller master answers, carried in the tables: a unit's status is one pair of words
`active` and `closed`, stored and shown alike (provisional, put to the human with the
names); container words take today's words at today's real addresses (`entry` for a unit's
old entries, `journal` for a lane's entries, `gate` for a gate fact, with the load labelling
old entries; provisional, put to the human); a line ticked twice answers rc 0 saying it is
ticked already, and `correct` takes a line's tick back; `rhythm change` adds a step with
`--add-step` and `--before=<GATE>` beside it; word fact id `g1`; the unit's search keeps
today's spelling, the query first with `--unit`; `--json` stays wherever today's verb has it
(including the kept `ctx unit task list <unit> --status=progress --json` the docs nudge
reads, parsing no printed text); `remove` takes a note, a wait, a finding, and a gate fact,
while a scope is dropped, a unit ended, and a unit's own rhythm removed by its own act; the
third rule of a declaration is `remove: "never"`; the stored form is table 3's record
grammar; a keyless entry's record name is a generated id; the door carries whole records and
no granular form, accepted for this wave with the docs keeping their edit engine.

The two human rulings of 2026-12-25:

- **The `scope-in-hand` hook point** (`unit#unified-ecosystem/entry/2026-12-25-ruling-one-more-hook-point-a-scope-comes-in-hand-and-the-docs-reminder-binds-it`;
  recorded here in `2026-12-25-the-masters-word-the-hook-point-for-a-scope-coming-in-hand-is-ruled-by-the-human`).
  The master's sixth point is ruled: `scope-in-hand` fires after the write has landed on all
  three ways a scope comes in hand (begun in hand without a later mark, turned to, or turned
  in hand by ctx itself because work landed in it), a voice and no veto with no block word,
  handing the unit and the scope. The point name spelling is the dispatcher's named choice.
  The docs extension binds that point and `load-end`, and no longer a scope's conclusion.
  `scope-concluded`, `scope-dropped`, `scope-reopened`, `unit-end`, and `load-end` stand
  beside it as ruled; the other five master-check points and the smaller answers stay
  provisional.
- **The docs keep no order of their own** (`unit#unified-ecosystem/entry/2026-12-25-ruling-the-docs-keep-no-order-of-their-own`;
  recorded here in `2026-12-25-the-masters-word-the-docs-keep-no-order-of-their-own-ruled-by-the-human`).
  No skeleton on the doc record, no position on any piece, no `final_newline` field; a doc
  prints its blocks in the order the grammar gives them and the entries of a block by name;
  the author's own order of entries inside a block, comments inside a doc, placing an entry
  first or after another, and finding an entry by its place all go; an entry with no name
  gets an id; a block has a record of its own only where it holds fields of its own (25
  containers). The docs placing flags (`--after`, `--first`) and the address by place leave
  the docs verbs, listed with the intended changes. The proof of step four is counts of every
  kind of piece adding up against step one's census with drops named and every old address
  answering, not a byte-equal rebuild; the code graph reads every doc again once after the
  migration. The master's readings, not ruled: the fingerprint is taken from the doc as the
  extension prints it, changing once at the migration and holding after; the entries of
  `layers` and `stages` may print by their `order` field (dispatcher's choice); whether a doc
  ends with a newline is no stored fact.

## 6. Open questions with provisional answers

Every table's question section is the full text; the pointers and short answers below name
the provisional answer each table holds to. A question the master answered names that answer
and its source; the remaining ones stand on the provisional answer until the master or the
human answers.

### Table 1, `unit-containers.md` section 5 (34 questions)

- Q1 stored field names and the JSON view: stored spelling is lowercase with underscore
  mechanical fields; table 3 grammar is the stored form and section 4 is the view. Q9
  `_change` on every write (`not_said` for non-corrections). Q10 unknown migrated times are
  null (`_change` `not_said`, `_version` 1). Q18 container words and address forms:
  `unit`, `scope`, `note`, `wait`, `finding`, `gate`, `entry`, `lane`, `journal`, `rhythm`
  at today's real addresses, lane-nested forms, old aliases kept. Q20 removal record fields
  `removed`, `why`, `at` and `remove: "never"` with no `kinds` list. Q21 declaration record
  fields and order (`module`, `parent`, `name`, `description`, `minting`, `fields`,
  `moves`, `remove`, then mechanical). Q31 generated id minting (`n1`, `w1`, `g1`; given
  names elsewhere). Q34 unit status words `active` and `closed`, stored and shown alike
  (provisional, put to the human).
- Q2 `reopen` lands `in_hand` on a scope and `active` on a unit, old outcome or reason kept
  stored and unshown. Q3 `description` and `details` are fields, `begin` takes objective,
  criteria, plan, `--ref`, fills `part_of`, and title is born from the name. Q4 a `rhythm`
  field on unit and scope, no run record, repeated take replaces with a trace. Q11 criteria
  met is not stored, only shown in the conclude answer. Q12 a ticked line answers rc 0, and
  `correct` takes the tick back; no separate untick act. Q15 `gate close` and `correct` do
  not turn a waiting scope in hand. Q25 a waiting scope concluded directly turns and
  concludes in one write. Q28 `plan add` and `plan tick` do turn the waiting scope.
- Q8 every act that writes a reference refuses a reference to nothing in the core's own
  decision (master note one lean, provisional; commands Q20). Q26 `looked` is a list of
  `{address, at}` on loaded records carrying references, not on wait, rhythm, or journal.
- Q6 note explicit leaves are stored and natural leaves derived. Q7 old entry text never
  changes; only `standing`, `left`, and `looked` bookkeeping changes with a trace. Q16 wait
  fields are correctable in place with a trace. Q22 `puts_right` on the new note, and the
  old note's standing becomes `put_right` in the same write. Q23 a closed wait is final; a
  new need is a new wait. Q24 a `child` field on a wait names the unit or lane waited on.
  Q27 `correct` amends a finding's `digests`, and `withdraw` leaves the set stored and
  returns what it digested to the front. Q29 word fact fields and grants (`shapes` boolean,
  `takes` list). Q33 defaults of gate fact fields on skipped and word facts.
- Q5 one `gate` container with `kind` one-of `closed`, `skipped`, `word` with trailing
  `never`. Q30 `word take-back` why is optional and goes on the trace; `standing` is
  `open` or `taken_back` on a word fact. Q32 `remove` takes note, wait, finding, gate fact,
  needs the why and address, writes the fixed removal record and version-named trace, and
  the address answers removed; a scope is dropped, a unit ended, a rhythm removed by its own
  act, a lane by its own act, and entries are never rewritten.
- Q13 lane recipe mutability and report storage: recipe fixed at birth, rewritten by
  `delegate --replace` on an unstarted lane, journal and report kept; report is a labelled
  sections map written on stdin, corrected in place, and conclude checks the recipe's
  sections. Q14 child records nested under the lane parent, no lane field, child finding a
  proposal. Q17 lane `part_of` fills from the scope in hand, a named scope, or the unit.
- Q19 a unit's rhythm fields (`use_when`, `activation`, `steps`), `rhythm define` on the
  human's yes, `rhythm change` and `correct` with a trace, `--before` placing a step, and
  `rhythm remove` leaving a removal trace with its name never reused.

### Table 2, `commands.md` section 6 (39 questions)

- Q1 the spelling of each command and flag: the usage lines and flags in section 1,
  brought to the master's answers (plan add and tick take the optional scope operand;
  `--on` on wait only; `--piece` on the four acts of 1.4; `--yes=now|<word>`; `--replace` on
  delegate; `--said-by`, `--title`, `--hands`, `--also=skip`, `--shapes`, `--takes`,
  `--later`, `--part-of`, `--puts-right`, `--read-at`, `--before`; `--part=ref_units` and
  `--part=plan --line=<N> --set=ticked|unticked`; no `--repos` on begin; word fact id `g1`).
  The human reads these at STOP ONE, where the names become stored for good.
- Wording and answers: Q2 keep the replay's `there are also these` line. Q3 no short form of
  a finding. Q33 an alias recording a fact the old verb never took prints `not said`. Q34
  the old-entry footer is `read one of the <N> old entries whole: ctx unit get <address>`,
  and the page budget stays today's (about 500 lines or 40,960 bytes). Q35 the lane report
  act is `ctx unit lane report <unit> <lane> < report.txt`, answering with the sections and
  bytes; a section name outside the recipe and an empty body refuse; `ctx lane report
  --json` views through `ctx unit get`; old lane flags map as stated.
- Scope and write rules: Q4 only a note, a handback, and a correction cross into another
  unit. Q5 a waiting scope's line stays one line and notes about no scope show in `ABOUT NO
  SCOPE`. Q6 a finding records the scope it was settled in when one is in hand, `--in`
  otherwise, and two side by side refuse. Q9 no `--from`; `note add` works into an active
  unit; `correct` into a closed unit accepts only `--wrong`. Q10 first note riding on begin
  is `--note`. Q11 optional `--ref` on scope begin, note add, finding settle and replace.
  Q13 both `rhythm change` and `correct` act on a unit's own rhythm record, on the human's
  yes, with a trace. Q15 the four stable refusal codes are reused. Q22 unit reopen requires
  `--changed` or `--wrong` with a why. Q23 a line ticked twice answers rc 0; `correct` takes
  the tick back. Q24 `remove` takes note, wait, finding, gate fact and refuses scope, unit,
  rhythm, entry, journal, and lane naming that act. Q25 a human-held gate's yes rides the
  same act (`--yes=now|<word>`). Q26 `--lane` is an operand, checked in the core's decision.
  Q27 `repos` is set by `correct` on part `repos` only. Q29 how a word covers shaping and
  taking and how `--yes=<word>` is validated: `word give` takes `--piece`, `--said`, and at
  least one of `--hands`, `--also=skip`, `--shapes`, `--takes`; a word resolves to a
  standing word on the same piece covering the act. Q32 `--add-step` with `--before`, and the
  refusals and the removed-step behavior.
- Reads and aliases: Q7 the report keeps its own act on stdin (master answer taken), with
  its spelling in Q35. Q8 `--gate` on scope begin, conclude, finding settle, replace, and
  unit end; `gate close` and `gate skip` take the gate as operand with `--piece`. Q12
  `--read-at` is filled by the command, and `wait arrived` takes it optionally. Q14 report
  sections open as `NAME ::` on stdin, addressable as an address's last segment. Q16 search
  keeps today's spelling, query first with `--unit` (master answer taken). Q17 `--json`
  stays wherever today's verb has it; no `--json` on other new acts; the nudge reads the
  kept JSON. Q18 `get` accepts the old path form as an alias, translating kinds. Q19 `list`,
  `diagnose`, and `migrate --sweep` stay with today's surfaces. Q21 a report section name is
  the recipe's name, and today's `_N` family syntax survives. Q30 `--said-by` is optional on
  finding settle and replace, stored, printed at load and in get. Q31 the nearest rhythm
  level wins; a repeated take replaces with a trace and old gate facts stay. Q36 old flags
  on the list, load, refers, and write aliases map as stated. Q37 `ctx rhythm` aliases keep
  shared levels, refuse a unit-only name naming `ctx unit get`, and `ctx rhythm current`
  prints the load's `RHYTHM` block. Q38 unit status words `active` and `closed` (provisional,
  put to the human). Q39 container words `entry`, `journal`, `gate` at today's real
  addresses (provisional, put to the human). Q20 every act in section 3 refuses a reference
  to nothing in the core's own decision (master note one lean, provisional).

### Table 3, `door-and-record-form.md` section 6 (17 question rows)

- The two master-check notes: the home of the batch condition-shape check is recommended at
  the resolver's gate, with the pure check moved from `engine/src/data/cond.rs` into
  `ctx-core` and called by `resolver/gate.rs` on every `store.batch` wire, chosen in step
  four (row 1.9); the private search function `search.query` has no caller named in the
  table and is removed in step four (`search_door.rs`, `owner_query.rs`, `Job::OwnerQuery`,
  `Answer::OwnerQueried`, the `search.query` arm and its tests; `Function::SearchQuery` stays
  for `ctx-core/src/search.rs` unless search.rs is rewired), unless the master names a caller
  (row 1.10).
- Answered by the master's check or the cross-pass: the stored serialization is table 3's
  record grammar and table 1's JSON-like shapes are a view; the third rule is `remove:
  "never"` and the `kinds` list is a misreading; references are stored as built-in `ref`
  lines; the removal trace, fixed removal record (`removed`, `why`, `at`), fingerprint (bare
  64 lowercase hex), trace scope (full record name), and caller (`kind:id` omitted when
  unsaid) are settled.
- Remaining provisional rows: the wire spelling (`ctx _data record-write`, a line request on
  stdin, whole records only, one JSON answer line per item); `if-version` omission and words
  (`absent` create only, `<N>` requires, omitted reads the record, removal refuses `absent`);
  the reserved areas' words and key layout (`_decl` and `_trace`, one front-door admission
  rule); the mechanical fields' names, spellings, order, and omitted unknown times; the
  remaining trace value spellings (`record` as `<module>#<record-name>`, quoted version,
  RFC 3339 time, unit name, `whole` block); the declaration words and move-line grammar (the
  two minimal 1.5 declarations are scaffold only and do not amend table 1); whether
  unchanged references are re-walked on an update (walk and check what the write adds or
  changes, never refuse over an old untouched reference); the door's read side and dry-run
  form (`get`, `list`, `scan`, `search`, `root`, `record-get` stay; `fields` and raw writes
  retire; no dry run); the name cap for the trace key (records 484 bytes, segments 200
  bytes); where a correction's `how` and `why` are stored (`how` lands `_change`, `why` goes
  on the trace); the writer of a workspace module's declaration (the ideas declaration by
  the migration before its data; a fresh workspace's init writes it unless the master names
  another writer).

### Table 4, `hooks.md` section 6 (Q1 to Q8)

- Q1 the spellings and pairs of `scope-concluded`, `scope-dropped`, `scope-reopened`, and
  `unit-end` (provisional; `scope-in-hand` is the dispatcher's named choice under the human
  ruling). Q2 whether the new scope and unit points hand anything beyond the identifiers
  (provisional). Q3 answered by the master: the five hook points are exhaustive, and
  `load-pre` and `load-post` stay over the paged load. Q4 what environment `upgrade` carries
  and how its returned writes cross the process (the returned writes are one list per doc
  in the private door's wire form, aligned with table 5 NC17; the remaining context names
  provisional). Q5 the docs extension binds `scope-in-hand` (fired on all three ways a scope
  comes in hand) and `load-end`; the nudge reads the kept JSON scopes in hand
  (`ctx unit task list <unit> --status=progress --json`); the scope-selection spelling
  remains open, no `--scope` flag invented. Q6 the docs version is 1.16.0 in both module
  file and manifest (provisional). Q7 the `upgrade` hook's read path under the format-1 gate
  (provisional). Q8 answered by docs-containers NC18: at format 1 the install hook reads the
  install record's data format behind its manifest's, writes one line saying `ctx migrate` is
  owed, accepts the install without the index query's refusal, every docs command refuses rc
  1 naming `ctx migrate` until migration, and the old-place guard runs only on a converted
  corpus.

### Table 5, `docs-containers.md` section 6 (18 questions)

- Q1 25 declarations, one per grammar block shape (`doc`, `member_source`, `rule`, the 21
  list-block entry containers, `repo_version`), no `block` container; declarations follow
  table 3's spelling; the docs id grammar is the extension's own; a keyless or legacy entry
  gets a generated id from the same draw, and `ctx docs ids` keys only keyless contract rules
  and responsibilities, removing the generated-id record and creating the id-keyed record in
  one write list with the fixed reason `keyed by ctx docs ids`. Q2 `member_source` keeps its
  own container with required `pattern` and `sources`; a list block's marker line holds no
  fields, and a bare empty marker is dropped by design and counted. Q3 a natural or composite
  key field never changes in place; a different key is a new entry created and the old
  removed in one write list. Q4 one block per block name; a hand-written duplicate fails
  conversion and names the fixing command. Q5 `repo_version` container with key
  `repo_version/<repo>/version`, fields `repo` and `version`, condition on `_version`,
  conversion creating version 1 and a repo's first write creating it create-only. Q6 field
  values render canonically; non-canonical source syntax is dropped by design and counted.
  Q7 `kind`, `slug`, and `repo` are doc fields; migrated records carry null times; `kind`
  changes in place only by `ctx docs write --replace`; no `header` container, the reserved
  `header` key renders the doc lines and blocks. Q8 an unchanged `write --replace` prints the
  same unchanged line and writes nothing. Q9 the stored field spellings are this table's and
  table 3's, with no `skeleton`, `position`, or `final_newline` fields. Q10 the docs data
  file's key line widens to the doc, piece, and repo-version key shapes. Q11 an entry's key
  becomes its record id through the one renaming rule; the shown values stay in grammar
  fields and old addresses normalize. Q12 every docs removal takes a required
  `--reason=<text>`, landing as the removal item's `why`. Q13 the write-path choices:
  W1's split listing and batched read, W2's codec keeping the edit engine, W7's sha256 from
  the printed doc with no stored fingerprint, and the accepted limit that the private door
  carries whole records only. Q14 the upgrade hook hands one list per doc in the private
  door's wire form to migrate. Q15 the install hook at format 1 accepts the install, writes
  one line saying `ctx migrate` is owed, and every docs command refuses rc 1 naming
  `ctx migrate` until migration. Q16 a non-doc file under the corpus root is kept untouched
  and named by the dry run. Q17 an existing doc whose repo or slug the widened key rule
  refuses keeps its shown fields and takes its record name through the one renaming rule;
  a collision's first plain record keeps the old address. Q18 blocks print in the grammar's
  block order and entries by name (record name ascending); `layers` and `stages` may print
  by their `order` field; a doc prints one closing newline and no field stores it.

## 7. Cross-table divergences resolved

Two read-only cross-check lanes read the five tables against each other (reports
`unit#one-wave-records-and-commands/lane/cross-check-records-commands/report` and
`unit#one-wave-records-and-commands/lane/cross-check-hooks-docs-commands/report`), and three
harden lanes applied the fixes on disjoint files (reports
`unit#one-wave-records-and-commands/lane/harden-cross-records-tables/report`,
`unit#one-wave-records-and-commands/lane/harden-cross-hooks-docs/report`,
`unit#one-wave-records-and-commands/lane/harden-cross-commands/report`).

Record-facing divergences resolved:

- A word fact's `hands` may be empty on a skip-only, shaping-only, or taking-only word
  (table 1 section 2.6).
- `word take-back --why` is optional and goes on the trace when said (table 2, Q1).
- A finding's `said_by` field is added to table 1 section 2.5 and its example.
- `finding settle` and `finding replace` gain optional `--title` (table 2), matching table
  1's finding `title` row.
- `finding replace` needs `reason` or `digests`, refused with neither (table 1 section 3.4,
  matching table 2).
- `scope begin` takes `--ref`, so references are written at birth (table 1 sections 2.2,
  3.1, Q3, Q8).
- `ctx unit correct` carries the full part list: `dropped_why`, wait `on`, `for`, `what`,
  `read_at`, `finding`, `why`, finding `reason`, `ruled_out`, `settled_in`, `digests`,
  `withdrawn_why`, rhythm `use_when`, `activation`, `step:<GATE>` (table 2).
- The part label is `part_of` everywhere; the `--part-of` flags keep their spelling
  (table 2).
- A lane's `recipe` is rewritten by `delegate --replace` on an unstarted lane, journal and
  report kept; a started lane's changed brief is a new lane (table 1 sections 2.8, Q13).
- The delegate example uses `--report='NAME :: what it carries'` and a full address for
  `--part-of` (table 1 section 3.8).
- The `rhythm change` example uses `--add-step` with `--before` (table 1 section 3.7).
- The `conclude` example passes a full digest address (table 1 section 3.1).
- The door's 1.5 scaffold declarations are stated to be scaffold only and do not amend
  table 1's product declarations (table 3 section 1.5).
- The `1.6 search` label rule and pinned example are fixed so a removed thing is never
  found and no removed label prints (table 2).

Docs and hooks divergences resolved:

- Docs removal verbs require a non-empty `--reason=<text>` (table 2 section 2.3).
- The placing flags (`--after`, `--first`) leave `ctx docs pitfall`, `rule`, and `section`;
  blocks print in grammar order with entries by name; the new refusals are added to the
  matching rows (table 2).
- The format-1 gate note is added: before migration every docs verb refuses rc 1 naming
  `ctx migrate` (table 2).
- `ctx docs ids` is narrowed to keyless contract rules and responsibilities only; other
  keyless and legacy entries keep their generated record ids (table 2, table 5).
- The install hook at format 1 takes docs-containers NC18, and hooks Q8 is marked answered
  (tables 4, 5).
- The upgrade hook's hand-back is one list per doc in the private door's wire form across
  hooks Q4 and docs-containers Q14 (tables 4, 5).
- The docs nudge's exact kept JSON read `ctx unit task list <unit> --status=progress --json`
  is named in table 4 and table 5, while the scope-selection spelling stays open.
- The docs extension version 1.16.0 and the five after-wave hook lines are added to table 5,
  citing table 4 section 4 as the single home of the hook block.
- The `ctx docs entry` example adds a new contract entry with its id drawn rather than
  implying an in-place edit without a key (table 2).

## 8. Counts and sha256 of the five table files

Computed after this README was written; the five table files are final and were not edited
for this index.

| File | Lines | Bytes | sha256 |
| --- | --- | --- | --- |
| `unit-containers.md` | 850 | 118,006 | `dd97735db772148d897cef4c15533ba1e0ff3dad699e17895861652a85d1b839` |
| `commands.md` | 1,861 | 266,602 | `dfe4e97502be71b3a83c81affe770ca9e0c718c66c98b88b60ab2a388a20155a` |
| `door-and-record-form.md` | 519 | 92,879 | `489b259553128718066a89d45eabce5f5971e54c2dde51f8087d0f16402a74fa` |
| `hooks.md` | 507 | 60,981 | `30495fdd912f55637c4ad343c9f01a2e7079774ba2f43e2ff1b10f787a35122d` |
| `docs-containers.md` | 1,733 | 135,028 | `fdc9021f46c3d8e616f67c3c9974f7439091fa3fbf3ebbdeef8f6dd023fe9353` |
| **Total (five tables)** | **5,470** | **673,496** | |

This README is indexed with the five tables in one commit; its own counts and sha256 are in
the lane report.
