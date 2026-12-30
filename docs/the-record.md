# The record

The conversation is a scratchpad; the record is the memory. When a context window fills, the harness compacts the session into a summary, and everything behind the next step (what was decided and why, what was ruled out, what was corrected, what was verified, what is still open) dies with it. The record is the layer that does not die: structured records in declared containers, maintained by the agent as the work happens, beside the code.

## The record as records in containers

Under @laws#source-of-truth the record is the work's durable memory, what a fresh context resumes from, and the configured storage driver holds it. You reach the record strictly through its ctx verbs (`ctx unit`, `ctx rhythm`), never by reading or editing storage files. The engine keeps the record machinery decoupled from physical storage: the pure core decides every field rule, the shared loop carries each decision over the configured driver through the storage contract, and the driver keeps bytes.

Every piece of the record is a record in a declared container:

| container | module | address form | minting |
|---|---|---|---|
| `unit` | unit | `<unit>` | given |
| `scope` | unit | `<unit>/scope/<name>` | given |
| `note` | unit | `<unit>/note/<id>` | generated (`n1`, `n2`) |
| `wait` | unit | `<unit>/wait/<id>` | generated (`w1`, `w2`) |
| `finding` | unit | `<unit>/finding/<NAME>` | given |
| `entry` | unit | `<unit>/entry/<slug>` | given (a carried old slug) |
| `lane` | unit | `<unit>/lane/<name>` | given |
| `journal` | unit | `<unit>/lane/<name>/journal/<slug>` | given (a carried old slug; a new entry takes today's lane record slug) |
| `rhythm` | rhythm | `<name>` or `<extension>/<name>` | given |

The unit module declares its eight containers (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, `journal`); the rhythm module declares its own `rhythm` container in its own namespace, tied to no unit. A record's name is its address without the module. Containers stay flat and nesting is carried by the address: a lane's journal entries sit at `<unit>/lane/<lane>/journal/<slug>` and nothing else sits inside a lane.

Every container is a declaration record in the reserved `_decl` area of its module's namespace (`_decl/<name>` at the top, `_decl/<parent>/<name>` under a parent). A declaration carries `module`, `parent`, `name`, `description`, `minting`, its `fields` lines, its `moves` lines, and its `remove` rule, then the mechanical fields. It states three rules the shared logic checks on every write:

- a field whose line ends in `never` never changes after birth;
- a field named in the moves changes only along a listed move, with the fields and update facts that move needs;
- the removal rule: `remove: "never"` refuses every removal, `remove: "free"` lets a removed name be written again at the version after its last one while older traces stay, and an absent line allows removal but retires the name.

Every unit module container declares `remove: "never"`, and so does the rhythm module's `rhythm` container. Nothing in a unit is removed: a note or a wait is let go, a finding is withdrawn, a scope is dropped, and a unit is closed. The removal record and its trace stay in the foundation for the modules that remove (the store's records and the docs extension's entries). The docs extension declares `remove: "free"` on 24 of its 25 containers; `pitfalls` stays retired.

### The mechanical fields and the trace

Every record of every container carries four mechanical fields after its declared fields and its built-in `ref` lines, in this order: `_born`, `_changed`, `_change`, and `_version`. The shared logic fills them; no write supplies them. Times are one universal clock reading in UTC, finer than a second (`2026-12-25T09:00:00.000001Z`). `_version` is 1 at birth and rises by one at each change in place. `_change` is how the last change came: `changed`, `wrong`, or `not_said`, the last at birth and on any write that is no update or reopening.

Every change in place whose content differs from the old record leaves exactly one trace at `_trace/<record-name>/<version>`, where `<version>` is the version it replaced. A birth leaves none, and a write whose content equals the old record's writes nothing, keeps the version, and leaves no trace. A trace holds the record's full address and version, the time, the change and its why, the part, the caller when one is known (one `<kind>:<id>` line, our harness saying `harness:<id>`, a module data program saying `module:<installed name>`, and ctx's own verbs saying nothing), the writing unit and scope when known, the sha256 fingerprint of the old stored bytes, and a `whole` block with the whole record as it stood. `ctx unit history <address>` reads the traces of one thing, every line's time marked UTC: the `before:` text is what stood in that part or `none` where the part stood empty, never another part's text, and a status move's line shows its act and why while the stored trace mark stays as written; a store record's lines name each changed field and its old value, a removed one ends `removed at <ISO Z>: <why>` with no not-said line, a store declaration answers its field lines or `no traces`, and a lane's brief, report, and report section show that part alone. A record a module removes leaves its version trace and a fixed removal record at `_trace/<record-name>/removed` holding `removed`, `why`, and `at`.

### The stored form

A record is stored in one record grammar: a line field is `name: "value"` with backslash escapes, a list field repeats its line, and a block field opens with `name ::` and an indented body. Stored order is the declaration's fields, then the built-in `ref` lines, then the four mechanical fields. A migrated record whose old data held no time omits `_born` and `_changed` from its stored bytes (the JSON view shows null), carries `_change: "not_said"`, and lands at version 1. Migration preserves whatever fits no declared field in an optional `original` block field marked `never` on `unit`, `scope`, `finding`, `entry`, `lane`, `journal`, and all docs containers.

The reserved `_decl` and `_trace` areas sit outside every container. Loads, listings, scans, and health hide them, and the leftovers probe and sweep never count them as leftovers. Only the shared record path admits a key under them.

The schema holds the shape, the writer holds the volume. Every write is checked against the declaration, the move rules, the references, and the version conditions; a refusal lands nothing, and a batch lands whole or not at all.

## The unit and its scopes

### `unit`

The unit record is the map, not the content. Its fields are `title`, `objective`, `status` (`active` or `closed`, stored and shown alike), `outcome`, `part_of` (a scope address of another unit when the unit belongs to that scope), `repos`, `ref_units` (read-only reference units mounted by the load), an optional `original` block, and `rhythm_stamp` (a block of `name`, `step`, and `gate`). Its references are built-in `ref` lines.

```bash
ctx unit begin <unit> --objective="..." [--note="..."] [--part-of=<scope address>] [--rhythm="<name> <N> <GATE>"]
ctx unit close <unit> --outcome="..." [--rhythm="<name> <N> <GATE>"]
ctx unit reopen <unit> [--changed="<why>" | --wrong="<why>"] [--rhythm="<name> <N> <GATE>"]
ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
```

- `begin` creates the unit `active` with its objective and title born from its name. No first note is written by default; one may ride with `--note`. `--part-of` writes both sides in one write: the new unit names the scope, and that scope's unit gets a wait on the new unit about the scope. `begin` takes no `--repos`: set repos with `ctx unit update --part=repos`.
- `close` requires its `--outcome`. It refuses while any scope is open or any wait about no scope is open. When the unit is part of a scope elsewhere, its outcome arrives on that scope's wait and closes it. Its answer names the installed close gates in one line, or none when none is installed, and names the unit's standing scratch folder `.contexture/tmp/<unit>` in one line when that folder exists as a directory and prints nothing when absent; the close reads the folder and removes nothing, and whoever closes the unit removes it on the human's word in advance. A closed unit refuses writes except an update saying `--wrong`.
- `reopen` takes at most one of `--changed` or `--wrong` with its why; with neither it records `not_said`. The old outcome stays stored but unshown while the unit is active.
- `update` takes one labelled part (`objective`, `title`, `outcome`, `part_of`, `repos`, `ref_units`), one granular form, and one of `--changed` or `--wrong` with its why. `refs` is not a part; `ref_units` sets reference units. `part_of`, `repos`, and `ref_units` take `--set` alone, and their refusal and the usage line say so; `part_of` naming one of the unit's own scopes and `ref_units` naming the unit itself refuse rc 1 naming the ring. Into a closed unit only `--wrong` is accepted.

### `scope`

A scope is today's task under its ruled name. Its fields are `title`, `objective`, `criteria`, `plan` (numbered unticked and ticked lines), `status` (`waiting`, `in_hand`, `concluded`, `dropped`), `part_of` (the scope or unit it is part of), `outcome`, `dropped_why`, `description`, `details`, an optional `original` block, and built-in `ref` lines. `description` is the context and the reach of the scope and `details` its specification and how it lands; what is left to do is the plan's, and neither field says where a scope stands. `title`, `objective`, `criteria`, `description`, `details`, `outcome`, and `dropped_why` change in place with a trace; `status` moves only by its own acts; `plan` lines are added by `plan add` and ticked by `plan tick`.

```bash
ctx unit scope begin <unit> <scope> --objective="..." [--criteria="..."] [--description="..."] [--details="..."] [--plan="..."]... [--later] [--part-of=this|none|<scope address>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
ctx unit scope turn-to <unit> <scope> [--rhythm="<name> <N> <GATE>"]
ctx unit scope park <unit> [<scope>] [--rhythm="<name> <N> <GATE>"]
ctx unit scope conclude <unit> [<scope>] --outcome="..." [--met="..."] [--digests=<address>...] [--rhythm="<name> <N> <GATE>"]
ctx unit scope drop <unit> [<scope>] --why="..." [--rhythm="<name> <N> <GATE>"]
ctx unit scope reopen <unit> [<scope>] (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
ctx unit plan add <unit> [<scope>] --line="..."... [--rhythm="<name> <N> <GATE>"]
ctx unit plan tick <unit> [<scope>] --line=<N>[,<N>...] [--rhythm="<name> <N> <GATE>"]
```

- `begin` lands the scope `in_hand` by default or `waiting` with `--later`. `--description` gives the context and the reach of the scope and `--details` its specification and how it lands, each landing with the scope in its one write and an empty value counting as missing. Its `part_of` fills in as the scope in hand when exactly one chain is in hand, or the unit when none is in hand; state `--part-of=this` or `--part-of=none` to say it outright. When `--later` is given, `--part-of` must be said outright (`this`, `none`, or a scope address). A part begun in a waiting parent turns that parent in hand.
- `turn-to` moves a waiting scope to `in_hand`. `park` returns a scope in hand to `waiting` and its answer prints the line the load will read for it. `reopen` moves a concluded or dropped scope to `waiting` and keeps its old outcome or dropped reason stored and unshown.
- `conclude` needs its `--outcome`. It accepts criteria shown met with `--met` (shown in the answer, not stored) and old entries its outcome digests with `--digests`. It refuses over an open wait about the scope or over an open part. Notes about the scope leave the front with it, and the answer lists those notes, the findings settled in it, and any unticked plan lines. A waiting scope concluded directly tells `scope-concluded` alone and does not turn in hand.
- `drop` needs its `--why`; the address still answers with the dropped status and why. It refuses over an open wait about the scope or an open part.
- `plan add` appends unticked lines numbered from 1, and `plan tick` ticks existing lines. Ticking a line already ticked answers rc 0 saying it is ticked already. Take a mistaken tick back with `ctx unit scope update --part=plan --line=<N> --set=unticked`.
- `scope update` takes the parts `objective`, `criteria`, `description`, `details`, plan line text or tick, `outcome`, `dropped_why`, `part_of`, `refs`, and `title`. `part_of` takes `--set` alone and a parent that would form a ring (the scope itself or one of its own parts) refuses rc 1 naming the chain. `refs` keeps each address once in first-seen order in `--set`, `--add`, and `--replace`, and an equal list answers unchanged. It works on a concluded or dropped scope without reopening it. A waiting scope is not turned in hand by an update except the unticked plan-line update.
- ctx turns a waiting scope in hand by itself, and says so in its answer, when a plan line is added or ticked, a part is begun in it, a finding is settled in it, a lane is delegated from it, or a mistaken plan tick is taken back. A note or a wait about a scope does not turn it. A conclusion of a waiting scope does not turn it.

Every act that writes into the unit may carry `--rhythm="<name> <N> <GATE>"`. The stamp is checked against the rhythm copy in effect (name, step, gate), stored on the unit's `rhythm_stamp` field in the same write, and the answer prints the next gate. The unit's trace keeps the earlier stamp.

## Notes, waits, and findings

### `note`

A note is one thing worth keeping in front. Its text never changes; a wrong note is put right by a new note naming it. Its fields are `text`, `said_by` (`human` for the person in the conversation, a name only for someone outside it), `about` (a list of scopes, empty for no scope), `puts_right` (the note this one puts right), `status` (`in_front`, `let_go`, `put_right`, `digested`), and `left_why`. Its references are built-in `ref` lines set at birth.

```bash
ctx unit note add <unit> --what="..." [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<note address>] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
ctx unit note let-go <unit> <note|address> --why="..." [--rhythm="<name> <N> <GATE>"]
ctx unit note update <unit> <note|address> --part=about --set=<scope>[,<scope>...]|none (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
```

A new note is born `in_front`. When it names `puts_right`, the old note becomes `put_right` in the same write, and the new note takes the old note's `about` unless its own is named. A note about a waiting scope is counted on that scope's line in the load and shows in full once the scope is in hand. A note can be let go whatever it is about. A finding settled with `--digests` moves the named notes to `digested`. Natural leave is derived at load: a note about a scope stops showing in front when the last scope it is about concludes or drops, and the unit's close leaves its front notes behind. Only `note update` changes `about`; a note's text and references never change.

### `wait`

A wait says what the unit awaits. Its fields are `on` (whom it awaits: `human` or a name), `for` (what it awaits), `about` (one or more scopes, or `none` said outright; never a lane), `status` (`open`, `arrived`, `let_go`), `what` (what arrived), `read_at` (where what arrived is read), `finding` (the finding an arrival rides), `child` (the unit or lane it was opened for, set at birth and never a part), and `why` (the let-go reason). A wait has no `ref` lines.

```bash
ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none [--child=<lane>] [--rhythm="<name> <N> <GATE>"]
ctx unit wait arrived <unit> <wait> [--what="..."] [--read-at=<address>] [--rhythm="<name> <N> <GATE>"]
ctx unit wait let-go <unit> <wait> --why="..." [--rhythm="<name> <N> <GATE>"]
ctx unit wait update <unit> <wait> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
```

`wait arrived` closes an open wait as `arrived` and takes what came with `--what`, or settles a finding in the same command which carries the words. It may name `--read-at` where what came is read. A plain arrival ends with the next-step hint to settle or edit the plan; a joined arrival whose finding rode with it ends `next: carry on` and carries no settle hint. A wait about a scope does not turn it in hand. `wait let-go` closes an open wait as `let_go` with its why. A closed wait never reopens; a new need is a new wait. `wait update` takes the parts `on`, `for`, `about`, `what`, `read_at`, `finding`, and `why`; `status` and `child` are never parts. An open wait about a scope blocks that scope's conclusion or drop, and an open wait about no scope blocks the unit's close. A resend wait names its lane through `ctx unit wait on ... --child=<lane>`; the `child` field lands at birth as `unit#<unit>/lane/<lane>`.

### `finding`

A finding is a settled truth or decision. Its fields are `statement`, `said_by`, `reason` (why it stands), `ruled_out` (what was ruled out), `settled_in` (the scope it was settled in, or the unit), `digests` (the notes and old entries it moves out of the front), `status` (`stands`, `replaced`, `withdrawn`), `successor` (the finding that replaced it), `withdrawn_why`, an optional `details` block, and an optional `original` block. Its references are built-in `ref` lines.

A finding's `statement`, its `reason`, and what was ruled out are the truth in front, whole. The optional `details` block holds what is behind them, how it came, its cases, and the words of the day; nothing that binds an act stands in the details alone, and a statement says when its details are to be read. Details stay out of the load, where one short mark says they are present, and `ctx unit get` prints them whole under their own label. A replaced finding keeps its own details, and its successor inherits none unless `--details` is passed on replace.

```bash
ctx unit finding settle <unit> <NAME> --statement="..." [--reason="<why>"] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement="..." [--reason="<why>"] [--ruled-out="..."] [--details="..."] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--rhythm="<name> <N> <GATE>"]
ctx unit finding withdraw <unit> <NAME> --why="..." [--rhythm="<name> <N> <GATE>"]
ctx unit finding update <unit> <NAME> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed="<why>" | --wrong="<why>") [--rhythm="<name> <N> <GATE>"]
```

`settle` needs its statement and a reason or the notes that carry it, and its optional `--details` lands the optional block (an empty value counts as missing). It fills `settled_in` from the scope in hand when exactly one chain is in hand, or the unit when none is in hand; name `--in` otherwise. It moves every note and old entry named in `--digests` out of the front. `replace` settles a new finding, with the same optional `--details`, and marks each named standing finding `replaced` with `successor` in one write. `withdraw` sets `withdrawn` with its why and returns what it digested to the front, keeping the digests set and its details stored and printed whole by a get. All findings stay whole and in front unless replaced or withdrawn. `finding update` takes the parts `statement`, `reason`, `ruled_out`, `details`, `settled_in`, `digests`, `refs`, and `withdrawn_why`; `details` takes any of the three granular forms with changed or wrong and its why, and its trace names the part `details`; `said_by`, `status`, and `successor` are never parts, and there is no `title`.

## Old entries, lanes, and rhythms

### `entry`, a unit's old entries

The `entry` container holds a unit's old entries carried by migration: today's journal entries under the same real address `<unit>/entry/<slug>`. Its fields are `what`, `date`, `period`, `group`, `thread`, `knowledge`, `rhythm` (a historical carried mark), `closes`, `supersedes`, `status` (`in_front`, `digested`, `left`), `left_why`, and an optional `original` block. Their text, references, and carried fields never change; only `status` and `left_why` change with a trace. An old entry stays in front until `ctx unit note let-go <unit> <entry address> --why="..."` sets it to `left`, or a finding's `--digests` or a scope conclusion's `--digests` sets it to `digested`, or it is digested by the outcome of a scope. Old entries show apart in the load and leave the front when digested or let go. Old `@anchor` lines are dropped at migration and counted; each old entry keeps its own `period` field.

### `lane`, one record inside the unit

A lane is one record inside its unit at `<unit>/lane/<lane>`. Its fields are `brief` (the composed brief in `key: value` lines: goal, branch, write scope, optional rhythm, task, decision, ref, scope, fact, and substrate lines, the fixed boundary, boot, journal, and report blocks, and the report sections), `report` (the labelled report parts), `handed_from` (the scope the lane was handed from, or the unit), and an optional `original` block. Its journal entries are records in the `journal` container at `<unit>/lane/<lane>/journal/<slug>`. A lane has no status, no conclude, and no reopen; its three acts are:

```bash
ctx unit lane delegate <unit> <lane> --goal="..." --branch="..." --writes="..." --scope="..."... --report="..."... [--part-of=<scope>] [--ref=<address>]... [--task=<scope address>]... [--decision=<address>]... [--rhythm="<name> <N> <GATE>"] [--fact="..."]... [--substrate="..."] [--replace]
ctx unit lane record <unit> <lane> --what="..." [--slug=<slug>] [--thread="<what it awaits>"] [--ref=<address>]...
ctx unit lane report <unit> <lane> < report.txt
```

`delegate` composes the brief as one `key: value` line per part (`goal`, `branch`, `writes`, optional `rhythm`, repeated `task` for scope addresses, `decision`, `ref`, `scope`, `fact`, optional `substrate`), then the fixed blocks it writes itself: `boundary` (with the lane's scratch folder under its unit's, `.contexture/tmp/<unit>/<lane>/`), `boot` (the lane load `ctx unit load <unit> --lane=<lane>` and the brief address `unit#<unit>/lane/<lane>/brief`), `journal` (`ctx unit lane record <unit> <lane> --what ... --ref ...` at action granularity), and `report` (`ctx unit lane report <unit> <lane>` on standard input in the `NAME ::` section grammar, naming the fixed section `LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed`); each `--report` section follows as `report: NAME :: what it carries`, then one fixed report line `report: LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed` (skipped when a `--report` already names `LEFT_ON_DISK`). It creates the lane record, opens a wait on the child about the scope handed from (`child` naming the lane) in the same write, prints the dispatch prompt naming `ctx unit load <unit> --lane=<lane>` and the brief address and no old alias, and stamps the unit when `--rhythm` is given. It also records the rhythm line in the brief. `--task` names a scope by its new address `unit#<unit>/scope/<slug>` and still accepts the old `unit#<unit>/task/<slug>`. `--replace` rewrites the brief of an unstarted lane (one with no journal entries and no report) with a trace; a started lane takes a new lane. `record` writes one journal entry record inside the lane's journal container: `what`, `date`, built-in `ref` lines, and its `thread` when it says what it awaits; a new entry carries no `group` or `period`. `report` reads the whole report from standard input in the section grammar (a section opens at column 0 as `NAME ::` and holds its text after the colons or indented two spaces below). The report must be nonempty and hold every section the brief names (including the fixed `LEFT_ON_DISK` section of every new brief; a brief stored before that line is not held to it), each nonempty; sections beyond the brief are kept, text before the first head is kept under `REPORT` (`BODY` on a collision), and a repeated section's last head wins. Its landing is the lane's return: it closes the parent's wait on the lane as arrived, naming `read at unit#<unit>/lane/<lane>/report`, and the parent's load shows it as new until the parent acts there. A later report replaces the previous one with a trace and does not reopen the wait; a report equal to the stored one writes nothing. A lane sent out again gets a new wait by `ctx unit wait on ... --child=<lane>`. A child runs no scope, plan, note, wait, or finding command inside its lane; a finding it would propose goes in its report for the parent to settle. Reading a lane takes no lane command: `ctx unit get` reads the lane record, its brief, its journal entries, its report, and a report section at the lane's address. An old lane address ending in `recipe` answers with the lane's brief.

Reading a lane never gives an empty success. A report never written refuses rc 1 with a named error, `refused: get: lane report unit#<unit>/lane/<lane>/report is not written yet; write it (ctx unit lane report <unit> <lane>)`, at its address, by the old path, in the machine form, through `ctx lane show` and `ctx lane report` view, and in history with its own `refused: history:` line; a report section absent from a written report, or asked of an unwritten one, keeps `names nothing`. A lane's journal with no entries answers one line, `unit#<unit>/lane/<lane>/journal: no journal entries yet`, rc 0, and its JSON form is `{"address":"unit#<unit>/lane/<lane>/journal","container":"journal","name":"<lane>","entries":[]}`. Once entries stand, the journal JSON carries its `entries` array of journal entry objects in stored field order, and a report section's JSON is `{"address":"unit#<unit>/lane/<lane>/report/<SECTION>","container":"lane","name":"<SECTION>","text":"..."}`, the section alone with no brief, report, handed_from, or mechanical fields. The history of a lane's brief, report, or report section shows that part alone, never the whole lane record on one line.

### `rhythm`, the rhythm module's container

A rhythm copy is a record of the rhythm module's one container `rhythm`, kept in the module's own namespace beside the units and tied to no unit. A workspace copy is keyed `<name>`; an extension copy is keyed `<extension>/<name>`. A rhythm is not a reference address: it is named by its name in the stamp flag and read and written through the rhythm verbs (`ctx rhythm show <name>`, `ctx rhythm write <name>`, `ctx rhythm remove <name>`). The builtin `authoring` rhythm stays in the binary and is no record. The fields are `name` (the last segment of the key, equal to the text's `@rhythm <name>` line), `use_when`, `activation` (`propose` or `auto`), `steps` (an ordered list of `gate` and `outcome`; no holder is stored), `lines` (standing lines, each a name and text), and `status` (`in_use` or `out_of_use`). Origin and extension are not stored: a key `<name>` is the workspace copy and a key `<extension>/<name>` is an extension's copy.

Shadow order is the workspace copy above an extension copy above the builtin, and among extension copies the extension name in byte order first wins. A rhythm named in a stamp or a command resolves to the highest copy whose status is `in_use`, so an out-of-use workspace copy is skipped and a shipped copy under it shows again. The five rhythm commands are:

```bash
ctx rhythm list
ctx rhythm show <name>
ctx rhythm current <unit>
ctx rhythm write <name> < rhythm.txt
ctx rhythm remove <name>
```

- `list` prints one line per effective rhythm in shadow order, with its origin and trigger, then the select line.
- `show` prints the copy in effect from its fields in the rhythm text layout, ending with the generated stamp hint line `stamp: pass --rhythm="<name> <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)`.
- `current` reads the unit's `rhythm_stamp` field and prints the one line: `rhythm in force: <name> at <N> <GATE>; next gate: ...`, the completed line at the last gate, the stale line when the stamp matches no step of the effective rhythm (ending `read it: ctx rhythm show <name>` when a copy is in effect, or `no copy of <name> is in effect now: write it again (ctx rhythm write <name>)` when none is), or the none line when the unit carries no stamp. The load prints this same line labeled `rhythm:`.
- `write` reads the workspace's own copy whole on standard input in the layout `show` prints, with the generated hint line accepted and ignored, and makes or replaces the workspace record. The header name must equal the operand. A write onto an out-of-use record brings it back to `in_use`.
- `remove` marks the workspace's copy `out_of_use` in place with one trace, keeps the record, and burns no name; a later `write` brings it back. No command writes an extension's or the builtin's copy; the installer writes an extension's rhythm files as records on install and update, untraced, and removes them on uninstall. Migration turns rhythm files into records and carries each unit's last stamp into `rhythm_stamp`.

## Corrections and updates

Each kind has its own update under the unit, the scope, the note, the wait, and the finding: `ctx unit update`, `ctx unit scope update`, `ctx unit note update`, `ctx unit wait update`, and `ctx unit finding update`. Every update names one labelled part, takes exactly one granular form (`--replace=<old> --with=<new>`, `--add=<text>`, or `--set=<value>`), and says `--changed="<why>"` or `--wrong="<why>"` with its why. The why goes on the trace and not on the record; `_change` records `changed` or `wrong`. The answer states the part, the before and now lines, that the trace keeps the whole piece as it stood, and `what refers to it: <addresses>`, omitted when nothing refers to it. An update whose content equals what stands, whatever `--changed` or `--wrong` says, writes nothing, keeps the bytes, version, and `_change` mark, writes no trace, and answers unchanged for all five kinds and in every form. For `refs`, `--set`, `--add`, and `--replace` keep each address once in first-seen order and an equal list answers unchanged. The parts that take `--set` alone name it in their usage line and refuse `--add` and `--replace` with `<part> takes --set alone`: the unit's `repos`, `part_of`, and `ref_units`, the scope's `part_of`, the finding's `settled_in` and `digests`, the wait's `on`, `about`, `read_at`, and `finding`, and the note's `about`. Into a closed unit only `--wrong` is accepted.

The scopes form a tree with the unit as its root. A scope `part_of` that would make a ring, itself or one of its own parts, refuses rc 1 naming the chain (`refused: scope update: part_of would form a ring: wire > calibrate > wire; give another parent or none (--set=<scope>|none)`); a unit cannot be its own reference unit or part of its own scope, refused with `refused: update: ref_units would form a ring: <unit> names itself; drop the unit from the list (--set=<units>)` or `refused: update: part_of would form a ring: the unit > <scope>; give another unit's scope or none (--set=<unit#<unit>/scope/<scope>>|none)`.

Nothing in a unit is removed: no load prints a corrected-since line, and updates list referrers only in their answer. There is no generic correcting act. Every reference-writing act refuses a reference to nothing in the core's own decision. A reference stored in a record stays exactly as written; reads resolve old task, recipe, and recipe-section addresses, so pointers keep answering. Old addresses answer beside new ones: `ctx unit get <unit>/task/<slug>` reads the scope, an old lane address ending in `recipe` reads the brief, and `entry` and `journal` keep today's real addresses.

## Reading the record

### The load

`ctx unit load <unit> [<page>] [--lane=<lane>] [--json]` returns the map plus one page: the unit's objective and status, its next move (the innermost scope in hand's chain, else the first waiting scope's chain, else `no open scope`), `NEW FROM OUTSIDE` for arrivals shown until you act there, the referenced units under `REFERENCED <unit> (read only)` (each riding in as its scopes' lines and the first line of each standing finding, with full addresses, no references, and `; details: present` appended after the statement when the finding carries details), the scopes in hand with their description and details, plan lines, ticks, the notes about them, and one `refs:` line of their references last after the notes when they carry any, waiting scopes one line each, open waits (each once; one whose child is a lane prints the lane's name as `on lane <lane>`, one whose child is a unit as `on unit <unit>`), notes about no scope, findings whole with one `refs:` line of each standing finding's references after its `said by` line when it carries any, one short mark `details: present` on a standing finding that carries details, and never what a finding digested or the details text, concluded or dropped scopes one line each, old entries apart with a footer naming how many and the read of one whole, and the one line `rhythm: ...`. A waiting scope's line prints its objective, then `; next: <its first unticked plan line>` when a plan line stands unticked, then `; 1 note` or `; N notes` when notes in front are about it; for example, `find-the-drop (part of the unit): Find where the city is lost; next: copy city into the contact; 2 notes`. A waiting, concluded, or dropped scope's line is unchanged by references; a scope or finding with no references prints no `refs:` line; a note's or old entry's references stay unprinted in the text load. There is no corrected-since section. Pages cut at block boundaries at about 500 lines or 40KB, whichever binds first; read every page the map reports. The refs form `ctx unit load refs <ref_1> ... <ref_N> [<page>]` reads the named units alone, read-only, and fires no load hooks. `--lane=<lane>` is the child's boot: its brief, the scope it was handed from, the unit's findings, and the open waits whose child is that lane under `OPEN WAITS` after `HANDED FROM`; its journal entries are not loaded. `--json` answers the load's sections as data: a finding carries `has_details` true when its details are non-empty and false when they are empty, and the details text never appears in the load JSON. A lane load prints the same finding mark and never the details text; a referenced unit's ride prints the first line of each standing finding only, appending `; details: present` after the statement when the finding carries details and never the details text. Every time the load prints, an arrival's included, is marked UTC as the events' are. The load fires `load-pre` and `load-post` on every page and `load-end` after the last page.

The record text load (main and lane) prints one legend line after `WRITE SCOPE` on every page, `legend: ~/ stands for unit#<unit>/ (ctx unit get prints the full address)`, and prints every `unit#<unit>/` address of the viewed unit as `~/` under it; another unit's address and `file#`, `store#`, `docs#` addresses stay full, a literal `~/` in stored prose prints unchanged, and the legend line itself stays full. The refs form prints no legend and keeps full addresses, and `--json` keeps its keys and full addresses. The board view compresses the same way under its legend line; item reads print full addresses, and stored data is always full.

When stored scopes form a ring, the load's `next:` line ends at the ring instead of repeating the pair: `next: ring: the unit > wire > calibrate > wire; break it with ctx unit scope update garden wire --part=part_of --set=none`.

### Get, history, refers, events, search, check

- `ctx unit get <address>... [--json]` reads one or more addresses whole in the given order across owners (`unit#`, `store#`, `docs#`), accepts the old path form `<unit>/<kind>/<id>` (`task` reads the scope), and prints a removed store record or docs entry as removed with its why and at, rc 0. A lane address reads the lane record, its brief, its journal entries, its report, and a report section; a report never written refuses rc 1 naming that it is not written yet, a lane's journal with no entries answers `<address>: no journal entries yet` rc 0, the journal JSON carries its `entries` array in stored field order, and a report section's JSON is the section alone. A reopened active unit omits its old outcome while it is active, in text and JSON, and prints it again once closed. A rhythm record is read with `ctx rhythm show <name>`, not with `get`.
- `ctx unit history <address>` prints the traces of the thing in place: time marked UTC, part or change, changed or wrong with why, and the text before, which is what stood in that part or `none` where it stood empty, never another part's text. A status move's line shows its act and why (dropped, let go, or withdrawn) while the stored trace mark stays as written. It serves a unit record, a store record (`store#<container>/<id>`) with one line per changed field and refs and a removed one ending `removed at <ISO Z>: <why>` with no not-said line, a store declaration (`store#containers/<name>`) answering its field lines or `no traces`, and a lane's brief, report, and report section showing that part alone; another owner's address refuses rc 1 saying history reads unit and store records only.
- `ctx unit refers <address> [--all] [--json]` lists every referrer of the address, the active units by default and `--all` every unit closed included. Nothing referring refuses rc 1 naming the address, and when the target's unit is closed and `--all` is not given the refusal notes `closed units were left out (add --all)`.
- `ctx unit events <unit>` prints every event of the unit in order of time, each minute marked UTC: unit begun, closed, reopened, updated; scope begun, turned to, parked, concluded, dropped, reopened, updated; plan added and ticked; notes, waits, findings; lane delegated, journal entry, report written. A scope reopened reads `reopened unit#<unit>/scope/<name>, changed: <why>`, never an update of its status.
- `ctx unit finding list <unit> [--active-only] [--json]` lists every finding with its status; `--active-only` leaves out the withdrawn and the replaced.
- `ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]` searches the record entities in the shared search syntax, the query first, `exact` the one mode and the default. Labels name what no longer stands: `[in front]`, `[stands]`, `[no longer stands: <reason>]`, `[old entry, in front]`, `[old entry, digested by finding <NAME>]`, `[concluded]`, `[dropped]`. Nothing stored in a unit is ever removed, so no removed label prints; a removed store or docs record is never found. Every row's `read` is `ctx unit get <path>`.
- `ctx unit check <unit> [<container>]` checks every record of the unit against its declaration (fields, moves, and the rules the declaration states). A break prints a header and every break line, rc 1; a clean unit prints one line and exits 0. A scope parent ring stored in the records is a break, printed as `refused: check: unit#<unit>/scope/<scope>: part_of forms a ring: <chain> (see the declaration of scope)`; a unit part of its own scope or naming itself in `ref_units` is a ring break too. The check covers the unit module's containers, not the rhythm module's.

### Absolute queries and tools

- `ctx unit list [--active|--all] [--repo=<repo>]` prints each active unit with its next move, `--all` one line per unit closed included, and `--repo` the units touching a repo. Its first listing of the day measures every leftover beyond the record's records (the storage probe's kinds and records of no declared container) and prints the leftovers nudge when it finds any, naming the dry run `ctx unit migrate --sweep --dry-run --all`.
- `ctx unit diagnose [--leftovers] [--json]` prints the workspace root, configuration, resolved driver with its descriptor and health, and the active unit count; `--leftovers` names every kind the record's storage holds beyond its records, records of no declared container included and the reserved `_decl` and `_trace` areas skipped, the same items and count the nudge and the sweep's dry run name.
- `ctx unit migrate --sweep [--dry-run] [--delete] (<unit>...|--all)` sweeps leftovers into a stamped backup or deletes them; its dry run names the same kinds and count as `ctx unit diagnose --leftovers` and the nudge, counts a unit named twice once, counts a folder emptied only when removal empties it, and names a link at a key path while stopping only that unit's sweep under `--all`. The store's `ctx store check --leftovers` names and its `--sweep` takes records of no declared container and stray files under a declared container, never a declaration, trace, or removal record; a stray under a declared container is named by its key in `ctx store list` and `ctx store check` while the container's good records still answer, and the store's help and answers say records. A writing sweep needs the human's word in the session; the dry run writes nothing. `ctx migrate` is the whole-workspace migration, the update path that converts old records to format 2.

### Liveness

Liveness is each container's own status, never a later entry's closer:

- a note is in front until it is let go, put right by a newer note, digested by a finding or a scope's outcome, or naturally left with its last scope or the unit's close;
- a wait is open until it arrives or is let go, and an open wait about a scope blocks that scope's conclusion or drop;
- a finding stands until a successor replaces it or it is withdrawn;
- a scope is waiting or in hand while open, then concluded or dropped;
- an old entry stays in front until it is left or digested;
- a unit is active until closed and stays closed until reopened.

A fresh session therefore loads the open work: what is in front, open, waiting, in hand, and standing, whole and without judgment calls.

## Old shapes and the migration

`ctx migrate` converts a workspace written in the earlier shape once, into format 2. The migration turns the old unit state, tasks, journal entries, findings, lanes, and rhythm files into records of the containers above; every old task becomes a scope, every old finding a finding, every old journal entry an `entry`, and every lane one lane record with its journal entries in its `journal` container. Every old piece that fits no declared field lands in the record's `original` block unchanged (for an odd lane journal item, a record of its own), so no old text is lost. Stored pointers stay as written: `ctx unit get` and the other reads resolve old task, recipe, and recipe-section addresses. Old content the migration cannot keep is counted and named by the dry run. Anchors are dropped and counted; each old entry keeps its period. A stored record read after migration keeps every value it held, including legacy status words and extra fields.

A workspace still at record format 1 refuses every command except `ctx migrate`, the extension verbs install, update, and list, the extension catalog verbs add, update, and list, the version, every help form, and the private hook reads; every other command answers rc 1 naming `ctx migrate`.

## Splitting a unit

A topic that outgrows its unit moves out in two commands: write its standing content in the new unit first (begin the new unit and its scopes, settle its findings), then let go, withdraw, or drop what left in the old one. The one joined form that lands in one command is `ctx unit wait arrived ... + finding settle ...`; every other pair of acts is two commands, each its own write. The retired `ctx unit transfer` refuses naming these acts; old records stay where they are and keep answering at their addresses.

## The schema as the memory boundary

Structure is what makes information survive. The agent fills information into declared fields, so the schema is the boundary of what the record can remember. A record holds its declaration's fields, built-in `ref` lines, and the mechanical fields. Lines end in LF; a carriage return in a field value is refused at the write before storage. Spellings are contractual across tools and queries: a reference is a full address, a section and step (`@boot 4`) or a path and symbol (`file#src/auth.ts#verify`), and a vague mention is a defect.

The schema holds the shape, the writer holds the volume. Token efficiency is the dialect, never a cap on content. Omit ornament, never substance.
