# Units and subagents

Work does not live in the conversation. It lives in a unit of work: a record that opens when the work starts, closes when it ends, and outlives every working period and compaction that touches it. When work is handed to a subagent, the same shape repeats one level down, as a lane inside the unit.

This page covers the container and the flow: what a unit is, what it holds, how its life is spent, how a boot finds it among several, and how delegated work is dispatched, traced, reported, and resumed. The field contracts themselves (the containers, their declarations, and the stored form) belong to the record page; this page cares about how the record is used.

## The unit

Everything you do belongs to a unit of work. You never manage them: you name what you want, and the agent finds the matching unit or begins a new one, and tells you which.

A unit is a record in the unit module's containers over the storage layer, read and written only through the `ctx unit` verbs. A fresh workspace starts at record format 2, which `ctx init` writes. A drawer still at record format 1 admits only `ctx migrate`, the extension commands `install`, `update`, and `list`, the extension catalog commands `add`, `update`, and `list`, `--version`, every help form, and the private hook reads; every other command refuses with one line naming `ctx migrate`. The unit opens when the work starts and closes when the work is done, not when a chat ends. Working periods come and go, context windows come and go, the unit stays.

The unit is the context boundary. When the agent works on it, it reads that unit's record and nothing else. No rule has to say "do not read the rest": the load is bounded by construction. The record is the index, and the unit's lifecycle bounds it.

The unit is also the memory boundary. A returning session loads that one unit, not the pile. Closed work stays in the record as history and stops loading, because a boot looks only at what is active. And because each unit carries its own record, unrelated threads stay apart: separate pieces of work do not merge into one another's context.

## The unit's containers

A unit is one record of the `unit` container. Beside it the unit module declares seven more containers, and the rhythm module keeps its own `rhythm` container beside the units:

| container | holds | address |
| --- | --- | --- |
| `unit` | where the unit stands: status (`active` or `closed`), objective, repos, reference units, the scope it is part of when handed out, the `rhythm_stamp` when a rhythm is in force, and its outcome once closed | `unit#<unit>` |
| `scope` | a piece of work inside the unit: status (`waiting`, `in_hand`, `concluded`, `dropped`), objective, criteria, its plan checklist, part_of, outcome or dropped_why | `unit#<unit>/scope/<name>` |
| `note` | what was said or seen, with what it is about and what it puts right | `unit#<unit>/note/<id>` |
| `wait` | something awaited from outside, with whom it waits on, what it waits for, what it is about, and whether it arrived | `unit#<unit>/wait/<id>` |
| `finding` | what is settled: a statement, its reason, what it rules out, its details, and the notes it digests | `unit#<unit>/finding/<NAME>` |
| `entry` | an old entry carried by the migration, read at its old address | `unit#<unit>/entry/<slug>` |
| `lane` | one delegated dispatch: its brief, its report, and the scope it was handed from | `unit#<unit>/lane/<lane>` |
| `journal` | a lane's journal entries, inside the lane | `unit#<unit>/lane/<lane>/journal/<slug>` |

Every record of every container carries when it was born, when it last changed, how it changed, and its version. Every change in place leaves a trace holding the record as it stood, read through `ctx unit history <address>`. A declaration record states each container's fields, status moves, and rules, and `ctx unit check <unit>` checks the unit's records against those declarations. A migrated record keeps whatever old content fitted no declared field in its `original` field, never changed.

Nothing in a unit is ever removed. A note or a wait is let go, a finding is withdrawn, a scope is dropped, and a unit is closed, each with its why, and every address still answers.

## Scopes, plans, notes, waits, and findings

A unit's work lives in its scopes. A scope is waiting, in hand, concluded, or dropped. Scopes nest through `part_of`: a scope begun in another scope is part of it.

`ctx unit scope begin <unit> <scope> --objective="..."` begins a scope in hand by default; `--criteria` states what must be shown met at its conclusion, `--description` states the context and the reach of the scope, `--details` its specification and how it lands (an empty value counting as missing), `--plan` (repeatable) starts its plan checklist, `--ref` grounds it, and `--later` begins it waiting for later, with `--part-of` said outright. What is left to do is the plan's, and neither `description` nor `details` says where a scope stands. `ctx unit scope turn-to` turns a waiting scope in hand, `ctx unit scope park` sets one in hand back to waiting and prints the line the load will read for it (its objective, `; next: <its first unticked plan line>` when one stands unticked, and `; 1 note` or `; N notes` when notes in front are about it), `ctx unit scope conclude --outcome="..."` concludes it (showing its criteria met with `--met`), `ctx unit scope drop --why="..."` drops it, and `ctx unit scope reopen` brings a concluded or dropped scope back as waiting. A waiting scope turns in hand when someone turns to it or when work lands in it: a plan line added or ticked, a part begun in it, a finding settled in it, a lane delegated from it, or a tick taken back by its update. A wait or a note about a scope does not turn it in hand.

The plan is a short checklist of steps left. `ctx unit plan add <unit> [<scope>] --line="..."` appends lines, and `ctx unit plan tick <unit> [<scope>] --line=<N>` ticks them; a line ticked twice answers rc 0 saying it is ticked already, nothing changes. A mistaken tick is taken back by `ctx unit scope update --part=plan --line=<N> --set=unticked`.

Notes are what was said or seen. `ctx unit note add <unit> --what="..."` records one, `--about=<scope>[,<scope>...]` or `none` says what it is about (nothing is assumed), `--puts-right=<note>` puts right an earlier note, and `ctx unit note update --part=about` changes what a note is about; a note's text never changes, so a wrong text is put right by a new note. `ctx unit note let-go <unit> <note|address> --why="..."` lets a note go whatever it is about. A note stays in front until a finding digests it, a scope it is about concludes, it is let go, or another note puts it right. A note about a waiting scope is counted on that scope's line in the load and shows in full once the scope is in hand.

Waits are what the work awaits from outside. `ctx unit wait on <unit> --on=human|<name> --for="..." --about=<scope>[,<scope>...]|none` opens one; `--child=<lane>` names the lane a resend wait awaits. `ctx unit wait arrived <unit> <wait> --what="..."` records what came (or the finding it rules settles in the same command, joined by `+`), `ctx unit wait let-go <unit> <wait> --why="..."` lets it go, and `ctx unit wait update` corrects its fields. A wait about a scope blocks that scope's conclusion until it arrives or is let go; a wait about no scope blocks only the unit's close. What arrives on a wait is shown as new at the next load until the owner acts there.

Findings are what is settled. `ctx unit finding settle <unit> <NAME> --statement="..."` settles one, with its `--reason` or the `--digests` notes it clears (at least one), where it was settled (`--in=<scope>`), what it rules out, who said it, and optional `--details` for what is behind the statement, how it came, its cases, and the words of the day. The statement, the reason, and what was ruled out are the truth in front whole; nothing that binds an act stands in the details alone, and a statement says when its details are to be read. A finding's details stay out of the load, where one short mark says they are present, and `ctx unit get` prints them whole; a replaced finding keeps its own details and its successor inherits none unless `--details` is passed. `ctx unit finding replace` settles a new finding that replaces one or several old ones; `ctx unit finding withdraw <unit> <NAME> --why="..."` withdraws one, and what it digested comes back in front; `ctx unit finding update` corrects its parts, including the part `details`.

Each kind has its own update: `ctx unit update`, `ctx unit scope update`, `ctx unit note update`, `ctx unit wait update`, and `ctx unit finding update`. Every update takes one labelled `--part`, one granular form (`--replace` with `--with`, `--add`, or `--set`), and exactly one of `--changed="<why>"` or `--wrong="<why>"`. The trace keeps the whole piece as it stood, and the answer lists what refers to the corrected thing (`ctx unit refers <address>` reads the same list on asking). No act marks a thing as seen again, and no load line follows a referrer. Into a closed unit only `--wrong` is accepted.

Reads: `ctx unit get <address>...` reads one or several records whole, old path forms and old addresses kept answering; `ctx unit history <address>` reads a thing's traces; `ctx unit events <unit>` reads the unit's events in order of time; `ctx unit search "<query>"` searches the record and labels what no longer stands; `ctx unit check <unit>` checks the unit's records against the declarations; `ctx unit refers <address>` names what refers to a thing; `ctx unit list` lists the units; `ctx unit diagnose` reports configuration, storage driver, and health; `ctx unit migrate --sweep` moves or deletes leftovers outside the reserved areas.

## The unit's life

A unit lives through working periods, and three acts bracket them: boot opens a period, the record moves as the work moves inside one, close ends the unit, and handoff proves the record before the context goes. The unit's own life runs from active to closed. There is no separate sweep at period end: the record changes through the acts of the work itself, and every act that writes into the unit may carry the rhythm's stamp.

### Boot

Startup check, first and short: confirm `ctx` runs (`ctx --version`), read the overlays, then load the unit until complete. Raw shell commands run through `ctx run <cmd>` (`ctx run git status -sb`); ctx verbs run directly, never through the runner.

1. Read the overlays: the workspace overlay, then the local amendments. Both are tiny; where they disagree, the workspace wins.
2. Boot unconditionally. The first message of a fresh context is the move signal whatever its shape, a question as much as a task.
3. Get the field and match. Two commands list the candidates, the units and the rhythms, and the message is read against them:

   ```
   ctx unit list
   ctx rhythm list
   ```

   A close unit match proposes continuing that unit; no match proposes a new one. The request read against each rhythm's `use when` names the rhythm that serves it, or none.
4. Propose the move and wait. The proposal names the unit and the rhythm: a propose match is asked, an auto match is stated as applying, and no match names the default design loop. Even a message that names its unit explicitly gets the proposal stated as a confirmation. The human's reply settles the unit and the rhythm before anything loads; the human still chooses the process. An explicit instruction to begin the named or immediate work and proceed is already the boot confirmation: the agent confirms briefly and proceeds without a second ask.
5. Run the load and keep calling until a page reads complete (read every page the map reports):

   ```bash
   ctx unit load <unit>
   ctx unit load refs <ref_1> ... <ref_N> [<page>]
   ```

   A page ends only before the block that would pass its line or byte budget, whatever section that block belongs to; a small unit loads in one call. The sections in order: the unit's objective and status (`active` or `closed`) with its next move; `NEW FROM OUTSIDE (shown until you act there)` for what arrived on a wait, the wait saying on whom it was and where what came is read; `PART OF <unit> <scope>` for a unit a scope is part of, and `REFERENCED <unit> (read only)` for a referenced unit, printing its scopes' lines and the first line of each standing finding with full addresses, no references, and `; details: present` appended after the statement when the finding carries details; `IN HAND` for each scope in hand in full, with objective, criteria, description, details, plan lines with ticks, the notes about it, and one `refs:` line of its references last after the notes when it carries any (a scope with none prints no `refs:` line); `WAITING (one line each)`, each line its objective, `; next: <its first unticked plan line>` when one stands unticked, and `; 1 note` or `; N notes` when notes in front are about it (for example, `find-the-drop (part of the unit): Find where the city is lost; next: copy city into the contact; 2 notes`); `OPEN WAITS` each open wait once, one whose child is a lane naming the lane as `on lane <lane>` and one whose child is a unit as `on unit <unit>`, naming each scope it is about by its id; `ABOUT NO SCOPE` notes; `FINDINGS` all and whole, each standing finding printing one `refs:` line of its references after its `said by` line when it carries any, one short mark `details: present` when it carries details, and never what it digested or the details text; `CONCLUDED OR DROPPED (one line each)`; `FROM BEFORE THE CHANGE` old entries shown apart, with a footer naming how many and the read of one whole; and one line labeled `rhythm:` carrying what `ctx rhythm current <unit>` prints. There is no section that tracks corrections since an earlier load. Every page prints one legend line after `WRITE SCOPE`, `legend: ~/ stands for unit#<unit>/ (ctx unit get prints the full address)`, and the text load (main and lane) prints the viewed unit's own `unit#<unit>/` addresses as `~/` under it; another unit's address and `file#`, `store#`, `docs#` addresses stay full, and the refs form and `--json` keep full addresses; `--json` carries `has_details` true or false on a finding and never the details text. Reference units are consulted on demand with `ctx unit load refs <ref_1> ... <ref_N>`: they stream read-only under their own banner, apart from the unit load. `ctx unit load <unit> --lane=<lane>` loads a lane for its child: the brief, the scope handed from, the unit's findings, and the open waits whose child is that lane under `OPEN WAITS` after `HANDED FROM`, with the same finding mark and no details text; a lane's journal entries are not loaded.
6. Read the rhythm in force: `ctx rhythm current <unit>` prints one line, the rhythm in force with its next gate, completed, stale, or none in force, read from the unit's `rhythm_stamp`; `ctx rhythm show <name>` prints a confirmed rhythm's body.
7. Ground check: the workspace's changes and the record's account are machine-derived facts; the record is claims. The evidence wins over the record, and a mismatch lands as work in the record in the same breath (a note, a wait, a finding, or a scope), never as a note that hides it. When the git package is installed, its boot clause adds the git specifics: `git status -sb`, the upstream delta, and git wins.
8. Continue from the unit's next move: the innermost scope in hand, else its waiting scope, in the confirmed rhythm. `ctx unit list` prints each unit's next move. At the next gate `ctx rhythm current` names when that rhythm is the one in force, else read the rhythm's first step (`ctx rhythm show <name>`); or run the default design loop when no rhythm is confirmed. The first act after a rhythm is confirmed carries its first stamp (`--rhythm="<name> <N> <GATE>"`), and every stamped write prints the next gate.

New work begins a unit instead of joining one: run `ctx unit begin <slug> --objective="..."` (optionally with `--note`, `--part-of=<unit#<unit>/scope/<scope>>`, and `--rhythm`); the verb answers `begun unit <unit>: <objective>` and the next step, begin a scope. A unit's repos are set by `ctx unit update --part=repos --set="<repos>"`; `begin` takes no repos flag. Then begin the first scope.

### Period end and close

Two distinct ends:

- Period end covers a turn, a phase, or an intermediate milestone: the unit stays `active` and continues. No sweep runs at a period end: check the open waits and the record, with `ctx unit load <unit>` read back and `ctx unit check <unit>` exiting 0; a scope's conclusion answer is the last look and the plan is tidied before a context ends. Nothing waits for the unit's end to be recorded.
- Unit close is for the whole objective: every scope is concluded or dropped and every finding stands as the outcome rests on it, or the human ends the unit. Run every installed close gate (a red gate stops the close), then `ctx unit close <unit> --outcome="..."`, whose answer names the installed close gates in one line, or none when none is installed. Close requires its outcome and refuses while open scopes or open waits about no scope stand; conclude or drop each scope and let each wait arrive or let it go first. A closed unit reopens with `ctx unit reopen <unit>`, optionally with `--changed` or `--wrong`; its close stays in its history.

### Handoff

The proof before context death. When a context is about to die (compaction, tool change, a long break): run the period-end check if it is not done, then run `ctx unit load <unit>` and read the map and the record back: the state and next move, the scopes in hand and waiting whole, what arrived on waits, the open waits, the notes about no scope, the findings, the old entries, and the rhythm line. `ctx unit check <unit>` exits 0. Resolve what this period resolved while the context is still full: notes let go, waits arrived or let go, findings settled, scopes concluded or dropped; leave open only what genuinely awaits an act outside the unit. Gaps close while the context is still full, never after compaction.

Boot is the reader; handoff is the writer's proof. Both run against the same record, from opposite sides of the context boundary.

## The field

Several units can be active at once. The field is what a boot sees: `ctx unit list` prints every unit whose status is `active`, each with its slug, its derived next line (the innermost scope in hand, else its waiting scope; or none), and its objective. `--all` includes closed units, and `--repo=<repo>` keeps the units touching a repo.

The opening message is the primary signal; the field is the cross-check. The agent reads the message against the candidates, proposes its pick (continue this one, or begin a new one), and waits for the human's word. A sweep of every unit before knowing the ask spends context on irrelevant text; matching the message first and verifying with one lookup is the boot's order.

When no unit matches, the agent begins one and says so: `ctx unit begin <slug> --objective="..."` creates the unit `active`, and the first scope begins it. Units stay independent. Each keeps its own record; cross-references between units never merge their records, and a period that closes on one unit does not touch another. A later period simply boots on whichever unit the work points to.

## Lanes, the delegated work inside the unit

When the agent hands work to a subagent, the dispatch gets its own lane inside the unit the work belongs to, created by the dispatcher from its brief. A lane is one record at `unit#<unit>/lane/<lane>` holding its `brief`, its `report`, and the scope it was `handed_from`, with its journal entries records inside it in the `journal` container at `unit#<unit>/lane/<lane>/journal/<slug>`. Nothing else is inside a lane: a child runs no scope, plan, note, wait, or finding command inside its lane, and a finding it would propose goes into its report for the parent to settle in the unit. A lane has no status, no conclude, and no reopen.

`ctx unit lane delegate <unit> <lane>` takes the brief as flags, stores the lane record and its brief, prints the dispatch prompt, and opens a wait on the child about the scope the lane is handed from in the same write. The dispatcher does not compose the brief by hand: `ctx unit help lane` names each flag with its purpose. A brief that changes before the subagent starts is rewritten whole by `ctx unit lane delegate <unit> <lane> ... --replace`, never twinned into a new lane; once the lane has started, the replace refuses and a changed brief takes a new lane.

Delegation is first-class; an orchestrating agent is the clearest example, not a special citizen: it learns from every report while its own context stays lean, and the detail never enters its window.

The memory is in the record, so nothing depends on the subagent surviving. If a subagent stalls or dies, its lane still holds the brief, the journal entries written so far, and the report so far. A re-dispatch resumes from the lane, continuing from its stopping point, never rebuilding from scratch. A crash costs the dispatch, not the work.

One writer per surface: the parent owns the unit's record, and the child writes its lane's journal entries and its report through the lane verbs. The child never writes the unit's own scopes, notes, waits, or findings; the dispatcher never mines the child's journal for what the report should carry.

The lane does the containment work. It is a derived structure: write isolation, auditability, and crash resumption fall out of the lane itself, and the standard journal grammar applies inside. Nothing extra needs remembering, and `AGENTS.md` stays lean.

*In practice:* an enrichment subagent hit a harness concurrency limit and died mid-edit. A fresh instance read the action trace, verified the unjournaled edit against git, and continued without rebuilding. The seam held because the lane, not the conversation, carried the state.

## The subagent contracts

What makes subagents portable between agents is a contract: the subagent's own obligations, and what the dispatcher owes back.

### The brief, and the subagent's boot

The brief is the dispatcher's slice of the record: the dispatcher gives it as the flags of `ctx unit lane delegate`, the verb composes and stores it, and the child reads it with `ctx unit get unit#<unit>/lane/<lane>/brief`. It slices the parent's attention into exact references (entry slugs, addresses, artifact symbols) and isolated facts one per line; broad folder dumps are forbidden. It sequences the scope steps with their exit conditions and fences writes with an explicit scope. It also names the active branch or worktree the subagent works on, so the subagent knows where to edit and commit; its working root sits in the write scope. A message brief dies at compaction; a brief in the record survives, and that persistence is the audit trail.

The brief is stored as the lane record's `brief` block, in the record's one `key: value` line grammar: `goal`, `branch`, and `writes`; an optional `rhythm` line when `--rhythm` is given; repeated `task` lines, each a scope address `unit#<unit>/scope/<slug>` (an old `unit#<unit>/task/<slug>` address is still accepted), then repeated `decision`, `ref`, `scope`, and `fact` lines, and an optional `substrate` line; then the fixed blocks the verb writes itself, one line each: `boundary` (the `/tmp` and permission prompt rule with the lane's scratch folder, the runner rule with the rule that no background process is left running and a hung command is stopped, never abandoned, the record door: the lane journal and the report plus only what the write scope adds, and the rule that a decision within this brief is the child's to decide and journal while a wall or a decision beyond the brief stops the lane and reports), `boot` (the law layer and both overlays, the lane load `ctx unit load <unit> --lane=<lane>`, the brief address `unit#<unit>/lane/<lane>/brief`, every reference, and the load receipt), `journal` (`ctx unit lane record <unit> <lane> --what ... --ref ...` at action granularity), and `report` (`ctx unit lane report <unit> <lane>`, the whole report on standard input in the `NAME ::` section grammar, landing whatever the outcome); then one `report` line per `--report` section as `report: NAME :: what it carries`. The dispatch prompt names the lane load, `ctx unit load <unit> --lane=<lane>`, as the read of the brief, gives the brief address `unit#<unit>/lane/<lane>/brief`, and names no old alias. A workspace or personal rule (an install rule, a writing rule) rides `--fact` or `--writes`.

Before any work, the subagent boots read-only: the overlays, the unit's record as its lane load shows it, the brief, and every reference the brief names. Its first journal entry is the load receipt: the refs loaded ride as `--ref` lines on that entry (`ctx unit lane record --ref`, repeatable), never one per line inside the one line `--what`. An unresolved reference is a defect in the brief; the subagent stops and reports it, never working around the gap.

### The subagent journal

The subagent journals at action granularity as things happen (`ctx unit lane record`), never batched to the end: every state-changing action (a file written, a raw shell command with a non-obvious result), every claim formed, every decision point taken, every drift notice. Each entry carries the action, its result, and why the next step follows. Raw shell commands run through `ctx run <cmd>`; ctx verbs run directly. Only a brief's final receipts may batch, at its closing step.

Granularity is judged by what a fresh reader needs, never by a count. The moments that carry the most: the load receipt; a read or discovery that changes the plan; a decision with the alternative refused and why; a drift, a wall, or a deviation; a commit, the anchor a continuation resumes from, with the state of the tree; a claim the report will rest on, written when it forms; and anything tried and abandoned that a continuation might repeat. Those name the highest value and never a ceiling: a writer adds any other moment a reader would need, because a closed list teaches a lane to write those and stop looking. The dispatcher measures rather than defines: the entry count, the commits, the distinct decisions, drifts and abandoned attempts the report names, and whether the receipt precedes the first commit, recorded when the phase closes; a journal that cannot answer what was tried and abandoned reads thin and is fixed in the same breath, and a long journal carrying nothing reads the same way. The instrument flags; it never proves the journal good.

The journal is the audit trail and the resumption surface. It says where the work stopped and why the next step followed, which is exactly what a fresh instance needs to continue. Its entries are read through `ctx unit get unit#<unit>/lane/<lane>/journal/<slug>`.

### Drift and steering

A decision inside the brief is the subagent's to make, and it journals it. A wall, or a decision beyond the brief, is drift; it is never improvised past. A raw shell command run without `ctx run` is drift too, as is a write outside the declared roots. The subagent stops and reports what it found, where it stands, and where it drifted. Where the harness supports a steering channel, the subagent pauses and asks; where it does not, it stops gracefully. Either way the report and the journal land, so a steer continues a live subagent and a re-dispatch resumes a dead one.

The contract names no channel: steering is a harness capability, and plain files are the portable part. What the convention owes is the stop, the report, and the resumable lane.

### The report

The report is the dispatcher's only window into the dispatch, landed with `ctx unit lane report <unit> <lane> < report.txt` (the whole report on standard input, any size). It complies with its brief: a body that is empty or holds only whitespace and newlines is refused, and so is one that leaves a section the brief names missing or empty, each section opening at column 0 as `NAME ::`, the two colons ending the line or followed by a blank as the section's address reads a head, with its text on that line or its body indented two spaces below. Sections beyond the brief's are kept as written, text before the first section head is kept under `REPORT` (`BODY` when a section is named `REPORT`), and a section name given twice is judged by its last head. Within that shape it must be self-sufficient: each claim carrying its grounding (a file and symbol, a command and its output, or a record reference), verbatim evidence, the structural detail the dispatcher needs to re-verify and decide, and what was skipped and what rests on inference. A stopped lane still lands a compliant report: a section saying what was not reached and why is content, and a report that stops there is a report, never a reason to leave the artifact empty.

Landing the report is the lane's return: it closes the parent's wait on the lane as arrived, naming where the report is read (`read at unit#<unit>/lane/<lane>/report`), and the parent's load shows it as new until the parent acts there. A later report written replaces the previous one with a trace; an identical report writes nothing and answers unchanged. The dispatcher reads the report whole, no exception; an unread part wears the look of review. A lane sent out again gets a new wait by `ctx unit wait on <unit> --on=<name> --for="..." --about=<scope> --child=<lane>`, and its next report lands on that wait.

A lane's reads say what is there. A report never written refuses rc 1 with a named error, `refused: get: lane report unit#<unit>/lane/<lane>/report is not written yet; write it (ctx unit lane report <unit> <lane>)`, at its address, by the old path, in the machine form, through `ctx lane show` and `ctx lane report` view, and in history with its own `refused: history:` line; a report section absent from a written report, or asked of an unwritten one, keeps `names nothing`. A lane's journal with no entries answers one line, `unit#<unit>/lane/<lane>/journal: no journal entries yet`, rc 0, and its JSON form is `{"address":"unit#<unit>/lane/<lane>/journal","container":"journal","name":"<lane>","entries":[]}`. Once entries stand, the journal JSON carries its `entries` array in stored field order, and a report section's JSON is the section alone: `{"address":"unit#<unit>/lane/<lane>/report/<SECTION>","container":"lane","name":"<SECTION>","text":"..."}`.

A subagent that cannot write its report returns the artifact verbatim: nothing before it, nothing after it, and the dispatcher persists it byte-clean.

### Dispatch discipline

- The dispatcher reads the report, never the subagent journal. A thin report triggers a re-dispatch, never journal-mining.
- The dispatcher never runs raw exploration. The line is drawn by boundedness, never by command name: a lookup with unbounded output whose target it does not already hold (a grep, a find, a read to locate, an unbounded record sweep such as `ctx unit search "<query>" --all` or a high `--limit`, a census, an earlier brief read to learn how to brief) runs in a lane and comes back as a report, so the exploration never fills the dispatcher's context with what it did not need. A bounded lookup is the dispatcher's own read and is never delegated: the docs map (the index, an owning doc, and a ranked, capped `ctx docs query`) and a default `ctx search`, capped per module, exist to give it the whole picture compactly, so docs-first stays wholly its own. Its other own reads are named targets (the boot, `ctx unit get <address>`, `ctx unit load <unit> --lane=<lane>`, `ctx unit get unit#<unit>/lane/<lane>/brief`) and the re-run of a command a report names. Where the harness cannot dispatch a subagent, the agent explores in place.
- A subagent's "passed" is never the gate. The dispatcher re-verifies the load-bearing claims by re-running the commands the report names. *In practice:* a subagent reports that nothing uses a field; the dispatcher re-runs the report's own command and sees it return nothing, but the command searched one spelling, so the doubt goes to a fresh lane, which searches case-insensitively with every separator spelling and finds the field in use. The absence claim dies; the fresh lane's search was the gate.
- Subagents run in the background: the turn ends at launch, and the conversation never blocks on a subagent.
- Parallel subagents are only for independent domains. Shared state or ordering means sequential, however tempting the fan-out.

Every dispatch is in the unit's record as its lane and its wait (`ctx unit events <unit>` reads the lane delegated event and its journal and report entries), and its report answers at the lane's address.
