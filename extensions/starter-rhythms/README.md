# starter-rhythms: the work and debug rhythms to start from

The starter-rhythms extension packages two rhythms, `work` and `debug`, with a
plain-language explanation of each. A rhythm is a named order of gates for a
kind of work. The convention ships one builtin rhythm of its own, `authoring`,
for writing an extension; the rest are your team's choice, or the agent's
proposal on its trigger. These two are the starting set: snapshots to copy, and
edit the copies into your own.

## What it offers

| rhythm | applies when | activation |
|---|---|---|
| `work` | a work request arrives and no other rhythm matches | `auto` |
| `debug` | a failure needs a root cause (a bug, a flaky test, unexpected behavior) | `propose` |

## Adoption

The package installs its rhythms part into the extension root on the human's
go at the act:

```sh
ctx extension install starter-rhythms
```

The install writes the two rhythms as the extension's rhythm records (keyed
`starter-rhythms/work` and `starter-rhythms/debug`), where `ctx rhythm list`
reads them. To own and edit a rhythm, write the workspace's own copy with
`ctx rhythm write <name> < rhythm.txt`, where `rhythm.txt` is the text
`ctx rhythm show <name>` prints: the workspace copy stands above the
extension's copy, and the list labels such a copy as shadowing the installed
one. `ctx rhythm remove <name>` marks the workspace's copy out of use without
burning its name: a shipped copy under it shows again, and a later
`ctx rhythm write` brings the same record back. Onboarding offers this
extension when a team brings no rhythm of its own, and keeps
`.contexture/catalog/` as the workspace catalog copy while
`.contexture/ONBOARDING.md` is removed at adoption close. The upstream copy
stays the distributable one: workspace edits never travel back.

## The work rhythm

`work` is the default rhythm: it applies when a work request arrives and no
other rhythm matches. Its activation is `auto`: the agent applies it on
trigger without a separate ask, because this is the rhythm work usually needs.

### What it costs, and who it fits

This rhythm is token-heavy by design: one unit of work moves through several
subagents (recon, grounding, execution, review) and each subagent is a fresh
context that reads the record instead of dragging the history along. That costs
tokens, and buys two things: strong context management and redundancy.

It is strongly recommended for cheaper, decent models. The structured flow and
the independent verification close much of the gap to frontier models: the same
quality of output is reached through redundancy instead of raw model power.
Frontier models run it fine too; for them it is mostly discipline, not
necessity.

### The gates, in plain words

1. GATHER: collect the request: what the human wants, the constraints, and
   where the answers live. Facts come from the record first (`ctx unit load`),
   the repository for what the record lacked; a recon subagent can do this at
   scale. The gate closes when the facts and the open questions are on the
   table.
2. DISCUSS: talk it through with the human. Facts, constraints, decisions, and
   reversals are recorded as notes as they surface (`ctx unit note add`), and a
   wait opens where the work awaits someone (`ctx unit wait on`), so the
   conversation leaves a trace the next agent can read.
3. DECIDE: the human's verdict on the specification. The plan lands in the
   record as scopes begun (`ctx unit scope begin`): each scope carries its
   objective, its criteria, and its plan lines, the specification and the
   execution blueprint among them.
4. GROUND: independent subagents check the plan against the record and the
   repository before anything is built. Mistakes surface here, not mid-build,
   and a correction returns through the scope's own update with changed or
   wrong (`ctx unit scope update`).
5. AMEND: the corrections land in place through each kind's own update, saying
   changed or wrong with its why; anything material goes back to the human.
6. EXECUTE: one subagent per scope (small same-shape scopes batch), each
   delegated as a lane (`ctx unit lane delegate`), parallel where independent.
   Plan lines tick as steps finish (`ctx unit plan tick`). Each change lands
   with its own checks.
7. GUARDS: the mechanical checks run green before any review: `ctx unit check`
   over the unit's records, `ctx docs audit` over the corpus and `ctx docs
   check` over the delta where the workspace keeps a corpus, the framing leak
   check, and whatever the change carries.
8. REVIEW+HARDEN+VERIFY: one fresh subagent reviews independently, findings
   are settled (`ctx unit finding settle`) and fixed, and the guards are proven
   again.
9. LAND: one act once the gates are green, after the human's sign-off. Where
   a project lands through a code review flow, its own rhythm takes over here.
10. SETTLE: what the work taught is settled as findings (`ctx unit finding
    settle`, or `ctx unit finding replace` for one it changes), notes no longer
    in front are let go (`ctx unit note let-go`), and the check (`ctx unit
    check <unit>`) reads clean.

### What it looks like in practice

Someone asks for a change. The agent gathers the facts, asks the questions
that only the human can answer, and records the verdict as scopes begun with
their criteria and plan lines. Notes and waits hold what the conversation
revealed; a ground subagent proves the plan, execution subagents work each
scope in a lane and tick the plan, and a fresh subagent reviews it. Each scope
concludes with its outcome once its criteria are met, the unit closes with its
own outcome, and the change lands as one act.

## The debug rhythm

`debug` applies when a failure needs root-cause: a bug, a flaky test, an
unexpected behavior. Its activation is `propose`: the agent recognizes the
trigger and proposes the rhythm before applying it; the human confirms.

It is a light, single-context loop: unlike the work rhythm, it does not need
several subagents: one focused agent, one gate at a time, is the shape.

### The gates, in plain words

1. REPRODUCE: make the failure happen on demand and write it down as a note
   with its ref (`ctx unit note add`). Read the error whole. Check what the
   record already knows (`ctx unit load`) before touching anything; the
   reproduction comes first, a fix without one is a guess.
2. TRACE: follow the failure back to its original trigger. Check what changed
   recently and instrument the boundaries the data passes through.
3. HYPOTHESIS: one minimal idea at a time, and state what it predicts before
   testing it. Three failed fixes in a row is a signal: stop and question the
   architecture with the human.
4. FIX: fix the root, never the symptom. Add defense at other layers where
   the failure warrants it, and land the fix with its note and the finding it
   settles (`ctx unit finding settle`).
5. VERIFY: the reproduction now passes, regressions are checked, and the
   evidence is fresh; the mechanical checks where the change carries them
   (`ctx unit check`, and `ctx docs audit` and `ctx docs check` where the
   workspace keeps a corpus).
6. SETTLE: the finding the fix taught is settled or replaced (`ctx unit finding
   settle`, `ctx unit finding replace`), notes no longer in front are let go
   (`ctx unit note let-go`), and the check (`ctx unit check <unit>`) reads
   clean.

### What it looks like in practice

A test fails intermittently. The agent reproduces it, records the note with
its reproduction, traces it to a shared helper that never resets its guard,
proposes the one-line fix, and proves it by re-running the reproduction and
the suite.

## Needs

None beyond the base: the extension is plain markdown, with no scripts and no
dependencies. The base's rhythm module (`ctx rhythm list`, `show`, `current`,
`write`, and `remove`) reads the rhythms as records: the installer writes an
extension's rhythm files as its extension records, and `ctx rhythm write`
writes the workspace's own copy; the grammar is checked when a rhythm is
written.

## Contributing

Change the rhythms here, in the upstream copy, and keep this README's gate
glosses in step: they are the plain-language view of the files. Packaging,
naming, and the test convention are in `docs/extensions.md`.

## Notes

- Gates close by their artifacts, never by memory. A scope concludes with its
  outcome, a finding is settled with its statement and why, and a plan line
  ticks when its step is done; `ctx unit check` holds the unit's records to
  their declarations.
- The record is the work's durable memory, what a fresh context resumes from;
  it holds the reasons, the open threads, and the evidence.
- This README is the extension's explanation; the package writes its rhythms
  as the extension's records at install, and your team's own copy is the
  workspace's rhythm record written with `ctx rhythm write`.
