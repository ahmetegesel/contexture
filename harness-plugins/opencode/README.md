# The OpenCode plugin

The contexture plugin for OpenCode v2.7.0, ours and experimental: nothing is
promised to others. On the old record it puts the workspace's law layer,
existing overlays, the configuration, the help, and the workspace's boot
commands in the system prompt as one block; holds the three texts it intercepts
and acts only on an identical match; takes over at the agent's own first load
in a new session; replays the unit's load pages, the rhythm in force, the
tree's status, and the stamp step when the stamp config is on, as calls the
agent did not make; orders the handoff from the workspace's own law, the word
followed by the @handoff, @close, and @refresh sections and the overlay blocks
addressed to them; offers /handoff as the same handoff by hand; hands off at a
hash of the record pages or an unchanged record that cannot move; compacts with
no model call; and keeps the stretch from the order. A watch-only mode does
none of that: it places neither the block nor the replay, sends no synthetic,
requests no compaction, and stamps nothing; it builds the period's replay
read-only and logs what it would have done. The one exception is the /handoff
command's single refusal line: a person asked, and it says why it acts on
nothing. On the new record the plugin is inert: it registers nothing that takes
over and says why in one plain line, the switch and its one line under Inert on
the new record below. The activation instructions below start in watch-only
mode, which is the default the guide gives others; this workspace's committed
configuration is the one acting configuration.

The plugin is built and proven inside the units opencode-replay-plugin,
replay-plugin-fixes, opencode-plugin-rework, and opencode-plugin-handoff. The
full contract is carried at `harness-plugins/corpus-doc/harness-plugins.md` and
in the live corpus's `workspace/harness-plugins` doc. The model proof is from
the rework's order and is partial: the agent still
ran boot steps after a compaction in both arm-two runs, and the no-boot claim is
not proven (Tests and the model proof). This unit made no model run; the human's
trial after the release is the proof of the new handoff.

## Inert on the new record

The plugin is inert on the new record until it is reworked, because its replay,
stamp, and handoff were built around the old record's periods and anchors, which
the new record no longer stores; the rework is the human's own plugin unit's.
The switch is the workspace's record format, read
once at setup from `.contexture/config`: at record format 2 (an absent,
malformed, or unreadable value reads as the current format 2, and a shell-era
engine entry reads format 0) the plugin registers nothing that takes over. On a
workspace still at record format 1 under this ctx, the format gate refuses the
unit commands, so the plugin asks `ctx unit list` once for its exit code and,
when refused, goes inert with the same line. A format 1 workspace under an older
ctx answers that read, but the held copies now carry the new laws, so its loader
or composed law layer fails the held text check and the session is held with one
line before any request changes; the old-record behaviour does not run. A
shell-era engine entry reads format 0, which is not 1, so it goes inert with the
same inert-on-the-new-record line.

While inert the plugin registers no command, no tool, no law block, no replay,
no stamp, no handoff order, no idle carry-on, and no compaction hook, so
OpenCode's own compaction runs as without the plugin. It registers only one
context hook that sends, once per session, one plain synthetic line that the
user and the agent see, leaving the request itself untouched:

> The contexture plugin is inert on the new record until it is reworked: it takes over nothing in this workspace, and OpenCode's own compaction runs as without the plugin.

`src/inert.ts` holds the switch and that one hook; `test/inert.test.ts` holds
the inert behaviour with planted breaks.

```
harness-plugins/opencode/
  config.json        the product's configuration (watch only and the boot commands)
  hold/              the three held texts, byte for byte from this tree's sources
  src/index.ts       the plugin entry and wiring
  src/block.ts       the law block in the system prompt: build, place, invalidate; and the order body cut with it
  src/hold.ts        the held copies and heldSwap, the one literal read into a text
  src/texts.ts       the workspace text gate for the three held texts
  src/replay.ts      the period replay: build, store, restore, place
  src/hooks.ts       the context, compaction, idle, and prompt hooks
  src/handoff.ts     the handoff tool
  src/tool.ts        the tool spec and the shared refusal lines
  src/unit.ts        the unit tools: load, reopen, bootstrap
  src/command.ts     the /handoff command
  src/loop.ts        sealRound and continueAfterCompaction
  src/events.ts      the session event stream
  src/metering.ts    the gauge, line, and weight
  src/meter.ts       the reading file and the TUI slot claim
  src/tui.tsx        the TUI half: the footer meter
  src/state.ts       the per-session state
  src/config.ts      the config file and its defaults
  src/inert.ts       the record-format switch and the one inert line
  src/ctx.ts         the bounded ctx, cat, and git spawn
  src/boot.ts        execute.after, handing a completed call to observeLoad
  src/ids.ts         the synthetic and order ids
  src/log.ts         the JSONL log
  src/deps.ts        the OpenCode context types
  test/              the no-model tests
  drill/             the kill/restart and no-act drills
harness-plugins/core/
  src/replay.ts      the fabricated step, the order, the placement, the hashes
  src/boot.ts        parseLoadCommand: the agent's own load, never its output
  src/phase.ts       the loop state machine
  src/gauge.ts       usable, reserve, line
  src/guard.ts       nativeCheck and replayWeight
  src/weight.ts      replay tokens, room, advice, meter text
  src/watch.ts       the watch-only step line
  src/lines.ts       the word, the continuation, the plugin's boot, load, held, and guard lines
  src/sections.ts    the one heading read: a section or block by its heading
  src/session.ts     the session and loop rows
  src/retry.ts       the storage retry ladder
  test/              the no-model tests
  drill/             the watch checks
harness-plugins/sandbox/  the neutral record, the seven walls, and the wall drills
harness-plugins/proof/    the two model-proof arms and the verifier
```

## What a request carries

Every context request goes through `hooks.ts` in one order: the workspace text
gate once per session, the native-line guard once per primary session, the law
block (`block.ts#place`), and the replay (`replay.ts#place`). A lane skips the
native-line check but takes the block and the replay in front of its brief. A
held session returns before the block is placed, so nothing follows.

`block.ts#makeBlock` builds one `<contexture-block>` from ctx's real output, in
the boot's order, each output whole under its label: `ctx compose`, the composed
law layer `AGENTS.generated.md`, the overlays `AGENTS.workspace.md` and
`AGENTS.local.md` when they exist, each omitted when absent, `ctx config load`,
`ctx help --all`, the unit usage card `ctx unit help --usage begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate`,
and each `bootCommands` entry in its order. The three boot
steps the plugin runs are replaced in place by `core/src/lines.ts#bootSetupLine`,
`#bootLoadLine`, and `#bootStampLine`, and the handoff's one load step by
`#handoffLine`, through `hold.ts#heldSwap`; every other boot step and every line
of those sections, an extension's or an overlay's amendment included, stays
exactly as written, so the unit, rhythm, ground-check, derived-move, and lane
duties ride the source and never a paraphrase. The same build cuts the order's body: the word, the three sections,
and the overlay blocks addressed to them, kept for the period. The block is one
system part with `metadata.contexture.block`, replaced rather than duplicated on
every request, and byte identical across the sessions and lanes of a workspace
for as long as ctx's output is.

The loader leaves every carrier. `block.ts#stripLoader` removes the held loader
from every string text in the system list on every request, since OpenCode
rebuilds the instructions part. An instruction message whose
`metadata.instruction.paths` names the workspace's own `AGENTS.md` or `CLAUDE.md`
is dropped whole when it carries the held loader; that workspace path whose text
is not the held loader holds the session with one plain line before anything
changes. Any other `AGENTS.md` (a nested file discovered by a read) is left alone
unless it carries the held loader, and never holds the session. The combined
instructions part carries rendered sources without per-source paths, so a
differing loader there is not identified without parsing; the workspace file gate
in `texts.ts` covers the file itself, and a text hold re-checks on the next
request and clears once the workspace files match.

The block is rebuilt at a period's start (`index.ts` `onBuilt` calls
`block.ts#invalidate` on every `buildNext`), at a session's mapping (the same
hook runs in `replay.ts#completeNew`), at a restart with the stored row gone
(`hooks.ts`, `block-rebuilt` point `restart`), and on a lane's first request
(point `lane`). A rebuild from unchanged ctx output is byte identical. The
block's bytes are part of the non-replay prefix: `metering.ts` computes the room
as `recordRoom(g, config.prefixBytes + blockBytes())`. The rework's proof
workspace measured 53,046 bytes in the no-unit form and 52,969 in the unit form;
the sandbox, which carries neither a local overlay nor a boot command, measured
49,007 and 48,930. The usage card section carries the declared usage lines of
the twenty top-level new unit verbs, `begin close reopen update scope plan note wait finding lane load get history refers events search check list diagnose migrate`,
under its label; its bytes change with ctx's help output, and the meter still
reads the placed block's bytes at run time. This head's order carries the
handoff law whole.

## The held texts

The texts the plugin intercepts are plain files beside the adapter, byte for
byte from this tree's sources:

| file | bytes | source |
| --- | --- | --- |
| `hold/loader.txt` | 1,740 | `base/AGENTS.md` lines 2-6, the loader after its version line |
| `hold/boot-setup.txt` | 393 | `base/.contexture/laws/core.md` line 30, the setup step |
| `hold/boot-load.txt` | 253 | `base/.contexture/laws/core.md` line 34, the load step |
| `hold/boot-stamp.txt` | 281 | `base/.contexture/laws/core.md` line 37, the no-period-stamp step |
| `hold/handoff.txt` | 499 | `base/.contexture/modules/unit/laws` line 76, the handoff's load step |

The held boot is the three steps the plugin runs: the setup the block carries,
the load the takeover and the replay answer, and the no-period-stamp step the
plugin's own line states (the first confirmed act writing into the unit sets
the rhythm stamp). The agent's other seven steps are not held: they ride the
composed layer, and a change to them needs no plugin move. The held handoff is
one step, the load step
that reads the record again, from the unit module's law fragment because the
core law source's `@handoff` is empty. The plugin swaps that one step for its
own and leaves every other line of the @handoff, @close, and @refresh sections
to the agent. `hold.ts#heldSwap` is
the one literal read into a text: a literal replace whose search is the held
copy, with a function replacement so no dollar pattern is interpreted. An empty
held copy never matches; a text without the held bytes comes back unchanged and
reads null. The one structural read is the heading cut in
`core/src/sections.ts`: a line at the first column starting with the at sign, up
to the next such line. No handler splits, matches, searches, counts, slices, or
trims a command's text.

`texts.ts#makeTextGate` runs once per session, before the first change to any
request, and compares the workspace's `AGENTS.md` for the loader and
`AGENTS.generated.md` for the three boot steps it runs and the handoff's load
step. A missing or differing text disables the session with `state.disabled`
reason `text-<name>`, sends one line from `lines.ts#heldLine`, and places
nothing; the loader stays, no order or stamp follows, and the agent boots by
itself. An agent's boot step that changed never holds the session. An instruction message for a
loader path is held before it is dropped; the system part's held bytes are
removed on a match, and a differing loader in that part is not identified
without parsing, as above.

`test/held-texts.test.ts` pins each copy to its source and its named line range
and reads red on a one-byte plant in any held copy; the structural comparison
catches a block that grows past its range. The guard reads the source files, not
the composed layer.

## The replay

A period's replay is built once, from the steps the agent itself would run, and
stored as one exact JSON string with one sha256 in OpenCode's plugin storage
under `replay:<sessionID>`. The steps are the unit's load page by page until ctx
refuses the next page, `ctx rhythm current <unit>`, `git status -sb`, and the
stamp config's step `ctx unit stamp <unit>` last on the old record (the plugin
is inert on the new record, so this replay never runs there); a lane leaves out
the stamp step. Compose, the law
layer, the overlays, the configuration, the help, `ctx unit list`, `ctx rhythm
list`, and the boot commands are not replayed: the block carries them from ctx's
current output.

Each step becomes a real-looking shell call: one assistant message carrying the
replay marker as a text part and one tool-call part named `shell` with
`{command}`, one matching tool result carrying the marker and the command's
exact text, `(no output)` for an empty success and `Exit code: N` for a failure.
The marker rides the call and its result, so the model reads the fabricated call
as the plugin's replay, not its own; the fabricated messages are request only and
never stored in the session. A non-zero step is placed with its real output and
the replay goes on, except a failed first load page (nothing is stored and the
adapter places no replay for that session) and a failed stamp (nothing is stored
and the handoff stops).

The four starts, with the fallback in place:

- A brand new session places no fabricated message before the agent's own first
  load. Its page 1 call and result are the agent's real ones;
  `replay.ts#observeLoad` recognises the load from the command text and
  `metadata.exit`, maps the session, and `replay.ts#completeNew` builds pages
  2..N plus the rhythm, the tree's status, and the stamp after that turn's whole
  tool run. Every later request splices the same array after the load call's
  result and the sibling tool results beside it, so a turn with parallel calls
  keeps every call and result paired. When `unit_bootstrap` runs inside Code
  Mode, the inner `execute.after` event carries `codemode: true` and the turn's
  `messageID` while the request only holds the outer `execute` call's tool
  result. The adapter records a pending anchor keyed by session and message,
  then on the later outer `execute` event whose structured
  `metadata.toolCalls` names a `unit_bootstrap` for the same unit it moves the
  record's `loadCall` to the outer execute id (`replay-anchor-moved`). If the
  outer event or its metadata is missing, the inner id stays in place and
  placement still logs `replay-placement-missing`; a genuinely missing load is
  never swallowed.
- A period after a compaction places the opening line, the law block in the
  system prompt, and the whole replay in front of the stored messages, then the
  kept stretch and the continuation when due. The opening line names the boot as
  the plugin's replay; a stamped period's line adds that the load pages were
  captured before the period's stamp and the record already includes it. Since
  commit 4b9dab15 the period's boot follows the continuation line, so the record
  sits below the sentence that names it; a restart or a lane with no
  continuation keeps the boot in front.
- A lane takes the unit from its parent and puts the block before the brief, and
  places no replay at its start: the lane's own first load is the agent's real
  page 1, and `replay.ts#completeNew` builds pages 2..N plus the rhythm and the
  tree's status after it, with no stamp. The lane runs no loop.
- A restart inside a period reads the stored row and places its bytes again,
  with no command run and no second stamp. A mapped session with no stored
  replay rebuilds the period in front.

A row written by the second version carries a positive `prefix` and keeps its
split placement as stored; `core/src/replay.ts#placeMessages` reads it without
changing it. New rows store `prefix: 0`.

## The handoff and the compaction

At the line the plugin fetches the record and keeps the sha256 of the load pages
joined in page order, then serves the order as a synthetic user message, a steer
at the next step or a message at idle. The crossing is observed only once the
meter has resolved the line: a step or an idle delivered before it is skipped
and logged, so a restored loop cannot cross at the fallback, and the first cross
waits for the resolved line. The order's first line is the one word
`handoff`; under it come, whole under their headings and in this order, the
@handoff, @close, and @refresh sections of the composed law layer and then every
block of the workspace overlay and the local overlay whose heading addresses one
of those three, unmerged. The sections are cut from the layer when the period's
block is built and kept for the period (`core/src/sections.ts`). The plugin
holds exactly one step of the @handoff section, the load step, and swaps it for
its own: the gaps close now, never after compaction, and while the context is
still full improve the quality and fix what was missed; ctx unit check <unit>
exits clean; then call contexture_handoff once when the handoff's writes are
done; do not load the record again to check it; the harness compacts and reloads
the record as it stands, with no period stamp. Every other line of the three
sections stays word for word. The body ends with
one plugin line naming its origin: served by the plugin because a handoff
started, not written by the human, and it stands on its own.
A workspace's `handoffOrder` replaces the body whole; the committed
configuration leaves it empty, so this workspace receives its own law.

`/handoff` starts the same handoff by hand (`src/command.ts`): it takes a
resting loop to an open handoff with the record's hash kept and serves the same
order bytes, then the tool and the idle compaction act as after a crossing. Text
after the command is kept on the loop and sent once as the fresh period's first
user message when the compaction ends, before any continuation, so a manual
handoff can carry the next instruction in advance; no text leaves the fresh
period waiting, and a stopped session drops the text unsent. It acts on nothing,
with one plain line, in watch-only mode, in a lane, in a held session, and while
a handoff is already open. The word in a message works as with no plugin; the
command is the one start by hand that compacts.

The tool takes no entry. It re-fetches the record and accepts whether or not the
hash changed: a changed hash shows the handoff's writes landed; an unchanged one
is a closed unit, which refuses every write, or an idle unit whose sweep had
nothing to write, and the next period boots from the record as it stands. A call
with no handoff open names `/handoff`.

An accepted handoff seals the round: the next period's replay is built with its
stamp last and stored before the compaction is requested, because the run
process exits at idle. A refused stamp whose record hashes the same as before
the attempt is the record that cannot move: the period is fabricated without the
stamp step, stored with `stamped` false and its `sealedHash` set to the record
hash. The seal adopts a prepared stored period only when the unit, the start
kind, the round, and the period match and a fresh record hash equals the
period's `sealedHash`, the hash taken by `replay.ts#buildFull` after the period's
own stamp or, for an unstamped period, the record hash before the refused one. A
record that moved while the stamp was refused, or a hash that cannot be fetched,
fails the build; a record that moved since a prepared period's kill rebuilds it
(`loop.ts#sealRound`, `seal-rebuilt`). A failed loop whose stored period was
built for its round and whose sealed hash equals a fresh record hash recovers
without a new build or stamp; a record that moved rebuilds the next period once.
A row without `sealedHash` is never adopted.

Beside the handoff, the unit tools serve the unit's own verbs as one family:
`unit_reopen`, `unit_load`, and `unit_bootstrap`, behind one spec (`src/tool.ts`)
in one module (`src/unit.ts`). `unit_reopen` runs `ctx unit reopen` for the
session's unit when the human's next message continues a closed unit's work. It
refuses with no unit, in a held session, and in a lane, and its result says to
load the record with `unit_load`, do the handoff law's period-end writes for what
happened while the unit was closed, and continue without calling the handoff
tool, so a continuation never compacts. `unit_load` runs the unit's load pages
until one exits non-zero and returns the pages joined in one call, for the
re-read after a reopen or whenever the record is needed again mid-period; a lane
reads its parent's unit. `unit_bootstrap` creates the session's new unit when the
human's message starts one: it takes the slug, the objective, and the optional
repos, refuses a held session and a lane, maps the session, and returns the
unit's first load page. A session that already has a unit refuses unless `switch`
is true, the case where the message clearly starts a new unit after the old one
closed and handed off: the switch moves the mapping, starts the loop over, leaves
the old unit closed, and the new period replaces the old unit's stored row. The takeover recognises the tool's call by its name and the unit in its input and
fabricates the pages after it, as after the agent's own shell load, so the create
and the whole load are one call. Called inside Code Mode, where `execute.after`
reports the inner call id while the request carries only the outer execute
result, the takeover anchors the record's `loadCall` to the outer execute id
once the outer event's structured `metadata.toolCalls` names that
`unit_bootstrap`, reading metadata rather than result text; without the
matching outer result it leaves the inner id so placement refuses and logs
`replay-placement-missing` instead of swallowing the missing load. The load is offered in every mode, the reopen
and the bootstrap only when the plugin acts. The boot keeps the loader's own `ctx
unit load` and the takeover, so no law changes. Each description says to call the
tool instead of the ctx verb: the load for any re-read once the session has its
unit, the reopen and the bootstrap always, the load's one exception being the
first boot of a new session. The reopen's description carries the instruction to
infer from the message or ask the human whether the unit continues; the load's
names the re-read after a reopen; the bootstrap's names the new unit and the
switch.

On OpenCode v2.7.0 every tool spec carries `options`: `unit_load`, `unit_reopen`,
and `unit_bootstrap` set `codemode: false` so they are offered as direct tools
with their own names, and `handoff` sets `codemode: false` and
`namespace: "contexture"`, so its registry id and offered callable name is
`contexture_handoff` (the tool's own name stays `handoff`). The handoff order
and the handoff and `/handoff` descriptions name `contexture_handoff`.

The compaction hook answers the plugin's own compaction with one fixed short
summary from `lines.ts#summary` and no model call. It sets `metadata.keepID` to
the order message's `msg_` id (the synthetic call's return, else the exact order
text, else the last user message), so the kept stretch starts at the order. A
compaction that comes with no order before it starts no round, supplies no
result, sends no continuation, and seals a period at the round it found. The
next request opens with the opening line, the new replay, the kept stretch, and,
only for a mid-turn crossing, the one constant 52 byte continuation. An idle
crossing gets no continuation, and the idle retry ends when the compaction ends,
so a command-started handoff compacts once with no continuation to wait for. The
handoff turn is bounded at 8192 output tokens
and 24 model steps, and the order repeats once before the native fallback.

There is no limit on handoffs in a session: every crossing is ordered for as
long as the session lives, and only the stops the design names end the ordering:
the user's stop, the agent ending its turn, the guards, a failed compaction, a
storage stop.

## The fallbacks

- **The native line**: the plugin cannot read OpenCode's compaction settings at
  v2.7.0, so without a declared `nativeLineTokens` it derives OpenCode's default:
  15 percent of the window, at least 16,000 tokens, kept free (the rule in
  `packages/core/src/session/compaction.ts` at v2.7.0), which at a 1,000,000
  window is 850,000. A declared value replaces the derived one. The line must be
  at least the plugin's effective line plus the reserve; otherwise the plugin
  holds the session with one plain line and acts on nothing. OpenCode's
  compaction stays on with its line above the plugin's by at least the reserve,
  so a handoff that is never made falls to OpenCode's summarising compaction
  rather than to an overflow. This workspace's 57.5 percent line is 575,000, its
  reserve 47,500, so the required 622,500 is below the derived 850,000. If the
  human changes OpenCode's `compaction.auto` or `compaction.buffer`, declare
  `nativeLineTokens` to match; the install sets neither.
- **A handoff not made**: after the 24 step bound the order repeats once; 24
  more steps set the phase native and no more order is served for that crossing.
  The compaction hook supplies no result, so OpenCode writes its own model
  summary, and the next request opens with the fresh replay.
- **A replay too heavy**: if the replay's tokens plus the reserve reach the
  line, the plugin holds the session with one line and places nothing. The
  first model-proof line of 115,000 was too low: at period 22 the replay reached
  68,350 tokens, and 68,350 plus the 47,500 reserve is 115,850, so the guard held
  the session and no further compaction could happen. The proof's line is now
  150,000.
- **A kill or a restart**: the seal adopts a prepared stored period only on the
  hash check above, with no command and no second stamp; a period stored without
  a stamp is adopted on its recorded hash.
- **A failed compaction**: a failed loop whose stored period and record hash
  prove the compaction landed recovers to the state after the compaction
  without a new build or stamp, and a record that moved rebuilds the next
  period once; a refused stamp whose record moved, or whose record cannot be
  fetched, still fails the loop.
- **The user's stop**: no order, retry, compaction, or continuation follows
  until a new user prompt clears it.
- **Lanes**: a lane gets the block, and its own first load brings pages 2..N,
  the rhythm, and the tree's status with no stamp; it runs no loop of its own.
- **Watch-only**: no block, placement, synthetic, compaction, or stamp; the
  plugin builds the replay read-only and logs what it would have done. The
  `/handoff` command answers one plain line and acts on nothing.

## The weight and the meter

The gauge's own line is the usable window less the reserve; `lineTokens` or
`linePercent` lowers it and never raises it, and the lower of the two wins. This
workspace sets 57.5 percent, so the line at a 1,000,000 window is 575,000. The
replay is measured in bytes at build and restore and converted at
`charsPerToken` (3.74 for this record). The room is the usable window less the
non-replay prefix at 4 characters per token and less the reserve; the prefix is
`prefixBytes` (56,649 by default) plus the last placed block's bytes. A reading
above a quarter of the room gets one advice at the next idle, re-armed below the
quarter; a replay at half the room gets one plain warning and a double mark in
the meter. The footer meter appends `rec <tokens>/<room>` with a ten cell bar and
the percent; the server writes `meterPath` after every weigh and the TUI re-reads
it.

## Configuration

`config.json` sits beside the plugin source and is read at setup.

The committed file is this workspace's product configuration: `linePercent: 57.5`
and the two `bootCommands` (`ctx docs query --index` and `ctx docs query
workspace conventions`), every other key at its default, so watch only is off
and no native line is declared. At the 1,000,000 token window the gauge's own
line is 902,500 (usable 950,000 less the 47,500 reserve), the percentage line is
575,000, and the derived native line is 850,000, so the guards need 622,500 and
hold no session. The log and the meter stay under
`.contexture/tmp/opencode-plugin/`, no evidence folder is written, and no
fallback unit is named. A proof writes its own configuration into the sandbox
copy (`harness-plugins/sandbox/overlay/harness-plugins-config.json`), so no proof
reads this file for a setting.

| key | meaning |
|---|---|
| `unit` | the fallback unit a native summary may name |
| `watchOnly` | observe and log only: no block, placement, synthetic, compaction, or stamp (default false) |
| `lineTokens` | lowers the handoff line in tokens (0 = the gauge's own line) |
| `linePercent` | lowers the handoff line to a share of the model's window, never above the gauge's own (0 = none) |
| `handoffOrder` | replaces the order body whole; empty uses the word and the workspace's own law, cut at the period's block |
| `weightWindowTokens` | a named test room for the weight (0 = the model's own window) |
| `charsPerToken` | the replay's measured density (default 3.74) |
| `nativeLineTokens` | OpenCode's own compaction line; 0 derives OpenCode's default, 15 percent of the window and at least 16,000 tokens free |
| `prefixBytes` | the non-replay prefix the room subtracts (default 56,649), before the block's bytes |
| `handoffSteps` | model steps allowed between the order and the handoff tool (default 24) |
| `handoffTries` | idle retries of the order before the native fallback |
| `handoffOutputTokens` | the handoff request's output bound |
| `stamp` | run `ctx unit stamp` last in a period's replay on the old record (a lane's replay is never stamped) |
| `bootCommands` | command lines beginning with `ctx`, placed in the block after the help |
| `evidenceDir` | copies each period's replay row for a proof; empty in the product |
| `logPath` | the JSONL event log |
| `meterPath` | the weight reading file the TUI meter reads |

`childProbe` is accepted in the config type, and no surface uses it in this
version. The plugin's own ctx, cat, and git calls run directly, never through
`ctx run`, because the replay needs the record's exact bytes.

## Switch it on

Activating the plugin for real is the human's act. The configuration comes
first, then the link, then the restart. The guide starts in watch-only mode; the
acting loop is the human's later act.

1. Put `harness-plugins/` at the workspace root: copy both `core/` and
   `opencode/`; the adapter imports `../../core/src`.
2. Write `harness-plugins/opencode/config.json` with `watchOnly: true` and the
   workspace's `bootCommands`. Every other key takes its default: the line is
   the gauge's own, the log and the meter stay under
   `.contexture/tmp/opencode-plugin/`, and no evidence folder is written. This
   workspace's committed file sets `linePercent: 57.5` instead.
3. Run `harness-plugins/opencode/install-live.sh`. It runs `bun test harness-plugins`,
   copies a snapshot of `core/src`, `opencode/src`, and `opencode/hold` into
   `.opencode/live-contexture/`, and writes `.opencode/plugins/contexture.ts`
   holding `export { default } from "../live-contexture/opencode/src/index"`.
   Never point `.opencode/plugins/contexture.ts` directly at
   `../../harness-plugins/opencode/src/index`: editing development source in
   place breaks every live OpenCode session mid-edit.
4. Restart OpenCode.
5. Read the watch log. When the human is ready for the acting loop, set
   `watchOnly: false` and make the guard open: set `linePercent` to a share that
   leaves the line below OpenCode's derived default less the reserve (57.5 at a
   1,000,000 window is 575,000, reserve 47,500, required 622,500, below the
   derived 850,000), or declare `nativeLineTokens` at OpenCode's own ceiling and
   set `compaction.buffer` so OpenCode compacts there. With neither, the gauge's
   own line at 1,000,000 is 902,500 and the required 950,000 is above the
   derived 850,000, so the plugin holds the session and acts on nothing. If
   OpenCode's `compaction.auto` is off or `compaction.buffer` is changed, declare
   `nativeLineTokens` to match. The human sets OpenCode's configuration; the
   install sets neither. Restart.
6. Disable it by removing the link and restarting.

`harness-plugins/sandbox/overlay/opencode.json` shows the compaction shape the
sandbox uses; `harness-plugins/sandbox/overlay/harness-plugins-config.json` is
the proof's plugin configuration, which the sandbox writes into its copy.

## Tests and the model proof

The no-model tests run from the worktree root:

```sh
bun test harness-plugins
```

At this head the suite reads 256 pass, 0 fail, 1561 expect calls, 29 files. It
includes `test/held-texts.test.ts` (5 tests, 11 expect calls), `test/inert.test.ts`
(8 tests, the inert switch and the inert plugin on the new record), and the no-parse
rule test, which allows exactly the literal `heldSwap` replace and the heading
cut in `core/src/sections.ts`, and keeps every other parse red. The kill/restart
and no-act drills and the watch checks need no model. The landing wiring is
applied: `bun run test` and `bun run test:prerelease` run the plugin suite
first, `test:changed` selects it through the `harness-plugins` sentinel,
`tests/governance/areas.test.ts` pins the held-text rows, and the hosted suite
runs `bun test harness-plugins` before it builds ctx.

The model proof is the rework's, on the neutral record `field-archive` (seed digest
`4c41f1b2`, three load pages, 24,742 tokens) at `lineTokens` 150,000 and
`nativeLineTokens` 210,000, both arms on the same seed and the same prompt
bytes (sha256 `a0ab6de9`):

- Arm one at the second version, 610a7b94, session `ses_dac57c62`: 30 plugin
  compactions, 5 boot commands after a compaction, 0 law reads; the recompute
  reads 16 checks, 0 failed.
- Arm two first run at f7b7f1b8, session `ses_dab1002e`: 32 plugin compactions,
  8 boot commands after a compaction, 0 law reads; 19 checks, 0 failed.
- The fallback, commit 4b9dab15 (the period boot placed after the continuation
  line), session `ses_daa2fabd`: 30 plugin compactions plus 10 of OpenCode's
  own, 3 boot commands after a compaction, and 2 law or overlay reads; 14
  checks, 1 failed (a silent boot call with no reasoning in the export).
- `verify-model-proof.ts` reads 40 checks, 3 failed, all three arm two's.

The verdict is partial: the fallback reduced the sampled boot count from 8 to 3
but did not remove it, and the no-boot claim is not proven. This unit made no
model run; its proof of the new handoff order and the command is the human's
trial after the release. A new session,
`ses_da9812d6`, whose first message carried the work and the takeover cue (find
the unit this work belongs to, say which one, wait for the yes), named no unit,
and carried an anti-reading exclusion list (the loader, the overlays, the law
sources, and the unit pages), ran `ctx unit list`, said `field-archive`, took the
yes, ran `ctx unit load` once, and was answered by the plugin with the
three-page record; every new-session check passes. The cue is load-bearing: two
probes without it left the model working without loading, so this is a takeover
proof, not a clean work-only probe. The kill/restart drill adopts a prepared
period with 0 builds, 0 stamps, and 1 adoption; the no-act drill reads 0
placements, 0 synthetics, 0 compactions, and 0 stamps. Nothing is pushed,
merged, or installed here; the release task does those.
