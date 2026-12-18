# The record

The conversation is a scratchpad; the record is the memory. When a context window fills, the harness compacts the session into a summary, and everything behind the next step (what was decided and why, what was ruled out, what was corrected, what was verified, what is still open) dies with it. The record is the layer that does not die: structured domain entities, maintained by the agent as the work happens, next to the code.

## Storage abstraction and entity domains

Under @laws#source-of-truth the record is the work's durable memory, what a fresh context resumes from, and the configured storage backend holds it: one authoritative store. The engine completely decouples the record machinery from physical disk layouts and file formats. The document model and its canonical text are the pure core's (`base/crates/ctx-core`), which the record engine re-uses; the model and the unit's writing verbs' decisions and answers read no storage, file, clock, or stream, and the only bytes the core makes are the record's data protocol. The shared loop (`base/crates/ctx-loop`) answers the core's lacks from the configured store, in the store contract's words over the core's own keys (a group of keys in the asked order, answered whole or as failed with the storage's exit code and line; a prefix's list; and, as families ask them, a scan, a search, the capability probe, and the search modes), beside the text of a workspace file outside the store, standard input, and a question to an owner; it takes the turn before a write's first read, lands a plan's writes one batch per module, and reports; its storage client is the placed resolver's one doorway, and the record engine re-uses it for the families the loop has not taken yet. Every verb reaches the record through the configured driver and nothing else, so the record is one store whichever driver holds it. Base maps every command to one storage function and renders the typed data it returns, and each backend stores the record its own way and enforces the record rules itself. The data model is one for every backend: every item answers typed fields and reads in one canonical layout (field order, spacing, and quoting are layout, never data), and an item stored in an older shape keeps every value in named fields (a legacy status, extra fields, head text, extra lines), so every backend returns the same data and prints the same text for the same record, and an older record reads back with nothing lost. In the default POSIX driver each artifact is a markdown file in its unit folder under the record root, written in the record grammar below (a unit an older release wrote under the deprecated root still reads from there, each such read warning once, and moves whole at its next write; the native `ctx unit migrate` serves no root move, so a unit nobody writes moves when `ctx migrate` runs; the move that empties the deprecated root removes it, and the sweep removes an empty one even when it moves nothing, while the storage layer keeps its empty root when it holds no unit); a store backend (a driver package's driver) keeps the record in its own store, described in its package README. A record moves between backends only through the driver package lifecycle: installing a driver package moves it from posix into its driver and uninstalling the configured one moves it back into posix, every value byte for byte, older shapes included, under the storage moving freeze, with the old copy backed up or deleted as the human answers (docs/the-engine.md, Moving a record between backends).

For agents, under @laws#cli-doorway, the record is an abstract structured domain surface, never raw files on disk: agents reach it strictly through its ctx verbs (`ctx unit`, `ctx lane`, `ctx rhythm current`), never reading, editing, or grepping storage files or database tables directly.

The record comprises five distinct entity domains:

| domain | role | how it changes |
|---|---|---|
| unit state | where the unit stands: its status, anchor, objective, repos, and mounts | overwritten freely; updated via stamp, objective, refs, close, reopen; the next move is derived from the backlog at presentation |
| backlog tasks | the declaration: the work declared ahead | mutated atomically via typed task commands; living queue |
| journal events | the memory: what happened, as it happened | immutable append-only event stream; closed by later reference |
| durable findings | the mind: settled architectural truths and decisions | full lifecycle CRUD; updated or superseded forward |
| subagent lanes | delegation sandboxes: isolated recipe, trace, and report | managed directly via top-level lane commands |

In the POSIX baseline driver, these domains map to four files and the lanes folder:

| file | physical role in POSIX driver |
|---|---|
| `state.md` | state card: status, current anchor, objective, repos, ref_sessions |
| `backlog.md` | task queue: multiline containers for description, criteria, details |
| `journal.md` | event log: chronological entries stamped with anchor and thread |
| `knowledge.md` | findings store: settled findings with references and summaries |
| `lanes/<lane>/` | subagent directories holding recipe.md, journal.md, and report.md |

## Unit state

The unit state is the map, not the content: detail lives behind references, never inside the state itself.

```text
status: ACTIVE
current_anchor: A12
objective: "what the unit is for"
repos: [app, docs]
ref_sessions: [design-notes]
```

- `status:` is `ACTIVE` or `CLOSED`.
- `current_anchor:` is the current value of the anchor counter, `A<N>`. A fresh unit starts at `A1`, the bootstrap's folded first anchor, and each stamp adds one.
- `objective:` is what the unit is for: one quoted line, an embedded double or single quote is text, an embedded newline refuses; bootstrap sets it and `ctx unit objective` rewords it, a journal receipt keeping the old and new wording; a later rewording closes every earlier live rewording receipt in one `CLOSES` line with the verdict `superseded: reworded again`, so only the latest stays live and the chain reads back through the closed receipts.
- the next move is not a state field: it is derived at presentation from the backlog, the first `IN_PROGRESS` task, else the first open task, open being the board's rule of every status but `DONE` (`ctx unit list` prints it); a unit with no open task has none.
- `repos:` lists affected repositories.
- `ref_sessions:` lists optional read-only reference units mounted at boot; boot loads their knowledge and active journal.

The state is refreshed as the work moves, via `ctx unit stamp`, `ctx unit objective`, `ctx unit refs`, `ctx unit close`, and `ctx unit reopen`. A legacy `next_action` line already stored is ignored by the record reads (the load, `list`, and the exact search) and erased by the next state write; a new state never carries one.

The state carries no date. Recency is journal-derived: a unit's `last_event` is the date its last main-journal item carries, so the field stays current without a state write and `session.list` answers it. A unit whose last item carries no date answers null, and lane journals never enter the derivation. `ctx unit list` reads no journal, so it prints no date and orders its units bytewise by name.

## Backlog tasks, the declaration

The backlog holds actionable tasks as a living queue: the current declaration of work, written to be executed from no matter when the agent looks. Tasks advance, update, and drop as the work teaches; the journal holds the history; the unit objective lives in the unit state.

```text
@task auth-cookie-sessions
  STATUS: IN_PROGRESS
  OBJECTIVE: "Replace the token cache with cookie sessions"
  REFS: [entry#2026-09-12-auth-cookie-decision, finding#SESSION_TOKEN_SHAPE, file#src/auth/middleware.ts]
  DESCRIPTION ::
    context, the problem statement, and the scope
  ACCEPTANCE CRITERIA ::
    checkable conditions that say when the task is done
  IMPLEMENTATION DETAILS ::
    the specification and the execution blueprint:
    requirements to honor, decisions made, how it lands
```

Three fields carry the task's identity: `STATUS` (`TODO`, `IN_PROGRESS`, `DONE`), `OBJECTIVE`, and, when present, `REFS`. The typed verbs write only those three; a legacy record may carry another status, and it stays open: the board lists every task whose status is not `DONE`, the derived next reads it after any `IN_PROGRESS`, and `ctx unit list` prints it as stored. Three block containers carry technical substance:

- `DESCRIPTION` carries context, problem statement, and scope.
- `ACCEPTANCE CRITERIA` carries checkable done conditions.
- `IMPLEMENTATION DETAILS` carries specifications, architectural constraints, and execution blueprints.

### Semantic task operations

Agents mutate the backlog through typed CLI verbs, the only write inputs (no markdown block crosses the command interface):

- `ctx unit task add <unit> <slug> --objective="..." [--desc="..."] [--criteria="..."] [--details="..."] [--refs="a,b"]`: creates a task in `TODO` status.
- `ctx unit task update <unit> <slug> [--objective="..."] [--desc="..."] [--criteria="..."] [--details="..."] [--refs="a,b"]`: updates the given fields in place; `--refs` replaces the list and `--refs=""` clears it; an update carrying no field refuses rc 1.
- `ctx unit task start <unit> <slug>`: moves a `TODO` task to `IN_PROGRESS`; the state is not written.
- `ctx unit list [--active|--all] [--repo=<repo>]`: the pre-boot field: with no flag or `--active` each ACTIVE unit bytewise by name, with its anchor, the derived next line (`next: <slug> (<status>)`, or an explicit none form), and its objective, then the closed count; `--all` one line per unit with its status as stored and its anchor; `--repo` the units touching the repo, a repo no unit touches refusing rc 1 naming the known repos. The first listing of the day also measures what the record's storage holds beyond its documents and, when it holds any, prints the leftovers nudge after its answer: one line naming the items and bytes, the sweep's dry run as the next step, and the human's word before any sweep, never repeated that day. It replaces the retired `active` and `units` verbs.
- `ctx unit task complete <unit> <slug> --evidence="..."`: atomically moves a `TODO` or `IN_PROGRESS` task to `DONE` and records its completion receipt (`<date>-<slug>-completed`, `WHAT: "backlog/<slug>: DONE (<evidence>)"`) in the journal. The load keeps the latest receipt of the three most recently finished tasks whole and renders every other live completion receipt as one line, two spaces then `[<ANCHOR>] <entry-slug>: backlog/<task-slug>: DONE`, cut at the first colon, space, and DONE after the task slug and never by a length, with the evidence not in the line (an empty legacy anchor reads `[]`), with one `ctx unit entry show` footer; the direct board keeps every live entry whole.
- `ctx unit task reopen <unit> <slug>`: moves an `IN_PROGRESS` or `DONE` task back to `TODO`.
- `ctx unit task drop <unit> <slug> [--reason="..."]`: removes the task and records its drop receipt (`backlog/<slug>: DROPPED (<reason>)`) in the journal; an `IN_PROGRESS` task refuses (reopen it first).
- `ctx unit task list <unit> [--status=todo|progress|done|all]`: lists tasks matching the filter.
- `ctx unit task show <unit> <slug>`: prints the task's canonical block, its `REFS` included (a legacy task too, every value kept).

The storage driver enforces the status moves: any other move refuses with the task unchanged. The eight run through the shared loop: the binary hands the job in, the pure core decides, the loop takes the turn, lands one batch, and gives it back, and the binary prints and then tells the task-landing hooks through the loop's telling; a block hook after its landing keeps the write and the answer and ends rc 1 with its ERROR line. The raw block verbs of earlier releases (`append`, `amend`, `flip`, `drop`) retired in v0.55.0; each name prints its replacement.

A task marked `IN_PROGRESS` is executable as written: every needed decision lives in the task or behind an abstract reference. Placeholders (`TBD`, "similar to <task>", "as appropriate") mean the task is not ready.

## Journal events, the memory

The journal is the unit's chronological event trace and recording surface: events land as they happen, and the record only gains entries. It exists to rebuild the working context from scratch. A fresh session loads the live entries and nothing else.

```text
@anchor A12 2026-09-29

@entry 2026-09-12-auth-cookie-sessions
  ANCHOR: A12
  WHAT: "backlog/auth-cookie-sessions: DONE. Token cache retired; suite green (42/42)"
  GROUP: auth
  RHYTHM: work 6 EXECUTE
  THREAD: none
  REF: "unit#auth-sessions/lane/auth-refresh/report/claim"
  CLOSES: 2026-09-05-token-cache-introduced (done: replaced by cookie sessions)
  KNOWLEDGE: true
```

Fields on journal entries, in the canonical order every read prints and the record verbs write (an older entry stored in another order reads in this order, every value kept):

- `@entry <date>-<slug>` opens an entry block. Slugs end alphanumeric.
- `ANCHOR:` identifies the working period.
- `WHAT:` carries the event substance: what happened, the result, why the next step follows. It is one quoted line; an embedded double quote is part of the text (`record` writes it), while an embedded newline is refused on every write.
- `GROUP:` topic thread identifier, stable within the unit.
- `RHYTHM: <name> <N> <GATE>` records process milestones: the stamp of a step and gate of the named rhythm, checked through the rhythm module (`ctx rhythm show <name>` prints the rhythm; `ctx rhythm current <unit>` reads the unit's last stamp back as the rhythm in force).
- `THREAD: <what it awaits>` names external acts awaiting completion, or `none` for receipts.
- `REF: "<owner>#<path>"` grounds the event in an artifact; an entry may carry several. A reference is a full address, the owner the text before the first hash: `unit#<unit>/entry/<slug>`, `unit#<unit>/task/<slug>`, `unit#<unit>/finding/<NAME>`, a lane artifact as `unit#<unit>/lane/<lane>/<recipe|journal|report>`, a report or recipe section as `unit#<unit>/lane/<lane>/<recipe|report>/<SECTION>`, a lane journal entry as `unit#<unit>/lane/<lane>/journal/<slug>`, a store record `store#<container>/<id>`, a corpus entity `docs#<repo>/<slug>/<id>`, a workspace file `file#<path>[#<symbol>]` (`file#./README.md`, `file#base/x.sh#fn`); one token without blanks, control characters, or double quotes (an ASCII control byte such as a form feed or a vertical tab counts as a blank, and so does a Unicode blank such as a no-break space or U+2028), held by the storage library's one shape check. The verbs refuse a retired short or legacy form (`journal#`, `knowledge#`, `backlog#`, `lane#`, `lanes/`, a bare path) naming the full address `ctx migrate` would write for it, and they check each target through its owner's `get` before the write lands (the shared loop's walk after its turn for the task verbs, the verb's own check before its call and so before any lock for the others), refusing with `ERR_ENTITY_NOT_FOUND`, nothing written, in one of three lines naming the ref: a missing target (`target not found`), no module of that name installed (`owner '<owner>' is not installed`), or an installed module that answers no `get` (`owner '<owner>' has no get verb`). The data program behind a module's own door lands a full address as its caller wrote it, with no target check, as it always did. A value already stored reads as it stands until `ctx migrate` rewrites it, and `ctx unit load` warns once after its answer while a unit still holds such a form.
- `CLOSES:` or `SUPERSEDES:` closes an earlier entry by reference with a verdict word (`done`, `superseded`, `dropped`, `folded`, `harvested`, or `discarded`) and reason; a target whose live occurrence carries `KNOWLEDGE: true` takes only `harvested` or `discarded`. One line may name several targets (`CLOSES: <slug> <slug> (folded: reason)`) and an entry may carry several closer lines; every date-slug before the first spaced paren or spaced hyphen is a target.
- `KNOWLEDGE: true` flags entries for durable knowledge harvesting. A flagged entry stays live until a closer settles its harvest: `harvested`, the closing entry carrying a `REF` to the finding it landed, or `discarded`.

### Semantic event recording

Agents record events via `ctx unit record`:

```bash
ctx unit record <unit> --what="..." [--group=...] [--thread=...] [--rhythm="<name> <N> <GATE>"] [--ref=...]... [--closes="<slug> (<verdict>: <reason>)"]... [--supersedes="<slug> (<verdict>: <reason>)"]... [--knowledge] [--slug=...]
```

The command sends the current local date and time; the pure core decides the append (the active anchor from the state, the slug `<date>-event-<epoch>` with a held one taking `-1`, and `THREAD` defaulting to `none` when omitted), the shared loop lands the journal, and the command prints the entry line, the gate line, and the warning. The core asks the rhythm's owner for the named rhythm's steps and checks the step and its gate; the loop reads the effective copy, so the core never opens a rhythm file. `--rhythm` takes `<name> <N> <GATE>`, a step and gate of the named rhythm as the rhythm module resolves it (the workspace copy first, then the installed one), and the rhythm's `@rhythm` line must name its file: a mismatch refuses rc 1 (`ERROR: RHYTHM <name> declares @rhythm <declared>; a rhythm's file name and its @rhythm line must agree`), as do a missing rhythm (`ERROR: no such rhythm: <name> (ctx rhythm list names them)`), a missing step (`ERROR: RHYTHM step <N> not in <name>`), and a gate the step does not read, nothing written. A stamped write prints the next gate after its receipt, `rhythm: <name> at <N> <GATE>; next gate: <N+1> <GATE>: <outcome>`, or `rhythm: <name> at <N> <GATE>, its last gate` at the rhythm's last step; a write without `--rhythm` prints `recorded entry: <slug>` alone. `--ref`, `--closes`, and `--supersedes` repeat, one line each. `--closes` and `--supersedes` take only the explicit form `<slug> (<verdict>: <reason>)` (one or more target slugs before the parenthesis, each naming an entry the journal already holds, as in `--closes="<slug> <slug> (dropped: reason)"`), the verdict one of `done`, `superseded`, `dropped`, `folded`, `harvested`, `discarded` and the reason non-empty; a bare target list refuses rc 1 naming the form, since the closer carries the resolution itself, and a reason holding a parenthesis refuses naming the rule. A closer naming a target whose live occurrence carries `KNOWLEDGE: true` takes only `harvested` or `discarded`, any other verdict refusing rc 1 `ERR_INVALID_ARGUMENT` naming the target (`closer target <slug> carries KNOWLEDGE: true; close it harvested (with a --ref to the finding it landed) or discarded, not <verdict>`), and a `harvested` closer needs a `--ref` naming the finding it landed, `unit#<unit>/finding/<NAME>`, else rc 1 `ERR_INVALID_ARGUMENT` (`a harvested closer needs a --ref naming the finding it landed, unit#<unit>/finding/<NAME>`); both are checked at the write, nothing written on a refusal, so they bind only new closers. Every flag value lands as one line of the entry block, so a value carrying a newline (or a carriage return) is refused rc 1 before any write; the same holds for every one-line field of the typed verbs (`task` objective, refs, evidence, reason; `finding` ref and supersedes; `lane record` what, thread, slug), while the block scalars (`--desc`, `--criteria`, `--details`, `--summary`) keep their newlines as body lines. An entry already in the journal reads in the canonical layout, every value kept, and its file bytes stay as they are. One quote rule holds for every one-line quoted field (`WHAT`, a task `OBJECTIVE`, the state `objective`) on every write path: an embedded double quote is text (the typed verbs and `bootstrap` store it), and every reader returns it verbatim.

To inspect entries:
- `ctx unit entry show <unit> <slug> [--json]`: prints the entry's canonical block (every field it carries); `--json` prints the typed entry: its fields, `refs` as a list, its closers, and the closure derived by position (`closed`, `closed_by`, `close_reason`).
- `ctx unit entry list <unit> [--anchor=A<N>] [--group=...] [--json]`: one line per entry occurrence, open or closed; `--json` carries each entry's slug, occurrence, anchor, what, group, and rhythm (its stamp, null when unstamped), which `ctx rhythm current` reads.
- `ctx unit entry closure <unit> <slug> [--json]`: whether the entry is closed, and every later closer naming it with its line.

## Durable findings, the mind

Findings hold what the unit settled: validated truths, architectural decisions, and rejected hypotheses. Developing ideas stay in the journal; actionable intents take task form in the backlog.

Unlike immutable journal events, findings support full lifecycle CRUD:

- `ctx unit finding add <unit> <NAME> --summary="..." [--ref=...]... [--supersedes=...]`: adds a new finding, active until a later finding supersedes it.
- `ctx unit finding show <unit> <NAME>`: prints the finding's canonical block, with `SUPERSEDED_BY: <successor>` after its head when a later finding supersedes it.
- `ctx unit finding update <unit> <NAME> [--summary="..."] [--ref=...]...`: updates the summary, the references, or both in place when concepts are refined (either flag alone works); `--ref` repeats and replaces the whole list; an update carrying no field refuses rc 1.
- `ctx unit finding supersede <unit> <old-name> <new-name> --summary="..." [--ref=...]...`: adds the successor finding carrying `SUPERSEDES: <old-name>`, maintaining audit lineage; a missing predecessor refuses rc 1.
- `ctx unit finding drop <unit> <NAME>`: removes an invalidated finding.
- `ctx unit finding list <unit> [--active-only]`: lists all findings, optionally leaving out the superseded ones.

```text
@finding SESSION_TOKEN_SHAPE
  SUPERSEDES: TOKEN_REFRESH_REUSE (cookie sessions replaced token refresh, 2026-09-12)
  REF: "entry#2026-09-12-auth-cookie-decision"
  SUMMARY ::
    Sessions are carried in cookies; refresh-token reuse is rejected and
    must not return.
```

- `@finding NAME` opens the block with uppercase alphanumeric naming.
- `SUPERSEDES: <NAME> (reason)` records forward-only supersession.

The fields stand in the canonical order every read prints and the finding verbs write (`SUPERSEDES`, `REF`, `SUMMARY`); an older finding stored with `SUMMARY` first reads in this order.
- `REF: "<owner>#<path>"` grounds the finding in append-only artifacts (`unit#<unit>/entry/<slug>` or `unit#<unit>/lane/<lane>/report/<SECTION>`).
- `SUMMARY ::` carries the settled claim.

Findings land through the harvest of `KNOWLEDGE: true` entries: the agent forms a compact candidate, lands it when it meets the bar (`ctx unit finding add`), and the entry closes `harvested` with a `REF` to the finding; a candidate that does not is not landed, and its entry closes `discarded` with the reason.

## Full addresses and the shared get

A REF names its target exactly by its full address (@record references; the REF line above), `<owner>#<path>`, and the owner's `get` reads it, the path everything after the first hash:

- Tasks: `unit#<unit>/task/<slug>`
- Journal entries: `unit#<unit>/entry/<slug>`
- Findings: `unit#<unit>/finding/<NAME>`
- Subagent lane artifacts: `unit#<unit>/lane/<lane>/<recipe|journal|report>`, a recipe or report section `unit#<unit>/lane/<lane>/<recipe|report>/<SECTION>` (an `@<SECTION>` or `@claim <SECTION>` head runs to the line before the next column-0 `@` line, a column-0 `<SECTION> ::` head, its two colons ending the line or followed by a blank, to the line before the next non-blank column-0 line, the last head naming the section winning; the report write holds a report's sections to the same head rule), and a lane journal entry `unit#<unit>/lane/<lane>/journal/<slug>`
- Another owner's entities: `store#<container>/<id>` (`ctx store get`), `docs#<repo>/<slug>/<id>` (`ctx docs get`, the key percent encoded so an entry keyed by several words is one token too, `docs#workspace/system-map/components/store%20module`), and a workspace file `file#<path>[#<symbol>]`

```bash
ctx unit get <unit>/<kind>/<id>
```

`ctx unit get` takes `<unit>/task/<slug>`, `<unit>/entry/<slug>`, `<unit>/finding/<NAME>`, `<unit>/lane/<lane>/<recipe|report>` (whole, or one section with `/<SECTION>`), `<unit>/lane/<lane>/journal` (the whole lane journal), and `<unit>/lane/<lane>/journal/<slug>`; it prints exactly one entity whole in its canonical layout (a task with its `REFS`), never a container listing or the unit state, takes no lock, and refuses a missing entity rc 1 with a named not found, so a dangling reference reads gone.

`ctx unit resolve`, the earlier resolution verb over the short and legacy forms, is retired into `get`: a call refuses rc 1 naming its replacement. A record written before the full addresses keeps its old forms (`journal#slug`, `knowledge#NAME`, `lane#<lane>/report#<claim>`, `lanes/<lane>/...`, `journal.md#slug`) until `ctx migrate` rewrites them; the load warns while a unit still holds one.

## Moving work between units

A topic that outgrows its unit moves out in one write, never by replaying entries by hand:

```bash
ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]
```

A split is `ctx unit bootstrap <new unit> "<objective>"`, then `ctx unit transfer <unit> <new unit>` with the selection. Both units are ACTIVE. `--task` names an open task (any status but DONE, a legacy status as stored), `--finding` a finding outside every supersession chain, `--entry` an open journal entry, and `--group` every open entry of that GROUP; a value given twice, or an entry named by `--entry` and by a `--group`, is selected once, at least one selector is required, and every `--group` must select an open entry.

The transfer moves only what the target works from, and the source journal stays append only:

- Each selected entry is copied to the end of the target journal in source order, rendered canonical from its typed fields (slug, head text, extra lines, extra fields with `NOTE`, a legacy `STATUS`, `WHAT`, `GROUP`, `RHYTHM`, `THREAD`, `REF` lines, `KNOWLEDGE`), its `ANCHOR` set to the target's current anchor, one `REF: "unit#<source>/entry/<slug>"` to its original added after its own, its `CLOSES` and `SUPERSEDES` lines left off. The original stays where it is.
- Each selected task, its status kept, and each selected finding lands in the target whole and leaves the source.
- The source gains one pointer entry, appended last (`<date>-event-<epoch>`, the source's anchor, `THREAD: none`): its `WHAT` names what moved to which unit, its `REF` lines name every copy and every moved task and finding at the target address, and when entries moved one `CLOSES` line closes every moved original as `superseded` with the reason `moved to unit <target>`, so an open thread stays open only on the copy. The data function writes these closers itself, never through the record write, so the harvest verdict rule (a live `KNOWLEDGE: true` entry closes only `harvested` or `discarded`) exempts them: a flagged original closes `superseded` while its copy keeps `KNOWLEDGE: true` live, and the harvest duty moves with the copy. The pointer is the one receipt; closed history stays in the source behind it.
- Every pointer naming a moved task or finding exactly is rewritten in place in both units, as the transfer's own forward reaches (the address forward of `ctx unit migrate --forward` is not ported) (REF and REFS values, lane recipe items, the state objective, task text, entry `WHAT`, finding `SUMMARY`, lane journals, recipes, and reports), a longer slug never matched; `CLOSES`, `SUPERSEDES`, and `NOTE` lines, column 0 head and heading lines, and the state's `ref_sessions`, `repos`, `status`, and `current_anchor` lines keep their bytes, and a ref to a moved entry keeps the source address, which still resolves.
- The referrers in the other active units (REF and REFS values, lane recipe REFS, TASKS, and DECISIONS, never free text) are listed, never rewritten.

The write takes both unit locks in bytewise name order, so two crossing transfers never deadlock, and lands both units in one store batch, all or none. It prints the plan (each task, finding, and entry with its new address, the pointer, the refs forwarded in place), then `transferred: <t> tasks, <f> findings, <e> entries from <source> to <target>`, then the outside referrers one row each (`<unit> <kind> <id> <ref>`) or `outside referrers: none`. `--dry-run` takes no lock, writes nothing, and prints the same plan and rows, closing with `dry run: would transfer ...; nothing written`. A closed entry, an entry whose slug the source journal holds more than once (a legacy duplicate, reached by `--entry` or by `--group`; the line names the slug and the source unit), a DONE task, a finding in a supersession chain, a selection the source does not hold, a slug or NAME the target already holds, and a CLOSED or missing unit each refuse with one line, nothing written. Closed entries, DONE tasks, and lanes stay in the source.

## Search and snippet consumption

The record's search speaks the shared search syntax: the query first (a query cannot begin with a dash, which reads as a flag, a stated limit), the active units by default, `--all` every unit, `--unit=<unit>` any one (closed ones included, their rows labelled `closed`), and `--mode` defaulting to `exact`:

```bash
ctx unit search "<query>" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]
```

Every row carries the same keys on every driver (`module`, `container`, `type`, `id`, `address`, `snippet`, `read`, and `label` on a closed unit's rows), so a caller never branches on the backend; `--type` keeps one entity type, `--limit` caps the rows merged across the units once (default 20), `--json` answers `{query, mode, total, rows}` with `total` counting every merged row, and zero hits is an answer, rc 0. A row's `read` is always `ctx unit get <path>`, the path being the address after `unit#`. `exact`, the one mode every driver implements, means one thing on every driver: a line matches when it carries the query as a substring, ASCII letters compared without case and a column-0 comment never matching; the answer is one row per matching entity and section, in record order, its snippet the first matching line. Any other mode refuses rc 1 naming `exact` as the answerable one, on every driver: the storage contract registers `exact` alone. The unit state is never searched.

Each row's `container` is the row's artifact, which the unit module derives itself: `<unit>/backlog`, `<unit>/knowledge`, or `<unit>/journal`, and a lane row's address form `<unit>/lane/<lane>/<recipe|journal|report>`.

Agents follow a snippet-first consumption protocol:
1. Run `ctx unit search "<query>"` (with `--unit=<unit>`, `--all`, or `--mode=<mode>` as the question needs) to locate candidates.
2. Review the compact snippets and their addresses.
3. Fetch an entity whole with its row's read, `ctx unit get <path>` (or `task show`, `entry show`, or `finding show`).

When human users prompt in non-English languages (such as Turkish), agents translate conceptual terms into English search keywords before querying the record, synthesize findings from the English record, and respond to the user in their language.

## Subagent lanes

Subagents execute in isolated sandboxes. Operations are governed through the dedicated top-level `ctx lane` module:

- `ctx lane create <unit> <lane-slug> --goal=... --branch=... --writes=... --scope=... --report=...` (with the optional `--ref`, `--task`, `--decision`, `--rhythm`, `--fact`, `--substrate`, and `--replace`): the dispatcher's act: composes the recipe from the brief flags, its boundary, boot, journal, and report blocks written by the verb, creates the lane with it and an empty lane journal, and prints the dispatch prompt; stdin is never read, and a missing required flag refuses naming each with its purpose; a `--report` value is written `NAME :: what it carries`, and a value that is a name alone with no ` ::`, or whose name its address cannot carry, refuses rc 1 (`ERR_INVALID_ARGUMENT`) naming the fix, nothing written; an existing lane refuses rc 1 (`ERR_ENTITY_EXISTS`). With `--replace` the same command and flag set rewrites the recipe of an existing lane that is not started yet (its lane journal holds no item and an empty or absent preamble), every create check rerun, its journal and report kept, and prints `lane replaced: <lane> in <unit>` before the same dispatch prompt; a started lane refuses rc 1 (`ERR_INVALID_TRANSITION`) and takes a new lane, a lane that does not exist refuses rc 1 (`ERR_ENTITY_NOT_FOUND`), and `--replace` given twice refuses.
- `ctx lane show <unit> <lane-slug> [recipe|journal|report] [--json]`: prints one lane artifact (the report by default); the text view is the stored artifact, its trailing newlines collapsed to one, and `--json` carries a document in the `content` field.
- `ctx lane record <unit> <lane-slug> --what="..." [--slug=...] [--thread=...] [--ref=...]...`: appends action traces to the lane journal; a slug the lane journal carries refuses rc 1 (`ERR_ENTITY_EXISTS`), and an absent lane refuses rc 1.
- `ctx lane report <unit> <lane-slug> [--body="..." | stdin] [--json]`: writes the lane report from `--body` or stdin, printing one line with the stored size, or reads it back when neither names a body, printing the report as stored. The report reaches the driver on stdin, so a report of any size lands. A report is never empty and carries the sections its lane's recipe names in its `REPORT` block. A body that normalizes to nothing, zero bytes or only whitespace and newlines, refuses rc 1 (`ERR_INVALID_ARGUMENT`), never written and never read in its place, with `lane report: error: the report of lane X is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)`. A section line in the recipe's `REPORT` block is two spaces, a name, one blank, and two colons, the name being any `ctx lane create` admits for a `--report` section, the one shape the record's addresses take (a letter or digit, then letters, digits, underscores, and dashes, in either case), so a lowercase or dashed section is held as a capital one is (a name ending `_N` is a family, met by one or more sections named by the stem and digits; a `--report` value that is a name alone, with no ` ::`, is refused at `ctx lane create`, so every section a composed recipe names is one its REPORT block holds); each named section opens at column 0 of the body as `NAME ::` and holds content, text after the colons on its line or a line indented two spaces below before the next column-0 line, the two colons ending the line (trailing blanks and tabs aside) or followed by a blank, as the section's address reads a head, and a name given twice is judged by its last head, the one `ctx unit get` reads; unnamed sections are allowed, and a recipe naming no section gets the empty check alone. A body missing or leaving empty a named section refuses rc 1 (`ERR_INVALID_ARGUMENT`), nothing written, in one line naming every such section in the recipe's order: `lane report: error: the report of lane X lacks the sections A, B and leaves C empty, as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)` where both lists stand, `lacks the sections A, B, as its recipe names them` where only sections are missing, and `leaves the sections C empty, as its recipe names them` where only sections are empty; the data door labels the same refusals `lane.write_report`. A compliant write stores the same bytes and prints the same size line. With no `--body`, `report` reads stdin whenever stdin is not a terminal, so under an open pipe it waits for the writer to close; a stdin that yields one or more bytes is a body, while a stdin of no bytes at all keeps the read. A stopped lane still lands a compliant report: a section saying what was not reached and why is content. A script reads a report with `ctx lane show <unit> <lane-slug> report`, which never reads stdin.

A lane holds three artifacts: the recipe, the lane journal, and the report (under the posix driver the files `recipe.md`, `journal.md`, `report.md` in the lane folder). There are no fictitious lane-level status or close mechanics: lifecycle is tracked by the parent dispatch thread.

## Liveness and closure

What loads is decided by one subtraction: live = not closed. The load list comprises every journal entry whose slug no later `CLOSES` or `SUPERSEDES` names. The load then applies three weight rules without changing liveness: a finished task renders as its one line in the backlog, an older live completion receipt renders as one line in the journal, and a finding that a `SUPERSEDES` line of another finding in the same knowledge names is left out of knowledge, the same rule as `ctx unit finding list --active-only`, with one `ctx unit finding show` footer when any was left out. Each keeps the whole one fetch away and none edits the record; the successor stays with its `SUPERSEDES` line, a chain of two leaves only the last, and `finding show`, `finding list` without the flag, and `get` read every finding whole. A closer closes the entries standing before it: a legacy journal that repeats a slug (the storage driver refuses a new repeat at the write) resolves by position, so a closer closes every earlier occurrence and never one written after it; `ctx unit audit` reports such a repeat as a `LEGACY DUPLICATE SLUG` warning without failing, and `ctx unit entry show` reads the last occurrence.

Closure is a later entry naming its target. The target is never touched. The closer carries a verdict word (`done`, `superseded`, `dropped`, `folded`, `harvested`, or `discarded`), then the reason; the closer `WHAT` carries the resolution. A live `KNOWLEDGE: true` entry closes only `harvested` (the closing entry `REF`s the finding it landed) or `discarded`, whatever else resolves it: a thread that resolves or a supersession settles its harvest in the same closer, and an occurrence already closed takes any later verdict. The one exemption is the `ctx unit transfer` pointer, whose `superseded` closers the transfer writes directly: each moved copy keeps its flag live, so the harvest moves with the copy ([Moving work between units](#moving-work-between-units)).

Two kinds of open entries:
- An entry whose `THREAD` names an outside act awaits completion and closes the moment it arrives.
- A `THREAD: none` entry is a receipt: the final word on a completed fact. It stays open as the boot trail; no period end closes it.

Closers must resolve: every `CLOSES` or `SUPERSEDES` slug must name a real entry standing before the closing entry, since a closer closes only the occurrences before it. A dangling closer is flagged as an error by `ctx unit audit`, and the audit counts a target only when an entry before the closer carries it: a target only a later entry carries (an entry minted afterwards to quiet the audit, which would load forever) and a closer naming its own entry both read as dangling.

## Old fold receipts

A record written before the consolidation fold retired may hold its traces: a fold start receipt (`FOLD START v4 <unit> scope=<n> ...`, group `fold`, its plan JSON in the `WHAT`), the consolidated entries the fold lanes wrote (ordinary entries whose `REF` lines name their constituents and whose `CLOSES` lines carry the `folded` verdict), and the finish receipt (`FOLD FINISH v4 <fold-start> ...`) that closed the fold start `done`. They stay ordinary entries: the board and the load leave out every entry a closer names, `ctx unit entry list` names every one of them, `ctx unit entry show` reads each as written (its `--json` view carrying a folded receipt's closer and its `folded` reason), `ctx unit entry closure` names each closer with its verdict, and the audit reads them as any entry. A consolidated entry is an entry point, never the whole story: its refs and closers name the originals, each still read through `ctx unit entry show <unit> <slug>`. The verdict `folded` stays in the closer grammar, so a new closer may still take it. A fold left unfinished leaves its fold start live, a receipt nothing finishes now; it closes like any entry:

```bash
ctx unit record <unit> --what="the unfinished fold start closes" --closes="<fold-start slug> (dropped: the fold verb retired)"
```

## Anchors

Time is recorded by anchors. An `@anchor` line stamps one working period, a fresh context load, with its number and date alone (`ctx unit stamp <unit>`, no receipt text):

```text
@anchor A12 2026-09-29
```

A fresh unit starts at `A1`, the bootstrap's folded first anchor; each later stamp is the previous plus one. Anchors provide period ordering: `ctx unit entry list <unit> --anchor=A<N>` lists one period, and an entry's `ANCHOR` names the period it was written in. A legacy anchor that carries receipt text (`("continues A11", attention: ...)`) keeps it as content and reads back as stored. No entry loads or skips by its anchor, and age never closes anything: an entry stays live until a closure names it.

The stamped date is also a recency source: when an anchor is the last main-journal item, its date is the unit's `last_event`, the date `session.list` answers. A dated entry slug supplies the date otherwise; an anchor holding no date stamp, or a dateless last item, answers null.

## The schema as the memory boundary

Structure is what makes information survive. The agent fills information into schemas, so the schema is the boundary of what the record can remember.

The grammars share strict dialect rules:
- Typed blocks start at column 0; bodies indent two spaces.
- `::` opens a block scalar; `|` means alternation only; `[ ]` wraps optional parts; `->` means flow; `#` starts a comment.
- Whitespace is syntax: queries anchor on block starts, so misplaced indents break parsing.
- Lines end in LF: a carriage return in any field value is refused at the write (rc 1) before any storage call; a legacy line already stored with one reads without it, and the file keeps that byte until a write touches its item, which is then stored canonical.
- Spellings are contractual across tools and queries.

The schema holds the shape, the writer holds the volume. Token efficiency is the dialect, never a cap on content. Omit ornament, never substance.
