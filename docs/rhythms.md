# Rhythms

The record turns memory into records; a rhythm does the same for process. A rhythm is a named order of gates for a kind of work: it tells the agent the order of the steps and what each must produce. Contexture ships one builtin rhythm, `authoring`, the extension authoring flow. Your team chooses the rest, or the agent proposes one on its trigger.

## What a rhythm is

A rhythm is a record your workspace owns, kept in the rhythm module's one container `rhythm` in its own namespace beside the units and tied to no unit. One record stands for each copy: the workspace's own copy keyed `<name>`, an extension's copy keyed `<extension>/<name>`, and the builtin `authoring` rhythm stays in the binary with no record. What it holds is a name, the situations it serves, how it activates, an ordered list of steps, each with a gate and the outcome it must produce, any standing lines, and its status (`in_use` or `out_of_use`). A fresh workspace starts at record format 2; a drawer at record format 1 is moved by `ctx migrate`, which turns the workspace's and the extensions' rhythm files into records and carries each unit's last stamp into its `rhythm_stamp` field. A rhythm file holding no `@rhythm` line is no rhythm: the migration leaves it in place, names it in the dry run, and never removes it.

Rhythms complement your harness's skills and features rather than replace them: skills add capability, rhythms add shape, and one can carry the other. Contexture owns two layers, the record and the process; your task skills run untouched unless they contradict one of the two. When nothing matches, the default design loop stands in.

Placement matters as much as shape. Per-turn surfaces carry interaction rules only; work patterns are rhythm material, and a workflow written into the loader taxes every turn while one written into the generated law layer taxes every boot. The boot reads the rhythm list, each rhythm's trigger and activation; a rhythm's body loads when the rhythm is confirmed.

## The grammar

A rhythm is written in the same dialect as the records: typed blocks at column 0, bodies indented two, contract words spelled once.

```
@rhythm <name>
  use when: <the situations it serves>
  activation: propose | auto
  1. GATE: outcome
  2. GATE: outcome
  ground: <an optional standing line>
```

`@rhythm <name>` opens the block. `use when:` carries triggers only, never a summary of the workflow: a summary becomes the shortcut an agent follows instead of the steps.

`activation:` decides how the rhythm starts. `propose` is the default: the agent recognizes the trigger and proposes the rhythm before applying it, and the human confirms. `auto` is the team's explicit opt-in: the agent applies the rhythm on trigger without a separate ask. Either way, the acts inside still pass the interaction gates.

Each step is one line, the form `N. GATE: outcome`. The gate names the point in order; the outcome says what must be true when it closes. Steps reference the record's artifacts by name (the unit, the scope, the finding, the outcome); they never restate an artifact's grammar, and they never prescribe the content of the work. Optional standing lines after the steps are a two-space indented `<name>: <text>` line, such as the shipped work example's `ground:` line naming where the standards live.

Keep the text minimal. A rhythm may carry as much as a skill would, but structured and denser than prose: typed blocks carry meaning per token, and prose is where misreadings live.

The rhythm module checks the grammar at every write: `@rhythm <name>` at column 0 whose name matches the operand, `use when:` non-empty, `activation:` `propose` or `auto`, one or more numbered steps `N. GATE: outcome` numbered 1 to N in order, each gate upper case letters, underscores, or plus and unique in the rhythm (so `REVIEW+HARDEN+VERIFY` works and `TRACE & ACCUMULATE` does not), each outcome non-empty, and standing lines after the steps. The generated stamp hint line that `ctx rhythm show` prints is accepted and ignored on input, so the text show prints round-trips whole; trailing blank lines are tolerated. A malformed text is refused when written, a malformed record standing from an older write is named and refused at read, and `ctx rhythm write` repairs a malformed standing workspace record, its trace keeping the old raw bytes whole.

## The five commands

`ctx rhythm` is the rhythms' home, with five commands over the `rhythm` container.

- `ctx rhythm list` prints one line per effective rhythm in shadow order: `<name> | <origin> | use when: <trigger> | activation: <propose|auto>`, followed by the select line that says what to do with them. The origin label reads `workspace`, `workspace, shadows the extension copy`, `workspace, shadows the extension and builtin copies`, `workspace, shadows the builtin copy`, `extension`, `extension, shadows the builtin copy`, or `builtin`. A workspace copy shadows an extension copy, an extension copy shadows the builtin, and among extension copies the extension name in byte order first wins. An out-of-use workspace copy is not listed and the copy under it shows.
- `ctx rhythm show <name>` prints the copy in effect from its fields in today's text layout: the `@rhythm <name>` block with `use when`, `activation`, the numbered steps in order, and the standing lines, then the generated hint line `stamp: pass --rhythm="<name> <N> <GATE>" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)`. The hint line is generated from the fields and never stored; a builtin copy prints from the binary's builtin text in the same layout.
- `ctx rhythm current <unit>` reads the unit's `rhythm_stamp` field and prints one line: `rhythm in force: <name> at <N> <GATE>; next gate: <N+1> <GATE>: <outcome>`, today's completed line `rhythm completed: <name> at its last gate <N> <GATE>`, the stale line when the stamp matches no step of the effective rhythm (when a copy is in effect it ends `read it: ctx rhythm show <name>`, and when none is it ends `no copy of <name> is in effect now: write it again (ctx rhythm write <name>)`), or `rhythm none in force in <unit>: the design loop runs until the human confirms a rhythm (ctx rhythm list)`. The unit's load prints this same line labeled `rhythm:`.
- `ctx rhythm write <name> < rhythm.txt` makes or replaces the workspace's own copy whole from standard input, in the exact layout `ctx rhythm show` prints. The first write creates version 1; a replacement is the next version with an earlier copy kept in the trace, and a write onto an out-of-use copy answers `it is back in use`. A malformed standing workspace record is repaired by the same write: the new version-one copy lands under a condition on the old raw bytes and its trace keeps those old bytes whole. No command writes an extension's copy or the builtin's.
- `ctx rhythm remove <name>` takes the workspace's own copy out of use: its status becomes `out_of_use` in place with one trace holding the version as it stood, the record is kept, no name is burnt, and a copy under it, if one exists, shows again. A later `ctx rhythm write` brings the same record back to `in_use`. On a copy already out of use it answers rc 0, `rhythm <name> is out of use already; nothing changes`. No command marks an extension's or the builtin's copy out of use: an extension's copy is removed by the extension's uninstall, and the builtin stays in the binary.

The installer writes an extension's rhythm files as records on install and update and removes them on uninstall, untraced like the declarations it writes. A workspace with no own or installed rhythm prints the builtin authoring line and the select line rc 0, so a bare base-only install still boots.

## Activation and selection

At boot the agent runs, beside the unit listing:

```
ctx rhythm list
```

One line per effective rhythm comes back, carrying what selection needs, then the select line that says what to do with them:

```
<name> | <origin> | use when: <trigger> | activation: <propose|auto>
...
select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>
```

A bare base-only workspace lists only the builtin `authoring` line before the select line. A workspace copy of a shipped rhythm lists with origin `workspace, shadows the extension copy` (or `workspace, shadows the extension and builtin copies`), and an installed extension's copy lists with origin `extension`.

A name in more than one copy lists once: the workspace copy stands above the extension's copy, and an extension copy stands above the builtin. The boot reads the list with the units (step 3 of the boot) and its proposal names the rhythm beside the unit (step 4): a propose match is asked, an auto match is stated as applying, no match names the default loop; the human's reply settles both, and every new work request's restate names the rhythm too. `ctx rhythm show <name>` prints a confirmed rhythm whole, then the generated stamp hint line that advances it, and `ctx rhythm current <unit>` names the rhythm in force and its next gate.

## The invariant boundary

A rhythm replaces scope progression only. The record's invariants hold across every rhythm: notes land as things happen and as decisions, reversals, constraints, and waits surface; findings settle as decisions; scopes move through waiting, in hand, concluded, and dropped with their plans and outcomes; waits open and arrive. The record is not a rhythm's business: a rhythm never restates what the core already records, and extra recording rules belong to an overlay.

The rhythm's own mark is one stamp: the unit's `rhythm_stamp` field, a block of `name`, `step`, and `gate`, set or replaced whole by `--rhythm="<name> <N> <GATE>"` on any act that writes into the unit and on `ctx unit lane delegate`. The stamp is checked against the copy in effect: the workspace's own record first, then an extension's record (the extension name in byte order first), then the builtin `authoring` rhythm the binary carries. An act's answer prints the next gate after it lands (`rhythm: work at 6 EXECUTE; next gate: 7 GUARDS: ...`, or its last gate at the last step), so the next step is in front of the agent at every stamped write, and `ctx rhythm current <unit>` reads the unit's stamp back as the rhythm in force. Gates and the human's yes are a step's own words and the laws, nothing stored: no gate flag or yes flag stands on any act.

Gate closures follow the same discipline: a gate closes by the artifact its outcome names. DECIDE closes by the human's verdict settled as a finding or written into the scope; VERIFY and LAND close by the scope's conclusion carrying its outcome with its criteria shown met, and its evidence in the record; SETTLE closes by the findings landed and `ctx unit check` reading clean. A gate closed by memory is debt.

## Authoring

Write the smallest text that shapes the work. The contract has three clauses, and they converge agents with no examples in context: never re-specify grammars, never prescribe content, one line per step (`N. GATE: outcome`). In the measured series, a prose rhythm lost its gates at 222 tokens; an agent given only the clauses produced the form clean at 130.

Author empirically. State a positive recipe rather than a prohibition, because a prohibition tends to produce the unwanted content it names. Start from the workflows your workspace already runs: the step-by-step patterns found in an instruction stack are the first rhythm candidates, and onboarding proposes them for extraction when it presents the installation plan. Write a workspace rhythm through `ctx rhythm write <name> < rhythm.txt`; when no team rhythm emerges, the starter-rhythms extension is offered as the starting set.

## The default design loop

When no rhythm is invoked, the agent runs the design loop:

```
1. DISCUSS: explore problem space; grounded questions resolve intent
2. DECIDE: human verdict settles; a finding settles in the unit (ctx unit finding settle) and what was said lands as a note when it decides, reverses, or states a constraint
3. BACKLOG: intent updates the scopes (ctx unit scope begin, ctx unit plan add); the move is the innermost scope in hand, else the first waiting scope, and ctx unit list derives it
4. EXECUTE: work the scope in hand; drift updates the scopes and the plan in the same breath (ctx unit scope update, ctx unit plan tick)
5. VERIFY: the scope's criteria proven; conclude it with its outcome (ctx unit scope conclude); notes it digests leave the front, findings settled in it stay
6. SETTLE: let go notes no longer in front (ctx unit note let-go) and settle what was learned (ctx unit finding settle or replace); ctx unit check <unit> reads clean
```

This is the fallback, not the frame: a human rhythm replaces the progression when one is invoked.

## The shipped rhythms

The builtin `authoring` rhythm is the extension flow: it walks what and language, the declarations agreed with the human, the skeleton, the build, the check, a scratch try, and the install on the human's go. It lists as `builtin`; a workspace or extension rhythm named `authoring` shadows it, so a team can replace the flow's steps without losing the name.

The starter-rhythms extension ships two rhythms as files at `extensions/starter-rhythms/.contexture/extensions/rhythms/`, explained in its README; installing the extension writes them as rhythm records keyed `starter-rhythms/work` and `starter-rhythms/debug`, where `ctx rhythm list` reads them and lists them with origin `extension`. It owns the installed generic `work`; docs-discipline ships `docs-authoring` and `docs-drift` as records keyed `docs-discipline/docs-authoring` and `docs-discipline/docs-drift` and keeps its docs-shaped `work` variant as reference material under `extensions/docs-discipline/docs/work.md`, for a workspace that wants the docs default.

`work` applies when a work request arrives and no other rhythm matches, with `activation: auto`. It is token-heavy by design: one unit of work moves through several subagents (gather, ground, execution, review), and each subagent is a fresh context reading the record instead of dragging the history along. That buys context management and redundancy, and it is strongly recommended for cheaper, decent models: the structured flow and the independent verification close much of the gap to frontier models. Frontier models run it as discipline rather than necessity.

`debug` applies when a failure needs a root cause (a bug, a flaky test, unexpected behavior), with `activation: propose`. It is a light, single-context loop: one focused agent, one gate at a time. Its first gate requires a red reproduction, recorded in a note with its reference, before any fix.

The gate glosses in plain words, the cost, and the practice notes live in `extensions/starter-rhythms/README.md`. The starter rhythms are snapshots to copy and edit; a workspace owns a rhythm by writing its own copy through `ctx rhythm write <name> < file`, which stands above the installed copy and is labeled by `ctx rhythm list` as shadowing it; `ctx rhythm remove <name>` takes the workspace copy out of use so the shipped copy shows again. Onboarding offers the starter extension when a team brings no rhythm of its own, and removes the onboarding guideline at adoption close; installed extensions stay.
