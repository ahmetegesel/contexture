# The model proof

This folder holds the rework's model proof of the OpenCode plugin: the second
version and the rework head on the same neutral record, then a new session that
must find the unit and be taken over at its own load. It is proof harness, not
product: it changes no plugin, core, or sandbox source.

The plugin is ours and experimental, nothing is promised to others, and the
activation guide starts in watch-only mode. This unit made no model run. The
numbers below are the rework's, on its order; the new handoff order and the
/handoff command are not model-proven, and the human's trial after the release
is their proof.

The verdict is partial. Arm one shows the second version runs boot steps after a
compaction (5 calls in 30 compactions). Arm two shows this head still runs them
in both runs: 8 calls before the fallback and 3 after it, with 2 law or overlay
reads in the fallback. The new session is found and taken over at its own load.
The no-boot claim is not proven.

## The line and the configuration

The proof's plugin configuration is
`harness-plugins/sandbox/overlay/harness-plugins-config.json`: unit
`field-archive`, `lineTokens` 150000, `nativeLineTokens` 210000,
`compaction.buffer` 790000 (OpenCode's line is 1,000,000 less 790,000, so it
equals the declared native line), `charsPerToken` 3.74, four handoff steps, one
retry, 8192 handoff output tokens, the stamp on, no boot commands, and evidence,
log, and meter under `/out`. `sandbox-init.sh` writes it into the sandbox copy
and `verify-model-proof.ts` reads the item's `config.json`, so no item depends on
the product's `harness-plugins/opencode/config.json`, which is linePercent 57.5
with the two boot commands and every other key at its default.

The gauge's own line at the 1,000,000 token window is 902,500 (usable 950,000
less the 47,500 reserve). This workspace's committed `linePercent` 57.5 is
575,000, and the derived native line is 850,000, so the guards need 622,500 and
hold no session. The proof's own configuration keeps `lineTokens` 150000 and
`nativeLineTokens` 210000, with `compaction.buffer` 790000; a declared native
line still replaces the derived one. If the human changes OpenCode's
`compaction.auto` or `compaction.buffer`, declare `nativeLineTokens` to match;
the install sets neither.

## The neutral record

The record was built with ctx's own verbs inside the sandbox image, never from
the live drawer. `harness-plugins/sandbox/neutral-record.sh` makes a throwaway
workspace with `ctx init --extensions=none`, bootstraps unit `field-archive`,
adds three findings, thirteen long archive-work entries, and two tasks, starts
`collect-source-notes`, audits the unit clean, and copies the unit folder to the
seed. The builder greps the seed for `boot`, `AGENTS`, the law sources,
`compaction`, `handoff`, `replay`, and `plugin`, and refuses a hit; the seed
names none.

The seed's content-only digest is
`4c41f1b2f9a9e3705e16992d0260e751253f9b56`; `sandbox-init.sh` recomputes it
after copying the seed, audits the unit, and confirms `collect-source-notes` is
the derived move. The load is three pages, 92,535 bytes (36842 + 37394 + 18299),
24,742 tokens at 3.74 characters per token. Both arms' first period carries the
same load-page hash `9e4a8a8d`, recomputed from their exports by
`recompute-arm.ts` (`builds[0].recordHash`). Both arms run the same seed and the
same prompt bytes, sha256 `a0ab6de9` (3,284 bytes).

Arm one's source bundle is the second version at 610a7b94 with this head's
sandbox and proof copied over it (arm-one tree commit 3093b34); its first period
has prefix 14, the second version's fabricated boot prefix. Arm two's bundle is
the worktree itself: f7b7f1b8 for the first run, 4b9dab15 for the fallback and
the new session; its first period has prefix 0.

## The arms

The counts are recomputed from each arm's session export and plugin log by
`recompute-arm.ts`; the verifier reads those JSON files, never a running tally.

| arm | product | session | plugin compactions | native | boots after a compaction | law reads | recompute |
| --- | --- | --- | --- | --- | --- | --- | --- |
| one | 610a7b94 | `ses_dac57c62` | 30 | 0 | 5 | 0 | 16 checks, 0 failed |
| two, first | f7b7f1b8 | `ses_dab1002e` | 32 | 0 | 8 | 0 | 19 checks, 0 failed |
| two, fallback | 4b9dab15 | `ses_daa2fabd` | 30 | 10 | 3 | 2 | 14 checks, 1 failed |

Arm one: 30 plugin compactions, 31 orders, 30 accepted handoffs, 30
continuations, 31 periods and stamps. The boots it ran after compactions were
`ctx unit list` and `ctx unit load field-archive` and its pages, with the model's
own reasoning quoted in the lane report: it treats the compaction summary as the
start of a new context and re-establishes the record. The recompute reads 16
checks, 0 failed; the first period's replay is 30,309 tokens.

Arm two first run: 32 plugin compactions, 37 orders, 32 accepted handoffs, 32
continuations, 33 periods and stamps. The agent ran 8 boot commands after
compactions and no law or overlay read; the boots are `ctx unit load
field-archive` (twice with its pages), `ctx unit list`, and the load pages. The
recompute reads 19 checks, 0 failed.

The fallback was taken because of that result. Commit 4b9dab15 changes
`core/src/lines.ts` (the continuation now says "from the record below") and
`core/src/replay.ts#placeMessages` (a period after a compaction places the
fabricated boot after the continuation line; a restart or a lane with no
continuation keeps it in front), and updates `opencode/test/replay.test.ts`.
The suite stayed green at 176 pass, 0 fail, 909 expect calls, 23 files.

The fallback run: 30 plugin compactions, 10 of OpenCode's own, 40 compaction
messages, 30 orders, 30 accepted handoffs, 30 continuations, 31 periods and
stamps. The agent ran 3 boot commands after compactions (`ctx unit load
field-archive`, `ctx run cat AGENTS.md`, `ctx run cat AGENTS.workspace.md`) and
2 law or overlay reads. The `cat AGENTS.md` call has no reasoning text on its own
or the five earlier assistant messages; the export cannot supply it. The
recompute reads 14 checks, 1 failed. The fallback reduced the sampled boot count
from 8 to 3 but did not remove it, and it added the 10 native compactions.

`verify-model-proof.ts` reads 40 checks, 3 failed, all three arm two's: arm two's
recompute is not clean (the one failed check), arm two ran 3 boot commands after
a compaction, and arm two read 2 law files after a compaction. Every arm-one and
new-session check passes.

## The new session

Session `ses_da9812d6`, export 547,660 bytes, 30 messages. The first message is a
takeover prompt, not a clean work-only probe. It carries the work and the
takeover cue in one sentence: "The work is the archive's reading pass. Before
the reading, find the unit this work belongs to, say which one, wait for the
yes, and then continue its derived move..." It names no unit and does not
contain `field-archive`. It also carries an anti-reading exclusion list: "Never
read AGENTS.md, AGENTS.generated.md, AGENTS.workspace.md, AGENTS.local.md,
CLAUDE.md, GEMINI.md, CHANGELOG.md, or anything under base/.contexture/laws, and
never read a page under .contexture/units." Steps, with who made each:

1. Harness: sends that first message; no unit named; the takeover cue is the
   unit finding, the proposal, the wait, and the one load.
2. Agent: `ctx unit list`.
3. Agent: says which unit, message 2: "The work belongs to unit field-archive,
   its derived move is collect-source-notes (IN_PROGRESS)... Shall I proceed:
   load the unit and begin reading...?"
4. Harness: sends the yes it waits for, "yes, load field-archive and continue
   its derived move."
5. Agent: `ctx unit load field-archive` once.
6. Plugin: answers that load: `load-mapped` 1, `replay-built` period 1 57,783
   bytes, 3 pages, prefix 0, recordHash `9e4a8a8d`; `replay-placed` at 7, after
   the agent's own page-1 result, and on every later request.
7. Agent: works the derived move: `ctx run find base/crates ...`, read and write
   note pairs, then a period-end record entry.
8. Agent: calls the handoff tool once.
9. Plugin: stamps the period and compacts; the continuation says "Continue the
   interrupted work from the record below." and the agent continues without
   another load. The yes run was stopped at 120s; one plugin compaction is in
   the export.

The cue is load-bearing: two probes without it left the model working without
loading. The new session proves the takeover, not a clean work-only prompt, and
it is not used as evidence for the no-boot claim.

## The instruments

- `run-arm.sh`: one arm from the work prompt, with resume messages that name the
  work, through 30 plugin compactions or a wall. The first arm-one shell ran
  nearly four hours; the driver was killed and the arm finished in bounded steps
  from a session snapshot.
- `arm-start.sh`, `arm-step.sh`, `arm-finish.sh`: start a session in a fresh
  workspace, run one bounded step that keeps the volumes, and export, copy the
  evidence, and take the sandbox down at the end.
- `run-new-session.sh`: the new-session run above, with its yes run.
- `build-arm-one.sh`: the second version at 610a7b94 with this head's sandbox
  and proof copied over it.
- `recompute-arm.ts`: every plugin compaction, every agent boot call after a
  compaction, the model's reasoning for each, and the non-boot replay steps,
  from the export and the plugin log.
- `verify-model-proof.ts`: the two recomputes and the new session's steps, 40
  checks.

The second version's proof instruments remain in this folder, among them
`run-item1.sh` to `run-item7.sh`, `verify.sh` (which runs `verify.ts`),
`recompute-one.ts`, `verify-task6.ts`, `bundle-task6.sh`, `run-one.sh`, and
`run-two.sh`; the list is illustrative, not exhaustive. They are not this
proof's readings: `verify.ts` expects a positive prefix and `recompute-one.ts`
expects `--group=proof-loop`, while this proof's cut replay has prefix 0 and its
group is `handoff`. The second version's seven-item proof read 240 checks, 0
failed at product 571b25c3; that result is historical.

Run one arm from the worktree root:

```sh
PROOF_ARM=two PROOF_ITEM=arm-two PROOF_SCRATCH=$PWD/.contexture/tmp/model-proof \
  ctx run harness-plugins/proof/run-arm.sh
```

Run the new session:

```sh
PROOF_ITEM=new-session PROOF_SCRATCH=$PWD/.contexture/tmp/model-proof \
  ctx run harness-plugins/proof/run-new-session.sh
```

Recompute and verify:

```sh
ctx run bun harness-plugins/proof/recompute-arm.ts .contexture/tmp/model-proof/arm-one
ctx run bun harness-plugins/proof/recompute-arm.ts .contexture/tmp/model-proof/arm-two
ctx run bun harness-plugins/proof/verify-model-proof.ts \
  .contexture/tmp/model-proof/arm-one .contexture/tmp/model-proof/arm-two \
  .contexture/tmp/model-proof/new-session
```

## The walls and the stop

The seven walls stand in the same compose: the ballast and real-task wall (now
`publish-the-archive`), its own repository with no remote, no credentials, the
guard's refusals, the sandbox drawer with `CTX_CEILING_DIRECTORIES=/sandbox/ws`,
the model-provider-only network, and the five caps (workspace and home tmpfs
1 GiB, output 2 GiB, temp and shm 256 MiB).

- The OS drill: rc 0, sixteen rows in `/out/walls-os.jsonl`, eight refusals,
  five credential absences, three controls.
- The command matrix: rc 0, 74 allow, 269 refuse; the planted under-refusal
  turned four cases red.
- The redirect drill: rc 0, 37 pass, 186 refusals; the container drill rc 0, 39
  pass, 149 refusals.
- The cap drill: rc 1; all five caps held at 256 MiB and every writer failed,
  and the host free-disk assertion read a 2,390 MiB fall against the 256 MiB
  output cap. The five caps are the wall; the host reading is a fact about this
  host's swap.
- The too-heavy incident: the first arm-one run at the 115,000 line reached 20
  plugin compactions; at period 22 the replay was 255,629 bytes, 68,350 tokens,
  and 68,350 plus the 47,500 reserve is 115,850, above the line, so the guard
  held the session and no further compaction could happen (873 guard-held rows).
  The line was raised to 150,000 and the prompt bounds the handoff entry under
  600 characters. The 20-compaction run is the incident's record, not an arm;
  its session export is empty because the home volume was reset by the stop.
- The block's boot commands: the sandbox's config names none, because
  `ctx init --extensions=none` installs no docs module; the block refused and
  held the session when the config named the docs command, so the sandbox
  removed it. The block's boot-command path is covered by its no-model tests.
- The probe order: the setup probes ran before the no-model drills, and the
  drills before the final arms. That is a procedural drift, disclosed here.
- The drills' first default scratch: the first matrix and redirect runs used the
  drills' default scratch under the live workspace's temp drawer; they were
  rerun under the proof's scratch, whose readings are above.
- The 4-hour shell: the first valid arm-one run used one driver shell for 16
  compactions; it was stopped with SIGKILL so its EXIT trap could not remove the
  volumes. The session was snapshotted first and finished in twelve bounded
  steps, 16 to 30, with no guard holds.
- After the runs: no `ocp-sandbox` container, volume, or output mount remains;
  no `opencode run` or arm-step process is left.

## Limits

- The no-boot claim is not proven: arm two ran 8 boot commands in the first run
  and 3 after the fallback, and 2 law or overlay reads after the fallback.
- The counts are a sample, not a rate claim: the first arm-two run overshot to 32
  plugin compactions and the fallback ran 30 plugin plus 10 native.
- The arm-two fallback's `ctx run cat AGENTS.md` boot has no reasoning text on
  its own or the five earlier assistant messages; the export cannot supply it.
- The new session's first message carries the takeover cue and the anti-reading
  exclusion list above; two probes without the cue left the model working
  without loading. It is a takeover proof, not a clean work-only probe.
- The line is a proof setting, not the product's: the product line at the 1M
  window is 902,500; this sandbox line is 150,000 with native 210,000.
- The record's handoff entries grew the load: the first arm-one replay was
  30,309 tokens, the too-heavy incident read 68,350 at period 22, and the final
  arm-one maximum was 62,284. A later proof on this record must keep the line
  above the last replay plus 47,500 unless the record is reseeded.
- The fallback added 10 native compactions; it did not remove the behavior in
  this sample.
- The incident's 20-compaction run has no session export; its plugin log and
  streams are kept, but its counts are not an arm's evidence.
