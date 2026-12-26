# one-wave/tables: index and reading guide for the five step-two tables

Step two of unit `one-wave-records-and-commands`, task
`write-the-five-tables-and-stop-for-the-humans-look`. Five tables describe the one wave's
unit module containers and the rhythm module's container, commands, private door wire and
stored form, hook points, and docs extension containers. This README indexes them: what each
holds, where its authority and sources lie, its state, the reading order, where the contract
of each matter lives, the master check's six points and the human rulings, the open questions
with their provisional answers, the cross-table divergences resolved, and the counts and
sha256 of the five files.

The files live in the worktree `.worktrees/one-wave-records-and-commands` on branch
`unit/one-wave-records-and-commands`, cut from main at `98b472e2` and with main `8dc45b2c`
(release 0.96.0) merged in once at `9317922a`. Step two's first commit was `49bad02a`; the
A40 rework and this README commit together after the paused S1 commit `4ceaa7da`. The code
on main was read at the root checkout.

STATE :: the names are ruled at A40 and STOP ONE passed. All five tables are reworked to
the human's four A40 rulings of 2026-12-25, independently reviewed by seven read-only lanes
(five table reviews and two cross-checks), hardened by four harden lanes, brought through the
cross-table pass, and checked by a final read-only consistency lane whose six remaining
defects are applied before this README's counts were taken. The two earlier human rulings of
2026-12-25 (the `scope-in-hand` hook point and the docs keeping no order of their own) stand
as ruled. The master's check points not taken back by A40 remain provisional until the human
or the master rules otherwise.

## 1. The five tables at a glance

| Table | File | What it holds | Authority and sources | Open questions |
| --- | --- | --- | --- | --- |
| 1 | `unit-containers.md` | The eight unit module containers (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, `journal`) and the rhythm module's one container `rhythm`; mechanical and cross-cutting fields; reserved-area records (trace, removal record for modules that remove, declaration); status moves; stored examples as the table 1 view (4.1 to 4.13); the census | M20 (master detail `store#detail/unified-ecosystem--build-the-record-as-pieces--20`) parts 3 to 10; D23 (draft `store#detail/unified-ecosystem--settle-what-is-live-and-how-is-digested--23`, parts THE NAMES, THE SET, WHAT IS STORED, READS, KEPT FOR COMPATIBILITY); the rulings in unit `unified-ecosystem` findings; the A35 merged list parts A to O; the four A40 rulings of 2026-12-25; table 3 for reserved-area and stored-form names; master check; cross-pass decisions | Section 5, question numbers 1 to 39 with retired 4, 5, 19, 26, 29, 30, 32, 33, answered notes 14, 18, 20, 34, and new 35 to 39; NC1 to NC42 with retired ones named |
| 2 | `commands.md` | INDEX, HOW A ROW READS, 1 THE NEW COMMANDS (1.1 the unit and a scope, 1.2 notes, waits, findings, 1.3 the lane, 1.4 the rhythm module, 1.5 the five kinds' updates, 1.6 reads, 1.7 kept reads and tools), 2 TODAY VERBS, 3 REFERENCE-WRITING ACTS, 4 WHAT THE RULINGS CHANGED FROM THE REPLAY, 5 SELF-CHECK, 6 OPEN QUESTIONS, 7 KEPT ITEMS, DRIFTS, LIMITS; 37 `ctx unit` commands and 5 `ctx rhythm` commands (42 usage rows in all) | D23 draft of the verbs; M20; the findings named in the sources; the replay report of lane `replay-the-scenarios-on-the-draft-of-a35`; the help mechanism at main `8dc45b2c`; today's `ctx help --all` and module help tables; the A40 rulings and both earlier human rulings of 2026-12-25 | Section 6, question numbers 1 to 55 with retired 8, 13, 24, 25, 29, 32, ruled notes 38 and 39, and new 40 to 55 |
| 3 | `door-and-record-form.md` | The private door wire (request list, shared logic fills, checks, traces and builds, conditions on versions, list form and answer, pinned request and answer, driver batch, read side, refusals, host of the batch condition-shape check, private search function), the stored record text and field order, mechanical fields, traces and the removal record kept in the foundation for the modules that remove, declaration records and their three rules, addresses and reserved areas; the lane record with `brief`, `report`, `handed_from` and its journal container inside | M20 parts 4, 5, 6, and 8; D23 THE SET, FOR ANYTHING THAT STATES WHAT IS TRUE NOW, WHAT IS STORED; findings HOW_PIECES, CORRECTIONS, SEPARATION, UNIT_VERBS, THREE_RUNG; the ground reports; the code on main `8dc45b2c`; master check; cross-pass decisions; the four A40 rulings | Section 6, 20 question rows in table form, with the A40 rows for the rhythm container, `rhythm_stamp`, and the lane record, and the foundation's removal record for modules that remove |
| 4 | `hooks.md` | The hook grammar and runner, today's seven point hooks and lifecycle names, the after-wave hook points (`scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`, `close` keeping today's name provisionally, `load-pre`, `load-post`, `load-end`; `stamp` and `refresh` gone), what each hands, the context names, lifecycle names, the docs extension binding before and after, every row's ruling or named choice | M20; A35 merged list part E and ruling entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`; finding `UNIT_VERBS_AS_SETTLED` amended at A39 and A40; the master's check (points one and six, machine form); the human ruling of 2026-12-25 on `scope-in-hand`; the A40 rulings; code on main `8dc45b2c` | Section 6, Q1 to Q10 with the scope point names ruled (`scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`) and only the context pairs and the `close` point name provisional; Q3 answered by the master, Q8 by docs-containers NC18 |
| 5 | `docs-containers.md` | The 25 docs containers (`doc`, `member_source`, `rule`, the 21 list-block entry containers, `repo_version`), common shape, printing a doc (blocks in grammar order, entries by name), declaration records, the docs write path and conversion, addresses kept on every surface and record-name mapping, 26 stored JSON examples as the table 1 view, one declaration record example, and the census | M20; the human's ruling R-ORDER of 2026-12-25 (the docs keep no order of their own); A33 rulings; the docs grammar (`extensions/docs-discipline/.contexture/extensions/modules/docs/scripts/doc.grammar`), `entity.rs`, and the docs module corpus rules; the ground reports; table 1 and table 3 for the shared shape; master check, cross-pass, and the A40 ruling on rhythm records | Section 6, question numbers 1 to 18 with provisional answers and the NC1 to NC21 map (NC2 retired); installer writes and removes the extension's two rhythm records untraced |

## 2. Authority order, the A40 rulings, and the cross-pass decisions

Where a ruling differs from a replay transcript or a draft, the ruling stands. Where a table
row and a ruling differ, the ruling stands. Where two tables differ on a shared spelling, the
deciding source is named in the tables' open questions or in the cross-pass decisions below.
Table 2 is the contract for command and flag spellings; table 3 for the stored form, trace,
removal record, and declaration grammar; table 1 for product container field shapes and
moves; table 4 for hook points and the docs hook block; table 5 for the docs extension's
containers, write path, conversion, and addresses.

The four A40 rulings of 2026-12-25 (the human's ruling carried by the master's word entry
`unit#one-wave-records-and-commands/entry/2026-12-25-the-masters-word-the-names-are-ruled-rhythms-the-acts-that-correct-the-lane-and-two-words`
and the four entries it names in unit `unified-ecosystem`):

- **Rhythms are records** (`2026-12-25-ruling-rhythms-are-records-the-twin-of-todays-with-two-new-commands`).
  Every rhythm of the workspace's and of an extension is a record of the rhythm module's one
  container `rhythm`, beside the units and tied to no unit, one record for each copy so
  today's shadowing stays, the builtin compiled and no record. `ctx rhythm` is the rhythm's
  home with `list`, `show`, `current`, `write`, and `remove`; the unit module loses the
  `rhythm`, `gate`, and `word` acts, the `gate` and `rhythm` containers, the rhythm field on
  a scope and a lane, and the `--gate`, `--yes`, and `--piece` flags. A unit keeps today's
  stamp as its `rhythm_stamp` field, set by the `--rhythm` flag on any act that writes into
  the unit and on lane delegate, checked against the copy in effect, the answer printing the
  next gate, read by `ctx rhythm current`. Gates and the human's yes stay a step's own words
  and the laws, nothing stored. The installer writes and removes an extension's rhythm
  records untraced; migration converts rhythm files and each unit's last stamp.
- **Each kind has its own update and nothing in a unit is removed or looked at**
  (`2026-12-25-ruling-each-kind-has-its-own-update-and-nothing-in-a-unit-is-removed-or-looked-at`).
  `correct`, `looked`, and `remove` as acts on any address go. Each kind has its own update
  under the unit, the scope, the note, the wait, and the finding, saying changed or wrong with
  its why and taking one labelled part, an exact stretch, or text added at the end. Nothing in
  a unit is removed: a note or a wait is let go, a finding is withdrawn, a scope is dropped,
  each with its why, and a note can be let go whatever it is about. Every unit module container
  declares `remove: "never"`; the removal record and its trace stay in the foundation for the
  modules that remove. There is no `looked` field and no corrected-since part of the load; an
  update's answer still lists what refers to the corrected thing.
- **The lane is the twin of today's** (`2026-12-25-ruling-the-lane-is-the-twin-of-todays-a-brief-a-journal-and-a-report-with-three-commands`).
  A lane is one record inside its unit with its `brief`, its `report`, and its `handed_from`,
  and its journal entries records inside it in the `journal` container; nothing else is inside
  it. Its commands are `delegate`, `record`, and `report`; a lane sent out again gets a new
  wait by `ctx unit wait on ... --child=<lane>`. A child uses no scope, plan, note, wait, or
  finding command inside its lane, and a finding it would propose goes into its report for the
  parent to settle in the unit. A lane has no status, no conclude, and no reopen; `--lane`
  leaves every act but load.
- **Two words** (`2026-12-25-ruling-a-unit-is-closed-as-today-and-entry-and-journal-are-the-stored-words-the-names-walked`).
  A unit's ending act is `close`, today's word, and its status is `active` or `closed`, stored
  and shown alike. `entry` (a unit's old entry) and `journal` (a lane's journal) are the
  stored words at today's real addresses, new entries and migrated ones alike.

The two earlier human rulings of 2026-12-25 stand beside them: the `scope-in-hand` hook point,
ruled on all three ways a scope comes in hand, a voice and no veto, handing the unit and the
scope, with the docs extension binding `scope-in-hand` and `load-end` and no longer a scope's
conclusion; and the docs keep no order of their own, no skeleton on the doc record, no
position on any piece, no `final_newline`, blocks printing in grammar order and entries by
name, keyless entries getting a generated id, the docs placing flags and address by place
leaving the docs verbs, and the proof of step four counts of every kind of piece adding up and
every old address answering rather than a byte-equal rebuild.

What A40 takes back from the master's check and the earlier drafts:

- The child's nested containers under its lane (`scope`, `note`, `wait`, `finding` declared a
  second time with the lane as parent), `--lane` on the acts, and the lane flag on records:
  a lane is one record with brief, report, `handed_from`, and journal entries inside it, and
  `--lane` is on `ctx unit load` only.
- The `gate` container and gate facts, the word in advance, `word give` and `word take-back`,
  word fact id `g1`, `--gate`, `--yes`, and `--piece`, and the `ctx unit rhythm`, `ctx unit
  gate`, and `ctx unit word` acts.
- The generic `correct`, `looked`, and `remove` acts, the `looked` field, the corrected-since
  load part, unit removal records, and `ctx unit rhythm` acts on a unit's own rhythm.
- The draft's `end` as the unit's ending act and the `active` and `ended` status words; the
  `gate` container word beside `entry` and `journal`.
- The master's `end` and `gate` smaller answers, `rhythm change` with `--add-step` and
  `--before`, `word give` with `--shapes` and `--takes`, and `remove` taking a note, wait,
  finding, or gate fact; A40 replaces them with `close`, `let go`, `withdraw`, `drop`, and
  `ctx rhythm write` and `ctx rhythm remove`.

Cross-pass decisions that stand and are carried in the tables:

- The stored form is table 3's record grammar, every line value quoted; the JSON-like shapes
  of table 1 section 4 and table 5 section 5 are a view over the same values.
- References are stored as built-in `ref` lines after declared fields; no declared `refs`
  field stands; `ctx unit update` on part `ref_units` only sets a unit's reference units;
  `repos` is set by `ctx unit update` on part `repos` only, the bootstrap alias carrying the
  old repos argument at birth; a note's references are set at `note add` and not changed by
  `note update`; a new journal entry's ref lines are written at birth by `lane record`.
- The trace fingerprint is bare 64 lowercase hex; the trace `scope` is the full record name;
  the caller is one line field `kind:id` omitted when unsaid; the removal record's fields are
  `removed`, `why`, and `at`, kept for the modules that remove (the store's records and the
  docs' entries; no unit container or rhythm writes one).
- The declaration field order is `module`, `parent`, `name`; the third rule is
  `remove: "never"` with no `kinds` list.
- A note's standing at birth is `in_front`; a child's finding is a proposal in its report
  that the parent settles in the unit; an update's `what refers to it` line is omitted when
  nothing refers to it.
- `finding update`'s old and new calls are told apart by their flags: only today's flags
  and `--rhythm`, which passes through the old alias without switching old or new and stamps
  the unit, run the alias; old and new flags together map `--summary` and `--ref` to their
  parts and land as one command of acts joined by `+`, each act one part with changed or
  wrong recorded as `not_said`.
- A lane sent out again gets a new wait by `ctx unit wait on ... --child=<lane>` setting the
  wait's `child` to `unit#<unit>/lane/<lane>` at birth; `child` is never a `wait update` part.
- The load keeps its pages and prints the one rhythm line labeled `rhythm:`, with the none
  line pinned; `--json` stays wherever today's verb has it, and the docs nudge reads the kept
  JSON scopes in hand and parses no printed text; `ctx docs ids` keys only keyless contract
  rules and responsibilities; every docs removal takes a required `--reason=<text>`; the
  installer's rhythm record writes and removals are untraced in this wave; the unit's close
  hook point keeps today's name `close` (provisional).

## 3. Where the contract of each matter lives

- **Flags, usage lines, printed answers, refusals, fills, and the today verb replaced**:
  table 2 `commands.md` (HOW A ROW READS, section 1) and section 3 for every act that writes
  a reference. Each new command's usage line is the form `ctx <module> help --usage` prints.
- **Fields and ways of change, statuses and moves, container words and addresses, stored
  examples, the eight unit containers and the rhythm module's one container**: table 1
  `unit-containers.md` sections 1 to 4.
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
   moves, and the rhythm module's container.
2. **Table 2, `commands.md`**: the commands over those records. A reader reviewing names and
   printed text may read this table first; at A40 the names and stored words are ruled.
3. **Table 3, `door-and-record-form.md`**: the stored form and private door wire behind the
   first two.
4. **Table 4, `hooks.md`**: where modules attach and what each point hands.
5. **Table 5, `docs-containers.md`**: the docs extension over the same common shape.

Each table opens with its own sources and reading key (`unit-containers.md` Sources and
reading key, `commands.md` HOW A ROW READS, `door-and-record-form.md` opening note,
`hooks.md` opening note and sections 1 to 2, `docs-containers.md` Sources and reading key).
Every row cites a ruling, a master answer, or a named choice NC<n> answered by a question.

## 5. The master check's six points and the human rulings

The master's check of 2026-12-25 (unit entry
`2026-12-25-the-masters-check-of-the-five-tables-six-things-off-against-the-design`, master
period A39) found six things off against the design and gave an answer to each, plus smaller
answers. Each answer was the master's own and provisional, taking the place of the
dispatcher's provisional answer on that point, until the human ruled. A40 then took back
several answers; the table states what stands and what was taken back.

| Point | What was off | What the tables carry | Status after A40 | Applied in |
| --- | --- | --- | --- | --- |
| One | The load has no pages | The load keeps its pages as today, `ctx unit load <unit> [<page>]`, a page ending only where its budget ends, the new sections in the draft's order, a lane's load likewise; `load-end` fires after the last page with today's pairs; `load-pre` and `load-post` stay | Stands, provisional | Table 2 (1.6 load), table 4 (section 3, Q3 answered) |
| Two | A child's records sit in the unit's own containers | A child writes inside its lane, the containers `scope`, `note`, `wait`, and `finding` declared a second time with the lane as parent, no lane field, the child naming its lane as the piece it works in on every act | Taken back by A40: a lane is one record with `brief`, `report`, `handed_from`, and journal entries in `journal` inside it; no nested lane containers; `--lane` on load only; the lane acts are `delegate`, `record`, `report` | Tables 1, 2, 3, 4 |
| Three | The aliases invent what nobody said | Every alias runs with what the old verb took; a fact the new act requires and the old verb never took (changed or wrong, a why, a reason) is recorded as `not_said`, never invented and never refused; the new verbs go on requiring it | Stands, provisional | Tables 2, 1 |
| Four | A lane's report was one flag on one line | The report keeps an act of its own on standard input in today's section grammar (a section opening at column 0 as `NAME ::`, one section or the whole), stored as labelled parts; a later change is a correction | Stands in the report act on stdin, rewoven by A40: `ctx unit lane report` writes the whole report, refused when empty or lacking a section the brief names, and its landing closes the parent's wait as arrived; a lane has no conclude and no status | Tables 2 (1.3), 1 (2.8, 3.8), 3 (lane record row) |
| Five | Two flags meant two things each | Plan edits take their scope as the optional operand every scope act takes; `--on` stays on whom on a wait; `--piece=<scope>` or `--piece=unit` on `rhythm take`, `gate close`, `gate skip`, and `word give`; `--scope` stays the brief's steps on `delegate` | The plan operand and `--on` on wait only stand; `--piece` and the rhythm take, gate, and word acts are taken back by A40 | Tables 2, 1 |
| Six | The docs nudge loses its moment | One more hook point, `scope-in-hand`, fired after the write has landed when a scope is begun in hand, turned to, or turned in hand by ctx itself because work landed in it; a voice and no veto with no block word; pairs unit and scope; the docs extension binds `scope-in-hand` and `load-end` and no longer a scope's conclusion | Ruled by the human on 2026-12-25, no longer provisional | Tables 4, 2, 5 |

Smaller master answers, as the tables now carry them: a unit's status is one pair of words
`active` and `closed`, stored and shown alike (ruled by A40, WORDS40); container words are
`entry` for a unit's old entry and `journal` for a lane's journal, with `gate` gone (ruled
by A40); a line ticked twice answers rc 0 saying it is ticked already, and `scope update`
takes a mistaken tick back (`--part=plan --line=<N> --set=unticked`); `rhythm change` adds a
step with `--add-step` and `--before` and word fact id `g1` are taken back by A40 with the
gate and word acts; the unit's search keeps today's spelling, the query first with `--unit`;
`--json` stays wherever today's verb has it, including the kept `ctx unit task list <unit>
--status=progress --json` the docs nudge reads, parsing no printed text; nothing in a unit is
removed, a note or wait is let go, a finding withdrawn, a scope dropped, a unit closed, and a
workspace rhythm taken out of use by `ctx rhythm remove`; the third rule of a declaration is
`remove: "never"` with no `kinds` list; the stored form is table 3's record grammar and the
JSON shapes a view; a keyless entry's record name is a generated id; the door carries whole
records and no granular form, accepted for this wave with the docs keeping their edit engine.

The two earlier human rulings of 2026-12-25:

- **The `scope-in-hand` hook point** (`unit#unified-ecosystem/entry/2026-12-25-ruling-one-more-hook-point-a-scope-comes-in-hand-and-the-docs-reminder-binds-it`;
  recorded here in `2026-12-25-the-masters-word-the-hook-point-for-a-scope-coming-in-hand-is-ruled-by-the-human`).
  The master's sixth point is ruled: `scope-in-hand` fires after the write has landed on all
  three ways a scope comes in hand (begun in hand without a later mark, turned to, or turned
  in hand by ctx itself because work landed in it), a voice and no veto with no block word,
  handing the unit and the scope. The point name spelling is the dispatcher's named choice.
  The docs extension binds that point and `load-end`, and no longer a scope's conclusion.
  `scope-concluded`, `scope-dropped`, `scope-reopened`, `close`, and `load-end` stand beside
  it as ruled; the other five master-check points and the smaller answers not taken back by
  A40 stay provisional.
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
the provisional answer each table holds to. A question the human ruled at A40 names that
ruling and is kept as a ruled note; the remaining ones stand on the provisional answer until
the master or the human answers.

### Table 1, `unit-containers.md` section 5 (question numbers 1 to 39; retired 4, 5, 19, 26, 29, 30, 32, 33; answered notes 14, 18, 20, 34; new 35 to 39)

- Q1 stored field names and the JSON view: stored spelling is lowercase with underscore
  mechanical fields; the A40 ruled words are stored as ruled; table 3 grammar is the stored
  form and section 4 is the view. Q9 `_change` on every write (`not_said` for non-updates).
  Q10 unknown migrated times are null (`_change` `not_said`, `_version` 1). Q18 container
  words and address forms ruled: `unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`,
  and `journal` at today's real addresses with no alias, `scope`, `note`, `wait`, and
  `finding` declared once under the unit, the rhythm module's own container `rhythm` keyed
  `<name>` or `<extension>/<name>`, `gate` gone, old task and other old addresses answering
  as aliases beside the new. Q20 removal record and third rule ruled: `remove: "never"` on
  every unit module container and the rhythm container, the removal record (`removed`, `why`,
  `at`) and its trace staying in the foundation for modules that remove, no `kinds` list.
  Q21 declaration record fields and order (`module`, `parent`, `name`, `description`,
  `minting`, `fields`, `moves`, `remove`, then mechanical). Q31 generated id minting (`n1`,
  `w1`; `entry` and `journal` carry given slugs; the other containers and the rhythm are
  given names). Q34 unit status words `active` and `closed` ruled, stored and shown alike.
- Q2 `reopen` lands `in_hand` on a scope and `active` on a unit, old outcome or reason kept
  stored and unshown. Q3 `description` and `details` are fields; `begin` takes objective,
  criteria, plan, `--ref`, fills `part_of`, and title is born from the name; references are
  built-in `ref` lines. Q11 criteria met is not stored, only shown in the conclude answer.
  Q12 a ticked line answers rc 0, `scope update` takes the tick back, and no separate untick
  act or line removal exists. Q15 a kind's update does not turn a waiting scope in hand,
  except the tick-taking scope update (`--part=plan --line=<N> --set=unticked`, provisional).
  Q25 a waiting scope concluded directly turns and concludes in one write.
- Q8 every act that writes a reference refuses a reference to nothing in the core's own
  decision (master note one lean, provisional; the acts are listed in the row, including
  `lane record` refs at birth and `wait on`'s `child` via `--child` or a handback or delegate).
- Q6 note explicit leaves are stored and natural leaves derived. Q7 old entry text and all
  carried fields never change, including built-in ref lines; only `standing` and `left`
  change with a trace. Q16 wait fields are editable in place with a trace by `wait update`;
  `state` is not a part and `child` never changes; a closed wait keeps its state. Q22
  `puts_right` on the new note and the old note's standing becomes `put_right` in the same
  write. Q23 a closed wait is final; a new need is a new wait. Q24 a `child` field on a wait
  set at birth (handback, delegate, or `--child=<lane>` for a resend), never a `wait update`
  part. Q27 `finding update` on part `digests` amends a finding's digests, and `withdraw`
  leaves the set stored and returns what it digested to the front. Q28 `successor` and
  `withdrawn_why` fields, `said_by` never a part.
- Q13 a lane's `brief` is fixed at birth and rewritten whole by `delegate --replace` on an
  unstarted lane; `report` is a map of labelled section to text written whole on stdin,
  refused when empty or lacking a section the brief names, its landing closing the parent's
  wait as arrived. Q14 child records inside a lane ruled: no nested containers, `--lane` only
  on load, child finding a proposal in its report. Q17 `handed_from` fills from the scope in
  hand, a named scope, or the unit.
- Q35 the unit's `rhythm_stamp` field, its block shape (`name`, `step`, `gate`), the acts
  carrying `--rhythm`, the next-gate answer, `ctx rhythm current`'s one line, and the load's
  `rhythm:` label. Q36 the rhythm container's fields (`name`, `use_when`, `activation`,
  `steps`, `lines`, `origin`, `extension`, `standing`), keys `<name>` and
  `<extension>/<name>`, shadowing, `write` replacing and bringing back an out-of-use copy,
  and `remove` setting `out_of_use` with one trace and no removal record. Q37 the five kind
  updates' parts, forms, answers, referrer omission, closed-unit rule, and old-call mapping
  including `--rhythm` pass-through and old plus new flags landing as acts joined by `+`.
  Q38 no unit module container and no rhythm record writes a removal record. Q39 the
  migration of rhythm files and old unit last stamps, and the installer's untraced rhythm
  record writes and removals.

### Table 2, `commands.md` section 6 (question numbers 1 to 55; retired 8, 13, 24, 25, 29, 32; ruled notes 38, 39; new 40 to 55)

- Names and wording: Q1 the names are ruled at A40 (37 `ctx unit` commands and 5 `ctx
  rhythm` commands, section 1), the flags in section 1 provisional (`--why` required on drop,
  let-go, and withdraw; `--in`; plan scope as optional operand; `--rhythm` optional stamp; no
  `--gate`, `--yes`, `--piece`, `--hands`, `--also`, `--shapes`, or `--takes`; `--replace` on
  delegate; `--said-by`; `--title`; `--later` and `--part-of`; `--puts-right`; `--read-at`;
  `ctx rhythm write` and `remove`; `begin` takes no `--repos`; no `--lane` but load). Q2 keep
  the replay's `there are also these` line. Q3 no short form of a finding. Q15 the four
  stable refusal codes are reused. Q33 an alias recording a fact the old verb never took
  prints `not said`. Q38 unit status words ruled `active` and `closed`. Q39 container words
  ruled `entry` and `journal` with `gate` gone.
- Scope and writes: Q4 only a note, a handback, and an update cross into another unit. Q5 a
  waiting scope's line stays one line and notes about no scope show in `ABOUT NO SCOPE`. Q6
  a finding records the scope it was settled in when one is in hand, `--in` otherwise. Q9 no
  `--from`; `note add` works into an active unit; an update into a closed unit accepts only
  `--wrong`. Q10 first note riding on begin is `--note`. Q11 optional `--ref` on scope begin,
  note add, finding settle and replace, and lane record. Q12 `--read-at` filled by the
  command, optional on `wait arrived`. Q18 `get` accepts the old path form as an alias,
  translating kinds; a rhythm address is read with `ctx rhythm show`. Q22 unit reopen
  requires `--changed` or `--wrong` with a why. Q23 a line ticked twice answers rc 0; `scope
  update` takes the tick back. Q26 `--lane` is an operand of load only, ruled by A40. Q27
  `repos` is set by `ctx unit update` on part `repos` only, the bootstrap alias carrying the
  old repos argument at birth. Q28 plan add and plan tick turn a waiting scope in hand. Q30
  `--said-by` is optional on finding settle and replace. Q34 the old-entry footer is `read
  one of the <N> old entries whole: ctx unit get <address>` and the page budget stays today's.
  Q36 old flags on the list, load, refers, and write aliases map as stated in the row. Q47
  unit and scope update parts and their aliases. Q48 one scope update on a waiting scope does
  not turn it in hand, except the tick-taking update (provisional). Q49 `note update` takes
  `about` only. Q50 `wait update` parts, with `state` and `child` never parts and a closed
  wait still editable with a trace.
- Lanes and rhythms: Q7 the report is the lane's field written whole on stdin, ruled by A40;
  no partial report, no conclude, and a lane has no status, conclude, or reopen. Q14 the
  report's section grammar (`NAME ::`) and refusal when empty or lacking a brief section.
  Q21 a report section name is the brief's name and today's `_N` family syntax survives. Q35
  the lane report act, its answer, the lane record, and the old lane flags; a report written
  again replaces the previous one with a trace without reopening the wait. Q52 the lane
  record fields (`brief`, `report`, `handed_from`), the report's landing on the parent's
  wait, and a resend wait by `ctx unit wait on ... --child=<lane>`. Q31 rhythm copies,
  keying, and shadowing. Q37 `ctx rhythm`'s five commands as the rhythms' home, ruled by
  A40, with `write` and `remove` behavior and refusals. Q40 `ctx rhythm write` and `remove`
  named choices (operand, layout, `in_use` return line, rc 0 on an already out-of-use copy).
  Q41 the unit's `rhythm_stamp` field and which acts carry `--rhythm`. Q42 the rhythm
  container's fields, keying, and standing. Q43 the load's one rhythm line labeled `rhythm:`
  with none line pinned. Q44 `ctx rhythm show`'s generated stamp hint line. Q45 the migration
  of rhythm files and unit last stamps. Q46 the installer's rhythm records written and
  removed untraced. Q51 `finding update`'s old and new flags, with `--rhythm` pass-through
  and old plus new flags landing as acts joined by `+`, each `not_said`.
- Reads, hooks, and removal: Q16 search keeps today's spelling, query first with `--unit`
  (master answer taken). Q17 `--json` stays wherever today's verb has it; no `--json` on the
  other new acts or on `ctx rhythm` (master answer). Q19 `list`, `diagnose`, and `migrate
  --sweep` stay with today's surfaces. Q20 every act in section 3 refuses a reference to
  nothing in the core's own decision (master note one lean, provisional). Q53 nothing in a
  unit is removed; the removal record and trace stay in the foundation for the modules that
  remove. Q54 the wording of `ctx unit stamp`'s gone line. Q55 the close point keeps today's
  name `close` and fires after `ctx unit close` lands; a lane report landing and the
  `--rhythm` flag fire no hook.

### Table 3, `door-and-record-form.md` section 6 (20 question rows)

- The two master-check notes: the home of the batch condition-shape check is recommended at
  the resolver's gate, with the pure check moved from `engine/src/data/cond.rs` into
  `ctx-core` and called by `resolver/gate.rs` on every `store.batch` wire, chosen in step
  four (row 1.9); the private search function `search.query` has no caller named in the table
  and is removed in step four unless the master names a caller (row 1.10).
- Answered by the master's check, the cross-pass, or A40: the stored serialization is table
  3's record grammar and table 1's JSON-like shapes are a view; the trace's fingerprint (bare
  64 lowercase hex), trace scope (full record name), caller (`kind:id` omitted when unsaid),
  and removal record (`removed`, `why`, `at`) are decided; the declaration field order is
  `module`, `parent`, `name` and the third rule is `remove: "never"` with the `kinds` list a
  misreading; references are stored as built-in `ref` lines; the removal record and its trace
  stay in the foundation for the modules that remove, while every unit module container and
  the rhythm container declares `remove: "never"`; the rhythm module's container `rhythm`,
  its declaration `_decl/rhythm`, its fields and keying, the unit's `rhythm_stamp` stored
  block, and the lane record's fields (`brief`, `report`, `handed_from`) with its journal
  container inside are pinned.
- Remaining provisional rows: the wire spelling (`ctx _data record-write`, whole records
  only, one JSON answer line per item, no nested lane container and no lane field); the
  `if-version` omission and words; the reserved areas' words and key layout (`_decl` and
  `_trace`, rhythm module namespace key line `key: <name...>`); the mechanical fields' names,
  spellings, order, and omitted unknown times; the declaration words and move-line grammar
  (the 1.5 scaffold declarations do not amend table 1); whether unchanged references are
  re-walked on an update; the door's read side and dry-run form; the name cap for the trace
  key (records 484 bytes, segments 200 bytes); where an update's changed or wrong and its why
  are stored; the writer of a workspace module's declaration (the ideas declaration by the
  migration before its data; `_decl/rhythm` among ctx's own declarations).

### Table 4, `hooks.md` section 6 (Q1 to Q10)

- Q1 the context pairs the scope points hand: `CTX_UNIT` and `CTX_SCOPE` for `scope-in-hand`,
  `scope-concluded`, `scope-dropped`, and `scope-reopened`; `close` hands `CTX_UNIT` only;
  the point names are ruled (`scope-in-hand` by the human 2026-12-25, the other scope points
  at A40), while the pairs remain the table's named choice; `CTX_ACT` and `CTX_SLUGS` leave.
- Q2 whether the new scope and unit points hand anything beyond the identifiers (provisional:
  no; `scope-in-hand` hands unit and scope only per the human ruling).
- Q3 answered by the master: the five points are what changes, not a closed list; the load
  keeps its pages, `load-end` fires after the last page with today's pairs, and `load-pre`
  and `load-post` stay over the paged load.
- Q4 the `upgrade` hook's environment and returned write list: the name `upgrade` and its
  environment stay as today, with no `CTX_STORAGE_MOVE` token after the wave; the hook hands
  one list of record writes per doc to stdout in the private door's wire form for migrate to
  land with the freeze pass held as a value.
- Q5 the docs extension binds `scope-in-hand` (all three ways a scope comes in hand) and
  `load-end`; the nudge reads the kept JSON scopes in hand (`ctx unit task list <unit>
  --status=progress --json`); whether it binds `scope-dropped` or `scope-reopened` (no,
  provisional) and the scope-selection spelling remain open, no `--scope` flag invented.
- Q6 the docs version is 1.16.0 in both module file and manifest (provisional).
- Q7 the `upgrade` hook's read path under the format-1 gate, through the door's reads while
  migrate holds the freeze (provisional).
- Q8 answered by docs-containers NC18: at format 1 the install hook reads the install
  record's data format behind its manifest's, writes one line saying `ctx migrate` is owed,
  accepts the install without the index query's refusal, every docs command refuses rc 1
  naming `ctx migrate` until migration, and the old-place guard runs only on a converted
  corpus.
- Q9 a lane's report landing fires no hook point (provisional). Q10 the hook point for a
  unit's close keeps today's name `close`, fired after the close lands and its answer prints
  with `CTX_UNIT` only, and a manifest line naming `unit-end` is refused at parse
  (provisional, the master's reading).

### Table 5, `docs-containers.md` section 6 (question numbers 1 to 18)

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
  `--reason=<text>`, landing as the removal item's `why`. Q13 the write-path choices: W1's
  split listing and batched read, W2's codec keeping the edit engine, W7's sha256 from the
  printed doc with no stored fingerprint, and the accepted limit that the private door
  carries whole records only. Q14 the upgrade hook hands one list per doc in the private
  door's wire form to migrate, and the installer writes the extension's two rhythms as
  records of the rhythm module's container keyed `docs-discipline/<name>` untraced and removes
  them on uninstall; the upgrade hook's hand-back stays corpus writes per doc. Q15 the
  install hook at format 1 accepts the install, writes one line saying `ctx migrate` is owed,
  and every docs command refuses rc 1 naming `ctx migrate` until migration; the installer
  writes the two rhythm records untraced and removes them on uninstall, and the install hook
  itself writes no rhythm record. Q16 a non-doc file under the corpus root is kept untouched
  and named by the dry run. Q17 an existing doc whose repo or slug the widened key rule
  refuses keeps its shown fields and takes its record name through the one renaming rule; a
  collision's first plain record keeps the old address. Q18 blocks print in the grammar's
  block order and entries by name (record name ascending); `layers` and `stages` may print
  by their `order` field; a doc prints one closing newline and no field stores it.

## 7. Cross-table divergences resolved

The A40 rework was read against itself by five review lanes
(`review-rework-unit-containers`, `review-rework-commands-a`, `review-rework-commands-b`,
`review-rework-door-table`, `review-rework-hooks-docs`) and two read-only cross-check lanes
(`cross-check-rework-records`, `cross-check-rework-hooks-docs`), all under
`unit#one-wave-records-and-commands/lane/<lane>/report`. Four harden lanes applied every
finding on disjoint files (`harden-rework-unit-containers`, `harden-rework-commands`,
`harden-rework-door-table`, `harden-rework-hooks-docs`). A final read-only lane,
`final-check-rework`, then checked every harden fix and swept stale wording; its six
remaining defects are applied in the commit that carries this README, with the lane
`finish-rework-readme-and-commit`.

Record and command divergences resolved:

- The A40 rework replaced the old vocabulary across the tables: eight unit containers plus
  the rhythm module's `rhythm` container; 37 `ctx unit` and 5 `ctx rhythm` commands; the
  sections 1.1 to 1.7 with 1.4 the rhythm module and 1.5 the five kinds' updates; question
  numbers retired and appended as section 6 states; no `ctx unit rhythm`, `gate`, `word`,
  `correct`, `looked`, `remove`, or `end` rows; no `--lane` on any act but load; no `looked`
  field; no unit removal record.
- The lane field is `handed_from` in tables 1, 2, and 3 (never a `part_of` field; the
  `--part-of` flag keeps its spelling); a lane sent out again waits by `ctx unit wait on ...
  --child=<lane>` setting `child` at birth to `unit#<unit>/lane/<lane>`, across `wait on`,
  `lane report`, `delegate`, section 3, and Q52.
- Update answers print `what refers to it: <addresses>` and omit the line when nothing
  refers to it, across the five kind update rows and Q37 (and the pinned examples).
- The five kind updates, Q37, commands 1.5, and section 2.1 agree: `finding update`'s old
  and new flags land as acts joined by `+`, each with `not_said`, and `--rhythm` is not a new
  flag and passes through the old alias without switching old or new, stamping the unit (and
  the `finding update` row carries the same one-line pass-through).
- The `ref` row says in place with a trace for unit, scope, and finding; set at `note add`
  and not changed by `note update`; never changed on entry and journal, old lines carried at
  migration and a new journal entry's ref lines written at birth by `lane record`. Q8's
  reference-writing list matches commands section 3, including `lane record` and the child
  set at birth on `wait on`, delegate, or handback.
- A waiting scope turns in hand only on the unticked plan line update (`scope update
  --part=plan --line=<N> --set=unticked`, provisional); a `--set=ticked` update and every
  other scope update leave it waiting, across tables 1 and 2.
- `scope drop` refusal wording is split into an open wait (let it arrive or let it go first)
  and open parts (conclude or drop each first); `close` refusing open waits says let each
  arrive or let it go; the closed-unit refusals of `scope update`, `wait arrived`, and
  `wait let-go` are aligned; section 3 no longer duplicates `close` or `scope reopen`.
- `ctx unit check` mentions no `kinds` list; Q53 says no ideas removal (door 4.4
  `remove: "never"`); the load prints the one rhythm line labeled `rhythm:` with the none
  line pinned; `turn-to` names the waiting scope operand; delegate `--rhythm` stamps the
  unit and writes the brief's rhythm line; `rhythm write` shows 10 steps, includes
  `in_use` in its from column, and adds the back-in-use line for an out-of-use copy;
  `rhythm show` pins the builtin authoring example and hint; malformed rhythm records are
  refused at write and counted by migration; `rhythm list` names the check for malformed
  records.
- Table 1's 4.10 fingerprint is marked illustrative and points to table 3 section 3.4's
  exact pinned trace; section 2.3 cross-references 2.8 and 2.9; the record lane move fills
  `group`; pointed updates use "the kind's updates"; section 4's opening cites table 3
  section 2.1; Q36 says "master's readings"; section 2 intro notes that 2.6 (gate container)
  and 2.10 (unit module's rhythm container) are retired with numbers kept for cross-references.
- Table 3's opening note names the successful removal examples of 1.5, 1.6, 1.7, and 3.4 and
  the removed-name example 1.8 as store module records, while 1.8's never-removed example is
  a `unit/note`; 1.5 and section 6 separate the unit/scope and unit/note declarations from
  the store declarations; the declaration question names the rhythm declaration pinned in
  table 1 section 4.13 as following this grammar.
- Table 3 line 1.1 now names the lane's fields `brief`, `report`, and `handed_from` and adds
  a `wait child` row: a wait's `child` is set at birth by `ctx unit wait on ... --child=<lane>`
  for a lane sent out again, or by the same write of delegate or a handback, to
  `unit#<unit>/lane/<lane>`, and is never a `wait update` part.

Hooks and docs divergences resolved:

- The scope point names `scope-in-hand`, `scope-concluded`, `scope-dropped`, and
  `scope-reopened` are ruled, not open named choices; only the context pairs and the `close`
  point name remain provisional; the `scope-landing` alternative is deleted; hooks Q5 cites
  commands section 2.1's `ctx unit task list` row and question 17; the scope-in-hand firing
  list adds the tick-taking scope update; a `block` word on `scope-in-hand` is refused at
  parse and pinned; the installer's untraced rhythm writes are not listed as a named choice;
  the provisional scope of the smaller master answers is limited to what A40 did not take
  back.
- Table 5's Q1 limits `ctx docs ids` to keyless contract rules and responsibilities, with
  other keyless entries keeping generated ids; the rhythm module's `rhythm` container is
  noted as table 1 section 2.11, not a docs container; Q14 and Q15 add the installer's two
  untraced rhythm records and their removal; the 25 docs containers stay unchanged.
- Commands 2.3's docs rows follow R-ORDER: `ctx docs read` prints the doc and its printed-doc
  hash; `ctx docs get` renders the header and blocks in grammar order with entries by name
  from records; `ctx docs new` creates a header only and carries no placing flags; removal
  verbs require `--reason=<text>`; the format-1 gate note says every docs verb refuses rc 1
  naming `ctx migrate` before migration; the new refusals are listed; the docs nudge read
  is the kept `ctx unit task list <unit> --status=progress --json`.
- The hooks and docs tables agree on the five-point hook line block (`scope-in-hand`,
  `load-end`, `install`, `uninstall`, `upgrade`, `# data-format: 2`, `# version: 1.16.0`),
  table 4 section 4 as the single home; the upgrade hook's hand-back is one list per doc in
  the private door's wire form; the install hook at format 1 takes docs-containers NC18 and
  hooks Q8 is marked answered; the docs nudge binds `scope-in-hand` and `load-end`.

The six defects of the final consistency check, applied before this README's counts:

1. `commands.md` `ctx unit scope drop` refusal split into the open wait form (let it arrive
   or let it go first) and the open part form (conclude or drop each first).
2. `unit-containers.md` ref row states in place with a trace for unit, scope, and finding;
   set at `note add` and not changed by `note update`; never changed on entry and journal,
   with old lines carried at migration and new journal ref lines written at birth by
   `lane record`.
3. `unit-containers.md` Q37 mixed-flag rule carries the `--rhythm` pass-through and old plus
   new flags landing as one command of acts joined by `+` with `not_said`, and the
   `finding update` row carries the same one-line `--rhythm` pass-through.
4. `unit-containers.md` the five kind update rows and Q37 state that `what refers to it:
   <addresses>` is omitted when nothing refers to it.
5. `unit-containers.md` section 2 intro adds the sentence retiring section numbers 2.6 (the
   gate container) and 2.10 (the unit module's rhythm container) with numbers kept for
   cross-references.
6. `door-and-record-form.md` line 20 names the lane's fields `brief`, `report`, and
   `handed_from`, and adds the `wait child` row for `--child=<lane>` set at birth to
   `unit#<unit>/lane/<lane>` and never a `wait update` part.

## 8. Counts and sha256 of the five table files

Computed after the six fixes were applied and this README was written, then recomputed after
step four's core harden edit to `door-and-record-form.md` (commit `609385de`: `RESERVED` empty,
declared `ref` split from built-in ref lines, list `ref` refused), step five's family-one harden
edit to `unit-containers.md` (declaration examples brought to the landed grammar), and step five's
final touch-up edits to `commands.md` and `door-and-record-form.md` (hardened printed lines,
reserved-key suffix rule at the gate); the other two table files were not edited.

| File | Lines | Bytes | sha256 |
| --- | --- | --- | --- |
| `unit-containers.md` | 856 | 134,972 | `07bd78d2ffac917f26f7fc0a585710074e3b80d11f3b41b5f1a637653792a51d` |
| `commands.md` | 1,820 | 290,454 | `ed29bf0a324826360edabf9d1c46c5fdd58c8e81c941ba2d26ea3718eaf2b955` |
| `door-and-record-form.md` | 551 | 112,127 | `d95b7dffc3786fc6fac94809f54fef76c04432afea5e832d1a973a503353cd7d` |
| `hooks.md` | 627 | 73,127 | `82fa81ca6c87ff58a8f7d1fea0e9de53a2071e840b31e95f036a0ed7572727a7` |
| `docs-containers.md` | 1,775 | 139,199 | `9814aeeac00a9f5ac2143a39c5f65ed552c509dd8a8d771b86873d4b034492b0` |
| **Total (five tables)** | **5,629** | **749,879** | |

This README is committed with the five tables in one commit; its own counts and sha256 are
in the lane report.

Checks run after the six fixes: JSON blocks parse in table 1 (16 of 16) and table 5 (26 of
26); em dash, en dash, and spaced-hyphen punctuation scans are zero in all six files; the
command census is 37 `ctx unit` and 5 `ctx rhythm` command headings (42 usage rows); the door
table's 16 fenced blocks hold and all 6 claimed sha256 values recompute and match over the
exact bytes or their reconstruction.
