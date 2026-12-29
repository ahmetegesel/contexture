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

STATE :: the names are ruled at A40; STOP ONE was a notice, not a gate (the stops are notices,
and the work went on with the open questions recorded). All five tables are reworked to the
human's four A40 rulings of 2026-12-25, independently reviewed by seven read-only lanes (five
table reviews and two cross-checks), hardened by four harden lanes, brought through the
cross-table pass, and checked by a final read-only consistency lane whose six remaining defects
are applied before this README's counts were taken. The two earlier human rulings of 2026-12-25
(the `scope-in-hand` hook point and the docs keeping no order of their own) stand as ruled. On
2026-12-26 the tables are synced to the master's check of steps three to five, the four
2026-12-26 rulings (RULED26, entry `2026-12-26-event-1798287785`), and step six's mechanics
(branch commits `946c6a48`, `98a938ab`, `7e0def05`, `11e1e56b`, `725c5cfe`, `e584dd9e`, and
`2186bb8a`): the `original` field on the migrated records and all 25 docs containers, stored
fields `status` and `left_why` with the rhythm record's `status` and key-derived origin and
extension, the declaration's third word `remove: "free"` beside `never` with absence retired,
reopened scope waiting, scope update on concluded or dropped scopes, unit close requiring its
outcome and reopen optional, lane report accepting sections beyond the brief, rhythm current's
completed and stale lines, the record alias flags, an optional declared `ref` refused, docs
conversion passing over failing docs and naming issues with post-migration commands, the
format 1 gate, fresh init at format 2, and migrate's order and failure cases. The master's
remaining check points not ruled otherwise stay provisional.

## 1. The five tables at a glance

| Table | File | What it holds | Authority and sources | Open questions |
| --- | --- | --- | --- | --- |
| 1 | `unit-containers.md` | The eight unit module containers (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, `journal`) and the rhythm module's one container `rhythm`; mechanical and cross-cutting fields; the `original` block on the migrated records, stored names `status` and `left_why`, the rhythm record's `status` with key-derived origin and extension; reserved-area records (trace, removal record for modules that remove, declaration); status moves; stored examples as the table 1 view (4.1 to 4.13); the census | M20 (master detail `store#detail/unified-ecosystem--build-the-record-as-pieces--20`) parts 3 to 10; D23 (draft `store#detail/unified-ecosystem--settle-what-is-live-and-how-is-digested--23`, parts THE NAMES, THE SET, WHAT IS STORED, READS, KEPT FOR COMPATIBILITY); the rulings in unit `unified-ecosystem` findings; the A35 merged list parts A to O; the four A40 rulings of 2026-12-25; table 3 for reserved-area and stored-form names; master check; cross-pass decisions | Section 5, question numbers 1 to 39 with retired 4, 5, 19, 26, 29, 30, 32, 33, answered notes 14, 18, 20, 34, and new 35 to 39; NC1 to NC42 with retired ones named |
| 2 | `commands.md` | INDEX, HOW A ROW READS, 1 THE NEW COMMANDS (1.1 the unit and a scope, 1.2 notes, waits, findings, 1.3 the lane, 1.4 the rhythm module, 1.5 the five kinds' updates, 1.6 reads, 1.7 kept reads and tools), 2 TODAY VERBS, 3 REFERENCE-WRITING ACTS, 4 WHAT THE RULINGS CHANGED FROM THE REPLAY, 5 SELF-CHECK, 6 OPEN QUESTIONS, 7 KEPT ITEMS, DRIFTS, LIMITS; 37 `ctx unit` commands and 5 `ctx rhythm` commands (42 usage rows in all) | D23 draft of the verbs; M20; the findings named in the sources; the replay report of lane `replay-the-scenarios-on-the-draft-of-a35`; the help mechanism at main `8dc45b2c`; today's `ctx help --all` and module help tables; the A40 rulings and both earlier human rulings of 2026-12-25 | Section 6, question numbers 1 to 55 with retired 8, 13, 24, 25, 29, 32, ruled notes 38 and 39, and new 40 to 55 |
| 3 | `door-and-record-form.md` | The private door wire (request list, shared logic fills, checks, traces and builds, conditions on versions, list form and answer, pinned request and answer, driver batch, read side, refusals, host of the batch condition-shape check, private search function), the stored record text and field order, mechanical fields, traces and the removal record kept in the foundation for the modules that remove, declaration records and their removal rule (`never`, `free`, or absent retired) and carried `owner`/`state`/`original` lines, addresses and reserved areas; the lane record with `brief`, `report`, `handed_from` and its journal container inside | M20 parts 4, 5, 6, and 8; D23 THE SET, FOR ANYTHING THAT STATES WHAT IS TRUE NOW, WHAT IS STORED; findings HOW_PIECES, CORRECTIONS, SEPARATION, UNIT_VERBS, THREE_RUNG; the ground reports; the code on main `8dc45b2c`; master check; cross-pass decisions; the four A40 rulings | Section 6, 20 question rows in table form, with the A40 rows for the rhythm container, `rhythm_stamp`, and the lane record, and the foundation's removal record for modules that remove |
| 4 | `hooks.md` | The hook grammar and runner, today's seven point hooks and lifecycle names, the after-wave hook points (`scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`, `close` keeping today's name provisionally, `load-pre`, `load-post`, `load-end`; `stamp` and `refresh` gone), what each hands, the context names, lifecycle names, the docs extension binding before and after, every row's ruling or named choice | M20; A35 merged list part E and ruling entry `2026-12-23-ruling-the-merged-list-settled-and-no-writer-kept-on-a-record-yet`; finding `UNIT_VERBS_AS_SETTLED` amended at A39 and A40; the master's check (points one and six, machine form); the human ruling of 2026-12-25 on `scope-in-hand`; the A40 rulings; code on main `8dc45b2c` | Section 6, Q1 to Q10 with the scope point names ruled (`scope-in-hand`, `scope-concluded`, `scope-dropped`, `scope-reopened`) and only the context pairs and the `close` point name provisional; Q3 answered by the master, Q8 by docs-containers NC18 |
| 5 | `docs-containers.md` | The 25 docs containers (`doc`, `member_source`, `rule`, the 21 list-block entry containers, `repo_version`), common shape, printing a doc (blocks in grammar order, entries by name), declaration records, the docs write path and conversion (passing over failing docs and naming each piece with its post-migration fix, the dry-run preview and audit naming the same), addresses kept on every surface and record-name mapping (a colliding old entry address resolved by its shown key field), 26 stored JSON examples as the table 1 view, one declaration record example, and the census | M20; the human's ruling R-ORDER of 2026-12-25 (the docs keep no order of their own); A33 rulings; the docs grammar (`extensions/docs-discipline/.contexture/extensions/modules/docs/scripts/doc.grammar`), `entity.rs`, and the docs module corpus rules; the ground reports; table 1 and table 3 for the shared shape; master check, cross-pass, and the A40 ruling on rhythm records | Section 6, question numbers 1 to 18 with provisional answers and the NC1 to NC21 map (NC2 retired); 24 containers declare `remove: "free"` and `pitfalls` stays retired, every container carries `original`; installer writes and removes the extension's two rhythm records untraced |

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
  modules that remove. The 2026-12-26 ruling adds the third word `remove: "free"` beside
  `never`: absence stays retired, `free` lets a removed name be written again at the version
  after its last one with the removal record given way in the same write and older traces
  kept, and the docs extension declares `free` on 24 containers with `pitfalls` retired. There
  is no `looked` field and no corrected-since part of the load; an update's answer still lists
  what refers to the corrected thing.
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
  stored words at today's real addresses, new entries and migrated ones alike. The 2026-12-26
  ruling renames the status field to `status` on note, entry, rhythm, and wait, renames `left`
  to `left_why` on note and entry (`left` staying the old entry status word alone), removes
  `origin` and `extension` from the rhythm record (derived from its key `<name>` or
  `<extension>/<name>`), and keeps `--child` on `ctx unit wait on` (ruled 2026-12-26, not
  A40's own words).

The two earlier human rulings of 2026-12-25 stand beside them: the `scope-in-hand` hook point,
ruled on all three ways a scope comes in hand, a voice and no veto, handing the unit and the
scope, with the docs extension binding `scope-in-hand` and `load-end` and no longer a scope's
conclusion; and the docs keep no order of their own, no skeleton on the doc record, no
position on any piece, no `final_newline`, blocks printing in grammar order and entries by
name, keyless entries getting a generated id, the docs placing flags and address by place
leaving the docs verbs, and the proof of step four counts of every kind of piece adding up and
every old address answering rather than a byte-equal rebuild.

The four 2026-12-26 rulings (RULED26, entry `2026-12-26-event-1798287785`) and the master's
check of steps three to five taken on 2026-12-26 stand in the tables as follows:

- **A doc that does not fit passes conversion and is named**: the migration never stops for a
  failing doc; a duplicate block name merges to one block with both entries, a duplicate key
  or id takes the lowest free counter with the first plain and the rename listed, a missing
  required field or outside-set value or wrong shape lands with what it holds, a header repo
  unlike its address keeps the address, an unknown grammar field or block is kept as
  `original`, and a non-doc file is left in place and named; dry-run preview and `ctx docs
  audit` name each piece with what is off and the post-migration docs command, and no fix
  line says edit the old doc.
- **A removed name is free when its container declares `remove: "free"`**: the declaration's
  third rule is `remove`: `never` (never removed), `free` (removed and free again), or absent
  (removed and retired); the shared write plan checks it in the one place every write passes;
  docs 24 containers declare `free` and `pitfalls` stays retired; store retired ids carried by
  migration stay untouched.
- **The added stored words with three changes**: `status` on note, entry, rhythm, and wait;
  `left_why` on note and entry; rhythm `origin` and `extension` removed, derived from the key;
  `lines`, `in_use`, `out_of_use`, `handed_from`, and `child` stand.
- **`--child` stays on `ctx unit wait on`**: a parent wait may name a lane setting `child`, the
  flag ruled 2026-12-26; no child command carries a lane name beyond its own three; question 52
  answered as built.
- **Master check answers carried**: `original` optional block never on `unit`, `scope`,
  `finding`, `entry`, `lane`, `journal`, and all 25 docs containers; stored pointers stay as
  written and reads resolve old task, recipe, and recipe-section addresses; a waiting scope
  concluded tells `scope-concluded` alone and `scope-in-hand` fires only on begin in hand,
  turn-to, or ctx turning a waiting scope in hand for work going on; close requires its
  outcome with no alias and reopen's reason is optional recorded `not_said`; scope update takes
  parts on concluded or dropped scopes without reopening; lane report keeps sections beyond
  the brief and preamble under `REPORT`, refusing only an empty body or a missing or empty
  brief-named section; rhythm current keeps today's completed and stale lines; the record
  alias accepts `--thread=none`, `--group`, and `--slug` not carried in one line and refuses
  `--thread` non-none, `--closes`, `--supersedes`, and `--knowledge` naming the new act; an
  optional declared `ref` is refused beside a list ref; migrated data records omit unknown
  `_born` and `_changed` from stored bytes (null in the view alone, `_change` `not_said`,
  `_version` 1) and declarations are born at migration; docs old entry addresses resolve by
  their shown key field with the repo; a reopened scope lands waiting; TO GO removed (unit
  update `refs` part, finding `title`, brief scope reference check, new journal `group`,
  `rhythm#` get surface, reopen-reason example in ideas) and TO STAY kept (`load --json`, the
  tick-back turning a waiting scope in hand).
- **Step six mechanics**: the format 1 gate refuses every other command with `ctx: this
  workspace is at record format 1; run ctx migrate to move it to format 2 first
  (ERR_INVALID_TRANSITION)` and admits only `ctx migrate`, `extension install`, `extension
  update <ext>`, `extension list`, `extension catalog add`, `extension catalog update`,
  `extension catalog list`, `--version`, every help form (a bare listed module word printing
  its help included), and the private hook reads (`ctx _data root` under
  `CTX_HOOK_POINT=install`, and `root`, `get`, `list`, `scan`, `search` under
  `CTX_HOOK_POINT=upgrade` while the freeze is held); fresh init writes format
  2 with the rhythm module data and the unit and rhythm declarations seeded untraced; migrate
  runs `records-2`, `extension-data-format`, `record-format`, `records-cleanup`, holding the
  freeze through the hook landing and leaving `record.format: 1` on a refused landing so a
  rerun resumes; at record format 2 an old document whose record stands (a unit's old documents
  beside the unit record, and a store `containers/<name>` declaration beside its `_decl/<name>`
  record) is a leftover, never a source: the dry run and the run name each `old document <unit
  or key>: its record stands; it is not a source; left in place` and every record, version, and
  trace stays byte equal; cleanup removes an old document or old rhythm file only where that
  run's backup holds it byte equal and leaves and names the rest (`records-cleanup: left old
  document <key> in place: its record stands and the backup holds no byte-equal copy`); unit
  reads answer over a cleanup-owed drawer while a direct old document address refuses naming
  `ctx migrate`; a rerun refused at the storage freeze prints the resolver's own reason and
  says to run `ctx migrate` again; its dry-run preview runs each upgrade hook in a scratch copy
  under `.contexture/tmp/migrate-preview-<pid>-<module>` with `CTX_MIGRATE_DRY_RUN=1`, relaying
  issues on stderr; the eight failure cases are pinned on copies, with the killed-after-switch
  run worked on and run again with stamps and with none, and old documents brought back beside
  standing records, pinned by the round five task 2 cases.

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
- The declaration field order is `module`, `parent`, `name`; the third rule is the removal
  line `remove` with `never`, `free`, or absent retired, with no `kinds` list; a declaration
  also carries the old `owner`, `state`, and `original` lines where it had them.
- A note's status at birth is `in_front`; a child's finding is a proposal in its report
  that the parent settles in the unit; an update's `what refers to it` line is omitted when
  nothing refers to it. `unit update` has no `refs` part (MASTER check 15); a finding has no
  `title` field or `--title` flag; brief scope steps are free text; a new journal entry
  carries no `group`; `rhythm#<name>` is read by `ctx rhythm show`, not `ctx unit get`.
- `finding update`'s old and new calls are told apart by their flags: only today's flags
  and `--rhythm`, which passes through the old alias without switching old or new and stamps
  the unit, run the alias; old and new flags together map `--summary` and `--ref` to their
  parts and land in one write, each act one part with changed or
  wrong recorded as `not_said`.
- A lane sent out again gets a new wait by `ctx unit wait on ... --child=<lane>` setting the
  wait's `child` to `unit#<unit>/lane/<lane>` at birth (`--child` ruled 2026-12-26, RULED26
  ruling four, not A40's own words); `child` is never a `wait update` part. An old lane address
  ending in `recipe` answers with the lane's brief (the corrective notice; MASTER check 17).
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
  `# data-format: 2`, `# version: 1.16.1`).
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
| Three | The aliases invent what nobody said | Plain aliases work with what the old verb took; an old flag an alias cannot carry refuses by name, naming the act that takes it instead; a fact the new act requires and the old verb never took (changed or wrong, a why, a reason) is recorded as `not_said`, never invented; the new verbs go on requiring it | Stands, provisional | Tables 2, 1 |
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
workspace rhythm taken out of use by `ctx rhythm remove`; the removal rule of a declaration is the line
`remove`: `"never"`, `"free"`, or absent retired, with no `kinds` list (RULED26 ruling two); the stored form is table 3's record grammar and the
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

Every table's question section is the full text; the short answers below name the state each
table holds to after the 2026-12-26 sync. A question the human or the master answered names
that answer; the remaining ones stand on the provisional answer.

### Table 1, `unit-containers.md` section 5 (question numbers 1 to 39; retired 4, 5, 19, 26, 29, 30, 32, 33; answered notes 14, 18, 20, 34; new 35 to 39)

- Q1 stored field names and the JSON view: stored spelling is lowercase with underscore
  mechanical fields; the A40 ruled words and the 2026-12-26 stored names (`status`,
  `left_why`, no rhythm `origin`/`extension`) are stored as ruled; table 3 grammar is the
  stored form and section 4 is the view. Q9 `_change` on every write (`not_said` for
  non-updates). Q10 a migrated data record omits unknown `_born` and `_changed` from stored
  bytes (null in the view alone), `_change` `not_said`, `_version` 1; a declaration is born at
  migration. Q18 container words and addresses ruled: `unit`, `scope`, `note`, `wait`,
  `finding`, `entry`, `lane`, and `journal` at today's real addresses with no alias, the
  rhythm module's own container `rhythm` keyed `<name>` or `<extension>/<name>`, `gate` gone,
  old addresses answering. Q20 removal rule: `remove: "never"` on every unit module container
  and the rhythm container, `remove: "free"` on 24 docs containers with `pitfalls` retired
  (absence retired), the removal record and trace in the foundation for modules that remove,
  no `kinds` list. Q21 declaration record fields and order (`module`, `parent`, `name`,
  `description`, `minting`, `fields`, `moves`, `remove`, then mechanical), with carried
  `owner`, `state`, and `original` lines where an old declaration had them. Q31 generated id
  minting (`n1`, `w1`; `entry` and `journal` carry given slugs). Q34 unit status words
  `active` and `closed` ruled, stored and shown alike.
- Q2 a reopened scope lands `waiting` (MCHECK answer sixteen), ctx turning it in hand when
  work lands in it; a reopened unit lands `active`; old outcome or reason kept stored and
  unshown. Q3 `description` and `details` are fields; `begin` takes objective, criteria, plan,
  `--ref`, fills `part_of`, title born from the name; references are built-in `ref` lines. Q11
  criteria met is not stored, only shown in the conclude answer. Q12 a ticked line answers rc
  0, `scope update` takes the tick back, no separate untick act or line removal. Q15 a kind's
  update does not turn a waiting scope in hand except the tick-taking scope update
  (provisional); a concluded or dropped scope takes the same parts without reopening (MCHECK
  answer six). Q25 a waiting scope concluded directly writes once and does not turn in hand;
  it tells `scope-concluded` alone (MCHECK answer four).
- Q8 every act that writes a reference refuses a reference to nothing in the core's own
  decision (provisional; acts listed in the row, brief scope steps free text not references by
  MASTER check 15).
- Q6 explicit leaves stored, natural leaves derived. Q7 old entry text and carried fields never
  change; only `status` and `left_why` change with a trace. Q16 wait fields editable by `wait
  update`; `status` is not a part and `child` never changes; a closed wait keeps its status.
  Q22 `puts_right` on the new note and the old note's `status` becomes `put_right` in the same
  write. Q23 a closed wait is final. Q24 `child` set at birth (handback, delegate, or
  `--child=<lane>`, ruled 2026-12-26), never a `wait update` part (MCHECK answer fifteen
  removed a `group` on a new journal entry, kept on a migrated one). Q27 `finding update` on
  `digests` amends, `withdraw` leaves the set stored and returns what it digested to the
  front. Q28 `successor` and `withdrawn_why` fields, `said_by` never a part.
- Q13 a lane's `brief` is fixed at birth and rewritten whole by `delegate --replace` on an
  unstarted lane; `report` is a map of labelled section to text written whole on stdin,
  refused when empty or lacking a section the brief names, sections beyond the brief kept,
  preamble under `REPORT` (`BODY` on collision), its landing closing the parent's wait as
  arrived; an old lane address ending in `recipe` answers with the brief (MASTER check 17).
  Q14 child records inside a lane ruled: no nested containers, `--lane` only on load. Q17
  `handed_from` fills from the scope in hand, a named scope, or the unit.
- Q35 the unit's `rhythm_stamp` field, its block shape (`name`, `step`, `gate`), the acts
  carrying `--rhythm`, the next-gate answer, `ctx rhythm current`'s in-force, completed,
  stale, and none lines (MCHECK answer eight), and the load's `rhythm:` label. Q36 the rhythm
  container's fields (`name`, `use_when`, `activation`, `steps`, `lines`, `status`; `origin`
  and `extension` derived from the key by RULED26 ruling three), keys `<name>` and
  `<extension>/<name>`, shadowing, `write` replacing and bringing back an out-of-use copy,
  `remove` setting `out_of_use` with one trace and no removal record. Q37 the five kind
  updates' parts (unit update without `refs`; finding update without `title`), forms,
  answers, referrer omission, closed-unit only wrong (CORR verdict 11, not provisional),
  concluded and dropped scope update, and old-call mapping including `--rhythm` pass-through
  and old plus new flags landing in one write. Q38 no unit module container and no
  rhythm record writes a removal record. Q39 the migration of rhythm files (a no-rhythm file
  left in place, named by the dry run, never removed by cleanup) and old unit last stamps,
  and the installer's untraced rhythm record writes and removals around the declaration
  rules, its accepted limit.

### Table 2, `commands.md` section 6 (question numbers 1 to 55; retired 8, 13, 24, 25, 29, 32; ruled notes 38, 39; new 40 to 55)

- Names and wording: Q1 the command names are ruled at A40 and the stored words amended on
  2026-12-26; the flags are this table's own named choices (MASTER check 17: the names are
  ruled, the flags are the tables' own). Q2 keep the replay's `there are also these` line. Q3
  no short form of a finding. Q15 the four stable refusal codes are reused. Q33 aliases
  recording a fact the old verb never took print `not said`; close has no alias and requires
  its outcome whoever calls it (MCHECK answer five). Q38 unit status words `active` and
  `closed`. Q39 container words `entry` and `journal` with `gate` gone.
- Scope and writes: Q4 only a note, a handback, and an update cross into another unit. Q5
  answered by the ruling of 2026-12-28: a waiting scope's line prints its objective always,
  then `; next: <its first unticked plan line>` when one stands unticked, then `; 1 note` or
  `; N notes` when notes in front are about it; old entries never count and notes about no
  scope show in `ABOUT NO SCOPE`. Round four task 2 adds: an in-hand scope prints its
  references as one `refs:` line last after its notes and a standing finding prints its
  references after its `said by` line, never what a finding digested, with the viewed unit's
  own addresses shortened as `~/` under the legend line that follows `WRITE SCOPE` on every
  page while the refs form and `--json` keep full addresses. Q6 finding's
  scope. Q9 no `--from`; into a closed unit only `--wrong` (CORR verdict 11, not
  provisional). Q10 first note is `--note`. Q11 optional `--ref` on scope begin, note add,
  finding settle and replace, lane record. Q12 `--read-at` filled by the command, optional on
  `wait arrived`. Q18 `get` accepts the old path form; `rhythm#<name>` is read by `ctx rhythm
  show`, not `ctx unit get`. Q22 unit reopen's reason is optional and recorded `not_said`
  when absent (MCHECK answer five); a scope reopen requires `--changed` or `--wrong` and
  lands waiting (MCHECK answer sixteen). Q23 a line ticked twice answers rc 0; `scope update`
  takes the tick back. Q26 `--lane` only on load. Q27 `repos` set by `unit update` part
  `repos` only, the bootstrap alias carrying the old repos argument at birth; MASTER check 15
  removed the `refs` part from `unit update` (`ref_units` stays), correcting the earlier
  credit to a ruling that did not name it. Q28 plan add and plan tick turn a waiting scope in
  hand. Q30 `--said-by` optional. Q34 old-entry footer and page budget kept. Q36 old flags on
  aliases map as the rows state, including the record alias's `--thread=none`, `--group`,
  `--slug` accepted and not carried in one line and its refusals for `--thread` non-none,
  `--closes`, `--supersedes`, `--knowledge` (MCHECK answer nine). Q47 unit and scope update
  parts (unit update without `refs`). Q48 one scope update on a waiting scope does not turn it
  in hand, except the tick-taking update (provisional); concluded and dropped scopes take
  the same parts without reopening. Q49 `note update` takes `about` only. Q50 `wait update`
  parts, `status` and `child` never parts.
- Lanes and rhythms: Q7 the report is the lane's field written whole on stdin. Q14 the
  report's section grammar and its refusals (empty body, missing or empty brief section);
  sections beyond the brief kept, preamble under `REPORT`, no unknown-section or bad-head
  refusal (MCHECK answer seven). Q21 a report section name is the brief's name and the `_N`
  family syntax survives. Q35 the lane report act, its answer, the lane record, old lane
  flags. Q52 the lane record fields (`brief`, `report`, `handed_from`), the report's landing,
  and a resend wait by `ctx unit wait on ... --child=<lane>`, ruled 2026-12-26 (RULED26
  ruling four; not A40's own words); an old lane `recipe` address answers with the brief. Q31
  rhythm copies and shadowing. Q37 `ctx rhythm`'s five commands as the rhythms' home. Q40
  `ctx rhythm write` and `remove` named choices. Q41 the unit's `rhythm_stamp` and the acts
  carrying `--rhythm`. Q42 the rhythm container's fields with `status` and key-derived
  origin and extension. Q43 the load's one rhythm line labeled `rhythm:`. Q44 `ctx rhythm
  show`'s stamp hint line. Q45 the migration of rhythm files and unit last stamps (a
  no-rhythm file left named, never cleaned up). Q46 the installer's rhythm records written
  untraced. Q51 `finding update`'s old and new flags, `--rhythm` pass-through, old and new flags landing in one write.
- Reads, hooks, and removal: Q16 search keeps the query first with `--unit`. Q17 `--json`
  stays wherever today's verb has it, the docs nudge reading the kept JSON scopes in hand.
  Q19 `list`, `diagnose`, and `migrate --sweep` stay. Q20 every act in section 3 refuses a
  reference to nothing in the core's own decision (provisional). Q53 nothing in a unit is
  removed; the removal rule has `never`, `free`, or absent retired; the removal record and
  trace stay in the foundation for the modules that remove. Q54 `ctx unit stamp`'s gone line.
  Q55 the close point keeps today's name `close`; a lane report landing and `--rhythm` fire
  no hook.

### Table 3, `door-and-record-form.md` section 6 (20 question rows)

- The two master-check notes: the condition-shape check moved into `ctx-core` and called at
  the resolver gate on every `store.batch` wire (row 1.9); the private search function
  `search.query` was removed in step four (row 1.10).
- Answered by the master's check, the cross-pass, A40, and the 2026-12-26 rulings: the stored
  serialization is table 3's grammar and table 1's JSON-like shapes are a view; trace fields
  (`fingerprint` bare 64 lowercase hex, `scope` full record name, `caller` `kind:id` omitted
  when unsaid); removal record fields `removed`, `why`, `at`; declaration field order
  `module`, `parent`, `name`, the removal rule `never`, `free`, or absent retired, carried
  `owner`, `state`, `original` lines where old declarations had them; the `original` optional
  block never on `unit`, `scope`, `finding`, `entry`, `lane`, `journal`, and all 25 docs
  containers; declaring `ref` optional or as a list refused (MASTER check 10); references
  stored as built-in `ref` lines; the rhythm container `rhythm`, its declaration `_decl/rhythm`,
  fields with `status` and key-derived origin and extension, the unit's `rhythm_stamp` block,
  and the lane record fields (`brief`, `report`, `handed_from`, `original`) with its journal
  container inside.
- Remaining provisional rows: the wire spelling; `if-version` omission and words; reserved
  area words and layout; the remaining mechanical spellings and the migrated record's omitted
  unknown times (MCHECK answer twelve: omitted stored, null in the view alone); declaration
  words and move-line grammar; whether unchanged references are re-walked; the door's read
  side; the trace key name cap; where an update's changed or wrong and why are stored; the
  writer of a workspace module's declaration.

### Table 4, `hooks.md` section 6 (Q1 to Q10)

- Q1 the context pairs: `CTX_UNIT` and `CTX_SCOPE` for the scope points, `CTX_UNIT` only for
  `close`; point names ruled; pairs the table's named choice. Q2 the new scope and unit points
  hand no more than the identifiers. Q3 answered by the master: the load keeps its pages,
  `load-end` fires after the last page with today's pairs, `load-pre` and `load-post` stay.
  Q4 the `upgrade` hook's environment stays as today with no `CTX_STORAGE_MOVE`; it hands one
  list of record writes per doc on stdout for migrate to land through the shared record door
  with the freeze token as a value; a dry-run preview runs it in a scratch copy with
  `CTX_MIGRATE_DRY_RUN=1`, relaying issues on stderr. Q5 the docs extension binds
  `scope-in-hand` (on begin in hand, turn-to, or ctx turning a waiting scope in hand) and
  `load-end`; the nudge reads the kept JSON scopes in hand (`ctx unit task list <unit>
  --status=progress --json`); whether it binds `scope-dropped` or `scope-reopened` and the
  scope-selection spelling stay open. Q6 docs version 1.16.1 in module file and manifest
  (provisional). Q7 answered by step six: the format 1 gate admits the upgrade hook's private
  reads under `CTX_HOOK_POINT=upgrade` while the freeze is held. Q8 answered by
  docs-containers NC18. Q9 a lane report landing fires no hook point (provisional). Q10 the
  close point keeps today's name `close`, fired after close lands with `CTX_UNIT` only, and
  `unit-end` is refused at parse (provisional).

### Table 5, `docs-containers.md` section 6 (question numbers 1 to 18)

- Q1 25 declarations, one per grammar block shape, no `block` container; declarations follow
  table 3's spelling; 24 declare `remove: "free"` and `pitfalls` stays retired, and all 25
  carry the `original` optional block never (MC7 2186bb8a); `ctx docs ids` keys only keyless
  contract rules and responsibilities. Q2 `member_source` keeps its own container; a bare
  empty marker is dropped by design and counted. Q3 a natural or composite key never changes
  in place; a different key is a new entry and the old removed in one write list. Q4 answered
  by RULED26 ruling one: a hand-written duplicate block name becomes one block with both sets
  of entries, its marker kept as `original`, named with its post-migration fix; a new write's
  duplicate refuses. Q5 `repo_version` container, key, fields, condition on `_version`,
  conversion creating version 1 and first write create-only. Q6 field values render
  canonically, non-canonical source syntax dropped by design and counted. Q7 `kind`, `slug`,
  `repo` are doc fields; migrated data records omit unknown `_born` and `_changed` from
  stored bytes (null in the view alone, `_change` `not_said`, `_version` 1); no `header`
  container. Q8 an unchanged `write --replace` prints unchanged. Q9 stored field spellings
  with the removal rule `free` on 24 containers, absent retired on `pitfalls`, and `original`
  on all 25. Q10 the docs data file's key line. Q11 an entry's key becomes its record id
  through the one renaming rule; old addresses normalize, and a colliding old address
  resolves by the entry's shown key field, never another record (MCHECK answer thirteen). Q12
  every docs removal takes `--reason=<text>`; the 24 free containers let a removed name be
  written again, `pitfalls` stays retired. Q13 write-path choices. Q14 the upgrade hook hands
  one list per doc, landed through the shared record door; installer rhythm records written
  and removed untraced. Q15 the install hook at format 1 accepts, writes the owed line, and
  the format 1 gate refuses until migration. Q16 a non-doc file under the corpus root is
  kept untouched and named by the dry run and audit. Q17 an existing renamed doc keeps its
  shown fields and takes its record name through the one rule; a colliding old address
  resolves by its shown key field, never another record. Q18 blocks print in grammar order
  and entries by name; `layers` and `stages` may print by `order`; one closing newline and no
  stored newline.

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
  and new flags land in one write, each with `not_said`, and `--rhythm` is not a new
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
  `remove: "never"`, the docs' 24 containers `remove: "free"` and `pitfalls` retired); the load prints the one rhythm line labeled `rhythm:` with the none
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
  `load-end`, `install`, `uninstall`, `upgrade`, `# data-format: 2`, `# version: 1.16.1`),
  table 4 section 4 as the single home; the upgrade hook's hand-back is one list per doc in
  the private door's wire form; the install hook at format 1 takes docs-containers NC18 and
  hooks Q8 is marked answered; the docs nudge binds `scope-in-hand` and `load-end`.

The 2026-12-26 sync was made against the branch at 2186bb8a after MC1 to MC7 (the master
check, the four rulings, and step six): every table row stated above as answered or taken was
brought to its answer in place, the cross-table terms held (`original` field, `status` and
`left_why`, removal rule `never`, `free`, or absent retired, key-derived rhythm origin,
`--child` ruled 2026-12-26, the format 1 gate and migrate order), and the hashes and counts
below were recomputed. The live corpus was not touched by this lane; MC3 restored its root
doc through the root docs verbs, and the tables stay at the branch draft.

The six defects of the final consistency check, applied before this README's counts:

1. `commands.md` `ctx unit scope drop` refusal split into the open wait form (let it arrive
   or let it go first) and the open part form (conclude or drop each first).
2. `unit-containers.md` ref row states in place with a trace for unit, scope, and finding;
   set at `note add` and not changed by `note update`; never changed on entry and journal,
   with old lines carried at migration and new journal ref lines written at birth by
   `lane record`.
3. `unit-containers.md` Q37 mixed-flag rule carries the `--rhythm` pass-through and old plus
   new flags landing in one write with `not_said`, and the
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

Computed after the six fixes were applied and this README was written, recomputed after
step four's core harden edit to `door-and-record-form.md` (commit `609385de`: `RESERVED` empty,
declared `ref` split from built-in ref lines, list `ref` refused), step five's family-one harden
edit to `unit-containers.md` (declaration examples brought to the landed grammar), step five's
final touch-up edits to `commands.md` and `door-and-record-form.md` (hardened printed lines,
reserved-key suffix rule at the gate), and again on 2026-12-26 after the master check, the four
2026-12-26 rulings, and step six sync edited all five tables through branch head `2186bb8a`,
and once more on 2026-12-26 for the seven wording and source defects of
`review-step-six-behavior-tables` applied at branch head `539b1014` to `unit-containers.md`,
`door-and-record-form.md`, and `docs-containers.md`, and again on 2026-12-27 for the round two
help and table sync (task G, head `dbd2c5a8`): the two wrong lines of `commands.md` (the rhythm
name is no reference address; a declared required `ref` field splits from the built-in ref
lines), the idea declaration example without moves and without `never` on `dumped` in
`door-and-record-form.md`, and the round two behavior rows (store removal reason and removed
answer, scope update outcome and dropped_why gating, transfer's two-command refusal, the record
sweep's dry run, load ref_units and arrivals and withdrawn findings, events order, lane brief
fixed blocks, history part status, not_said display, and the format 1 admitted catalog verbs)
in `commands.md` and `unit-containers.md`, and again on 2026-12-28 for the round three refs-row
sync of `commands.md` at branch head `834a7956` (scope update and finding update
`--part=refs` take `--add` and `--replace` with `--with` beside `--set`, reflected in the
Requires, Refuses, section 1.5, and section 3 rows), and again on 2026-12-28 for the round
three docs naming-rule suffix fix in `docs-containers.md` (sections 2.1, 2.2, 4.2, and 4.3:
a record-name segment strips the namespace suffix `.md`, the old address and its normalized
form resolve alike, and the dry run validates planned record names), and on 2026-12-28 for
round four task 1's waiting scope line in `commands.md` (the load's `WAITING` line shows the
objective, next: and the note count, with pinned waiting, ride, and lane handed-from examples;
park's answer and note add's answer and their pinned examples; question 5 answered by the
ruling of 2026-12-28) and this README's Q5 note, and on 2026-12-28 for round four task 2's
load references, legend, and compression in `commands.md` and `unit-containers.md` (an
in-hand scope and a standing finding print `refs:` lines and a finding never prints what it
digested, the legend line after WRITE SCOPE on every page and the viewed unit's own
addresses shortened to `~/` in the record text load while the refs form and `--json` keep
full addresses, with pinned examples in commands 1.6 and the reference-lines row of
unit-containers section 1.2), and on 2026-12-28 for round four task 3's optional
`--description` and `--details` on `ctx unit scope begin` in `commands.md` and
`unit-containers.md` (each landing with the scope in its one write, an empty value counting
as missing, the description the context and the reach of the scope and the details its
specification and how it lands, what is left to do is the plan's and neither field saying
where a scope stands, with the usage and Requires of commands 1.1, the task add alias row's
short `--desc` alone, the scope field rows, begin move row, pinned example, and question 3 of
unit-containers), and on 2026-12-28 for round four task 4's optional finding `details` part
in `commands.md` and `unit-containers.md` (the statement, the reason, and what was ruled out
the truth in front whole, the optional details block for what is behind them, how it came,
its cases, and the words of the day, nothing that binds an act in the details alone and a
statement saying when its details are to be read; `--details` on `ctx unit finding settle`
and `replace` with an empty value counting as missing, a replaced finding keeping its own
details and its successor inheriting none unless passed, `details` a part of `ctx unit
finding update` in its three forms with changed or wrong and its why and its trace naming
the part `details`, `ctx unit get` printing the block whole, the text load printing the one
short mark `details: present` and never the details text,
`has_details` true or false and never the text in the load JSON, the finding declaration
carrying `details: optional block` after `withdrawn_why` and before `original`, with the
finding rows of commands 1.2, the finding alias rows in 2.1, the load and get rows of 1.6,
the finding update parts row in 1.5, the section 3 references row, and the finding field,
declaration note, moves, and example in unit-containers 2.5, 3.4, and 4.5), and on
2026-12-29 for the round four harden fixes in `commands.md` and `unit-containers.md` (the
finding details mark `details: present` without a command hint, a ride finding line
appending `; details: present` after the statement when the finding carries details, the
referenced-unit heading `REFERENCED <unit> (read only)`, finding update's `--part=details`
in its three granular forms with standalone `--details` on settle and replace only, and the
history read printing the old details body for all three forms), and on 2026-12-29 for round five task 3's sync of `commands.md` at branch head `45aca152` (the migrate row's one catalog route in the refusal over an old docs version, the kept data line's unconverted route in order and its `converted at data format 2; nothing owed` line, and the extension install, update, and catalog rows' one route with the official catalog pin moved first), and on 2026-12-29 for round five task 4's sync of `commands.md` (the migrate row's record-format loader replacement, backup `root/` folder, foreign staging, format 2 repair trigger, and the dry-run and run loader lines), and on 2026-12-29 for round five task 5's sync of `commands.md` (the leftovers measure and stray files: the kept `ctx unit list`, `ctx unit diagnose`, and `ctx unit migrate` rows brought to the unified count across nudge, diagnose, and dry run with records of no declared container, the link path with per-unit continuation under `--all`, a duplicate unit counted once and a folder that stays not counted emptied; the store check and list rows' kind lines, stray-by-key answers, sweep taking record leftovers and strays without touching a declaration, trace, or removal record, and records wording; README hashes recomputed), and on 2026-12-29 for round five task 6's sync of `commands.md` (the lane report miss, empty journal line and JSON shapes, and the open wait lane name in the load and the lane's own load, with README hashes and counts recomputed), and on 2026-12-29 for round five task 7's sync of `commands.md` (the history, events, refers, get, load, scope reopen, and wait arrived rows brought to the new reads: UTC-marked history lines with per-part before rules, store field-diff and declaration history, lane part histories, the reopened scope event form and updated and reopened address forms, UTC arrival examples, reopened active outcome omission in get, the closed-unit refers note, and the joined arrival `next: carry on` with the pinned events and history examples marked UTC, with README hashes and counts recomputed), and on 2026-12-29 for round five task 8's sync of `commands.md` (the unit, scope, finding, wait, and note update rows' usage lines with their set-only clauses, equal update unchanged answers, refs dedupe, set-only refusals naming `--set` alone, and ring refusals naming the chain; the check row's stored ring break and the load row's ring next line ending at the ring with the break command, with README hashes and counts recomputed), and on 2026-12-29 for round five task 12's sync of `commands.md`, `unit-containers.md`, `hooks.md`, and `docs-containers.md` (the transfer refusal's write-first order, the one joined form `ctx unit wait arrived ... + finding settle ...`, close requiring its outcome, docs-discipline 1.16.1, the format 1 gate's extension catalog verbs, the alias rule, driver extensions' off words, and the shipped starter work and authoring rhythm pins; README hashes and counts recomputed).

| File | Lines | Bytes | sha256 |
| --- | --- | --- | --- |
| `unit-containers.md` | 867 | 149,667 | `3b1daa6593f98dc7b543244ec3a0c5d4a8bd82c4f3a72c0b6936ae4b6a89a4e6` |
| `commands.md` | 1,928 | 348,797 | `8f417ada1c91ddef28fbb9dd3e8c29cd9b6ab1dddc8589911f06fac36f0478f0` |
| `door-and-record-form.md` | 548 | 118,279 | `1ca46e3d5aeb3ff26753d8b6b659b0abb5cca3cd7e0debbe985cfab2bbd39c69` |
| `hooks.md` | 633 | 75,762 | `7355edd56e8fbb89ef9a16dcbb5718410d0a7b4adb0543a2b075aa342e51fa19` |
| `docs-containers.md` | 1,877 | 150,287 | `de88a4de19b7f98a57087d329a3f2a4f38148837ebbd59609dafebda808de9e1` |
| **Total (five tables)** | **5,853** | **842,792** | |

This README is committed with the five tables in one commit; its own counts and sha256 are
in the lane report.

Checks run after the six fixes: JSON blocks parse in table 1 (16 of 16) and table 5 (26 of
26); em dash, en dash, and spaced-hyphen punctuation scans are zero in all six files; the
command census is 37 `ctx unit` and 5 `ctx rhythm` command headings (42 usage rows); the door
table's 16 fenced blocks hold and all 6 claimed sha256 values recompute and match over the
exact bytes or their reconstruction.
